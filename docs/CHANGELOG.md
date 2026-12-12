# Changelog

All notable user-facing changes to `rollcli` are recorded here. The format is
inspired by [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## Unreleased

### Removed

- Named presets: the `--save`, `--list` and `--delete` options, and reading
  `~/.config/roll/presets.toml`. Preset names are no longer accepted by
  `roll`, `--tui`, `--3d` or `roll-dice`.
- The `-n` / `--times` option.

### Changed

- **Breaking:** the `--json` documents have new shapes (see the README):
  - A roll gives its `total` and every die in `attempts` (both attempts for
    advantage or disadvantage, with dropped dice marked `"kept": false`),
    instead of a `rolls` array with a text `breakdown`.
  - A distribution is a `distribution` array of `{total, count, probability}`
    rows in total order, instead of a `counts` object keyed by strings.
  - A probability `query` is `{operator, value}` or `{operator, min, max}`,
    instead of `{operator, bounds}`, and `percent` is gone.
  - `stats` and `simulations` are left out rather than `null` when they do
    not apply.
- An invalid expression now exits with status 1. With `--json` it prints
  `{"error": "..."}`.

### Added

- `roll-dice`, a second executable that opens the 3D dice window directly, for
  desktop launchers. On Windows it has the app icon and opens without a
  console. Releases add a macOS **Roll Dice.app** in a `.dmg`, and Linux
  archives include a desktop entry and icon.
- The 3D window has an app icon (a d20 on the crimson tray).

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
