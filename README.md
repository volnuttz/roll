# roll

A dice roller for tabletop RPGs. Supports standard dice notation,
advantage/disadvantage, keep-highest/lowest, exact probability computation, with
a terminal UI and a desktop window of animated 3D dice.

Install the `rollcli` package; the command is `roll`.

![roll --3d: a red felt tray with a d4, d6, d8, d10, d12 and d20 totalling 29 and a row of dice buttons](docs/images/3d-window.png)

## Usage

```
roll <expression> [options]
roll --tui [expression]
roll --3d [expression]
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
# 4d6kh3 => [6, 5, 3] = 14
# > quit
```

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
tray with the same physics as `--3d`. While they roll, the total spins through
possible values and lands on the result when the dice settle. Dice that do not
count (dropped by a keep rule, or in the losing advantage roll) are dimmed.

| Key | Action |
|---|---|
| `1` to `6` | Add a d4, d6, d8, d10, d12 or d20 to the roll |
| `a` / `d` | Toggle advantage / disadvantage (an empty roll becomes `d20`) |
| `+` / `-` | Raise or lower the flat bonus |
| `Backspace` | Remove the last die |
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

Use `--3d` to open a desktop window where 3D dice tumble across a felt tray:

```
roll --3d 2d6+1d20+3
roll --3d adv d20+5     # both advantage rolls are thrown; the losing die is dimmed
roll --3d               # opens an empty tray
```

The window works like the TUI: click the dice buttons (or press `1` to `6`) to
build a roll in the prompt, then press Space or click the tray to throw it.

| Action | Effect |
|---|---|
| Click a die button, or press `1` to `6` | Add that die (shift for two) |
| **adv** / **dis**, or `A` / `D` | Toggle advantage / disadvantage |
| `+` / `-`, `Backspace` | Change the bonus, remove the last die |
| `Space`, `Enter`, click the tray or **roll** | Throw the roll |
| Press `/`, type, press Enter | Throw any expression |
| Press `R` | Throw the last roll again |
| `H` or the `≡` icon | Show this session's history; click an entry to throw it again |
| `T` or the colour dots | Open the theme panel |
| `Esc` | Close a panel, or clear the roll |

![Advantage: two d20s, the losing 1 dimmed and the kept 7 counted](docs/images/3d-advantage.png)

`roll` decides every result with the same random number generator as normal
rolls and prints each one in the terminal, with dice dropped by `kh`/`kl` in
parentheses. The dice are simulated with real physics and then labelled so the
faces that land on top show the rolled values. Dice that do not count (dropped
by a keep rule, or in the losing advantage roll) are dimmed when they settle.

The theme panel (the two colour dots at the top right, or `T`) switches between
dark and light mode and sets the tray and dice colours, from presets or a
colour picker. The numbers on the dice turn
black or white automatically for contrast, and the choice is remembered for the
next session.

![Light mode with a navy tray, ruby dice and the theme panel open; the 2 dropped by 4d6kh3 is struck through](docs/images/3d-light-theme.png)

d4, d6, d8, d10, d12 and d20 are thrown in 3D, up to 30 dice per roll. Other
sizes, such as d3 or d100, are rolled and counted but only listed as numbers.
`--3d` cannot be combined with the probability, distribution, REPL or TUI
options.

The window is part of every build; no extra features or system packages are
needed to install `roll`. It draws with the GPU through Vulkan, Metal, DirectX
12 or OpenGL, whichever the system offers. On Linux it needs a graphical
session (X11 or Wayland) when it opens; plain rolls, the REPL and the TUI keep
working over SSH and on machines without a display.

## Using roll as a library

The dice parser, roller and probability functions are a Rust library, `roll`,
in the same `rollcli` package. Turn off the default features to leave out the
command line, the TUI and the 3D window; the library then depends only on
`rand`:

```toml
[dependencies]
rollcli = { version = "0.6", default-features = false }
# Serialize / Deserialize for the expression and roll types:
# rollcli = { version = "0.6", default-features = false, features = ["serde"] }
```

The library is imported as `roll`:

```rust
use roll::{DiceExpr, ProbabilityQuery, exact_query_probability, roll_detailed};

// Parse and roll in one call.
let total = roll::roll("4d6kh3")?.total;

// Or parse once, then roll with any `rand::Rng` (seeded ones included).
let expr: DiceExpr = "adv d20+5".parse()?;
let result = roll_detailed(&expr, &mut rand::rng());
for die in &result.attempts[result.chosen].dice {
    println!("d{} = {} (kept: {})", die.sides, die.value, die.kept);
}

let p = exact_query_probability(&"d20+5".parse()?, ProbabilityQuery::AtLeast(15));
```

`roll_detailed()` keeps every die, including those dropped by `kh`/`kl` and
both advantage attempts; `roll_value()` returns only the total, and
`roll_stats()`, `compute_distribution()` and `estimate_query_probability()`
give bounds, histograms and simulated probabilities. See
[`examples/library.rs`](examples/library.rs) (`cargo run --example library
--no-default-features`) and the API documentation on docs.rs.

| Feature | Default | Adds |
|---|---|---|
| `app` | yes | The `roll` and `roll-dice` executables, the TUI and the 3D window |
| `serde` | no | `Serialize` and `Deserialize` for the library types |

## Building

```
cargo build --release
```

## Installing

With Rust installed, get the package from crates.io:

```
cargo install rollcli
```

Prebuilt Linux, macOS, and Windows archives are available from the
[GitHub Releases](https://github.com/volnuttz/roll/releases) page. Verify the
download against the accompanying `SHA256SUMS.txt`, then place the `roll`
binary on your `PATH`.

### Desktop app

Every install also includes `roll-dice`, which opens the 3D dice window on its
own, for launching from the desktop instead of a terminal. `roll-dice` with an
expression, such as `roll-dice 2d6+3`, rolls it when the window opens, like
`roll --3d 2d6+3`.

- **Windows:** `roll-dice.exe` in the release zip has the app icon and opens
  without a console window. Pin it to Start or the taskbar, or create a
  shortcut to it.
- **macOS:** open the `.dmg` from the release and drag **Roll Dice** to
  Applications. The app is not notarized, so the first time macOS refuses to
  open it: go to **System Settings → Privacy & Security** and click **Open
  Anyway** (or run `xattr -dr com.apple.quarantine "/Applications/Roll Dice.app"`).
- **Linux:** the release archive includes `roll-dice.desktop` and
  `roll-dice.png`. To add **Roll Dice** to your applications menu:

  ```sh
  install -Dm755 roll roll-dice -t ~/.local/bin
  install -Dm644 roll-dice.desktop -t ~/.local/share/applications
  install -Dm644 roll-dice.png ~/.local/share/icons/hicolor/512x512/apps/roll-dice.png
  ```

  `~/.local/bin` must be on your `PATH`. After `cargo install rollcli`, copy
  the two files from the repository's `packaging/` directory the same way.

## License

MIT. The `roll` binary also embeds egui's default fonts (Ubuntu Light, Hack and
Noto Emoji), which keep their own open font licences: the Ubuntu Font Licence,
the Hack licence and the SIL Open Font License.

## Documentation

- [Dice expression syntax](docs/DICE-SYNTAX.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Contributing](docs/CONTRIBUTING.md)
- [Release process](docs/RELEASING.md)
- [Security policy](docs/SECURITY.md)
- [Changelog](docs/CHANGELOG.md)
