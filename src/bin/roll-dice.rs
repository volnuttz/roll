//! `roll-dice`: the 3D dice window as a desktop app.
//!
//! The same window as `roll --3d`, for desktop launchers (Start menu,
//! Applications, app menus). On Windows it is built as a GUI program, so no
//! console window opens with it. An expression given as arguments is rolled
//! when the window opens, as with `roll --3d`.

#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let initial = (!args.is_empty()).then(|| args.join(" "));
    if let Err(e) = roll::dice3d::run(initial, roll::presets::load().presets) {
        eprintln!("3D dice error: {e}");
        std::process::exit(1);
    }
}
