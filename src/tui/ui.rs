//! Rendering: an ASCII version of the `--gui` window.
//!
//! Minimal on purpose: a borderless prompt, the tray, the total and one row of
//! dice buttons. Everything else (history, theme) is a key or a small glyph.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, BorderType, Clear, Widget};

use super::app::{App, Focus, PULSE_SECONDS, Shown};
use super::ascii3d;
use super::layout::{Areas, BUTTONS, Button, hit};
use super::theme::{Colors, rgb};
use crate::shared::pool;
use crate::shared::session::{Natural, Rolled};

pub fn draw(f: &mut Frame, app: &App, areas: &Areas) {
    let colors = app.settings.colors();
    let full = f.area();
    let buf = f.buffer_mut();
    buf.set_style(full, colors.base());

    if areas.too_small() {
        let text = "Make the terminal a little bigger";
        let x = full.x + full.width.saturating_sub(width(text)) / 2;
        buf.set_stringn(
            x,
            full.y + full.height / 2,
            text,
            usize::from(full.width),
            colors.muted(),
        );
        return;
    }

    let cursor = prompt(buf, app, areas, &colors);
    controls(buf, app, areas, &colors);
    tray(buf, app, areas);
    result_view(buf, app, areas.result, &colors);
    buttons(buf, app, areas, &colors);
    if app.history_open {
        history_panel(buf, app, areas, &colors);
    }
    if let Some(position) = cursor {
        f.set_cursor_position(position);
    }
}

fn hovered(app: &App, rect: Rect) -> bool {
    app.hover.is_some_and(|(x, y)| hit(rect, x, y))
}

// ── Top row ───────────────────────────────────────────────────────────────────

/// Draws `› expression`; returns where the cursor goes while typing.
fn prompt(buf: &mut Buffer, app: &App, areas: &Areas, colors: &Colors) -> Option<Position> {
    let focused = app.focus == Focus::Input;
    let pending = app.pending();
    let row = areas.prompt.y;
    let caret = if focused || pending {
        colors.accent
    } else {
        colors.muted
    };
    buf.set_string(areas.prompt.x, row, "›", Style::default().fg(caret));

    let field = areas.prompt_text;
    let room = usize::from(field.width);
    if app.input.is_empty() && !focused {
        buf.set_stringn(
            field.x,
            row,
            "1–6 add dice · / type an expression",
            room,
            Style::default()
                .fg(colors.muted)
                .add_modifier(Modifier::DIM),
        );
    }
    let chars: Vec<char> = app.input.chars().collect();
    let cursor = app.input[..app.cursor].chars().count();
    let start = if focused {
        cursor.saturating_sub(room.saturating_sub(1))
    } else {
        0
    };
    let shown: String = chars.iter().skip(start).take(room).collect();
    // The last roll stays in the prompt, dimmed, until a new pool starts.
    let mut style = if focused || pending {
        Style::default()
            .fg(colors.text)
            .add_modifier(Modifier::BOLD)
    } else {
        colors.muted()
    };
    if focused && app.selected {
        style = style.bg(colors.panel_hi).fg(colors.accent);
    }
    let shown_w = width(&shown);
    buf.set_string(field.x, row, shown, style);

    // Odds at the right of the prompt, when they fit beside the text.
    if let Some(odds) = app.odds.summary(&app.input, app.target) {
        let typed = if app.input.is_empty() && !focused {
            0
        } else {
            shown_w
        };
        let odds_w = width(&odds);
        // Keep clear of the `↵ roll` hint.
        let end = field.right() - u16::from(pending && !focused && field.width > 0);
        if typed + 3 + odds_w <= end - field.x {
            buf.set_string(
                end - odds_w,
                row,
                odds,
                Style::default()
                    .fg(colors.muted)
                    .add_modifier(Modifier::DIM),
            );
        }
    }

    if pending && !focused {
        let style = if hovered(app, areas.roll_hint) {
            Style::default().fg(colors.accent)
        } else {
            colors.muted()
        };
        buf.set_stringn(
            areas.roll_hint.x,
            row,
            "↵ roll",
            usize::from(areas.roll_hint.width),
            style,
        );
    }

    focused.then(|| {
        let offset = u16::try_from(cursor - start).unwrap_or(0);
        Position::new(field.x + offset.min(field.width), row)
    })
}

