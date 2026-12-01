# AttoCell

AttoCell explores adaptive computational cells built on [AttoLang](https://github.com/atto-lang) actors. A cell observes the messages it handles and can request a typed behavior change through [AttoMorph](https://github.com/atto-biology/atto-morph). [AttoAutomata](https://github.com/atto-biology/atto-automata) provides deterministic local-rule simulations for future experiments with groups of cells.

## Status

This repository contains the design and verification plan. The v0 handoff reports a separately built C++20 reference that specializes a generalist actor using a deterministic workload policy. The reference source and test receipts are pending import.

## Reference behavior

| Workload or event | Reference behavior |
| --- | --- |
| Numerical observations dominate | Request analyst specialization. |
| Textual observations dominate | Request observer specialization. |
| Observation counts tie | Keep the current behavior. |
| An observation counter reaches its limit | Saturate the counter. |
| A requested morph fails | Keep the accumulated observations. |
| A specialized cell returns to generalist | Use the reverse transition. |

The v0 handoff reports that all **256** eight-observation histories over the two observation types passed per build. Learning, cell reproduction, and collective behavior remain research milestones.

## Proposed actor contract

- Apply a specialization through a declared, typed AttoMorph transition. Keep the actor ID stable and preserve capability and ownership rules.
- Plan for a garbage-collector-free, ahead-of-time compiled execution path. Give each cell explicit CPU, memory, and mailbox limits.
- For simulated reproduction, reserve child resources before spawning and enforce a population limit. Account for parent and child resources in the same budget model.
- Make observation traces replayable. Record the workload, starting state, policy version, and seed when a policy uses randomness.

## Milestones

1. Import the reference source, tests, and receipts. Document how to build and replay the policy tests from a checkout.
2. Implement a minimal AttoLang actor cell and verify successful specialization, reversal, and recovery after rejected morphs.
3. Verify resource accounting for differentiation, reproduction, and deterministic multicell experiments.
4. Qualify the same guest fixtures across the eight target AttoLang backends. Add profiler, coverage, and debugger integration as the guest implementation matures. [Conformance guidance](https://github.com/atto-biology/.github)
