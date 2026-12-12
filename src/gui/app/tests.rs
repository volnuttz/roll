use super::*;
use crate::shared::palette::DICE;
use crate::shared::sim::geometry::Faces;
use eframe::egui::{Id, Key, Pos2};
use std::time::Duration;

fn app(initial: Option<&str>) -> DiceApp {
    let atlas = default_atlas().expect("bundled font rasterizes");
    DiceApp::with_atlas(atlas, Settings::default(), initial.map(str::to_string))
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
        #[expect(clippy::cast_precision_loss, reason = "a few hundred frames")]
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
fn bad_input_shows_an_error_and_input_is_trimmed() {
    let ctx = egui::Context::default();
    let mut app = app(Some("not dice"));
    frame(&mut app, &ctx, 960.0, Vec::new());
    assert!(matches!(app.shown, Shown::Error(_)));
    frame(&mut app, &ctx, 960.0, Vec::new());

    app.request_roll("  d20+5 ");
    frame(&mut app, &ctx, 960.0, Vec::new());
    skip_animation(&mut app);
    frame(&mut app, &ctx, 960.0, Vec::new());
    assert!(matches!(app.shown, Shown::Result(_)));
    assert_eq!(app.last.as_deref(), Some("d20+5"));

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

#[test]
fn brackets_set_a_target_and_x_clears_it() {
    let ctx = egui::Context::default();
    let mut app = app(None);
    frame(&mut app, &ctx, 960.0, vec![key(Key::Num6)]);
    frame(&mut app, &ctx, 960.0, vec![key(Key::CloseBracket)]);
    assert_eq!(app.target, Some(11));
    frame(
        &mut app,
        &ctx,
        960.0,
        vec![
            key(Key::CloseBracket),
            key(Key::OpenBracket),
            key(Key::OpenBracket),
        ],
    );
    assert_eq!(app.target, Some(10));
    assert_eq!(
        app.odds.summary(&app.input, app.target).unwrap(),
        "1–20 · avg 10.5 · ≥10 55%"
    );
    frame(&mut app, &ctx, 960.0, vec![key(Key::X)]);
    assert_eq!(app.target, None);
}

#[test]
fn a_d100_lands_as_tens_and_units() {
    let ctx = egui::Context::default();
    let mut app = app(Some("d100"));
    frame(&mut app, &ctx, 960.0, Vec::new());
    skip_animation(&mut app);
    frame(&mut app, &ctx, 960.0, Vec::new());
    let faces: Vec<Faces> = app.table.iter().map(|(d, _)| d.faces).collect();
    assert_eq!(faces, [Faces::Tens, Faces::Plain]);
    assert!(app.table.iter().all(|(d, _)| d.sides == 10));
    let Shown::Result(rolled) = &app.shown else {
        panic!("expected a result");
    };
    assert!(rolled.hidden_sides.is_empty());
    assert!(rolled.luck.is_some());
}

#[test]
fn a_natural_one_glows_and_pulses() {
    let ctx = egui::Context::default();
    for _ in 0..400 {
        let mut app = app(Some("d20"));
        frame(&mut app, &ctx, 960.0, Vec::new());
        skip_animation(&mut app);
        frame(&mut app, &ctx, 960.0, Vec::new());
        let Some((natural, t)) = app.natural_effect() else {
            continue;
        };
        assert!(t < 1.0);
        assert_eq!(app.table[0].0.natural, Some(natural));
        // Drawing the pulse and the steady glow both work headless.
        frame(&mut app, &ctx, 960.0, Vec::new());
        app.settled = Instant::now().checked_sub(Duration::from_secs(5));
        frame(&mut app, &ctx, 960.0, Vec::new());
        return;
    }
    panic!("no natural 20 or 1 in 400 rolls");
}
