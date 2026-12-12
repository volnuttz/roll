//! Odds for the dice front ends: the range, average and chance of a target for
//! the expression in the prompt, and how lucky a result was.
//!
//! The distribution is exact where that stays cheap: dice are convolved, keep
//! rules use a dynamic program over the faces, and advantage or disadvantage
//! square the cumulative distribution. Larger pools fall back to a fixed-seed
//! simulation, so the numbers stay stable while the prompt is edited; huge
//! pools give only the range.

use rand::SeedableRng;
use rand::rngs::StdRng;
use roll::{DiceExpr, Keep, Modifier, parse_expr, roll_stats, roll_value};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Most arithmetic steps spent on an exact distribution.
const EXACT_BUDGET: u64 = 20_000_000;
/// Widest exact distribution kept.
const MAX_WIDTH: u64 = 200_000;
/// Most dice rolled for a simulated distribution.
const SAMPLE_BUDGET: u64 = 4_000_000;
const MAX_SAMPLES: u64 = 20_000;
/// Fewer samples than this are too noisy to show.
const MIN_SAMPLES: u64 = 2_000;
const SEED: u64 = 0x0dd5_5eed;

/// What an expression can roll.
#[derive(Debug, Clone)]
pub(crate) struct Odds {
    pub min: i64,
    pub max: i64,
    /// The average total, when it is known.
    pub mean: Option<f64>,
    dist: Option<Dist>,
}

/// A distribution as sorted totals with their cumulative probabilities.
#[derive(Debug, Clone)]
struct Dist {
    values: Vec<i64>,
    /// `cumulative[i]` = P(total <= values[i]).
    cumulative: Vec<f64>,
    exact: bool,
}

impl Dist {
    fn from_pmf(pmf: impl IntoIterator<Item = (i64, f64)>, exact: bool) -> Self {
        let mut values = Vec::new();
        let mut cumulative = Vec::new();
        let mut sum = 0.0;
        for (value, p) in pmf {
            if p > 0.0 {
                sum += p;
                values.push(value);
                cumulative.push(sum);
            }
        }
        // Rounding can leave the total a hair off 1.
        if sum > 0.0 {
            for c in &mut cumulative {
                *c /= sum;
            }
        }
        Self {
            values,
            cumulative,
            exact,
        }
    }

    /// P(total <= t).
    fn at_most(&self, t: i64) -> f64 {
        match self.values.partition_point(|&v| v <= t) {
            0 => 0.0,
            i => self.cumulative[i - 1].clamp(0.0, 1.0),
        }
    }

    fn mean(&self) -> f64 {
        let mut previous = 0.0;
        let mut mean = 0.0;
        for (&value, &c) in self.values.iter().zip(&self.cumulative) {
            #[expect(clippy::cast_precision_loss, reason = "totals far below 2^52")]
            let v = value as f64;
            mean += v * (c - previous);
            previous = c;
        }
        mean
    }
}

impl Odds {
    pub(crate) fn of(expr: &DiceExpr) -> Self {
        let stats = roll_stats(expr);
        let dist = exact(expr).or_else(|| simulated(expr));
        let simple =
            expr.modifier == Modifier::None && expr.groups.iter().all(|g| g.keep == Keep::All);
        let mean = dist
            .as_ref()
            .map(Dist::mean)
            .or(simple.then_some(stats.mean));
        Self {
            min: stats.min,
            max: stats.max,
            mean,
            dist,
        }
    }

    /// Whether the chances come from a simulation rather than exact maths.
    pub(crate) fn approximate(&self) -> bool {
        self.dist.as_ref().is_some_and(|d| !d.exact)
    }

    /// P(total >= t), when the distribution is known.
    pub(crate) fn at_least(&self, t: i64) -> Option<f64> {
        let dist = self.dist.as_ref()?;
        Some(if t <= self.min {
            1.0
        } else {
            1.0 - dist.at_most(t - 1)
        })
    }

    /// P(total <= t), when the distribution is known.
    pub(crate) fn at_most(&self, t: i64) -> Option<f64> {
        Some(self.dist.as_ref()?.at_most(t))
    }

