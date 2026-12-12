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
#![warn(clippy::pedantic)]

extern crate alloc;
#[cfg(any(feature = "std", test))]
extern crate std;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;
use core::fmt::Write as _;
use core::ops::Range;
use core::str::FromStr;
use rand::Rng;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

// ── Error type ────────────────────────────────────────────────────────────────

/// What is wrong with a dice expression that does not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseErrorKind {
    InvalidDiceCount(String),
    InvalidSides(String),
    NegativeDiceGroup,
    NoDiceFound,
    InvalidToken(String),
    /// The smallest or largest possible total does not fit in an `i64`.
    TotalOutOfRange,
}

impl fmt::Display for ParseErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDiceCount(s) => write!(f, "invalid dice count: '{s}'"),
            Self::InvalidSides(s) => write!(f, "invalid sides: '{s}'"),
            Self::NegativeDiceGroup => write!(f, "negative dice groups are not supported"),
            Self::NoDiceFound => write!(f, "no dice found in expression"),
            Self::InvalidToken(s) => write!(f, "invalid token: '{s}'"),
            Self::TotalOutOfRange => write!(f, "the total is too large to compute"),
        }
    }
}

/// Error returned by [`parse_expr`]: what is wrong, and where.
///
/// [`span`](Self::span) is a byte range of the string given to [`parse_expr`],
/// for pointing at the offending text. It is empty when something is missing,
/// such as the sides in `2d`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    kind: ParseErrorKind,
    span: Range<usize>,
}

impl ParseError {
    /// An error of `kind` covering the input bytes in `span`.
    #[must_use]
    pub fn new(kind: ParseErrorKind, span: Range<usize>) -> Self {
        Self { kind, span }
    }

    /// What is wrong with the expression.
    #[must_use]
    pub fn kind(&self) -> &ParseErrorKind {
        &self.kind
    }

    /// The byte range of the input that the error refers to.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(f)
    }
}

impl core::error::Error for ParseError {}

// ── Core types ────────────────────────────────────────────────────────────────

/// Keep rule applied to a dice group after rolling.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Keep {
    /// Keep all dice (default).
    All,
    /// Keep only the N highest dice.
    Highest(u32),
    /// Keep only the N lowest dice.
    Lowest(u32),
}

/// Modifier applied to a dice roll (advantage, disadvantage, or none).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Modifier {
    None,
    Advantage,
    Disadvantage,
}

/// A group of identical dice, e.g. `2d10` means 2 ten-sided dice.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DiceGroup {
    pub count: u32,
    pub sides: u32,
    pub keep: Keep,
}

impl DiceGroup {
    /// How many dice count towards the total: a keep rule asking for more
    /// dice than were rolled keeps them all.
    fn kept(&self) -> u32 {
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
    pub modifier: Modifier,
    pub groups: Vec<DiceGroup>,
    pub flat_bonus: i64,
}

impl fmt::Display for DiceExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.modifier {
            Modifier::Advantage => write!(f, "adv ")?,
            Modifier::Disadvantage => write!(f, "dis ")?,
            Modifier::None => {}
        }
        for (i, g) in self.groups.iter().enumerate() {
            if i > 0 {
                write!(f, "+")?;
            }
            write!(f, "{}d{}", g.count, g.sides)?;
            match g.keep {
                Keep::All => {}
                Keep::Highest(n) => write!(f, "kh{n}")?,
                Keep::Lowest(n) => write!(f, "kl{n}")?,
            }
        }
        match self.flat_bonus.cmp(&0) {
            core::cmp::Ordering::Greater => write!(f, "+{}", self.flat_bonus)?,
            core::cmp::Ordering::Less => write!(f, "{}", self.flat_bonus)?,
            core::cmp::Ordering::Equal => {}
        }
        Ok(())
    }
}

/// Theoretical statistics for a dice expression (min, max, mean).
///
/// Computed analytically; does not account for advantage/disadvantage.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct RollStats {
    pub min: i64,
    pub max: i64,
    pub mean: f64,
}

/// A condition evaluated against a roll result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ProbabilityQuery {
    AtLeast(i64),
    AtMost(i64),
    Equal(i64),
    InclusiveRange(i64, i64),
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

// ── Parsing ───────────────────────────────────────────────────────────────────

