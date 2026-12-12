//! The egui application: prompt, tray, result, dice buttons, and the history
//! and theme panels that open over the tray.
//!
//! Kept minimal: the tray fills the window, the total sits centred below it,
//! and one flat row of buttons builds a pool of dice that Space throws.

use super::geometry::{DRAWABLE_SIDES, DieModel};
use super::physics::{self, Placement, Throw};
use super::render::{self, DieDraw, GlyphAtlas, Palette, TrayScene};
use super::{DICE, Rolled, TRAYS, ink_for, pool, roll_input};
use crate::Modifier;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Key, Layout, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Vec2, pos2, vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::time::Instant;

const SETTINGS_KEY: &str = "roll.theme";
const INPUT_ID: &str = "roll.expression";
const TRAY_CORNER: f32 = 10.0;

/// Theme choices, saved between sessions by eframe.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Settings {
    light: bool,
    tray: [u8; 3],
    dice: [u8; 3],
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
struct Colors {
    bg: Color32,
    panel: Color32,
    panel_hi: Color32,
    line: Color32,
    chip: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    total: Color32,
    bad: Color32,
    rim: Color32,
    rim_hi: Color32,
}

impl Colors {
    fn new(light: bool) -> Self {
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

/// A die lying on (or flying over) the tray.
struct TableDie {
    sides: u32,
    values: Vec<u32>,
    counts: bool,
}

struct Animation {
    rolled: Rolled,
    dice: Vec<TableDie>,
    throw: Throw,
    scale: f32,
    started: Instant,
}

enum Shown {
    Idle,
    Result(Rolled),
    Error(String),
}

struct HistoryEntry {
    input: String,
    expression: String,
    total: i64,
}

pub struct DiceApp {
    presets: HashMap<String, String>,
    rng: rand::rngs::ThreadRng,
    models: HashMap<u32, DieModel>,
    atlas: GlyphAtlas,
    settings: Settings,
    /// The prompt: a typed expression or a pool built with the buttons.
    input: String,
    /// The prompt still holds the last roll, so the next die starts a new pool.
    fresh: bool,
    last: Option<String>,
    queue: VecDeque<String>,
    animation: Option<Animation>,
    table: Vec<(TableDie, Placement)>,
    table_scale: f32,
    shown: Shown,
    history: Vec<HistoryEntry>,
    history_open: bool,
    theme_open: bool,
    tray_size: Vec2,
    /// The felt on screen, where the history panel opens.
    tray_rect: Rect,
}

impl DiceApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        initial: Option<String>,
        presets: HashMap<String, String>,
    ) -> Result<Self, String> {
        let render_state = cc
            .wgpu_render_state
            .as_ref()
            .ok_or("the window has no wgpu renderer")?;
        let atlas = default_atlas()?;
        render::install(render_state, &atlas);
        let settings = cc
            .storage
            .and_then(|s| eframe::get_value::<Settings>(s, SETTINGS_KEY))
            .unwrap_or_default();
        Ok(Self::with_atlas(atlas, settings, initial, presets))
    }

    /// Everything but the GPU setup, so tests can drive the UI headless.
    fn with_atlas(
        atlas: GlyphAtlas,
        settings: Settings,
        initial: Option<String>,
        presets: HashMap<String, String>,
    ) -> Self {
        let models = DRAWABLE_SIDES
            .iter()
            .filter_map(|&s| DieModel::new(s).map(|m| (s, m)))
            .collect();
        let mut queue = VecDeque::new();
        let mut input = String::new();
        if let Some(text) = initial {
            input.clone_from(&text);
            queue.push_back(text);
        }
        Self {
            presets,
            rng: rand::rng(),
            models,
            atlas,
            settings,
            input,
            fresh: true,
            last: None,
            queue,
            animation: None,
            table: Vec::new(),
            table_scale: 1.0,
            shown: Shown::Idle,
            history: Vec::new(),
            history_open: false,
            theme_open: false,
            tray_size: vec2(700.0, 450.0),
            tray_rect: Rect::NOTHING,
        }
    }

    /// Queue a roll; the prompt shows it until a new pool starts.
    fn request_roll(&mut self, text: &str) {
        let text = text.trim();
        if !text.is_empty() {
            self.last = Some(text.to_string());
            self.queue.push_back(text.to_string());
            self.input = text.to_string();
            self.fresh = true;
        }
    }

    /// Throw what the prompt holds.
    fn throw(&mut self) {
        let text = self.input.clone();
        self.request_roll(&text);
    }

    /// A pool is waiting to be thrown.
    fn pending(&self) -> bool {
        !self.fresh && !self.input.trim().is_empty()
    }

    fn edit_pool(&mut self, f: impl FnOnce(&str) -> String) {
        let base = if self.fresh { "" } else { self.input.as_str() };
        self.input = f(base);
        self.fresh = false;
    }

    /// A die button: add dice, or toggle advantage or disadvantage.
    fn press(&mut self, button: &DieButton, count: u32) {
        match button.modifier {
            Some(m) => self.edit_pool(|t| pool::toggle_modifier(t, m)),
            None => self.edit_pool(|t| pool::add_die(t, button.sides, count)),
        }
    }

