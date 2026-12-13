# roll

[![crates.io](https://img.shields.io/crates/v/rollcli.svg)](https://crates.io/crates/rollcli)
[![roll-core on docs.rs](https://img.shields.io/docsrs/roll-core?label=roll-core%20docs)](https://docs.rs/roll-core)
[![Quality](https://github.com/volnuttz/roll/actions/workflows/quality.yml/badge.svg)](https://github.com/volnuttz/roll/actions/workflows/quality.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](https://github.com/volnuttz/roll/blob/main/LICENSE)

**Dice for tabletop RPGs, from a one-line roll in your shell to a tray of 3D
dice on your desktop.**

`roll` reads the notation you already use at the table (`2d10+4`,
`adv d20+5`, `4d6kh3`), rolls it, and shows every die so you can see how the
total came about. It can also tell you how likely a result is, exactly where
the maths allows and by simulation where it does not, before you commit to
that attack or that saving throw.

![roll --gui: a red felt tray with a d4, d6, d8, d10, d12 and d20 totalling 29 and a row of dice buttons](https://raw.githubusercontent.com/volnuttz/roll/main/docs/images/3d-window.png)

## Features

- **Familiar dice notation:** dice groups, flat bonuses, advantage and
  disadvantage, keep-highest and keep-lowest
  ([full syntax](https://github.com/volnuttz/roll/blob/main/docs/DICE-SYNTAX.md)).
- **Transparent results:** every die is printed, dropped dice included, so a
  roll is never a black box.
- **Probabilities:** the chance of at least, at most, exactly or within a
  range of values, plus a histogram of the whole distribution.
- **Four ways to play:** one-off rolls on the command line, an interactive
  REPL, a full-screen terminal UI, and a desktop window where physically
  simulated 3D dice tumble across a felt tray.
- **One binary, no setup:** prebuilt for Linux, macOS and Windows; the 3D
  window needs no extra packages and the terminal modes work over SSH.
- **A reusable library:** the parser, roller and probability engine are a
  separate `no_std` crate, [`roll-core`](#for-developers), that also runs in
  WebAssembly.

- **In the browser too:** the 3D dice tray runs as a web page at
  <https://volnuttz.github.io/roll/>, with nothing to install.

**Playing?** Start with [Quick start](#quick-start) and [Usage](#usage), or
[try the dice in your browser](https://volnuttz.github.io/roll/).
**Building something?** Jump to [For developers](#for-developers).

## Quick start

Download a prebuilt binary from
[GitHub Releases](https://github.com/volnuttz/roll/releases), or install it
with Rust's package manager (the package is `rollcli`; the command is `roll`):

```sh
cargo install rollcli
```

Then roll:

```console
$ roll 2d10+4
2d10+4 => [7, 5] (+4) = 16

$ roll 4d6kh3                  # an ability score: keep the highest three
4d6kh3 => [6, ~2~, 5, 3] = 14

$ roll adv d20+5               # advantage: roll twice, keep the higher
adv 1d20+5 => [18] vs [7] (+5) = 23

$ roll 2d6 --prob-ge 7         # how likely is 7 or more?
P(2d6 >= 7) = 58.3333% (exact)

$ roll --gui                   # open the 3D dice tray
```

Each line reads as *expression => dice => total*. Dice are listed in the
order they were rolled, one `[...]` per dice group; a bonus appears as
`(+4)`, and dice dropped by `kh`/`kl` are written between tildes (`~2~`) and
do not count towards the total.

See [Installing](#installing) for checksums and platform requirements.

## Usage

```
roll <expression> [options]
roll --tui [expression]
roll --gui [expression]
roll --repl
roll --version
```

### Dice expressions

| Expression | Meaning |
|---|---|
| `2d10+4` | Roll 2d10, add 4 |
| `d20` | Roll a single d20 |
| `adv d20+5` | Roll d20 with advantage (take higher), add 5 |
| `dis d20-1` | Roll d20 with disadvantage (take lower), subtract 1 |
| `2d6+1d4+3` | Multiple dice groups with a flat bonus |
| `4d6kh3` | Roll 4d6, keep the highest 3 (D&D ability scores) |
| `4d6kl1` | Roll 4d6, keep the lowest 1 |

### Probability estimation

Use `--prob-ge` to calculate the chance of rolling at least a given value.
For simple expressions (no advantage/disadvantage, no keep), the result is
computed **exactly** via polynomial convolution; otherwise it falls back to
Monte Carlo simulation:

```
roll d20 --prob-ge 15
# P(1d20 >= 15) = 30.0000% (exact)

roll adv d20 --prob-ge 15
# P(adv 1d20 >= 15) = 50.97% (509700 / 1000000 sims)
```

The number of simulations defaults to 1,000,000 and can be changed with the `SIMS`
environment variable (e.g. `SIMS=500000 roll d20 --prob-ge 15`).

Additional queries can calculate the probability of an exact result, a result
at or below a target, or a result in an inclusive range:

```sh
roll 2d6 --prob-eq 7       # P(2d6 == 7)
roll 2d6 --prob-le 4       # P(2d6 <= 4)
roll 2d6 --prob-range 6..9 # P(2d6 in 6..9)
```

### Distribution histogram

Use `--dist` to see the full probability distribution as an ASCII histogram.
Cannot be combined with a probability query.

```
roll 2d6 --dist
# Distribution for 2d6 (1000000 simulations):
#  2 |  2.8% ███
#  3 |  5.5% ██████
#  ...
```

The simulation count defaults to 1,000,000 and can be changed with the `SIMS`
environment variable.

### Interactive REPL

Use `--repl` to drop into an interactive session where you can type expressions
one per line without re-invoking the binary:

```
roll --repl
# Roll REPL — type a dice expression or 'quit' to exit.
# > adv d20+5
# adv 1d20+5 => [18] vs [7] (+5) = 23
# > 4d6kh3
# 4d6kh3 => [6, ~2~, 5, 3] = 14
# > quit
```

In a terminal, dropped dice are also dimmed and struck through, and the
losing `adv`/`dis` roll is dimmed. Set `NO_COLOR` to turn the styling off;
piped output is always plain text.

### Interactive TUI

Use `--tui` / `-t` for a full-screen terminal version of the 3D dice window,
drawn in ASCII:

```
roll --tui
roll adv d20+5 --tui   # rolls the expression as soon as the TUI opens
```

The screen is kept minimal: a prompt on the top row, the felt tray filling the
middle, the total centred below it, and one row of dice buttons at the bottom.
You build a roll by picking dice, then throw it: press `2` three times and `6`
once and the prompt shows `3d6+d20`; press Space and the dice tumble across the
tray with the same physics as `--gui`. While they roll, the total spins through
possible values and lands on the result when the dice settle. Dice that do not
count (dropped by a keep rule, or in the losing advantage roll) are dimmed.

The right end of the prompt shows the odds of the roll you are building: its
range and average, such as `6–25 · avg 15.5`. Press `]` or `[` to set a target
(it starts at the average) and the chance of meeting it joins them, as in
`≥17 45%`; `x` clears it. Keep rules and advantage are worked out exactly; very
large pools are simulated and marked `≈`. Under each result, a note says how
rare the total was, such as `top 5%`. A natural 20 or natural 1 on a d20 that
counts is named beside the total, which turns gold or blue, and the die glows
on the tray.

| Key | Action |
|---|---|
| `1` to `6` | Add a d4, d6, d8, d10, d12 or d20 to the roll |
| `a` / `d` | Toggle advantage / disadvantage (an empty roll becomes `d20`) |
| `+` / `-` | Raise or lower the flat bonus |
| `Backspace` | Remove the last die |
| `[` / `]` | Lower or raise the target shown with the odds; `x` clears it |
| `Space` / `Enter` | Throw the roll in the prompt |
| `r` | Throw the last roll again |
| `/` or `i` | Type an expression; `Enter` throws it, `Esc` leaves the prompt |
| `h` | Show or hide the history of this session; `Up` / `Down` pick an entry and `Enter` throws it again |
| `t` | Switch between dark and light mode |
| `c` / `C` | Next tray colour / next dice colour |
| `Esc` | Close the history, then clear the roll, then quit |
| `q` / `Ctrl+C` | Quit |

The mouse works too: click a die button to add it (shift-click adds two),
click the tray or **↵ roll** to throw, click the prompt to type, and use the
small controls at the top right: `≡` for history, the two dots for the tray and
dice colours, and `◐` for dark or light mode. Every roll is printed in the
terminal when the TUI closes. Theme choices last for the session only. The TUI
uses 24-bit colour; most modern terminals support it.

### 3D dice window

Use `--gui` (or `-g`) to open a desktop window where 3D dice tumble across a felt tray:

```
roll --gui 2d6+1d20+3
roll --gui adv d20+5     # both advantage rolls are thrown; the losing die is dimmed
roll --gui               # opens an empty tray
```

The window works like the TUI: click the dice buttons (or press `1` to `6`) to
build a roll in the prompt, then press Space or click the tray to throw it.
The odds, the target, the `top 5%` note and the natural 20 and natural 1
glow work as in the TUI.

| Action | Effect |
|---|---|
| Click a die button, or press `1` to `6` | Add that die (shift for two) |
| **adv** / **dis**, or `A` / `D` | Toggle advantage / disadvantage |
| `+` / `-`, `Backspace` | Change the bonus, remove the last die |
| `[` / `]`, `X` | Lower or raise the target shown with the odds, or clear it |
| `Space`, `Enter`, click the tray or **roll** | Throw the roll |
| Press `/`, type, press Enter | Throw any expression |
| Press `R` | Throw the last roll again |
| `H` or the `≡` icon | Show this session's history; click an entry to throw it again |
| `T` or the colour dots | Open the theme panel |
| `Esc` | Close a panel, or clear the roll |

![Advantage: two d20s, the losing 1 dimmed and the kept 7 counted](https://raw.githubusercontent.com/volnuttz/roll/main/docs/images/3d-advantage.png)

`roll` decides every result with the same random number generator as normal
rolls and prints each one in the terminal, with dice dropped by `kh`/`kl`
between tildes. The dice are simulated with real physics and then labelled so the
faces that land on top show the rolled values. Dice that do not count (dropped
by a keep rule, or in the losing advantage roll) are dimmed when they settle.

The theme panel (the two colour dots at the top right, or `T`) switches between
dark and light mode and sets the tray and dice colours, from presets or a
colour picker. The numbers on the dice turn
black or white automatically for contrast, and the choice is remembered for the
next session.

![Light mode with a navy tray, ruby dice and the theme panel open; the 2 dropped by 4d6kh3 is struck through](https://raw.githubusercontent.com/volnuttz/roll/main/docs/images/3d-light-theme.png)

d4, d6, d8, d10, d12 and d20 are thrown in 3D, up to 30 dice per roll.
d100 is thrown as two d10s, a tens die (`00` to `90`) and a units die (`00`
and `0` read 100). Other sizes, such as d3 or d30, are rolled and counted but
only listed as numbers.
`--gui` cannot be combined with the probability, distribution, REPL or TUI
options.

The window is part of every build; no extra features or system packages are
needed to install `roll`. It draws with the GPU through Vulkan, Metal, DirectX
12 or OpenGL, whichever the system offers. On Linux it needs a graphical
session (X11 or Wayland) when it opens; plain rolls, the REPL and the TUI keep
working over SSH and on machines without a display.

### In the browser

The same 3D tray runs as a web page at <https://volnuttz.github.io/roll/>.
It works like `--gui`, with the same buttons and keys. Add `?roll=` to the
address to throw a roll as the page opens, for example
<https://volnuttz.github.io/roll/?roll=2d6%2B1d20%2B3> (`%2B` is `+`).

The page needs a browser with WebGPU or WebGL2 (any current desktop or mobile
browser). The theme is saved in the browser. Rolls are not printed anywhere,
so use the history panel (`H`) to look back. The web version is built from
this repository and updated whenever `main` changes, so it can be ahead of
the latest release; it is not a crate and is not installed by `cargo install`.

## Installing

With Rust installed, get the package from crates.io:

```
cargo install rollcli
```

Prebuilt Linux, macOS, and Windows archives are available from the
[GitHub Releases](https://github.com/volnuttz/roll/releases) page. Verify the
download against the accompanying `SHA256SUMS.txt`, then place the `roll`
binary on your `PATH`. The Linux binary needs glibc 2.31 or newer (Ubuntu
20.04, Debian 11, Fedora 32 or later).

## For developers

This repository is a Cargo workspace with three crates. Only two of them are
published on crates.io; the third is the web page, which lives only in this
repository:

| Crate | Path | Published | What it is |
|---|---|---|---|
| [`roll-core`](https://github.com/volnuttz/roll/blob/main/crates/roll-core/README.md) | `crates/roll-core/` | [crates.io](https://crates.io/crates/roll-core) | The dice library: parser, roller, probability and statistics. `no_std` (`core` + `alloc`), depends only on `rand` and optional `serde`. |
| `rollcli` | `crates/roll-cli/` | [crates.io](https://crates.io/crates/rollcli) | The `roll` executable (CLI, REPL, TUI and 3D window) and a `roll` library that re-exports `roll-core`. |
| [`roll-web`](https://github.com/volnuttz/roll/blob/main/crates/roll-web/README.md) | `crates/roll-web/` | No (`publish = false`) | The browser version of the 3D window, deployed to [GitHub Pages](https://volnuttz.github.io/roll/). It reuses the window code from `crates/roll-cli/src/`. |

If you depend on `roll` from crates.io, `roll-web` is not part of what you
download, and nothing in it is public API.

### Using roll as a library

To roll dice in your own program, a bot or a web page, depend on `roll-core`.
It has no command-line, terminal or GPU dependencies, and works in `no_std`
and WebAssembly:

```toml
[dependencies]
roll-core = "0.2"
# no_std / wasm32-unknown-unknown, with your own RNG:
# roll-core = { version = "0.2", default-features = false }
# Serialize / Deserialize for expressions and rolls:
# roll-core = { version = "0.2", features = ["serde"] }
```

```rust
use roll_core::{DiceExpr, ProbabilityQuery};

let total = roll_core::roll("4d6kh3")?.total;      // parse and roll

let expr: DiceExpr = "adv d20+5".parse()?;         // parse once
let roll = expr.roll(&mut rand::rng());            // any rand::Rng, seeded too
for die in &roll.attempts[roll.chosen].dice {      // every die, dropped ones too
    println!("d{} = {} (kept: {})", die.sides, die.value, die.kept);
}
let p = expr.exact_probability(ProbabilityQuery::AtLeast(15)); // None with adv

match roll_core::parse_expr("2d6+3x") {
    Err(e) => assert_eq!(e.span(), 4..6),          // byte range of the problem
    Ok(_) => unreachable!(),
}
```

See the [roll-core README](https://github.com/volnuttz/roll/blob/main/crates/roll-core/README.md), the example in
`crates/roll-core/examples/basic.rs` (`cargo run -p roll-core --example basic`)
and the [API documentation on docs.rs](https://docs.rs/roll-core). The
`rollcli` package still exposes the same API as `roll` (`use roll::parse_expr`),
but pulls in the whole application; new integrations should use `roll-core`.

### Building and testing

The toolchain is pinned to the minimum supported Rust version, 1.88, in
`rust-toolchain.toml`; rustup picks it up automatically. No system packages
are needed, including for the 3D window, which loads X11/Wayland and GPU
drivers at run time.

```sh
cargo build --release          # target/release/roll
cargo run -- 2d10+4            # run from source
cargo test                     # both crates
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
```

The first build takes a few minutes because of the GUI and physics crates.
`AGENTS.md` and [Contributing](https://github.com/volnuttz/roll/blob/main/docs/CONTRIBUTING.md) list the remaining
checks (`roll-core` without default features, the WebAssembly build,
benchmarks and `cargo deny`).

### Where things live

- `crates/roll-core/src/`: parsing, rolling, exact and simulated probability.
- `crates/roll-cli/src/cli/`: flags, one-off rolls and probabilities, and the REPL.
- `crates/roll-cli/src/tui/` and `crates/roll-cli/src/gui/`: the terminal UI and the 3D window, both built on
  `crates/roll-cli/src/shared/` (rolling, the dice pool, colours, die geometry and physics).
- `crates/roll-web/`: the web page (not published). It compiles the window code
  above for WebAssembly; its [README](https://github.com/volnuttz/roll/blob/main/crates/roll-web/README.md)
  explains how to build and serve it locally.

[Architecture](https://github.com/volnuttz/roll/blob/main/docs/ARCHITECTURE.md) explains the module boundaries and how a
command flows through them. Contributions are welcome: read
[Contributing](https://github.com/volnuttz/roll/blob/main/docs/CONTRIBUTING.md) before opening a pull request.

## License

MIT. The `roll` binary also embeds egui's default fonts (Ubuntu Light, Hack and
Noto Emoji), which keep their own open font licences: the Ubuntu Font Licence,
the Hack licence and the SIL Open Font License.

## Documentation

- [Dice expression syntax](https://github.com/volnuttz/roll/blob/main/docs/DICE-SYNTAX.md)
- [Architecture](https://github.com/volnuttz/roll/blob/main/docs/ARCHITECTURE.md)
- [Contributing](https://github.com/volnuttz/roll/blob/main/docs/CONTRIBUTING.md)
- [Release process](https://github.com/volnuttz/roll/blob/main/docs/RELEASING.md)
- [Security policy](https://github.com/volnuttz/roll/blob/main/docs/SECURITY.md)
- [Changelog](https://github.com/volnuttz/roll/blob/main/docs/CHANGELOG.md)
