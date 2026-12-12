//! Code shared by the two dice front ends, the `--gui` window and the `--tui`
//! terminal UI. Neither front end imports the other; both build on this.
//!
//! Nothing here depends on egui, wgpu or the terminal.

pub(crate) mod odds;
pub(crate) mod palette;
pub(crate) mod pool;
pub(crate) mod session;
pub(crate) mod sim;