    /// The number shown while the dice tumble.
    fn tumbling_total(&self) -> Option<i64> {
        let anim = self.animation.as_ref()?;
        Some(pool::tumbling_total(
            anim.rolled.range,
            anim.rolled.roll.total,
            current_frame(anim),
            anim.throw.frames.len(),
        ))
    }

    /// Start the next queued roll if the tray is free.
    fn advance(&mut self) {
        if let Some(anim) = &self.animation {
            if current_frame(anim) < anim.throw.frames.len() {
                return;
            }
            if let Some(anim) = self.animation.take() {
                let last = anim.throw.last().to_vec();
                self.table = anim.dice.into_iter().zip(last).collect();
                self.table_scale = anim.scale;
                self.finish(anim.rolled);
            }
        }
        let Some(text) = self.queue.pop_front() else {
            return;
        };
        match roll_input(&text, &self.presets, &mut self.rng) {
            Err(message) => self.shown = Shown::Error(message),
            Ok(rolled) if rolled.thrown.is_empty() => {
                self.table.clear();
                self.finish(rolled);
            }
            Ok(rolled) => self.start_animation(rolled),
        }
    }

    fn start_animation(&mut self, rolled: Rolled) {
        let aspect = self.tray_size.x / self.tray_size.y.max(1.0);
        let half = render::floor_half_extent(aspect) * 0.94;
        #[allow(clippy::cast_precision_loss)]
        let scale = 0.8 * (8.0 / rolled.thrown.len().max(8) as f32).powf(0.35);
        let models: Vec<&DieModel> = rolled
            .thrown
            .iter()
            .filter_map(|t| self.models.get(&t.sides))
            .collect();
        let throw = physics::throw(&models, scale, half, &mut self.rng);
        let dice = rolled
            .thrown
            .iter()
            .zip(&models)
            .zip(&throw.top_owners)
            .map(|((t, model), &top)| TableDie {
                sides: t.sides,
                values: model.steered_values(top, t.value),
                counts: t.counts,
            })
            .collect();
        self.table.clear();
        self.shown = Shown::Idle;
        self.animation = Some(Animation {
            rolled,
            dice,
            throw,
            scale,
            started: Instant::now(),
        });
    }

    fn finish(&mut self, rolled: Rolled) {
        self.history.insert(
            0,
            HistoryEntry {
                input: rolled.input.clone(),
                expression: rolled.expression.clone(),
                total: rolled.roll.total,
            },
        );
        self.history.truncate(50);
        self.shown = Shown::Result(rolled);
    }

    fn palette(&self) -> Palette {
        let f = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
        Palette {
            tray: f(self.settings.tray),
            dice: f(self.settings.dice),
            ink: f(ink_for(self.settings.dice)),
        }
    }
}

impl eframe::App for DiceApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, SETTINGS_KEY, &self.settings);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }
}

/// A button in the bottom row.
struct DieButton {
    label: &'static str,
    sides: u32,
    modifier: Option<Modifier>,
}

const BUTTONS: [DieButton; 8] = [
    DieButton {
        label: "d4",
        sides: 4,
        modifier: None,
    },
    DieButton {
        label: "d6",
        sides: 6,
        modifier: None,
    },
    DieButton {
        label: "d8",
        sides: 8,
        modifier: None,
    },
    DieButton {
        label: "d10",
        sides: 10,
        modifier: None,
    },
    DieButton {
        label: "d12",
        sides: 12,
        modifier: None,
    },
    DieButton {
        label: "d20",
        sides: 20,
        modifier: None,
    },
    DieButton {
        label: "adv",
        sides: 20,
        modifier: Some(Modifier::Advantage),
    },
    DieButton {
        label: "dis",
        sides: 20,
        modifier: Some(Modifier::Disadvantage),
    },
];

const DIGIT_KEYS: [Key; 6] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
];

