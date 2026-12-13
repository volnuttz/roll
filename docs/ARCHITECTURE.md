# Architecture

The repository is a Cargo workspace with three packages. Two are published
on crates.io, and one lives only in this repository:

| Package | Path | Published | Ships as |
| --- | --- | --- | --- |
| `roll-core` | `crates/roll-core/` | crates.io | A library crate. |
| `rollcli` | `crates/roll-cli/` | crates.io | The `roll` binary (crates.io and GitHub Releases) and a `roll` library. |
| `roll-web` | `crates/roll-web/` | No, `publish = false` | A static site on GitHub Pages. |

- `roll-core`: the dice library. `no_std` with `alloc`, depending only on
  `rand` (plus optional `serde`), so other projects, embedded targets and
  WebAssembly can use it.
- `rollcli`: the `roll` executable with its command line, TUI and 3D window.
  Its library, also named `roll`, re-exports `roll-core` so `use roll::...`
  keeps working.
- `roll-web`: the 3D window compiled to WebAssembly and served as a web page.
  It has no version of its own (`0.0.0`), is never packaged, and is not a
  dependency of either published crate.

Only the published crates have versions, a changelog section per release,
semver checks and `cargo publish`. `cargo build` and `cargo test` at the root
cover the published crates (`default-members`); `roll-web` builds only for
`wasm32-unknown-unknown` and has its own CI job.

## Module map

| Path | Responsibility |
| --- | --- |
| `crates/roll-core/src/lib.rs` | Crate documentation and the public API, re-exported from the modules below (they are private, so every item stays at `roll_core::...`). |
| `crates/roll-core/src/error.rs` | `ParseError` and `ParseErrorKind`. |
| `crates/roll-core/src/expr.rs` | `DiceExpr`, `DiceGroup`, `Keep`, `Modifier`, `Display`, and the `DiceExpr` methods. |
| `crates/roll-core/src/parse.rs` | `parse_expr()` and `FromStr`, with byte spans for errors and the total range check. |
| `crates/roll-core/src/roll.rs` | Rolling: `roll_value`, `roll_verbose`, `roll_detailed`, `roll()`, their result types, and the deprecated `roll_once` and `format_rolls`. |
| `crates/roll-core/src/stats.rs` | `RollStats` and `roll_stats()`. |
| `crates/roll-core/src/distribution.rs` | Simulated distributions and the text histogram. |
| `crates/roll-core/src/probability.rs` | `ProbabilityQuery`, exact (convolution) and simulated probabilities. |
| `crates/roll-core/examples/basic.rs` | Using `roll-core` on its own. |
| `crates/roll-cli/src/lib.rs` | Re-exports `roll-core`. |
| `crates/roll-cli/src/main.rs` | The `roll` executable: reads the flags and starts the command line, REPL, TUI or 3D window. |
| `crates/roll-cli/src/cli/mod.rs` | Clap flags (`Cli`), the probability query they ask for, and `SIMS`. |
| `crates/roll-cli/src/cli/oneshot.rs` | One expression from the command line: roll, probability or distribution, and parse errors underlined from their span. |
| `crates/roll-cli/src/cli/repl.rs` | `--repl`: one expression per line. |
| `crates/roll-cli/src/tui/mod.rs` | Terminal setup/teardown (raw mode, mouse capture) and the TUI event loop. |
| `crates/roll-cli/src/tui/app.rs` | TUI state: prompt and dice pool, roll queue, throw animation, tumbling total, result, history, and theme choices. |
| `crates/roll-cli/src/tui/event.rs` | Keyboard and mouse handling and state transitions. |
| `crates/roll-cli/src/tui/layout.rs` | Screen layout shared by drawing and mouse hit-testing. |
| `crates/roll-cli/src/tui/ascii3d.rs` | Software renderer that draws the dice tray as shaded, coloured ASCII. |
| `crates/roll-cli/src/tui/ui.rs` | Ratatui rendering of the prompt and controls, tray, centred result, button row, and history overlay. |
| `crates/roll-cli/src/tui/theme.rs` | TUI colours, matching the 3D window's dark and light modes. |
| `crates/roll-cli/src/shared/mod.rs` | Code shared by the window and the TUI, free of egui, wgpu and terminal dependencies. |
| `crates/roll-cli/src/shared/session.rs` | Rolling for both front ends: parsing, `roll_detailed()`, terminal summary, choosing which dice are thrown (a d100 as a tens and a units d10), natural 20s and 1s, and the result's rarity. |
| `crates/roll-cli/src/shared/pool.rs` | Building a roll one die at a time in the prompt text (add or remove dice, advantage, bonus), and the tumbling total shown while dice roll; shared by the window and the TUI. |
| `crates/roll-cli/src/shared/odds.rs` | Odds for the prompt (range, average, chance of a target) and the rarity of a result: exact distributions for plain dice, keep rules and advantage, a fixed-seed simulation for large pools, and a cache keyed on the prompt text. |
| `crates/roll-cli/src/shared/palette.rs` | Tray and dice colours offered by both theme panels, the ink colour that reads on each, and the natural 20 and 1 colours. |
| `crates/roll-cli/src/shared/sim/geometry.rs` | Polyhedral die models (d4–d20), faces, label placement and texts (including the `00`–`90` tens die), and label steering so a chosen face shows a chosen value. |
| `crates/roll-cli/src/shared/sim/physics.rs` | rapier3d throw simulation, recorded ahead of time, and detection of the face that lands on top. |
| `crates/roll-cli/src/gui/mod.rs` | `--gui` entry point: window options. |
| `crates/roll-cli/src/gui/app/mod.rs` | egui application state and transitions: prompt and dice pool, roll queue, animation playback, history, and the dice buttons. |
| `crates/roll-cli/src/gui/app/event.rs` | Keyboard shortcuts for the window. |
| `crates/roll-cli/src/gui/app/ui.rs` | Drawing the window: prompt, tray, centred result, dice button row, and the history and theme panels. |
| `crates/roll-cli/src/gui/app/theme.rs` | Window colours and saved theme settings. |
| `crates/roll-cli/src/gui/app/tests.rs` | Headless tests that drive the window through egui frames. |
| `crates/roll-cli/src/gui/render.rs` | wgpu pipelines inside egui's render pass, glyph atlas for die numbers, and per-frame scene building. |
| `crates/roll-cli/src/gui/shader.wgsl` | Shaders for the felt, contact shadows, dice bodies, and numbers. |

