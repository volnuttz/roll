//! TUI state: prompt and dice pool, roll queue, throw animation, result and
//! history.
//!
//! Works like the `--gui` window: every roll goes through the same
//! `roll_quiet()` and is thrown with the same physics, then drawn as ASCII.

use super::ascii3d::{self, DieView};
use super::theme::Settings;
use crate::shared::odds::OddsCache;
use crate::shared::palette::{DICE, TRAYS, natural_rgb, natural_ring_rgb};
use crate::shared::pool;
use crate::shared::session::{Natural, Rolled, roll_quiet, summary};
use crate::shared::sim::geometry::{DRAWABLE_SIDES, DieModel, Faces};
use crate::shared::sim::physics::{self, Placement, Throw};
use rand::rngs::StdRng;
use roll::Modifier;
use std::collections::{HashMap, VecDeque};
use std::time::Instant;

const MAX_HISTORY: usize = 50;
/// How long a natural 20 or 1 pulses before its glow settles.
pub const PULSE_SECONDS: f32 = 1.6;

/// Where key presses go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// Shortcuts build and throw dice.
    Tray,
    /// Typing an expression.
    Input,
}

/// A die lying on (or flying over) the tray.
pub struct TableDie {
    pub sides: u32,
    pub values: Vec<u32>,
    pub counts: bool,
    pub faces: Faces,
    /// Glows once the dice settle.
    pub natural: Option<Natural>,
}

pub struct Animation {
    pub rolled: Rolled,
    pub dice: Vec<TableDie>,
    pub throw: Throw,
    pub scale: f32,
    pub started: Instant,
}

pub enum Shown {
    Idle,
    Result(Rolled),
    Error(String),
}

pub struct HistoryEntry {
    pub input: String,
    pub expression: String,
    pub total: i64,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "independent UI flags, not a state machine"
)]
pub struct App {
    rng: StdRng,
    models: HashMap<u32, DieModel>,
    pub settings: Settings,
    pub focus: Focus,
    /// The prompt: a typed expression or a pool of dice built with shortcuts.
    pub input: String,
    /// The prompt still holds the last roll, so the next die starts a new pool.
    pub fresh: bool,
    /// Byte offset of the cursor in `input`.
    pub cursor: usize,
    /// The whole input is selected: typing replaces it.
    pub selected: bool,
    input_history: Vec<String>,
    input_history_idx: Option<usize>,
    last: Option<String>,
    queue: VecDeque<String>,
    pub animation: Option<Animation>,
    pub table: Vec<(TableDie, Placement)>,
    pub table_scale: f32,
    pub shown: Shown,
    /// Newest first.
    pub history: Vec<HistoryEntry>,
    pub history_open: bool,
    pub history_selected: Option<usize>,
    /// Size of the felt in cells, which sets the shape of the throw.
    pub tray_cells: (u16, u16),
    /// Last mouse position, for hover highlights.
    pub hover: Option<(u16, u16)>,
    /// Terminal summary of each roll, printed after the TUI closes.
    pub log: Vec<String>,
    pub should_quit: bool,
    /// Odds of the prompt, worked out when it changes.
    pub odds: OddsCache,
    /// The total to beat for the odds in the prompt row, set with `[` and `]`.
    pub target: Option<i64>,
    /// When the last result landed, for the natural 20 and 1 effects.
    pub settled: Option<Instant>,
}

impl App {
    /// `initial` is rolled on the first [`App::advance`].
    pub fn new(initial: Option<&str>, rng: StdRng) -> Self {
        let models = DRAWABLE_SIDES
            .iter()
            .filter_map(|&s| DieModel::new(s).map(|m| (s, m)))
            .collect();
        let mut app = Self {
            rng,
            models,
            settings: Settings::default(),
            focus: Focus::Tray,
            input: String::new(),
            fresh: true,
            cursor: 0,
            selected: false,
            input_history: Vec::new(),
            input_history_idx: None,
            last: None,
            queue: VecDeque::new(),
            animation: None,
            table: Vec::new(),
            table_scale: 1.0,
            shown: Shown::Idle,
            history: Vec::new(),
            history_open: false,
            history_selected: None,
            tray_cells: (72, 20),
            hover: None,
            log: Vec::new(),
            should_quit: false,
            odds: OddsCache::default(),
            target: None,
            settled: None,
        };
        if let Some(text) = initial.map(str::trim).filter(|t| !t.is_empty()) {
            app.request_roll(text);
        }
        app
    }

    // ── Rolling ──────────────────────────────────────────────────────────────

