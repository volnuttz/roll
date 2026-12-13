//! The 3D dice scene shared by the window and the TUI: die models and the
//! rapier3d throw. Nothing here depends on egui, wgpu or the terminal.

pub(crate) mod geometry;
pub(crate) mod physics;
