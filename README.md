# roll

A dice roller for tabletop RPGs. Supports standard dice notation,
advantage/disadvantage, keep-highest/lowest, exact probability computation, and
named presets, with a terminal UI and a desktop window of animated 3D dice.

Install the `rollcli` package; the command is `roll`.

![roll --3d: a red felt tray with a d4, d6, d8, d10, d12 and d20 totalling 32, roll history, and dice buttons](docs/images/3d-window.png)

## Usage

```
roll <expression> [options]
roll --tui [expression]
roll --3d [expression]
roll --repl
roll --save <name> <expression>
roll --list
roll --delete <name>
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

### Rolling multiple times

Use `-n` / `--times` to roll the same expression several times at once:

```
roll 2d6+3 -n 5
# #1: 2d6+3 => [4, 2] (+3) = 9
# #2: 2d6+3 => [6, 1] (+3) = 10
# ...
```

### Theoretical statistics

Use `--stats` to print the theoretical min, max, and mean alongside any output:

```
roll 2d6+3 --stats
# 2d6+3 => [5, 3] (+3) = 11
#   [min=5, max=15, mean=10.00]
```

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

### JSON output

Use `--json` with rolls, statistics, probability queries, or distributions to
emit one machine-readable JSON document:

```sh
roll 2d6+3 -n 2 --stats --json
roll d20 --prob-eq 20 --json
roll 2d6 --dist --json
```

Probability values in JSON are fractions between `0.0` and `1.0`; `percent`
contains the corresponding percentage. Simulated results also include the
simulation count.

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

### Named presets

Save frequently-used expressions as named presets stored in
`~/.config/roll/presets.toml`:

```
roll --save attack "adv d20+7"
# Saved preset 'attack' = 'adv d20+7'.

roll --list
# Saved presets:
#   attack = adv d20+7

roll attack
# adv 1d20+7 => [17] vs [9] (+7) = 24

roll --delete attack
# Deleted preset 'attack'.
```

Preset names are resolved case-insensitively before the input is parsed as a
dice expression. Any roll option (`--times`, `--stats`, probability queries, `--dist`)
works normally with presets.

### Interactive TUI

Use `--tui` / `-t` to launch a full-screen terminal interface:

```
roll --tui
roll adv d20+5 --tui   # opens TUI with expression pre-filled
```

The TUI has three screens:

- **Roller** — type a dice expression and press Enter to roll. Results show
  individual dice with natural-max/natural-min highlighting, plus an
  auto-generated distribution chart. A presets sidebar (Tab) lets you browse
  and roll saved presets.
- **History** — scrollable log of all rolls from the current session (F2).
- **Help** — key binding reference overlay (F1).

#### Key bindings

| Key | Action |
|---|---|
| `Enter` | Roll the current expression |
| `Tab` | Toggle presets sidebar |
| `F1` | Toggle help overlay |
| `F2` | Open history screen |
| `Up` / `Down` | Navigate input history (Roller) |
| `Left` / `Right` | Move cursor within input |
| `j` / `k` | Navigate presets list (when sidebar focused) |
| `d` | Delete selected preset (press twice to confirm) |
| `[` / `]` | Move distribution target left / right |
| `PageUp` / `PageDown` | Scroll history (History screen) |
| `Ctrl+A` / `Ctrl+E` | Move cursor to start / end of input |
| `Ctrl+U` | Clear input line |
| `Esc` | Dismiss error, close sidebar/overlay, or quit |
| `Ctrl+C` | Quit immediately |

### 3D dice window

Use `--3d` to open a desktop window where 3D dice tumble across a felt tray:

```
roll --3d 2d6+1d20+3
roll --3d adv d20+5     # both advantage rolls are thrown; the losing die is dimmed
roll --3d fireball      # preset names work too
roll --3d               # opens an empty tray
```

In the window:

| Action | Rolls |
|---|---|
| Click a die button (d4 to d20) | one die of that size |
| Shift-click a die button | two of them |
| **Adv** / **Dis** | `adv d20` / `dis d20` |
| Press `/`, type, press Enter | any expression or preset name |
| Press `R` | the last roll again |
| Click a history entry | that roll again |

![Advantage: two d20s, the losing 12 dimmed and the kept 15 counted](docs/images/3d-advantage.png)

`roll` decides every result with the same random number generator as normal
rolls and prints each one in the terminal, with dice dropped by `kh`/`kl` in
parentheses. The dice are simulated with real physics and then labelled so the
faces that land on top show the rolled values. Dice that do not count (dropped
by a keep rule, or in the losing advantage roll) are dimmed when they settle.

The **Theme** button switches between dark and light mode and sets the tray and
dice colours, from presets or a colour picker. The numbers on the dice turn
black or white automatically for contrast, and the choice is remembered for the
next session.

![Light mode with a navy tray, ruby dice and the theme panel open; the die dropped by 4d6kh3 is dimmed](docs/images/3d-light-theme.png)

d4, d6, d8, d10, d12 and d20 are thrown in 3D, up to 30 dice per roll. Other
sizes, such as d3 or d100, are rolled and counted but only listed as numbers.
`--3d` cannot be combined with the probability, distribution, JSON, REPL, TUI
or preset-management options.

The window is part of every build; no extra features or system packages are
needed to install `roll`. It draws with the GPU through Vulkan, Metal, DirectX
12 or OpenGL, whichever the system offers. On Linux it needs a graphical
session (X11 or Wayland) when it opens; plain rolls, the REPL and the TUI keep
working over SSH and on machines without a display.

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
