//! Rolling an expression for the dice front ends (`--gui` and `--tui`).
//!
//! Rust stays the source of truth: every expression is parsed and rolled with
//! `roll_detailed()`. The result also says which dice are thrown in the tray;
//! the physics only decides how they tumble.

use crate::shared::odds::Odds;
use crate::shared::sim::geometry::{self, Faces};
use roll::{DetailedRoll, ParseError, parse_expr, roll_detailed, roll_stats};
use std::fmt::Write as _;

/// More dice than this make the tray unreadable.
const MAX_THROWN_DICE: usize = 30;

/// A die that will be thrown in the tray.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thrown {
    pub sides: u32,
    pub value: u32,
    /// False for dice dropped by a keep rule or in the losing attempt.
    pub counts: bool,
    /// A d100 is thrown as two d10s: tens, then units.
    pub faces: Faces,
    /// This d20 counts and landed on 20 or 1. A roll can have both, on
    /// different dice; [`Rolled::natural`] then names the 20.
    pub natural: Option<Natural>,
}

/// A d20 that counts landed on 20 or on 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Natural {
    Twenty,
    One,
}

impl Natural {
    /// `natural 20` or `natural 1`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Twenty => "natural 20",
            Self::One => "natural 1",
        }
    }
}

/// One rolled expression, ready to show.
#[derive(Debug, Clone)]
pub struct Rolled {
    pub input: String,
    pub expression: String,
    pub flat_bonus: i64,
    pub roll: DetailedRoll,
    pub thrown: Vec<Thrown>,
    pub capped: bool,
    pub hidden_sides: Vec<u32>,
    /// Lowest and highest possible totals, for the tumbling number.
    pub range: (i64, i64),
    /// A natural 20 (or else a natural 1) on a d20 that counts.
    pub natural: Option<Natural>,
    /// How rare the total is, such as `top 8%`.
    pub luck: Option<String>,
}

/// Parse, roll, and print the result to the terminal.
///
/// # Errors
///
/// The [`ParseError`] if `input` is not a dice expression.
pub fn roll_input(input: &str, rng: &mut impl rand::Rng) -> Result<Rolled, ParseError> {
    let rolled = roll_quiet(input, rng)?;
    println!("{}", summary(&rolled));
    Ok(rolled)
}

/// One-line terminal summary such as `2d6+1 => [4, 2] (+1) = 7`.
pub(crate) fn summary(rolled: &Rolled) -> String {
    format!(
        "{} => {} = {}",
        rolled.expression,
        breakdown(&rolled.roll, rolled.flat_bonus, Style::Plain),
        rolled.roll.total
    )
}

/// Like [`roll_input`], without printing: for the full-screen TUI.
///
/// # Errors
///
/// The [`ParseError`] if `input` is not a dice expression.
pub(crate) fn roll_quiet(input: &str, rng: &mut impl rand::Rng) -> Result<Rolled, ParseError> {
    let input = input.trim();
    let expr = parse_expr(input)?;
    let roll = roll_detailed(&expr, rng);
    let natural = natural(&roll);
    let (thrown, capped, hidden_sides) = thrown_dice(&roll);
    let stats = roll_stats(&expr);
    let luck = Odds::of(&expr).luck(roll.total);
    Ok(Rolled {
        input: input.to_string(),
        expression: expr.to_string(),
        flat_bonus: expr.flat_bonus,
        roll,
        thrown,
        capped,
        hidden_sides,
        range: (stats.min, stats.max),
        natural,
        luck,
    })
}

/// A natural 20 among the d20s that count, or else a natural 1.
fn natural(roll: &DetailedRoll) -> Option<Natural> {
    let attempt = roll.attempts.get(roll.chosen)?;
    let d20s = || {
        attempt
            .dice
            .iter()
            .filter(|d| d.kept && d.sides == 20)
            .map(|d| d.value)
    };
    if d20s().any(|v| v == 20) {
        Some(Natural::Twenty)
    } else if d20s().any(|v| v == 1) {
        Some(Natural::One)
    } else {
        None
    }
}

