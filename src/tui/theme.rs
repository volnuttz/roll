//! Colours of the TUI, matching the `--3d` window's dark and light modes.

use crate::dice3d::{DICE, TRAYS, ink_for};
use ratatui::style::{Color, Modifier, Style};

/// Theme choices for this session (not saved).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Settings {
    pub light: bool,
    pub tray: usize,
    pub dice: usize,
}

impl Settings {
    pub fn tray_rgb(&self) -> [u8; 3] {
        TRAYS[self.tray % TRAYS.len()].1
    }

    pub fn dice_rgb(&self) -> [u8; 3] {
        DICE[self.dice % DICE.len()].1
    }

    pub fn ink_rgb(&self) -> [u8; 3] {
        ink_for(self.dice_rgb())
    }

    pub fn colors(&self) -> Colors {
        Colors::new(self.light)
    }
}

/// UI colours for the current mode.
#[derive(Debug, Clone, Copy)]
pub struct Colors {
    pub bg: Color,
    pub panel: Color,
    pub panel_hi: Color,
    pub line: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub total: Color,
    pub bad: Color,
    pub rim: Color,
    pub rim_hi: Color,
}

impl Colors {
    pub fn new(light: bool) -> Self {
        if light {
            Self {
                bg: Color::Rgb(0xef, 0xe8, 0xe1),
                panel: Color::Rgb(0xfb, 0xf8, 0xf5),
                panel_hi: Color::Rgb(0xf1, 0xeb, 0xe5),
                line: Color::Rgb(0xd6, 0xcd, 0xc5),
                text: Color::Rgb(0x2b, 0x21, 0x1c),
                muted: Color::Rgb(0x7d, 0x6c, 0x61),
                accent: Color::Rgb(0xd9, 0xa0, 0x2a),
                total: Color::Rgb(0xb5, 0x79, 0x1a),
                bad: Color::Rgb(0xc0, 0x39, 0x2b),
                rim: Color::Rgb(0x9b, 0x73, 0x50),
                rim_hi: Color::Rgb(0xc3, 0x9a, 0x73),
            }
        } else {
            Self {
                bg: Color::Rgb(0x17, 0x11, 0x0f),
                panel: Color::Rgb(0x22, 0x19, 0x15),
                panel_hi: Color::Rgb(0x2e, 0x22, 0x1c),
                line: Color::Rgb(0x3a, 0x30, 0x2b),
                text: Color::Rgb(0xf4, 0xec, 0xe6),
                muted: Color::Rgb(0xa8, 0x96, 0x8b),
                accent: Color::Rgb(0xf2, 0xc1, 0x4e),
                total: Color::Rgb(0xf2, 0xc1, 0x4e),
                bad: Color::Rgb(0xff, 0x9a, 0x8f),
                rim: Color::Rgb(0x3a, 0x24, 0x18),
                rim_hi: Color::Rgb(0x5a, 0x38, 0x26),
            }
        }
    }

    pub fn base(&self) -> Style {
        Style::default().fg(self.text).bg(self.bg)
    }

    pub fn muted(&self) -> Style {
        Style::default().fg(self.muted)
    }

    pub fn heading(&self) -> Style {
        Style::default().fg(self.muted).add_modifier(Modifier::BOLD)
    }
}

pub fn rgb(c: [u8; 3]) -> Color {
    Color::Rgb(c[0], c[1], c[2])
}
