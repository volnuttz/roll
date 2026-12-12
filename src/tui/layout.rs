//! Screen layout, shared by drawing and mouse hit-testing.
//!
//! Mirrors the `--3d` window: expression bar and theme button on top, the tray
//! in the middle with the history on its right, and the result next to the
//! dice buttons at the bottom.

use ratatui::layout::{Position, Rect};

/// A dice button: label, die drawn as its icon, expression, and shortcut key.
pub struct Button {
    pub label: &'static str,
    pub sides: u32,
    pub expr: &'static str,
    pub key: char,
}

pub const BUTTONS: [Button; 8] = [
    Button {
        label: "d4",
        sides: 4,
        expr: "d4",
        key: '1',
    },
    Button {
        label: "d6",
        sides: 6,
        expr: "d6",
        key: '2',
    },
    Button {
        label: "d8",
        sides: 8,
        expr: "d8",
        key: '3',
    },
    Button {
        label: "d10",
        sides: 10,
        expr: "d10",
        key: '4',
    },
    Button {
        label: "d12",
        sides: 12,
        expr: "d12",
        key: '5',
    },
    Button {
        label: "d20",
        sides: 20,
        expr: "d20",
        key: '6',
    },
    Button {
        label: "Adv",
        sides: 20,
        expr: "adv d20",
        key: 'a',
    },
    Button {
        label: "Dis",
        sides: 20,
        expr: "dis d20",
        key: 'd',
    },
];

/// Smallest terminal the layout supports.
pub const MIN_WIDTH: u16 = 56;
pub const MIN_HEIGHT: u16 = 16;

const TOP: u16 = 3;
const BOTTOM: u16 = 5;
const HISTORY_WIDTH: u16 = 28;
const WIDE: u16 = 96;
const CHIP_WIDTH: u16 = 13;
const POPUP_WIDTH: u16 = 34;
const POPUP_HEIGHT: u16 = 12;
/// Each history entry takes a row plus a gap.
const ENTRY_PITCH: u16 = 2;

pub struct Areas {
    pub full: Rect,
    /// Expression box, border included.
    pub input: Rect,
    /// The editable text inside the expression box.
    pub input_text: Rect,
    pub roll_button: Rect,
    pub theme_chip: Rect,
    pub theme_popup: Rect,
    /// The tray including its wooden rim.
    pub tray: Rect,
    /// The felt the dice land on.
    pub felt: Rect,
    pub history: Option<Rect>,
    pub result: Rect,
    pub buttons: Vec<Rect>,
}

impl Areas {
    pub fn new(full: Rect) -> Self {
        let w = full.width;
        let h = full.height;
        let x0 = full.x;
        let y0 = full.y;

        let chip_w = CHIP_WIDTH.min(w.saturating_sub(2));
        let theme_chip = Rect::new(x0 + w.saturating_sub(1 + chip_w), y0, chip_w, TOP.min(h));
        let input_w = w.saturating_sub(4 + chip_w).clamp(1, 50);
        let input = Rect::new(x0 + 1, y0, input_w, TOP.min(h));
        let input_text = Rect::new(
            input.x + 7,
            input.y + 1,
            input.width.saturating_sub(7 + 7),
            1,
        );
        let roll_button = Rect::new(input.right().saturating_sub(6), input.y + 1, 4, 1);

        let popup_w = POPUP_WIDTH.min(w.saturating_sub(2));
        let theme_popup = Rect::new(
            theme_chip.right().saturating_sub(popup_w),
            theme_chip.bottom(),
            popup_w,
            POPUP_HEIGHT.min(h.saturating_sub(TOP)),
        );

        let bottom_y = y0 + h.saturating_sub(BOTTOM);
        let middle_h = h.saturating_sub(TOP + BOTTOM);
        let history = (w >= WIDE).then(|| {
            Rect::new(
                x0 + w - 1 - HISTORY_WIDTH,
                y0 + TOP,
                HISTORY_WIDTH,
                middle_h,
            )
        });
        let tray_right = history.map_or(x0 + w.saturating_sub(1), |r| r.x.saturating_sub(1));
        let tray = Rect::new(
            x0 + 1,
            y0 + TOP,
            tray_right.saturating_sub(x0 + 1),
            middle_h,
        );
        let felt = Rect::new(
            tray.x + 2,
            tray.y + 1,
            tray.width.saturating_sub(4),
            tray.height.saturating_sub(2),
        );

        // Buttons are right-aligned; they shrink before the result does.
        let n = u16::try_from(BUTTONS.len()).unwrap_or(8);
        let room = w.saturating_sub(2);
        let (button_w, gap) = if room >= 8 * n + (n - 1) + 26 {
            (8, 1)
        } else if room >= 7 * n + (n - 1) + 20 {
            (7, 1)
        } else {
            (6, 0)
        };
        let buttons_w = button_w * n + gap * (n - 1);
        let buttons_x = (x0 + w).saturating_sub(1 + buttons_w);
        let buttons = (0..n)
            .map(|i| {
                Rect::new(
                    buttons_x + i * (button_w + gap),
                    bottom_y,
                    button_w,
                    BOTTOM.min(h),
                )
            })
            .collect();
        let result = Rect::new(
            x0 + 1,
            bottom_y,
            buttons_x.saturating_sub(x0 + 2),
            BOTTOM.min(h),
        );

        Self {
            full,
            input,
            input_text,
            roll_button,
            theme_chip,
            theme_popup,
            tray,
            felt,
            history,
            result,
            buttons,
        }
    }

