#![cfg(unix)]
use atto_borrow_checker::actor_state_guard_v1::Mode;
use atto_borrow_checker::actor_state_runtime_v1::RuntimeError;
use atto_runtime_host::authenticated_state::{AdmissionError, AuthenticatedGuardedState};
use atto_runtime_host::supervisor_epoch::{EpochError, FencedTenantBudget};
use atto_runtime_host::{ActorHandle, Denial};
use ed25519_dalek::{Signer, SigningKey};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Barrier};
use std::thread;
use std::time::Duration;

static NEXT: AtomicU64 = AtomicU64::new(1);

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        use std::os::unix::fs::DirBuilderExt;
        let seq = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "atto-auth-guard-{}-{seq}",
            std::process::id()
        ));
        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700);
        builder.create(&path).expect("private directory");
        Self(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn signing_key() -> SigningKey {
    SigningKey::from_bytes(&[5; 32])
}

fn signed(actor: &str, generation: u64, from: u64, until: u64) -> String {
    let payload = format!(
        "attoepoch1.epoch-a.Tenant_42.{actor}.{generation}.{from}.{until}"
    );
    let sig = signing_key().sign(payload.as_bytes());
    let hex = sig
        .to_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("{payload}.{hex}")
}

fn supervised(root: &Temp) -> FencedTenantBudget {
    FencedTenantBudget::open_supervised(
        &root.0,
        "Tenant_42",
        64 * 1024,
        32 * 1024,
        10,
        "epoch-a",
        signing_key().verifying_key().to_bytes(),
    )
    .expect("signed-supervisor mode")
}

fn activate(budget: &mut FencedTenantBudget, name: &str) -> ActorHandle {
    budget
        .start_verified(name, &signed(name, 1, 100, 200), 1, 110)
        .expect("trusted signed activation")
}

fn denied<T>(result: Result<T, AdmissionError>, expected: AdmissionError) {
    match result {
        Err(actual) => assert_eq!(actual, expected),
        Ok(_) => panic!("unexpected admission"),
    }
}

#[test]
fn five_message_counter_with_signed_supervisor_and_opaque_actor_handle() {
    let root = Temp::new();
    let mut budget = supervised(&root);
    let actor = activate(&mut budget, "counter");
    let state = AuthenticatedGuardedState::new(budget, 0_i64).unwrap();
    let mut totals = Vec::new();
    for increment in 1..=5 {
        let _request = state.request(&actor, Mode::Write).unwrap();
        let lease = state.admit_ready().unwrap().pop().unwrap();
        totals.push(
            state
                .execute_write(lease, |value| {
                    *value += increment;
                    *value
                })
                .unwrap(),
        );
    }
    assert_eq!(totals, vec![1, 3, 6, 10, 15]);
    assert_eq!(state.active_count(), Ok(0));
}

#[test]
fn real_parallel_readers_and_fifo_writer_no_barging() {
    let root = Temp::new();
    let mut budget = supervised(&root);
    let alice = activate(&mut budget, "actor-alice");
    let bob = activate(&mut budget, "actor-bob");
    let carol = activate(&mut budget, "actor-carol");
    let dave = activate(&mut budget, "actor-dave");
    let state = Arc::new(AuthenticatedGuardedState::new(budget, 41_i64).unwrap());

    let _a = state.request(&alice, Mode::Read).unwrap();
    let _b = state.request(&bob, Mode::Read).unwrap();
    let mut leases = state.admit_ready().unwrap();
    assert_eq!(leases.len(), 2);
    let first = leases.remove(0);
    let second = leases.remove(0);
    let barrier = Arc::new(Barrier::new(3));
    let (tx, rx) = mpsc::channel();

    // Dispatch one physical reader first, then enter the second reader while
    // the first still holds its RwLock guard. The separate epoch preflight
    // deliberately returns Busy on simultaneous admission contention; it
    // must be retried by the scheduler, not treated as a read conflict.
    let first_state = Arc::clone(&state);
    let first_barrier = Arc::clone(&barrier);
    let first_tx = tx.clone();
    let first_worker = thread::spawn(move || {
        first_state
            .execute_read(first, |value| {
                first_tx.send(()).unwrap();
                first_barrier.wait();
                *value
            })
            .unwrap()
    });
    rx.recv_timeout(Duration::from_secs(10)).unwrap();

    let second_state = Arc::clone(&state);
    let second_barrier = Arc::clone(&barrier);
    let second_worker = thread::spawn(move || {
        second_state
            .execute_read(second, |value| {
                tx.send(()).unwrap();
                second_barrier.wait();
                *value
            })
            .unwrap()
    });
    rx.recv_timeout(Duration::from_secs(10)).unwrap();
    let workers = vec![first_worker, second_worker];

    let _c = state.request(&carol, Mode::Write).unwrap();
    let _d = state.request(&dave, Mode::Read).unwrap();
    assert!(state.admit_ready().unwrap().is_empty());

    barrier.wait();
    for worker in workers {
        assert_eq!(worker.join().unwrap(), 41);
    }
    let writer = state.admit_ready().unwrap();
    assert_eq!(writer.len(), 1);
    assert_eq!(
        state.execute_write(writer.into_iter().next().unwrap(), |value| {
            *value += 1;
            *value
        }),
        Ok(42)
    );
    let reader = state.admit_ready().unwrap();
    assert_eq!(reader.len(), 1);
    assert_eq!(
        state.execute_read(reader.into_iter().next().unwrap(), |value| *value),
        Ok(42)
    );
}

#[test]
fn carrier_admission_never_waits_on_a_locked_durable_epoch_file() {
    use fs2::FileExt;
    use std::fs::OpenOptions;
    use std::time::Instant;

    let root = Temp::new();
    let mut budget = supervised(&root);
    let actor = activate(&mut budget, "actor-alice");
    let state = AuthenticatedGuardedState::new(budget, 0_i64).unwrap();

    // An independent descriptor simulates the next supervisor holding the
    // advisory epoch lock. A shared/normal lock would park this carrier.
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .open(root.0.join("Tenant_42.lock"))
        .unwrap();
    FileExt::lock_exclusive(&lock).unwrap();
    let start = Instant::now();
    denied(
        state.request(&actor, Mode::Read),
        AdmissionError::Epoch(EpochError::Busy),
    );
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "carrier should never wait on a durable supervisor lock"
    );
    FileExt::unlock(&lock).unwrap();

    let _request = state.request(&actor, Mode::Read).unwrap();
    let scope = state.admit_ready().unwrap().pop().unwrap();
    assert_eq!(state.execute_read(scope, |value| *value), Ok(0));
}

