//! Screen layout, shared by drawing and mouse hit-testing.
//!
//! Mirrors the `--gui` window: a borderless prompt with a few small controls on
//! top, the tray filling the middle, the result centred below it, and one row
//! of dice buttons at the bottom. The history opens over the tray.

use ratatui::layout::{Position, Rect};

/// A dice button: label, die size, and shortcut key.
pub struct Button {
    pub label: &'static str,
    pub sides: u32,
    pub key: char,
}

pub const BUTTONS: [Button; 8] = [
    Button {
        label: "d4",
        sides: 4,
        key: '1',
    },
    Button {
        label: "d6",
        sides: 6,
        key: '2',
    },
    Button {
        label: "d8",
        sides: 8,
        key: '3',
    },
    Button {
        label: "d10",
        sides: 10,
        key: '4',
    },
    Button {
        label: "d12",
        sides: 12,
        key: '5',
    },
    Button {
        label: "d20",
        sides: 20,
        key: '6',
    },
    Button {
        label: "adv",
        sides: 20,
        key: 'a',
    },
    Button {
        label: "dis",
        sides: 20,
        key: 'd',
    },
];

/// Smallest terminal the layout supports.
pub const MIN_WIDTH: u16 = 44;
pub const MIN_HEIGHT: u16 = 12;

/// Rows under the tray: three for the result and one for the buttons.
const RESULT_ROWS: u16 = 3;
const HISTORY_WIDTH: u16 = 32;
/// Width of the `↵ roll` hint at the end of the prompt.
const ROLL_HINT: u16 = 6;

pub struct Areas {
    pub full: Rect,
    /// The prompt row, left of the controls.
    pub prompt: Rect,
    /// The editable text after the `›`.
    pub prompt_text: Rect,
    /// `↵ roll`, shown while a pool is waiting to be thrown.
    pub roll_hint: Rect,
    pub history_toggle: Rect,
    pub tray_dot: Rect,
    pub dice_dot: Rect,
    pub mode_toggle: Rect,
    /// The tray including its wooden rim.
    pub tray: Rect,
    /// The felt the dice land on.
    pub felt: Rect,
    pub result: Rect,
    pub buttons: Vec<Rect>,
    /// Buttons show their shortcut key in front of the label.
    pub show_keys: bool,
    /// Column of the `·` between the dice and adv/dis.
    pub separator: Option<u16>,
}

impl Areas {
    pub fn new(full: Rect) -> Self {
        let w = full.width;
        let h = full.height;
        let x0 = full.x;
        let y0 = full.y;
        let right = x0 + w;

        // Controls, right to left: ◐  ● ●  ≡
        let at = |from_right: u16| Rect::new(right.saturating_sub(from_right), y0, 1, 1);
        let mode_toggle = at(2);
        let dice_dot = at(5);
        let tray_dot = at(7);
        let history_toggle = at(10);

        let prompt = Rect::new(
            x0 + 1,
            y0,
            history_toggle.x.saturating_sub(x0 + 3),
            1.min(h),
        );
        let roll_hint = Rect::new(
            prompt.right().saturating_sub(ROLL_HINT),
            y0,
            ROLL_HINT.min(prompt.width),
            1.min(h),
        );
        let prompt_text = Rect::new(
            prompt.x + 2,
            y0,
            prompt.width.saturating_sub(2 + ROLL_HINT + 1),
            1.min(h),
        );

        let gap = u16::from(h >= 20);
        let buttons_y = (y0 + h).saturating_sub(1);
        let result_y = buttons_y.saturating_sub(gap + RESULT_ROWS);
        let tray_y = y0 + 1;
        let tray = Rect::new(
            x0 + 1,
            tray_y,
            w.saturating_sub(2),
            result_y.saturating_sub(tray_y),
        );
        let felt = Rect::new(
            tray.x + 2,
            tray.y + 1,
            tray.width.saturating_sub(4),
            tray.height.saturating_sub(2),
        );
        let result = Rect::new(x0 + 1, result_y, w.saturating_sub(2), RESULT_ROWS.min(h));

        // One centred row: "1 d4  2 d6 …  ·  a adv  d dis", dropping the keys
        // and tightening the gaps on narrow terminals.
        let label_w = |b: &Button| u16::try_from(b.label.len()).unwrap_or(3);
        let row_width = |keys: bool, gap: u16| -> u16 {
            let n = u16::try_from(BUTTONS.len()).unwrap_or(8);
            BUTTONS
                .iter()
                .map(|b| label_w(b) + if keys { 2 } else { 0 })
                .sum::<u16>()
                + gap * (n - 1)
                + gap
                + 1
        };
        let room = w.saturating_sub(2);
        let (show_keys, gap) = [(true, 3), (true, 2), (false, 2)]
            .into_iter()
            .find(|&(k, g)| row_width(k, g) <= room)
            .unwrap_or((false, 1));
        let mut x = x0 + w.saturating_sub(row_width(show_keys, gap)) / 2;
        let mut buttons = Vec::with_capacity(BUTTONS.len());
        let mut separator = None;
        for (i, b) in BUTTONS.iter().enumerate() {
            if i == 6 {
                separator = Some(x);
                x += gap + 1;
            }
            let bw = label_w(b) + if show_keys { 2 } else { 0 };
            buttons.push(Rect::new(x, buttons_y, bw, 1.min(h)));
            x += bw + gap;
        }

        Self {
            full,
            prompt,
            prompt_text,
            roll_hint,
            history_toggle,
            tray_dot,
            dice_dot,
            mode_toggle,
            tray,
            felt,
            result,
            buttons,
            show_keys,
            separator,
        }
    }

