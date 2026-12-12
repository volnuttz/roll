//! Exact and simulated probabilities of a result.

use alloc::collections::BTreeMap;
use core::fmt;
use rand::Rng;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{DiceExpr, Keep, Modifier, roll_value};

/// A condition evaluated against a roll result.
///
/// New conditions may be added in minor versions, so matches need a `_` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum ProbabilityQuery {
    /// The result is this value or higher.
    AtLeast(i64),
    /// The result is this value or lower.
    AtMost(i64),
    /// The result is exactly this value.
    Equal(i64),
    /// The result is between the two values, both included.
    InclusiveRange(i64, i64),
}

/// The condition after the expression, as in `P(2d6 >= 8)`: `>= 8`, `<= 3`,
/// `== 7` or `in 5..9`.
impl fmt::Display for ProbabilityQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AtLeast(target) => write!(f, ">= {target}"),
            Self::AtMost(target) => write!(f, "<= {target}"),
            Self::Equal(target) => write!(f, "== {target}"),
            Self::InclusiveRange(min, max) => write!(f, "in {min}..{max}"),
        }
    }
}

impl ProbabilityQuery {
    /// Return whether `value` satisfies this query.
    #[must_use]
    pub fn matches(self, value: i64) -> bool {
        match self {
            Self::AtLeast(target) => value >= target,
            Self::AtMost(target) => value <= target,
            Self::Equal(target) => value == target,
            Self::InclusiveRange(min, max) => (min..=max).contains(&value),
        }
    }
}

/// Compute the exact probability of rolling at least `target` via polynomial convolution.
///
/// Returns `None` when the expression is too complex for analytical computation
/// (i.e. advantage/disadvantage is active, or any group uses a keep rule).
#[must_use]
#[deprecated(
    since = "0.2.0",
    note = "use `exact_query_probability` with `ProbabilityQuery::AtLeast`"
)]
pub fn exact_probability(expr: &DiceExpr, target: i64) -> Option<f64> {
    exact_query_probability(expr, ProbabilityQuery::AtLeast(target))
}

/// Compute an exact probability for a result query via polynomial convolution.
///
/// Returns `None` for expressions with advantage/disadvantage or keep rules.
#[must_use]
pub fn exact_query_probability(expr: &DiceExpr, query: ProbabilityQuery) -> Option<f64> {
    if expr.modifier != Modifier::None {
        return None;
    }
    if expr.groups.iter().any(|g| g.keep != Keep::All) {
        return None;
    }

    // Convolve uniform distributions for each individual die.
    let mut dist: BTreeMap<i64, f64> = BTreeMap::new();
    dist.insert(0, 1.0);

    for g in &expr.groups {
        let p = 1.0 / f64::from(g.sides);
        for _ in 0..g.count {
            let mut new_dist: BTreeMap<i64, f64> = BTreeMap::new();
            for (&val, &prob) in &dist {
                for face in 1..=g.sides {
                    *new_dist.entry(val + i64::from(face)).or_insert(0.0) += prob * p;
                }
            }
            dist = new_dist;
        }
    }

    let prob: f64 = dist
        .iter()
        .filter(|(value, _)| query.matches(**value + expr.flat_bonus))
        .map(|(_, &p)| p)
        .sum();
    Some(prob)
}

/// Estimate the probability of rolling at least `target` using Monte Carlo simulation.
#[must_use]
#[deprecated(
    since = "0.2.0",
    note = "use `estimate_query_probability` with `ProbabilityQuery::AtLeast`"
)]
pub fn estimate_probability(expr: &DiceExpr, target: i64, sims: u64, rng: &mut impl Rng) -> f64 {
    estimate_query_probability(expr, ProbabilityQuery::AtLeast(target), sims, rng)
}

/// Estimate the probability of a result query using Monte Carlo simulation.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "counts and sides far below 2^52"
)]
pub fn estimate_query_probability(
    expr: &DiceExpr,
    query: ProbabilityQuery,
    sims: u64,
    rng: &mut impl Rng,
) -> f64 {
    let hits = (0..sims)
        .filter(|_| query.matches(roll_value(expr, rng)))
        .count();
    hits as f64 / sims as f64
}

#[cfg(test)]
mod tests {
    use crate::*;
    use std::prelude::rust_2024::*;

    #[test]
    fn queries_display_as_conditions() {
        assert_eq!(ProbabilityQuery::AtLeast(15).to_string(), ">= 15");
        assert_eq!(ProbabilityQuery::AtMost(-2).to_string(), "<= -2");
        assert_eq!(ProbabilityQuery::Equal(7).to_string(), "== 7");
        assert_eq!(
            ProbabilityQuery::InclusiveRange(2, 5).to_string(),
            "in 2..5"
        );
    }

    // ---- exact_probability tests ----

