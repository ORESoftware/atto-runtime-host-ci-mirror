# Adaptive computational cells: shared contract

Status: experimental. This is a software architecture, not a biological implementation or a claim of machine learning.

- AttoCell owns observation windows, deterministic role selection and the actor lifecycle. The initial autonomous policy has eight observations per window, a two-vote minimum margin, and no direct specialist-to-specialist transition.
- AttoMorph owns declared state migration and canonical snapshot admission. Actor identity, capability non-escalation, epoch monotonicity and rejection atomicity must survive transitions.
- AttoAutomata owns deterministic topology, synchronous local rules and bounded generation counts. No simulation may implicitly create unbounded actors.
- Native AttoLang implementation only for this initiative; build/test orchestration may use shell. No Python source, runtime dependency or test harness.
- All behavior strategies should be precompiled. No arbitrary generated code or runtime code replacement is required.
- Proposed later work: typed message schemas, per-window budgets, bounded child population, feedback-based policies, fixed-size learned parameters and deterministic replay. Learned policy output must pass the same transition guards as deterministic policy output.

## Qualification

For each backend record exact source and dependency commits, compiler identity, build command, guest output/exit status, resource bounds and whether a runner actually executed. A missing runner or zero-step CI is NOT_EXECUTED. Distinguish interpreted execution, AOT compilation, and a demonstrated garbage-collector-free execution path. Require negative tests before claiming conformance. A test specification or enumerated domain is not an executed receipt, and a bounded check is not a general formal proof.

Track shared fixtures across Java, Rust, LLVM, Forge, Wasm, .NET, Cranelift and JavaScript. Document differences rather than weakening the contract to hide them.
