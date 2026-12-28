//! Epoch-fenced, authenticated logical admission to process-local actor state.
//!
//! Only a trusted runtime that already completed supervisor-signed activation
//! can create this service. ActorHandle values are issued by TenantBudget and
//! are checked against the live tenant instance, generation and durable epoch.
//! This is NOT a replacement for a production multi-tenant actor scheduler.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};

use atto_borrow_checker::actor_state_guard_v1::{GuardError, Mode};
use atto_borrow_checker::actor_state_runtime_v1::{
    ActorScope, GuardedActorRegion, RuntimeError,
};

use crate::supervisor_epoch::{EpochError, FencedTenantBudget};
use crate::ActorHandle;

#[derive(Debug, PartialEq, Eq)]
pub enum AdmissionError {
    Epoch(EpochError),
    Guard(RuntimeError),
    Poisoned,
    Busy,
    Reentrant,
    Exhausted,
    ForeignRegion,
    InternalInvariant,
}

impl From<EpochError> for AdmissionError {
    fn from(error: EpochError) -> Self {
        Self::Epoch(error)
    }
}

impl From<RuntimeError> for AdmissionError {
    fn from(error: RuntimeError) -> Self {
        Self::Guard(error)
    }
}

#[derive(Debug)]
struct Entry {
    actor: ActorHandle,
    actor_id: u64,
    ticket: u64,
    active: bool,
}

#[derive(Debug)]
struct Pending {
    actor_id: u64,
    ticket: u64,
}

#[derive(Debug)]
struct Slots {
    entries: Vec<Entry>,
    pending: VecDeque<Pending>,
    next_actor_id: u64,
}

struct Inner<T> {
    budget: Mutex<FencedTenantBudget>,
    region: Arc<GuardedActorRegion<T>>,
    slots: Mutex<Slots>,
    epoch: u64,
}

/// A ticket is not a guest-supplied integer: it is issued by this region and
/// bound to its actor handle and process-local region identity.
#[must_use]
pub struct GuardRequest<T> {
    ticket: u64,
    actor: ActorHandle,
    region: Arc<Inner<T>>,
}

/// An admitted, authenticated, scoped loan. This cannot be cloned. Dropping
/// the lease releases the physical guard before allowing actor reentry.
#[must_use]
pub struct GuardLease<T> {
    actor: ActorHandle,
    actor_id: u64,
    region: Arc<Inner<T>>,
    scope: Option<ActorScope<T>>,
}

impl<T> Drop for GuardLease<T> {
    fn drop(&mut self) {
        // An executing callback has already dropped the physical RwLock guard
        // before its ActorScope is released (including during unwinding).
        drop(self.scope.take());
        if let Ok(mut slots) = self.region.slots.lock() {
            slots.entries.retain(|entry| entry.actor_id != self.actor_id);
        }
    }
}

/// Trusted-host coordinator. Authorization uses opaque ActorHandle values,
/// never source-provided actor IDs or supervisor lineage.
pub struct AuthenticatedGuardedState<T> {
    inner: Arc<Inner<T>>,
}

impl<T> AuthenticatedGuardedState<T> {
    pub fn new(budget: FencedTenantBudget, initial: T) -> Result<Self, AdmissionError> {
        // An opaque ActorHandle from M0 unsupervised mode is not enough.
        // Shared-region admission requires M1 signed supervisor activation.
        budget.require_signed_supervised()?;
        let epoch = budget.supervisor_epoch();
        Ok(Self {
            inner: Arc::new(Inner {
                region: GuardedActorRegion::new(epoch, initial)?,
                budget: Mutex::new(budget),
                slots: Mutex::new(Slots {
                    entries: Vec::new(),
                    pending: VecDeque::new(),
                    next_actor_id: 1,
                }),
                epoch,
            }),
        })
    }

