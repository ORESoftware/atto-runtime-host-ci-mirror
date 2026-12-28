# M2: authenticated actor-state guard admission (experimental host adapter)

This PR adds a **trusted-host adapter** to the existing signed-supervisor
\`FencedTenantBudget\` from M1. It does not introduce a second supervisor,
forge a new actor identity, or grant raw shared memory to guest code.

## Trust boundaries

\`AuthenticatedGuardedState<T>::new\` accepts a live \`FencedTenantBudget\`.
The trusted supervisor must first call \`start_verified\` using a valid Ed25519
permit, expected actor generation from its authenticated durable-object
snapshot, and a trusted timestamp. Only the resulting opaque \`ActorHandle\`
is accepted for state admission. This adapter checks that the handle is
still active in the **same tenant budget instance** and durable supervisor
epoch before requests and callback entry. Durable epoch validation uses nonblocking advisory read-lock attempts; lock contention yields a retryable `Busy` result instead of parking the runtime carrier. It mints its own nonzero monotonic
internal actor IDs; numeric IDs and source-facing \`ActorRef\` values are
never accepted as authorization.

The bounded, FIFO \`GuardQueue\` and physically locked
\`GuardedActorRegion<T>\` come from exact unmodified Git blob snapshots of
the reviewed canonical Rust implementation:

- Canonical source: \`ores-truffle-oreslang/atto-borrow-checker.rs\`
- Source PR: #14 (stacked on #13 and #12)
- Canonical source head:
  \`afc287d5169df4e292c482c22032c997050db51d\`
- Logical guard blob: \`1ffdf908baabe50993297073c2161662625a5954\`
- Physical runtime blob: \`8482c95dc727b68e75ccb73a2137dac2dfb0c6da\`
- Vendored snapshot: \`vendor/atto-borrow-checker/\`, path dependency, no
  cross-org private Git checkout token; it must be replaced with a
  published/reviewed dependency once the canonical crate becomes available.

This snapshot carries no general guest execution authority. The hosted
service is optional; the portable AttoLang runtime must remain usable
without \`atto-co\`.

## Scheduling, STOP, and memory

The coordinator uses immutable host-issued \`ActorHandle\` values and
returns non-Clone admission tickets and non-Clone physical leases. The
pending queue follows the same FIFO prefix as the underlying canonical
guard model. Multiple readers can execute in parallel; writers require an
exclusive physical \`RwLock\`. No waiting request blocks an actor carrier
thread: \`admit_ready\` is nonblocking, and \`execute_*\` returns Busy if
the physical guard cannot be acquired.

A stale supervisor epoch causes automatic logical retirement on the next
admission/entry attempt; unadmitted requests are discarded, and outstanding
physical leases keep region backing alive until their callback exits.
Explicit STOP uses \`retire_region\`, and reclamation must honor
\`may_reclaim\`. The actual memory allocation remains owned by the
\`Arc\`; a boolean alone cannot authorize native heap freeing.

## Not yet certified

- There is a validation-to-callback race if a *separate process* advances
  the durable supervisor epoch immediately after a successful entry check.
  A callback already entered may finish while the old backing remains
  pinned. True cross-process fencing needs cooperative cancellation or a
  process-wide quiescence barrier controlled by the supervisor.
- These callbacks are **trusted, bounded Rust operations**, not untrusted
  compiled AttoLang closures; an infinite loop can pin a region. Compiler
  lowering must reject await/select/actor hops and raw alias escape inside
  \`critical-read\`/\`critical-write\`; runtime isolation and cooperative
  checkpoints are still necessary.
- The host reference uses a process-local \`RwLock\`, not tenant hardware
  isolation, memory sandboxing, actual per-actor heap/stack allocation,
  cross-VM serialization, or a multi-node distributed lock.
- Actor budget retirement elsewhere in M1 is not automatically transactionally
  coupled to these regions. STOP/reclamation integration needs to reserve
  backing until all physical native/FFI leases quiesce and avoid refunding
  actor-owned memory prematurely.
- Neither source-defined actor IDs nor supervising an actor inherently
  confers state access authority. All handles must be runtime-issued.
- Validating the original M1 \`start_verified\` permit requires a signed,
  unexpired permit; the adapter itself does not issue one.

## Required next gates

1. Executed exact-head CI with real host concurrency, forged foreign actor
   handles, stale signed permits, queued writer FIFO, STOP during reads and
   cross-process supervisor epoch replacement.
2. Independent review and reconcile the base M0/M1 PRs before merging.
3. Typed-MIR lowering and compiled guest tests for \`state {}\`,
   \`critical-read\` and \`critical-write\`, with separate Java/LLVM/.NET/
   Forge/Wasm evidence. Do not label Rust host tests as guest parity.
4. Production supervisor callback quiescence and epoch cancellation fencing,
   including native pointers, actors with uncooperative loops and quarantine.
