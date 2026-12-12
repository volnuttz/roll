//! Analytical minimum, maximum and mean.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::DiceExpr;

/// Theoretical statistics for a dice expression (min, max, mean).
///
/// Computed analytically; does not account for advantage/disadvantage.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct RollStats {
    /// The lowest possible total.
    pub min: i64,
    /// The highest possible total.
    pub max: i64,
    /// The average total.
    pub mean: f64,
}

/// Compute theoretical min, max, and mean for a [`DiceExpr`].
///
/// Ignores advantage/disadvantage (those require simulation to compute exactly).
/// For keep groups, uses the kept count to compute bounds (not statistically
/// exact for `kh`/`kl`, but gives useful ballpark figures).
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "counts and sides far below 2^52"
)]
pub fn roll_stats(expr: &DiceExpr) -> RollStats {
    let mut min = expr.flat_bonus;
    let mut max = expr.flat_bonus;
    let mut mean = expr.flat_bonus as f64;

    for g in &expr.groups {
        let kept = g.kept();
        min += i64::from(kept);
        max += i64::from(kept) * i64::from(g.sides);
        mean += f64::from(g.sides).midpoint(1.0) * f64::from(kept);
    }

    RollStats { min, max, mean }
}

#[cfg(test)]
mod tests {
    use crate::*;
    use std::prelude::rust_2024::*;

    // ---- roll_stats tests ----

    #[test]
    fn roll_stats_d6() {
        let expr = parse_expr("d6").unwrap();
        let stats = roll_stats(&expr);
        assert_eq!(stats.min, 1);
        assert_eq!(stats.max, 6);
        assert!((stats.mean - 3.5).abs() < f64::EPSILON);
    }

    #[test]
    fn roll_stats_with_bonus() {
        let expr = parse_expr("2d6+5").unwrap();
        let stats = roll_stats(&expr);
        assert_eq!(stats.min, 7);
        assert_eq!(stats.max, 17);
        assert!((stats.mean - 12.0).abs() < f64::EPSILON);
    }

    #[test]
    fn roll_stats_keep_highest() {
        // 4d6kh3: keep 3 dice
        let expr = parse_expr("4d6kh3").unwrap();
        let stats = roll_stats(&expr);
        assert_eq!(stats.min, 3);
        assert_eq!(stats.max, 18);
    }

    #[test]
    fn roll_stats_keep_more_than_rolled_keeps_every_die() {
        let stats = roll_stats(&parse_expr("2d6kh5").unwrap());
        assert_eq!((stats.min, stats.max), (2, 12));
        assert!((stats.mean - 7.0).abs() < f64::EPSILON);
    }

    #[test]
    fn roll_stats_with_the_largest_die() {
        let stats = roll_stats(&parse_expr("d4294967295").unwrap());
        assert_eq!(stats.max, i64::from(u32::MAX));
    }
}