impl DiceApp {
    /// Lay out one frame and advance the roll queue.
    fn ui(&mut self, ctx: &egui::Context) {
        let colors = Colors::new(self.settings.light);
        apply_style(ctx, &colors, self.settings.light);
        self.keyboard(ctx);

        egui::TopBottomPanel::top("top")
            .frame(
                egui::Frame::new()
                    .fill(colors.bg)
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 16,
                        top: 10,
                        bottom: 8,
                    }),
            )
            .show_separator_line(false)
            .show(ctx, |ui| self.top_bar(ui, &colors));
        egui::TopBottomPanel::bottom("bottom")
            .frame(
                egui::Frame::new()
                    .fill(colors.bg)
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 16,
                        top: 10,
                        bottom: 14,
                    }),
            )
            .show_separator_line(false)
            .show(ctx, |ui| self.bottom_bar(ui, &colors));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(colors.bg)
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 16,
                        top: 0,
                        bottom: 0,
                    }),
            )
            .show(ctx, |ui| self.tray(ui, &colors));

        if self.history_open {
            self.history_panel(ctx, &colors);
        }
        if self.theme_open {
            self.theme_popup(ctx, &colors);
        }

        self.advance();
        if self.animation.is_some() || !self.queue.is_empty() {
            ctx.request_repaint();
        }
    }

    fn keyboard(&mut self, ctx: &egui::Context) {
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
                Key::H => self.history_open = !self.history_open,
                Key::T => self.theme_open = true,
                Key::Slash => ctx.memory_mut(|m| m.request_focus(Id::new(INPUT_ID))),
                _ => {}
            }
        }
    }

    /// `› expression` on the left; history and theme icons on the right.
    fn top_bar(&mut self, ui: &mut egui::Ui, colors: &Colors) {
        ui.horizontal(|ui| {
            let focused = ui.memory(|m| m.has_focus(Id::new(INPUT_ID)));
            let pending = self.pending();
            ui.label(
                RichText::new("›")
                    .monospace()
                    .size(18.0)
                    .color(if focused || pending {
                        colors.accent
                    } else {
                        colors.muted
                    }),
            );
            let width = (ui.available_width() - 150.0).max(120.0);
            let edit = egui::TextEdit::singleline(&mut self.input)
                .id(Id::new(INPUT_ID))
                .hint_text(
                    RichText::new("1–6 add dice · / type an expression")
                        .color(colors.muted.gamma_multiply(0.75)),
                )
                .text_color(if focused || pending {
                    colors.text
                } else {
                    colors.muted
                })
                .font(FontId::monospace(15.0))
                .frame(false)
                .desired_width(width)
                .show(ui);
            if edit.response.changed() {
                self.fresh = false;
            }
            if edit.response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                self.throw();
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let theme = icon_button(ui, colors, self.theme_open, |painter, rect, _| {
                    let dot = |x: f32, c: [u8; 3]| {
                        painter.circle(
                            pos2(rect.center().x + x, rect.center().y),
                            6.0,
                            rgb(c),
                            Stroke::new(1.5, colors.bg),
                        );
                    };
                    dot(-4.0, self.settings.tray);
                    dot(4.0, self.settings.dice);
                })
                .on_hover_text("Theme (T)");
                if theme.clicked() {
                    self.theme_open = !self.theme_open;
                }
                ui.ctx()
                    .data_mut(|d| d.insert_temp(Id::new("roll.theme.anchor"), theme.rect));

                let history = icon_button(ui, colors, self.history_open, |painter, rect, ink| {
                    for dy in [-5.0, 0.0, 5.0] {
                        let y = rect.center().y + dy;
                        painter.line_segment(
                            [
                                pos2(rect.center().x - 7.0, y),
                                pos2(rect.center().x + 7.0, y),
                            ],
                            Stroke::new(1.5, ink),
                        );
                    }
                })
                .on_hover_text("History (H)");
                if history.clicked() {
                    self.history_open = !self.history_open;
                }

                if pending && !focused {
                    let roll = ui
                        .add(
                            egui::Label::new(RichText::new("roll").size(13.0).color(colors.muted))
                                .sense(Sense::click()),
                        )
                        .on_hover_text("Throw (Space)");
                    if roll.clicked() {
                        self.throw();
                    }
                }
            });
        });
    }

    fn theme_popup(&mut self, ctx: &egui::Context, colors: &Colors) {
        let anchor: Rect = ctx
            .data(|d| d.get_temp(Id::new("roll.theme.anchor")))
            .unwrap_or(Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 0.0)));
        let width = 330.0;
        let area = egui::Area::new(Id::new("roll.theme.panel"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(anchor.right() - width, anchor.bottom() + 8.0))
            .show(ctx, |ui| {
                popup_frame(colors).show(ui, |ui| {
                    ui.set_width(width - 28.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.horizontal(|ui| {
                        for (label, light) in [("Dark", false), ("Light", true)] {
                            let selected = self.settings.light == light;
                            let button =
                                egui::Button::new(RichText::new(label).color(if selected {
                                    colors.text
                                } else {
                                    colors.muted
                                }))
                                .fill(if selected {
                                    colors.panel_hi
                                } else {
                                    colors.panel
                                })
                                .stroke(Stroke::new(
                                    1.0,
                                    if selected { colors.accent } else { colors.line },
                                ))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(vec2(146.0, 28.0));
                            if ui.add(button).clicked() {
                                self.settings.light = light;
                            }
                        }
                    });
                    heading(ui, "Tray", colors);
                    swatches(ui, &TRAYS, &mut self.settings.tray, colors);
                    heading(ui, "Dice", colors);
                    swatches(ui, &DICE, &mut self.settings.dice, colors);
                    if ui
                        .add(
                            egui::Label::new(
                                RichText::new("Reset")
                                    .underline()
                                    .color(colors.muted)
                                    .size(12.0),
                            )
                            .sense(Sense::click()),
                        )
                        .clicked()
                    {
                        self.settings = Settings::default();
                    }
                });
            });
        let anchor_clicked = ctx.input(|i| {
            i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|p| anchor.contains(p))
        });
        if area.response.clicked_elsewhere() && !anchor_clicked && !egui::Popup::is_any_open(ctx) {
            self.theme_open = false;
        }
    }

    fn tray(&mut self, ui: &mut egui::Ui, colors: &Colors) {
        let rim = ui.available_rect_before_wrap();
        let painter = ui.painter();
        painter.rect_filled(
            rim.translate(vec2(0.0, 6.0)),
            18.0,
            Color32::from_black_alpha(60),
        );
        painter.rect_filled(rim, 18.0, colors.rim);
        painter.rect_stroke(
            rim.shrink(1.0),
            17.0,
            Stroke::new(2.0, colors.rim_hi),
            StrokeKind::Inside,
        );
        let inner = rim.shrink(12.0);
        self.tray_size = inner.size();
        self.tray_rect = inner;

        let mut draws = Vec::new();
        let frame_placements;
        if let Some(anim) = &self.animation {
            let f = current_frame(anim).min(anim.throw.frames.len().saturating_sub(1));
            frame_placements = anim.throw.frames.get(f).cloned().unwrap_or_default();
            for (die, placement) in anim.dice.iter().zip(&frame_placements) {
                if let Some(model) = self.models.get(&die.sides) {
                    draws.push(DieDraw {
                        model,
                        values: &die.values,
                        placement: *placement,
                        scale: anim.scale,
                        tint: 1.0,
                    });
                }
            }
        } else {
            for (die, placement) in &self.table {
                if let Some(model) = self.models.get(&die.sides) {
                    draws.push(DieDraw {
                        model,
                        values: &die.values,
                        placement: *placement,
                        scale: self.table_scale,
                        tint: if die.counts { 1.0 } else { 0.5 },
                    });
                }
            }
        }
        let empty = draws.is_empty();
        let scene = TrayScene::new(
            &draws,
            &self.atlas,
            [inner.width(), inner.height()],
            self.palette(),
            TRAY_CORNER,
        );
        ui.painter().add(render::paint_callback(inner, scene));
        if empty {
            ui.painter().text(
                inner.center(),
                Align2::CENTER_CENTER,
                if self.pending() {
                    "Space or click to throw"
                } else {
                    "Pick dice below, then press Space"
                },
                FontId::proportional(15.0),
                Color32::from_white_alpha(150),
            );
        }
        let response = ui.allocate_rect(rim, Sense::click());
        if response.clicked() {
            if self.history_open {
                self.history_open = false;
            } else if self.pending() {
                self.throw();
            }
        }
    }

    /// Recent rolls over the top right of the tray; click one to roll it again.
    fn history_panel(&mut self, ctx: &egui::Context, colors: &Colors) {
        let width = 230.0;
        let tray = self.tray_rect;
        let mut again = None;
        egui::Area::new(Id::new("roll.history.panel"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(tray.right() - width - 10.0, tray.top() + 10.0))
            .show(ctx, |ui| {
                popup_frame(colors).show(ui, |ui| {
                    ui.set_width(width - 28.0);
                    if self.history.is_empty() {
                        ui.label(RichText::new("No rolls yet").size(13.0).color(colors.muted));
                        return;
                    }
                    egui::ScrollArea::vertical()
                        .max_height((tray.height() - 60.0).max(80.0))
                        .show(ui, |ui| {
                            for entry in &self.history {
                                let (rect, response) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 26.0),
                                    Sense::click(),
                                );
                                let painter = ui.painter();
                                if response.hovered() {
                                    painter.rect_filled(rect, 6.0, colors.panel_hi);
                                }
                                let total = painter.layout_no_wrap(
                                    entry.total.to_string(),
                                    FontId::proportional(14.0),
                                    colors.total,
                                );
                                let total_x = rect.right() - 8.0 - total.size().x;
                                painter.galley(
                                    pos2(total_x, rect.center().y - total.size().y / 2.0),
                                    total,
                                    colors.total,
                                );
                                let mut job = egui::text::LayoutJob::single_section(
                                    entry.expression.clone(),
                                    egui::TextFormat::simple(FontId::monospace(12.0), colors.muted),
                                );
                                job.wrap = egui::text::TextWrapping::truncate_at_width(
                                    total_x - rect.left() - 16.0,
                                );
                                let text = painter.layout_job(job);
                                painter.galley(
                                    pos2(rect.left() + 8.0, rect.center().y - text.size().y / 2.0),
                                    text,
                                    colors.muted,
                                );
                                if response.clicked() {
                                    again = Some(entry.input.clone());
                                }
                            }
                        });
                });
            });
        if let Some(text) = again {
            self.request_roll(&text);
        }
    }

    /// The result centred above one flat row of dice buttons.
    fn bottom_bar(&mut self, ui: &mut egui::Ui, colors: &Colors) {
        let (result, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        self.result_view(ui, result, colors);
        ui.add_space(10.0);
        self.buttons_row(ui, colors);
    }

    fn buttons_row(&mut self, ui: &mut egui::Ui, colors: &Colors) {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
        let font = FontId::proportional(14.0);
        let icon = 18.0;
        let gap = 6.0;
        let separator = 22.0;
        let widths: Vec<f32> = BUTTONS
            .iter()
            .map(|b| {
                let text = ui
                    .painter()
                    .layout_no_wrap(b.label.to_string(), font.clone(), colors.text)
                    .size()
                    .x;
                text + 20.0
                    + if b.modifier.is_none() {
                        icon + 6.0
                    } else {
                        0.0
                    }
            })
            .collect();
        let total: f32 = widths.iter().sum::<f32>() + gap * 7.0 + separator;
        let mut x = row.center().x - total / 2.0;
        let pending = self.pending();
        let modifier = pool::modifier(&self.input);
        let shift = ui.input(|i| i.modifiers.shift);
        let mut pressed = None;
        for (i, (button, w)) in BUTTONS.iter().zip(&widths).enumerate() {
            if i == 6 {
                ui.painter().circle_filled(
                    pos2(x - gap / 2.0 + separator / 2.0, row.center().y),
                    1.5,
                    colors.muted,
                );
                x += separator;
            }
            let rect = Rect::from_min_size(pos2(x, row.top()), vec2(*w, row.height()));
            x += w + gap;
            let response = ui.interact(rect, Id::new(("roll.button", i)), Sense::click());
            let active = pending
                && match button.modifier {
                    Some(m) => modifier == m,
                    None => pool::has_die(&self.input, button.sides),
                };
            let painter = ui.painter();
            if response.hovered() || active {
                painter.rect_filled(
                    rect,
                    8.0,
                    if active {
                        colors.accent.gamma_multiply(0.18)
                    } else {
                        colors.panel
                    },
                );
            }
            let mut text_x = rect.left() + 10.0;
            if button.modifier.is_none() {
                let icon_rect = Rect::from_center_size(
                    pos2(text_x + icon / 2.0, rect.center().y),
                    vec2(icon, icon),
                );
                draw_die_icon(painter, icon_rect, button.sides, rgb(self.settings.dice));
                text_x += icon + 6.0;
            }
            painter.text(
                pos2(text_x, rect.center().y),
                Align2::LEFT_CENTER,
                button.label,
                font.clone(),
                if active { colors.total } else { colors.text },
            );
            let hint = match button.modifier {
                Some(_) => format!("Toggle {} ({})", button.label, &button.label[..1]),
                None => format!("Add a {} ({}; shift-click for two)", button.label, i + 1),
            };
            if response.on_hover_text(hint).clicked() {
                pressed = Some(i);
            }
        }
        if let Some(i) = pressed {
            self.press(&BUTTONS[i], if shift { 2 } else { 1 });
        }
    }

    fn result_view(&self, ui: &egui::Ui, rect: Rect, colors: &Colors) {
        let painter = ui.painter();
        let big = FontId::proportional(40.0);
        if let Some(value) = self.tumbling_total() {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                value.to_string(),
                big,
                colors.muted,
            );
            return;
        }
        match &self.shown {
            Shown::Idle => {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "R again · H history · T theme · / type",
                    FontId::proportional(13.0),
                    colors.muted,
                );
            }
            Shown::Error(message) => {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    message,
                    FontId::proportional(15.0),
                    colors.bad,
                );
            }
            Shown::Result(rolled) => {
                let total =
                    painter.layout_no_wrap(rolled.roll.total.to_string(), big, colors.total);
                let expression = painter.layout_no_wrap(
                    rolled.expression.clone(),
                    FontId::monospace(12.0),
                    colors.muted,
                );
                let chips = chip_job(rolled, colors);
                let chips = painter.layout_job(chips);
                let notes = notes(rolled);
                let notes = painter.layout_no_wrap(notes, FontId::proportional(11.0), colors.muted);
                let side = expression.size().x.max(chips.size().x).max(notes.size().x);
                let block = (total.size().x + 16.0 + side).min(rect.width());
                let left = rect.center().x - block / 2.0;
                painter.galley(
                    pos2(left, rect.center().y - total.size().y / 2.0),
                    total.clone(),
                    colors.total,
                );
                let x = left + total.size().x + 16.0;
                let lines = [expression, chips, notes];
                let height: f32 = lines.iter().map(|g| g.size().y).sum::<f32>() + 6.0;
                let mut y = rect.center().y - height / 2.0;
                for galley in lines {
                    let h = galley.size().y;
                    painter.galley(pos2(x, y), galley, colors.text);
                    y += h + 3.0;
                }
            }
        }
    }
}

