//! The `roll --gui` dice window in the browser.
//!
//! The browser runs the same app, physics and renderer as the desktop window:
//! the `gui` and `shared` modules of `rollcli` are compiled in directly from
//! `crates/roll-cli/src/`, the way `benches/physics.rs` compiles the physics.
//! They are not part of `rollcli`'s published library, and `rollcli` cannot
//! depend on an unpublished crate, so this keeps them in one place without
//! making them public API. Anything those modules use must work on wasm32:
//! `web_time::Instant` rather than `std::time::Instant`, no threads, files or
//! processes. CI checks this crate with `--target wasm32-unknown-unknown`.
//!
//! Build and serve it with trunk; see this crate's README.

#![cfg(target_arch = "wasm32")]

// Code only the TUI or the desktop window uses is unused here.
#[allow(dead_code, unused_imports)]
#[path = "../../roll-cli/src/gui/mod.rs"]
mod gui;
#[allow(dead_code, unused_imports)]
#[path = "../../roll-cli/src/shared/mod.rs"]
mod shared;

use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::*;

/// Runs when the page loads the module: starts the app in
/// `<canvas id="roll">`, and rolls a `?roll=2d20+3` query once the tray is
/// ready. `#loading` is removed on success and explains a failure otherwise.
#[wasm_bindgen(start)]
pub fn start() {
    wasm_bindgen_futures::spawn_local(async {
        let Some(window) = web_sys::window() else {
            return;
        };
        let Some(document) = window.document() else {
            return;
        };
        let canvas = document
            .get_element_by_id("roll")
            .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok());
        let result = match canvas {
            Some(canvas) => gui::run_web(canvas, initial_roll(&window)).await,
            None => Err(JsValue::from_str("the page has no <canvas id=\"roll\">")),
        };
        if let Some(loading) = document.get_element_by_id("loading") {
            match result {
                Ok(()) => loading.remove(),
                Err(error) => {
                    let reason = error.as_string().unwrap_or_else(|| format!("{error:?}"));
                    loading.set_text_content(Some(&format!(
                        "The dice need WebGPU or WebGL2, and this browser could not start \
                         either: {reason}"
                    )));
                }
            }
        }
    });
}

/// The `roll` query parameter, such as `?roll=2d20+3`.
fn initial_roll(window: &web_sys::Window) -> Option<String> {
    let search = window.location().search().ok()?;
    let roll = web_sys::UrlSearchParams::new_with_str(&search)
        .ok()?
        .get("roll")?;
    (!roll.trim().is_empty()).then_some(roll)
}