    /// Queue a roll; it starts once the tray is free. The prompt shows it.
    pub fn request_roll(&mut self, text: &str) {
        let text = text.trim();
        if !text.is_empty() {
            self.last = Some(text.to_string());
            self.queue.push_back(text.to_string());
            self.input = text.to_string();
            self.cursor = self.input.len();
            self.selected = false;
            self.fresh = true;
        }
    }

    /// Throw what the prompt holds.
    pub fn submit_input(&mut self) {
        let text = self.input.trim().to_string();
        if text.is_empty() {
            return;
        }
        if self.input_history.last() != Some(&text) {
            self.input_history.push(text.clone());
        }
        self.input_history_idx = None;
        self.selected = false;
        self.request_roll(&text);
        self.focus = Focus::Tray;
    }

    pub fn reroll(&mut self) {
        if let Some(last) = self.last.clone() {
            self.request_roll(&last);
        }
    }

    pub fn roll_history_entry(&mut self, index: usize) {
        if let Some(entry) = self.history.get(index) {
            let input = entry.input.clone();
            self.request_roll(&input);
        }
    }

    pub fn is_busy(&self) -> bool {
        self.animation.is_some() || !self.queue.is_empty() || self.pulsing()
    }

    /// The natural 20 or 1 of the result on show, and seconds since it landed.
    pub fn natural_effect(&self) -> Option<(Natural, f32)> {
        if self.animation.is_some() {
            return None;
        }
        let Shown::Result(rolled) = &self.shown else {
            return None;
        };
        Some((rolled.natural?, self.settled?.elapsed().as_secs_f32()))
    }

    /// A natural 20 or 1 has just landed and still pulses.
    pub fn pulsing(&self) -> bool {
        self.natural_effect()
            .is_some_and(|(_, t)| t < PULSE_SECONDS)
    }

    /// The colour of a natural 20 or 1 in the current mode.
    pub fn natural_rgb(&self, natural: Natural) -> [u8; 3] {
        natural_rgb(natural == Natural::Twenty, self.settings.light)
    }

    /// Raise or lower the target; the first nudge starts at the average.
    pub fn nudge_target(&mut self, delta: i64) {
        self.target = Some(self.odds.nudge(&self.input, self.target, delta));
    }

    pub fn clear_target(&mut self) {
        self.target = None;
    }

    /// Finish a throw that has played out and start the next queued roll.
    pub fn advance(&mut self) {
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
        match roll_quiet(&text, &mut self.rng) {
            Err(error) => self.shown = Shown::Error(error.to_string()),
            Ok(rolled) => {
                self.log.push(summary(&rolled));
                if rolled.thrown.is_empty() {
                    self.table.clear();
                    self.finish(rolled);
                } else {
                    self.start_animation(rolled);
                }
            }
        }
    }

    fn start_animation(&mut self, rolled: Rolled) {
        let (cols, rows) = self.tray_cells;
        let half = ascii3d::half_extent(cols, rows) * 0.94;
        let scale = die_scale(rolled.thrown.len(), half);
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
        self.history_selected = self
            .history_selected
            .map(|i| (i + 1).min(self.history.len() - 1));
        self.shown = Shown::Result(rolled);
    }

