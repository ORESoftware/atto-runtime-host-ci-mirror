//! Independent Rust oracle for the cell policy layer implemented by
//! `src/policy.atto`, sitting on top of the vendored morph snapshot semantics
//! in `vendor/morph.atto`.
//!
//! The `morph` module is a one-for-one port of the vendored morph module (the
//! same code as `atto-morph`'s `src/morph.atto`); the `policy` module mirrors
//! `src/policy.atto` one-for-one, including validation order, error-code
//! precedence, and the sticky-specialization and two-vote-margin rules. The
//! tests in `tests/oracle.rs` pin the oracle against the vectors documented in
//! `tests/policy.atto` and `tests/autonomous-policy.atto`; the workflow in
//! `.github/workflows/rust-oracle.yml` runs them on every pull request.
//!
//! Snapshot layout: `epoch * 8192 + role * 2048 + payload + (can_emit ? 1024 : 0)`,
//! with epoch in `[0, 65536)`, role in `{0, 1, 2}`, payload in `[0, 1024)`, role 1
//! requiring an even payload, and role 2 requiring a nonzero payload.

pub mod morph;
pub mod policy;

pub use morph::{
    morph_can_emit, morph_epoch, morph_payload, morph_prepare, morph_prepare_mail,
    morph_quotient, morph_role, morph_snapshot, morph_valid, MorphActor,
};
pub use policy::{
    cell_auto_window, cell_evaluate, cell_generalize, cell_observe, cell_specialization,
    cell_valid_snapshot,
};
