//! The `roll` library: the [`roll_core`] dice library, re-exported so
//! existing `use roll::...` imports keep working.
//!
//! Projects that only need to parse and roll dice should depend on
//! `roll-core` directly: it has no command-line, terminal or GPU
//! dependencies.

pub use roll_core::*;