/// `≡  ● ●  ◐`: history, tray colour, dice colour, light or dark.
fn controls(buf: &mut Buffer, app: &App, areas: &Areas, colors: &Colors) {
    let glyph = |buf: &mut Buffer, rect: Rect, text: &str, on: bool| {
        let fg = if on || hovered(app, rect) {
            colors.text
        } else {
            colors.muted
        };
        buf.set_string(rect.x, rect.y, text, Style::default().fg(fg));
    };
    glyph(buf, areas.history_toggle, "≡", app.history_open);
    glyph(buf, areas.mode_toggle, "◐", false);
    for (rect, colour) in [
        (areas.tray_dot, app.settings.tray_rgb()),
        (areas.dice_dot, app.settings.dice_rgb()),
    ] {
        buf.set_string(rect.x, rect.y, "●", Style::default().fg(rgb(colour)));
    }
}

// ── Tray ──────────────────────────────────────────────────────────────────────

fn tray(buf: &mut Buffer, app: &App, areas: &Areas) {
    let colors = app.settings.colors();
    // The rim flashes while a natural 20 or 1 pulses.
    let rim = match app.natural_effect() {
        Some((natural, t)) if t < PULSE_SECONDS && f32::fract(t * 3.0) < 0.5 => {
            rgb(app.natural_rgb(natural))
        }
        _ => colors.rim_hi,
    };
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(rim))
        .style(Style::default().bg(colors.rim))
        .render(areas.tray, buf);

    let felt = areas.felt;
    if felt.width == 0 || felt.height == 0 {
        return;
    }
    let views = app.dice_views();
    let canvas = ascii3d::render(
        &views,
        usize::from(felt.width),
        usize::from(felt.height),
        &app.palette(),
    );
    for y in 0..felt.height {
        for x in 0..felt.width {
            let cell = canvas.get(usize::from(x), usize::from(y));
            if let Some(out) = buf.cell_mut((felt.x + x, felt.y + y)) {
                let mut style = Style::default().fg(rgb(cell.fg)).bg(rgb(cell.bg));
                if cell.bold {
                    style = style.add_modifier(Modifier::BOLD);
                }
                out.set_char(cell.ch).set_style(style);
            }
        }
    }
    if views.is_empty() {
        let text = if app.pending() {
            "space or click to throw"
        } else {
            "pick dice below, then space"
        };
        let x = felt.x + felt.width.saturating_sub(width(text)) / 2;
        let y = felt.y + felt.height / 2;
        for (i, ch) in text.chars().enumerate() {
            let pos = (x + u16::try_from(i).unwrap_or(0), y);
            if let Some(out) = buf.cell_mut(pos) {
                out.set_char(ch).set_fg(Color::Rgb(0xd8, 0xd0, 0xc8));
            }
        }
    }
}

// ── History ───────────────────────────────────────────────────────────────────

fn history_panel(buf: &mut Buffer, app: &App, areas: &Areas, colors: &Colors) {
    let entries = app.history.len();
    let panel = areas.history_panel(entries);
    Clear.render(panel, buf);
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(colors.line))
        .style(Style::default().bg(colors.panel).fg(colors.text))
        .title(" history ")
        .title_style(colors.muted())
        .render(panel, buf);
    if app.history.is_empty() {
        buf.set_stringn(
            panel.x + 2,
            panel.y + 1,
            "No rolls yet",
            usize::from(panel.width.saturating_sub(3)),
            colors.muted(),
        );
        return;
    }
    for (i, entry) in app.history.iter().enumerate() {
        let Some(row) = areas.history_entry(entries, i) else {
            break;
        };
        let selected = app.history_selected == Some(i);
        if selected || hovered(app, row) {
            buf.set_style(row, Style::default().bg(colors.panel_hi));
        }
        let total = entry.total.to_string();
        let total_x = row.right().saturating_sub(1 + width(&total));
        buf.set_string(
            total_x,
            row.y,
            &total,
            Style::default()
                .fg(colors.total)
                .add_modifier(Modifier::BOLD),
        );
        let room = usize::from(total_x.saturating_sub(row.x + 2));
        let style = if selected {
            Style::default().fg(colors.text)
        } else {
            colors.muted()
        };
        buf.set_stringn(
            row.x + 1,
            row.y,
            truncate(&entry.expression, room),
            room,
            style,
        );
    }
}

// ── Bottom ────────────────────────────────────────────────────────────────────

