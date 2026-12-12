//! Rolling an expression for the dice front ends (`--gui` and `--tui`).
//!
//! Rust stays the source of truth: every expression is parsed and rolled with
//! `roll_detailed()`. The result also says which dice are thrown in the tray;
//! the physics only decides how they tumble.

use crate::shared::sim::geometry;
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
    let (thrown, capped, hidden_sides) = thrown_dice(&roll);
    let stats = roll_stats(&expr);
    Ok(Rolled {
        input: input.to_string(),
        expression: expr.to_string(),
        flat_bonus: expr.flat_bonus,
        roll,
        thrown,
        capped,
        hidden_sides,
        range: (stats.min, stats.max),
    })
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
/// [`MAX_THROWN_DICE`]. Returns the dice, whether the cap was hit, and the
/// sizes that cannot be drawn.
fn thrown_dice(roll: &DetailedRoll) -> (Vec<Thrown>, bool, Vec<u32>) {
    let mut thrown = Vec::new();
    let mut hidden: Vec<u32> = Vec::new();
    let mut capped = false;
    let several = roll.attempts.len() > 1;
    for (index, attempt) in roll.attempts.iter().enumerate() {
        for die in &attempt.dice {
            if !geometry::DRAWABLE_SIDES.contains(&die.sides) {
                if !hidden.contains(&die.sides) {
                    hidden.push(die.sides);
                }
                continue;
            }
            if thrown.len() == MAX_THROWN_DICE {
                capped = true;
                continue;
            }
            thrown.push(Thrown {
                sides: die.sides,
                value: die.value,
                counts: die.kept && (!several || index == roll.chosen),
            });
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
        let expr = parse_expr("1d6+1d20+1d6+1d7").unwrap();
        let roll = roll_detailed(&expr, &mut StdRng::seed_from_u64(1));
        let (thrown, capped, hidden) = thrown_dice(&roll);
        assert_eq!(
            thrown.iter().map(|t| t.sides).collect::<Vec<_>>(),
            [6, 20, 6]
        );
        assert!(thrown.iter().all(|t| t.counts));
        assert_eq!((capped, hidden), (false, vec![7]));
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
