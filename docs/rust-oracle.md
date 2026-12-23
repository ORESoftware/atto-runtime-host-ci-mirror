# The automata oracle (`rust/automata-oracle`)

`rust/automata-oracle` is a dependency-free Rust crate that re-implements the
core semantics of this repository as a second, independently testable
authority. It exists so that regressions in the `.atto` guest sources
(`src/ring.atto`, `src/life.atto`, `src/acyclic.atto`) can be caught without
a JVM, and so the cellular-automata contracts are pinned by executable
assertions.

## What it covers

- **Ring layer** (`src/ring.rs`, ported from `src/ring.atto`): the 8-cell ECA
  step (`ring_step`, state and rule guarded to `0..=255`, `-1` otherwise) and
  the iterated run (`ring_run`, with the extra guard `generations <= 64`).
  Bit `i` of the state word is cell `i`, cell 0 is the LSB.
- **Life layer** (`src/life.rs`, ported from `src/life.atto`): Conway B3/S23
  on a 4×4 periodic torus with bit `4*y + x`, `life_step` guarded to
  `0..=65535`, and `life_run` guarded on both the word and
  `generations <= 64`.
- **Acyclic layer** (`src/acyclic.rs`, ported from `src/acyclic.atto`): the
  division-free forms `acyclic_ring` and `acyclic_life`, ported as division-
  free arithmetic as well, so a change of arithmetic shape in the guest breaks
  the oracle. `acyclic_ring` guards `0..=255`; `acyclic_life` guards only
  `< 0` / `> 65535`, which means `256` is a valid input and yields `0`.

## What the tests pin

`tests/oracle.rs` mirrors the guest vectors in `tests/ring.atto`,
`tests/life.atto`, `tests/acyclic.atto` and `tests/run.atto`:

- full-domain sweeps: all 256 ring states against a bit-decomposition
  oracle, all 65536 life words against an independent neighbour-count
  implementation, and acyclic↔ring / acyclic↔life parity across the full
  domains,
- the pinned vectors from the guest tests (`ring_step(16, 90) == 40`,
  `ring_run(16, 90, 2) == 68`, and the error guards `-1` for out-of-range
  inputs),
- the `check_state` composition law from `tests/run.atto` over all 256
  states (zero-generation identity, one-generation agreement with `ring_step`,
  the `run(a, r, 4) == run(run(a, r, 2), r, 2)` splitting law, and the
  absorbing all-0/all-255 rules), extended to additional rules by the new
  `tests/ring-composition.atto` guest vectors
  (`ring_run(16, 30, 4) == 18`, `ring_run(16, 110, 4) == 31`,
  `ring_run(16, 150, 4) == 16`, `ring_run(16, 255, 4) == 255`,
  `ring_run(16, 126, 3) == 254`),
- the documented `acyclic_life(256) == 0` boundary.

## Running it

```sh
cargo test --locked --manifest-path rust/automata-oracle/Cargo.toml
```

CI runs the same command in `.github/workflows/rust-oracle.yml` and requires
the `test result: ok` line, echoing `AUTOMATA_ORACLE_GREEN` as the sentinel.
The new guest test `tests/ring-composition.atto` runs on the pinned JVM
backend in `.github/workflows/ring-composition-guest.yml`.

## Conventions

- One-for-one ports: each `.atto` function maps to one Rust function with the
  same name, the same guards and the same error values. Hand-rolled
  arithmetic in the guest (division-free forms) is reproduced the same way,
  not replaced by host operators.
- No dependencies: the crate is std-only, which keeps `Cargo.lock` trivial
  and `--locked` meaningful.
- New guest contracts should get a Rust port and a pinned test in the same
  change, not a follow-up.