    /// A target to start from: the average, rounded.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the mean lies between min and max"
    )]
    pub(crate) fn default_target(&self) -> i64 {
        self.mean
            .map_or(self.max, |m| m.round() as i64)
            .clamp(self.min, self.max)
    }

    /// `3–18 · avg 10.5 · ≥15 9.3%`, with `≈` on simulated figures.
    pub(crate) fn summary(&self, target: Option<i64>) -> String {
        let approx = if self.approximate() { "≈" } else { "" };
        let mut parts = Vec::new();
        parts.push(if self.min == self.max {
            format!("always {}", self.min)
        } else {
            format!("{}–{}", self.min, self.max)
        });
        if let Some(mean) = self.mean.filter(|_| self.min != self.max) {
            parts.push(format!("avg {approx}{}", one_decimal(mean)));
        }
        if let Some(t) = target {
            match self.at_least(t) {
                Some(p) => parts.push(format!("≥{t} {approx}{}", percent(p))),
                None => parts.push(format!("≥{t}")),
            }
        }
        parts.join(" · ")
    }

    /// `top 8%` or `bottom 3%`: how rare a total this high (or low) is.
    pub(crate) fn luck(&self, total: i64) -> Option<String> {
        if self.min == self.max {
            return None;
        }
        let high = self.at_least(total)?;
        let low = self.at_most(total)?;
        let approx = if self.approximate() { "≈" } else { "" };
        Some(if high <= low {
            format!("top {approx}{}", percent(high))
        } else {
            format!("bottom {approx}{}", percent(low))
        })
    }
}

/// The odds of the text in a prompt, worked out again only when it changes.
#[derive(Debug, Default)]
pub(crate) struct OddsCache {
    cached: RefCell<Option<(String, Option<Odds>)>>,
}

impl OddsCache {
    /// The odds of `text`, or `None` if it is not a dice expression.
    pub(crate) fn get(&self, text: &str) -> Option<Odds> {
        let text = text.trim();
        let mut cached = self.cached.borrow_mut();
        if let Some((key, odds)) = cached.as_ref()
            && key == text
        {
            return odds.clone();
        }
        let odds = parse_expr(text).ok().map(|e| Odds::of(&e));
        *cached = Some((text.to_string(), odds.clone()));
        odds
    }

    /// The prompt's summary line, or just the target when nothing parses.
    pub(crate) fn summary(&self, text: &str, target: Option<i64>) -> Option<String> {
        match self.get(text) {
            Some(odds) => Some(odds.summary(target)),
            None => target.map(|t| format!("≥{t}")),
        }
    }

    /// The target after a nudge of `delta`; the first nudge starts at the
    /// average of `text`.
    pub(crate) fn nudge(&self, text: &str, target: Option<i64>, delta: i64) -> i64 {
        match target {
            Some(t) => t.saturating_add(delta),
            None => self.get(text).map_or(10, |o| o.default_target()),
        }
    }
}

/// `12`, `10.5`: one decimal unless it is zero.
fn one_decimal(value: f64) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").map_or(text.clone(), str::to_string)
}

/// A probability as a short percentage: whole numbers from 10%, then
/// fewer decimals as it shrinks (`8.3%`, `0.46%`, `<0.01%`).
pub(crate) fn percent(p: f64) -> String {
    let pct = p * 100.0;
    let trimmed = |text: String| {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            text
        }
    };
    if p >= 1.0 - 1e-9 {
        "100%".to_string()
    } else if p <= 1e-9 {
        "0%".to_string()
    } else if pct >= 99.5 {
        ">99%".to_string()
    } else if pct >= 9.95 {
        format!("{pct:.0}%")
    } else if pct >= 0.995 {
        format!("{}%", trimmed(format!("{pct:.1}")))
    } else if pct >= 0.005 {
        format!("{}%", trimmed(format!("{pct:.2}")))
    } else {
        "<0.01%".to_string()
    }
}

// ── Exact distribution ────────────────────────────────────────────────────────

/// Probabilities of `offset`, `offset + 1`, …
struct Pmf {
    offset: i64,
    p: Vec<f64>,
}

/// Counts arithmetic steps and stops when the budget is spent.
struct Budget(u64);

