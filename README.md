# AttoAutomata

AttoAutomata explores cellular automata, finite-state machines, and deterministic local-rule simulations for [AttoLang](https://github.com/atto-lang). The first reference case is an elementary cellular automaton on an eight-cell periodic ring.

## Status

The first AttoLang implementation is in [`src/ring.atto`](src/ring.atto). It exposes `ring_step(state, rule)`, which returns the next generation as a byte encoded in an `int`. Either input outside `0..255` returns `-1`. Cell 0 occupies the least significant bit, and the right neighbor of cell 7 is cell 0.

## Reference model

Each cell is a bit. A generation reads the left neighbor, current cell, and right neighbor from the previous generation. Indices wrap around the ring, and all cells advance together. With elementary rule numbering, the next value is bit `4 × left + 2 × center + right` of the rule byte, where bit zero corresponds to neighborhood `000`.

For example, under Rule 90, `00010000` advances to `00101000` in one generation. A reproducible run records its rule, initial state, topology, update order, and generation count.

## Reference verification

The [AttoLang guest test](tests/ring.atto) checks all **65,536** state/rule pairs against an independent bit-extraction and wraparound oracle. It also checks invalid arguments, both wrap directions, and a two-generation Rule 90 trace.

Run from the repository root with [`atto-llvm`](https://github.com/atto-lang/atto-source.llvm) and Clang on `PATH`:

```sh
work=$(mktemp -d)
cat src/ring.atto tests/ring.atto > "$work/ring-test.atto"
atto-llvm "$work/ring-test.atto" -o "$work/ring-test.ll" --emit-llvm
clang -O2 "$work/ring-test.ll" -o "$work/ring-test"
"$work/ring-test"
```

The guest exits 0 on success. The build joins the library and test into a single source unit for the bounded LLVM compiler profile.

## Milestones

1. Publish the first guest results as canonical one-step and multi-step vectors.
2. Specify finite-state machine transitions, grid topologies, and deterministic update schedules. Define explicit memory and step limits.
3. Implement AttoLang guests with ahead-of-time compilation and a garbage-collector-free execution path. Compare their outputs with the shared vectors on the eight target backends.
4. Use deterministic simulation to exercise [AttoCell](https://github.com/atto-biology/atto-cell) interactions. Use [AttoMorph](https://github.com/atto-biology/atto-morph) when simulated actors need typed behavior changes.

## Bounded evolution

`ring_run(state, rule, generations)` accepts byte-valued state/rule and 0–64 generations, returning -1 for an invalid input even for zero generations. Zero generations is identity; each subsequent generation uses the synchronous `ring_step` function. This gives a deterministic bounded simulation primitive for future multi-cell experiments, not a neural network.

```sh
work=$(mktemp -d)
cat src/ring.atto tests/run.atto > "$work/run-test.atto"
atto-llvm "$work/run-test.atto" -o "$work/run-test.ll" --emit-llvm
clang -O2 "$work/run-test.ll" -o "$work/run-test"
"$work/run-test"
```

The new guest checks all 256 starting words for zero-step identity, one-step agreement, Rule 90 composition, and constant-rule convergence, plus bounds and a known two-generation vector. Execution evidence is pending.
