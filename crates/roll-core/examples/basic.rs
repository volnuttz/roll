//! Parse, roll with a seeded generator, inspect every die and compute
//! probabilities.
//!
//! Run with `cargo run -p roll-core --example basic`.

use rand::SeedableRng;
use rand::rngs::StdRng;
use roll_core::{DiceExpr, ProbabilityQuery};

fn main() {
    // One call: parse and roll with the thread-local generator.
    match roll_core::roll("4d6kh3") {
        Ok(roll) => println!("4d6kh3 => {}", roll.total),
        Err(e) => eprintln!("{e}"),
    }

    // Errors carry the byte range they refer to.
    let input = "2d6+3x";
    if let Err(e) = input.parse::<DiceExpr>() {
        let span = e.span();
        println!("{input}: {e} (bytes {span:?}: '{}')", &input[span.clone()]);
    }

    // Parse once and reuse the expression.
    let expr: DiceExpr = "adv d20+5".parse().expect("valid expression");

    // A seeded generator makes rolls reproducible, e.g. for replays or tests.
    let mut rng = StdRng::seed_from_u64(7);
    let roll = expr.roll(&mut rng);
    for (i, attempt) in roll.attempts.iter().enumerate() {
        let dice: Vec<u32> = attempt.dice.iter().map(|d| d.value).collect();
        let mark = if i == roll.chosen { "kept" } else { "dropped" };
        println!("attempt {i}: {dice:?} = {} ({mark})", attempt.total);
    }
    println!("{expr} => {}", roll.total);

    let stats = expr.stats();
    println!(
        "{expr}: min {}, max {}, mean {}",
        stats.min, stats.max, stats.mean
    );

    // Exact when the expression allows it, otherwise simulated.
    let query = ProbabilityQuery::AtLeast(15);
    let p = expr
        .exact_probability(query)
        .unwrap_or_else(|| expr.estimate_probability(query, 100_000, &mut rng));
    println!("P({expr} >= 15) ~ {:.1}%", p * 100.0);
}
