//! One expression from the command line: a roll, a probability or a
//! distribution, printed to stdout.

use roll::{
    ParseError, ProbabilityQuery, compute_distribution, estimate_query_probability,
    exact_query_probability, parse_expr, render_distribution, roll_verbose,
};

pub(crate) struct HandleOptions {
    pub(crate) dist: bool,
    pub(crate) query: Option<ProbabilityQuery>,
    pub(crate) sims: u64,
}

/// Roll, query or chart one expression and print the result.
///
/// # Errors
/// If the expression does not parse; the error has not been printed.
pub(crate) fn handle_expression(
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
pub(crate) fn report_parse_error(input: &str, error: &ParseError) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_describe_their_bounds() {
        let (operator, bounds) = query_description(ProbabilityQuery::InclusiveRange(2, 5));
        assert_eq!((operator, format_bounds(&bounds).as_str()), ("in", "2..5"));
        let (operator, bounds) = query_description(ProbabilityQuery::AtLeast(15));
        assert_eq!((operator, format_bounds(&bounds).as_str()), (">=", "15"));
    }
}
