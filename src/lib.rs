//! M0 actor-local quota and ref32 accounting foundation.
//! Logical admission ONLY: actual per-actor native arenas, allocation, memory
//! protections and zero-GC execution are not supplied by this crate.
#![forbid(unsafe_code)]
pub mod authenticated_state;
pub mod durable_mailbox;
pub mod supervisor_epoch;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64,Ordering};

// Process-local unique instance fence. Not a cryptographic ID or durable
// cross-process epoch. A real host must bind handles to a trusted supervisor.
static NEXT_INSTANCE:AtomicU64=AtomicU64::new(1);
pub const MAX_ACTOR_HEAP_BYTES: u64 = 64 * 1024 * 1024;
/// Maximum distinct actor names remembered per budget instance/epoch.
pub const MAX_ACTOR_IDENTITIES: usize = 65_536;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Denial { InvalidLimit, InvalidActor, AlreadyActive, TooManyActors,
    StaleHandle, ActorQuota, TenantQuota, ArithmeticOverflow, ActorIdentityQuota }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorHandle { tenant: String, actor: String, generation: u64, instance: u64 }
impl ActorHandle {
    pub fn generation(&self) -> u64 { self.generation }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ref32(u32);
impl Ref32 {
    /// 0 = null, otherwise logical eight-byte word offset + 1.
    pub fn word(self) -> u32 { self.0 }
}
#[derive(Debug)]
struct ActorSlot { generation: u64, bump_bytes: u64 }

/// This manager must be owned/serialized by its caller. It never publishes
/// host pointers. All accounting updates are fail-atomic and generation-fenced.
#[derive(Debug)]
pub struct TenantBudget {
    tenant: String,
    instance: u64,
    max_total: u64,
    max_actor: u64,
    max_actors: usize,
    max_identities: usize,
    charged: u64,
    live: BTreeMap<String, ActorSlot>,
    last_generation: BTreeMap<String, u64>,
}
fn valid_name(s:&str)->bool {
    let b=s.as_bytes();
    (3..=64).contains(&b.len()) && b[0].is_ascii_lowercase()
        && b.iter().all(|x|x.is_ascii_lowercase()||x.is_ascii_digit()||*x==b'-')
        && !s.ends_with('-')
}
/// Deployment intent v1: 1..128 ASCII bytes, initial ASCII alphanumeric,
/// subsequent ASCII alphanumeric, '_' or '-'. Preserve exact casing and bytes;
/// this validates syntax, not caller authority or tenant membership.
fn canonical_tenant_id(s: &str) -> bool {
    let b=s.as_bytes();
    (1..=128).contains(&b.len())
      && b[0].is_ascii_alphanumeric()
      && b.iter().all(|x|x.is_ascii_alphanumeric() || *x==b'_' || *x==b'-')
}
impl TenantBudget {
    fn start_at_generation(&mut self,name:&str,generation:u64)->Result<ActorHandle,Denial>{
        if !valid_name(name){return Err(Denial::InvalidActor);}
        if self.live.contains_key(name){return Err(Denial::AlreadyActive);}
        if self.live.len()>=self.max_actors{return Err(Denial::TooManyActors);}
        if generation==0 || self.last_generation.get(name).copied().unwrap_or(0)>=generation {
            return Err(Denial::StaleHandle);
        }
        // Never evict retired generation records: doing so could resurrect
        // a stale handle. Deny new identities before changing any state.
        if !self.last_generation.contains_key(name) &&
            self.last_generation.len() >= self.max_identities {
            return Err(Denial::ActorIdentityQuota);
        }
        self.live.insert(name.into(),ActorSlot{generation,bump_bytes:0});
        self.last_generation.insert(name.into(),generation);
        Ok(ActorHandle{tenant:self.tenant.clone(),actor:name.into(),generation,instance:self.instance})
    }
    pub fn new(tenant:&str,max_total:u64,max_actor:u64,max_actors:usize)->Result<Self,Denial>{
        Self::with_actor_identity_limit(tenant,max_total,max_actor,max_actors,MAX_ACTOR_IDENTITIES)
    }
    /// Bound logical generation history as well as simultaneous live actors.
    /// Restarting a known identity consumes no additional history entry.
    pub fn with_actor_identity_limit(tenant:&str,max_total:u64,max_actor:u64,
        max_actors:usize,max_identities:usize)->Result<Self,Denial>{
        if max_identities < max_actors || max_identities > MAX_ACTOR_IDENTITIES ||
            !canonical_tenant_id(tenant)||max_actor==0||max_actor>MAX_ACTOR_HEAP_BYTES||
            max_total==0||max_total<max_actor||max_actors==0||max_actors>4096 {
            return Err(Denial::InvalidLimit);
        }
        // compare_exchange_weak is available on older Rust toolchains and
        // avoids a deprecated atomic helper; the counter never wraps.
        let mut candidate=NEXT_INSTANCE.load(Ordering::Relaxed);
        let instance=loop {
            let next=candidate.checked_add(1).ok_or(Denial::ArithmeticOverflow)?;
            match NEXT_INSTANCE.compare_exchange_weak(candidate,next,
                Ordering::Relaxed,Ordering::Relaxed) {
                Ok(previous)=>break previous,
                Err(observed)=>candidate=observed,
            }
        };
        Ok(Self {tenant:tenant.into(),instance,max_total,max_actor,max_actors,max_identities,charged:0,
            live:BTreeMap::new(),last_generation:BTreeMap::new()})
    }
    pub fn start(&mut self,name:&str)->Result<ActorHandle,Denial>{
        let generation=self.last_generation.get(name).copied().unwrap_or(0)
            .checked_add(1).ok_or(Denial::ArithmeticOverflow)?;
        self.start_at_generation(name,generation)
    }
    /// An opaque, runtime-issued actor handle is live only in this exact
    /// tenant-budget instance and actor generation. This does not authenticate
    /// the caller or grant access to another actor's state.
    pub fn validate_active_actor(&self,actor:&ActorHandle)->Result<(),Denial>{
        if actor.tenant!=self.tenant || actor.instance!=self.instance {
            return Err(Denial::StaleHandle);
        }
        let slot=self.live.get(&actor.actor).ok_or(Denial::StaleHandle)?;
        if slot.generation!=actor.generation{return Err(Denial::StaleHandle);}
        Ok(())
    }
    pub fn allocate(&mut self,actor:&ActorHandle,bytes:u64)->Result<Ref32,Denial>{
        if actor.tenant!=self.tenant||actor.instance!=self.instance{return Err(Denial::StaleHandle);}
        let Some(slot)=self.live.get(&actor.actor) else {return Err(Denial::StaleHandle);};
        if slot.generation!=actor.generation{return Err(Denial::StaleHandle);}
        if bytes==0{return Err(Denial::ActorQuota);}
        let rounded=bytes.checked_add(7).ok_or(Denial::ArithmeticOverflow)? / 8 * 8;
        let next=slot.bump_bytes.checked_add(rounded).ok_or(Denial::ArithmeticOverflow)?;
        if next>self.max_actor{return Err(Denial::ActorQuota);}
        let total=self.charged.checked_add(rounded).ok_or(Denial::ArithmeticOverflow)?;
        if total>self.max_total{return Err(Denial::TenantQuota);}
        let word=slot.bump_bytes/8+1;
        let ref32=u32::try_from(word).map_err(|_|Denial::ArithmeticOverflow)?;
        // Commit only once all validation, quota and ref32 checks succeeded.
        self.live.get_mut(&actor.actor).ok_or(Denial::StaleHandle)?.bump_bytes=next;
        self.charged=total;
        Ok(Ref32(ref32))
    }
    pub fn retire(&mut self,actor:&ActorHandle)->Result<u64,Denial>{
        if actor.tenant!=self.tenant||actor.instance!=self.instance{return Err(Denial::StaleHandle);}
        let Some(slot)=self.live.get(&actor.actor) else {return Err(Denial::StaleHandle);};
        if slot.generation!=actor.generation{return Err(Denial::StaleHandle);}
        let reclaimed=slot.bump_bytes;
        self.charged=self.charged.checked_sub(reclaimed).ok_or(Denial::ArithmeticOverflow)?;
        self.live.remove(&actor.actor);
        Ok(reclaimed)
    }
    /// Returns logical uncommitted tenant capacity. This is not physical RAM,
    /// a cryptographic capability, or an authorization decision for callers.
    pub fn remaining_tenant_bytes(&self) -> u64 {
        self.max_total - self.charged
    }
    /// Query logical per-actor charges only for an opaque, active handle
    /// issued by this exact budget instance and generation. Never use string
    /// actor IDs as authority at an external API boundary.
    pub fn actor_charged_bytes(&self, actor: &ActorHandle) -> Result<u64, Denial> {
        self.validate_active_actor(actor)?;
        self.live.get(&actor.actor).map(|slot| slot.bump_bytes)
            .ok_or(Denial::StaleHandle)
    }
    pub fn charged_bytes(&self)->u64{self.charged}
    pub fn live_actors(&self)->usize{self.live.len()}
}
#[cfg(test)]
mod tests {
    use super::*;
    fn mgr()->TenantBudget{TenantBudget::new("tenant-a",64,32,3).unwrap()}
    #[test] fn first_ref_is_one_and_ref32_stays_actor_relative(){
        let mut m=mgr();let a=m.start("actor-a").unwrap();
        assert_eq!(m.allocate(&a,1).unwrap().word(),1);
        assert_eq!(m.allocate(&a,7).unwrap().word(),2);
        assert_eq!(m.charged_bytes(),16);
    }
    #[test] fn actor_limit_rejection_is_fail_atomic(){
        let mut m=mgr();let a=m.start("actor-a").unwrap();
        assert_eq!(m.allocate(&a,25),Ok(Ref32(1)));
        assert_eq!(m.allocate(&a,1),Err(Denial::ActorQuota));
        assert_eq!(m.charged_bytes(),32);
    }
    #[test] fn tenant_quota_rejects_cross_actor_oversubscription(){
        let mut m=mgr();let a=m.start("actor-a").unwrap();let b=m.start("actor-b").unwrap();
        m.allocate(&a,32).unwrap();m.allocate(&b,32).unwrap();
        let c=m.start("actor-c").unwrap();
        assert_eq!(m.allocate(&c,1),Err(Denial::TenantQuota));
        assert_eq!(m.charged_bytes(),64);
    }
    #[test] fn retire_reclaims_charges_and_increments_generation(){
        let mut m=mgr();let a=m.start("actor-a").unwrap();m.allocate(&a,30).unwrap();
        assert_eq!(m.retire(&a),Ok(32));assert_eq!(m.charged_bytes(),0);
        let b=m.start("actor-a").unwrap();assert_eq!(b.generation(),a.generation()+1);
        assert_eq!(m.allocate(&a,1),Err(Denial::StaleHandle));
        assert_eq!(m.allocate(&b,1),Ok(Ref32(1)));
    }
    #[test] fn foreign_tenant_handle_is_not_authority(){
        let mut a=mgr();let foreign=TenantBudget::new("tenant-b",64,32,3).unwrap()
            .start("actor-a").unwrap();
        a.start("actor-a").unwrap();
        assert_eq!(a.allocate(&foreign,1),Err(Denial::StaleHandle));
        assert_eq!(a.retire(&foreign),Err(Denial::StaleHandle));
    }
    #[test] fn invalid_limits_actor_names_and_double_start_fail(){
        assert!(TenantBudget::new("tenant-a",1,32,1).is_err());
        assert!(TenantBudget::new("tenant-a",64,MAX_ACTOR_HEAP_BYTES+1,1).is_err());
        let mut m=mgr();assert_eq!(m.start("../bad"),Err(Denial::InvalidActor));
        m.start("actor-a").unwrap();assert_eq!(m.start("actor-a"),Err(Denial::AlreadyActive));
    }
    #[test] fn zero_and_overflow_requests_do_not_charge(){
        let mut m=mgr();let a=m.start("actor-a").unwrap();
        assert_eq!(m.allocate(&a,0),Err(Denial::ActorQuota));
        assert_eq!(m.allocate(&a,u64::MAX),Err(Denial::ArithmeticOverflow));
        assert_eq!(m.charged_bytes(),0);
    }
    #[test] fn stale_retire_cannot_reclaim_new_generation(){
        let mut m=mgr();let a=m.start("actor-a").unwrap();m.retire(&a).unwrap();
        let b=m.start("actor-a").unwrap();m.allocate(&b,8).unwrap();
        assert_eq!(m.retire(&a),Err(Denial::StaleHandle));
        assert_eq!(m.charged_bytes(),8);
    }
    #[test] fn actor_count_limit_and_retirement(){
        let mut m=TenantBudget::new("tenant-a",64,32,1).unwrap();
        let a=m.start("actor-a").unwrap();
        assert_eq!(m.start("actor-b"),Err(Denial::TooManyActors));
        m.retire(&a).unwrap();assert!(m.start("actor-b").is_ok());
    }
    #[test] fn tenant_v1_ids_are_distinct_and_not_actor_names() {
        for id in ["A","0","Tenant_42","tenant_", &format!("X{}", "x".repeat(127))] {
            let mut m=TenantBudget::new(id,64,32,1).unwrap();
            assert!(m.start("actor-a").is_ok());
        }
        let mut upper=TenantBudget::new("Tenant_42",64,32,1).unwrap();
        let a=upper.start("actor-a").unwrap();
        let mut lower=TenantBudget::new("tenant_42",64,32,1).unwrap();
        lower.start("actor-a").unwrap();
        assert_eq!(lower.allocate(&a,1),Err(Denial::StaleHandle));
        assert_eq!(upper.start("Actor_A"),Err(Denial::InvalidActor));
    }
    #[test] fn separate_budget_instances_do_not_accept_foreign_same_tenant_handle() {
        let mut first=TenantBudget::new("Tenant_42",64,32,1).unwrap();
        let a=first.start("actor-a").unwrap();
        first.allocate(&a,8).unwrap();
        let mut second=TenantBudget::new("Tenant_42",64,32,1).unwrap();
        let b=second.start("actor-a").unwrap();
        assert_eq!(a.generation(),b.generation());
        assert_ne!(a.instance,b.instance);
        assert_eq!(second.allocate(&a,8),Err(Denial::StaleHandle));
        assert_eq!(first.allocate(&b,8),Err(Denial::StaleHandle));
        assert_eq!(second.retire(&a),Err(Denial::StaleHandle));
        assert_eq!(first.retire(&b),Err(Denial::StaleHandle));
        assert_eq!(first.charged_bytes(),8);
        assert_eq!(second.charged_bytes(),0);
        assert_eq!(second.allocate(&b,8),Ok(Ref32(1)));
    }
    #[test] fn reconstructed_budget_does_not_revalidate_old_handle() {
        let previous={
            let mut first=TenantBudget::new("tenant-a",64,32,1).unwrap();
            first.start("actor-a").unwrap()
        };
        let mut next=TenantBudget::new("tenant-a",64,32,1).unwrap();
        let current=next.start("actor-a").unwrap();
        assert_eq!(previous.generation(),current.generation());
        assert_eq!(next.allocate(&previous,8),Err(Denial::StaleHandle));
        assert_eq!(next.retire(&previous),Err(Denial::StaleHandle));
        assert_eq!(next.allocate(&current,8),Ok(Ref32(1)));
    }
    #[test] fn retired_identity_history_is_bounded_without_eviction(){
        let mut m=TenantBudget::with_actor_identity_limit("tenant-a",64,32,1,2).unwrap();
        let a=m.start("actor-a").unwrap();
        assert_eq!(m.retire(&a),Ok(0));
        let b=m.start("actor-b").unwrap();
        assert_eq!(m.retire(&b),Ok(0));
        for _ in 0..8 {
            assert_eq!(m.start("actor-c"),Err(Denial::ActorIdentityQuota));
            assert_eq!(m.live_actors(),0);
            assert_eq!(m.charged_bytes(),0);
            assert_eq!(m.last_generation.len(),2);
        }
        let fresh=m.start("actor-a").unwrap();
        assert_eq!(fresh.generation(),a.generation()+1);
        assert_eq!(m.allocate(&a,8),Err(Denial::StaleHandle));
        assert_eq!(m.allocate(&fresh,8),Ok(Ref32(1)));
        assert_eq!(m.retire(&a),Err(Denial::StaleHandle));
        assert_eq!(m.retire(&fresh),Ok(8));
        assert_eq!(m.start("actor-c"),Err(Denial::ActorIdentityQuota));
        assert_eq!(m.last_generation.len(),2);
    }

    #[test] fn explicit_generation_admission_shares_history_bound(){
        let mut m=TenantBudget::with_actor_identity_limit("tenant-a",64,32,1,1).unwrap();
        let a=m.start_at_generation("actor-a",7).unwrap();
        assert_eq!(m.retire(&a),Ok(0));
        assert_eq!(m.start_at_generation("actor-b",9),Err(Denial::ActorIdentityQuota));
        assert_eq!(m.start_at_generation("actor-a",7),Err(Denial::StaleHandle));
        let fresh=m.start_at_generation("actor-a",8).unwrap();
        assert_eq!(fresh.generation(),8);
        assert_eq!(m.last_generation.len(),1);
    }

    #[test] fn identity_limit_must_cover_live_capacity_and_be_bounded(){
        for limit in [0,1,MAX_ACTOR_IDENTITIES+1,usize::MAX] {
            assert!(matches!(TenantBudget::with_actor_identity_limit("tenant-a",64,32,2,limit),
                Err(Denial::InvalidLimit)));
        }
        assert!(TenantBudget::with_actor_identity_limit("tenant-a",64,32,2,2).is_ok());
    }

    #[test] fn tenant_v1_denies_noncanonical_pathlike_and_unicode_ids() {
        for id in ["","../tenant","tenant/a"," tenant","tenant ","T\n","é",
            &"x".repeat(129)] {
            assert!(TenantBudget::new(id,64,32,1).is_err(),"{id:?}");
        }
    }

}