    fn slots(&self) -> Result<MutexGuard<'_, Slots>, AdmissionError> {
        self.inner.slots.lock().map_err(|_| AdmissionError::Poisoned)
    }

    fn fence_on_stale(&self) -> Result<(), AdmissionError> {
        let next = self.inner.epoch.checked_add(1).ok_or(AdmissionError::Exhausted)?;
        match self.inner.region.retire(next) {
            Ok(()) | Err(RuntimeError::Guard(GuardError::Retired)) => (),
            Err(error) => return Err(error.into()),
        }
        // Waiters can never be admitted after a supervisor change. Admitted
        // state loans are intentionally retained until physical quiescence.
        let mut slots = self.slots()?;
        slots.pending.clear();
        slots.entries.retain(|entry| entry.active);
        Ok(())
    }

    fn validate_epoch(&self) -> Result<(), AdmissionError> {
        let result = self
            .inner
            .budget
            .try_lock()
            .map_err(|error| match error {
                TryLockError::WouldBlock => AdmissionError::Busy,
                TryLockError::Poisoned(_) => AdmissionError::Poisoned,
            })?
            .try_validate_current_epoch();
        if result == Err(EpochError::StaleEpoch) {
            self.fence_on_stale()?;
        }
        result.map_err(AdmissionError::Epoch)
    }

    fn validate_actor(&self, actor: &ActorHandle) -> Result<(), AdmissionError> {
        let result = self
            .inner
            .budget
            .try_lock()
            .map_err(|error| match error {
                TryLockError::WouldBlock => AdmissionError::Busy,
                TryLockError::Poisoned(_) => AdmissionError::Poisoned,
            })?
            .try_validate_active_actor(actor);
        if result == Err(EpochError::StaleEpoch) {
            self.fence_on_stale()?;
        }
        result.map_err(AdmissionError::Epoch)
    }

    /// Reserve a state operation for a live, supervisor-authorized actor.
    /// The host assigns a fresh internal actor identity that cannot be
    /// selected or reused by guest code. Admission never parks a carrier.
    pub fn request(
        &self,
        actor: &ActorHandle,
        mode: Mode,
    ) -> Result<GuardRequest<T>, AdmissionError> {
        self.validate_actor(actor)?;
        let mut slots = self.slots()?;
        if slots.entries.iter().any(|entry| &entry.actor == actor) {
            return Err(AdmissionError::Reentrant);
        }
        let next = slots
            .next_actor_id
            .checked_add(1)
            .ok_or(AdmissionError::Exhausted)?;
        let actor_id = slots.next_actor_id;
        let ticket = self.inner.region.request(actor_id, self.inner.epoch, mode)?;
        slots.next_actor_id = next;
        slots.entries.push(Entry {
            actor: actor.clone(),
            actor_id,
            ticket,
            active: false,
        });
        slots.pending.push_back(Pending { actor_id, ticket });
        Ok(GuardRequest {
            ticket,
            actor: actor.clone(),
            region: Arc::clone(&self.inner),
        })
    }

    /// Cancel an unadmitted ticket. Once admitted, cancellation must wait
    /// for the physically executing guard to quiesce.
    pub fn cancel_pending(&self, request: GuardRequest<T>) -> Result<(), AdmissionError> {
        if !Arc::ptr_eq(&self.inner, &request.region) {
            return Err(AdmissionError::ForeignRegion);
        }
        self.validate_actor(&request.actor)?;
        let mut slots = self.slots()?;
        let Some(entry) = slots
            .entries
            .iter()
            .find(|entry| entry.ticket == request.ticket && entry.actor == request.actor)
        else {
            return Err(AdmissionError::Guard(RuntimeError::Guard(
                GuardError::UnknownTicket,
            )));
        };
        if entry.active {
            return Err(AdmissionError::Guard(RuntimeError::Guard(
                GuardError::UnknownTicket,
            )));
        }
        let actor_id = entry.actor_id;
        self.inner
            .region
            .cancel_pending(request.ticket, actor_id, self.inner.epoch)?;
        slots.entries.retain(|entry| entry.actor_id != actor_id);
        slots.pending.retain(|pending| pending.actor_id != actor_id);
        Ok(())
    }

    /// Dispatch only the FIFO-admitted prefix. Logical and physical grants
    /// are held together by the same private coordinator; no guest can call
    /// either underlying queue directly. No carrier is blocked here.
    pub fn admit_ready(&self) -> Result<Vec<GuardLease<T>>, AdmissionError> {
        self.validate_epoch()?;
        let mut slots = self.slots()?;
        let ready = self.inner.region.admit_ready()?;
        let mut output = Vec::with_capacity(ready.len());
        for scope in ready {
            // The canonical model admits exactly the FIFO prefix. This
            // internal order is never controlled by an actor-supplied ID.
            let pending = slots
                .pending
                .pop_front()
                .ok_or(AdmissionError::InternalInvariant)?;
            let entry = slots
                .entries
                .iter_mut()
                .find(|entry| entry.actor_id == pending.actor_id)
                .ok_or(AdmissionError::InternalInvariant)?;
            if entry.ticket != pending.ticket || entry.active {
                return Err(AdmissionError::InternalInvariant);
            }
            entry.active = true;
            output.push(GuardLease {
                actor: entry.actor.clone(),
                actor_id: entry.actor_id,
                region: Arc::clone(&self.inner),
                scope: Some(scope),
            });
        }
        Ok(output)
    }

    /// Validate again before the actual physical read. The callback receives
    /// only a temporary Rust shared reference, never a raw actor pointer.
    pub fn execute_read<R>(
        &self,
        mut lease: GuardLease<T>,
        callback: impl FnOnce(&T) -> R,
    ) -> Result<R, AdmissionError> {
        if !Arc::ptr_eq(&self.inner, &lease.region) {
            return Err(AdmissionError::ForeignRegion);
        }
        self.validate_actor(&lease.actor)?;
        let scope = lease.scope.take().ok_or(AdmissionError::InternalInvariant)?;
        let result = self.inner.region.execute_read(scope, callback)?;
        drop(lease);
        Ok(result)
    }

    /// Physically exclusive writer; a read permit cannot be escalated.
    pub fn execute_write<R>(
        &self,
        mut lease: GuardLease<T>,
        callback: impl FnOnce(&mut T) -> R,
    ) -> Result<R, AdmissionError> {
        if !Arc::ptr_eq(&self.inner, &lease.region) {
            return Err(AdmissionError::ForeignRegion);
        }
        self.validate_actor(&lease.actor)?;
        let scope = lease.scope.take().ok_or(AdmissionError::InternalInvariant)?;
        let result = self.inner.region.execute_write(scope, callback)?;
        drop(lease);
        Ok(result)
    }

    /// Explicit supervisor STOP/upgrade signal. This does not reclaim any
    /// backing while an admitted native callback still holds a scoped loan.
    pub fn retire_region(&self, next_generation: u64) -> Result<(), AdmissionError> {
        self.validate_epoch()?;
        self.inner.region.retire(next_generation)?;
        let mut slots = self.slots()?;
        slots.pending.clear();
        slots.entries.retain(|entry| entry.active);
        Ok(())
    }

    pub fn may_reclaim(&self) -> Result<bool, AdmissionError> {
        Ok(self.inner.region.may_reclaim()?)
    }

    pub fn active_count(&self) -> Result<usize, AdmissionError> {
        Ok(self.inner.region.active_count()?)
    }

    pub fn pending_count(&self) -> Result<usize, AdmissionError> {
        Ok(self.inner.region.waiting_count()?)
    }
}
