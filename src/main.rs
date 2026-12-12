use clap::Parser;
use roll::{
    DetailedRoll, DiceExpr, ProbabilityQuery, compute_distribution, dice3d,
    estimate_query_probability, exact_query_probability, parse_expr, render_distribution,
    roll_detailed, roll_stats, roll_verbose, tui,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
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

    /// Print theoretical min, max, and mean for the expression
    #[arg(long)]
    stats: bool,

    /// Emit machine-readable JSON
    #[arg(long)]
    json: bool,

    /// Enter interactive REPL mode (type expressions, 'quit' to exit)
    #[arg(long)]
    repl: bool,

    /// Launch interactive TUI mode
    #[arg(long, short = 't')]
    tui: bool,

    /// Open a window and roll animated 3D dice
    #[arg(
        long = "3d",
        conflicts_with_all = [
            "dist", "prob_ge", "prob_eq", "prob_le", "prob_range",
            "stats", "json", "repl", "tui",
        ]
    )]
    three_d: bool,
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
    show_stats: bool,
    json_output: bool,
}

/// Roll, query or chart one expression and print the result.
///
/// # Errors
/// If the expression does not parse; the message has not been printed.
fn handle_expression(
    input: &str,
    options: HandleOptions,
    rng: &mut impl rand::Rng,
) -> Result<(), String> {
    let HandleOptions {
        dist,
        query,
        sims,
        show_stats,
        json_output,
    } = options;
    let expr = parse_expr(input).map_err(|e| e.to_string())?;

    if json_output {
        let mut doc = if dist {
            distribution_json(&expr, &compute_distribution(&expr, sims, rng), sims)
        } else if let Some(query) = query {
            probability_json(&expr, query, sims, rng)
        } else {
            roll_json(&expr, &roll_detailed(&expr, rng))
        };
        if show_stats {
            doc["stats"] = json!(roll_stats(&expr));
        }
        println!("{doc}");
        return Ok(());
    }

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

    if show_stats {
        let s = roll_stats(&expr);
        println!("  [min={}, max={}, mean={:.2}]", s.min, s.max, s.mean);
    }
    Ok(())
}

// ── JSON documents ────────────────────────────────────────────────────────────

/// A roll with every die, dropped ones included, and both advantage attempts.
fn roll_json(expr: &DiceExpr, roll: &DetailedRoll) -> Value {
    json!({
        "mode": "roll",
        "expression": expr.to_string(),
        "total": roll.total,
        "flat_bonus": expr.flat_bonus,
        "attempts": roll.attempts,
        "chosen": roll.chosen,
    })
}

/// A simulated distribution as `{total, count, probability}` rows in total order.
fn distribution_json(expr: &DiceExpr, counts: &BTreeMap<i64, u64>, sims: u64) -> Value {
    let rows: Vec<Value> = counts
        .iter()
        .map(|(&total, &count)| {
            json!({
                "total": total,
                "count": count,
                "probability": count as f64 / sims as f64,
            })
        })
        .collect();
    json!({
        "mode": "distribution",
        "expression": expr.to_string(),
        "simulations": sims,
        "distribution": rows,
    })
}

/// A probability query; `simulations` appears only when the value is estimated.
fn probability_json(
    expr: &DiceExpr,
    query: ProbabilityQuery,
    sims: u64,
    rng: &mut impl rand::Rng,
) -> Value {
    let exact = exact_query_probability(expr, query);
    let probability = exact.unwrap_or_else(|| estimate_query_probability(expr, query, sims, rng));
    let query = match query {
        ProbabilityQuery::AtLeast(value) => json!({ "operator": ">=", "value": value }),
        ProbabilityQuery::AtMost(value) => json!({ "operator": "<=", "value": value }),
        ProbabilityQuery::Equal(value) => json!({ "operator": "==", "value": value }),
        ProbabilityQuery::InclusiveRange(min, max) => {
            json!({ "operator": "in", "min": min, "max": max })
        }
    };
    let mut doc = json!({
        "mode": "probability",
        "expression": expr.to_string(),
        "query": query,
        "probability": probability,
        "exact": exact.is_some(),
    });
    if exact.is_none() {
        doc["simulations"] = json!(sims);
    }
    doc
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
            show_stats: false,
            json_output: false,
        };
        if let Err(e) = handle_expression(line, options, rng) {
            eprintln!("Error: {e}");
        }
    }
}

// ── 3D dice ───────────────────────────────────────────────────────────────────

fn run_3d(input: &str) {
    let initial = (!input.is_empty()).then(|| input.to_string());
    if let Err(e) = dice3d::run(initial) {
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

    if cli.three_d {
        run_3d(&input);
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
        show_stats: cli.stats,
        json_output: cli.json,
    };
    if let Err(e) = handle_expression(&input, options, &mut rng) {
        if cli.json {
            println!("{}", json!({ "error": e }));
        } else {
            eprintln!("Error: {e}");
        }
        std::process::exit(1);
    }
}
