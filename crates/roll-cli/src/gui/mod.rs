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
use std::fmt;

/// Why the window could not set itself up once it opened.
#[derive(Debug)]
pub enum StartError {
    /// eframe started without the wgpu renderer the tray is drawn with.
    NoRenderer,
    /// egui's bundled font, used for the numbers on the dice, is missing.
    MissingFont,
    /// egui's bundled font could not be read.
    InvalidFont(ab_glyph::InvalidFont),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRenderer => f.write_str("the window has no wgpu renderer"),
            Self::MissingFont => f.write_str("the default font is missing"),
            Self::InvalidFont(_) => f.write_str("the default font cannot be read"),
        }
    }
}

impl std::error::Error for StartError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidFont(error) => Some(error),
            Self::NoRenderer | Self::MissingFont => None,
        }
    }
}

/// Open the dice window. `initial` is rolled as soon as the window is ready.
///
/// # Errors
///
/// When the window cannot open, or a [`StartError`] once it has.
#[cfg(not(target_arch = "wasm32"))]
pub fn run(initial: Option<String>) -> Result<(), eframe::Error> {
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
}

/// Start the dice app in a browser `<canvas>`. `initial` is rolled once it is
/// ready.
///
/// # Errors
///
/// When eframe cannot start in the canvas, for example without WebGPU or
/// WebGL2.
#[cfg(target_arch = "wasm32")]
pub async fn run_web(
    canvas: web_sys::HtmlCanvasElement,
    initial: Option<String>,
) -> Result<(), wasm_bindgen::JsValue> {
    let options = eframe::WebOptions {
        depth_buffer: 24,
        ..Default::default()
    };
    eframe::WebRunner::new()
        .start(
            canvas,
            options,
            Box::new(move |cc| {
                let app = app::DiceApp::new(cc, initial)?;
                Ok(Box::new(app))
            }),
        )
        .await
}
