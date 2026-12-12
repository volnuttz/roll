//! Building a roll one die at a time, shared by the window and the TUI.
//!
//! The pool lives in the expression box as plain text: each function takes the
//! current text and returns the new one, so typing and clicking stay in step.
//! Text that does not parse as dice (such as a preset name) is replaced.

use crate::{DiceExpr, DiceGroup, Keep, Modifier, parse_expr};

/// Most dice of one size a pool will hold.
const MAX_COUNT: u32 = 99;

fn parse(text: &str) -> DiceExpr {
    parse_expr(text).unwrap_or(DiceExpr {
        modifier: Modifier::None,
        groups: Vec::new(),
        flat_bonus: 0,
    })
}

/// Like the expression's `Display`, but writes a single die as `d20`.
fn format(expr: &DiceExpr) -> String {
    if expr.groups.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    match expr.modifier {
        Modifier::Advantage => out.push_str("adv "),
        Modifier::Disadvantage => out.push_str("dis "),
        Modifier::None => {}
    }
    for (i, g) in expr.groups.iter().enumerate() {
        if i > 0 {
            out.push('+');
        }
        if g.count != 1 || g.keep != Keep::All {
            out.push_str(&g.count.to_string());
        }
        out.push_str(&format!("d{}", g.sides));
        match g.keep {
            Keep::All => {}
            Keep::Highest(n) => out.push_str(&format!("kh{n}")),
            Keep::Lowest(n) => out.push_str(&format!("kl{n}")),
        }
    }
    if expr.flat_bonus != 0 {
        out.push_str(&format!("{:+}", expr.flat_bonus));
    }
    out
}

fn push_die(expr: &mut DiceExpr, sides: u32, count: u32) {
    if let Some(g) = expr
        .groups
        .iter_mut()
        .find(|g| g.sides == sides && g.keep == Keep::All)
    {
        g.count = (g.count + count).min(MAX_COUNT);
    } else {
        expr.groups.push(DiceGroup {
            count: count.min(MAX_COUNT),
            sides,
            keep: Keep::All,
        });
    }
}

/// `text` with `count` more dice of `sides`.
pub(crate) fn add_die(text: &str, sides: u32, count: u32) -> String {
    let mut expr = parse(text);
    push_die(&mut expr, sides, count);
    format(&expr)
}

/// `text` with one die fewer, taken from the last group.
pub(crate) fn remove_die(text: &str) -> String {
    let mut expr = parse(text);
    if let Some(g) = expr.groups.last_mut() {
        g.count -= 1;
        if let Keep::Highest(n) | Keep::Lowest(n) = &mut g.keep {
            *n = (*n).min(g.count);
        }
        if g.count == 0 {
            expr.groups.pop();
        }
    }
    format(&expr)
}

/// Toggle advantage or disadvantage; an empty pool gets a d20.
pub(crate) fn toggle_modifier(text: &str, modifier: Modifier) -> String {
    let mut expr = parse(text);
    if expr.groups.is_empty() {
        push_die(&mut expr, 20, 1);
    }
    expr.modifier = if expr.modifier == modifier {
        Modifier::None
    } else {
        modifier
    };
    format(&expr)
}

/// Raise or lower the flat bonus; an empty pool gets a d20.
pub(crate) fn add_bonus(text: &str, delta: i64) -> String {
    let mut expr = parse(text);
    if expr.groups.is_empty() {
        push_die(&mut expr, 20, 1);
    }
    expr.flat_bonus = (expr.flat_bonus + delta).clamp(-999, 999);
    format(&expr)
}

/// Whether `text` uses a die of `sides` (to highlight its button).
pub(crate) fn has_die(text: &str, sides: u32) -> bool {
    parse(text).groups.iter().any(|g| g.sides == sides)
}

/// The modifier in `text`.
pub(crate) fn modifier(text: &str) -> Modifier {
    parse(text).modifier
}

/// The number shown while the dice tumble: it jumps around `min..=max`,
/// slower as the throw ends, and lands on `total` at the last frame.
pub(crate) fn tumbling_total(
    (min, max): (i64, i64),
    total: i64,
    frame: usize,
    frames: usize,
) -> i64 {
    if frame + 1 >= frames || max <= min {
        return total;
    }
    #[allow(clippy::cast_precision_loss)]
    let progress = frame as f32 / frames as f32;
    // Change every 2 frames at first, every ~12 near the end.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let step = 2 + (progress * progress * 10.0) as usize;
    let tick = (frame / step) as u64 ^ ((step as u64) << 32);
    let mut z = tick.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    let span = u64::try_from(max - min).unwrap_or(0) + 1;
    min + i64::try_from(z % span).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dice_merge_by_size_in_order_added() {
        let mut text = String::new();
        for sides in [6, 6, 20, 6] {
            text = add_die(&text, sides, 1);
        }
        assert_eq!(text, "3d6+d20");
        assert_eq!(add_die("attack", 8, 2), "2d8");
        assert_eq!(add_die("4d6kh3", 6, 1), "4d6kh3+d6");
        assert!(has_die(&text, 20) && !has_die(&text, 4));
    }

    #[test]
    fn removing_dice_empties_the_pool() {
        assert_eq!(remove_die("3d6+d20"), "3d6");
        assert_eq!(remove_die("2d6+1"), "d6+1");
        assert_eq!(remove_die("d6+1"), "");
        assert_eq!(remove_die("4d6kh3"), "3d6kh3");
        assert_eq!(remove_die(""), "");
    }

    #[test]
    fn modifiers_and_bonus_start_from_a_d20() {
        assert_eq!(toggle_modifier("", Modifier::Advantage), "adv d20");
        assert_eq!(toggle_modifier("adv d20", Modifier::Advantage), "d20");
        assert_eq!(
            toggle_modifier("adv d20", Modifier::Disadvantage),
            "dis d20"
        );
        assert_eq!(modifier("dis d20"), Modifier::Disadvantage);
        assert_eq!(add_bonus("", 1), "d20+1");
        assert_eq!(add_bonus("2d6+1", -3), "2d6-2");
        assert_eq!(add_bonus("2d6+1", -1), "2d6");
        for text in ["3d6+d20", "adv d20+5", "2d6-2", "4d6kh3"] {
            assert!(parse_expr(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn tumbling_total_stays_in_range_and_lands() {
        for frame in 0..100 {
            let v = tumbling_total((3, 18), 11, frame, 100);
            assert!((3..=18).contains(&v));
        }
        assert_eq!(tumbling_total((3, 18), 11, 99, 100), 11);
        assert_eq!(tumbling_total((5, 5), 5, 0, 100), 5);
    }
}
