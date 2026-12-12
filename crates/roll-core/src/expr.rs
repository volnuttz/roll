//! The parsed form of a dice expression, and its convenience methods.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::fmt;
use rand::Rng;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{
    DetailedRoll, ProbabilityQuery, RollStats, compute_distribution, estimate_query_probability,
    exact_query_probability, roll_detailed, roll_stats, roll_value,
};

/// Keep rule applied to a dice group after rolling.
///
/// New rules may be added in minor versions, so matches need a `_` arm.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum Keep {
    /// Keep all dice (default).
    All,
    /// Keep only the N highest dice.
    Highest(u32),
    /// Keep only the N lowest dice.
    Lowest(u32),
}

/// Modifier applied to a dice roll (advantage, disadvantage, or none).
///
/// New modifiers may be added in minor versions, so matches need a `_` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum Modifier {
    /// Roll once.
    None,
    /// Roll twice and keep the higher total (`adv`).
    Advantage,
    /// Roll twice and keep the lower total (`dis`).
    Disadvantage,
}

/// `kh3`, `kl1`, or nothing for [`Keep::All`], as written after the dice.
impl fmt::Display for Keep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::All => Ok(()),
            Self::Highest(n) => write!(f, "kh{n}"),
            Self::Lowest(n) => write!(f, "kl{n}"),
        }
    }
}

/// `adv`, `dis`, or nothing for [`Modifier::None`], as written before the dice.
impl fmt::Display for Modifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => Ok(()),
            Self::Advantage => f.write_str("adv"),
            Self::Disadvantage => f.write_str("dis"),
        }
    }
}

/// A group of identical dice, e.g. `2d10` means 2 ten-sided dice.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DiceGroup {
    /// How many dice are rolled; at least 1.
    pub count: u32,
    /// Sides of each die; at least 1.
    pub sides: u32,
    /// Which of the rolled dice count towards the total.
    pub keep: Keep,
}

impl DiceGroup {
    /// How many dice count towards the total: a keep rule asking for more
    /// dice than were rolled keeps them all.
    pub(crate) fn kept(&self) -> u32 {
        match self.keep {
            Keep::All => self.count,
            Keep::Highest(n) | Keep::Lowest(n) => n.min(self.count),
        }
    }
}

/// A parsed dice expression such as `adv 2d10+1d4+3`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DiceExpr {
    /// Advantage, disadvantage, or neither.
    pub modifier: Modifier,
    /// The dice groups, added together; [`parse_expr`](crate::parse_expr)
    /// returns at least one.
    pub groups: Vec<DiceGroup>,
    /// The sum of the whole-number terms, such as `+3` or `-1`.
    pub flat_bonus: i64,
}

impl fmt::Display for DiceExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.modifier != Modifier::None {
            write!(f, "{} ", self.modifier)?;
        }
        for (i, g) in self.groups.iter().enumerate() {
            if i > 0 {
                write!(f, "+")?;
            }
            write!(f, "{}d{}{}", g.count, g.sides, g.keep)?;
        }
        match self.flat_bonus.cmp(&0) {
            core::cmp::Ordering::Greater => write!(f, "+{}", self.flat_bonus)?,
            core::cmp::Ordering::Less => write!(f, "{}", self.flat_bonus)?,
            core::cmp::Ordering::Equal => {}
        }
        Ok(())
    }
}

impl DiceExpr {
    /// Roll once, recording every die; same as [`roll_detailed`].
    #[must_use]
    pub fn roll(&self, rng: &mut impl Rng) -> DetailedRoll {
        roll_detailed(self, rng)
    }

    /// Roll once and return only the result; same as [`roll_value`].
    #[must_use]
    pub fn roll_total(&self, rng: &mut impl Rng) -> i64 {
        roll_value(self, rng)
    }

    /// Theoretical minimum, maximum and mean; same as [`roll_stats`].
    #[must_use]
    pub fn stats(&self) -> RollStats {
        roll_stats(self)
    }

    /// The exact probability that a roll satisfies `query`, or `None` for
    /// advantage, disadvantage and keep rules; same as [`exact_query_probability`].
    #[must_use]
    pub fn exact_probability(&self, query: ProbabilityQuery) -> Option<f64> {
        exact_query_probability(self, query)
    }

