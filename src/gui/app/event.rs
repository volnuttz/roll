//! Keyboard shortcuts: build a pool, throw it, and open the panels.

use super::{BUTTONS, DiceApp, INPUT_ID, pool};
use eframe::egui::{self, Id, Key};

const DIGIT_KEYS: [Key; 6] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
];

impl DiceApp {
    pub(super) fn keyboard(&mut self, ctx: &egui::Context) {
        let typing = ctx.memory(|m| m.has_focus(Id::new(INPUT_ID)));
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.theme_open || self.history_open {
                self.theme_open = false;
                self.history_open = false;
            } else if !typing && self.pending() {
                self.input.clear();
                self.fresh = true;
            }
            return;
        }
        if typing || self.theme_open {
            return;
        }
        let (pressed, shift) = ctx.input(|i| {
            let keys: Vec<Key> = i
                .events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key {
                        key, pressed: true, ..
                    } => Some(*key),
                    _ => None,
                })
                .collect();
            (keys, i.modifiers.shift)
        });
        for key in pressed {
            if let Some(i) = DIGIT_KEYS.iter().position(|k| *k == key) {
                self.press(&BUTTONS[i], if shift { 2 } else { 1 });
                continue;
            }
            match key {
                Key::A => self.press(&BUTTONS[6], 1),
                Key::D => self.press(&BUTTONS[7], 1),
                Key::Plus | Key::Equals => self.edit_pool(|t| pool::add_bonus(t, 1)),
                Key::Minus => self.edit_pool(|t| pool::add_bonus(t, -1)),
                Key::Backspace if self.pending() => self.edit_pool(pool::remove_die),
                Key::Enter | Key::Space => self.throw(),
                Key::R => {
                    if let Some(last) = self.last.clone() {
                        self.request_roll(&last);
                    }
                }
                Key::OpenBracket => self.nudge_target(-1),
                Key::CloseBracket => self.nudge_target(1),
                Key::X => self.target = None,
                Key::H => self.history_open = !self.history_open,
                Key::T => self.theme_open = true,
                Key::Slash => ctx.memory_mut(|m| m.request_focus(Id::new(INPUT_ID))),
                _ => {}
            }
        }
    }
}
