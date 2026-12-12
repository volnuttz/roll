//! Benchmarks for the library's hot paths: parsing, rolling, exact
//! probability and simulated distributions.
//!
//! `cargo bench -p roll-core`; reports are in `target/criterion/`.

use criterion::{Criterion, criterion_group, criterion_main};
use rand::SeedableRng;
use rand::rngs::SmallRng;
use roll_core::{DiceExpr, ProbabilityQuery, parse_expr};
use std::hint::black_box;

fn expr(input: &str) -> DiceExpr {
    parse_expr(input).expect("benchmark expressions parse")
}

fn parsing(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse");
    for input in ["d20", "adv d20+5", "4d6kh3", "2d10 + 1d8 + 3d6kl2 - 4"] {
        group.bench_function(input, |b| b.iter(|| parse_expr(black_box(input))));
    }
    group.finish();
}

fn rolling(c: &mut Criterion) {
    let mut group = c.benchmark_group("roll_detailed");
    for input in ["d20", "adv d20+5", "4d6kh3", "100d6"] {
        let e = expr(input);
        let mut rng = SmallRng::seed_from_u64(1);
        group.bench_function(input, |b| b.iter(|| black_box(&e).roll(&mut rng)));
    }
    group.finish();
}

fn exact(c: &mut Criterion) {
    let mut group = c.benchmark_group("exact_probability");
    for (input, target) in [("2d6", 7), ("10d10", 55), ("20d20+5", 200)] {
        let e = expr(input);
        let query = ProbabilityQuery::AtLeast(target);
        group.bench_function(input, |b| {
            b.iter(|| black_box(&e).exact_probability(black_box(query)));
        });
    }
    group.finish();
}

fn simulated(c: &mut Criterion) {
    const SIMS: u64 = 10_000;
    let mut group = c.benchmark_group("10k simulations");
    for input in ["adv d20+5", "4d6kh3"] {
        let e = expr(input);
        let mut rng = SmallRng::seed_from_u64(2);
        let query = ProbabilityQuery::AtLeast(15);
        group.bench_function(format!("estimate {input}"), |b| {
            b.iter(|| e.estimate_probability(query, SIMS, &mut rng));
        });
        group.bench_function(format!("distribution {input}"), |b| {
            b.iter(|| e.distribution(SIMS, &mut rng));
        });
    }
    group.finish();
}

criterion_group!(benches, parsing, rolling, exact, simulated);
criterion_main!(benches);
