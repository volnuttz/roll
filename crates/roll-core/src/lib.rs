//! Dice-expression parsing, rolling and probability for tabletop RPGs.
//!
//! Supports standard dice notation (`2d10+4`), advantage and disadvantage
//! (`adv d20+5`), keep-highest/lowest (`4d6kh3`), and exact or Monte Carlo
//! probabilities. This is the library behind the `roll` command of
//! [`rollcli`](https://crates.io/crates/rollcli); it has no command-line,
//! terminal or GPU dependencies.
//!
//! # Examples
//!
//! Roll an expression in one call (with the default `std` feature):
//!
//! ```
//! # #[cfg(feature = "std")] {
//! let roll = roll_core::roll("4d6kh3+2").unwrap();
//! assert!((5..=20).contains(&roll.total));
//! # }
//! ```
//!
//! Parse once, then roll with any [`rand::Rng`], inspect every die or compute
//! probabilities:
//!
//! ```
//! use rand::SeedableRng;
//! use rand::rngs::StdRng;
//! use roll_core::{DiceExpr, Modifier, ProbabilityQuery};
//!
//! let expr: DiceExpr = "2d10+4".parse().unwrap();
//! assert_eq!(expr.flat_bonus, 4);
//! assert_eq!(expr.modifier, Modifier::None);
//! assert_eq!(expr.groups[0].count, 2);
//! assert_eq!(expr.groups[0].sides, 10);
//!
//! let mut rng = StdRng::seed_from_u64(7); // reproducible rolls
//! let roll = expr.roll(&mut rng);
//! assert_eq!(roll.attempts[0].dice.len(), 2);
//!
//! let p = expr.exact_probability(ProbabilityQuery::AtLeast(24)).unwrap();
//! assert!((p - 0.01).abs() < 1e-12);
//! ```
//!
//! Errors point at the part of the input that is wrong:
//!
//! ```
//! let err = roll_core::parse_expr("2d6+3x").unwrap_err();
//! assert_eq!(err.to_string(), "invalid token: '3x'");
//! assert_eq!(err.span(), 4..6);
//! ```
//!
//! # Features
//!
//! - `std` (default): [`roll()`], which rolls with the thread-local
//!   generator. Without it the crate is `no_std` (it needs `alloc`) and every
//!   roll takes a caller's RNG, which suits embedded targets and
//!   `wasm32-unknown-unknown`.
//! - `serde`: `Serialize` and `Deserialize` for the expression and roll types.

#![no_std]
#![warn(missing_docs)]

extern crate alloc;
#[cfg(any(feature = "std", test))]
extern crate std;

mod distribution;
mod error;
mod expr;
mod parse;
mod probability;
mod roll;
mod stats;

pub use distribution::{compute_distribution, render_distribution};
pub use error::{ParseError, ParseErrorKind};
pub use expr::{DiceExpr, DiceGroup, Keep, Modifier};
pub use parse::parse_expr;
pub use probability::{ProbabilityQuery, estimate_query_probability, exact_query_probability};
#[expect(deprecated, reason = "re-exported until they are removed")]
pub use probability::{estimate_probability, exact_probability};
#[cfg(feature = "std")]
pub use roll::roll;
pub use roll::{
    DetailedRoll, DieRoll, RollAttempt, VerboseRoll, roll_detailed, roll_value, roll_verbose,
};
#[expect(deprecated, reason = "re-exported until they are removed")]
pub use roll::{format_rolls, roll_once};
pub use stats::{RollStats, roll_stats};

/// The generator every unit test starts from.
#[cfg(test)]
fn seeded_rng() -> rand::rngs::StdRng {
    rand::SeedableRng::seed_from_u64(42)
}