The TUI and the 3D window are modules of the `roll` executable, not of the
library. Neither imports the other: what they share lives in `shared/` and
depends on neither egui, wgpu nor the terminal.

## The web version

| Path | Responsibility |
| --- | --- |
| `crates/roll-web/src/lib.rs` | The wasm entry point: finds the `<canvas id="roll">`, reads `?roll=`, and starts the window code. |
| `crates/roll-web/index.html` | The page; [Trunk](https://trunkrs.dev) builds it into `dist/` with the wasm and its JavaScript loader. |
| `crates/roll-web/Trunk.toml` | Trunk settings: the `/roll/` base path and pinned tool versions. |
| `crates/roll-web/serve.py` | Serves `dist/` at `/roll/` for local testing. |
| `.github/workflows/pages.yml` | Builds the site when `main` changes its sources (or by hand) and deploys it to GitHub Pages. |

`roll-web` does not depend on `rollcli`. A published crate cannot depend on
an unpublished one, and the window code is not public API of `rollcli`, so
`roll-web` compiles the same source files with `#[path]`:

```rust
#[path = "../../roll-cli/src/gui/mod.rs"]
mod gui;
#[path = "../../roll-cli/src/shared/mod.rs"]
mod shared;
```

`benches/physics.rs` uses the same pattern. Those modules therefore compile in
two crates and must stay browser-safe:

- Use `web_time::Instant`, not `std::time::Instant`, which panics in the
  browser. Do not use threads, the file system or the terminal.
- Put native-only code behind `#[cfg(not(target_arch = "wasm32"))]`, as
  `gui::run` is; `gui::run_web` is its wasm counterpart, built on
  `eframe::WebRunner`.
- Browsers give the canvas no multisampling, so `render::MSAA_SAMPLES` is 1 on
  wasm32 and 4 elsewhere.
- `rand` reaches the browser's `crypto.getRandomValues` through `getrandom`'s
  `wasm_js` backend. `.cargo/config.toml` sets the `getrandom_backend` cfg it
  needs, for the wasm32 target only.
- Dependencies used by `gui/` and `shared/` must also be listed in
  `crates/roll-web/Cargo.toml`, at the same versions.

The `web-release` profile in the root `Cargo.toml` optimises the wasm for
size. CI runs clippy on `roll-web` for wasm32 on every pull request, so a
change in `gui/` or `shared/` that breaks the browser build fails there.

## roll-core boundaries

`roll-core` stays free of front-end dependencies and of `std`: use `core` and
`alloc`, and take a `rand::Rng` argument instead of reaching for a global
generator. The default `std` feature only adds `roll()`, which uses the
thread-local generator; `serde` adds `Serialize` / `Deserialize`. CI builds the
crate for `thumbv7em-none-eabi` and `wasm32-unknown-unknown`, and tests it with
no features and with all of them.

`ParseError` carries a `#[non_exhaustive]` `ParseErrorKind` and a byte span of
the input, so new error kinds are not breaking changes. `Keep`, `Modifier`,
`ProbabilityQuery` and the result structs (`RollStats`, `DieRoll`,
`RollAttempt`, `DetailedRoll`, `VerboseRoll`) are `#[non_exhaustive]` too, so
new variants and fields can ship in minor versions; `Keep`, `Modifier` and
`ProbabilityQuery` implement `Display`, so callers can print them without a
`match`. Every public item is documented (`#![warn(missing_docs)]`). Results
are named structs, not tuples; `roll_once`, `format_rolls`,
`exact_probability` and `estimate_probability` are deprecated and wait for
removal in a breaking release. Parsing lowercases
with `to_ascii_lowercase()`, which keeps byte offsets, so spans index the
caller's string. `DiceExpr` has methods (`roll`, `roll_total`, `stats`,
`exact_probability`, `estimate_probability`, `distribution`) that wrap the free
functions; keep both in step.