    /// Estimate the probability that a roll satisfies `query` from `sims`
    /// simulated rolls; same as [`estimate_query_probability`].
    #[must_use]
    pub fn estimate_probability(
        &self,
        query: ProbabilityQuery,
        sims: u64,
        rng: &mut impl Rng,
    ) -> f64 {
        estimate_query_probability(self, query, sims, rng)
    }

    /// Count the results of `sims` simulated rolls; same as
    /// [`compute_distribution`].
    #[must_use]
    pub fn distribution(&self, sims: u64, rng: &mut impl Rng) -> BTreeMap<i64, u64> {
        compute_distribution(self, sims, rng)
    }
}

#[cfg(test)]
mod tests {
    use crate::*;
    use std::prelude::rust_2024::*;

    #[test]
    fn keep_and_modifier_display_as_written() {
        assert_eq!(Keep::All.to_string(), "");
        assert_eq!(Keep::Highest(3).to_string(), "kh3");
        assert_eq!(Keep::Lowest(1).to_string(), "kl1");
        assert_eq!(Modifier::None.to_string(), "");
        assert_eq!(Modifier::Advantage.to_string(), "adv");
        assert_eq!(Modifier::Disadvantage.to_string(), "dis");
    }

    // ---- Display tests ----

    #[test]
    fn display_simple() {
        let expr = parse_expr("2d10+4").unwrap();
        assert_eq!(expr.to_string(), "2d10+4");
    }

    #[test]
    fn display_advantage() {
        let expr = parse_expr("adv d20+5").unwrap();
        assert_eq!(expr.to_string(), "adv 1d20+5");
    }

    #[test]
    fn display_negative_bonus() {
        let expr = parse_expr("d20-3").unwrap();
        assert_eq!(expr.to_string(), "1d20-3");
    }

    #[test]
    fn display_no_bonus() {
        let expr = parse_expr("d20").unwrap();
        assert_eq!(expr.to_string(), "1d20");
    }

    #[test]
    fn display_keep_highest() {
        let expr = parse_expr("4d6kh3").unwrap();
        assert_eq!(expr.to_string(), "4d6kh3");
    }

    // ---- DiceExpr method tests ----

    #[test]
    fn from_str_matches_parse_expr() {
        let parsed: DiceExpr = "adv 2d6+1".parse().unwrap();
        assert_eq!(parsed, parse_expr("adv 2d6+1").unwrap());
    }

    #[test]
    fn methods_match_the_free_functions() {
        let expr = parse_expr("2d6+1d4+2").unwrap();
        assert_eq!(expr.stats(), roll_stats(&expr));
        let query = ProbabilityQuery::AtLeast(10);
        assert_eq!(
            expr.exact_probability(query),
            exact_query_probability(&expr, query)
        );
        assert_eq!(
            expr.roll(&mut seeded_rng()),
            roll_detailed(&expr, &mut seeded_rng())
        );
        assert_eq!(
            expr.roll_total(&mut seeded_rng()),
            roll_value(&expr, &mut seeded_rng())
        );
        assert_eq!(
            expr.distribution(500, &mut seeded_rng()),
            compute_distribution(&expr, 500, &mut seeded_rng())
        );
        let estimate = expr.estimate_probability(query, 500, &mut seeded_rng());
        let free = estimate_query_probability(&expr, query, 500, &mut seeded_rng());
        assert!((estimate - free).abs() < f64::EPSILON);
    }

    // ---- serde tests ----

    #[cfg(feature = "serde")]
    #[test]
    fn expressions_and_rolls_survive_a_serde_round_trip() {
        let expr = parse_expr("adv 4d6kh3+1d4-2").unwrap();
        let json = serde_json::to_string(&expr).unwrap();
        assert_eq!(serde_json::from_str::<DiceExpr>(&json).unwrap(), expr);

        let roll = expr.roll(&mut seeded_rng());
        let json = serde_json::to_string(&roll).unwrap();
        assert_eq!(serde_json::from_str::<DetailedRoll>(&json).unwrap(), roll);
    }
}
