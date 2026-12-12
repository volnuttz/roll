//! Rolling a parsed expression.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use rand::Rng;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{DiceExpr, Keep, Modifier};
#[cfg(feature = "std")]
use crate::{ParseError, parse_expr};

/// Roll the dice once, returning the total and the kept dice per group.
///
/// For groups with a [`Keep`] rule, only the kept dice are included in the inner
/// `Vec`; the total already reflects the keep logic.
#[must_use]
#[deprecated(
    since = "0.2.0",
    note = "use `roll_detailed`, which records every die, or `roll_value` for the total"
)]
pub fn roll_once(expr: &DiceExpr, rng: &mut impl Rng) -> (i64, Vec<Vec<u32>>) {
    roll_kept(expr, rng)
}

/// [`roll_once`] without the deprecation: the total and the kept dice per
/// group.
fn roll_kept(expr: &DiceExpr, rng: &mut impl Rng) -> (i64, Vec<Vec<u32>>) {
    let mut total: i64 = expr.flat_bonus;
    let mut all_rolls = Vec::new();

    for g in &expr.groups {
        let mut rolls: Vec<u32> = (0..g.count)
            .map(|_| rng.random_range(1..=g.sides))
            .collect();

        let kept = match &g.keep {
            Keep::All => {
                total += rolls.iter().map(|&r| i64::from(r)).sum::<i64>();
                rolls
            }
            Keep::Highest(n) => {
                rolls.sort_unstable_by(|a, b| b.cmp(a));
                let kept: Vec<u32> = rolls.iter().take(*n as usize).copied().collect();
                total += kept.iter().map(|&r| i64::from(r)).sum::<i64>();
                kept
            }
            Keep::Lowest(n) => {
                rolls.sort_unstable();
                let kept: Vec<u32> = rolls.iter().take(*n as usize).copied().collect();
                total += kept.iter().map(|&r| i64::from(r)).sum::<i64>();
                kept
            }
        };

        all_rolls.push(kept);
    }

    (total, all_rolls)
}

/// Roll and return just the final value, applying advantage/disadvantage.
#[must_use]
pub fn roll_value(expr: &DiceExpr, rng: &mut impl Rng) -> i64 {
    match expr.modifier {
        Modifier::None => roll_kept(expr, rng).0,
        Modifier::Advantage => {
            let a = roll_kept(expr, rng).0;
            let b = roll_kept(expr, rng).0;
            a.max(b)
        }
        Modifier::Disadvantage => {
            let a = roll_kept(expr, rng).0;
            let b = roll_kept(expr, rng).0;
            a.min(b)
        }
    }
}

/// The result of [`roll_verbose`]: the total and every die as text.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct VerboseRoll {
    /// The final result, after keep rules, advantage or disadvantage, and the
    /// flat bonus.
    pub total: i64,
    /// Every die of each group in roll order, such as `[3, ~1~, 5] + [2]`;
    /// dice dropped by a `kh`/`kl` keep rule are wrapped in tildes. Both
    /// attempts, joined by `vs`, with advantage or disadvantage. The flat
    /// bonus is not included.
    pub breakdown: String,
}

/// Roll with detailed output: the total and a human-readable breakdown that
/// shows every die, dropped ones included (see [`VerboseRoll::breakdown`]).
///
/// Uses the random number generator exactly as [`roll_detailed`] does.
#[must_use]
pub fn roll_verbose(expr: &DiceExpr, rng: &mut impl Rng) -> VerboseRoll {
    let roll = roll_detailed(expr, rng);
    VerboseRoll {
        total: roll.total,
        breakdown: roll
            .attempts
            .iter()
            .map(format_attempt)
            .collect::<Vec<_>>()
            .join(" vs "),
    }
}

/// One attempt as `[3, ~1~, 5] + [2]`: dice in roll order, grouped, dropped
/// dice between tildes.
fn format_attempt(attempt: &RollAttempt) -> String {
    let mut groups: Vec<Vec<String>> = Vec::new();
    for die in &attempt.dice {
        if groups.len() <= die.group {
            groups.resize(die.group + 1, Vec::new());
        }
        groups[die.group].push(if die.kept {
            die.value.to_string()
        } else {
            format!("~{}~", die.value)
        });
    }
    groups
        .iter()
        .map(|g| format!("[{}]", g.join(", ")))
        .collect::<Vec<_>>()
        .join(" + ")
}