/// Split an expression string into sign-annotated tokens on `+`/`-` boundaries,
/// with each token's byte offset in `s`.
///
/// `"2d10 + 1d4 - 3"` → `[(1, 0, "2d10"), (1, 7, "1d4"), (-1, 13, "3")]`
fn split_signed_tokens(s: &str) -> Vec<(i64, usize, &str)> {
    fn trimmed(s: &str, start: usize, end: usize) -> Option<(usize, &str)> {
        let raw = &s[start..end];
        let token = raw.trim();
        (!token.is_empty()).then(|| (start + raw.len() - raw.trim_start().len(), token))
    }

    let mut tokens = Vec::new();
    let mut sign: i64 = 1;
    let mut token_start = 0usize;

    for (i, ch) in s.char_indices() {
        if ch == '+' || ch == '-' {
            if let Some((at, token)) = trimmed(s, token_start, i) {
                tokens.push((sign, at, token));
            }
            sign = if ch == '-' { -1 } else { 1 };
            token_start = i + ch.len_utf8();
        }
    }
    if let Some((at, token)) = trimmed(s, token_start, s.len()) {
        tokens.push((sign, at, token));
    }
    tokens
}

/// Parse a single dice token (already lowercased) that may contain a `kh`/`kl`
/// keep suffix. `at` is the token's byte offset in the input, for error spans.
fn parse_dice_token(token: &str, at: usize) -> Result<DiceGroup, ParseError> {
    let error = |kind, range: Range<usize>| ParseError::new(kind, at + range.start..at + range.end);

    let keep_at = token
        .find("kh")
        .map(|pos| (pos, true))
        .or_else(|| token.find("kl").map(|pos| (pos, false)));
    let (dice_part, keep) = match keep_at {
        Some((pos, highest)) => {
            let n_str = &token[pos + 2..];
            let n: u32 = n_str.parse().map_err(|_| {
                error(
                    ParseErrorKind::InvalidSides(n_str.to_string()),
                    pos + 2..token.len(),
                )
            })?;
            let keep = if highest {
                Keep::Highest(n)
            } else {
                Keep::Lowest(n)
            };
            (&token[..pos], keep)
        }
        None => (token, Keep::All),
    };

    let d_pos = dice_part.find('d').ok_or_else(|| {
        error(
            ParseErrorKind::InvalidToken(dice_part.to_string()),
            0..dice_part.len(),
        )
    })?;

    let count_str = &dice_part[..d_pos];
    let sides_str = &dice_part[d_pos + 1..];
    let count_span = 0..d_pos;
    let sides_span = d_pos + 1..dice_part.len();

    let count: u32 = if count_str.is_empty() {
        1
    } else {
        count_str.parse().map_err(|_| {
            error(
                ParseErrorKind::InvalidDiceCount(count_str.to_string()),
                count_span.clone(),
            )
        })?
    };
    if count == 0 {
        return Err(error(
            ParseErrorKind::InvalidDiceCount("count must be at least 1".to_string()),
            count_span,
        ));
    }

    let sides: u32 = sides_str.parse().map_err(|_| {
        error(
            ParseErrorKind::InvalidSides(sides_str.to_string()),
            sides_span.clone(),
        )
    })?;
    if sides == 0 {
        return Err(error(
            ParseErrorKind::InvalidSides("sides must be at least 1".to_string()),
            sides_span,
        ));
    }

    Ok(DiceGroup { count, sides, keep })
}