/// Dice as monospace values: dropped dice struck through, the losing
/// attempt dimmed, then the bonus.
fn chip_job(rolled: &Rolled, colors: &Colors) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let font = FontId::monospace(14.0);
    let plain = |color: Color32| egui::TextFormat::simple(font.clone(), color);
    let several = rolled.roll.attempts.len() > 1;
    for (i, attempt) in rolled.roll.attempts.iter().enumerate() {
        if i > 0 {
            job.append("  vs  ", 0.0, plain(colors.muted));
        }
        let lost = several && i != rolled.roll.chosen;
        for (j, die) in attempt.dice.iter().enumerate() {
            if j > 0 {
                job.append(" ", 0.0, plain(colors.muted));
            }
            let mut format = plain(if die.kept && !lost {
                colors.text
            } else {
                colors.muted.gamma_multiply(0.8)
            });
            format.background = colors.chip;
            if !die.kept {
                format.strikethrough = Stroke::new(1.0, colors.muted);
            }
            job.append(&format!(" {} ", die.value), 0.0, format);
        }
    }
    if rolled.flat_bonus != 0 {
        let sign = if rolled.flat_bonus > 0 { "+" } else { "−" };
        job.append(
            &format!("  {sign} {}", rolled.flat_bonus.abs()),
            0.0,
            plain(colors.text),
        );
    }
    job
}

