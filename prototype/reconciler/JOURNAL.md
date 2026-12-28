# Deployment restart/replay reference — roadmap task #93

This code is a **Rust host-only state-machine reference** under
`prototype/reconciler/src/journal.rs`, NOT a deployable control plane.

## Atomic durability contract

A trusted adapter (not included) must authenticate the principal and invoke
`JournaledReconciler::execute(event, durable_append)` under a serialized writer
or equivalent transaction. The callback must persist the complete
`JournalRecord { sequence, event }` **atomically**, durably, and with
integrity/authenticity protections **before** it returns `Ok(())`.
It must never return `Err` after the record has committed.

Only after successful append does the model publish its in-memory deployment
state. An interrupted process must replay the complete, authenticated record
stream, starting at sequence 1, via `JournaledReconciler::replay`.
This rejects missing/reordered/duplicate records, invalid transitions,
changed request payloads, unauthorized tenant mismatches, and stale revision
acknowledgements. Idempotent duplicate submissions do not consume sequence
numbers.

A host must also protect against **truncation of the end of the log**
by persisting an independently authenticated expected tail sequence or durable
commit pointer. Valid prefixes alone are not proof of completeness.
Likewise, this prototype cannot prevent rollback of the *whole* log to an
older valid snapshot without independent monotonic state anchoring.

## Remaining security and functionality blockers

- No filesystem or database storage, atomic fsync/transaction implementation,
  checksum/signature, trusted principal provider, multi-writer consensus, or
  rollback-resistant tail anchor is provided.
- No real builder, artifact byte verification, worker dispatch, worker lease,
  release, network side effect, endpoint, deployment, or recovery occurred.
- Replay *reconstructs desired and observed state*; it does not prove that an
  already dispatched external effect was applied exactly once. A production
  implementation needs generation-fenced, idempotent workers and post-restart
  reconciliation of real observed state.
- `MAX_JOURNAL_RECORDS=4096` is deliberately fail-closed for this bounded
  reference. Production requires independently reviewed checkpoints and log
  compaction, not silent truncation or sequence reset.
- Tenant strings passed as `authenticated_tenant` are a model contract,
  not authentication. Only a trusted service may supply them.
- No source or private artifact may cross organizations without explicit
  authorization of destination and exact snapshot.

## Verification scope

`cargo test --manifest-path prototype/reconciler/Cargo.toml --locked` tests
normal rollout, rollback/stop, append errors, restart replay, duplicate
admission, tenant mismatch, stale worker observations, and forged/gapped logs.

These are **host-reference tests**. They are not proof of isolated tenant
execution, production durability, authorization, signed provenance, or an
AttoLang compiler-generated guest.

## Local filesystem WAL proof-of-concept

The new `src/file_wal.rs` provides `FileWal::open(directory, expected_tail)`
and `FileWal::append(record)`. On Linux, one new, exclusive-create record
file is written for each state-changing event. It fsyncs the file and
directory before the append callback returns; restart opens, validates and
replays exactly the anchored contiguous sequence. No-op/idempotent retries
create no record. Failed writes poison the current writer, and incomplete,
symlinked, unexpected, duplicate or missing entries are rejected.

The tests reopen actual disk files, validate that committed healthy state
survives process destruction, resume a rollback then stop, and reject stale
worker reports, corrupt bytes, missing records, symlinks and competing
stale-writer attempts. They run **host-local** on a runner filesystem.

**Security caveats:** this is not a production journal. It requires a trusted
exclusive directory and single serialized writer; opening the same path from
two processes is not a supported fencing protocol. There is no cryptographic
MAC/signature, identity binding, independent monotonic tail anchor, or
recovery from a partially written record. The caller must provide
`expected_tail` from a separately authenticated, rollback-resistant source.
Using the directory's own file count would silently permit truncation.
A validly re-encoded malicious record could evade the format checks.
Filesystem fsync and power-loss persistence characteristics vary by storage
implementation; tests are not a simulated power-failure certification.

No production database, cloud deployment or artifact registry is connected.