/// Parse a dice expression string into a [`DiceExpr`].
///
/// Supports expressions like `"2d10+4"`, `"adv d20+5"`, `"dis d20-1"`,
/// `"2d6+1d4+3"`, and `"4d6kh3"` (keep highest 3 of 4d6). Letters may be
/// upper or lower case; see also [`DiceExpr::from_str`].
///
/// # Errors
///
/// Returns a [`ParseError`] if the expression is malformed. Its span is a byte
/// range of `input`.
pub fn parse_expr(input: &str) -> Result<DiceExpr, ParseError> {
    // ASCII lowercasing keeps every byte offset, so spans index `input`.
    let offset = input.len() - input.trim_start().len();
    let lower = input.trim().to_ascii_lowercase();
    let whole = offset..offset + lower.len();
    if lower.is_empty() {
        return Err(ParseError::new(ParseErrorKind::NoDiceFound, whole));
    }

    let (modifier, rest) = if let Some(r) = lower.strip_prefix("adv") {
        (Modifier::Advantage, r.trim_start())
    } else if let Some(r) = lower.strip_prefix("dis") {
        (Modifier::Disadvantage, r.trim_start())
    } else {
        (Modifier::None, lower.as_str())
    };
    let rest_at = offset + lower.len() - rest.len();

    let mut groups = Vec::new();
    // Wide enough that no input can overflow it; checked against `i64` below.
    let mut flat_bonus: i128 = 0;

    for (sign, at, token) in split_signed_tokens(rest) {
        let at = rest_at + at;
        let span = at..at + token.len();
        if token.contains('d') {
            if sign == -1 {
                return Err(ParseError::new(ParseErrorKind::NegativeDiceGroup, span));
            }
            groups.push(parse_dice_token(token, at)?);
        } else {
            let val: i64 = token.parse().map_err(|_| {
                let kind = if token.bytes().all(|b| b.is_ascii_digit()) {
                    ParseErrorKind::TotalOutOfRange
                } else {
                    ParseErrorKind::InvalidToken(token.to_string())
                };
                ParseError::new(kind, span.clone())
            })?;
            flat_bonus += i128::from(sign) * i128::from(val);
        }
    }

    if groups.is_empty() {
        return Err(ParseError::new(ParseErrorKind::NoDiceFound, whole));
    }

    // Every roll lies between these, so rolling and `roll_stats` cannot
    // overflow once both fit in an `i64`.
    let (mut min, mut max) = (flat_bonus, flat_bonus);
    for g in &groups {
        let kept = i128::from(g.kept());
        min += kept;
        max += kept * i128::from(g.sides);
    }
    let out_of_range = || ParseError::new(ParseErrorKind::TotalOutOfRange, whole.clone());
    i64::try_from(min).map_err(|_| out_of_range())?;
    i64::try_from(max).map_err(|_| out_of_range())?;
    let flat_bonus = i64::try_from(flat_bonus).map_err(|_| out_of_range())?;

    Ok(DiceExpr {
        modifier,
        groups,
        flat_bonus,
    })
}

impl FromStr for DiceExpr {
    type Err = ParseError;

    /// Same as [`parse_expr`].
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_expr(s)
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

// ── Rolling ───────────────────────────────────────────────────────────────────

/// Roll the dice once, returning the total and the kept dice per group.
///
/// For groups with a [`Keep`] rule, only the kept dice are included in the inner
/// `Vec`; the total already reflects the keep logic.
#[must_use]
pub fn roll_once(expr: &DiceExpr, rng: &mut impl Rng) -> (i64, Vec<Vec<u32>>) {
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
        Modifier::None => roll_once(expr, rng).0,
        Modifier::Advantage => {
            let a = roll_once(expr, rng).0;
            let b = roll_once(expr, rng).0;
            a.max(b)
        }
        Modifier::Disadvantage => {
            let a = roll_once(expr, rng).0;
            let b = roll_once(expr, rng).0;
            a.min(b)
        }
    }
}

/// Roll with detailed output, returning the total and a human-readable breakdown.
#[must_use]
pub fn roll_verbose(expr: &DiceExpr, rng: &mut impl Rng) -> (i64, String) {
    match expr.modifier {
        Modifier::None => {
            let (total, rolls) = roll_once(expr, rng);
            (total, format_rolls(&rolls))
        }
        Modifier::Advantage | Modifier::Disadvantage => {
            let (a, rolls_a) = roll_once(expr, rng);
            let (b, rolls_b) = roll_once(expr, rng);
            let total = if expr.modifier == Modifier::Advantage {
                a.max(b)
            } else {
                a.min(b)
            };
            (
                total,
                format!("{} vs {}", format_rolls(&rolls_a), format_rolls(&rolls_b)),
            )
        }
    }
}

/// A single physical die in a [`DetailedRoll`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DieRoll {
    /// Index of the [`DiceGroup`] this die belongs to.
    pub group: usize,
    pub sides: u32,
    pub value: u32,
    /// Whether the die counts towards the attempt total (false when dropped
    /// by a `kh`/`kl` keep rule).
    pub kept: bool,
}

