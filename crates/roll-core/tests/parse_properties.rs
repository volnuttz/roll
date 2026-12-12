//! Property tests for the public dice-expression parser.
//!
//! The parser is the crate's public contract (see `docs/DICE-SYNTAX.md`), so
//! these check it against generated input rather than a fixed list:
//!
//! - it never panics, whatever the input;
//! - an error's span is a valid range of the caller's string;
//! - a valid expression, however it is spaced and cased, parses to the
//!   expression it was built from;
//! - parsing what `Display` prints gives back the same expression;
//! - every roll of a parsed expression lies within `roll_stats()`, without
//!   overflowing, however large its numbers.

use proptest::prelude::*;
use rand::SeedableRng;
use rand::rngs::SmallRng;
use roll_core::{DiceExpr, DiceGroup, Keep, Modifier, parse_expr, roll_detailed, roll_stats};

/// Input that looks like dice notation, so the parser gets past its first
/// checks far more often than with arbitrary text.
fn dice_like() -> impl Strategy<Value = String> {
    proptest::string::string_regex("[ \tadisvADkhlKHL0-9d+\\-é]{0,24}").expect("valid regex")
}

fn modifier() -> impl Strategy<Value = Modifier> {
    prop_oneof![
        Just(Modifier::None),
        Just(Modifier::Advantage),
        Just(Modifier::Disadvantage),
    ]
}

fn group() -> impl Strategy<Value = DiceGroup> {
    let keep = prop_oneof![
        Just(Keep::All),
        (0u32..=20).prop_map(Keep::Highest),
        (0u32..=20).prop_map(Keep::Lowest),
    ];
    (1u32..=100, 1u32..=1000, keep).prop_map(|(count, sides, keep)| DiceGroup {
        count,
        sides,
        keep,
    })
}

/// A valid expression and the text for it, written the way a person might:
/// mixed case, optional `1` counts, spaces around operators, and flat bonuses
/// before, between and after the dice.
fn written_expr() -> impl Strategy<Value = (DiceExpr, String)> {
    let bonuses = proptest::collection::vec(-1000i64..=1000, 0..4);
    let groups = proptest::collection::vec(group(), 1..5);
    (modifier(), groups, bonuses, any::<u64>()).prop_map(|(modifier, groups, bonuses, style)| {
        let mut bits = style;
        let mut flip = || {
            let bit = bits & 1 == 1;
            bits = bits.rotate_right(1);
            bit
        };

        let mut terms: Vec<String> = groups
            .iter()
            .map(|g| {
                let count = if g.count == 1 && flip() {
                    String::new()
                } else {
                    g.count.to_string()
                };
                let keep = match g.keep {
                    Keep::All => String::new(),
                    Keep::Highest(n) => format!("kh{n}"),
                    Keep::Lowest(n) => format!("kl{n}"),
                };
                format!("{count}d{}{keep}", g.sides)
            })
            .collect();
        // Signed bonuses go anywhere except before the first term, where a
        // leading `-` would need a dice group to subtract from.
        for (i, b) in bonuses.iter().enumerate() {
            let at = 1 + (i * 7 + usize::from(flip())) % terms.len();
            terms.insert(at, b.to_string());
        }

        let mut text = match modifier {
            Modifier::None => String::new(),
            Modifier::Advantage => "adv".to_string(),
            Modifier::Disadvantage => "dis".to_string(),
        };
        // `advd20` and `adv d20` are both accepted.
        if !text.is_empty() && flip() {
            text.push(' ');
        }
        for (i, term) in terms.iter().enumerate() {
            let space = if flip() { " " } else { "" };
            if i > 0 {
                match term.strip_prefix('-') {
                    Some(rest) => text.push_str(&format!("{space}-{space}{rest}")),
                    None => text.push_str(&format!("{space}+{space}{term}")),
                }
            } else {
                text.push_str(term);
            }
        }
        if flip() {
            text = text.to_uppercase();
        }
        if flip() {
            text = format!("  {text}\t");
        }

        let expr = DiceExpr {
            modifier,
            groups,
            flat_bonus: bonuses.iter().sum(),
        };
        (expr, text)
    })
}

/// An error must point inside the caller's string, on character boundaries,
/// so front ends can underline it.
fn check_span(input: &str) -> Result<(), TestCaseError> {
    if let Err(err) = parse_expr(input) {
        let span = err.span();
        prop_assert!(span.start <= span.end, "{span:?} for {input:?}");
        prop_assert!(
            input.get(span.clone()).is_some(),
            "{span:?} is not a slice of {input:?}"
        );
    }
    Ok(())
}

/// A few rolls of `expr` stay within its analytical minimum and maximum.
fn check_rolls(expr: &DiceExpr, seed: u64) -> Result<(), TestCaseError> {
    let stats = roll_stats(expr);
    prop_assert!(stats.min <= stats.max, "{stats:?} for {expr}");
    let mut rng = SmallRng::seed_from_u64(seed);
    for _ in 0..8 {
        let total = roll_detailed(expr, &mut rng).total;
        prop_assert!(
            (stats.min..=stats.max).contains(&total),
            "{expr} rolled {total} outside {stats:?}"
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    #[test]
    fn arbitrary_text_never_panics_and_spans_index_the_input(input in any::<String>()) {
        check_span(&input)?;
    }

    #[test]
    fn dice_like_text_never_panics_and_spans_index_the_input(input in dice_like()) {
        check_span(&input)?;
    }

    #[test]
    fn huge_flat_bonuses_are_an_error_not_a_panic(
        bonuses in proptest::collection::vec(any::<i64>().prop_map(i64::unsigned_abs), 1..4),
        negative in any::<bool>(),
    ) {
        let sign = if negative { "-" } else { "+" };
        let input: String = core::iter::once("d6".to_string())
            .chain(bonuses.iter().map(|b| format!("{sign}{b}")))
            .collect();
        check_span(&input)?;
        if let Ok(expr) = parse_expr(&input) {
            check_rolls(&expr, 0)?;
        }
    }

    #[test]
    fn written_expressions_parse_to_what_they_describe((expr, text) in written_expr()) {
        prop_assert_eq!(parse_expr(&text), Ok(expr), "input: {:?}", text);
    }

    #[test]
    fn display_round_trips((expr, _) in written_expr()) {
        let shown = expr.to_string();
        prop_assert_eq!(parse_expr(&shown), Ok(expr), "displayed as: {:?}", shown);
    }

    #[test]
    fn rolls_stay_within_the_stats((expr, _) in written_expr(), seed in any::<u64>()) {
        check_rolls(&expr, seed)?;
    }

    #[test]
    fn rolls_near_the_limits_do_not_overflow(
        bonus in prop_oneof![any::<i64>(), Just(i64::MAX - 6), Just(i64::MIN + 1)],
        sides in prop_oneof![1u32..=20, Just(u32::MAX)],
        seed in any::<u64>(),
    ) {
        let sign = if bonus < 0 { "-" } else { "+" };
        let input = format!("d{sides}{sign}{}", bonus.unsigned_abs());
        if let Ok(expr) = parse_expr(&input) {
            check_rolls(&expr, seed)?;
        }
    }

    #[test]
    fn parsed_expressions_redisplay_the_same(input in dice_like()) {
        if let Ok(expr) = parse_expr(&input) {
            let shown = expr.to_string();
            let again = parse_expr(&shown);
            prop_assert_eq!(again, Ok(expr), "{:?} displayed as {:?}", input, shown);
        }
    }
}
