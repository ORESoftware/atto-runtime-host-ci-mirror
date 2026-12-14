# AttoCo deployment reconciler reference (task #93)

This is a **bounded deterministic in-memory state machine**, intentionally
under `prototype/reconciler/` so that contract PR #1 and stacked #2 can be
reviewed/merged without this branch rewriting their JSON Schema, TypeSpec,
WIT, root Cargo package, or ingress code.

Admission requires an **externally authenticated tenant** equal to the
intent tenant, canonical IDs, a pinned digest, an exact expected revision,
and replay-stable request IDs. A mismatch or stale worker observation fails
closed. Plans are pure values; they do not deploy anything. A healthy
revision can provide a rollback target for a failed subsequent revision.

**NOT IMPLEMENTED:** principal authentication, adapter to the draft v1
contract, artifact byte verification, remote scheduler, durable transaction
journal, revision-preserving restart, real cancellation/revocation, timed
retries, health-check truth, lock-free multi-process concurrency, production
fleet management. Passing host tests is not proof of guest/backend execution.

Integration sequence: review #1/#2 first, parse validated contract under
a trusted principal, durably commit operation + generation before side
effects, issue capability-limited idempotent worker tickets, verify health
and measured artifact bytes, fence stale workers/restarts, and run faults
across crash/restart and multi-tenant races with exact-head CI receipts.
