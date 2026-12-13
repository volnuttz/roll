---
name: roll-rust-cli
description: Implement and validate changes to the rollcli Rust command-line dice roller.
---

# rollcli Rust development

Use this skill for parser, rolling, probability, CLI, TUI, or 3D
window work.

1. Identify the affected layer: `crates/roll-core/src/` (the `roll-core`
   library: `parse.rs`, `roll.rs`, `probability.rs`, ...) for core behavior, `crates/roll-cli/src/main.rs` and `crates/roll-cli/src/cli/`
   for command-line behavior, `crates/roll-cli/src/tui/` for terminal UI state,
   events, and rendering, `crates/roll-cli/src/gui/` for the `--gui` window (app/UI in
   `app/`, GPU drawing in `render.rs` and `shader.wgsl`), or `crates/roll-cli/src/shared/` for
   what both front ends use: `sim/` (die models in `geometry.rs`, physics in
   `physics.rs`), `session.rs` (rolling and the thrown dice), `pool.rs` (the
   prompt's dice pool) and `palette.rs` (colours). `gui/` and `shared/` are
   also compiled into `crates/roll-web/` (the browser version) through
   `#[path]`, so a change there must still build for wasm32:
   `cargo clippy -p roll-web --target wasm32-unknown-unknown -- -D warnings`.
2. Preserve deterministic tests where possible. Random behavior should be
   tested through injected or seeded RNG paths when available.
3. Add or update unit tests in the `roll-core` module you change
   (`parse.rs`, `probability.rs`, ...) for parser and probability changes. Keep `roll-core` `no_std` (use `core`/`alloc`) and
   check it with `cargo test -p roll-core --no-default-features`.
4. Validate with:

   ```sh
   cargo fmt -- --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

5. Smoke-test a changed command with `cargo run -- <expression>` when it is
   safe and non-interactive. Do not attempt a full TUI smoke test in a
   non-interactive terminal. TUI screen changes update the snapshots in
   `crates/roll-cli/src/tui/snapshots/`: run `INSTA_UPDATE=always cargo test`, then review
   the `.snap` diff.
6. For `--gui` changes on a headless Linux machine, run the window under a
   virtual display and capture it, for example
   `Xvfb :99 & DISPLAY=:99 cargo run -- --gui d20` then
   `DISPLAY=:99 import -window root shot.png` (ImageMagick). `xdotool` can click
   buttons. Software rendering is slow to start; wait a few seconds.
   For automated coverage, the tests in `crates/roll-cli/src/gui/app/tests.rs` build the app
   with `DiceApp::with_atlas` (no GPU) and drive `DiceApp::ui` through a
   headless `egui::Context`. Extend those tests for new UI behaviour.

Compatibility notes:

- The workspace publishes `roll-core` (the library) and `rollcli` (the
  executables); the installed executable is `roll`. `roll-web` is not
  published: it is the web page on GitHub Pages, and lives only in this
  repository.
- Dice expressions support advantage/disadvantage, multiple groups, and keep
  rules. Changes to their parsing are public API changes.
- Exact probability intentionally falls back to Monte Carlo for unsupported
  expressions such as advantage/disadvantage and keep rules.
- The 3D window never decides results: it rolls with `roll_detailed()` and only
  steers the die labels. Keep it that way so `--gui` matches every other mode.