    /// The dice to draw this frame.
    pub fn dice_views(&self) -> Vec<DieView<'_>> {
        if let Some(anim) = &self.animation {
            let f = current_frame(anim).min(anim.throw.frames.len().saturating_sub(1));
            let Some(frame) = anim.throw.frames.get(f) else {
                return Vec::new();
            };
            anim.dice
                .iter()
                .zip(frame)
                .filter_map(|(die, placement)| {
                    Some(DieView {
                        model: self.models.get(&die.sides)?,
                        values: &die.values,
                        placement: *placement,
                        scale: anim.scale,
                        tint: 1.0,
                        faces: die.faces,
                        glow: None,
                    })
                })
                .collect()
        } else {
            let effect = self.natural_effect();
            let strength = effect.map_or(0.0, |(_, t)| {
                if t < PULSE_SECONDS {
                    // Blink a few times, then settle.
                    if f32::fract(t * 3.0) < 0.5 { 1.0 } else { 0.45 }
                } else {
                    0.7
                }
            });
            self.table
                .iter()
                .filter_map(|(die, placement)| {
                    Some(DieView {
                        model: self.models.get(&die.sides)?,
                        values: &die.values,
                        placement: *placement,
                        scale: self.table_scale,
                        tint: if die.counts { 1.0 } else { 0.5 },
                        faces: die.faces,
                        glow: effect
                            .and(die.natural)
                            .map(|n| (natural_ring_rgb(n == Natural::Twenty), strength)),
                    })
                })
                .collect()
        }
    }

    /// The number to show while the dice tumble.
    pub fn tumbling_total(&self) -> Option<i64> {
        let anim = self.animation.as_ref()?;
        Some(pool::tumbling_total(
            anim.rolled.range,
            anim.rolled.roll.total,
            current_frame(anim),
            anim.throw.frames.len(),
        ))
    }

    pub fn palette(&self) -> ascii3d::Palette {
        ascii3d::Palette {
            tray: self.settings.tray_rgb(),
            dice: self.settings.dice_rgb(),
            ink: self.settings.ink_rgb(),
        }
    }

    // ── Focus ────────────────────────────────────────────────────────────────

    /// Start typing, with the current text selected.
    pub fn focus_input(&mut self) {
        self.focus = Focus::Input;
        self.cursor = self.input.len();
        self.selected = !self.input.is_empty();
    }

    /// Drop the selection; with `replace`, delete the selected text first.
    fn take_selection(&mut self, replace: bool) -> bool {
        let was = std::mem::take(&mut self.selected);
        if was && replace {
            self.clear_input();
        }
        was
    }

    // ── Dice pool ────────────────────────────────────────────────────────────

    /// The pool being built, or nothing if the prompt holds the last roll.
    fn pool_base(&self) -> &str {
        if self.fresh { "" } else { &self.input }
    }

    fn set_pool(&mut self, text: String) {
        self.input = text;
        self.cursor = self.input.len();
        self.selected = false;
        self.fresh = false;
        self.input_history_idx = None;
    }

    /// A pool is waiting to be thrown.
    pub fn pending(&self) -> bool {
        !self.fresh && !self.input.trim().is_empty()
    }

    pub fn add_die(&mut self, sides: u32, count: u32) {
        self.set_pool(pool::add_die(self.pool_base(), sides, count));
    }

    pub fn remove_die(&mut self) {
        self.set_pool(pool::remove_die(self.pool_base()));
    }

    pub fn toggle_modifier(&mut self, modifier: Modifier) {
        self.set_pool(pool::toggle_modifier(self.pool_base(), modifier));
    }

    pub fn add_bonus(&mut self, delta: i64) {
        self.set_pool(pool::add_bonus(self.pool_base(), delta));
    }

    /// Empty the prompt.
    pub fn clear_pool(&mut self) {
        self.clear_input();
        self.fresh = true;
    }

    // ── Theme ────────────────────────────────────────────────────────────────

    pub fn toggle_light(&mut self) {
        self.settings.light = !self.settings.light;
    }

    pub fn next_tray(&mut self) {
        self.settings.tray = (self.settings.tray + 1) % TRAYS.len();
    }

    pub fn next_dice(&mut self) {
        self.settings.dice = (self.settings.dice + 1) % DICE.len();
    }

    pub fn toggle_history(&mut self) {
        self.history_open = !self.history_open;
        if !self.history_open {
            self.history_selected = None;
        }
    }

    // ── History selection ────────────────────────────────────────────────────

    /// Select the next or previous entry, opening the panel.
    pub fn history_move(&mut self, delta: isize) {
        self.history_open = true;
        if self.history.is_empty() {
            return;
        }
        self.history_selected = Some(match self.history_selected {
            None => 0,
            Some(i) => i.saturating_add_signed(delta).min(self.history.len() - 1),
        });
    }

    // ── Input editing ────────────────────────────────────────────────────────

    pub fn insert_char(&mut self, c: char) {
        self.fresh = false;
        self.take_selection(true);
        self.input.insert(self.cursor, c);
        self.cursor += c.len_utf8();
    }

    pub fn delete_char_before(&mut self) {
        self.fresh = false;
        if self.take_selection(true) {
            return;
        }
        if let Some((i, _)) = self.input[..self.cursor].char_indices().last() {
            self.input.remove(i);
            self.cursor = i;
        }
    }

    pub fn delete_char_after(&mut self) {
        self.fresh = false;
        if self.take_selection(true) {
            return;
        }
        if self.cursor < self.input.len() {
            self.input.remove(self.cursor);
        }
    }

    pub fn move_cursor_left(&mut self) {
        self.take_selection(false);
        if let Some((i, _)) = self.input[..self.cursor].char_indices().last() {
            self.cursor = i;
        }
    }

    pub fn move_cursor_right(&mut self) {
        self.take_selection(false);
        if let Some(c) = self.input[self.cursor..].chars().next() {
            self.cursor += c.len_utf8();
        }
    }

    pub fn move_cursor_home(&mut self) {
        self.take_selection(false);
        self.cursor = 0;
    }

    pub fn move_cursor_end(&mut self) {
        self.take_selection(false);
        self.cursor = self.input.len();
    }

    pub fn clear_input(&mut self) {
        self.selected = false;
        self.input.clear();
        self.cursor = 0;
    }

    pub fn input_history_up(&mut self) {
        if self.input_history.is_empty() {
            return;
        }
        let idx = match self.input_history_idx {
            None => self.input_history.len() - 1,
            Some(0) => return,
            Some(i) => i - 1,
        };
        self.selected = false;
        self.input_history_idx = Some(idx);
        self.input.clone_from(&self.input_history[idx]);
        self.cursor = self.input.len();
    }

    pub fn input_history_down(&mut self) {
        let Some(idx) = self.input_history_idx else {
            return;
        };
        if idx + 1 >= self.input_history.len() {
            self.input_history_idx = None;
            self.clear_input();
        } else {
            self.input_history_idx = Some(idx + 1);
            self.input.clone_from(&self.input_history[idx + 1]);
            self.cursor = self.input.len();
        }
    }
}

