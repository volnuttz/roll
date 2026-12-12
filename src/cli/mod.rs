//! The command line: flags, one-off rolls and probability queries
//! ([`oneshot`]), and the REPL ([`repl`]). `main` reads the flags and starts
//! this, the TUI or the 3D window.

pub(crate) mod oneshot;
pub(crate) mod repl;

use clap::Parser;
use roll::ProbabilityQuery;

#[derive(Parser)]
#[command(
    name = "roll",
    version,
    about = "Roll dice using TTRPG expressions like '2d10+4' or 'adv d20+5'"
)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is an independent command-line flag"
)]
pub(crate) struct Cli {
    /// Dice expression, e.g. "2d10+4", "adv d20+5", "4d6kh3"
    pub(crate) expression: Vec<String>,

    /// Show full probability distribution as a histogram
    #[arg(long, conflicts_with_all = ["prob_ge", "prob_eq", "prob_le", "prob_range"])]
    pub(crate) dist: bool,

    /// Calculate probability of rolling at least this value
    #[arg(long, conflicts_with_all = ["prob_eq", "prob_le", "prob_range"])]
    pub(crate) prob_ge: Option<i64>,

    /// Calculate probability of rolling exactly this value
    #[arg(long, conflicts_with_all = ["prob_ge", "prob_le", "prob_range"])]
    pub(crate) prob_eq: Option<i64>,

    /// Calculate probability of rolling at most this value
    #[arg(long, conflicts_with_all = ["prob_ge", "prob_eq", "prob_range"])]
    pub(crate) prob_le: Option<i64>,

    /// Calculate probability of rolling within an inclusive MIN..MAX range
    #[arg(long, value_name = "MIN..MAX", value_parser = parse_probability_range, conflicts_with_all = ["prob_ge", "prob_eq", "prob_le"])]
    pub(crate) prob_range: Option<(i64, i64)>,

    /// Enter interactive REPL mode (type expressions, 'quit' to exit)
    #[arg(long)]
    pub(crate) repl: bool,

    /// Launch interactive TUI mode
    #[arg(long, short = 't')]
    pub(crate) tui: bool,

    /// Open a window and roll animated 3D dice
    #[arg(
        long,
        short = 'g',
        conflicts_with_all = [
            "dist", "prob_ge", "prob_eq", "prob_le", "prob_range",
            "repl", "tui",
        ]
    )]
    pub(crate) gui: bool,
}

fn parse_probability_range(value: &str) -> Result<(i64, i64), String> {
    let (min, max) = value
        .split_once("..")
        .ok_or_else(|| "range must use MIN..MAX syntax".to_string())?;
    let min = min
        .parse::<i64>()
        .map_err(|_| format!("invalid range minimum: '{min}'"))?;
    let max = max
        .parse::<i64>()
        .map_err(|_| format!("invalid range maximum: '{max}'"))?;
    if min > max {
        return Err("range minimum must not exceed maximum".to_string());
    }
    Ok((min, max))
}

impl Cli {
    /// The probability asked for by `--prob-ge`, `--prob-eq`, `--prob-le` or
    /// `--prob-range` (they conflict, so at most one is set).
    pub(crate) fn query(&self) -> Option<ProbabilityQuery> {
        self.prob_ge
            .map(ProbabilityQuery::AtLeast)
            .or_else(|| self.prob_eq.map(ProbabilityQuery::Equal))
            .or_else(|| self.prob_le.map(ProbabilityQuery::AtMost))
            .or_else(|| {
                self.prob_range
                    .map(|(min, max)| ProbabilityQuery::InclusiveRange(min, max))
            })
    }
}

/// Simulations for distributions and estimated probabilities: `SIMS`, or a
/// million.
pub(crate) fn sims_from_env() -> u64 {
    std::env::var("SIMS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn the_flags_are_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn probability_ranges_parse() {
        assert_eq!(parse_probability_range("3..7"), Ok((3, 7)));
        assert_eq!(parse_probability_range("-2..-2"), Ok((-2, -2)));
        assert!(parse_probability_range("7..3").is_err());
        assert!(parse_probability_range("3-7").is_err());
        assert!(parse_probability_range("a..7").is_err());
    }

    #[test]
    fn the_first_probability_flag_is_the_query() {
        let cli = Cli::parse_from(["roll", "d20", "--prob-range", "5..10"]);
        assert_eq!(cli.query(), Some(ProbabilityQuery::InclusiveRange(5, 10)));
        assert_eq!(Cli::parse_from(["roll", "d20"]).query(), None);
    }
}