impl Budget {
    fn spend(&mut self, steps: u64) -> Option<()> {
        self.0 = self.0.checked_sub(steps)?;
        Some(())
    }
}

fn exact(expr: &DiceExpr) -> Option<Dist> {
    let mut budget = Budget(EXACT_BUDGET);
    let mut total = Pmf {
        offset: expr.flat_bonus,
        p: vec![1.0],
    };
    for g in &expr.groups {
        let group = match g.keep {
            Keep::Highest(n) | Keep::Lowest(n) if n < g.count => keep_group(
                g.count,
                g.sides,
                n,
                matches!(g.keep, Keep::Highest(_)),
                &mut budget,
            )?,
            _ => uniform_sum(g.count, g.sides, &mut budget)?,
        };
        total = convolve(&total, &group, &mut budget)?;
    }
    let pmf = match expr.modifier {
        Modifier::Advantage => best_of_two(&total, |f| f * f),
        Modifier::Disadvantage => best_of_two(&total, |f| 1.0 - (1.0 - f) * (1.0 - f)),
        _ => total,
    };
    let offset = pmf.offset;
    Some(Dist::from_pmf(
        pmf.p
            .into_iter()
            .enumerate()
            .map(|(i, p)| (offset + i64::try_from(i).unwrap_or(i64::MAX), p)),
        true,
    ))
}

/// The sum of `count` dice of `sides`, one die at a time with a sliding sum.
fn uniform_sum(count: u32, sides: u32, budget: &mut Budget) -> Option<Pmf> {
    let width = u64::from(count) * u64::from(sides - 1) + 1;
    if width > MAX_WIDTH {
        return None;
    }
    budget.spend(width.checked_mul(u64::from(count))?)?;
    let s = sides as usize;
    let mut p = vec![1.0];
    for _ in 0..count {
        let mut next = vec![0.0; p.len() + s - 1];
        let mut window = 0.0;
        for (i, slot) in next.iter_mut().enumerate() {
            if let Some(&add) = p.get(i) {
                window += add;
            }
            if i >= s {
                window -= p[i - s];
            }
            *slot = (window / f64::from(sides)).max(0.0);
        }
        p = next;
    }
    Some(Pmf {
        offset: i64::from(count),
        p,
    })
}

/// The kept sum of `count` dice of `sides` keeping the `keep` highest (or
/// lowest). Walks the faces from the kept end; for each face it decides how
/// many of the dice still unplaced show it.
fn keep_group(
    count: u32,
    sides: u32,
    keep: u32,
    highest: bool,
    budget: &mut Budget,
) -> Option<Pmf> {
    let n = count as usize;
    let k = keep as usize;
    let max_sum = k.checked_mul(sides as usize)?;
    let steps = u64::from(sides)
        .checked_mul(u64::from(count + 1).pow(2))?
        .checked_mul(max_sum as u64 + 1)?
        / 2;
    if max_sum as u64 >= MAX_WIDTH {
        return None;
    }
    budget.spend(steps)?;
    // dp[placed][kept sum]
    let row = max_sum + 1;
    let mut dp = vec![0.0; (n + 1) * row];
    dp[0] = 1.0;
    for step in 0..sides {
        let face = if highest { sides - step } else { step + 1 };
        // Faces left, this one included: each unplaced die shows this face
        // with probability 1 / left.
        let left = sides - step;
        let q = 1.0 / f64::from(left);
        let mut next = vec![0.0; (n + 1) * row];
        for placed in 0..=n {
            let remaining = n - placed;
            let kept_room = k.saturating_sub(placed);
            for sum in 0..row {
                let w = dp[placed * row + sum];
                if w == 0.0 {
                    continue;
                }
                if left == 1 {
                    let add = remaining.min(kept_room) * face as usize;
                    next[n * row + sum + add] += w;
                    continue;
                }
                // Binomial(remaining, q), term by term.
                let mut term = (1.0 - q).powi(i32::try_from(remaining).ok()?);
                for here in 0..=remaining {
                    let add = here.min(kept_room) * face as usize;
                    next[(placed + here) * row + sum + add] += w * term;
                    #[expect(clippy::cast_precision_loss, reason = "dice counts are small")]
                    let ratio = (remaining - here) as f64 / (here + 1) as f64;
                    term *= ratio * q / (1.0 - q);
                }
            }
        }
        dp = next;
    }
    Some(Pmf {
        offset: 0,
        p: dp[n * row..].to_vec(),
    })
}