    #[test]
    fn exact_probability_d6_at_least_1_is_100_percent() {
        let expr = parse_expr("d6").unwrap();
        let p = exact_query_probability(&expr, ProbabilityQuery::AtLeast(1)).unwrap();
        assert!((p - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn exact_probability_d6_at_least_7_is_0_percent() {
        let expr = parse_expr("d6").unwrap();
        let p = exact_query_probability(&expr, ProbabilityQuery::AtLeast(7)).unwrap();
        assert!(p.abs() < f64::EPSILON);
    }

    #[test]
    fn exact_probability_d6_at_least_4_is_50_percent() {
        let expr = parse_expr("d6").unwrap();
        let p = exact_query_probability(&expr, ProbabilityQuery::AtLeast(4)).unwrap();
        assert!((p - 0.5).abs() < 1e-10);
    }

    #[test]
    fn exact_probability_returns_none_for_advantage() {
        let expr = parse_expr("adv d20").unwrap();
        assert!(exact_query_probability(&expr, ProbabilityQuery::AtLeast(15)).is_none());
    }

    #[test]
    fn exact_probability_returns_none_for_keep() {
        let expr = parse_expr("4d6kh3").unwrap();
        assert!(exact_query_probability(&expr, ProbabilityQuery::AtLeast(10)).is_none());
    }

    #[test]
    fn exact_probability_2d6_known_value() {
        // P(2d6 >= 7) = 21/36 = 7/12
        let expr = parse_expr("2d6").unwrap();
        let p = exact_query_probability(&expr, ProbabilityQuery::AtLeast(7)).unwrap();
        assert!((p - 7.0 / 12.0).abs() < 1e-10);
    }

    #[test]
    fn exact_probability_with_flat_bonus() {
        // P(d6+3 >= 7) = P(d6 >= 4) = 3/6 = 0.5
        let expr = parse_expr("d6+3").unwrap();
        let p = exact_query_probability(&expr, ProbabilityQuery::AtLeast(7)).unwrap();
        assert!((p - 0.5).abs() < 1e-10);
    }

    #[test]
    fn exact_probability_sums_to_one() {
        // Sum of P(2d6 >= k) - P(2d6 >= k+1) across all outcomes should equal 1.
        // Equivalently, P(2d6 >= 2) should be 1.0.
        let expr = parse_expr("2d6").unwrap();
        let p = exact_query_probability(&expr, ProbabilityQuery::AtLeast(2)).unwrap();
        assert!((p - 1.0).abs() < 1e-10);
    }

    #[test]
    fn exact_probability_equal_known_value() {
        let expr = parse_expr("2d6").unwrap();
        let p = exact_query_probability(&expr, ProbabilityQuery::Equal(7)).unwrap();
        assert!((p - 1.0 / 6.0).abs() < 1e-10);
    }

    #[test]
    fn exact_probability_at_most_known_value() {
        let expr = parse_expr("d6").unwrap();
        let p = exact_query_probability(&expr, ProbabilityQuery::AtMost(2)).unwrap();
        assert!((p - 1.0 / 3.0).abs() < 1e-10);
    }

    #[test]
    fn exact_probability_inclusive_range_known_value() {
        let expr = parse_expr("d6").unwrap();
        let p = exact_query_probability(&expr, ProbabilityQuery::InclusiveRange(2, 4)).unwrap();
        assert!((p - 0.5).abs() < 1e-10);
    }

    // ---- estimate_probability tests ----

    #[test]
    fn probability_d6_at_least_1_is_100_percent() {
        let expr = parse_expr("d6").unwrap();
        let mut rng = seeded_rng();
        let p = estimate_query_probability(&expr, ProbabilityQuery::AtLeast(1), 10_000, &mut rng);
        assert!((p - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn probability_d6_at_least_7_is_0_percent() {
        let expr = parse_expr("d6").unwrap();
        let mut rng = seeded_rng();
        let p = estimate_query_probability(&expr, ProbabilityQuery::AtLeast(7), 10_000, &mut rng);
        assert!(p.abs() < f64::EPSILON);
    }

    #[test]
    fn probability_d6_at_least_4_roughly_50_percent() {
        let expr = parse_expr("d6").unwrap();
        let mut rng = seeded_rng();
        let p = estimate_query_probability(&expr, ProbabilityQuery::AtLeast(4), 100_000, &mut rng);
        assert!((p - 0.5).abs() < 0.02);
    }

    #[test]
    #[expect(deprecated, reason = "the deprecated shortcuts still work")]
    fn at_least_shortcuts_match_the_query_functions() {
        let expr = parse_expr("2d6+1").unwrap();
        assert_eq!(
            exact_probability(&expr, 8),
            exact_query_probability(&expr, ProbabilityQuery::AtLeast(8))
        );
        let shortcut = estimate_probability(&expr, 8, 500, &mut seeded_rng());
        let query =
            estimate_query_probability(&expr, ProbabilityQuery::AtLeast(8), 500, &mut seeded_rng());
        assert!((shortcut - query).abs() < f64::EPSILON);
    }
}
