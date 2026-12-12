//! The error returned by the parser.

use alloc::string::String;
use core::fmt;
use core::ops::Range;

/// What is wrong with a dice expression that does not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseErrorKind {
    /// The number of dice before the `d` is not a positive integer, as in
    /// `0d6` or `xd6`; holds the offending text or the rule it breaks.
    InvalidDiceCount(String),
    /// The sides after the `d`, or the count after `kh`/`kl`, are not a
    /// positive integer, as in `2d0` or `2d`; holds the offending text or the
    /// rule it breaks.
    InvalidSides(String),
    /// A dice group is subtracted, as in `d20-1d4`.
    NegativeDiceGroup,
    /// The expression has no dice, as in `5` or an empty string.
    NoDiceFound,
    /// A term is neither dice nor a whole number, as in `2d6+x`; holds the
    /// term.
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

/// Error returned by [`parse_expr`](crate::parse_expr): what is wrong, and where.
///
/// [`span`](Self::span) is a byte range of the string given to [`parse_expr`](crate::parse_expr),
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

#[cfg(test)]
mod tests {
    use crate::*;
    use std::prelude::rust_2024::*;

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
}