/// One row of buttons: `1 d4  2 d6 …  ·  a adv  d dis`. Dice in the pool and
/// the active modifier are highlighted.
fn buttons(buf: &mut Buffer, app: &App, areas: &Areas, colors: &Colors) {
    let pending = app.pending();
    let modifier = pool::modifier(&app.input);
    for (button, rect) in BUTTONS.iter().zip(&areas.buttons) {
        let active = pending && is_active(button, &app.input, modifier);
        let mut x = rect.x;
        if areas.show_keys {
            buf.set_string(
                x,
                rect.y,
                button.key.to_string(),
                Style::default()
                    .fg(colors.muted)
                    .add_modifier(Modifier::DIM),
            );
            x += 2;
        }
        let mut style = Style::default().fg(if active { colors.total } else { colors.text });
        if active {
            style = style.add_modifier(Modifier::BOLD);
        }
        if hovered(app, *rect) {
            style = style.add_modifier(Modifier::UNDERLINED);
        }
        buf.set_string(x, rect.y, button.label, style);
    }
    if let Some(x) = areas.separator {
        buf.set_string(x, areas.buttons[0].y, "·", colors.muted());
    }
}

fn is_active(button: &Button, input: &str, modifier: roll::Modifier) -> bool {
    match button.key {
        'a' => modifier == roll::Modifier::Advantage,
        'd' => modifier == roll::Modifier::Disadvantage,
        _ => pool::has_die(input, button.sides),
    }
}

fn result_view(buf: &mut Buffer, app: &App, rect: Rect, colors: &Colors) {
    if let Some(value) = app.tumbling_total() {
        let style = Style::default().fg(colors.muted);
        let digits = value.to_string();
        let x = rect.x + rect.width.saturating_sub(big_width(&digits)) / 2;
        big_number(buf, x, rect.y, &digits, style);
        return;
    }
    match &app.shown {
        Shown::Idle => {
            let hint = "r again · [ ] target · h history · t light/dark · c C colours · q quit";
            let text = truncate(hint, usize::from(rect.width));
            centered(buf, rect, rect.y + 1, &text, colors.muted());
        }
        Shown::Error(message) => {
            let style = Style::default().fg(colors.bad).add_modifier(Modifier::BOLD);
            let mut lines = wrap(message, usize::from(rect.width)).into_iter();
            for y in rect.y..rect.bottom() {
                let Some(line) = lines.next() else { break };
                centered(buf, rect, y, &line, style);
            }
        }
        Shown::Result(rolled) => {
            let natural = app
                .natural_effect()
                .map(|(n, _)| (n, rgb(app.natural_rgb(n))));
            result_block(buf, rolled, natural, rect, colors);
        }
    }
}

/// The big total with the expression, dice and notes beside it, centred.
fn result_block(
    buf: &mut Buffer,
    rolled: &Rolled,
    natural: Option<(Natural, Color)>,
    rect: Rect,
    colors: &Colors,
) {
    let total = rolled.roll.total.to_string();
    let digits_w = big_width(&total);
    let chips = chips(rolled, colors);
    let chips_w = chips
        .iter()
        .map(|(t, _)| width(t) + 1)
        .sum::<u16>()
        .saturating_sub(1);
    let notes = notes(rolled);
    let label = natural.map(|(n, colour)| (format!("  {}", n.label()), colour));
    let expression_w = width(&rolled.expression) + label.as_ref().map_or(0, |(t, _)| width(t));
    let side_w = expression_w.max(chips_w).max(width(&notes));
    let block_w = (digits_w + 3 + side_w).min(rect.width);
    let x = rect.x + rect.width.saturating_sub(block_w) / 2;
    big_number(
        buf,
        x,
        rect.y,
        &total,
        Style::default()
            .fg(natural.map_or(colors.total, |(_, colour)| colour))
            .add_modifier(Modifier::BOLD),
    );

    let x0 = x + digits_w + 3;
    let right = rect.right();
    if x0 >= right {
        return;
    }
    let room = usize::from(right - x0);
    buf.set_stringn(
        x0,
        rect.y,
        truncate(&rolled.expression, room),
        room,
        colors.muted(),
    );
    if let Some((text, colour)) = label {
        let lx = x0 + width(&rolled.expression);
        if lx + width(&text) <= right {
            buf.set_string(
                lx,
                rect.y,
                text,
                Style::default().fg(colour).add_modifier(Modifier::BOLD),
            );
        }
    }
    let mut cx = x0;
    for (text, style) in chips {
        let w = width(&text);
        if cx + w > right {
            buf.set_string(right.saturating_sub(1), rect.y + 1, "…", colors.muted());
            break;
        }
        buf.set_string(cx, rect.y + 1, &text, style);
        cx += w + 1;
    }
    if !notes.is_empty() {
        buf.set_stringn(
            x0,
            rect.y + 2,
            truncate(&notes, room),
            room,
            Style::default()
                .fg(colors.muted)
                .add_modifier(Modifier::DIM),
        );
    }
}

