//! Window colours and theme settings, matching the TUI's dark and light modes.

use crate::shared::palette::{DICE, TRAYS};
use eframe::egui::{self, Color32, CornerRadius, Stroke};
use serde::{Deserialize, Serialize};

/// Theme choices, saved between sessions by eframe.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Settings {
    pub(super) light: bool,
    pub(super) tray: [u8; 3],
    pub(super) dice: [u8; 3],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            light: false,
            tray: TRAYS[0].1,
            dice: DICE[0].1,
        }
    }
}

/// UI colours for the current mode.
#[derive(Clone, Copy)]
pub(super) struct Colors {
    pub(super) bg: Color32,
    pub(super) panel: Color32,
    pub(super) panel_hi: Color32,
    pub(super) line: Color32,
    pub(super) chip: Color32,
    pub(super) text: Color32,
    pub(super) muted: Color32,
    pub(super) accent: Color32,
    pub(super) total: Color32,
    pub(super) bad: Color32,
    pub(super) rim: Color32,
    pub(super) rim_hi: Color32,
}

impl Colors {
    pub(super) fn new(light: bool) -> Self {
        if light {
            Self {
                bg: Color32::from_rgb(0xef, 0xe8, 0xe1),
                panel: Color32::from_rgb(0xfb, 0xf8, 0xf5),
                panel_hi: Color32::from_rgb(0xf1, 0xeb, 0xe5),
                line: Color32::from_rgba_unmultiplied(60, 40, 30, 36),
                chip: Color32::from_rgba_unmultiplied(60, 40, 30, 20),
                text: Color32::from_rgb(0x2b, 0x21, 0x1c),
                muted: Color32::from_rgb(0x7d, 0x6c, 0x61),
                accent: Color32::from_rgb(0xc0, 0x28, 0x2d),
                total: Color32::from_rgb(0xc0, 0x28, 0x2d),
                bad: Color32::from_rgb(0xc0, 0x39, 0x2b),
                rim: Color32::from_rgb(0x9b, 0x73, 0x50),
                rim_hi: Color32::from_rgb(0xc3, 0x9a, 0x73),
            }
        } else {
            Self {
                bg: Color32::from_rgb(0x17, 0x11, 0x0f),
                panel: Color32::from_rgb(0x22, 0x19, 0x15),
                panel_hi: Color32::from_rgb(0x2e, 0x22, 0x1c),
                line: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                chip: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                text: Color32::from_rgb(0xf4, 0xec, 0xe6),
                muted: Color32::from_rgb(0xa8, 0x96, 0x8b),
                accent: Color32::from_rgb(0xf0, 0x5a, 0x4f),
                total: Color32::from_rgb(0xf0, 0x5a, 0x4f),
                bad: Color32::from_rgb(0xff, 0x9a, 0x8f),
                rim: Color32::from_rgb(0x3a, 0x24, 0x18),
                rim_hi: Color32::from_rgb(0x5a, 0x38, 0x26),
            }
        }
    }
}

pub(super) fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub(super) fn apply_style(ctx: &egui::Context, colors: &Colors, light: bool) {
    let mut visuals = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.panel_fill = colors.bg;
    visuals.window_fill = colors.panel;
    visuals.extreme_bg_color = colors.panel;
    visuals.override_text_color = Some(colors.text);
    visuals.selection.bg_fill = colors.accent.gamma_multiply(0.5);
    visuals.selection.stroke = Stroke::new(1.0_f32, colors.accent);
    visuals.text_cursor.stroke = Stroke::new(2.0_f32, colors.accent);
    for w in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
    ] {
        w.weak_bg_fill = colors.panel_hi;
        w.bg_fill = colors.panel_hi;
        w.corner_radius = CornerRadius::same(8);
    }
    ctx.set_visuals(visuals);
}