/// A single physical die in a [`DetailedRoll`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct DieRoll {
    /// Index of the [`DiceGroup`](crate::DiceGroup) this die belongs to.
    pub group: usize,
    /// Sides of the die.
    pub sides: u32,
    /// The face rolled, from 1 to `sides`.
    pub value: u32,
    /// Whether the die counts towards the attempt total (false when dropped
    /// by a `kh`/`kl` keep rule).
    pub kept: bool,
}

/// One full roll of an expression's dice, before advantage/disadvantage.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct RollAttempt {
    /// Every die rolled, in group order and roll order (unsorted).
    pub dice: Vec<DieRoll>,
    /// Sum of the kept dice plus the flat bonus.
    pub total: i64,
}

/// A roll that keeps every die, including dropped ones, so it can be shown
/// die by die (for example in the 3D dice window).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct DetailedRoll {
    /// One attempt normally; two for advantage or disadvantage.
    pub attempts: Vec<RollAttempt>,
    /// Index into `attempts` of the attempt that decides the result.
    pub chosen: usize,
    /// The final result.
    pub total: i64,
}

fn roll_attempt(expr: &DiceExpr, rng: &mut impl Rng) -> RollAttempt {
    let mut dice = Vec::new();
    let mut total = expr.flat_bonus;
    for (group, g) in expr.groups.iter().enumerate() {
        let start = dice.len();
        dice.extend((0..g.count).map(|_| DieRoll {
            group,
            sides: g.sides,
            value: rng.random_range(1..=g.sides),
            kept: true,
        }));
        let rolled = &mut dice[start..];
        let keep = match g.keep {
            Keep::All => None,
            Keep::Highest(n) | Keep::Lowest(n) => Some(n as usize),
        };
        if let Some(n) = keep {
            let mut order: Vec<usize> = (0..rolled.len()).collect();
            if matches!(g.keep, Keep::Highest(_)) {
                order.sort_by(|&a, &b| rolled[b].value.cmp(&rolled[a].value));
            } else {
                order.sort_by_key(|&i| rolled[i].value);
            }
            for &i in order.iter().skip(n) {
                rolled[i].kept = false;
            }
        }
        total += rolled
            .iter()
            .filter(|d| d.kept)
            .map(|d| i64::from(d.value))
            .sum::<i64>();
    }
    RollAttempt { dice, total }
}

/// Roll with every die recorded, applying keep rules and advantage/disadvantage.
///
/// The total follows the same rules as [`roll_value`].
#[must_use]
pub fn roll_detailed(expr: &DiceExpr, rng: &mut impl Rng) -> DetailedRoll {
    let first = roll_attempt(expr, rng);
    let attempts = match expr.modifier {
        Modifier::None => vec![first],
        Modifier::Advantage | Modifier::Disadvantage => vec![first, roll_attempt(expr, rng)],
    };
    let chosen = match expr.modifier {
        Modifier::None => 0,
        Modifier::Advantage => usize::from(attempts[1].total > attempts[0].total),
        Modifier::Disadvantage => usize::from(attempts[1].total < attempts[0].total),
    };
    let total = attempts[chosen].total;
    DetailedRoll {
        attempts,
        chosen,
        total,
    }
}

/// Parse `input` and roll it with the thread-local random number generator.
///
/// Needs the `std` feature (on by default).
///
/// A shortcut for [`parse_expr`] followed by [`roll_detailed`]; parse once and
/// call [`roll_detailed`] to roll the same expression repeatedly or with a
/// seeded generator.
///
/// # Errors
///
/// Returns a [`ParseError`] if the expression is malformed.
#[cfg(feature = "std")]
pub fn roll(input: &str) -> Result<DetailedRoll, ParseError> {
    Ok(roll_detailed(&parse_expr(input)?, &mut rand::rng()))
}

/// Format roll results as a human-readable string like `[3, 5] + [2]`.
#[must_use]
#[deprecated(
    since = "0.2.0",
    note = "formats `roll_once`'s output; use `roll_verbose` or format `roll_detailed`'s dice"
)]
pub fn format_rolls(rolls: &[Vec<u32>]) -> String {
    format_kept(rolls)
}

