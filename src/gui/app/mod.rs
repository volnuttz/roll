//! The egui application: prompt, tray, result, dice buttons, and the history
//! and theme panels that open over the tray.
//!
//! Kept minimal: the tray fills the window, the total sits centred below it,
//! and one flat row of buttons builds a pool of dice that Space throws.
//!
//! Split like the TUI: this module holds the state and its transitions,
//! `event` the keyboard, `ui` the drawing and `theme` the colours.

mod event;
#[cfg(test)]
mod tests;
mod theme;
mod ui;

use super::StartError;
use super::render::{self, GlyphAtlas, Palette};
use crate::shared::odds::OddsCache;
use crate::shared::palette::ink_for;
use crate::shared::pool;
use crate::shared::session::{Natural, Rolled, roll_input};
use crate::shared::sim::geometry::{DRAWABLE_SIDES, DieModel, Faces};
use crate::shared::sim::physics::{self, Placement, Throw};
use eframe::egui::{self, Rect, Vec2, vec2};
use roll::Modifier;
use std::collections::{HashMap, VecDeque};
use std::time::Instant;
use theme::Settings;

const SETTINGS_KEY: &str = "roll.theme";
const INPUT_ID: &str = "roll.expression";
const MAX_HISTORY: usize = 50;

/// A die lying on (or flying over) the tray.
struct TableDie {
    sides: u32,
    values: Vec<u32>,
    counts: bool,
    faces: Faces,
    /// Glows once the dice settle.
    natural: Option<Natural>,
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
    /// Odds of the prompt, worked out when it changes.
    odds: OddsCache,
    /// The total to beat for the odds under the prompt, set with `[` and `]`.
    target: Option<i64>,
    /// When the last result landed, for the natural 20 and 1 effects.
    settled: Option<Instant>,
}

impl DiceApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        initial: Option<String>,
    ) -> Result<Self, StartError> {
        let render_state = cc
            .wgpu_render_state
            .as_ref()
            .ok_or(StartError::NoRenderer)?;
        let atlas = default_atlas()?;
        render::install(render_state, &atlas);
        let settings = cc
            .storage
            .and_then(|s| eframe::get_value::<Settings>(s, SETTINGS_KEY))
            .unwrap_or_default();
        Ok(Self::with_atlas(atlas, settings, initial))
    }

    /// Everything but the GPU setup, so tests can drive the UI headless.
    fn with_atlas(atlas: GlyphAtlas, settings: Settings, initial: Option<String>) -> Self {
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
            odds: OddsCache::default(),
            target: None,
            settled: None,
        }
    }

    /// Raise or lower the target; the first nudge starts at the average.
    fn nudge_target(&mut self, delta: i64) {
        self.target = Some(self.odds.nudge(&self.input, self.target, delta));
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
        match roll_input(&text, &mut self.rng) {
            Err(error) => self.shown = Shown::Error(error.to_string()),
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
        #[expect(clippy::cast_precision_loss, reason = "at most 30 dice")]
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
                faces: t.faces,
                natural: t.natural,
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
        self.history.truncate(MAX_HISTORY);
        self.settled = Some(Instant::now());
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

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "elapsed time is positive and a throw lasts seconds"
)]
fn current_frame(anim: &Animation) -> usize {
    (anim.started.elapsed().as_secs_f32() * physics::FPS) as usize
}

/// Rasterize die labels with egui's bundled proportional font.
fn default_atlas() -> Result<GlyphAtlas, StartError> {
    let fonts = egui::FontDefinitions::default();
    let font = fonts
        .font_data
        .get("Ubuntu-Light")
        .ok_or(StartError::MissingFont)?;
    GlyphAtlas::new(&font.font).map_err(StartError::InvalidFont)
}
