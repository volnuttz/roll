//! Benchmarks for the dice throw behind `--gui` and `--tui`, which is
//! simulated in full before the animation starts.
//!
//! `cargo bench --bench physics`; reports are in `target/criterion/`.
//!
//! The physics lives in the `roll` executable, not its library, so its two
//! source files are compiled in here directly.

// Their test modules lose their `#[test]` functions here, which leaves the
// tests' imports unused; most of the geometry goes unused too.
#[expect(dead_code, unused_imports)]
#[path = "../src/shared/sim/geometry.rs"]
mod geometry;
#[expect(dead_code, unused_imports)]
#[path = "../src/shared/sim/physics.rs"]
mod physics;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use geometry::DieModel;
use rand::SeedableRng;
use rand::rngs::SmallRng;
use rapier3d::glamx::Vec2;

/// The window's default 700×450 felt: `render::floor_half_extent()` for that
/// aspect ratio (`HALF_Y` is 6.0), times the 0.94 margin the app applies.
const HALF_EXTENT: Vec2 = Vec2::new(6.0 * 700.0 / 450.0 * 0.94, 6.0 * 0.94);

fn models(sides: &[u32]) -> Vec<DieModel> {
    sides
        .iter()
        .map(|&s| DieModel::new(s).expect("drawable die"))
        .collect()
}

fn throws(c: &mut Criterion) {
    let mut group = c.benchmark_group("physics::throw");
    group.sample_size(20);
    let cases: [(&str, Vec<u32>); 4] = [
        ("1 d20", vec![20]),
        ("adv d20", vec![20, 20]),
        ("one of each", vec![4, 6, 8, 10, 12, 20]),
        ("30 d6 (the most thrown)", vec![6; 30]),
    ];
    for (name, sides) in cases {
        let dice = models(&sides);
        let refs: Vec<&DieModel> = dice.iter().collect();
        #[expect(clippy::cast_precision_loss, reason = "at most 30 dice")]
        let scale = 0.8 * (8.0 / refs.len().max(8) as f32).powf(0.35);
        let mut seed = 0;
        group.bench_function(name, |b| {
            b.iter_batched(
                || {
                    seed += 1;
                    SmallRng::seed_from_u64(seed)
                },
                |mut rng| physics::throw(&refs, scale, HALF_EXTENT, &mut rng),
                BatchSize::SmallInput,
            );
        });
    }
    group.finish();
}

criterion_group!(benches, throws);
criterion_main!(benches);
