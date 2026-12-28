# Experimental epoch-fenced durable mailbox (native Rust host)

This is a **single-machine trusted-host WAL reference**, not a production
actor broker or an AttoLang guest-level durable mailbox. It builds on the
**same** \`LocalEpochAuthority\`, signed Ed25519 supervisor activation,
\`FencedTenantBudget\` and opaque \`ActorHandle\` from M1/M2. It does not
invent another supervisor generation counter.

## Admission and trust boundaries

The sole public constructor is \`DurableMailbox::open_supervised\`. It requires:

- A protected operator-selected mode-0700 directory on Unix.
- A signed-supervisor-configured \`FencedTenantBudget\`, live actor handle
  admitted via \`start_verified\`, matching tenant/actor and **the exact
  authority root**. Passing a bare lease is not a public opening path.
- Each \`enqueue\`, \`acknowledge\` and \`replay_unacknowledged\` call also
  borrows the budget and revalidates that the same opaque actor handle is
  still live. Retirement in the **same epoch** revokes further operations.
- While a journal operation runs, the existing authority's **cross-process
  shared epoch lock** is held through append + file/directory fsync. A new
  owner cannot advance the durable epoch midway through a cooperating
  operation. A separate exclusive per-mailbox lock serializes append/ack
  between cooperating processes.

Stale supervisor epochs and stale actor handles fail closed. The private
journal is never opened via a guest-controlled path. Symlinks, hardlinked
files, unsafe permissions and file identity swaps are denied. There is no
cryptographic protection from the privileged directory owner: CRC32 detects
accidental damage and torn writes, **not** adversarial edits by root.

## WAL v1 protocol

- Header binds the exact tenant and actor identifiers.
- Each length-delimited frame has a kind, admitted supervisor epoch,
  monotonic mailbox ID, 16-byte authenticated-ingress deduplication key,
  bounded payload length, and CRC32.
- \`enqueue(key,payload)\` accepts 1-1024-byte payloads and a nonzero
  **stable ingress key** supplied by the trusted authenticated ingress.
  Repeating the same key and payload returns the original mailbox ID,
  including after an ambiguous result following fsync. Reusing the key with
  different bytes fails.
- \`acknowledge(id)\` is valid only for a pending ID and appends a durable
  ACK. An ACK from an old supervisor epoch is refused; the **new** signed
  supervisor can ACK old unacknowledged messages after replay.
- \`replay_unacknowledged()\` returns remaining entries sorted by durable ID
  across supervisor generations. It never silently promotes ACKed entries.
- Frames are fsynced and their parent directory is fsynced before a success
  response. A fully present frame with a bad checksum or invalid sequence
  fails closed. Only a physically **incomplete trailing frame** is truncated
  during recovery and the repair itself is fsynced.

The WAL is capped at **8 MiB** and a mailbox has at most **4096 pending**
messages (both configurable downwards). This v1 prototype deliberately has
**no compaction**; once the WAL reaches capacity, admission fails closed.
This prevents silent unbounded disk growth while preserving deduplication of
ACKed keys; production compaction needs an atomic snapshot protocol.

## Crash-point matrix

| Boundary | Recovery/host contract |
| --- | --- |
| Before record write | No new record |
| Torn length/body at tail | Retain valid prefix, truncate torn tail, fsync |
| Complete frame written but fsync uncertain | Ingress retries with the **same stable key**; outcome is idempotent |
| After frame and directory fsync but before response | Durable record recovered, identical-key retry returns same ID |
| ACK torn before completion | Replays as unacknowledged |
| Valid ACK fsynced, then crash | No replay of ACKed ID |
| Supervisor epoch claimed on another process | Old lease cannot append, ACK or replay |
| Actor retired without changing supervisor epoch | All mailbox operations are denied |

**Delivery contract: at-least-once for unacknowledged work.** Neither a WAL
ACK nor an application side effect can be atomically committed to an
arbitrary external store by this crate. Host integrations must commit the
effect durably first and then ACK, with an idempotent transactional receiver
or outbox/inbox discipline where exact-once *effects* are needed.

## Verification and limits

Rust unit tests exercise signed actor admission and same-epoch retirement,
stale-owner fencing, malformed root/symlinks, duplicate ingress keys,
torn-length/torn-body corruption, fully corrupt CRC refusal, before/after
fsync ambiguity, ACK recovery, bounded pending/disk admission, and **1,000
signed supervisor epoch rotations** with a second actor processing one
message per epoch. The 1,000-cycle case checks that the first actor retains
exactly one replayable pending message while the sibling ACKs all of its
messages. The exact-head GitHub Actions workflow runs Rust tests in debug
and optimized mode against the pinned private guard snapshots.

This does NOT persist actor heap/stack execution frames, supervise native
guest task carriers, prevent uncooperative guest loops, authenticate remote
nodes, synchronize epochs among multiple machines, or guarantee data
availability under disk corruption/host compromise. A real durable AttoLang
actor service still needs independently authorized durable-object snapshots,
state/effect transaction integration, recovery admission, and per-actor
continuation memory isolation across Java/LLVM/.NET/Forge.
