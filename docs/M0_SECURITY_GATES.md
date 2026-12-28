# Runtime host M0 — explicit security and execution boundary

Roadmap task **#96**, November 8, 2026.

## What the new Rust crate does

Logical 32-bit actor-relative word offsets and fail-atomic quota accounting only; **no** OS isolation, real native heap allocation, virtual-memory reservation, GC inhibition or AOT runtime.

The core library uses fail-closed, bounded, tenant-scoped inputs and includes negative `#[test]` cases. Successful unit tests exercise **only** the named kernel semantics. The existing README remains an architectural statement, not a claim that a service is running.

## Work still needed for production

Integrate with actual actor-private arena and scheduler, enforce generation-fenced real memory accesses and nested tenant/process quotas, run ASan/memory-pressure and compiled .atto guest tests.

## Testing

```sh
cargo test --all-targets --verbose
```

A read-only GitHub Actions workflow checks out the proposed exact PR head before invoking Cargo. Review its **run ID, job, attempt, runner ID, named steps, output and source tree**. A workflow that never receives an executing runner (`steps=[]` or `steps=null`) is `NOT_EXECUTED` and cannot certify this implementation. The CI job is a Rust unit-test gate, not an AttoLang compiler guest, service deployment, payment/authentication proof, or audit attestation.

Independent review, protected `main`, exact-head stepful tests, separate security integration tests, and deployment approval are required before any release. The native AttoLang runtime must remain usable locally without AttoCo cloud dependencies.

## Shared tenant-ID v1 compatibility (2026-11-08)

Tenant ID inputs follow the proposed control-plane deployment contract v1:
`^[A-Za-z0-9][A-Za-z0-9_-]{0,127}(?![\s\S])` (ASCII 1–128 bytes, exact case-sensitive identity).
See the [canonical schema](https://github.com/atto-co/atto-cloud-control-plane.rs/blob/feat/contract-v1-compatibility-20261108/contracts/v1/deployment-intent.schema.json)
and [versioned contract vectors](https://github.com/atto-co/atto-cloud-control-plane.rs/blob/feat/contract-v1-compatibility-20261108/contracts/v1/tenant-id-v1-vectors.json).
Valid examples include `A`, `0`, `Tenant_42`, and a 128-byte ASCII identifier; rejected examples include slashes, whitespace, Unicode, trailing newlines, and 129-byte IDs.
No trimming, case-folding, implicit normalization or alias mapping is permitted.
The service must still bind an **independently authenticated principal** to that exact tenant, rather than treating valid syntax as proof of authority.
This is a **tenant ID-only** change; stricter validators for local package, actor, session, event, request or deployment IDs remain independent.
The host reference alone does not establish deployed service readiness, tenant sandboxing or compiled AttoLang guest parity.

### Exact-head audit: budget-instance fencing

Actor handles now include a monotonic process-local budget instance token in addition to tenant, actor and generation. A same-tenant/same-name/same-generation handle from a different live `TenantBudget` is rejected, including by the retire path. The counter fails closed on `u64` exhaustion. This token **does not** establish a unique generation across independent operating-system processes or machine reboots. A production host MUST bind handles to a trusted, persistent supervisor epoch and isolate native memory with actor-private arenas; these are not implemented here.

Host evidence: run actual exact-head Rust tests for cross-instance/restart replay; do not call them AttoLang guest execution.


## P0 — durable single-host supervisor epochs (host reference only)

\`supervisor_epoch::FencedTenantBudget\` now issues a new epoch for every
local supervisor activation, backed by a protected on-disk append-only journal.
A claim fsyncs the new high-water mark before returning a lease. Every
\`start\`, \`allocate\`, \`retire\` and \`charged_bytes\` call verifies the
current epoch under a cooperating **cross-process advisory filesystem lock**.
A new claimant invalidates the old supervisor's next operation. Rejecting
invalid epochs occurs *before* the guest budget mutation.

The reference requires a trusted, mode-0700 local root on Unix; the root
is supplied by the trusted operator and must not be writable or renameable
by guests. On Windows, epoch-store opening **fails closed** until a verified
ACL and handle-relative implementation is added; the host-reference path
is not a claimed Windows tenant-security boundary. Journals/lockfiles use no-follow opens and exact-inode checks,
deny symlinks/hardlinks, reject missing or truncated/corrupt anchors and
fail closed on incomplete crash writes. Tests cover a second activation,
stale allocations and retires, separate tenants, tampered journal and
unsafe files.

**Do not claim a distributed or production capability from this module.**
An attacker who controls the host storage, trusted parent directories,
process or clock can replace/roll back the entire journal, independently
start a new authority, or bypass the wrapper by calling the raw
\`TenantBudget\` host-reference API. Advisory locks only fence cooperating
processes sharing the same local filesystem; network storage and another
machine must use a separate strongly consistent monotonic authority.
Furthermore this implements *logical quotas*, not native actor-owned
arenas, CFI, tenant processes, deallocation, zero-GC or compiled \`.atto\`
execution. The real runtime must have a single mandatory fenced path,
trusted epoch witnesses, checked lease renewal, and old-epoch
cancellation/heap reclamation with compiler-backed negative fixtures.

**Source:** runtime host PR #1. **Open integration gate:** runtime host issue #2.