    pub fn too_small(&self) -> bool {
        self.full.width < MIN_WIDTH || self.full.height < MIN_HEIGHT
    }

    /// The history panel over the top right of the felt, sized for `entries`.
    pub fn history_panel(&self, entries: usize) -> Rect {
        let w = HISTORY_WIDTH.min(self.felt.width);
        let rows = u16::try_from(entries.max(1)).unwrap_or(u16::MAX);
        let h = rows.saturating_add(2).min(self.felt.height);
        Rect::new(self.felt.right().saturating_sub(w), self.felt.y, w, h)
    }

    /// How many history entries fit in the panel.
    pub fn history_capacity(&self) -> usize {
        usize::from(self.felt.height.saturating_sub(2))
    }

    /// The row of history entry `index` in a panel of `entries`, if it fits.
    pub fn history_entry(&self, entries: usize, index: usize) -> Option<Rect> {
        let panel = self.history_panel(entries);
        let offset = u16::try_from(index).ok()?.checked_add(1)?;
        (offset + 1 < panel.height)
            .then(|| Rect::new(panel.x + 1, panel.y + offset, panel.width - 2, 1))
    }
}

pub fn hit(rect: Rect, column: u16, row: u16) -> bool {
    rect.contains(Position::new(column, row))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_layout_gives_the_tray_most_of_the_screen() {
        let full = Rect::new(0, 0, 120, 36);
        let a = Areas::new(full);
        assert!(!a.too_small());
        assert!(a.show_keys);
        assert_eq!(a.tray.y, 1);
        assert!(a.felt.width > 100 && a.felt.height > 24);
        assert!(a.prompt.right() < a.history_toggle.x);
        assert!(a.tray.bottom() <= a.result.y);
        assert!(a.result.bottom() < a.buttons[0].y);
        assert_eq!(a.buttons[0].y, 35);
        assert!(a.buttons.windows(2).all(|p| p[0].right() < p[1].x));
        assert!(a.buttons.iter().all(|b| b.right() <= full.right()));
        let panel = a.history_panel(5);
        assert_eq!(panel.height, 7);
        assert!(a.history_entry(5, 4).is_some());
        assert!(a.history_entry(5, 5).is_none());
    }

    #[test]
    fn narrow_layout_drops_the_keys() {
        let a = Areas::new(Rect::new(0, 0, 50, 14));
        assert!(!a.too_small());
        assert!(!a.show_keys);
        assert!(a.buttons.last().unwrap().right() <= 50);
        assert!(a.felt.height >= 4);
        assert!(Areas::new(Rect::new(0, 0, 40, 10)).too_small());
    }
}
