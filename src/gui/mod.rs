//! Native window with animated 3D dice (`roll --gui`).
//!
//! Built on eframe/egui with a wgpu renderer for the dice and rapier3d for the
//! tumble. Everything is pure Rust: windowing and GPU libraries are loaded at
//! run time, so no system packages are needed to build `roll`, and plain rolls
//! keep working on machines without a display.
//!
//! Rust stays the source of truth: every expression is parsed and rolled with
//! `roll_detailed()` (see `shared::session`) and printed to the terminal. The
//! physics only decides how the dice tumble; the labels are then arranged so
//! the faces that land on top show the rolled values.

mod app;
mod render;

use eframe::egui;

/// Open the dice window. `initial` is rolled as soon as the window is ready.
pub fn run(initial: Option<String>) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("roll — 3D dice")
            .with_app_id("roll")
            .with_inner_size([960.0, 640.0])
            .with_min_inner_size([560.0, 480.0]),
        depth_buffer: 24,
        multisampling: u16::try_from(render::MSAA_SAMPLES).unwrap_or(1),
        ..Default::default()
    };
    eframe::run_native(
        "roll",
        options,
        Box::new(move |cc| {
            let app = app::DiceApp::new(cc, initial)?;
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string())
}
