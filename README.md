# AttoMorph

AttoMorph defines how an [AttoLang](https://github.com/atto-lang) actor can change its behavior and state while keeping its identity. [AttoCell](https://github.com/atto-biology/atto-cell) uses the transition model to explore workload-driven specialization.

## Status

This repository contains the design and verification plan. The v0 handoff reports a separately built C++20 reference for a fixed set of behaviors and transitions. The reference source and test receipts are pending import.

## Proposed transition contract

1. A request identifies the actor, the expected behavior and epoch, and a declared transition to a destination behavior. The declaration specifies the source and destination state types and the migration between them.
2. Before preparing the migration, the runtime checks authorization, the actor's current epoch, active borrows, suspended continuations, required capabilities, and available resources.
3. The migration prepares and validates destination state within a bounded resource budget. A successful commit publishes the destination behavior, state, and next epoch together under the same actor ID. A failure before commit preserves the original behavior, state, and epoch. A replay using the old epoch cannot apply the transition again.

An actor keeps only capabilities it is authorized to hold. Owned resources must have exactly one owner across a successful migration and remain with their original owner if it fails. The concurrent design must define where a transition takes effect relative to message dispatch, which behavior receives queued messages, and how incompatible messages are handled.

The deployment target is ahead-of-time compilation with a garbage-collector-free execution path. The transition contract must account for temporary migration storage and other resources needed before commit.

## Reference verification

The v0 handoff reports **983,040** transition cases per build, with **216 accepted** and **982,824 rejected**. The checks covered actor identity, authorization, stale epochs, live borrows, suspended continuations, budget limits, capability escalation, overflow, and migration failure. Every rejected case preserved the original actor state in the enumerated domain. Successful cases were also checked against duplicate requests.

## Milestones

1. Import the reference source, tests, and receipts. Specify the transition schema and deterministic rejection behavior.
2. Model-check identity, ownership, capability monotonicity, and failure atomicity. Include satisfiable controls to check that the proof model admits valid transitions.
3. Specify and test concurrent dispatch, mailbox ordering, and explicit ownership transfer.
4. Run shared AttoLang guest fixtures across the eight target backends. [Conformance guidance](https://github.com/atto-biology/.github)
