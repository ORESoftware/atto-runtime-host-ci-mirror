# Atto Biology

Atto Biology develops biology-inspired computational models for [AttoLang](https://github.com/atto-lang). The projects cover typed actor transitions, workload-driven specialization, and deterministic local-rule simulations.

## Repositories

| Repository | Focus |
| --- | --- |
| [AttoMorph](https://github.com/atto-biology/atto-morph) | Typed actor behavior and state transitions with stable identity and failure-atomic migration. |
| [AttoCell](https://github.com/atto-biology/atto-cell) | Adaptive actor cells with bounded resource use and workload-driven specialization. |
| [AttoAutomata](https://github.com/atto-biology/atto-automata) | Cellular automata, finite-state machines, and reproducible local-rule simulations. |

The [organization profile draft](profile/README.md) introduces all three projects.

## Reference foundation

The v0 handoff reports a standalone C++20 reference tested with GCC 14.2 and Clang 17. Each compiler was run in an optimized configuration and with AddressSanitizer and UndefinedBehaviorSanitizer enabled. The reported totals were **983,040** morph transition cases, **65,536** automata cases, and **256** adaptive histories per configuration, for **4,195,328** enumerated checks across four configurations. The source, tests, and run receipts are pending import.

## Engineering contracts

- Target ahead-of-time compilation and offer a garbage-collector-free execution path. Specify limits for memory, CPU, mailbox occupancy, and simulated population growth.
- Keep actor identity stable through morphs. Type-check migrations, conserve ownership, and preserve actor isolation and capability limits. A pre-commit failure must leave the original actor usable with its original state.
- Make simulations replayable using explicit initial state, rule versions, update and boundary semantics, and seeds where applicable.

## Conformance and contributions

For a behavior change, document the expected observable behavior and include a reproducible fixture with both success and rejection cases where applicable. Compare outputs with an independent reference or canonical vectors. For a solver-backed claim, record the model and solver versions, the obligations and controls, and replay output. Specify which properties and inputs the model covers.

The initial guest qualification target covers Java, Rust, JavaScript, .NET, LLVM, Wasm, Cranelift, and Forge. For each backend, record source and fixture revisions, compiler and runtime versions, build flags, and the results of running the compiled guest. Keep the evidence for reference tests, model proofs, and guest execution traceable to the corresponding claim.

Start design discussions in the repository that owns the behavior. For a cross-repository change, link the related issues and identify the shared contract or fixture affected.
