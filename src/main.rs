#[allow(clippy::pedantic)]
mod gui;
#[allow(clippy::pedantic)]
mod palette;
#[allow(clippy::pedantic)]
mod pool;
#[allow(clippy::pedantic)]
mod roll_session;
#[allow(clippy::pedantic)]
mod sim;
#[allow(clippy::pedantic)]
mod tui;

use clap::Parser;
use roll::{
    ParseError, ProbabilityQuery, compute_distribution, estimate_query_probability,
    exact_query_probability, parse_expr, render_distribution, roll_verbose,
};
use std::io::Write as _;

#[derive(Parser)]
#[command(
    name = "roll",
    version,
    about = "Roll dice using TTRPG expressions like '2d10+4' or 'adv d20+5'"
)]
struct Cli {
    /// Dice expression, e.g. "2d10+4", "adv d20+5", "4d6kh3"
    expression: Vec<String>,

    /// Show full probability distribution as a histogram
    #[arg(long, conflicts_with_all = ["prob_ge", "prob_eq", "prob_le", "prob_range"])]
    dist: bool,

    /// Calculate probability of rolling at least this value
    #[arg(long, conflicts_with_all = ["prob_eq", "prob_le", "prob_range"])]
    prob_ge: Option<i64>,

    /// Calculate probability of rolling exactly this value
    #[arg(long, conflicts_with_all = ["prob_ge", "prob_le", "prob_range"])]
    prob_eq: Option<i64>,

    /// Calculate probability of rolling at most this value
    #[arg(long, conflicts_with_all = ["prob_ge", "prob_eq", "prob_range"])]
    prob_le: Option<i64>,

    /// Calculate probability of rolling within an inclusive MIN..MAX range
    #[arg(long, value_name = "MIN..MAX", value_parser = parse_probability_range, conflicts_with_all = ["prob_ge", "prob_eq", "prob_le"])]
    prob_range: Option<(i64, i64)>,

    /// Enter interactive REPL mode (type expressions, 'quit' to exit)
    #[arg(long)]
    repl: bool,

    /// Launch interactive TUI mode
    #[arg(long, short = 't')]
    tui: bool,

    /// Open a window and roll animated 3D dice
    #[arg(
        long,
        short = 'g',
        conflicts_with_all = [
            "dist", "prob_ge", "prob_eq", "prob_le", "prob_range",
            "repl", "tui",
        ]
    )]
    gui: bool,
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

// ── Roll handling ─────────────────────────────────────────────────────────────

struct HandleOptions {
    dist: bool,
    query: Option<ProbabilityQuery>,
    sims: u64,
}

/// Roll, query or chart one expression and print the result.
///
/// # Errors
/// If the expression does not parse; the error has not been printed.
fn handle_expression(
    input: &str,
    options: HandleOptions,
    rng: &mut impl rand::Rng,
) -> Result<(), ParseError> {
    let HandleOptions { dist, query, sims } = options;
    let expr = parse_expr(input)?;

    if dist {
        let counts = compute_distribution(&expr, sims, rng);
        print!("{}", render_distribution(&expr, &counts, sims));
    } else if let Some(query) = query {
        let exact = exact_query_probability(&expr, query);
        let probability =
            exact.unwrap_or_else(|| estimate_query_probability(&expr, query, sims, rng));
        let (operator, bounds) = query_description(query);
        if exact.is_some() {
            println!(
                "P({expr} {operator} {}) = {:.4}% (exact)",
                format_bounds(&bounds),
                probability * 100.0
            );
        } else {
            let hits = (probability * sims as f64).round() as u64;
            println!(
                "P({expr} {operator} {}) = {:.2}% ({hits} / {sims} sims)",
                format_bounds(&bounds),
                probability * 100.0,
            );
        }
    } else {
        let (result, detail) = roll_verbose(&expr, rng);
        if expr.flat_bonus != 0 {
            println!("{expr} => {detail} ({:+}) = {result}", expr.flat_bonus);
        } else {
            println!("{expr} => {detail} = {result}");
        }
    }

    Ok(())
}

/// Print a parse error with the input underneath and a caret line under the
/// part the error refers to.
fn report_parse_error(input: &str, error: &ParseError) {
    eprintln!("Error: {error}");
    let span = error.span();
    let (Some(before), Some(inside)) = (input.get(..span.start), input.get(span.clone())) else {
        return;
    };
    let indent = before.chars().count();
    let width = inside.chars().count().max(1);
    eprintln!("  {input}");
    eprintln!("  {}{}", " ".repeat(indent), "^".repeat(width));
}

fn query_description(query: ProbabilityQuery) -> (&'static str, Vec<i64>) {
    match query {
        ProbabilityQuery::AtLeast(target) => (">=", vec![target]),
        ProbabilityQuery::AtMost(target) => ("<=", vec![target]),
        ProbabilityQuery::Equal(target) => ("==", vec![target]),
        ProbabilityQuery::InclusiveRange(min, max) => ("in", vec![min, max]),
    }
}

fn format_bounds(bounds: &[i64]) -> String {
    match bounds {
        [value] => value.to_string(),
        [min, max] => format!("{min}..{max}"),
        _ => String::new(),
    }
}

// ── REPL ──────────────────────────────────────────────────────────────────────

fn run_repl(rng: &mut impl rand::Rng) {
    println!("Roll REPL — type a dice expression or 'quit' to exit.");
    let stdin = std::io::stdin();
    loop {
        print!("> ");
        std::io::stdout().flush().ok();
        let mut line = String::new();
        if stdin.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line == "quit" || line == "exit" {
            break;
        }
        let options = HandleOptions {
            dist: false,
            query: None,
            sims: sims_from_env(),
        };
        if let Err(e) = handle_expression(line, options, rng) {
            report_parse_error(line, &e);
        }
    }
}

// ── 3D dice ───────────────────────────────────────────────────────────────────

fn run_gui(input: &str) {
    let initial = (!input.is_empty()).then(|| input.to_string());
    if let Err(e) = gui::run(initial) {
        eprintln!("3D dice error: {e}");
        std::process::exit(1);
    }
}

// ── main ──────────────────────────────────────────────────────────────────────

fn sims_from_env() -> u64 {
    std::env::var("SIMS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_000_000)
}

fn main() {
    let cli = Cli::parse();
    let mut rng = rand::rng();
    let sims = sims_from_env();
    let query = cli
        .prob_ge
        .map(ProbabilityQuery::AtLeast)
        .or_else(|| cli.prob_eq.map(ProbabilityQuery::Equal))
        .or_else(|| cli.prob_le.map(ProbabilityQuery::AtMost))
        .or_else(|| {
            cli.prob_range
                .map(|(min, max)| ProbabilityQuery::InclusiveRange(min, max))
        });

    // -- REPL mode --

    if cli.repl {
        run_repl(&mut rng);
        return;
    }

    let input = cli.expression.join(" ");

    // -- TUI mode --

    if cli.tui {
        let expr = if input.is_empty() {
            None
        } else {
            Some(input.as_str())
        };
        if let Err(e) = tui::run(expr) {
            eprintln!("TUI error: {e}");
            std::process::exit(1);
        }
        return;
    }

    // -- 3D dice window --

    if cli.gui {
        run_gui(&input);
        return;
    }

    if input.is_empty() {
        eprintln!("Provide a dice expression. Use --help for usage.");
        std::process::exit(1);
    }

    let options = HandleOptions {
        dist: cli.dist,
        query,
        sims,
    };
    if let Err(e) = handle_expression(&input, options, &mut rng) {
        report_parse_error(&input, &e);
        std::process::exit(1);
    }
}