#[test]
fn foreign_budget_instance_cannot_claim_state_even_with_valid_signed_permit() {
    let first_root = Temp::new();
    let second_root = Temp::new();
    let mut first = supervised(&first_root);
    let local = activate(&mut first, "actor-alice");
    let mut foreign_budget = supervised(&second_root);
    let foreign = activate(&mut foreign_budget, "actor-alice");
    assert_eq!(local.generation(), foreign.generation());
    let state = AuthenticatedGuardedState::new(first, 10_i64).unwrap();
    denied(
        state.request(&foreign, Mode::Read),
        AdmissionError::Epoch(EpochError::Budget(Denial::StaleHandle)),
    );
    assert!(state.request(&local, Mode::Read).is_ok());
}

#[test]
fn unsupervised_legacy_budget_is_not_shared_state_authority() {
    let root = Temp::new();
    let mut budget = FencedTenantBudget::open(&root.0, "Tenant_42", 64 * 1024, 32 * 1024, 2)
        .unwrap();
    let legacy = budget.start("actor-alice").unwrap();
    assert!(budget.validate_active_actor(&legacy).is_ok());
    denied(
        AuthenticatedGuardedState::new(budget, 0_i64),
        AdmissionError::Epoch(EpochError::SupervisorRequired),
    );
}

#[test]
fn expired_or_wrong_generation_signed_permit_never_mints_actor_handle() {
    let root = Temp::new();
    let mut budget = supervised(&root);
    assert!(matches!(
        budget.start_verified("actor-alice", &signed("actor-alice", 1, 100, 200), 1, 200),
        Err(EpochError::Expired)
    ));
    assert!(matches!(
        budget.start_verified("actor-alice", &signed("actor-alice", 1, 100, 200), 2, 110),
        Err(EpochError::StaleGeneration)
    ));
    let valid = activate(&mut budget, "actor-alice");
    assert_eq!(budget.validate_active_actor(&valid), Ok(()));
}

#[test]
fn stale_retired_actor_handle_cannot_request_or_execute_state() {
    let root = Temp::new();
    let mut budget = supervised(&root);
    let old = activate(&mut budget, "actor-alice");
    budget.retire(&old).unwrap();
    let state = AuthenticatedGuardedState::new(budget, 3_i64).unwrap();
    denied(
        state.request(&old, Mode::Read),
        AdmissionError::Epoch(EpochError::Budget(Denial::StaleHandle)),
    );
}

#[test]
fn cancellation_and_reentrancy_are_fenced_by_unforgeable_request_token() {
    let root = Temp::new();
    let mut budget = supervised(&root);
    let a = activate(&mut budget, "actor-alice");
    let b = activate(&mut budget, "actor-bob");
    let state = AuthenticatedGuardedState::new(budget, 0_i64).unwrap();
    let _writer = state.request(&a, Mode::Write).unwrap();
    let live = state.admit_ready().unwrap().pop().unwrap();
    denied(state.request(&a, Mode::Read), AdmissionError::Reentrant);
    let waiting = state.request(&b, Mode::Read).unwrap();
    assert_eq!(state.pending_count(), Ok(1));
    state.cancel_pending(waiting).unwrap();
    assert_eq!(state.pending_count(), Ok(0));
    assert_eq!(state.execute_write(live, |value| { *value += 5; *value }), Ok(5));
    assert!(state.admit_ready().unwrap().is_empty());
}

