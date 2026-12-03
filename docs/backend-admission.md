# Backend admission audit

This audit replayed the pinned compiler revisions against the original source and test fixtures on 2026-12-03. A compiler rejection provides an admission result. Parity requires a generated guest to run the relevant corpus and return the expected result.

| Guest | Backend | Observed result |
| --- | --- | --- |
| Acyclic ring and Life | JavaScript `d879ca4` | Generated ESM ran and returned `0n`. Direct and serialized IR emission produced the same ESM. |
| Original ring and multi-generation run | JavaScript `d879ca4` | IR and direct ESM compilation rejected the recursive call graph. |
| Original Life | JavaScript `d879ca4` | IR and direct ESM compilation reported `LOCAL_BRANCH_SCOPE_UNSUPPORTED` at line 100, column 13. |
| Acyclic ring and Life | Forge `a0cbe57` | The scalar control emitted assembly. The unchanged 128-check guest stopped at parser byte 420. |
| Acyclic ring and Life | Cranelift `576a487` | The scalar control ran and returned 0. The unchanged 128-check guest stopped at parser byte 273. |
| Acyclic ring and Life | .NET NativeAOT | The original corpus exceeded the per-function CFG budget. The subsequent bounded harness retained all 128 assertions and qualified in [PR #13](https://github.com/atto-biology/atto-automata/pull/13). |

The JavaScript admission mode checks all three original fixtures independently and runs the acyclic positive control. The strict parity command fails when a compiler rejects a fixture. [JavaScript candidate](https://github.com/atto-biology/atto-automata/pull/9)

The unresolved native candidate isolates the pinned Forge and Cranelift jobs from the Rust and .NET workflows on `main`. A native success receipt requires a successful process exit and output `0`. The exit check was exercised with exit codes 0, 42, and 124 after printing `0`, and with exit 0 after printing an incorrect result. [Native candidate](https://github.com/atto-biology/atto-automata/pull/12)
