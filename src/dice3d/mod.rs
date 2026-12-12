//! Native window with animated 3D dice (`roll --3d`).
//!
//! Built on eframe/egui with a wgpu renderer for the dice and rapier3d for the
//! tumble. Everything is pure Rust: windowing and GPU libraries are loaded at
//! run time, so no system packages are needed to build `roll`, and plain rolls
//! keep working on machines without a display.
//!
//! Rust stays the source of truth: every expression is parsed and rolled with
//! `roll_detailed()` and printed to the terminal. The physics only decides how
//! the dice tumble; the labels are then arranged so the faces that land on top
//! show the rolled values.

mod app;
pub(crate) mod geometry;
pub(crate) mod physics;
pub(crate) mod pool;
mod render;

use crate::{DetailedRoll, parse_expr, roll_detailed, roll_stats};
use eframe::egui;
use std::collections::HashMap;

/// The application icon, drawn by `packaging/make-icons.py`.
const ICON_PNG: &[u8] = include_bytes!("../../packaging/roll-dice.png");

/// More dice than this make the tray unreadable.
const MAX_THROWN_DICE: usize = 30;

/// Open the dice window. `initial` is rolled as soon as the window is ready.
/// `presets` maps lower-case preset names to expressions.
pub fn run(initial: Option<String>, presets: HashMap<String, String>) -> Result<(), String> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("roll — 3D dice")
        .with_app_id("roll-dice");
    // The window and taskbar icon; packaged apps also carry it in their
    // bundle, executable or desktop entry.
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport: viewport
            .with_inner_size([960.0, 640.0])
            .with_min_inner_size([560.0, 480.0]),
        depth_buffer: 24,
        multisampling: u16::try_from(render::MSAA_SAMPLES).unwrap_or(1),
        ..Default::default()
    };
    eframe::run_native(
        "roll",
        options,
        Box::new(move |cc| {
            let app = app::DiceApp::new(cc, initial, presets)?;
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string())
}

/// A die that will be thrown in the tray.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thrown {
    pub sides: u32,
    pub value: u32,
    /// False for dice dropped by a keep rule or in the losing attempt.
    pub counts: bool,
}

/// One rolled expression, ready to show.
#[derive(Debug, Clone)]
pub struct Rolled {
    pub input: String,
    pub expression: String,
    pub flat_bonus: i64,
    pub roll: DetailedRoll,
    pub thrown: Vec<Thrown>,
    pub capped: bool,
    pub hidden_sides: Vec<u32>,
    /// Lowest and highest possible totals, for the tumbling number.
    pub range: (i64, i64),
}

/// Tray colours offered by the theme panels.
pub(crate) const TRAYS: [(&str, [u8; 3]); 6] = [
    ("Crimson", [0x9c, 0x1d, 0x22]),
    ("Forest", [0x1f, 0x5a, 0x3a]),
    ("Navy", [0x1d, 0x35, 0x63]),
    ("Plum", [0x4f, 0x24, 0x59]),
    ("Charcoal", [0x2b, 0x2b, 0x2e]),
    ("Sand", [0xa8, 0x87, 0x5e]),
];

/// Dice colours offered by the theme panels.
pub(crate) const DICE: [(&str, [u8; 3]); 7] = [
    ("Ivory", [0xef, 0xe6, 0xd8]),
    ("Onyx", [0x1d, 0x1d, 0x20]),
    ("Ruby", [0xb3, 0x17, 0x2b]),
    ("Sapphire", [0x1f, 0x4f, 0xb5]),
    ("Emerald", [0x17, 0x80, 0x4a]),
    ("Gold", [0xd9, 0xa5, 0x20]),
    ("Amethyst", [0x6b, 0x3f, 0xa0]),
];

