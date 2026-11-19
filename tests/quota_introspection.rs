//! Tenant/actor quota introspection must preserve the same opaque-handle fences
//! as allocation and retirement. No actual memory arenas are implemented here.
use atto_runtime_host::{Denial, TenantBudget};

fn manager() -> TenantBudget {
    TenantBudget::new("Tenant_42", 64, 32, 3).unwrap()
}

#[test]
fn byte_rounding_and_capacity_agree_for_every_in_bounds_request() {
    for bytes in 1..=32_u64 {
        let mut budget = manager();
        let a = budget.start("worker-a").unwrap();
        budget.allocate(&a, bytes).unwrap();
        let expected = ((bytes + 7) / 8) * 8;
        assert_eq!(budget.actor_charged_bytes(&a), Ok(expected));
        assert_eq!(budget.charged_bytes(), expected);
        assert_eq!(budget.remaining_tenant_bytes(), 64 - expected);
    }
}
#[test]
fn failed_actor_and_tenant_admission_leaves_snapshots_unchanged() {
    let mut budget = manager();
    let a = budget.start("worker-a").unwrap();
    let b = budget.start("worker-b").unwrap();
    budget.allocate(&a, 32).unwrap();
    budget.allocate(&b, 32).unwrap();
    let c = budget.start("worker-c").unwrap();
    let before = (budget.charged_bytes(), budget.remaining_tenant_bytes(),
        budget.actor_charged_bytes(&c));
    assert_eq!(budget.allocate(&c, 1), Err(Denial::TenantQuota));
    assert_eq!(budget.allocate(&a, u64::MAX), Err(Denial::ArithmeticOverflow));
    assert_eq!((budget.charged_bytes(), budget.remaining_tenant_bytes(),
        budget.actor_charged_bytes(&c)), before);
}
#[test]
fn stale_and_foreign_handles_cannot_inspect_new_actor_generation() {
    let mut budget = manager();
    let old = budget.start("worker-a").unwrap();
    budget.allocate(&old, 8).unwrap();
    assert_eq!(budget.retire(&old), Ok(8));
    assert_eq!(budget.actor_charged_bytes(&old), Err(Denial::StaleHandle));
    let new = budget.start("worker-a").unwrap();
    assert_eq!(budget.actor_charged_bytes(&new), Ok(0));
    budget.allocate(&new, 9).unwrap();
    assert_eq!(budget.actor_charged_bytes(&new), Ok(16));
    assert_eq!(budget.actor_charged_bytes(&old), Err(Denial::StaleHandle));
    let mut foreign = manager();
    let same_name = foreign.start("worker-a").unwrap();
    assert_eq!(budget.actor_charged_bytes(&same_name), Err(Denial::StaleHandle));
    assert_eq!(foreign.actor_charged_bytes(&new), Err(Denial::StaleHandle));
}
#[test]
fn zero_allocations_and_invalid_actors_never_produce_charge() {
    let mut budget = manager();
    let a = budget.start("worker-a").unwrap();
    assert_eq!(budget.allocate(&a, 0), Err(Denial::ActorQuota));
    assert_eq!(budget.remaining_tenant_bytes(), 64);
    assert_eq!(budget.actor_charged_bytes(&a), Ok(0));
    assert_eq!(budget.start("../escape"), Err(Denial::InvalidActor));
    assert_eq!(budget.live_actors(), 1);
}

#[test]
fn recycled_actor_generation_never_revalidates_any_old_handle() {
    let mut budget = manager();
    let mut retired = Vec::new();
    for step in 1_u64..=100 {
        let active = budget.start("worker-a").unwrap();
        assert_eq!(active.generation(), step);
        assert_eq!(budget.actor_charged_bytes(&active), Ok(0));
        let bytes = (step % 31) + 1;
        let rounded = ((bytes + 7) / 8) * 8;
        budget.allocate(&active, bytes).unwrap();
        assert_eq!(budget.actor_charged_bytes(&active), Ok(rounded));
        assert_eq!(budget.remaining_tenant_bytes(), 64 - rounded);
        assert_eq!(budget.retire(&active), Ok(rounded));
        assert_eq!(budget.charged_bytes(), 0);
        assert_eq!(budget.remaining_tenant_bytes(), 64);
        retired.push(active);
        for stale in &retired {
            assert_eq!(budget.actor_charged_bytes(stale), Err(Denial::StaleHandle));
            assert_eq!(budget.allocate(stale, 1), Err(Denial::StaleHandle));
        }
    }
    assert_eq!(budget.live_actors(), 0);
}
