//! Drawing: the top bar and prompt, the tray, the centred result, the dice
//! buttons, and the history and theme panels.

use super::theme::{Colors, Settings, apply_style, rgb};
use super::{BUTTONS, DiceApp, INPUT_ID, Rolled, Shown, current_frame};
use crate::gui::render::{self, DieDraw, TrayScene};
use crate::shared::palette::{DICE, TRAYS, ink_for, natural_rgb, natural_ring_rgb};
use crate::shared::pool;
use crate::shared::session::Natural;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Key, Layout, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, pos2, vec2,
};
use rapier3d::glamx::Vec3;

const TRAY_CORNER: f32 = 10.0;
/// How long a natural 20 or 1 pulses before its glow settles.
const PULSE_SECONDS: f32 = 1.6;

impl DiceApp {
    /// Lay out one frame and advance the roll queue.
    pub(super) fn ui(&mut self, ctx: &egui::Context) {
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
        let pulsing = self
            .natural_effect()
            .is_some_and(|(_, t)| t < PULSE_SECONDS);
        if self.animation.is_some() || !self.queue.is_empty() || pulsing {
            ctx.request_repaint();
        }
    }

    /// The natural 20 or 1 of the result on show, and seconds since it landed.
    pub(super) fn natural_effect(&self) -> Option<(Natural, f32)> {
        if self.animation.is_some() {
            return None;
        }
        let Shown::Result(rolled) = &self.shown else {
            return None;
        };
        let natural = rolled.natural?;
        Some((natural, self.settled?.elapsed().as_secs_f32()))
    }

    fn natural_color(&self, natural: Natural) -> Color32 {
        rgb(natural_rgb(natural == Natural::Twenty, self.settings.light))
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
            self.prompt_odds(ui, &edit, colors);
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
                            Stroke::new(1.5_f32, colors.bg),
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
                            Stroke::new(1.5_f32, ink),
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

    /// The prompt's odds, right-aligned in the text field when they fit
    /// beside the text.
    fn prompt_odds(&self, ui: &egui::Ui, edit: &egui::text_edit::TextEditOutput, colors: &Colors) {
        let Some(odds) = self.odds.summary(&self.input, self.target) else {
            return;
        };
        let galley = ui
            .painter()
            .layout_no_wrap(odds, FontId::proportional(12.0), colors.muted);
        let rect = edit.response.rect;
        let typed = if self.input.is_empty() {
            0.0
        } else {
            edit.galley.size().x
        };
        if typed + 24.0 + galley.size().x <= rect.width() {
            let at = pos2(
                rect.right() - galley.size().x,
                rect.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(at, galley, colors.muted);
        }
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
                                    1.0_f32,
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
            Stroke::new(2.0_f32, colors.rim_hi),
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
                        faces: die.faces,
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
                        faces: die.faces,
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
        self.glow(ui.painter(), inner);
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

    /// A ring around each d20 that counts and rolled a 20 (gold) or a 1
    /// (blue): it pulses when the dice land, then stays lit.
    fn glow(&self, painter: &egui::Painter, felt: Rect) {
        let Some((_, t)) = self.natural_effect() else {
            return;
        };
        let size = [felt.width(), felt.height()];
        let at = |p: Vec3| {
            let [x, y] = render::project(size, p);
            pos2(felt.left() + x, felt.top() + y)
        };
        let pulse = if t < PULSE_SECONDS {
            let fade = 1.0 - t / PULSE_SECONDS;
            0.6 + 0.4 * fade * (t * std::f32::consts::TAU * 1.5).cos().abs()
        } else {
            0.6
        };
        for (die, placement) in &self.table {
            let Some(natural) = die.natural else {
                continue;
            };
            let color = rgb(natural_ring_rgb(natural == Natural::Twenty));
            let center = at(placement.position);
            let edge = at(placement.position + Vec3::X * self.table_scale * 1.15);
            let radius = (edge.x - center.x).abs().max(8.0) * (1.0 + 0.08 * pulse);
            // A dark edge under the ring keeps it readable on any tray colour.
            painter.circle_stroke(
                center,
                radius,
                Stroke::new(5.0_f32, Color32::BLACK.gamma_multiply(0.4 * pulse)),
            );
            for (grow, width, alpha) in [
                (0.0, 2.5_f32, 0.9),
                (4.0, 4.0_f32, 0.35),
                (9.0, 6.0_f32, 0.15),
            ] {
                painter.circle_stroke(
                    center,
                    radius + grow,
                    Stroke::new(width, color.gamma_multiply(alpha * pulse)),
                );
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
                    "R again · [ ] target · H history · T theme · / type",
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
                let effect = self.natural_effect();
                let (big, total_color) = match effect {
                    Some((natural, t)) => {
                        // Pop when the dice land, then settle at full size.
                        let pop = (1.0 - t / 0.45).clamp(0.0, 1.0);
                        (
                            FontId::proportional(40.0 * (1.0 + 0.3 * pop * pop)),
                            self.natural_color(natural),
                        )
                    }
                    None => (big, colors.total),
                };
                let total = painter.layout_no_wrap(rolled.roll.total.to_string(), big, total_color);
                let mut job = egui::text::LayoutJob::single_section(
                    rolled.expression.clone(),
                    egui::TextFormat::simple(FontId::monospace(12.0), colors.muted),
                );
                if let Some((natural, _)) = effect {
                    job.append(
                        natural.label(),
                        12.0,
                        egui::TextFormat::simple(
                            FontId::proportional(12.0),
                            self.natural_color(natural),
                        ),
                    );
                }
                let expression = painter.layout_job(job);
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
                    total_color,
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
                format.strikethrough = Stroke::new(1.0_f32, colors.muted);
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
    let mut notes: Vec<String> = rolled.luck.iter().cloned().collect();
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
        .stroke(Stroke::new(1.0_f32, colors.line))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(14)
        .shadow(egui::Shadow {
            offset: [0, 10],
            blur: 30,
            spread: 0,
            color: Color32::from_black_alpha(110),
        })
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
                Stroke::new(2.0_f32, if selected { colors.accent } else { colors.line }),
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
                Stroke::new(2.0_f32, colors.accent),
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
    let edge = Stroke::new(1.5_f32, ink);
    let thin = Stroke::new(1.0_f32, ink.gamma_multiply(0.7));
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