/// How [`breakdown`] marks dropped dice and the losing attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Style {
    /// Plain text: dropped dice between tildes, `~1~`.
    Plain,
    /// The tildes plus ANSI styles: dropped dice dimmed and struck through,
    /// the losing advantage or disadvantage attempt dimmed.
    Ansi,
}

impl Style {
    /// [`Style::Ansi`] when stdout is a terminal and `NO_COLOR` is unset.
    pub(crate) fn for_stdout() -> Self {
        use std::io::IsTerminal as _;
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        if std::io::stdout().is_terminal() && !no_color {
            Self::Ansi
        } else {
            Self::Plain
        }
    }
}

/// Terminal breakdown such as `[6, ~1~, 4, 3] + [2] (+1)`: every die in roll
/// order, dropped dice between tildes, attempts joined by `vs`.
pub(crate) fn breakdown(roll: &DetailedRoll, flat_bonus: i64, style: Style) -> String {
    let ansi = style == Style::Ansi;
    let attempts: Vec<String> = roll
        .attempts
        .iter()
        .enumerate()
        .map(|(index, attempt)| {
            let lost = roll.attempts.len() > 1 && index != roll.chosen;
            let mut groups: Vec<Vec<String>> = Vec::new();
            for die in &attempt.dice {
                if groups.len() <= die.group {
                    groups.resize(die.group + 1, Vec::new());
                }
                let value = match (die.kept, ansi, lost) {
                    (true, _, _) => die.value.to_string(),
                    (false, false, _) => format!("~{}~", die.value),
                    // Inside a dimmed attempt only the strike-through changes.
                    (false, true, true) => format!("\x1b[9m~{}~\x1b[29m", die.value),
                    (false, true, false) => format!("\x1b[2;9m~{}~\x1b[22;29m", die.value),
                };
                groups[die.group].push(value);
            }
            let text = groups
                .iter()
                .map(|g| format!("[{}]", g.join(", ")))
                .collect::<Vec<_>>()
                .join(" + ");
            if ansi && lost {
                format!("\x1b[2m{text}\x1b[22m")
            } else {
                text
            }
        })
        .collect();
    let mut out = attempts.join(" vs ");
    if flat_bonus != 0 {
        let _ = write!(out, " ({flat_bonus:+})");
    }
    out
}