#[test]
fn borrowed_read_capability_cannot_escalate_to_write() {
    let root = Temp::new();
    let mut budget = supervised(&root);
    let actor = activate(&mut budget, "actor-alice");
    let state = AuthenticatedGuardedState::new(budget, 8_i64).unwrap();
    let _ticket = state.request(&actor, Mode::Read).unwrap();
    let lease = state.admit_ready().unwrap().pop().unwrap();
    assert_eq!(
        state.execute_write(lease, |value| *value = 77),
        Err(AdmissionError::Guard(RuntimeError::WrongMode))
    );
    let _ticket = state.request(&actor, Mode::Read).unwrap();
    let lease = state.admit_ready().unwrap().pop().unwrap();
    assert_eq!(state.execute_read(lease, |value| *value), Ok(8));
}

#[test]
fn supervisor_restart_denies_new_admission_and_waits_for_physical_quiescence() {
    let root = Temp::new();
    let mut budget = supervised(&root);
    let a = activate(&mut budget, "actor-alice");
    let b = activate(&mut budget, "actor-bob");
    let state = Arc::new(AuthenticatedGuardedState::new(budget, 111_i64).unwrap());
    let _ticket = state.request(&a, Mode::Read).unwrap();
    let lease = state.admit_ready().unwrap().pop().unwrap();

    let barrier = Arc::new(Barrier::new(2));
    let (tx, rx) = mpsc::channel();
    let worker_state = Arc::clone(&state);
    let worker_barrier = Arc::clone(&barrier);
    let worker = thread::spawn(move || {
        worker_state
            .execute_read(lease, |value| {
                tx.send(()).unwrap();
                worker_barrier.wait();
                *value
            })
            .unwrap()
    });
    rx.recv_timeout(Duration::from_secs(10)).unwrap();

    // Independent host incarnation advances durable epoch on the same root.
    let restarted = supervised(&root);
    assert_eq!(restarted.supervisor_epoch(), 2);
    denied(
        state.request(&b, Mode::Write),
        AdmissionError::Epoch(EpochError::StaleEpoch),
    );
    assert_eq!(state.may_reclaim(), Ok(false));
    barrier.wait();
    assert_eq!(worker.join().unwrap(), 111);
    assert_eq!(state.may_reclaim(), Ok(true));
}

#[test]
fn queued_writer_is_dropped_when_durable_supervisor_epoch_changes() {
    let root = Temp::new();
    let mut budget = supervised(&root);
    let a = activate(&mut budget, "actor-alice");
    let b = activate(&mut budget, "actor-bob");
    let state = AuthenticatedGuardedState::new(budget, 2_i64).unwrap();
    let _first = state.request(&a, Mode::Read).unwrap();
    let lease = state.admit_ready().unwrap().pop().unwrap();
    let _second = state.request(&b, Mode::Write).unwrap();
    assert_eq!(state.pending_count(), Ok(1));

    let _restarted = supervised(&root);
    denied(
        state.admit_ready(),
        AdmissionError::Epoch(EpochError::StaleEpoch),
    );
    assert_eq!(state.pending_count(), Ok(0));
    assert_eq!(state.may_reclaim(), Ok(false));
    drop(lease);
    assert_eq!(state.may_reclaim(), Ok(true));
}

#[test]
fn stop_cannot_reclaim_while_native_read_is_still_executing() {
    let root = Temp::new();
    let mut budget = supervised(&root);
    let a = activate(&mut budget, "actor-alice");
    let state = Arc::new(AuthenticatedGuardedState::new(budget, 21_i64).unwrap());
    let _ticket = state.request(&a, Mode::Read).unwrap();
    let lease = state.admit_ready().unwrap().pop().unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let (tx, rx) = mpsc::channel();
    let reader_state = Arc::clone(&state);
    let reader_barrier = Arc::clone(&barrier);
    let reader = thread::spawn(move || {
        reader_state
            .execute_read(lease, |value| {
                tx.send(()).unwrap();
                reader_barrier.wait();
                *value
            })
            .unwrap()
    });
    rx.recv_timeout(Duration::from_secs(10)).unwrap();
    state.retire_region(2).unwrap();
    assert_eq!(state.may_reclaim(), Ok(false));
    barrier.wait();
    assert_eq!(reader.join().unwrap(), 21);
    assert_eq!(state.may_reclaim(), Ok(true));
}

#[test]
fn panic_releases_scope_but_poisoned_physical_state_fails_closed() {
    let root = Temp::new();
    let mut budget = supervised(&root);
    let a = activate(&mut budget, "actor-alice");
    let b = activate(&mut budget, "actor-bob");
    let state = AuthenticatedGuardedState::new(budget, 2_i64).unwrap();
    let _ticket = state.request(&a, Mode::Write).unwrap();
    let lease = state.admit_ready().unwrap().pop().unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _: Result<(), AdmissionError> = state.execute_write(lease, |_| panic!("forced"));
    }));
    assert!(result.is_err());
    assert_eq!(state.active_count(), Ok(0));
    let _ticket = state.request(&b, Mode::Read).unwrap();
    let lease = state.admit_ready().unwrap().pop().unwrap();
    assert_eq!(
        state.execute_read(lease, |value| *value),
        Err(AdmissionError::Guard(RuntimeError::Poisoned))
    );
}
