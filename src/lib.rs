//! The front ends shared by the `roll` and `roll-dice` executables.
//!
//! The dice library itself is the [`roll_core`] crate, re-exported here so
//! existing `use roll::...` imports keep working. Projects that only need to
//! parse and roll dice should depend on `roll-core` directly: it has no
//! command-line, terminal or GPU dependencies.

pub use roll_core::*;

// Not part of any stable API.
#[doc(hidden)]
#[allow(clippy::pedantic)]
pub mod dice3d;
#[doc(hidden)]
#[allow(clippy::pedantic)]
pub mod tui;
