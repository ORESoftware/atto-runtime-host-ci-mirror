# AttoMorph

AttoMorph defines how an [AttoLang](https://github.com/atto-lang) actor can change its behavior and state while keeping its identity. [AttoCell](https://github.com/atto-biology/atto-cell) uses the transition model to explore workload-driven specialization.

## Status

The first AttoLang implementation has a [pure transition module](src/morph.atto) and a [mailbox-driven actor](src/actor.atto). It supports generalist ↔ analyst and generalist ↔ observer transitions. Each actor keeps the same mailbox reference throughout.

`morph_prepare` returns a complete replacement snapshot on success. The actor publishes it with a single assignment from its serialized receive handler. The snapshot holds a 16-bit epoch, a role, one capability, and a 10-bit payload. Migration doubles the analyst payload, offsets the observer payload by one, and reverses the corresponding transform on return to generalist.

| Rejection | Code |
| --- | --- |
| Invalid snapshot or message encoding | `-1` |
| Wrong actor identity or missing authorization | `-2`, `-3` |
| Stale epoch or exhausted epoch range | `-4`, `-5` |
| Active borrow, suspended continuation, or insufficient budget | `-6`, `-7`, `-8` |
| Capability escalation, undeclared transition, or payload overflow | `-9`, `-10`, `-11` |

Send `4 * expected_epoch + target_role` to request a morph, `-1` to read the current snapshot, or `-2` to close the actor. Output carries the snapshot or rejection code. The actor starts as a generalist at epoch 0 with payload 7 and uses a fixed transition budget. The pure module accepts explicit guard inputs.

## Run the AttoLang guests

Set `ATTO_JAVA` to the launcher for the [Java/GraalVM AttoLang backend](https://github.com/atto-lang/atto-source.java). Run from this repository:

```sh
"$ATTO_JAVA" --allow-import="$PWD" tests/morph.atto
work=$(mktemp -d)
cp src/morph.atto "$work/"
cat src/actor.atto tests/actor.atto > "$work/actor-test.atto"
"$ATTO_JAVA" --allow-import="$work" "$work/actor-test.atto"
```

The actor guest prints `7, 10254, -4, 10254, -10, 10254, 16391, 16391`, one value per line. The stale and undeclared transitions leave the previously published snapshot available.

## Proposed transition contract

1. A request identifies the actor, the expected behavior and epoch, and a declared transition to a destination behavior. The declaration specifies the source and destination state types and the migration between them.
2. Before preparing the migration, the runtime checks authorization, the actor's current epoch, active borrows, suspended continuations, required capabilities, and available resources.
3. The migration prepares and validates destination state within a bounded resource budget. A successful commit publishes the destination behavior, state, and next epoch together under the same actor ID. A failure before commit preserves the original behavior, state, and epoch. A replay using the old epoch cannot apply the transition again.

An actor keeps only capabilities it is authorized to hold. Owned resources must have exactly one owner across a successful migration and remain with their original owner if it fails. The concurrent design must define where a transition takes effect relative to message dispatch, which behavior receives queued messages, and how incompatible messages are handled.

The deployment target is ahead-of-time compilation with a garbage-collector-free execution path. The transition contract must account for temporary migration storage and other resources needed before commit.

## Earlier reference verification

The v0 handoff reports **983,040** transition cases per build, with **216 accepted** and **982,824 rejected**. The checks covered actor identity, authorization, stale epochs, live borrows, suspended continuations, budget limits, capability escalation, overflow, and migration failure. Every rejected case preserved the original actor state in the enumerated domain. Successful cases were also checked against duplicate requests.

## Milestones

1. Extend the scalar snapshot to typed state schemas and real ownership transfer.
2. Model-check identity, ownership, capability monotonicity, and failure atomicity. Include satisfiable controls to check that the proof model admits valid transitions.
3. Specify and test concurrent dispatch, mailbox ordering, and explicit ownership transfer.
4. Run shared AttoLang guest fixtures across the eight target backends. [Conformance guidance](https://github.com/atto-biology/.github)

## Canonical snapshot admission and round-trip guest

`morph_valid(snapshot)` checks scalar snapshot canonicality (range, role, and role-specific payload constraints). `morph_prepare` uses this predicate before admitting a transition. The [round-trip guest](tests/roundtrip.atto) enumerates all 1,024 generalist payloads with both capability states, tests migration boundaries in both directions, and checks stale-epoch rejection and malformed snapshots.

```sh
"$ATTO_JAVA" --allow-import="$PWD" tests/roundtrip.atto
```

This guest describes 2,048 payload/capability input combinations; it is not an executed test receipt or a proof of the full actor runtime.

## Formal scalar transition contract

Run `z3 -T:30 proofs/scalar-morph.smt2`. Expected: six UNSAT counterexample queries (canonicality, epoch advancement, stale replay, capability non-escalation, rejection publication, and declared role graph), then four SAT edge witnesses. The model uses unbounded mathematical integers constrained to the scalar domains; the existing guest tests separately exercise the implementation. Rejection atomicity is by construction of the abstract publication function. This is not refinement verification, a proof of machine arithmetic, concurrent ownership, actual authorization enforcement, or native AOT.
