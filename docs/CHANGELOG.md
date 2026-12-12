# Changelog

All notable user-facing changes to `rollcli` are recorded here. The format is
inspired by [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## Unreleased

### Removed

- Named presets: the `--save`, `--list` and `--delete` options, and reading
  `~/.config/roll/presets.toml`. Preset names are no longer accepted by
  `roll`, `--tui` or `--3d`.
- The `-n` / `--times` option.
- The `--stats` and `--json` options. `roll_stats()` remains in the library.

### Changed

- An invalid expression now exits with status 1.
- **Breaking (library):** the dice library is now the separate `roll-core`
  crate (`crates/roll-core/`), which depends only on `rand`. The `rollcli`
  package re-exports it as `roll`, so `use roll::...` still works.
- **Breaking (library):** `ParseError` is a struct with `kind()` (a
  `#[non_exhaustive]` `ParseErrorKind` with the former variants) and `span()`,
  the byte range of the input the error refers to. Upper-case letters are
  lowercased as ASCII only.
- **Breaking (library):** `Serialize` on the library types is behind
  `roll-core`'s opt-in `serde` feature, which also adds `Deserialize`.
- `roll` and `--repl` underline the part of an invalid expression that is
  wrong.

### Fixed

- An expression whose total does not fit in a 64-bit integer, such as
  `d6+9223372036854775807+1`, is rejected with an error instead of panicking
  or wrapping around. The library reports it as
  `ParseErrorKind::TotalOutOfRange`.
- `roll_stats()` no longer overstates the minimum and mean when a keep rule
  asks for more dice than were rolled (`2d6kh5` has a minimum of 2, not 5),
  and no longer overflows for a die with `u32::MAX` sides.

### Added

- `roll-core`, the dice library on its own: `no_std` (with `alloc`) without
  its default `std` feature, tested in CI for `thumbv7em-none-eabi` and
  `wasm32-unknown-unknown`, with an optional `serde` feature (`Serialize` and
  `Deserialize`) and an example (`cargo run -p roll-core --example basic`).
- `roll()`, which parses and rolls an expression in one call; `FromStr` for
  `DiceExpr`; and `DiceExpr` methods `roll`, `roll_total`, `stats`,
  `exact_probability`, `estimate_probability` and `distribution`.

### Changed

- The TUI and the 3D window have a minimal layout: a borderless prompt, the
  tray filling the screen, the total centred below it, and one flat row of
  dice buttons. History and theme open over the tray from small icons or keys
  (`h`/`H`, `t`/`T`), and the history is hidden by default.
- Dice buttons and the `1`–`6`, `a`, `d`, `+` and `-` keys now build a roll in
  the prompt (`3d6+d20+2`) instead of rolling straight away; Space, Enter or a
  click on the tray throws it. In the TUI, `t` switches dark and light mode and
  `c`/`C` cycle the tray and dice colours, replacing the theme panel.
- While the dice tumble, the total spins through possible values and lands on
  the result when they settle.
- `roll --tui` is now an ASCII version of the 3D dice window: the same layout
  (expression box, theme panel, tray, history, dice buttons and result), with
  the dice thrown by the same physics and drawn as tumbling shaded ASCII
  polyhedra. It has keyboard shortcuts and mouse support, and prints every roll
  when it closes.

### Removed

- The TUI no longer shows statistics or a distribution chart, and no longer
  has a presets sidebar or separate history and help screens. Preset names can
  still be typed in the expression box, and `--dist`, `--stats` and the
  probability options still work on the command line.

### Fixed

- The release workflow builds macOS binaries on `macos-latest`; the retired
  `macos-14` runner image stopped the v0.5.0 macOS build from starting.

## 0.5.0

### Added

- Added `roll --3d [expression]`, a desktop window where 3D dice tumble across a
  felt tray with real physics. It has dice buttons (d4 to d20, Adv and Dis), an
  expression box for anything else, roll history, and a theme panel for dark or
  light mode and tray and dice colours that is remembered between sessions.
  Results still come from `roll`'s own random number generator and are printed
  in the terminal.
- Added `roll_detailed()` and the `DetailedRoll`, `RollAttempt` and `DieRoll`
  types to the library. They record every die, including dice dropped by keep
  rules, and both advantage/disadvantage attempts.

### Fixed

- `roll --version` now prints the version. The bug report template already
  asked for its output, but the flag did not exist.

### Changed

- The `roll` binary now includes a native GUI stack (egui, wgpu, rapier3d), so
  it is larger and takes longer to build from source. It still needs no system
  packages to build, and windowing and GPU libraries are only loaded when the
  3D window opens.

### Security

- Updated `serde_json` to 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650,
  RUSTSEC-2026-0659) and `serde` to 1.0.230, replacing a yanked release.

## 0.4.0 - 2026-08-08

### Added

- Added exact-value, at-most, and inclusive-range probability queries.
- Added machine-readable JSON output for rolls, statistics, probability
  queries, and distributions.

### Changed

- Renamed the at-least probability flag from `--prob` to `--prob-ge` for
  consistency with the other probability query flags.
- Pinned Rust 1.88 as the MSRV and added hardened quality, dependency-policy,
  coverage, and release automation.

## 0.3.5

### Changed

- GitHub binary releases no longer include macOS Intel binaries.

## 0.3.4

### Added

- GitHub Release archives for Linux, macOS, and Windows, generated from
  version tags.

## 0.3.3

Current package version. Earlier releases predate this changelog; consult the
Git history and GitHub Releases for their detailed history.