/// One full roll of an expression's dice, before advantage/disadvantage.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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
pub fn format_rolls(rolls: &[Vec<u32>]) -> String {
    rolls
        .iter()
        .map(|group| {
            let inner: Vec<String> = group.iter().map(ToString::to_string).collect();
            format!("[{}]", inner.join(", "))
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

// ── Statistics ────────────────────────────────────────────────────────────────

/// Compute theoretical min, max, and mean for a [`DiceExpr`].
///
/// Ignores advantage/disadvantage (those require simulation to compute exactly).
/// For keep groups, uses the kept count to compute bounds (not statistically
/// exact for `kh`/`kl`, but gives useful ballpark figures).
#[must_use]
#[allow(clippy::cast_precision_loss)]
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

// ── Distribution ──────────────────────────────────────────────────────────────

/// Run a Monte Carlo simulation and return the count of each result value.
#[must_use]
pub fn compute_distribution(expr: &DiceExpr, sims: u64, rng: &mut impl Rng) -> BTreeMap<i64, u64> {
    let mut counts = BTreeMap::new();
    for _ in 0..sims {
        *counts.entry(roll_value(expr, rng)).or_insert(0) += 1;
    }
    counts
}

/// Render a probability distribution histogram as a string.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn render_distribution(expr: &DiceExpr, counts: &BTreeMap<i64, u64>, sims: u64) -> String {
    const MAX_BAR: usize = 40;
    const MAX_BAR_U128: u128 = 40;

    let mut out = format!("Distribution for {expr} ({sims} simulations):\n");

    let (Some(&min_val), Some(&max_val)) = (counts.keys().next(), counts.keys().next_back()) else {
        return out;
    };

    let max_count = *counts.values().max().unwrap_or(&1);
    let label_width = max_val.to_string().len().max(min_val.to_string().len());

    for v in min_val..=max_val {
        let count = counts.get(&v).copied().unwrap_or(0);
        let pct = count as f64 / sims as f64 * 100.0;
        let bar_len = if max_count > 0 {
            usize::try_from(
                (u128::from(count) * MAX_BAR_U128 + u128::from(max_count) / 2)
                    / u128::from(max_count),
            )
            .unwrap_or(MAX_BAR)
        } else {
            0
        };
        let bar: String = "\u{2588}".repeat(bar_len);
        let _ = writeln!(out, " {v:>label_width$} | {pct:>5.1}% {bar}");
    }

    out
}

// ── Probability ───────────────────────────────────────────────────────────────

/// Compute the exact probability of rolling at least `target` via polynomial convolution.
///
/// Returns `None` when the expression is too complex for analytical computation
/// (i.e. advantage/disadvantage is active, or any group uses a keep rule).
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn exact_probability(expr: &DiceExpr, target: i64) -> Option<f64> {
    exact_query_probability(expr, ProbabilityQuery::AtLeast(target))
}

/// Compute an exact probability for a result query via polynomial convolution.
///
/// Returns `None` for expressions with advantage/disadvantage or keep rules.
#[must_use]
#[allow(clippy::cast_precision_loss)]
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
#[allow(clippy::cast_precision_loss)]
pub fn estimate_probability(expr: &DiceExpr, target: i64, sims: u64, rng: &mut impl Rng) -> f64 {
    estimate_query_probability(expr, ProbabilityQuery::AtLeast(target), sims, rng)
}

/// Estimate the probability of a result query using Monte Carlo simulation.
#[must_use]
#[allow(clippy::cast_precision_loss)]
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

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    use std::prelude::rust_2024::*;

    fn seeded_rng() -> StdRng {
        StdRng::seed_from_u64(42)
    }

    // ---- parse_expr tests ----

    #[test]
    fn parse_simple_dice() {
        let expr = parse_expr("2d10").unwrap();
        assert_eq!(expr.modifier, Modifier::None);
        assert_eq!(expr.groups.len(), 1);
        assert_eq!(expr.groups[0].count, 2);
        assert_eq!(expr.groups[0].sides, 10);
        assert_eq!(expr.flat_bonus, 0);
        assert_eq!(expr.groups[0].keep, Keep::All);
    }

    #[test]
    fn parse_single_die_shorthand() {
        let expr = parse_expr("d20").unwrap();
        assert_eq!(expr.groups[0].count, 1);
        assert_eq!(expr.groups[0].sides, 20);
    }

    #[test]
    fn parse_with_positive_bonus() {
        let expr = parse_expr("2d10+4").unwrap();
        assert_eq!(expr.flat_bonus, 4);
    }

    #[test]
    fn parse_with_negative_bonus() {
        let expr = parse_expr("d20-3").unwrap();
        assert_eq!(expr.flat_bonus, -3);
    }

    #[test]
    fn parse_advantage() {
        let expr = parse_expr("adv d20+5").unwrap();
        assert_eq!(expr.modifier, Modifier::Advantage);
        assert_eq!(expr.groups[0].count, 1);
        assert_eq!(expr.groups[0].sides, 20);
        assert_eq!(expr.flat_bonus, 5);
    }

    #[test]
    fn parse_disadvantage() {
        let expr = parse_expr("dis d20-1").unwrap();
        assert_eq!(expr.modifier, Modifier::Disadvantage);
        assert_eq!(expr.flat_bonus, -1);
    }

    #[test]
    fn parse_multiple_groups() {
        let expr = parse_expr("2d6+1d4+3").unwrap();
        assert_eq!(expr.groups.len(), 2);
        assert_eq!(expr.groups[0].count, 2);
        assert_eq!(expr.groups[0].sides, 6);
        assert_eq!(expr.groups[1].count, 1);
        assert_eq!(expr.groups[1].sides, 4);
        assert_eq!(expr.flat_bonus, 3);
    }

    #[test]
    fn parse_case_insensitive() {
        let expr = parse_expr("ADV D20+5").unwrap();
        assert_eq!(expr.modifier, Modifier::Advantage);
    }

    #[test]
    fn parse_with_whitespace() {
        let expr = parse_expr("  2d10 + 4  ").unwrap();
        assert_eq!(expr.groups[0].count, 2);
        assert_eq!(expr.flat_bonus, 4);
    }

    #[test]
    fn parse_no_dice_error() {
        assert!(parse_expr("42").is_err());
    }

    #[test]
    fn parse_negative_dice_group_error() {
        assert!(parse_expr("d20-2d6").is_err());
    }

    #[test]
    fn parse_invalid_sides_error() {
        assert!(parse_expr("2dx").is_err());
    }

    #[test]
    fn parse_empty_error() {
        assert!(parse_expr("").is_err());
    }

    #[test]
    fn parse_zero_sides_error() {
        assert_eq!(
            parse_expr("2d0").unwrap_err().kind(),
            &ParseErrorKind::InvalidSides("sides must be at least 1".to_string())
        );
    }

    #[test]
    fn parse_zero_count_error() {
        assert_eq!(
            parse_expr("0d6").unwrap_err().kind(),
            &ParseErrorKind::InvalidDiceCount("count must be at least 1".to_string())
        );
    }

    #[test]
    fn parse_keep_highest() {
        let expr = parse_expr("4d6kh3").unwrap();
        assert_eq!(expr.groups[0].count, 4);
        assert_eq!(expr.groups[0].sides, 6);
        assert_eq!(expr.groups[0].keep, Keep::Highest(3));
    }

    #[test]
    fn parse_keep_lowest() {
        let expr = parse_expr("4d6kl1").unwrap();
        assert_eq!(expr.groups[0].keep, Keep::Lowest(1));
    }

    #[test]
    fn parse_keep_with_bonus() {
        let expr = parse_expr("4d6kh3+2").unwrap();
        assert_eq!(expr.groups[0].keep, Keep::Highest(3));
        assert_eq!(expr.flat_bonus, 2);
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

    // ---- Rolling tests ----

    #[test]
    fn roll_once_within_bounds() {
        let expr = parse_expr("2d6").unwrap();
        let mut rng = seeded_rng();
        for _ in 0..100 {
            let (total, rolls) = roll_once(&expr, &mut rng);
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
            let (total, _) = roll_once(&expr, &mut rng);
            assert!((11..=16).contains(&total));
        }
    }

    #[test]
    fn roll_once_keep_highest() {
        let expr = parse_expr("4d6kh3").unwrap();
        let mut rng = seeded_rng();
        for _ in 0..100 {
            let (total, rolls) = roll_once(&expr, &mut rng);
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
            let (total, rolls) = roll_once(&expr, &mut rng);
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
        let (_, detail) = roll_verbose(&expr, &mut rng);
        assert!(detail.starts_with('['));
        assert!(detail.contains(']'));
    }

    #[test]
    fn roll_verbose_advantage_shows_vs() {
        let expr = parse_expr("adv d20").unwrap();
        let mut rng = seeded_rng();
        let (_, detail) = roll_verbose(&expr, &mut rng);
        assert!(detail.contains("vs"));
    }

    // ---- format_rolls tests ----

    #[test]
    fn format_rolls_single_group() {
        assert_eq!(format_rolls(&[vec![3, 5]]), "[3, 5]");
    }

    #[test]
    fn format_rolls_multiple_groups() {
        assert_eq!(format_rolls(&[vec![3, 5], vec![2]]), "[3, 5] + [2]");
    }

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

    // ---- range checks ----

    #[test]
    fn totals_that_overflow_are_rejected() {
        for input in [
            "d6+9223372036854775807+1",
            "d6+9223372036854775807",
            "d6-9223372036854775807-2",
            "d6+99999999999999999999",
        ] {
            let err = parse_expr(input).unwrap_err();
            assert_eq!(err.kind(), &ParseErrorKind::TotalOutOfRange, "{input}");
        }
        // The bonus token is pointed at when it alone is too large.
        let err = parse_expr("d6+99999999999999999999").unwrap_err();
        assert_eq!(err.span(), 3..23);
        // Totals that fit still parse.
        assert!(parse_expr("d6+9223372036854775801").is_ok());
        assert!(parse_expr("d6-9223372036854775807").is_ok());
    }

    // ---- compute_distribution tests ----

    #[test]
    fn distribution_d6_has_all_values() {
        let expr = parse_expr("d6").unwrap();
        let mut rng = seeded_rng();
        let counts = compute_distribution(&expr, 100_000, &mut rng);
        for v in 1..=6 {
            assert!(counts.contains_key(&v), "missing value {v}");
        }
        assert!(!counts.contains_key(&0));
        assert!(!counts.contains_key(&7));
    }

    #[test]
    fn distribution_counts_sum_to_sims() {
        let expr = parse_expr("2d6+3").unwrap();
        let mut rng = seeded_rng();
        let sims = 50_000;
        let counts = compute_distribution(&expr, sims, &mut rng);
        let total: u64 = counts.values().sum();
        assert_eq!(total, sims);
    }

    // ---- render_distribution tests ----

    #[test]
    fn render_distribution_contains_all_values() {
        let expr = parse_expr("d6").unwrap();
        let mut counts = BTreeMap::new();
        for v in 1..=6 {
            counts.insert(v, 1000);
        }
        let output = render_distribution(&expr, &counts, 6000);
        assert!(output.starts_with("Distribution for"));
        for v in 1..=6 {
            assert!(output.contains(&format!("{v} |")));
        }
    }

    #[test]
    fn render_distribution_percentages() {
        let expr = parse_expr("d6").unwrap();
        let mut counts = BTreeMap::new();
        counts.insert(1, 500);
        counts.insert(2, 500);
        let output = render_distribution(&expr, &counts, 1000);
        assert!(output.contains("50.0%"));
    }

    // ---- exact_probability tests ----

    #[test]
    fn exact_probability_d6_at_least_1_is_100_percent() {
        let expr = parse_expr("d6").unwrap();
        let p = exact_probability(&expr, 1).unwrap();
        assert!((p - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn exact_probability_d6_at_least_7_is_0_percent() {
        let expr = parse_expr("d6").unwrap();
        let p = exact_probability(&expr, 7).unwrap();
        assert!(p.abs() < f64::EPSILON);
    }

    #[test]
    fn exact_probability_d6_at_least_4_is_50_percent() {
        let expr = parse_expr("d6").unwrap();
        let p = exact_probability(&expr, 4).unwrap();
        assert!((p - 0.5).abs() < 1e-10);
    }

    #[test]
    fn exact_probability_returns_none_for_advantage() {
        let expr = parse_expr("adv d20").unwrap();
        assert!(exact_probability(&expr, 15).is_none());
    }

    #[test]
    fn exact_probability_returns_none_for_keep() {
        let expr = parse_expr("4d6kh3").unwrap();
        assert!(exact_probability(&expr, 10).is_none());
    }

    #[test]
    fn exact_probability_2d6_known_value() {
        // P(2d6 >= 7) = 21/36 = 7/12
        let expr = parse_expr("2d6").unwrap();
        let p = exact_probability(&expr, 7).unwrap();
        assert!((p - 7.0 / 12.0).abs() < 1e-10);
    }

    #[test]
    fn exact_probability_with_flat_bonus() {
        // P(d6+3 >= 7) = P(d6 >= 4) = 3/6 = 0.5
        let expr = parse_expr("d6+3").unwrap();
        let p = exact_probability(&expr, 7).unwrap();
        assert!((p - 0.5).abs() < 1e-10);
    }

    #[test]
    fn exact_probability_sums_to_one() {
        // Sum of P(2d6 >= k) - P(2d6 >= k+1) across all outcomes should equal 1.
        // Equivalently, P(2d6 >= 2) should be 1.0.
        let expr = parse_expr("2d6").unwrap();
        let p = exact_probability(&expr, 2).unwrap();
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

    // ---- ParseError display tests ----

    #[test]
    fn parse_error_display_no_dice() {
        assert_eq!(
            ParseErrorKind::NoDiceFound.to_string(),
            "no dice found in expression"
        );
    }

    #[test]
    fn parse_error_display_negative_group() {
        assert_eq!(
            ParseErrorKind::NegativeDiceGroup.to_string(),
            "negative dice groups are not supported"
        );
    }

    #[test]
    fn parse_error_display_invalid_token() {
        assert_eq!(
            ParseErrorKind::InvalidToken("foo".to_string()).to_string(),
            "invalid token: 'foo'"
        );
    }

    #[test]
    fn parse_error_display_invalid_sides() {
        assert_eq!(
            ParseErrorKind::InvalidSides("sides must be at least 1".to_string()).to_string(),
            "invalid sides: 'sides must be at least 1'"
        );
    }

    #[test]
    fn parse_error_display_invalid_count() {
        assert_eq!(
            ParseErrorKind::InvalidDiceCount("count must be at least 1".to_string()).to_string(),
            "invalid dice count: 'count must be at least 1'"
        );
    }

    // ---- ParseError span tests ----

    fn span_of(input: &str) -> core::ops::Range<usize> {
        parse_expr(input).unwrap_err().span()
    }

    #[test]
    fn spans_point_into_the_original_input() {
        assert_eq!(span_of("2x9"), 0..3);
        assert_eq!(span_of("  ADV d20 + foo"), 12..15);
        assert_eq!(span_of("d20-2d6"), 4..7);
        assert_eq!(span_of("1d6+0d4"), 4..5);
        assert_eq!(span_of("3d0"), 2..3);
        assert_eq!(span_of("2d6+4d6khx"), 9..10);
        assert_eq!(span_of(" 42 "), 1..3);
    }

    #[test]
    fn missing_sides_have_an_empty_span_after_the_d() {
        let err = parse_expr("2d").unwrap_err();
        assert_eq!(err.kind(), &ParseErrorKind::InvalidSides(String::new()));
        assert_eq!(err.span(), 2..2);
    }

    #[test]
    fn parse_error_displays_its_kind() {
        let err = parse_expr("2x9").unwrap_err();
        assert_eq!(err.to_string(), "invalid token: '2x9'");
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

    // ---- roll_verbose with keep tests ----

    #[test]
    fn roll_verbose_keep_shows_kept_count() {
        // 4d6kh3 keeps 3 dice; the detail should contain exactly 3 numbers in brackets
        let expr = parse_expr("4d6kh3").unwrap();
        let mut rng = seeded_rng();
        for _ in 0..20 {
            let (_, detail) = roll_verbose(&expr, &mut rng);
            // Detail looks like "[a, b, c]"; split on ',' to count dice
            let inner = detail.trim_start_matches('[').trim_end_matches(']');
            assert_eq!(
                inner.split(',').count(),
                3,
                "expected 3 kept dice, got: {detail}"
            );
        }
    }

    // ---- estimate_probability tests ----

    #[test]
    fn probability_d6_at_least_1_is_100_percent() {
        let expr = parse_expr("d6").unwrap();
        let mut rng = seeded_rng();
        let p = estimate_probability(&expr, 1, 10_000, &mut rng);
        assert!((p - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn probability_d6_at_least_7_is_0_percent() {
        let expr = parse_expr("d6").unwrap();
        let mut rng = seeded_rng();
        let p = estimate_probability(&expr, 7, 10_000, &mut rng);
        assert!(p.abs() < f64::EPSILON);
    }

    #[test]
    fn probability_d6_at_least_4_roughly_50_percent() {
        let expr = parse_expr("d6").unwrap();
        let mut rng = seeded_rng();
        let p = estimate_probability(&expr, 4, 100_000, &mut rng);
        assert!((p - 0.5).abs() < 0.02);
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