fn notes(rolled: &Rolled) -> String {
    let mut notes = Vec::new();
    if !rolled.hidden_sides.is_empty() {
        let sizes: Vec<String> = rolled
            .hidden_sides
            .iter()
            .map(|s| format!("d{s}"))
            .collect();
        notes.push(format!("{} not shown in 3D", sizes.join(", ")));
    }
    if rolled.capped {
        notes.push(format!(
            "only the first {} dice are thrown",
            rolled.thrown.len()
        ));
    }
    notes.join(" · ")
}

/// A borderless 30×30 icon that lights up on hover or while `on`.
fn icon_button(
    ui: &mut egui::Ui,
    colors: &Colors,
    on: bool,
    paint: impl FnOnce(&egui::Painter, Rect, Color32),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let lit = on || response.hovered();
    if lit {
        ui.painter().rect_filled(rect, 8.0, colors.panel);
    }
    paint(
        ui.painter(),
        rect,
        if lit { colors.text } else { colors.muted },
    );
    response
}

fn popup_frame(colors: &Colors) -> egui::Frame {
    egui::Frame::new()
        .fill(colors.panel)
        .stroke(Stroke::new(1.0, colors.line))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(14)
        .shadow(egui::Shadow {
            offset: [0, 10],
            blur: 30,
            spread: 0,
            color: Color32::from_black_alpha(110),
        })
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn current_frame(anim: &Animation) -> usize {
    (anim.started.elapsed().as_secs_f32() * physics::FPS) as usize
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Rasterize die labels with egui's bundled proportional font.
fn default_atlas() -> Result<GlyphAtlas, String> {
    let fonts = egui::FontDefinitions::default();
    let font = fonts
        .font_data
        .get("Ubuntu-Light")
        .ok_or("the default font is missing")?;
    GlyphAtlas::new(&font.font)
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn heading(ui: &mut egui::Ui, text: &str, colors: &Colors) {
    ui.label(
        RichText::new(text.to_uppercase())
            .size(11.0)
            .strong()
            .color(colors.muted),
    );
}

fn swatches(ui: &mut egui::Ui, list: &[(&str, [u8; 3])], value: &mut [u8; 3], colors: &Colors) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (name, color) in list {
            let (rect, response) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
            let selected = value == color;
            ui.painter().circle(
                rect.center(),
                12.0,
                rgb(*color),
                Stroke::new(2.0, if selected { colors.accent } else { colors.line }),
            );
            if response.on_hover_text(*name).clicked() {
                *value = *color;
            }
        }
        let custom = !list.iter().any(|(_, c)| c == value);
        let mut picked = *value;
        let response = ui
            .color_edit_button_srgb(&mut picked)
            .on_hover_text("Custom colour");
        if custom {
            ui.painter().rect_stroke(
                response.rect.expand(2.0),
                4.0,
                Stroke::new(2.0, colors.accent),
                StrokeKind::Outside,
            );
        }
        if picked != *value {
            *value = picked;
        }
    });
}