fn convolve(a: &Pmf, b: &Pmf, budget: &mut Budget) -> Option<Pmf> {
    let width = (a.p.len() + b.p.len() - 1) as u64;
    if width > MAX_WIDTH {
        return None;
    }
    budget.spend((a.p.len() as u64).checked_mul(b.p.len() as u64)?)?;
    let mut p = vec![0.0; a.p.len() + b.p.len() - 1];
    for (i, &x) in a.p.iter().enumerate() {
        if x == 0.0 {
            continue;
        }
        for (j, &y) in b.p.iter().enumerate() {
            p[i + j] += x * y;
        }
    }
    Some(Pmf {
        offset: a.offset.checked_add(b.offset)?,
        p,
    })
}

/// The better (or worse) of two independent rolls, via the cumulative
/// distribution: `combine(F)` is the new P(total <= t).
fn best_of_two(pmf: &Pmf, combine: impl Fn(f64) -> f64) -> Pmf {
    let mut cumulative = 0.0;
    let mut previous = 0.0;
    let p = pmf
        .p
        .iter()
        .map(|&x| {
            cumulative = (cumulative + x).min(1.0);
            let now = combine(cumulative);
            let p = (now - previous).max(0.0);
            previous = now;
            p
        })
        .collect();
    Pmf {
        offset: pmf.offset,
        p,
    }
}

// ── Simulated distribution ────────────────────────────────────────────────────

