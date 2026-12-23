# Rust oracle conventions across the org

Every code repository in `atto-biology` carries a small dependency-free Rust
crate under `rust/` that re-implements the repository's core `.atto`
semantics as a second, independently testable authority. This document records
the conventions those crates follow, so that new repositories (and new
functions in existing ones) land the same shape.

## Purpose

The `.atto` guest sources are the primary authority; the JVM backend executes
them in CI. The Rust oracle exists so that:

- regressions in a guest contract can be caught without a JVM,
- guards, error precedences and boundary values are pinned by executable
  assertions, and
- a change of arithmetic shape in the guest (e.g. replacing a hand-rolled
  bounded division with a host operator) breaks the oracle even when the guest
  still passes its own tests.

The oracle is an authority of *conformance*, not a second implementation
target: nothing in production depends on it, and it never replaces the guest
sources.

## Layout

- One crate per repository, under `rust/<repo>-oracle/`
  (`rust/morph-oracle`, `rust/cell-oracle`, `rust/automata-oracle`).
- `Cargo.toml` with **no dependencies** — std-only keeps `Cargo.lock` trivial
  and `--locked` meaningful in CI.
- `Cargo.lock` is committed; CI runs `cargo test --locked`.
- A crate-local `.gitignore` containing `target/`.
- Integration tests in `tests/oracle.rs`; library modules in `src/` split
  one-per-guest-file (e.g. `src/ring.rs` mirrors `src/ring.atto`) when the
  sources are large enough to warrant it.
- A documentation page `docs/rust-oracle.md` in the repository, and a workflow
  `.github/workflows/rust-oracle.yml` that runs the tests on
  `ubuntu-24.04` with `dtolnay/rust-toolchain@stable`, requires the
  `test result: ok` line, and echoes a repository sentinel
  (`MORPH_ORACLE_GREEN`, `CELL_ORACLE_GREEN`, `AUTOMATA_ORACLE_GREEN`).

## Porting rules

- **One-for-one**: each `.atto` function maps to one Rust function with the
  same name, the same guards and the same error values. Guard order is part of
  the contract and is preserved exactly (error precedence chains included).
- **Arithmetic shape is preserved**: hand-rolled arithmetic in the guest
  (bounded division, division-free forms) is reproduced the same way, not
  replaced by host operators.
- **Boundary cases are first-class tests**: every guard is tested on both
  sides, plus the exact boundary (e.g. `acyclic_life(256) == 0` because that
  layer guards only `< 0` / `> 65535`).
- **Full-domain sweeps** are used where the domain is small (256 ring states,
  65536 life words): an independent reference implementation (bit
  decomposition, neighbour counting) is checked against the port across the
  whole domain.
- **Hand-computed vectors are verified before being trusted**: a guest vector
  written by hand is checked against the oracle (and vice versa) before both
  are pinned.

## Adding a new contract

When a new `.atto` function lands:

1. Port it into the repository's oracle crate in the same change.
2. Pin it with at least one boundary test and one in-domain vector.
3. Extend `docs/rust-oracle.md`'s coverage list.
4. No new workflow and no new dependency — the existing `rust-oracle.yml`
  picks it up.

Repositories without executable `.atto` semantics (like this one) carry no
crate; this document is the convention's home until a fourth code repository
exists.