# Changelog

All notable user-facing changes to `rollcli` are recorded here. The format is
inspired by [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## Unreleased

### Changed

- The web version at <https://volnuttz.github.io/roll/> now updates whenever
  `main` changes, instead of only with each release.

## 0.8.0

The 3D dice tray now also runs in the browser, at
<https://volnuttz.github.io/roll/>. Natural 1s get a clear blue ring to match
the gold ring of a natural 20. [`roll-core`](https://crates.io/crates/roll-core)
is unchanged at 0.2.0.

### Added

- The 3D dice tray runs in the browser at <https://volnuttz.github.io/roll/>,
  with the same buttons and keys as `--gui`. Add `?roll=2d6%2B3` to the address
  to throw a roll as the page opens. It is deployed with each release; it is
  not a crate and `cargo install` does not include it.

### Changed

- The ring around a natural 1 on the tray is a brighter blue with a dark
  edge, so it stands out like the gold ring of a natural 20 on every tray
  colour (in the TUI, the die glows in the same colours). When a roll has
  both, each d20 gets its own ring; the total and label still name the 20.
- For contributors: the `rollcli` sources moved to `crates/roll-cli/`, next
  to `crates/roll-core/` and the new `crates/roll-web/`. Only `roll-core` and
  `rollcli` are published on crates.io; `roll-web` exists only in the
  repository. The package and command names are unchanged.

## 0.7.0

The `--gui` and `--tui` front ends show the odds of a roll and how rare its
total was, and throw d100 in 3D. The dice library is released as
[`roll-core`](https://crates.io/crates/roll-core) 0.2.0, with breaking
changes; see **Changed**. The Linux binary runs on glibc 2.31 and newer again.

### Added

- `--gui` and `--tui` show the odds of the roll in the prompt: its range,
  average and, with a target set by `[` and `]` (`X` clears it), the chance
  of meeting it, such as `6–25 · avg 15.5 · ≥17 45%`. Keep rules and
  advantage are worked out exactly; very large pools are simulated (marked
  `≈`).
- After each roll, both front ends say how rare the total was, such as
  `top 5%` or `bottom 12%`.
- A natural 20 or natural 1 on a d20 that counts is named next to the total,
  which turns gold (20) or blue (1); the die glows on the tray, pulsing as it
  lands. In the TUI the tray rim flashes too.
- d100 is thrown in 3D as a pair of d10s, a tens die (`00`–`90`) and a units
  die, instead of being listed only as a number.

### Changed

- **Breaking (`roll-core` 0.2.0):** `Keep`, `Modifier` and `ProbabilityQuery`
  are `#[non_exhaustive]`, so a `match` on them outside the crate needs a `_`
  arm; `RollStats`, `DieRoll`, `RollAttempt` and `DetailedRoll` are
  `#[non_exhaustive]` too and can no longer be built with a struct literal
  outside the crate. New variants and fields are then not breaking changes.
- **Breaking (`roll-core` 0.2.0):** `roll_verbose()` returns a `VerboseRoll`
  with `total` and `breakdown` fields instead of a `(i64, String)` tuple.
- Rolls with `kh`/`kl` show every die, dropped ones included, in roll order:
  `4d6kh3 => [6, ~2~, 5, 3] = 14`. In a terminal, dropped dice are dimmed and
  struck through and the losing `adv`/`dis` roll is dimmed (`NO_COLOR` turns
  this off). The TUI log and `--gui` terminal output use the same tildes
  instead of parentheses, and `roll_verbose()`'s `breakdown` now lists dropped
  dice too.
- `Keep`, `Modifier` and `ProbabilityQuery` implement `Display` (`kh3`,
  `adv`, `>= 15`), and every public item of `roll-core` is documented.

### Deprecated

- `roll_once()` and `format_rolls()`: use `roll_detailed()`, `roll_value()` or
  `roll_verbose()`.
- `exact_probability()` and `estimate_probability()`: use
  `exact_query_probability()` and `estimate_query_probability()` with
  `ProbabilityQuery::AtLeast`. The `DiceExpr` methods of those names stay.

### Fixed

- The Linux release binary is built on Debian 11, so it runs on systems with
  glibc 2.31 or newer (Ubuntu 20.04, Debian 11 and later). The 0.5.0 and
  0.6.0 binaries were built on Ubuntu 26.04 and needed glibc 2.43, so they
  failed to start on Ubuntu 24.04 LTS and older; their release assets are
  rebuilt with this fix.

## 0.6.0

This release renames `--3d` to `--gui` and removes several options; see
**Changed** and **Removed** before upgrading. The
dice library is now also published on its own as
[`roll-core`](https://crates.io/crates/roll-core) 0.1.0.

### Added

- `roll-core`, the dice library on its own: `no_std` (with `alloc`) without
  its default `std` feature, tested in CI for `thumbv7em-none-eabi` and
  `wasm32-unknown-unknown`, with an optional `serde` feature (`Serialize` and
  `Deserialize`) and an example (`cargo run -p roll-core --example basic`).
- `roll()`, which parses and rolls an expression in one call; `FromStr` for
  `DiceExpr`; and `DiceExpr` methods `roll`, `roll_total`, `stats`,
  `exact_probability`, `estimate_probability` and `distribution`.

### Changed

- **Breaking:** `--3d` is renamed `--gui` (short `-g`), pairing with
  `--tui` / `-t`: the TUI now throws 3D dice as well, so the flag names where
  the dice appear. `--3d` is no longer accepted.
- `roll --tui` is now an ASCII version of the 3D dice window. It uses the same
  physics, draws the dice as tumbling shaded ASCII polyhedra, supports the
  keyboard and mouse, and prints every roll when it closes.
- The TUI and the 3D window have a minimal layout: a borderless prompt, the
  tray filling the screen, the total centred below it, and one flat row of
  dice buttons. History and theme open over the tray from small icons or keys
  (`h`/`H`, `t`/`T`), and the history is hidden by default. In the TUI, `t`
  switches dark and light mode and `c`/`C` cycle the tray and dice colours.
- Dice buttons and the `1`–`6`, `a`, `d`, `+` and `-` keys now build a roll in
  the prompt (`3d6+d20+2`) instead of rolling straight away; Space, Enter or a
  click on the tray throws it.
- While the dice tumble, the total spins through possible values and lands on
  the result when they settle.
- Totals and highlights are red instead of gold.
- `roll` and `--repl` underline the part of an invalid expression that is
  wrong.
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

### Removed

- Named presets: the `--save`, `--list` and `--delete` options, and reading
  `~/.config/roll/presets.toml`. Preset names are no longer accepted by
  `roll`, `--tui` or `--gui`. The file is left in place, untouched.
- The `-n` / `--times` option.
- The `--stats` and `--json` options. `roll_stats()` remains in the library.
- The TUI's statistics, distribution chart, presets sidebar and separate
  history and help screens. `--dist` and the probability options still work
  on the command line.

### Fixed

- An expression whose total does not fit in a 64-bit integer, such as
  `d6+9223372036854775807+1`, is rejected with an error instead of panicking
  or wrapping around. The library reports it as
  `ParseErrorKind::TotalOutOfRange`.
- `roll_stats()` no longer overstates the minimum and mean when a keep rule
  asks for more dice than were rolled (`2d6kh5` has a minimum of 2, not 5),
  and no longer overflows for a die with `u32::MAX` sides.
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
