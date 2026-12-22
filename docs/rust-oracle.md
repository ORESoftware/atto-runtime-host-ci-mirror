# The cell oracle (`rust/cell-oracle`)

`rust/cell-oracle` is a dependency-free Rust crate that re-implements the
core semantics of this repository as a second, independently testable
authority. It exists so that regressions in the `.atto` guest sources can be
caught without a JVM, and so the contracts in `src/policy.atto` and the
vendored `vendor/morph.atto` are pinned by executable assertions.

## What it covers

- **Morph layer** (`src/morph.rs`, ported from `vendor/morph.atto`):
  snapshot packing/unpacking (`morph_snapshot`, `morph_epoch`, `morph_role`,
  `morph_payload`, `morph_can_emit`), validity (`morph_valid`,
  `cell_valid_snapshot` delegates wholesale), the full `morph_prepare`
  error-precedence chain (-1 through -11), `morph_prepare_mail` dispatch
  (message ∈ [0, 262144), `epoch = message / 4`, `target = message % 4`),
  the hand-rolled bounded division `morph_quotient`, and the `MorphActor`
  mailbox semantics.
- **Policy layer** (`src/policy.rs`, ported from `src/policy.atto`):
  `cell_observe`, `cell_generalize`, `cell_specialization`, `cell_evaluate`,
  and `cell_auto_window`, including the exact error-precedence ordering
  (tie-before-budget, target-role-before-budget, retain_emit-not-can_emit on
  successors).

The vendored morph module is kept byte-identical to `atto-morph/src/morph.atto`
(verified at vendor time); `src/morph.rs` points at `vendor/morph.atto` as its
authority.

## What the tests pin

`tests/oracle.rs` mirrors the guest vectors in `tests/policy.atto` and
`tests/autonomous-policy.atto`, plus the vendored morph module's own
contracts:

- the exhaustive `check_histories` / `check_windows` recursions,
- the pinned `MorphActor` mailbox trace
  (`[7, 10254, -4, 10254, -10, 10254, 16391]` for sends `-1,1,1,-1,6,-1,4,-2`
  on snapshot 7),
- every `morph_prepare` error code in isolation, and the successor contract
  (the successor snapshot is built with `retain_emit`, not `can_emit`),
- `morph_quotient` against host division over representative values,
- canonical-word round trips (`snapshot -> epoch/role/payload -> snapshot`),
- `cell_valid_snapshot` exhaustively over `0..=8192` against the morph
  predicate, plus documented boundary words (max valid `536868863`).

## Running it

```sh
cargo test --locked --manifest-path rust/cell-oracle/Cargo.toml
```

CI runs the same command in `.github/workflows/rust-oracle.yml` and requires
the `test result: ok` line, echoing `CELL_ORACLE_GREEN` as the sentinel.

## Conventions

- One-for-one ports: each `.atto` function maps to one Rust function with the
  same name and the same error ordering. Hand-rolled recursion in the guest
  (e.g. bounded division) is reproduced as recursion, not replaced by host
  operators, so the oracle fails if the guest's arithmetic shape changes.
- No dependencies: the crate is std-only, which keeps `Cargo.lock` trivial and
  `--locked` meaningful.
- New guest contracts should get a Rust port and a pinned test in the same
  change, not a follow-up.