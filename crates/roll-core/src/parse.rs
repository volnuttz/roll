//! Parsing dice expressions, with byte spans for errors.

use alloc::string::ToString;
use alloc::vec::Vec;
use core::ops::Range;
use core::str::FromStr;

use crate::{DiceExpr, DiceGroup, Keep, Modifier, ParseError, ParseErrorKind};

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

#[cfg(test)]
mod tests {
    use crate::*;
    use std::prelude::rust_2024::*;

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
}