/// One chip per die; dropped dice and the losing attempt are dimmed.
fn chips(rolled: &Rolled, colors: &Colors) -> Vec<(String, Style)> {
    let several = rolled.roll.attempts.len() > 1;
    let mut pieces: Vec<(String, Style)> = Vec::new();
    for (i, attempt) in rolled.roll.attempts.iter().enumerate() {
        if i > 0 {
            pieces.push(("vs".to_string(), colors.muted()));
        }
        let lost = several && i != rolled.roll.chosen;
        for die in &attempt.dice {
            let mut style = Style::default().bg(colors.panel_hi);
            style = if die.kept && !lost {
                style.fg(colors.text).add_modifier(Modifier::BOLD)
            } else {
                style.fg(colors.muted).add_modifier(Modifier::DIM)
            };
            if !die.kept {
                style = style.add_modifier(Modifier::CROSSED_OUT);
            }
            pieces.push((format!(" {} ", die.value), style));
        }
    }
    if rolled.flat_bonus != 0 {
        let sign = if rolled.flat_bonus > 0 { "+" } else { "−" };
        pieces.push((
            format!("{sign} {}", rolled.flat_bonus.abs()),
            Style::default().fg(colors.text),
        ));
    }
    pieces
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

fn big_width(digits: &str) -> u16 {
    (width(digits) * 4).saturating_sub(1)
}

fn big_number(buf: &mut Buffer, x: u16, y: u16, digits: &str, style: Style) {
    let mut x = x;
    for ch in digits.chars() {
        for (i, line) in big_digit(ch).iter().enumerate() {
            buf.set_string(x, y + u16::try_from(i).unwrap_or(0), line, style);
        }
        x += 4;
    }
}

/// Three-row digits for the total.
fn big_digit(ch: char) -> [&'static str; 3] {
    match ch {
        '0' => ["╭─╮", "│ │", "╰─╯"],
        '1' => ["╶┐ ", " │ ", "╶┴╴"],
        '2' => ["╶─╮", "╭─╯", "╰─╴"],
        '3' => ["╶─╮", " ─┤", "╶─╯"],
        '4' => ["╷ ╷", "╰─┤", "  ╵"],
        '5' => ["╭─╴", "╰─╮", "╶─╯"],
        '6' => ["╭─╴", "├─╮", "╰─╯"],
        '7' => ["╶─╮", "  │", "  ╵"],
        '8' => ["╭─╮", "├─┤", "╰─╯"],
        '9' => ["╭─╮", "╰─┤", "╶─╯"],
        '-' => ["   ", "╶─╴", "   "],
        _ => ["   ", "   ", "   "],
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn centered(buf: &mut Buffer, rect: Rect, y: u16, text: &str, style: Style) {
    let x = rect.x + rect.width.saturating_sub(width(text)) / 2;
    buf.set_stringn(x, y, text, usize::from(rect.width), style);
}

fn width(text: &str) -> u16 {
    u16::try_from(text.chars().count()).unwrap_or(u16::MAX)
}

fn truncate(text: &str, room: usize) -> String {
    if text.chars().count() <= room {
        text.to_string()
    } else if room == 0 {
        String::new()
    } else {
        let mut out: String = text.chars().take(room - 1).collect();
        out.push('…');
        out
    }
}

fn wrap(text: &str, room: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > room {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::tests::{app, skip_animation};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn screen(app: &App, w: u16, h: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        let areas = Areas::new(Rect::new(0, 0, w, h));
        terminal.draw(|f| draw(f, app, &areas)).unwrap();
        let buffer = terminal.backend().buffer();
        (0..h)
            .map(|y| (0..w).map(|x| buffer[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn empty_screen_is_minimal() {
        let app = app(None);
        let text = screen(&app, 120, 36);
        for part in [
            "›",
            "≡",
            "◐",
            "pick dice below",
            "1 d4",
            "6 d20",
            "a adv",
            "d dis",
            "r again",
        ] {
            assert!(text.contains(part), "missing {part}:\n{text}");
        }
        for gone in ["Theme", "HISTORY", "Roll"] {
            assert!(!text.contains(gone), "unexpected {gone}:\n{text}");
        }
    }

    #[test]
    fn a_pool_shows_in_the_prompt_with_a_roll_hint() {
        let mut app = app(None);
        app.add_die(6, 3);
        let text = screen(&app, 120, 36);
        assert!(text.contains("› 3d6"), "{text}");
        assert!(text.contains("↵ roll"));
        assert!(text.contains("space or click to throw"));
    }

    #[test]
    fn a_roll_tumbles_then_draws_dice_and_the_total() {
        let mut app = app(Some("2d6+3"));
        app.tray_cells = (Areas::new(Rect::new(0, 0, 120, 36)).felt.width, 28);
        app.advance();
        let flying = screen(&app, 120, 36);
        assert!(
            flying.contains('@') || flying.contains('%') || flying.contains('#'),
            "{flying}"
        );
        skip_animation(&mut app);
        app.advance();
        let text = screen(&app, 120, 36);
        assert!(text.contains("2d6+3"), "{text}");
        assert!(text.contains('╯') || text.contains('┴') || text.contains('╵'));
        let Shown::Result(rolled) = &app.shown else {
            panic!("no result")
        };
        for die in &rolled.roll.attempts[0].dice {
            assert!(text.contains(&format!(" {} ", die.value)));
        }
    }

    #[test]
    fn history_errors_and_small_terminals_render() {
        let mut app = app(None);
        app.toggle_history();
        assert!(screen(&app, 80, 24).contains("No rolls yet"));
        app.request_roll("1d3");
        app.advance();
        let text = screen(&app, 80, 24);
        assert!(text.contains("history") && text.contains("1d3"), "{text}");
        app.toggle_history();
        app.request_roll("2x9");
        app.advance();
        assert!(!screen(&app, 80, 24).contains("history"));
        assert!(screen(&app, 40, 10).contains("bigger"));
        app.focus_input();
        app.settings.light = true;
        let _ = screen(&app, 50, 14);
    }

    // ── Snapshots ────────────────────────────────────────────────────────────
    //
    // Whole screens compared with the files in `src/tui/snapshots/`. After an
    // intended change, review and accept the new screens with `cargo insta
    // review`, or `INSTA_UPDATE=always cargo test` without cargo-insta.
    //
    // Physics can differ in the last bits between platforms, so no snapshot
    // depends on a throw: results use dice without a 3D model, and the tray
    // snapshot places its dice by hand.

    const W: u16 = 80;
    const H: u16 = 24;

    #[test]
    fn snapshot_empty() {
        insta::assert_snapshot!(screen(&app(None), W, H));
    }

    #[test]
    fn snapshot_pool_with_advantage_and_bonus() {
        let mut app = app(None);
        app.add_die(20, 1);
        app.toggle_modifier(roll::Modifier::Advantage);
        app.add_bonus(5);
        insta::assert_snapshot!(screen(&app, W, H));
    }

    /// d3 and d30 have no 3D model, so the result shows without a throw.
    fn rolled_without_a_throw(input: &str) -> App {
        let mut app = app(Some(input));
        app.advance();
        assert!(app.animation.is_none(), "{input} was thrown");
        app
    }

    #[test]
    fn snapshot_result() {
        insta::assert_snapshot!(screen(&rolled_without_a_throw("3d3+1d30kh1-2"), W, H));
    }

    #[test]
    fn snapshot_advantage_result() {
        insta::assert_snapshot!(screen(&rolled_without_a_throw("adv 1d30+5"), W, H));
    }

    #[test]
    fn snapshot_pool_with_a_target() {
        let mut app = app(None);
        app.add_die(20, 1);
        app.add_bonus(5);
        app.nudge_target(1);
        app.nudge_target(1);
        insta::assert_snapshot!(screen(&app, W, H));
    }

    #[test]
    fn odds_give_way_to_long_expressions() {
        let mut app = app(None);
        app.add_die(6, 2);
        assert!(screen(&app, W, H).contains("2–12 · avg 7"));
        app.focus_input();
        for c in " + 1d4 + 1d6 + 1d8 + 1d10 + 1d12 + 1d20 + 7".chars() {
            app.insert_char(c);
        }
        assert!(!screen(&app, W, H).contains("avg"));
        assert!(!screen(&app, 60, H).contains("avg"));
    }

    #[test]
    fn a_natural_twenty_is_named_and_coloured() {
        let mut found = false;
        for seed in 0..200 {
            let mut app =
                crate::tui::app::App::new(Some("d20+1"), rand::SeedableRng::seed_from_u64(seed));
            app.advance();
            skip_animation(&mut app);
            app.advance();
            let Shown::Result(rolled) = &app.shown else {
                panic!("no result");
            };
            if rolled.natural != Some(Natural::Twenty) {
                continue;
            }
            found = true;
            let text = screen(&app, W, H);
            assert!(text.contains("natural 20"), "{text}");
            assert!(text.contains("top 5%"), "{text}");
            let views = app.dice_views();
            assert!(views[0].glow.is_some());
            // Long after the pulse the glow stays, dimmer.
            app.settled = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(5));
            assert!(!app.pulsing());
            assert!(app.dice_views()[0].glow.is_some_and(|(_, s)| s < 1.0));
            break;
        }
        assert!(found, "no natural 20 in 200 seeds");
    }

    #[test]
    fn snapshot_error() {
        let mut app = app(Some("2d6+x"));
        app.advance();
        insta::assert_snapshot!(screen(&app, W, H));
    }

    #[test]
    fn snapshot_history() {
        let mut app = app(None);
        for input in ["1d3", "2d30", "dis d3+1"] {
            app.request_roll(input);
            app.advance();
        }
        app.toggle_history();
        insta::assert_snapshot!(screen(&app, W, H));
    }

    #[test]
    fn snapshot_editing_the_prompt() {
        let mut app = app(None);
        app.focus_input();
        insta::assert_snapshot!(screen(&app, W, H));
    }

    #[test]
    fn snapshot_too_small() {
        insta::assert_snapshot!(screen(&app(None), 40, 10));
    }

    /// A d6 and a d20 placed by hand on the tray, showing `values`.
    fn tray_app(nudge: f32) -> App {
        use crate::shared::sim::geometry::DieModel;
        use crate::shared::sim::physics::Placement;
        use crate::tui::app::TableDie;
        use rapier3d::glamx::{Quat, Vec3};

        let mut app = app(None);
        let felt = Areas::new(Rect::new(0, 0, W, H)).felt;
        app.tray_cells = (felt.width, felt.height);
        let dice = [
            (
                6,
                4,
                Vec3::new(-0.9, 0.1, 0.4),
                Quat::from_rotation_z(0.35) * Quat::from_rotation_x(0.2),
            ),
            (
                20,
                17,
                Vec3::new(0.8, -0.1, 0.5),
                Quat::from_rotation_y(0.5) * Quat::from_rotation_z(-0.3),
            ),
        ];
        app.table = dice
            .into_iter()
            .map(|(sides, value, position, rotation)| {
                let model = DieModel::new(sides).expect("drawable");
                let position = position + Vec3::splat(nudge);
                let rotation = (rotation * Quat::from_rotation_x(nudge)).normalize();
                let (top, _) = model.top_owner(rotation.inverse() * Vec3::Z);
                let table_die = TableDie {
                    sides,
                    values: model.steered_values(top, value),
                    counts: true,
                    faces: crate::shared::sim::geometry::Faces::Plain,
                    natural: None,
                };
                (table_die, Placement { position, rotation })
            })
            .collect();
        app.table_scale = 0.8;
        app
    }

    #[test]
    fn snapshot_tray_with_dice() {
        insta::assert_snapshot!(screen(&tray_app(0.0), W, H));
    }

    /// Guards the tray snapshot against platform differences in the last
    /// bits of `sin`, `cos` and `tan`: nudges far larger than those must not
    /// change a single cell.
    #[test]
    fn tray_snapshot_is_stable_under_tiny_nudges() {
        let base = screen(&tray_app(0.0), W, H);
        for nudge in [-1e-5, 1e-5] {
            assert_eq!(screen(&tray_app(nudge), W, H), base, "nudge {nudge}");
        }
    }

    #[test]
    fn truncate_and_wrap() {
        assert_eq!(truncate("abcdef", 4), "abc…");
        assert_eq!(truncate("abc", 4), "abc");
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
    }
}