/// Pick the dice to throw: every drawable die across all attempts, up to
/// [`MAX_THROWN_DICE`], with each d100 as a pair of d10s. Returns the dice,
/// whether the cap was hit, and the sizes that cannot be drawn. Each d20 that
/// counts and shows 20 or 1 is marked as a natural.
fn thrown_dice(roll: &DetailedRoll) -> (Vec<Thrown>, bool, Vec<u32>) {
    let mut thrown = Vec::new();
    let mut hidden: Vec<u32> = Vec::new();
    let mut capped = false;
    let several = roll.attempts.len() > 1;
    for (index, attempt) in roll.attempts.iter().enumerate() {
        for die in &attempt.dice {
            let counts = die.kept && (!several || index == roll.chosen);
            let pieces: Vec<(u32, u32, Faces)> = if die.sides == 100 {
                let (tens, units) = geometry::percentile_pair(die.value);
                vec![(10, tens, Faces::Tens), (10, units, Faces::Plain)]
            } else if geometry::DRAWABLE_SIDES.contains(&die.sides) {
                vec![(die.sides, die.value, Faces::Plain)]
            } else {
                if !hidden.contains(&die.sides) {
                    hidden.push(die.sides);
                }
                continue;
            };
            if thrown.len() + pieces.len() > MAX_THROWN_DICE {
                capped = true;
                continue;
            }
            let face = match die.value {
                20 => Some(Natural::Twenty),
                1 => Some(Natural::One),
                _ => None,
            };
            let natural = face.filter(|_| counts && die.sides == 20);
            thrown.extend(pieces.into_iter().map(|(sides, value, faces)| Thrown {
                sides,
                value,
                counts,
                faces,
                natural,
            }));
        }
    }
    (thrown, capped, hidden)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn thrown_dice_skip_undrawable_sizes() {
        let expr = parse_expr("1d6+1d20+1d6+1d7+1d3").unwrap();
        let roll = roll_detailed(&expr, &mut StdRng::seed_from_u64(1));
        let (thrown, capped, hidden) = thrown_dice(&roll);
        assert_eq!(
            thrown.iter().map(|t| t.sides).collect::<Vec<_>>(),
            [6, 20, 6]
        );
        assert!(thrown.iter().all(|t| t.counts));
        assert_eq!((capped, hidden), (false, vec![7, 3]));
    }

    #[test]
    fn a_d100_is_thrown_as_tens_and_units() {
        for seed in 0..20 {
            let expr = parse_expr("2d100").unwrap();
            let roll = roll_detailed(&expr, &mut StdRng::seed_from_u64(seed));
            let (thrown, _, hidden) = thrown_dice(&roll);
            assert!(hidden.is_empty());
            assert_eq!(thrown.len(), 4);
            for (pair, die) in thrown.chunks(2).zip(&roll.attempts[0].dice) {
                assert_eq!((pair[0].sides, pair[0].faces), (10, Faces::Tens));
                assert_eq!((pair[1].sides, pair[1].faces), (10, Faces::Plain));
                let digit = |v: u32| v % 10;
                let read = digit(pair[0].value) * 10 + digit(pair[1].value);
                assert_eq!(if read == 0 { 100 } else { read }, die.value);
            }
        }
        // A pair is never split by the cap.
        let expr = parse_expr("29d6+1d100").unwrap();
        let roll = roll_detailed(&expr, &mut StdRng::seed_from_u64(1));
        let (thrown, capped, _) = thrown_dice(&roll);
        assert_eq!((thrown.len(), capped), (29, true));
    }

    #[test]
    fn naturals_come_from_d20s_that_count() {
        let mut twenty = 0;
        let mut one = 0;
        for seed in 0..400 {
            let mut rng = StdRng::seed_from_u64(seed);
            let rolled = roll_quiet("adv d20+2d20kl1", &mut rng).unwrap();
            let chosen = &rolled.roll.attempts[rolled.roll.chosen];
            let kept: Vec<u32> = chosen
                .dice
                .iter()
                .filter(|d| d.kept)
                .map(|d| d.value)
                .collect();
            let expected = if kept.contains(&20) {
                Some(Natural::Twenty)
            } else if kept.contains(&1) {
                Some(Natural::One)
            } else {
                None
            };
            assert_eq!(rolled.natural, expected, "seed {seed}");
            let glowing: Vec<&Thrown> = rolled
                .thrown
                .iter()
                .filter(|t| t.natural.is_some())
                .collect();
            assert_eq!(glowing.is_empty(), expected.is_none());
            for t in &glowing {
                assert!(t.counts && t.sides == 20);
                let own = if t.value == 20 {
                    Natural::Twenty
                } else {
                    Natural::One
                };
                assert_eq!(t.natural, Some(own), "seed {seed}");
            }
            if expected.is_some() {
                assert!(glowing.iter().any(|t| t.natural == expected));
            }
            twenty += usize::from(expected == Some(Natural::Twenty));
            one += usize::from(expected == Some(Natural::One));
        }
        assert!(twenty > 0 && one > 0);
        assert!(
            roll_quiet("d6", &mut StdRng::seed_from_u64(1))
                .unwrap()
                .natural
                .is_none()
        );
    }

    #[test]
    fn a_twenty_and_a_one_each_get_their_ring() {
        for seed in 0..2000 {
            let rolled = roll_quiet("2d20", &mut StdRng::seed_from_u64(seed)).unwrap();
            let mut values: Vec<u32> = rolled.thrown.iter().map(|t| t.value).collect();
            values.sort_unstable();
            if values != [1, 20] {
                continue;
            }
            assert_eq!(
                rolled.natural,
                Some(Natural::Twenty),
                "the 20 names the roll"
            );
            for t in &rolled.thrown {
                let own = if t.value == 20 {
                    Natural::Twenty
                } else {
                    Natural::One
                };
                assert_eq!(t.natural, Some(own));
            }
            return;
        }
        panic!("no 2d20 roll of 20 and 1 in 2000 seeds");
    }

    #[test]
    fn rolls_say_how_lucky_they_were() {
        let rolled = roll_quiet("d20", &mut StdRng::seed_from_u64(2)).unwrap();
        let luck = rolled.luck.unwrap();
        assert!(
            luck.starts_with("top ") || luck.starts_with("bottom "),
            "{luck}"
        );
        assert!(roll_quiet("3", &mut StdRng::seed_from_u64(2)).is_err());
        assert!(
            roll_quiet("d1", &mut StdRng::seed_from_u64(2))
                .unwrap()
                .luck
                .is_none()
        );
    }

    #[test]
    fn thrown_dice_are_capped() {
        let expr = parse_expr("40d6").unwrap();
        let roll = roll_detailed(&expr, &mut StdRng::seed_from_u64(1));
        let (thrown, capped, _) = thrown_dice(&roll);
        assert_eq!((thrown.len(), capped), (MAX_THROWN_DICE, true));
    }

    #[test]
    fn losing_attempt_and_dropped_dice_do_not_count() {
        let expr = parse_expr("adv 4d6kh3").unwrap();
        let roll = roll_detailed(&expr, &mut StdRng::seed_from_u64(3));
        let (thrown, _, _) = thrown_dice(&roll);
        assert_eq!(thrown.len(), 8);
        // Only the three kept dice of the chosen attempt count.
        assert_eq!(thrown.iter().filter(|t| t.counts).count(), 3);
    }

    #[test]
    fn breakdown_marks_dropped_dice_and_attempts() {
        let expr = parse_expr("adv 4d6kh3+2").unwrap();
        let roll = roll_detailed(&expr, &mut StdRng::seed_from_u64(1));
        let text = breakdown(&roll, expr.flat_bonus, Style::Plain);
        assert_eq!(text.matches(" vs ").count(), 1);
        assert_eq!(text.matches('~').count(), 4); // one dropped die per attempt
        assert_eq!(text.matches(", ").count(), 6); // all four dice per attempt
        assert!(text.ends_with("(+2)"));
        assert!(!text.contains('\x1b'));
    }

    #[test]
    fn ansi_breakdown_dims_dropped_dice_and_losing_attempt() {
        let expr = parse_expr("adv 4d6kh3").unwrap();
        let roll = roll_detailed(&expr, &mut StdRng::seed_from_u64(1));
        let text = breakdown(&roll, 0, Style::Ansi);
        assert_eq!(text.matches("\x1b[2m").count(), 1); // the losing attempt
        assert_eq!(text.matches("~\x1b[").count(), 2); // each dropped die is reset
        let plain = breakdown(&roll, 0, Style::Plain);
        let mut stripped = String::new();
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                chars.by_ref().find(|&c| c == 'm');
            } else {
                stripped.push(c);
            }
        }
        assert_eq!(stripped, plain);
    }

    #[test]
    fn roll_input_rolls_and_reports_errors() {
        let mut rng = StdRng::seed_from_u64(5);
        let rolled = roll_input(" 8d6 ", &mut rng).unwrap();
        assert_eq!(rolled.expression, "8d6");
        assert_eq!(rolled.thrown.len(), 8);
        assert!(roll_input("2x9", &mut rng).is_err());
    }
}