/// Small flat die icons for the buttons, drawn in a 40×40 box.
fn draw_die_icon(painter: &egui::Painter, rect: Rect, sides: u32, fill: Color32) {
    let p = |x: f32, y: f32| {
        pos2(
            rect.left() + x / 40.0 * rect.width(),
            rect.top() + y / 40.0 * rect.height(),
        )
    };
    let ink = rgb(if ink_for([fill.r(), fill.g(), fill.b()])[0] == 0 {
        [0x8a, 0x7a, 0x6c]
    } else {
        [0xe9, 0xe2, 0xda]
    });
    let edge = Stroke::new(1.5, ink);
    let thin = Stroke::new(1.0, ink.gamma_multiply(0.7));
    let (outline, lines): (Vec<Pos2>, Vec<[Pos2; 2]>) = match sides {
        4 => (
            vec![p(20.0, 4.0), p(37.0, 34.0), p(3.0, 34.0)],
            vec![[p(20.0, 4.0), p(20.0, 34.0)]],
        ),
        6 => (
            vec![p(6.0, 6.0), p(34.0, 6.0), p(34.0, 34.0), p(6.0, 34.0)],
            vec![],
        ),
        8 => (
            vec![p(20.0, 2.0), p(37.0, 20.0), p(20.0, 38.0), p(3.0, 20.0)],
            vec![[p(3.0, 20.0), p(37.0, 20.0)]],
        ),
        10 => (
            vec![p(20.0, 2.0), p(37.0, 17.0), p(20.0, 38.0), p(3.0, 17.0)],
            vec![
                [p(3.0, 17.0), p(20.0, 24.0)],
                [p(20.0, 24.0), p(37.0, 17.0)],
                [p(20.0, 24.0), p(20.0, 38.0)],
            ],
        ),
        12 => (
            vec![
                p(20.0, 2.0),
                p(37.0, 14.0),
                p(31.0, 36.0),
                p(9.0, 36.0),
                p(3.0, 14.0),
            ],
            closed(&[
                p(20.0, 10.0),
                p(29.0, 17.0),
                p(26.0, 28.0),
                p(14.0, 28.0),
                p(11.0, 17.0),
            ]),
        ),
        _ => {
            let mut lines = closed(&[p(20.0, 9.0), p(31.0, 27.0), p(9.0, 27.0)]);
            lines.extend([
                [p(20.0, 2.0), p(20.0, 9.0)],
                [p(36.0, 29.0), p(31.0, 27.0)],
                [p(4.0, 29.0), p(9.0, 27.0)],
            ]);
            (
                vec![
                    p(20.0, 2.0),
                    p(36.0, 11.0),
                    p(36.0, 29.0),
                    p(20.0, 38.0),
                    p(4.0, 29.0),
                    p(4.0, 11.0),
                ],
                lines,
            )
        }
    };
    painter.add(egui::Shape::convex_polygon(outline, fill, edge));
    for [a, b] in lines {
        painter.line_segment([a, b], thin);
    }
}

