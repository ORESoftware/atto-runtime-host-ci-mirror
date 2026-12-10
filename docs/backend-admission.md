# Reward-decay backend admission audit

This audit rebuilt the pinned compiler revisions and used the unchanged reward-decay kernel and 128-check corpus on 2026-12-03. The existing LLVM, Wasm, Rust and .NET lanes remain in their current workflow.

| Backend and input | Observed result |
| --- | --- |
| Forge `0522a90`, scalar control | Generated C++ compiled and the executable printed 0. |
| Forge `0522a90`, full corpus | Compiler reported `E_PARSE_LEXICAL` at byte 2036. |
| Forge `0522a90`, first 16-check partition | Compiler reported `E_PARSE_SYNTAX` at byte 148. This is in the unchanged kernel's parameterized routine declaration, before the partitioned checks. |
| Cranelift `0912ba6`, scalar control | The JIT executed and printed 0. |
| Cranelift `0912ba6`, full corpus | Compiler reported an unexpected token at byte 160. |

The partitioner validated the complete original test structure and emitted all eight partitions byte-for-byte as before. It rejected a modified harness with an extra executable statement before writing any output. [Exact native candidate](https://github.com/atto-biology/atto-cell/pull/52) · [Partitioned Forge candidate](https://github.com/atto-biology/atto-cell/pull/59)

Native success receipts now require both a successful process exit and the expected output. The decay and both specialization lanes rejected a process printing `0` before an exit error or timeout. They also rejected an incorrect result from a successful process.
