# AttoCell

AttoCell explores adaptive computational cells built on [AttoLang](https://github.com/atto-lang) actors. A cell observes the messages it handles and can request a typed behavior change through [AttoMorph](https://github.com/atto-biology/atto-morph). [AttoAutomata](https://github.com/atto-biology/atto-automata) provides deterministic local-rule simulations for future experiments with groups of cells.

## Status

The first AttoLang implementation consists of an [adaptive actor](src/cell.atto) and a [deterministic policy](src/policy.atto). It imports the AttoMorph transition module. One actor owns the role snapshot and both observation counters. Its mailbox serializes observation, evaluation, and reversal.

## Behavior

| Workload or event | Reference behavior |
| --- | --- |
| Numerical observations dominate at evaluation | Request analyst specialization if the cell is a generalist. |
| Textual observations dominate at evaluation | Request observer specialization if the cell is a generalist. |
| Observation counts tie | Keep the current behavior. |
| An observation counter reaches 255 | Saturate the counter. |
| A requested morph fails | Keep the accumulated observations. |
| A specialized cell receives a generalize request | Reverse the morph and keep the accumulated observations. |

| Integer message | Action |
| --- | --- |
| `1`, `2` | Record a numerical or textual observation and return that counter. |
| `3 + budget` | Evaluate specialization with the supplied nonnegative budget. Return the current role or an AttoMorph rejection code. |
| `0` | Return to generalist and report the role. |
| `-1`, `-2`, `-3`, `-4` | Read the role, numerical count, textual count, or epoch, respectively. |
| `-5` | Close the actor. |

Roles are `0` (generalist), `1` (analyst), and `2` (observer). A specialist stays in its role until a generalize request. The controller chooses when to evaluate the accumulated workload.

## Run the AttoLang guests

Set `ATTO_JAVA` to the [Java/GraalVM AttoLang launcher](https://github.com/atto-lang/atto-source.java). Use a sibling [AttoMorph checkout](https://github.com/atto-biology/atto-morph) with the tested revision available locally. Run from this repository:

```sh
work=$(mktemp -d)
git -C ../atto-morph show 4495f7e0b6616d064a0027bbc3b962f57330f203:src/morph.atto > "$work/morph.atto"
cp src/policy.atto "$work/"
cp tests/policy.atto "$work/policy-test.atto"
cat src/cell.atto tests/cell.atto > "$work/cell-test.atto"
"$ATTO_JAVA" --allow-import="$work" "$work/policy-test.atto"
"$ATTO_JAVA" --allow-import="$work" "$work/cell-test.atto"
```

The policy guest checks all **256** eight-observation histories and exits 0. The actor guest prints `0, 1, 1, 0, 2, -8, 2, 1, 0, 1, 1, 2, 3, 1, 0, 2, 3`, one value per line. It verifies ties, stable counters and epoch after budget rejection, and the transition from analyst through generalist to observer.

## Proposed actor contract

- Apply a specialization through a declared, typed AttoMorph transition. Keep the actor ID stable and preserve capability and ownership rules.
- Plan for a garbage-collector-free, ahead-of-time compiled execution path. Give each cell explicit CPU, memory, and mailbox limits.
- For simulated reproduction, reserve child resources before spawning and enforce a population limit. Account for parent and child resources in the same budget model.
- Make observation traces replayable. Record the workload, starting state, policy version, and seed when a policy uses randomness.

## Milestones

1. Qualify the guest on a native AOT backend. Use typed mailbox messages as backend support becomes available.
2. Verify resource accounting for differentiation, reproduction, and deterministic multicell experiments.
3. Qualify the same guest fixtures across the eight target AttoLang backends and add profiler, coverage, and debugger integration. [Conformance guidance](https://github.com/atto-biology/.github)

## Autonomous differentiation (experimental)

The separate [AutoMorphCell actor](src/autonomous.atto) evaluates every eight accepted numerical/textual observations, without an external evaluate message. Each disjoint window has a two-vote minimum margin; ties preserve the role. An opposing majority first generalizes a specialist, and a subsequent window can specialize again. The actor retains its identity and uses the existing bounded AttoMorph preparation operation with budget 1. Each full window is consumed even after a rejected migration; the prior snapshot remains published. This is deterministic workload adaptation, not learned neural weights or runtime code generation.

Messages 1 and 2 record observations and return the current role (or migration rejection on the eighth observation); -1 reads role, -4 reads epoch, -5 closes. Other messages return -1 without modifying the window. The existing AdaptiveCell protocol is unchanged.

Using the temporary work directory and pinned dependency from the existing instructions:

```sh
cp src/policy.atto "$work/"
cp tests/autonomous-policy.atto "$work/autonomous-policy.atto"
cat src/autonomous.atto tests/autonomous-actor.atto > "$work/autonomous-actor.atto"
"$ATTO_JAVA" --allow-import="$work" "$work/autonomous-policy.atto"
"$ATTO_JAVA" --allow-import="$work" "$work/autonomous-actor.atto"
```

The actor trace is expected to return seven zeros, role 1, epoch 1, seven role-1 values, role 0, seven zeros, role 2, epoch 3 (26 outputs). Execution and backend parity must be independently qualified; this is not a CI receipt.

## Scalar policy admission

The public policy functions reject noncanonical snapshots, out-of-domain observation counters and negative specialization budgets before no-op shortcuts. `cell_observe` accepts only 0–255 and saturates at 255; invalid inputs return -1. Valid controller-driven actor traces are unchanged. The policy guest adds explicit invalid-input and valid no-op controls.

## Bounded population reservation (experimental)

`src/population.atto` models a fixed 64-slot population with at most one pending reservation. Reserve, commit, cancel and retire require the current epoch; each successful action advances it. Rejected actions preserve the published snapshot if the serialized owner commits only nonnegative results. Reserving at epoch 65534 or later is forbidden so a valid reservation always has a terminal operation available. The guest covers all 65 live-count values, replay, capacity and epoch exhaustion. This is a scalar accounting model, not actual actor creation or authenticated per-child retirement. Runtime integration must bind a reservation to one real child and release it only after confirmed termination.

### Population formal model

`z3 -T:30 proofs/population.smt2` must return ten UNSAT counterexample results and five SAT controls. The abstract model covers inductive validity, occupied capacity, operation-specific conservation, epoch progress, stale requests, publication after rejection, and terminal reservation headroom. It models a serialized ledger over mathematical integers; it is not a refinement proof of the Atto implementation, a per-child authentication proof, or a proof of actual runtime allocation/reclamation. The independent Atto guest suite is still required.

## Canonical morph dependency

The vendored module matches AttoMorph source blob `c852af5f41b26d350d90cfcc70a33cdbdd855d5f` at commit `4495f7e0b6616d064a0027bbc3b962f57330f203`. JVM qualification verifies the blob. Policy admission delegates to upstream `morph_valid`.

### Real child-handle integration guest

The `tests/child-handle-lifecycle.atto` guest owns two concrete AutoMorphCell handles in a trusted routine. It reserves separate logical slots, waits for readiness, drives independent workload specialization, observes logical completion of one actor while the other remains responsive, and waits for both to finish. Slots remain retiring after `get_done()`: this observation does not independently prove physical resource reclamation. The test does not claim authenticated remote events, automatic spawning by a population supervisor, or reusable physical capacity.