fn closed(points: &[Pos2]) -> Vec<[Pos2; 2]> {
    (0..points.len())
        .map(|i| [points[i], points[(i + 1) % points.len()]])
        .collect()
}

fn apply_style(ctx: &egui::Context, colors: &Colors, light: bool) {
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
    visuals.selection.stroke = Stroke::new(1.0, colors.accent);
    visuals.text_cursor.stroke = Stroke::new(2.0, colors.accent);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn app(initial: Option<&str>) -> DiceApp {
        let atlas = default_atlas().expect("bundled font rasterizes");
        let presets = HashMap::from([("attack".to_string(), "d20+5".to_string())]);
        DiceApp::with_atlas(
            atlas,
            Settings::default(),
            initial.map(str::to_string),
            presets,
        )
    }

    fn frame(app: &mut DiceApp, ctx: &egui::Context, width: f32, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 640.0))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.ui(ctx));
    }

    fn key(key: Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        }
    }

    /// Jump an in-flight throw to its last recorded frame.
    fn skip_animation(app: &mut DiceApp) {
        if let Some(anim) = &mut app.animation {
            let long = Duration::from_secs_f32(anim.throw.frames.len() as f32 / physics::FPS + 1.0);
            anim.started = Instant::now().checked_sub(long).unwrap_or(anim.started);
        }
    }

    #[test]
    fn initial_roll_animates_then_shows_the_result() {
        let ctx = egui::Context::default();
        let mut app = app(Some("2d6+3"));
        frame(&mut app, &ctx, 960.0, Vec::new());
        assert!(app.animation.is_some(), "the throw should be in flight");
        frame(&mut app, &ctx, 960.0, Vec::new());

        skip_animation(&mut app);
        frame(&mut app, &ctx, 960.0, Vec::new());
        assert!(app.animation.is_none());
        assert_eq!(app.table.len(), 2);
        let Shown::Result(rolled) = &app.shown else {
            panic!("expected a result");
        };
        let dice: i64 = rolled.thrown.iter().map(|t| i64::from(t.value)).sum();
        assert_eq!(rolled.roll.total, dice + 3);
        assert_eq!(app.history.len(), 1);
        assert_eq!(app.history[0].input, "2d6+3");
        frame(&mut app, &ctx, 960.0, Vec::new());
    }

    #[test]
    fn advantage_and_keep_rules_dim_the_dice_that_do_not_count() {
        let ctx = egui::Context::default();
        for expr in ["adv d20+5", "dis d20", "4d6kh3"] {
            let mut app = app(Some(expr));
            frame(&mut app, &ctx, 960.0, Vec::new());
            skip_animation(&mut app);
            frame(&mut app, &ctx, 960.0, Vec::new());
            let counted = app.table.iter().filter(|(d, _)| d.counts).count();
            let dimmed = app.table.len() - counted;
            assert_eq!(dimmed, 1, "{expr}: one die should not count");
            frame(&mut app, &ctx, 960.0, Vec::new());
        }
    }

    #[test]
    fn bad_input_shows_an_error_and_presets_resolve() {
        let ctx = egui::Context::default();
        let mut app = app(Some("not dice"));
        frame(&mut app, &ctx, 960.0, Vec::new());
        assert!(matches!(app.shown, Shown::Error(_)));
        frame(&mut app, &ctx, 960.0, Vec::new());

        app.request_roll("  Attack ");
        frame(&mut app, &ctx, 960.0, Vec::new());
        skip_animation(&mut app);
        frame(&mut app, &ctx, 960.0, Vec::new());
        assert!(matches!(app.shown, Shown::Result(_)));
        assert_eq!(app.last.as_deref(), Some("Attack"));

        app.request_roll("   ");
        assert!(app.queue.is_empty(), "blank input is ignored");
    }

    #[test]
    fn dice_without_a_model_finish_without_a_throw() {
        let ctx = egui::Context::default();
        let mut app = app(Some("3d3+1"));
        frame(&mut app, &ctx, 960.0, Vec::new());
        assert!(app.animation.is_none());
        assert!(app.table.is_empty());
        let Shown::Result(rolled) = &app.shown else {
            panic!("expected a result");
        };
        assert!((4..=10).contains(&rolled.roll.total));
    }

    #[test]
    fn keyboard_rerolls_and_closes_the_theme_panel() {
        let ctx = egui::Context::default();
        let mut app = app(None);
        frame(&mut app, &ctx, 960.0, vec![key(Key::R)]);
        assert!(app.history.is_empty(), "nothing to reroll yet");

        app.request_roll("d8");
        frame(&mut app, &ctx, 960.0, Vec::new());
        skip_animation(&mut app);
        frame(&mut app, &ctx, 960.0, vec![key(Key::R)]);
        assert_eq!(app.history.len(), 1);
        assert!(app.animation.is_some(), "R throws the last roll again");

        app.theme_open = true;
        frame(&mut app, &ctx, 960.0, vec![key(Key::R)]);
        assert!(app.queue.is_empty(), "R is ignored while the panel is open");
        frame(&mut app, &ctx, 960.0, vec![key(Key::Escape)]);
        assert!(!app.theme_open);

        frame(&mut app, &ctx, 960.0, vec![key(Key::Slash)]);
        frame(&mut app, &ctx, 960.0, Vec::new());
        assert!(ctx.memory(|m| m.has_focus(Id::new(INPUT_ID))));
    }

    #[test]
    fn keys_build_a_pool_that_space_throws() {
        let ctx = egui::Context::default();
        let mut app = app(None);
        frame(
            &mut app,
            &ctx,
            960.0,
            vec![
                key(Key::Num2),
                key(Key::Num2),
                key(Key::Num6),
                key(Key::Plus),
            ],
        );
        assert_eq!(app.input, "2d6+d20+1");
        assert!(app.pending() && app.queue.is_empty() && app.animation.is_none());
        frame(&mut app, &ctx, 960.0, vec![key(Key::Backspace)]);
        assert_eq!(app.input, "2d6+1");
        frame(&mut app, &ctx, 960.0, vec![key(Key::Space)]);
        assert!(app.animation.is_some(), "Space throws the pool");
        assert!(!app.pending());
        assert_eq!(app.input, "2d6+1", "the prompt keeps the last roll");

        frame(&mut app, &ctx, 960.0, vec![key(Key::A)]);
        assert_eq!(app.input, "adv d20", "a new pool starts after a roll");
        frame(&mut app, &ctx, 960.0, vec![key(Key::Escape)]);
        assert!(app.input.is_empty());

        frame(&mut app, &ctx, 960.0, vec![key(Key::H)]);
        assert!(app.history_open);
        frame(&mut app, &ctx, 960.0, vec![key(Key::Escape)]);
        assert!(!app.history_open);
        frame(&mut app, &ctx, 960.0, vec![key(Key::T)]);
        assert!(app.theme_open);
    }

    #[test]
    fn the_total_tumbles_while_the_dice_roll() {
        let ctx = egui::Context::default();
        let mut app = app(Some("3d6"));
        frame(&mut app, &ctx, 960.0, Vec::new());
        let value = app.tumbling_total().expect("in flight");
        assert!((3..=18).contains(&value));
        skip_animation(&mut app);
        frame(&mut app, &ctx, 960.0, Vec::new());
        assert!(app.tumbling_total().is_none());
    }

    #[test]
    fn light_theme_panel_and_narrow_window_render() {
        let ctx = egui::Context::default();
        let mut app = app(Some("d4+d10+d12+d20"));
        app.settings.light = true;
        app.theme_open = true;
        app.history_open = true;
        frame(&mut app, &ctx, 600.0, Vec::new());
        skip_animation(&mut app);
        frame(&mut app, &ctx, 600.0, Vec::new());
        frame(&mut app, &ctx, 600.0, Vec::new());
        assert_eq!(app.table.len(), 4);
        assert!(app.theme_open);
    }

    #[test]
    fn history_keeps_the_latest_fifty_rolls() {
        let ctx = egui::Context::default();
        let mut app = app(None);
        for _ in 0..55 {
            app.request_roll("1d3");
            frame(&mut app, &ctx, 960.0, Vec::new());
        }
        assert_eq!(app.history.len(), 50);
    }

    #[test]
    fn numbers_contrast_with_the_dice_colour() {
        let black = [0, 0, 0];
        let white = [255, 255, 255];
        assert_eq!(ink_for(Settings::default().dice), black);
        for (name, colour) in DICE {
            let ink = ink_for(colour);
            assert!(ink == black || ink == white, "{name}");
        }
        assert_eq!(ink_for([20, 20, 24]), white);
        assert_eq!(ink_for([250, 240, 200]), black);
        let palette = app(None).palette();
        assert!(palette.ink.iter().all(|&v| v == 0.0));
    }
}
