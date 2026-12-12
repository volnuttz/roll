# roll-core

Dice-expression parsing, rolling and probability for tabletop RPGs. This is the
library behind the [`roll`](https://crates.io/crates/rollcli) command, without
its command-line, terminal or GPU dependencies: it needs only `rand`, and it
works in `no_std` (with `alloc`) and WebAssembly.

```toml
[dependencies]
roll-core = "0.1"
```

```rust
use roll_core::{DiceExpr, ProbabilityQuery};

// Parse and roll in one call, with the thread-local generator.
let total = roll_core::roll("4d6kh3")?.total;

// Or parse once and roll with any `rand::Rng`, seeded ones included.
let expr: DiceExpr = "adv d20+5".parse()?;
let roll = expr.roll(&mut rand::rng());
for die in &roll.attempts[roll.chosen].dice {
    println!("d{} = {} (kept: {})", die.sides, die.value, die.kept);
}

// Exact probability where possible (no advantage or keep rules), otherwise
// a simulation.
let query = ProbabilityQuery::AtLeast(15);
let p = expr
    .exact_probability(query)
    .unwrap_or_else(|| expr.estimate_probability(query, 100_000, &mut rand::rng()));
```

## Expressions

| Expression | Meaning |
|---|---|
| `2d10+4` | Roll 2d10, add 4 |
| `adv d20+5` / `dis d20-1` | Roll twice, keep the higher / lower result |
| `2d6+1d4+3` | Several dice groups and a flat bonus |
| `4d6kh3` / `4d6kl1` | Keep the highest 3 / lowest 1 dice |

The full grammar is in
[docs/DICE-SYNTAX.md](https://github.com/volnuttz/roll/blob/main/docs/DICE-SYNTAX.md).

## What a roll gives you

`DiceExpr::roll` returns a `DetailedRoll`: every die rolled, including those
dropped by `kh`/`kl` (`kept: false`), both attempts for advantage or
disadvantage, the index of the attempt that counts, and the total.
`roll_total` returns only the total, `stats` the theoretical minimum, maximum
and mean, and `distribution` a histogram of simulated results.

## Errors

A `ParseError` has a `kind()` (a `#[non_exhaustive]` `ParseErrorKind`) and a
`span()`: the byte range of the input it refers to, ready to underline:

```rust
let err = roll_core::parse_expr("2d6+3x").unwrap_err();
assert_eq!(err.to_string(), "invalid token: '3x'");
assert_eq!(err.span(), 4..6);
```

## Features

| Feature | Default | Adds |
|---|---|---|
| `std` | yes | `roll()`, which uses the thread-local generator |
| `serde` | no | `Serialize` / `Deserialize` for expressions, rolls, stats and queries |

### `no_std` and WebAssembly

With `default-features = false` the crate is `no_std` and depends on `rand`
without its operating-system generator, so it builds for targets such as
`thumbv7em-none-eabi` and `wasm32-unknown-unknown`. Pass your own generator,
for example a `rand::rngs::SmallRng` or a ChaCha generator seeded from
`crypto.getRandomValues` in the browser:

```toml
roll-core = { version = "0.1", default-features = false }
```

```rust,ignore
let expr: roll_core::DiceExpr = "2d6+3".parse()?;
let total = expr.roll_total(&mut my_rng);
```

To keep the `std` feature on `wasm32-unknown-unknown`, enable `getrandom`'s
`wasm_js` backend in your own crate, as the
[getrandom documentation](https://docs.rs/getrandom) describes.

## Licence

MIT