## Command flow

```text
CLI arguments
  -> parse_expr()
  -> normal roll | probability | distribution | REPL | TUI | 3D window
```

Normal rolls use `roll_detailed()` for output, formatted by
`shared::session::breakdown` (dropped dice as `~1~`, with ANSI styling when
stdout is a terminal), or `roll_value()` where only a total is needed.
Library users get the same plain notation from `roll_verbose()`. `roll_stats()` supplies analytical minimum, maximum, and mean
(used by the 3D window, and available to library users).
Probability requests use `exact_query_probability()` when supported, otherwise
`estimate_query_probability()`, and print the `ProbabilityQuery` with its
`Display`; full histograms use `compute_distribution()` and
`render_distribution()`.

Both front ends build rolls the same way: dice buttons and shortcuts edit the
prompt text through `shared/pool.rs`, which parses it with `parse_expr()` and
writes it back, so a typed expression and a clicked pool are the same thing.
Space, Enter or a click on the tray throws the prompt.

The 3D window keeps Rust as the source of truth. A roll request from the
prompt, the last roll or the history goes through `shared::session::roll_input()`, which parses
the input, calls `roll_detailed()`, and prints the result. `physics::throw()` then
simulates the tumble in a rapier3d world sized to the tray and records every
frame. The face each die lands on is read from the final frame, and
`DieModel::steered_values()` swaps two labels on that die so the top face shows
the rolled value. The app plays the recorded frames back at 60 fps and shows the
result once the dice settle.

Rendering is pure Rust: eframe opens the window with winit, and the tray is a
wgpu paint callback inside egui's render pass (4× MSAA, 24-bit depth). Dice
vertices are transformed on the CPU each frame and drawn with four pipelines:
felt, shadows, bodies, and numbers sampled from a glyph atlas rasterised at
start-up from egui's built-in font. Windowing and GPU libraries are loaded at
run time, so building needs no system packages and non-window commands run
without a display. Theme settings are saved through eframe's persistence in the
platform data directory.

The TUI mirrors the window in the terminal. It rolls through `roll_quiet()`
(the same as `roll_input()` without printing, since the screen is in raw mode),
throws with `physics::throw()` on a floor shaped like the terminal tray, and
steers labels the same way. `tui/ascii3d.rs` then projects the die models with
a perspective camera, rasterises their faces into a depth-buffered grid of
cells, shades each face with a character ramp and colours, and prints the top
face's number. Rolls are printed to the terminal after the TUI closes.

## Core types

- `DiceExpr`: parsed expression containing modifier, dice groups, and flat
  bonus. Implements `FromStr` (same as `parse_expr()`) and `Display`.
- `Modifier`: no modifier, advantage, or disadvantage.
- `DiceGroup`: dice count, sides, and optional keep rule.
- `Keep`: keep all, the highest `N`, or the lowest `N` dice.
- `ParseError` / `ParseErrorKind`: parser failure with a kind and a byte span
  of the input; implements `Display` and `Error`.
- `DetailedRoll` / `RollAttempt` / `DieRoll`: every die from `roll_detailed()`,
  with kept/dropped flags and both advantage attempts.

## Change boundaries

Parser changes affect the public expression language and should include tests
in `crates/roll-core/src/parse.rs` and examples in `docs/DICE-SYNTAX.md`. TUI
and 3D window changes should keep state transitions in `app`/`event` separate
from rendering in `ui`.

Tests that guard the public contracts:

- `crates/roll-core/tests/parse_properties.rs`: property tests (proptest) for
  the parser: no panics, valid error spans, `Display` round trips, and rolls
  within `roll_stats()`.
- `crates/roll-cli/src/tui/ui.rs`: whole-screen TUI snapshots in `crates/roll-cli/src/tui/snapshots/`
  (insta). After an intended change to the screen, accept the new snapshots
  with `cargo insta review`, or `INSTA_UPDATE=always cargo test` without
  cargo-insta, and review the diff. No snapshot depends on a physics throw,
  which can differ in the last bits between platforms.

Benchmarks (criterion) cover the hot paths: `crates/roll-core/benches/core.rs`
for parsing, rolling, exact probability and simulations
(`cargo bench -p roll-core`), and `crates/roll-cli/benches/physics.rs` for `physics::throw`
(`cargo bench --bench physics`). The physics lives in the executable, not the
library, so that benchmark compiles `crates/roll-cli/src/shared/sim/geometry.rs` and
`physics.rs` in directly; keep their `use` paths relative (`super::`).