    pub fn too_small(&self) -> bool {
        self.full.width < MIN_WIDTH || self.full.height < MIN_HEIGHT
    }

    /// The row of history entry `index`, if it fits.
    pub fn history_entry(&self, index: usize) -> Option<Rect> {
        let panel = self.history?;
        let offset = u16::try_from(index).ok()?.checked_mul(ENTRY_PITCH)? + 2;
        (offset < panel.height).then(|| Rect::new(panel.x, panel.y + offset, panel.width, 1))
    }

    /// How many history entries fit in the panel.
    pub fn history_capacity(&self) -> usize {
        self.history
            .map_or(0, |p| usize::from(p.height.saturating_sub(1) / ENTRY_PITCH))
    }

    pub fn theme_targets(&self) -> ThemeTargets {
        let p = self.theme_popup;
        let x = p.x + 2;
        let swatches = |y: u16, count: usize| -> Vec<Rect> {
            (0..count)
                .map(|i| Rect::new(x + u16::try_from(i).unwrap_or(0) * 4, y, 3, 1))
                .collect()
        };
        ThemeTargets {
            dark: Rect::new(x, p.y + 2, 10, 1),
            light: Rect::new(x + 12, p.y + 2, 11, 1),
            trays: swatches(p.y + 5, crate::dice3d::TRAYS.len()),
            dice: swatches(p.y + 8, crate::dice3d::DICE.len()),
            reset: Rect::new(x, p.y + 10, 17, 1),
        }
    }
}

/// Clickable parts of the theme panel.
pub struct ThemeTargets {
    pub dark: Rect,
    pub light: Rect,
    pub trays: Vec<Rect>,
    pub dice: Vec<Rect>,
    pub reset: Rect,
}

pub fn hit(rect: Rect, column: u16, row: u16) -> bool {
    rect.contains(Position::new(column, row))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_layout_has_history_and_everything_fits() {
        let full = Rect::new(0, 0, 120, 36);
        let a = Areas::new(full);
        assert!(!a.too_small());
        let history = a.history.unwrap();
        assert!(a.tray.right() < history.x);
        assert!(a.felt.width > 60 && a.felt.height > 20);
        assert!(a.input.right() <= a.theme_chip.x);
        assert!(a.result.right() < a.buttons[0].x);
        assert!(a.buttons.iter().all(|b| b.right() <= full.right()));
        assert!(a.history_entry(0).is_some());
        assert!(a.history_capacity() >= 10);
    }

    #[test]
    fn narrow_layout_drops_history_and_shrinks_buttons() {
        let a = Areas::new(Rect::new(0, 0, 70, 20));
        assert!(a.history.is_none());
        assert_eq!(a.history_capacity(), 0);
        assert_eq!(a.buttons[0].width, 6);
        assert!(a.buttons.last().unwrap().right() <= 70);
        assert!(Areas::new(Rect::new(0, 0, 40, 10)).too_small());
    }
}