/// Size of the dice for a throw of `count` dice: smaller as there are more,
/// and small enough that the physics can line them all up inside the walls.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "dice counts and terminal sizes are small"
)]
fn die_scale(count: usize, half: rapier3d::glamx::Vec2) -> f32 {
    let mut scale = 0.9 * (8.0 / count.max(8) as f32).powf(0.35);
    for _ in 0..20 {
        // Mirrors the starting grid in `physics::throw`.
        let spacing = scale * 2.3;
        let rows = ((half.y * 1.4) / spacing).floor().max(1.0) as usize;
        let cols = count.div_ceil(rows).max(1);
        if (cols - 1) as f32 * spacing + scale * 3.0 <= half.x * 2.0 {
            break;
        }
        scale *= 0.9;
    }
    scale
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "elapsed time is positive and a throw lasts seconds"
)]
fn current_frame(anim: &Animation) -> usize {
    (anim.started.elapsed().as_secs_f32() * physics::FPS) as usize
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rand::SeedableRng;
    use std::time::Duration;

    pub(crate) fn app(initial: Option<&str>) -> App {
        App::new(initial, StdRng::seed_from_u64(9))
    }

    /// Jump an in-flight throw to its last recorded frame.
    pub(crate) fn skip_animation(app: &mut App) {
        if let Some(anim) = &mut app.animation {
            #[expect(clippy::cast_precision_loss, reason = "a few hundred frames")]
            let long = Duration::from_secs_f32(anim.throw.frames.len() as f32 / physics::FPS + 1.0);
            anim.started = Instant::now().checked_sub(long).unwrap_or(anim.started);
        }
    }

    #[test]
    fn initial_roll_animates_then_shows_the_result() {
        let mut app = app(Some("2d6+3"));
        assert_eq!(app.input, "2d6+3");
        app.advance();
        assert!(app.animation.is_some());
        assert_eq!(app.dice_views().len(), 2);
        assert!(matches!(app.shown, Shown::Idle));
        skip_animation(&mut app);
        app.advance();
        assert!(app.animation.is_none());
        let Shown::Result(rolled) = &app.shown else {
            panic!("no result");
        };
        assert!((5..=15).contains(&rolled.roll.total));
        assert_eq!(app.table.len(), 2);
        assert_eq!(app.history.len(), 1);
        assert_eq!(app.log.len(), 1);
        assert!(app.log[0].starts_with("2d6+3 => "));
    }

    #[test]
    fn advantage_dims_the_losing_die() {
        let mut app = app(None);
        app.request_roll("adv d20");
        app.advance();
        skip_animation(&mut app);
        app.advance();
        let views = app.dice_views();
        assert_eq!(views.len(), 2);
        assert_eq!(views.iter().filter(|v| v.tint < 1.0).count(), 1);
    }

    #[test]
    fn a_d100_is_thrown_as_two_d10s() {
        let mut app = app(Some("d100"));
        app.advance();
        assert!(app.animation.is_some());
        skip_animation(&mut app);
        app.advance();
        let views = app.dice_views();
        assert_eq!(views.len(), 2);
        assert_eq!(views[0].faces, Faces::Tens);
        assert_eq!(views[1].faces, Faces::Plain);
        assert!(views.iter().all(|v| v.model.sides == 10));
        let Shown::Result(rolled) = &app.shown else {
            panic!("no result");
        };
        assert!(rolled.hidden_sides.is_empty());
    }

    #[test]
    fn the_target_starts_at_the_average() {
        let mut app = app(None);
        app.add_die(6, 3);
        app.nudge_target(-1);
        assert_eq!(app.target, Some(11));
        app.nudge_target(-1);
        assert_eq!(app.target, Some(10));
        app.clear_target();
        assert_eq!(app.target, None);
    }

    #[test]
    fn errors_and_undrawable_dice() {
        let mut app = app(None);
        app.request_roll("2x9");
        app.advance();
        assert!(matches!(app.shown, Shown::Error(_)));
        assert!(app.history.is_empty());

        app.request_roll("d20+5");
        app.advance();
        skip_animation(&mut app);
        app.advance();
        assert!(matches!(&app.shown, Shown::Result(r) if r.expression == "1d20+5"));

        app.request_roll("1d3");
        app.advance();
        assert!(app.animation.is_none());
        assert!(app.table.is_empty());
        assert_eq!(app.history[0].expression, "1d3");
    }

    #[test]
    fn rolls_queue_and_history_is_capped() {
        let mut app = app(None);
        for _ in 0..55 {
            app.request_roll("1d3");
        }
        assert!(app.is_busy());
        for _ in 0..55 {
            app.advance();
        }
        assert!(!app.is_busy());
        assert_eq!(app.history.len(), MAX_HISTORY);
        app.reroll();
        app.advance();
        assert_eq!(app.log.len(), 56);
    }

    #[test]
    fn many_dice_fit_a_small_tray() {
        let half = ascii3d::half_extent(52, 11) * 0.94;
        assert!(die_scale(30, half) < die_scale(8, half));
        let mut app = app(None);
        app.tray_cells = (52, 11);
        app.request_roll("30d6");
        app.advance();
        skip_animation(&mut app);
        app.advance();
        assert_eq!(app.table.len(), 30);
        for (_, placement) in &app.table {
            assert!(placement.position.x.abs() < half.x + 0.5);
            assert!(placement.position.y.abs() < half.y + 0.5);
        }
    }

    #[test]
    fn input_editing_and_history() {
        let mut app = app(None);
        app.focus_input();
        for c in "d20+1".chars() {
            app.insert_char(c);
        }
        app.move_cursor_left();
        app.delete_char_before();
        assert_eq!(app.input, "d201");
        app.move_cursor_home();
        app.delete_char_after();
        app.move_cursor_end();
        app.insert_char('!');
        assert_eq!(app.input, "201!");
        app.clear_input();
        app.insert_char('d');
        app.insert_char('6');
        app.submit_input();
        assert_eq!(app.focus, Focus::Tray);
        app.clear_input();
        app.input_history_up();
        assert_eq!(app.input, "d6");
        app.input_history_down();
        assert_eq!(app.input, "");
    }

    #[test]
    fn typing_replaces_the_previous_expression() {
        let mut app = app(Some("2d6+1"));
        app.focus_input();
        assert!(app.selected);
        app.insert_char('d');
        assert_eq!(app.input, "d");
        app.submit_input();
        app.focus_input();
        app.move_cursor_left();
        app.insert_char('4');
        assert_eq!(app.input, "4d");
        app.focus_input();
        app.delete_char_before();
        assert_eq!(app.input, "");
    }

    #[test]
    fn shortcuts_build_a_pool_and_a_roll_starts_a_new_one() {
        let mut app = app(None);
        app.add_die(6, 1);
        app.add_die(6, 2);
        app.add_die(20, 1);
        app.add_bonus(2);
        assert_eq!(app.input, "3d6+d20+2");
        assert!(app.pending());
        app.remove_die();
        assert_eq!(app.input, "3d6+2");
        app.submit_input();
        assert!(!app.pending());
        assert_eq!(app.input, "3d6+2");
        app.toggle_modifier(Modifier::Advantage);
        assert_eq!(app.input, "adv d20");
        app.clear_pool();
        assert!(app.input.is_empty() && !app.pending());
    }

    #[test]
    fn the_total_tumbles_then_lands() {
        let mut app = app(Some("4d6"));
        assert!(app.tumbling_total().is_none());
        app.advance();
        let value = app.tumbling_total().unwrap();
        assert!((4..=24).contains(&value));
        skip_animation(&mut app);
        app.advance();
        assert!(app.tumbling_total().is_none());
    }

    #[test]
    fn theme_shortcuts_cycle_colours() {
        let mut app = app(None);
        app.toggle_light();
        assert!(app.settings.light);
        for _ in 0..TRAYS.len() {
            app.next_tray();
        }
        assert_eq!(app.settings.tray, 0);
        app.next_dice();
        assert_eq!(app.settings.dice, 1);
        app.history_move(1);
        assert!(app.history_open);
        app.toggle_history();
        assert!(!app.history_open && app.history_selected.is_none());
    }
}
