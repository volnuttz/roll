//! The egui application: tray, dice buttons, result, history and theme panel.

use super::geometry::{DRAWABLE_SIDES, DieModel};
use super::physics::{self, Placement, Throw};
use super::render::{self, DieDraw, GlyphAtlas, Palette, TrayScene};
use super::{Rolled, roll_input};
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
const NARROW: f32 = 760.0;

const TRAYS: [(&str, [u8; 3]); 6] = [
    ("Crimson", [0x9c, 0x1d, 0x22]),
    ("Forest", [0x1f, 0x5a, 0x3a]),
    ("Navy", [0x1d, 0x35, 0x63]),
    ("Plum", [0x4f, 0x24, 0x59]),
    ("Charcoal", [0x2b, 0x2b, 0x2e]),
    ("Sand", [0xa8, 0x87, 0x5e]),
];
const DICE: [(&str, [u8; 3]); 7] = [
    ("Ivory", [0xef, 0xe6, 0xd8]),
    ("Onyx", [0x1d, 0x1d, 0x20]),
    ("Ruby", [0xb3, 0x17, 0x2b]),
    ("Sapphire", [0x1f, 0x4f, 0xb5]),
    ("Emerald", [0x17, 0x80, 0x4a]),
    ("Gold", [0xd9, 0xa5, 0x20]),
    ("Amethyst", [0x6b, 0x3f, 0xa0]),
];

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
    shadow: Color32,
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
                shadow: Color32::from_rgb(0xcf, 0xc3, 0xb8),
                line: Color32::from_rgba_unmultiplied(60, 40, 30, 36),
                chip: Color32::from_rgba_unmultiplied(60, 40, 30, 20),
                text: Color32::from_rgb(0x2b, 0x21, 0x1c),
                muted: Color32::from_rgb(0x7d, 0x6c, 0x61),
                accent: Color32::from_rgb(0xf2, 0xc1, 0x4e),
                total: Color32::from_rgb(0xb5, 0x79, 0x1a),
                bad: Color32::from_rgb(0xc0, 0x39, 0x2b),
                rim: Color32::from_rgb(0x9b, 0x73, 0x50),
                rim_hi: Color32::from_rgb(0xc3, 0x9a, 0x73),
            }
        } else {
            Self {
                bg: Color32::from_rgb(0x17, 0x11, 0x0f),
                panel: Color32::from_rgb(0x22, 0x19, 0x15),
                panel_hi: Color32::from_rgb(0x2e, 0x22, 0x1c),
                shadow: Color32::from_rgb(0x0d, 0x09, 0x07),
                line: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                chip: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                text: Color32::from_rgb(0xf4, 0xec, 0xe6),
                muted: Color32::from_rgb(0xa8, 0x96, 0x8b),
                accent: Color32::from_rgb(0xf2, 0xc1, 0x4e),
                total: Color32::from_rgb(0xf2, 0xc1, 0x4e),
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
    input: String,
    last: Option<String>,
    queue: VecDeque<String>,
    animation: Option<Animation>,
    table: Vec<(TableDie, Placement)>,
    table_scale: f32,
    shown: Shown,
    history: Vec<HistoryEntry>,
    theme_open: bool,
    tray_size: Vec2,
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
            last: None,
            queue,
            animation: None,
            table: Vec::new(),
            table_scale: 1.0,
            shown: Shown::Idle,
            history: Vec::new(),
            theme_open: false,
            tray_size: vec2(700.0, 450.0),
        }
    }

    fn request_roll(&mut self, text: &str) {
        let text = text.trim();
        if !text.is_empty() {
            self.last = Some(text.to_string());
            self.queue.push_back(text.to_string());
        }
    }

    /// Start the next queued roll if the tray is free.
    fn advance(&mut self) {
        if let Some(anim) = &self.animation {
            let frame = (anim.started.elapsed().as_secs_f32() * physics::FPS) as usize;
            if frame < anim.throw.frames.len() {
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

impl DiceApp {
    /// Lay out one frame and advance the roll queue.
    fn ui(&mut self, ctx: &egui::Context) {
        let colors = Colors::new(self.settings.light);
        apply_style(ctx, &colors, self.settings.light);
        self.keyboard(ctx);

        egui::TopBottomPanel::top("top")
            .frame(egui::Frame::new().fill(colors.bg).inner_margin(12))
            .show_separator_line(false)
            .show(ctx, |ui| self.top_bar(ui, &colors));
        egui::TopBottomPanel::bottom("bottom")
            .frame(egui::Frame::new().fill(colors.bg).inner_margin(12))
            .show_separator_line(false)
            .show(ctx, |ui| self.bottom_bar(ui, &colors));
        if ctx.content_rect().width() >= NARROW {
            egui::SidePanel::right("history")
                .frame(
                    egui::Frame::new()
                        .fill(colors.bg)
                        .inner_margin(egui::Margin {
                            left: 0,
                            right: 12,
                            top: 0,
                            bottom: 0,
                        }),
                )
                .resizable(false)
                .exact_width(212.0)
                .show_separator_line(false)
                .show(ctx, |ui| self.history_panel(ui, &colors));
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(colors.bg)
                    .inner_margin(egui::Margin {
                        left: 12,
                        right: 12,
                        top: 0,
                        bottom: 0,
                    }),
            )
            .show(ctx, |ui| self.tray(ui, &colors));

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
            self.theme_open = false;
        }
        if typing || self.theme_open {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Slash)) {
            ctx.memory_mut(|m| m.request_focus(Id::new(INPUT_ID)));
        } else if ctx.input(|i| i.key_pressed(Key::R)) {
            if let Some(last) = self.last.clone() {
                self.request_roll(&last);
            }
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui, colors: &Colors) {
        ui.horizontal(|ui| {
            let focused = ui.memory(|m| m.has_focus(Id::new(INPUT_ID)));
            egui::Frame::new()
                .fill(colors.panel)
                .stroke(Stroke::new(
                    1.0,
                    if focused {
                        colors.accent.gamma_multiply(0.6)
                    } else {
                        colors.line
                    },
                ))
                .corner_radius(CornerRadius::same(255))
                .inner_margin(egui::Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("roll")
                                .monospace()
                                .size(12.0)
                                .color(colors.muted),
                        );
                        let edit = egui::TextEdit::singleline(&mut self.input)
                            .id(Id::new(INPUT_ID))
                            .hint_text(
                                RichText::new("2d6+3, adv d20+5, preset…")
                                    .color(colors.muted.gamma_multiply(0.75)),
                            )
                            .font(FontId::monospace(13.0))
                            .frame(false)
                            .desired_width(220.0)
                            .show(ui);
                        let enter =
                            edit.response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        let go = ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Roll").size(12.0).color(colors.muted),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Roll the expression");
                        if enter || go.clicked() {
                            let text = self.input.clone();
                            self.request_roll(&text);
                        }
                    });
                });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let size = vec2(92.0, 28.0);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                let hovered = response.hovered() || self.theme_open;
                let painter = ui.painter();
                painter.rect(
                    rect,
                    CornerRadius::same(255),
                    colors.panel,
                    Stroke::new(
                        1.0,
                        if hovered {
                            colors.accent.gamma_multiply(0.7)
                        } else {
                            colors.line
                        },
                    ),
                    StrokeKind::Inside,
                );
                let dot = |x: f32, c: [u8; 3]| {
                    painter.circle(
                        pos2(rect.left() + x, rect.center().y),
                        7.0,
                        rgb(c),
                        Stroke::new(2.0, colors.panel),
                    );
                };
                dot(16.0, self.settings.tray);
                dot(27.0, self.settings.dice);
                painter.text(
                    pos2(rect.left() + 42.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    "Theme",
                    FontId::proportional(13.0),
                    if hovered { colors.text } else { colors.muted },
                );
                if response.clicked() {
                    self.theme_open = !self.theme_open;
                }
                ui.ctx()
                    .data_mut(|d| d.insert_temp(Id::new("roll.theme.anchor"), rect));
            });
        });
    }

    fn theme_popup(&mut self, ctx: &egui::Context, colors: &Colors) {
        let anchor: Rect = ctx
            .data(|d| d.get_temp(Id::new("roll.theme.anchor")))
            .unwrap_or(Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 0.0)));
        let width = 330.0;
        let area =
            egui::Area::new(Id::new("roll.theme.panel"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos2(anchor.right() - width, anchor.bottom() + 8.0))
                .show(ctx, |ui| {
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
                        .show(ui, |ui| {
                            ui.set_width(width - 28.0);
                            ui.spacing_mut().item_spacing.y = 8.0;
                            heading(ui, "Appearance", colors);
                            ui.horizontal(|ui| {
                                for (label, light) in [("Dark", false), ("Light", true)] {
                                    let selected = self.settings.light == light;
                                    let button =
                                        egui::Button::new(RichText::new(label).color(
                                            if selected { colors.text } else { colors.muted },
                                        ))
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
                                        .min_size(vec2(126.0, 30.0));
                                    if ui.add(button).clicked() {
                                        self.settings.light = light;
                                    }
                                }
                            });
                            ui.add_space(4.0);
                            heading(ui, "Tray", colors);
                            swatches(ui, &TRAYS, &mut self.settings.tray, colors);
                            ui.add_space(4.0);
                            heading(ui, "Dice", colors);
                            swatches(ui, &DICE, &mut self.settings.dice, colors);
                            ui.add_space(4.0);
                            if ui
                                .add(
                                    egui::Label::new(
                                        RichText::new("Reset to defaults")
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

        let mut draws = Vec::new();
        let frame_placements;
        if let Some(anim) = &self.animation {
            let f = ((anim.started.elapsed().as_secs_f32() * physics::FPS) as usize)
                .min(anim.throw.frames.len().saturating_sub(1));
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
                "Pick a die below to roll",
                FontId::proportional(15.0),
                Color32::from_white_alpha(150),
            );
        }
        ui.allocate_rect(rim, Sense::hover());
    }

    fn history_panel(&mut self, ui: &mut egui::Ui, colors: &Colors) {
        ui.label(
            RichText::new("HISTORY")
                .size(11.0)
                .strong()
                .color(colors.muted),
        );
        ui.add_space(4.0);
        let mut again = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for entry in &self.history {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                let painter = ui.painter();
                painter.rect(
                    rect,
                    8.0,
                    if response.hovered() {
                        colors.panel_hi
                    } else {
                        colors.panel
                    },
                    Stroke::new(1.0, colors.line),
                    StrokeKind::Inside,
                );
                let total = entry.total.to_string();
                let galley =
                    painter.layout_no_wrap(total, FontId::proportional(14.0), colors.total);
                let total_x = rect.right() - 10.0 - galley.size().x;
                painter.galley(
                    pos2(total_x, rect.center().y - galley.size().y / 2.0),
                    galley,
                    colors.total,
                );
                let text_rect = Rect::from_min_max(
                    pos2(rect.left() + 10.0, rect.top()),
                    pos2(total_x - 8.0, rect.bottom()),
                );
                let mut job = egui::text::LayoutJob::single_section(
                    entry.expression.clone(),
                    egui::TextFormat::simple(FontId::monospace(12.0), colors.muted),
                );
                job.wrap = egui::text::TextWrapping::truncate_at_width(text_rect.width());
                let galley = painter.layout_job(job);
                painter.galley(
                    pos2(text_rect.left(), rect.center().y - galley.size().y / 2.0),
                    galley,
                    colors.muted,
                );
                if response
                    .on_hover_text(format!("Roll {} again", entry.input))
                    .clicked()
                {
                    again = Some(entry.input.clone());
                }
                ui.add_space(2.0);
            }
        });
        if let Some(text) = again {
            self.request_roll(&text);
        }
    }

    fn bottom_bar(&mut self, ui: &mut egui::Ui, colors: &Colors) {
        let buttons: [(&str, u32, String); 8] = [
            ("d4", 4, "d4".into()),
            ("d6", 6, "d6".into()),
            ("d8", 8, "d8".into()),
            ("d10", 10, "d10".into()),
            ("d12", 12, "d12".into()),
            ("d20", 20, "d20".into()),
            ("Adv", 20, "adv d20".into()),
            ("Dis", 20, "dis d20".into()),
        ];
        let width = ui.available_width();
        let button_w = ((width - 7.0 * 8.0 - 180.0) / 8.0).clamp(46.0, 72.0);
        ui.horizontal(|ui| {
            ui.set_min_height(78.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let shift = ui.input(|i| i.modifiers.shift);
                for (label, sides, expr) in buttons.iter().rev() {
                    let response = self.die_button(ui, label, *sides, button_w, colors);
                    let response = if expr.starts_with('d') {
                        response.on_hover_text(format!("Roll 1{expr} (shift-click for 2{expr})"))
                    } else {
                        response.on_hover_text(format!("Roll {expr}"))
                    };
                    if response.clicked() {
                        let text = if shift && expr.starts_with('d') {
                            format!("2{expr}")
                        } else {
                            expr.clone()
                        };
                        self.request_roll(&text);
                    }
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    self.result_view(ui, colors);
                });
            });
        });
    }

    fn die_button(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        sides: u32,
        width: f32,
        colors: &Colors,
    ) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(vec2(width, 78.0), Sense::click());
        let pressed = response.is_pointer_button_down_on();
        let rect = if pressed {
            rect.translate(vec2(0.0, 2.0))
        } else {
            rect
        };
        let painter = ui.painter();
        painter.rect_filled(
            rect.translate(vec2(0.0, if pressed { 1.0 } else { 3.0 })),
            14.0,
            colors.shadow,
        );
        painter.rect(
            rect,
            14.0,
            if response.hovered() {
                colors.panel_hi
            } else {
                colors.panel
            },
            Stroke::new(
                1.0,
                if response.hovered() {
                    colors.accent.gamma_multiply(0.7)
                } else {
                    colors.line
                },
            ),
            StrokeKind::Inside,
        );
        let icon =
            Rect::from_center_size(pos2(rect.center().x, rect.top() + 28.0), vec2(34.0, 34.0));
        draw_die_icon(painter, icon, sides, rgb(self.settings.dice));
        painter.text(
            pos2(rect.center().x, rect.bottom() - 17.0),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(13.0),
            colors.text,
        );
        response
    }

    fn result_view(&self, ui: &mut egui::Ui, colors: &Colors) {
        match &self.shown {
            Shown::Idle => {
                if self.animation.is_none() {
                    ui.label(
                        RichText::new("R rerolls · / types an expression")
                            .size(13.0)
                            .color(colors.muted),
                    );
                }
            }
            Shown::Error(message) => {
                ui.label(RichText::new(message).size(15.0).strong().color(colors.bad));
            }
            Shown::Result(rolled) => {
                ui.label(
                    RichText::new(rolled.roll.total.to_string())
                        .size(40.0)
                        .strong()
                        .color(colors.total),
                );
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&rolled.expression)
                                .monospace()
                                .size(12.0)
                                .color(colors.muted),
                        )
                        .truncate(),
                    );
                    ui.horizontal_wrapped(|ui| {
                        let several = rolled.roll.attempts.len() > 1;
                        for (i, attempt) in rolled.roll.attempts.iter().enumerate() {
                            if i > 0 {
                                ui.label(RichText::new("vs").size(12.0).color(colors.muted));
                            }
                            let lost = several && i != rolled.roll.chosen;
                            for die in &attempt.dice {
                                let mut text =
                                    RichText::new(die.value.to_string()).monospace().size(13.0);
                                text = if die.kept && !lost {
                                    text.color(colors.text)
                                } else {
                                    text.color(colors.muted.gamma_multiply(0.8))
                                };
                                if !die.kept {
                                    text = text.strikethrough();
                                }
                                egui::Frame::new()
                                    .fill(colors.chip)
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(egui::Margin::symmetric(4, 0))
                                    .show(ui, |ui| {
                                        ui.label(text).on_hover_text(format!("d{}", die.sides))
                                    });
                            }
                        }
                        if rolled.flat_bonus != 0 {
                            let sign = if rolled.flat_bonus > 0 { "+" } else { "−" };
                            ui.label(
                                RichText::new(format!("{sign} {}", rolled.flat_bonus.abs()))
                                    .monospace()
                                    .size(13.0)
                                    .color(colors.text),
                            );
                        }
                    });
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
                    if !notes.is_empty() {
                        ui.label(
                            RichText::new(notes.join(" · "))
                                .size(11.0)
                                .color(colors.muted),
                        );
                    }
                });
            }
        }
    }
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

/// Black or white, whichever reads better on `c`.
fn ink_for(c: [u8; 3]) -> [u8; 3] {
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
    fn light_theme_panel_and_narrow_window_render() {
        let ctx = egui::Context::default();
        let mut app = app(Some("d4+d10+d12+d20"));
        app.settings.light = true;
        app.theme_open = true;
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