fn simulated(expr: &DiceExpr) -> Option<Dist> {
    let dice: u64 = expr.groups.iter().map(|g| u64::from(g.count)).sum::<u64>()
        * if expr.modifier == Modifier::None {
            1
        } else {
            2
        };
    let samples = MAX_SAMPLES.min(SAMPLE_BUDGET / dice.max(1));
    if samples < MIN_SAMPLES {
        return None;
    }
    let mut rng = StdRng::seed_from_u64(SEED);
    let mut counts: BTreeMap<i64, u64> = BTreeMap::new();
    for _ in 0..samples {
        *counts.entry(roll_value(expr, &mut rng)).or_default() += 1;
    }
    #[expect(clippy::cast_precision_loss, reason = "sample counts are small")]
    let pmf = counts
        .into_iter()
        .map(|(v, c)| (v, c as f64 / samples as f64));
    Some(Dist::from_pmf(pmf, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn odds(text: &str) -> Odds {
        Odds::of(&parse_expr(text).unwrap())
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// The exact distribution against a large simulation.
    fn agrees_with_simulation(text: &str) {
        let expr = parse_expr(text).unwrap();
        let odds = Odds::of(&expr);
        assert!(!odds.approximate(), "{text} should be exact");
        let mut rng = StdRng::seed_from_u64(1);
        let sims = 200_000;
        let mut counts: BTreeMap<i64, u64> = BTreeMap::new();
        for _ in 0..sims {
            *counts.entry(roll_value(&expr, &mut rng)).or_default() += 1;
        }
        let mut below = 0;
        for (&value, &count) in &counts {
            below += count;
            #[expect(clippy::cast_precision_loss, reason = "test counts")]
            let simulated = below as f64 / f64::from(sims);
            let exact = odds.at_most(value).unwrap();
            assert!(
                (simulated - exact).abs() < 0.006,
                "{text}: P(<= {value}) exact {exact}, simulated {simulated}"
            );
        }
    }

    #[test]
    fn plain_dice_are_exact() {
        let o = odds("2d6+3");
        assert_eq!((o.min, o.max), (5, 15));
        assert!(close(o.mean.unwrap(), 10.0));
        assert!(close(o.at_least(10).unwrap(), 21.0 / 36.0));
        assert!(close(o.at_least(5).unwrap(), 1.0));
        assert!(close(o.at_least(16).unwrap(), 0.0));
        assert!(close(o.at_most(5).unwrap(), 1.0 / 36.0));
    }

    #[test]
    fn advantage_and_disadvantage_are_exact() {
        let adv = odds("adv d20");
        assert!(close(adv.at_least(20).unwrap(), 1.0 - 0.95 * 0.95));
        assert!(close(adv.mean.unwrap(), 13.825));
        let dis = odds("dis d20+2");
        assert!(close(dis.at_least(22).unwrap(), 0.05 * 0.05));
        assert!(!adv.approximate() && !dis.approximate());
    }

    #[test]
    fn keep_rules_are_exact() {
        // 4d6kh3: the classic ability score, mean 12.2446.
        let o = odds("4d6kh3");
        assert!((o.mean.unwrap() - 12.244_598).abs() < 1e-5);
        assert!(close(o.at_least(18).unwrap(), 21.0 / 1296.0));
        assert!(close(o.at_most(3).unwrap(), 1.0 / 1296.0));
        // 2d20kh1 is advantage on a single die.
        assert!(close(
            odds("2d20kh1").at_least(20).unwrap(),
            1.0 - 0.95 * 0.95
        ));
        assert!(close(odds("2d20kl1").at_least(20).unwrap(), 0.0025));
        assert!(close(odds("3d6kh0").at_least(0).unwrap(), 1.0));
        for text in ["4d6kl2+d8", "adv 3d10kh2-1", "dis 5d4kl3+2d6", "6d8kh6"] {
            agrees_with_simulation(text);
        }
    }

    #[test]
    fn large_pools_are_simulated_or_left_out() {
        let big = odds("90d20kh45+90d20kl45");
        assert!(big.approximate());
        assert!(big.at_least(big.min).is_some());
        let huge = odds("9000d1000");
        assert!(huge.mean.is_some() && huge.at_least(10).is_none());
        assert_eq!(huge.summary(Some(10)), "9000–9000000 · avg 4504500 · ≥10");
        let huge_keep = odds("adv 9000d1000kh3");
        assert!(huge_keep.mean.is_none());
    }

    #[test]
    fn summaries_and_luck() {
        let o = odds("d20+5");
        assert_eq!(o.summary(None), "6–25 · avg 15.5");
        assert_eq!(o.summary(Some(20)), "6–25 · avg 15.5 · ≥20 30%");
        assert_eq!(o.luck(25).unwrap(), "top 5%");
        assert_eq!(o.luck(6).unwrap(), "bottom 5%");
        assert_eq!(o.luck(15).unwrap(), "bottom 50%");
        assert_eq!(o.default_target(), 16);
        assert_eq!(odds("3d6").luck(18).unwrap(), "top 0.46%");
        assert_eq!(odds("d1+2").summary(Some(3)), "always 3 · ≥3 100%");
        assert!(odds("d1").luck(1).is_none());
        assert!(odds("90d20kh45").summary(None).contains("avg ≈"));
    }

    #[test]
    fn percentages_stay_short() {
        assert_eq!(percent(1.0), "100%");
        assert_eq!(percent(0.0), "0%");
        assert_eq!(percent(0.999), ">99%");
        assert_eq!(percent(0.5), "50%");
        assert_eq!(percent(0.0833), "8.3%");
        assert_eq!(percent(0.05), "5%");
        assert_eq!(percent(0.0046), "0.46%");
        assert_eq!(percent(0.005), "0.5%");
        assert_eq!(percent(0.000_13), "0.01%");
        assert_eq!(percent(0.000_01), "<0.01%");
    }

    #[test]
    fn the_cache_follows_the_text() {
        let cache = OddsCache::default();
        assert_eq!(cache.summary("2d6", None).unwrap(), "2–12 · avg 7");
        assert_eq!(
            cache.summary("2d6 ", Some(7)).unwrap(),
            "2–12 · avg 7 · ≥7 58%"
        );
        assert!(cache.summary("2x6", None).is_none());
        assert_eq!(cache.summary("", Some(12)).unwrap(), "≥12");
        assert_eq!(cache.nudge("d20+5", None, 1), 16);
        assert_eq!(cache.nudge("", None, -1), 10);
        assert_eq!(cache.nudge("d20", Some(15), -1), 14);
    }
}
