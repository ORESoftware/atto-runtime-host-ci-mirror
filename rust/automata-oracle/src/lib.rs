//! A Rust oracle for the `atto-automata` reference semantics.
//!
//! Every public function mirrors one `pub fnc` in `src/*.atto`, ported
//! one-for-one: same guards, same error sentinels, same recursion shapes.
//! The recursive `.atto` reference stays the authority; this crate exists so
//! `cargo test` can pin the full domain (256x256 rings, 65536 life words)
//! and the acyclic/ring and acyclic/life parity laws in a JVM-free job.
//!
//! Modules:
//! - [`ring`] mirrors `src/ring.atto` (8-cell ECA ring).
//! - [`life`] mirrors `src/life.atto` (Conway B3/S23 on a 4x4 torus).
//! - [`acyclic`] mirrors `src/acyclic.atto` (division-free alternative).

pub mod acyclic;
pub mod life;
pub mod ring;

pub use acyclic::{acyclic_life, acyclic_ring};
pub use life::{life_run, life_step};
pub use ring::{ring_run, ring_step};