/// Black or white, whichever reads better on `c`.
pub(crate) fn ink_for(c: [u8; 3]) -> [u8; 3] {
    let lin = |v: u8| {
        let x = f32::from(v) / 255.0;
        if x <= 0.039_28 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
    if luminance > 0.35 {
        [0, 0, 0]
    } else {
        [255, 255, 255]
    }
}

/// Resolve presets, parse, roll, and print the result to the terminal.
pub fn roll_input(
    input: &str,
    presets: &HashMap<String, String>,
    rng: &mut impl rand::Rng,
) -> Result<Rolled, String> {
    let rolled = roll_quiet(input, presets, rng)?;
    println!("{}", summary(&rolled));
    Ok(rolled)
}

/// One-line terminal summary such as `2d6+1 => [4, 2] (+1) = 7`.
pub(crate) fn summary(rolled: &Rolled) -> String {
    format!(
        "{} => {} = {}",
        rolled.expression,
        breakdown(&rolled.roll, rolled.flat_bonus),
        rolled.roll.total
    )
}

/// Like [`roll_input`], without printing: for the full-screen TUI.
pub(crate) fn roll_quiet(
    input: &str,
    presets: &HashMap<String, String>,
    rng: &mut impl rand::Rng,
) -> Result<Rolled, String> {
    let input = input.trim();
    let resolved = presets
        .get(&input.to_lowercase())
        .map_or(input, String::as_str);
    let expr = parse_expr(resolved).map_err(|e| e.to_string())?;
    let roll = roll_detailed(&expr, rng);
    let (thrown, capped, hidden_sides) = thrown_dice(&roll);
    let stats = roll_stats(&expr);
    Ok(Rolled {
        input: input.to_string(),
        expression: expr.to_string(),
        flat_bonus: expr.flat_bonus,
        roll,
        thrown,
        capped,
        hidden_sides,
        range: (stats.min, stats.max),
    })
}

/// Terminal breakdown such as `[6, 4, 3, (1)] + [2]`, dropped dice in parentheses.
fn breakdown(roll: &DetailedRoll, flat_bonus: i64) -> String {
    let attempts: Vec<String> = roll
        .attempts
        .iter()
        .map(|attempt| {
            let mut groups: Vec<Vec<String>> = Vec::new();
            for die in &attempt.dice {
                if groups.len() <= die.group {
                    groups.resize(die.group + 1, Vec::new());
                }
                let value = if die.kept {
                    die.value.to_string()
                } else {
                    format!("({})", die.value)
                };
                groups[die.group].push(value);
            }
            groups
                .iter()
                .map(|g| format!("[{}]", g.join(", ")))
                .collect::<Vec<_>>()
                .join(" + ")
        })
        .collect();
    let mut out = attempts.join(" vs ");
    if flat_bonus != 0 {
        out.push_str(&format!(" ({flat_bonus:+})"));
    }
    out
}

/// Pick the dice to throw: every drawable die across all attempts, up to
/// [`MAX_THROWN_DICE`]. Returns the dice, whether the cap was hit, and the
/// sizes that cannot be drawn.
fn thrown_dice(roll: &DetailedRoll) -> (Vec<Thrown>, bool, Vec<u32>) {
    let mut thrown = Vec::new();
    let mut hidden: Vec<u32> = Vec::new();
    let mut capped = false;
    let several = roll.attempts.len() > 1;
    for (index, attempt) in roll.attempts.iter().enumerate() {
        for die in &attempt.dice {
            if !geometry::DRAWABLE_SIDES.contains(&die.sides) {
                if !hidden.contains(&die.sides) {
                    hidden.push(die.sides);
                }
                continue;
            }
            if thrown.len() == MAX_THROWN_DICE {
                capped = true;
                continue;
            }
            thrown.push(Thrown {
                sides: die.sides,
                value: die.value,
                counts: die.kept && (!several || index == roll.chosen),
            });
        }
    }
    (thrown, capped, hidden)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn thrown_dice_skip_undrawable_sizes() {
        let expr = parse_expr("1d6+1d20+1d6+1d7").unwrap();
        let roll = roll_detailed(&expr, &mut StdRng::seed_from_u64(1));
        let (thrown, capped, hidden) = thrown_dice(&roll);
        assert_eq!(
            thrown.iter().map(|t| t.sides).collect::<Vec<_>>(),
            [6, 20, 6]
        );
        assert!(thrown.iter().all(|t| t.counts));
        assert_eq!((capped, hidden), (false, vec![7]));
    }

    #[test]
    fn thrown_dice_are_capped() {
        let expr = parse_expr("40d6").unwrap();
        let roll = roll_detailed(&expr, &mut StdRng::seed_from_u64(1));
        let (thrown, capped, _) = thrown_dice(&roll);
        assert_eq!((thrown.len(), capped), (MAX_THROWN_DICE, true));
    }

    #[test]
    fn losing_attempt_and_dropped_dice_do_not_count() {
        let expr = parse_expr("adv 4d6kh3").unwrap();
        let roll = roll_detailed(&expr, &mut StdRng::seed_from_u64(3));
        let (thrown, _, _) = thrown_dice(&roll);
        assert_eq!(thrown.len(), 8);
        // Only the three kept dice of the chosen attempt count.
        assert_eq!(thrown.iter().filter(|t| t.counts).count(), 3);
    }

    #[test]
    fn breakdown_marks_dropped_dice_and_attempts() {
        let expr = parse_expr("adv 4d6kh3+2").unwrap();
        let roll = roll_detailed(&expr, &mut StdRng::seed_from_u64(1));
        let text = breakdown(&roll, expr.flat_bonus);
        assert_eq!(text.matches(" vs ").count(), 1);
        assert_eq!(text.matches('(').count(), 3); // one dropped die per attempt + bonus
        assert!(text.ends_with("(+2)"));
    }

    #[test]
    fn icon_is_a_valid_png() {
        let icon = eframe::icon_data::from_png_bytes(ICON_PNG).unwrap();
        assert_eq!((icon.width, icon.height), (512, 512));
    }

    #[test]
    fn roll_input_resolves_presets_and_reports_errors() {
        let presets = HashMap::from([("fireball".to_string(), "8d6".to_string())]);
        let mut rng = StdRng::seed_from_u64(5);
        let rolled = roll_input("Fireball", &presets, &mut rng).unwrap();
        assert_eq!(rolled.expression, "8d6");
        assert_eq!(rolled.thrown.len(), 8);
        assert!(roll_input("2x9", &presets, &mut rng).is_err());
    }
}
