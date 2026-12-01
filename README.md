# AttoAutomata

AttoAutomata explores cellular automata, finite-state machines, and deterministic local-rule simulations for [AttoLang](https://github.com/atto-lang). The first reference case is an elementary cellular automaton on an eight-cell periodic ring.

## Status

This repository contains the design and verification plan. The v0 handoff reports a separately built C++20 reference for the ring. The reference source and test receipts are pending import.

## Reference model

Each cell is a bit. A generation reads the left neighbor, current cell, and right neighbor from the previous generation. Indices wrap around the ring, and all cells advance together. With elementary rule numbering, the next value is bit `4 × left + 2 × center + right` of the rule byte, where bit zero corresponds to neighborhood `000`.

For example, under Rule 90, `00010000` advances to `00101000` in one generation. A reproducible run records its rule, initial state, topology, update order, and generation count.

## Reference verification

The v0 handoff reports **65,536** cases per build. The test compared all 256 ring states under all 256 rule bytes against an independent Boolean implementation. This exhausts the one-step state and rule combinations for the eight-cell model.

## Milestones

1. Import the reference source, tests, and receipts. Publish canonical one-step and multi-step vectors, including wraparound cases.
2. Specify finite-state machine transitions, grid topologies, and deterministic update schedules. Define explicit memory and step limits.
3. Implement AttoLang guests with ahead-of-time compilation and a garbage-collector-free execution path. Compare their outputs with the shared vectors on the eight target backends.
4. Use deterministic simulation to exercise [AttoCell](https://github.com/atto-biology/atto-cell) interactions. Use [AttoMorph](https://github.com/atto-biology/atto-morph) when simulated actors need typed behavior changes.