/// [`format_rolls`] without the deprecation.
fn format_kept(rolls: &[Vec<u32>]) -> String {
    rolls
        .iter()
        .map(|group| {
            let inner: Vec<String> = group.iter().map(ToString::to_string).collect();
            format!("[{}]", inner.join(", "))
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

#[cfg(test)]
mod tests {
    use super::{format_attempt, format_kept, roll_kept};
    use crate::*;
    use alloc::vec;
    use std::prelude::rust_2024::*;

    // ---- Rolling tests ----

    #[test]
    fn roll_once_within_bounds() {
        let expr = parse_expr("2d6").unwrap();
        let mut rng = seeded_rng();
        for _ in 0..100 {
            let (total, rolls) = roll_kept(&expr, &mut rng);
            assert!((2..=12).contains(&total));
            assert_eq!(rolls.len(), 1);
            assert_eq!(rolls[0].len(), 2);
            for &r in &rolls[0] {
                assert!((1..=6).contains(&r));
            }
        }
    }

    #[test]
    fn roll_once_applies_flat_bonus() {
        let expr = parse_expr("1d6+10").unwrap();
        let mut rng = seeded_rng();
        for _ in 0..100 {
            let (total, _) = roll_kept(&expr, &mut rng);
            assert!((11..=16).contains(&total));
        }
    }

    #[test]
    fn roll_once_keep_highest() {
        let expr = parse_expr("4d6kh3").unwrap();
        let mut rng = seeded_rng();
        for _ in 0..100 {
            let (total, rolls) = roll_kept(&expr, &mut rng);
            // Only 3 dice kept
            assert_eq!(rolls[0].len(), 3);
            // Kept dice are sorted descending
            assert!(rolls[0].windows(2).all(|w| w[0] >= w[1]));
            // Total equals sum of kept dice
            let sum: i64 = rolls[0].iter().map(|&r| i64::from(r)).sum();
            assert_eq!(total, sum);
            // Each die is within range
            assert!((3..=18).contains(&total));
        }
    }

    #[test]
    fn roll_once_keep_lowest() {
        let expr = parse_expr("4d6kl1").unwrap();
        let mut rng = seeded_rng();
        for _ in 0..100 {
            let (total, rolls) = roll_kept(&expr, &mut rng);
            assert_eq!(rolls[0].len(), 1);
            assert!((1..=6).contains(&total));
        }
    }

    #[test]
    fn roll_value_deterministic_with_seed() {
        let expr = parse_expr("d20").unwrap();
        let mut rng1 = seeded_rng();
        let mut rng2 = seeded_rng();
        let a = roll_value(&expr, &mut rng1);
        let b = roll_value(&expr, &mut rng2);
        assert_eq!(a, b);
    }

    #[test]
    fn roll_value_advantage_takes_higher() {
        let expr = parse_expr("adv d20").unwrap();
        let mut rng = seeded_rng();
        for _ in 0..100 {
            let adv = roll_value(&expr, &mut rng);
            assert!((1..=20).contains(&adv));
        }
    }

    #[test]
    fn roll_value_disadvantage_takes_lower() {
        let expr = parse_expr("dis d20").unwrap();
        let mut rng = seeded_rng();
        for _ in 0..100 {
            let dis = roll_value(&expr, &mut rng);
            assert!((1..=20).contains(&dis));
        }
    }

    #[test]
    fn advantage_greater_equal_disadvantage() {
        let adv_expr = parse_expr("adv d20").unwrap();
        let dis_expr = parse_expr("dis d20").unwrap();
        let mut rng = seeded_rng();
        let mut adv_total: i64 = 0;
        let mut dis_total: i64 = 0;
        let n = 10_000;
        for _ in 0..n {
            adv_total += roll_value(&adv_expr, &mut rng);
            dis_total += roll_value(&dis_expr, &mut rng);
        }
        assert!(adv_total > dis_total);
    }

    // ---- roll_verbose tests ----

    #[test]
    fn roll_verbose_includes_rolls() {
        let expr = parse_expr("2d6").unwrap();
        let mut rng = seeded_rng();
        let detail = roll_verbose(&expr, &mut rng).breakdown;
        assert!(detail.starts_with('['));
        assert!(detail.contains(']'));
    }

    #[test]
    fn roll_verbose_advantage_shows_vs() {
        let expr = parse_expr("adv d20").unwrap();
        let mut rng = seeded_rng();
        let detail = roll_verbose(&expr, &mut rng).breakdown;
        assert!(detail.contains("vs"));
    }

    // ---- roll_verbose with keep tests ----

    #[test]
    fn roll_verbose_keep_shows_dropped_dice() {
        let expr = parse_expr("4d6kh3").unwrap();
        let mut rng = seeded_rng();
        for _ in 0..200 {
            let VerboseRoll { total, breakdown } = roll_verbose(&expr, &mut rng);
            let inner = breakdown.trim_start_matches('[').trim_end_matches(']');
            let dice: Vec<&str> = inner.split(", ").collect();
            assert_eq!(dice.len(), 4, "expected all 4 dice, got: {breakdown}");
            let dropped: Vec<u32> = dice
                .iter()
                .filter_map(|d| d.strip_prefix('~')?.strip_suffix('~'))
                .map(|d| d.parse().unwrap())
                .collect();
            assert_eq!(dropped.len(), 1, "one dropped die in: {breakdown}");
            let kept: Vec<u32> = dice.iter().filter_map(|d| d.parse().ok()).collect();
            assert!(kept.iter().all(|&k| k >= dropped[0]));
            assert_eq!(total, kept.iter().map(|&k| i64::from(k)).sum::<i64>());
        }
    }

    #[test]
    fn roll_verbose_matches_roll_detailed() {
        let expr = parse_expr("adv 2d8kl1+1d4-1").unwrap();
        let (mut a, mut b) = (seeded_rng(), seeded_rng());
        for _ in 0..100 {
            let verbose = roll_verbose(&expr, &mut a);
            let detailed = roll_detailed(&expr, &mut b);
            assert_eq!(verbose.total, detailed.total);
        }
    }

    #[test]
    fn format_attempt_marks_dropped_dice() {
        let die = |group, value, kept| DieRoll {
            group,
            sides: 6,
            value,
            kept,
        };
        let attempt = RollAttempt {
            dice: vec![
                die(0, 3, true),
                die(0, 1, false),
                die(0, 5, true),
                die(1, 2, true),
            ],
            total: 10,
        };
        assert_eq!(format_attempt(&attempt), "[3, ~1~, 5] + [2]");
    }

    // ---- format_rolls tests ----

    #[test]
    fn format_rolls_single_group() {
        assert_eq!(format_kept(&[vec![3, 5]]), "[3, 5]");
    }

    #[test]
    fn format_rolls_multiple_groups() {
        assert_eq!(format_kept(&[vec![3, 5], vec![2]]), "[3, 5] + [2]");
    }

    // ── roll_detailed ────────────────────────────────────────────────────────

    #[test]
    fn detailed_roll_records_every_die() {
        let expr = parse_expr("2d6+1d8+3").unwrap();
        let mut rng = seeded_rng();
        for _ in 0..1_000 {
            let roll = roll_detailed(&expr, &mut rng);
            assert_eq!(roll.attempts.len(), 1);
            let dice = &roll.attempts[0].dice;
            assert_eq!(dice.len(), 3);
            assert_eq!(dice.iter().map(|d| d.group).collect::<Vec<_>>(), [0, 0, 1]);
            assert!(
                dice.iter()
                    .all(|d| d.kept && d.value >= 1 && d.value <= d.sides)
            );
            let sum: i64 = dice.iter().map(|d| i64::from(d.value)).sum();
            assert_eq!(roll.total, sum + 3);
        }
    }

    #[test]
    fn detailed_roll_marks_dropped_dice() {
        for (input, keep_high) in [("4d6kh3", true), ("4d6kl3", false)] {
            let expr = parse_expr(input).unwrap();
            let mut rng = seeded_rng();
            for _ in 0..1_000 {
                let roll = roll_detailed(&expr, &mut rng);
                let dice = &roll.attempts[0].dice;
                assert_eq!(dice.len(), 4);
                let dropped: Vec<_> = dice.iter().filter(|d| !d.kept).collect();
                assert_eq!(dropped.len(), 1);
                let mut values: Vec<u32> = dice.iter().map(|d| d.value).collect();
                values.sort_unstable();
                let expected_dropped = if keep_high { values[0] } else { values[3] };
                assert_eq!(dropped[0].value, expected_dropped);
                let kept: i64 = dice
                    .iter()
                    .filter(|d| d.kept)
                    .map(|d| i64::from(d.value))
                    .sum();
                assert_eq!(roll.total, kept);
            }
        }
    }

    #[test]
    fn detailed_roll_applies_advantage_and_disadvantage() {
        for (input, adv) in [("adv d20+2", true), ("dis d20+2", false)] {
            let expr = parse_expr(input).unwrap();
            let mut rng = seeded_rng();
            for _ in 0..1_000 {
                let roll = roll_detailed(&expr, &mut rng);
                assert_eq!(roll.attempts.len(), 2);
                let (a, b) = (roll.attempts[0].total, roll.attempts[1].total);
                assert_eq!(roll.total, if adv { a.max(b) } else { a.min(b) });
                assert_eq!(roll.total, roll.attempts[roll.chosen].total);
            }
        }
    }
}
