//! Fail-closed write-ahead journal boundary for the deterministic reconciler.
//! Host/reference only. A production adapter must authenticate the principal,
//! atomically fsync an integrity-protected record BEFORE returning Ok from the
//! append callback, and fence stale workers. No storage or worker I/O here.
use super::{identifier, Deployment, Error, Intent, Reconciler};

pub const MAX_JOURNAL_RECORDS: u64 = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Event {
    Submit { authenticated_tenant: String, intent: Intent },
    Dispatched { tenant: String, deployment_id: String, revision: u64 },
    Ready { tenant: String, deployment_id: String, revision: u64 },
    Failed { tenant: String, deployment_id: String, revision: u64 },
    Restored { tenant: String, deployment_id: String, revision: u64 },
    Stopped { tenant: String, deployment_id: String, revision: u64 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JournalRecord {
    pub sequence: u64,
    pub event: Event,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    Accepted(u64),
    Acknowledged,
}

#[derive(Debug, Eq, PartialEq)]
pub enum JournalError<E> {
    InvalidTransition(Error),
    InvalidSequence,
    Capacity,
    Persistence(E),
}

#[derive(Default)]
pub struct JournaledReconciler {
    state: Reconciler,
    sequence: u64,
}

impl Event {
    fn apply(&self, state: &mut Reconciler) -> Result<Outcome, Error> {
        match self {
            Event::Submit { authenticated_tenant, intent } => {
                if !identifier(authenticated_tenant) {
                    return Err(Error::Invalid("non-canonical principal tenant"));
                }
                state.submit(authenticated_tenant, intent.clone()).map(Outcome::Accepted)
            }
            Event::Dispatched { tenant, deployment_id, revision } => {
                validate_ids(tenant, deployment_id)?;
                state.mark_dispatched(tenant, deployment_id, *revision)?;
                Ok(Outcome::Acknowledged)
            }
            Event::Ready { tenant, deployment_id, revision } => {
                validate_ids(tenant, deployment_id)?;
                state.mark_ready(tenant, deployment_id, *revision)?;
                Ok(Outcome::Acknowledged)
            }
            Event::Failed { tenant, deployment_id, revision } => {
                validate_ids(tenant, deployment_id)?;
                state.mark_failed(tenant, deployment_id, *revision)?;
                Ok(Outcome::Acknowledged)
            }
            Event::Restored { tenant, deployment_id, revision } => {
                validate_ids(tenant, deployment_id)?;
                state.mark_restored(tenant, deployment_id, *revision)?;
                Ok(Outcome::Acknowledged)
            }
            Event::Stopped { tenant, deployment_id, revision } => {
                validate_ids(tenant, deployment_id)?;
                state.mark_stopped(tenant, deployment_id, *revision)?;
                Ok(Outcome::Acknowledged)
            }
        }
    }
}
fn validate_ids(tenant: &str, deployment_id: &str) -> Result<(), Error> {
    if identifier(tenant) && identifier(deployment_id) {
        Ok(())
    } else {
        Err(Error::Invalid("non-canonical observed tenant or deployment"))
    }
}

impl JournaledReconciler {
    pub fn sequence(&self) -> u64 { self.sequence }
    pub fn state(&self) -> &Reconciler { &self.state }
    pub fn deployment(&self, tenant: &str, deployment_id: &str) -> Option<&Deployment> {
        self.state.deployment(tenant, deployment_id)
    }

    /// Prepare, validate, append durably, then publish state. On any validation
    /// or append error, the in-memory state and sequence are unchanged.
    ///
    /// The callback MUST synchronously persist the *entire* record atomically
    /// and make it crash-durable before returning Ok; it MUST NOT return Err
    /// after committing a record. This function cannot enforce that external
    /// contract and makes no durability or authorization claim by itself.
    pub fn execute<E, F>(&mut self, event: Event, durable_append: F)
        -> Result<Outcome, JournalError<E>>
    where F: FnOnce(&JournalRecord) -> Result<(), E>
    {
        let mut next = self.state.clone();
        let outcome = event.apply(&mut next).map_err(JournalError::InvalidTransition)?;
        // A duplicate *identical* submit is idempotent; do not exhaust the
        // journal with unbounded retry traffic.
        if next == self.state { return Ok(outcome); }
        if self.sequence >= MAX_JOURNAL_RECORDS {
            return Err(JournalError::Capacity);
        }
        let sequence = self.sequence.checked_add(1).ok_or(JournalError::Capacity)?;
        let record = JournalRecord { sequence, event };
        durable_append(&record).map_err(JournalError::Persistence)?;
        self.state = next;
        self.sequence = sequence;
        Ok(outcome)
    }

    /// Reconstruct exact state from an externally authenticated, complete
    /// immutable journal starting at sequence 1. Fail closed on gaps,
    /// duplicates, reordered entries, stale generations and no-op entries.
    /// This is NOT a signature, checksum, filesystem or trust verifier.
    pub fn replay(records: impl IntoIterator<Item = JournalRecord>)
        -> Result<Self, JournalError<()>>
    {
        let mut current = Self::default();
        for record in records {
            if current.sequence >= MAX_JOURNAL_RECORDS ||
               current.sequence.checked_add(1) != Some(record.sequence) {
                return Err(JournalError::InvalidSequence);
            }
            let mut staged = current.state.clone();
            record.event.apply(&mut staged).map_err(JournalError::InvalidTransition)?;
            if staged == current.state { return Err(JournalError::InvalidSequence); }
            current.state = staged;
            current.sequence = record.sequence;
        }
        Ok(current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Desired, Phase};
    fn hash(c: char) -> String { format!("sha256:{}", c.to_string().repeat(64)) }
    fn request(id: &str, expected_revision: u64, c: char) -> Intent {
        Intent {
            tenant_id: "t1".into(), deployment_id: "app".into(),
            request_id: id.into(), expected_revision,
            desired: Desired::Run { artifact: hash(c) },
        }
    }
    fn ack(kind: &str, rev: u64) -> Event {
        let tenant = "t1".into(); let deployment_id = "app".into();
        match kind {
            "dispatch" => Event::Dispatched { tenant, deployment_id, revision: rev },
            "ready" => Event::Ready { tenant, deployment_id, revision: rev },
            "fail" => Event::Failed { tenant, deployment_id, revision: rev },
            "restore" => Event::Restored { tenant, deployment_id, revision: rev },
            "stop" => Event::Stopped { tenant, deployment_id, revision: rev },
            _ => unreachable!(),
        }
    }
    fn submit(id: &str, rev: u64, c: char) -> Event {
        Event::Submit {
            authenticated_tenant: "t1".into(),
            intent: request(id, rev, c),
        }
    }
    #[test]
    fn replay_complete_lifecycle_with_rollback_and_stop() {
        let mut live = JournaledReconciler::default();
        let mut records = Vec::new();
        let mut persist = |record: &JournalRecord| { records.push(record.clone()); Ok::<_, ()>(()) };
        assert_eq!(live.execute(submit("r1", 0, 'a'), &mut persist), Ok(Outcome::Accepted(1)));
        live.execute(ack("dispatch", 1), &mut persist).unwrap();
        live.execute(ack("ready", 1), &mut persist).unwrap();
        live.execute(submit("r2", 1, 'b'), &mut persist).unwrap();
        live.execute(ack("dispatch", 2), &mut persist).unwrap();
        live.execute(ack("fail", 2), &mut persist).unwrap();
        live.execute(ack("restore", 2), &mut persist).unwrap();
        let stop = Intent { tenant_id: "t1".into(), deployment_id: "app".into(),
            request_id: "r3".into(), expected_revision: 2, desired: Desired::Stop };
        live.execute(Event::Submit {
            authenticated_tenant: "t1".into(), intent: stop
        }, &mut persist).unwrap();
        live.execute(ack("stop", 3), &mut persist).unwrap();
        let replayed = JournaledReconciler::replay(records).unwrap();
        assert_eq!(replayed.sequence(), 9);
        assert_eq!(replayed.deployment("t1", "app"),
            live.deployment("t1", "app"));
        assert_eq!(replayed.deployment("t1", "app").unwrap().phase, Phase::Stopped);
        assert_eq!(replayed.deployment("t1", "app").unwrap().last_healthy, None);
    }
    #[test]
    fn an_append_failure_cannot_publish_unjournaled_intent() {
        let mut live = JournaledReconciler::default();
        let rejected = live.execute(submit("r1", 0, 'a'), |_record| Err("disk full"));
        assert_eq!(rejected, Err(JournalError::Persistence("disk full")));
        assert_eq!(live.sequence(), 0);
        assert!(live.deployment("t1", "app").is_none());
        let mut records = Vec::new();
        live.execute(submit("r1", 0, 'a'), |record| {
            records.push(record.clone()); Ok::<_, ()>(())
        }).unwrap();
        assert_eq!(live.sequence(), 1);
        assert_eq!(JournaledReconciler::replay(records).unwrap().sequence(), 1);
    }
    #[test]
    fn idempotent_submit_retry_does_not_append_duplicate_sequence() {
        let mut live = JournaledReconciler::default();
        let mut records = Vec::new();
        live.execute(submit("r1", 0, 'a'), |record| {
            records.push(record.clone()); Ok::<_, ()>(())
        }).unwrap();
        assert_eq!(live.execute(submit("r1", 0, 'a'), |_record| {
            panic!("replayed request must not append again"); #[allow(unreachable_code)] Ok::<_, ()>(())
        }), Ok(Outcome::Accepted(1)));
        assert_eq!(live.sequence(), 1);
        assert_eq!(records.len(), 1);
        assert_eq!(live.execute(submit("r1", 0, 'b'), |_record| Ok::<_, ()>(())),
            Err(JournalError::InvalidTransition(Error::Conflict)));
    }
    #[test]
    fn missing_duplicate_and_reordered_sequence_fail_closed() {
        let mut live = JournaledReconciler::default();
        let mut records = Vec::new();
        for event in [submit("r1", 0, 'a'), ack("dispatch", 1), ack("ready", 1)] {
            live.execute(event, |record| {
                records.push(record.clone()); Ok::<_, ()>(())
            }).unwrap();
        }
        assert!(matches!(JournaledReconciler::replay(records[1..].to_vec()),
            Err(JournalError::InvalidSequence)));
        let mut duplicate = records.clone();
        duplicate.insert(1, records[0].clone());
        assert!(matches!(JournaledReconciler::replay(duplicate),
            Err(JournalError::InvalidSequence)));
        let mut reordered = records.clone();
        reordered.swap(1, 2);
        assert!(matches!(JournaledReconciler::replay(reordered),
            Err(JournalError::InvalidSequence)));
        assert_eq!(JournaledReconciler::replay(records).unwrap().sequence(), 3);
    }
    #[test]
    fn tenant_spoof_and_stale_worker_observation_cannot_append() {
        let mut live = JournaledReconciler::default();
        let spoof = Event::Submit {
            authenticated_tenant: "attacker".into(), intent: request("r1", 0, 'a')
        };
        assert_eq!(live.execute(spoof, |_r| Ok::<_, ()>(())),
            Err(JournalError::InvalidTransition(Error::UnauthorizedTenant)));
        assert_eq!(live.sequence(), 0);
        live.execute(submit("r1", 0, 'a'), |_r| Ok::<_, ()>(())).unwrap();
        live.execute(ack("dispatch", 1), |_r| Ok::<_, ()>(())).unwrap();
        live.execute(submit("r2", 1, 'b'), |_r| Ok::<_, ()>(())).unwrap();
        assert_eq!(live.execute(ack("ready", 1), |_r| Ok::<_, ()>(())),
            Err(JournalError::InvalidTransition(Error::StaleObservation)));
        assert_eq!(live.sequence(), 3);
    }
    #[test]
    fn tampered_replay_state_transition_is_rejected() {
        let records = vec![
            JournalRecord { sequence: 1, event: submit("r1", 0, 'a') },
            JournalRecord { sequence: 2, event: ack("ready", 1) },
        ];
        assert!(matches!(JournaledReconciler::replay(records),
            Err(JournalError::InvalidTransition(Error::StaleObservation))));
        let records = vec![
            JournalRecord { sequence: 1, event: submit("r1", 0, 'a') },
            JournalRecord { sequence: 2, event: submit("r1", 0, 'a') },
        ];
        assert!(matches!(JournaledReconciler::replay(records),
            Err(JournalError::InvalidSequence)));
    }
}
