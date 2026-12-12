//! Using `roll` as a library: parse, roll with a seeded generator, inspect
//! every die and compute probabilities.
//!
//! Run with `cargo run --example library --no-default-features`.

use rand::SeedableRng;
use rand::rngs::StdRng;
use roll::{DiceExpr, ProbabilityQuery, exact_query_probability, roll_detailed, roll_stats};

fn main() -> Result<(), roll::ParseError> {
    // One call: parse and roll with the thread-local generator.
    println!("4d6kh3 => {}", roll::roll("4d6kh3")?.total);

    // Parse once and reuse the expression.
    let expr: DiceExpr = "adv d20+5".parse()?;

    // A seeded generator makes rolls reproducible, e.g. for replays or tests.
    let mut rng = StdRng::seed_from_u64(7);
    let roll = roll_detailed(&expr, &mut rng);
    for (i, attempt) in roll.attempts.iter().enumerate() {
        let dice: Vec<u32> = attempt.dice.iter().map(|d| d.value).collect();
        let mark = if i == roll.chosen { "kept" } else { "dropped" };
        println!("attempt {i}: {dice:?} = {} ({mark})", attempt.total);
    }
    println!("{expr} => {}", roll.total);

    let stats = roll_stats(&"2d6+3".parse()?);
    println!(
        "2d6+3: min {}, max {}, mean {}",
        stats.min, stats.max, stats.mean
    );

    let hit = exact_query_probability(&"d20+5".parse()?, ProbabilityQuery::AtLeast(15));
    if let Some(p) = hit {
        println!("P(d20+5 >= 15) = {:.1}%", p * 100.0);
    }
    Ok(())
}
