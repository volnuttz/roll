//! Rendering: an ASCII version of the `--3d` window.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, BorderType, Clear, Widget};

use super::app::{App, Focus, Shown, ThemeRow};
use super::ascii3d;
use super::layout::{Areas, BUTTONS, hit};
use super::theme::{Colors, rgb};
use crate::dice3d::{DICE, TRAYS};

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

    let hovered = |rect: Rect| app.hover.is_some_and(|(x, y)| hit(rect, x, y));
    let cursor = input_bar(buf, app, areas, &colors, hovered(areas.roll_button));
    theme_chip(
        buf,
        app,
        areas.theme_chip,
        &colors,
        hovered(areas.theme_chip),
    );
    tray(buf, app, areas);
    if areas.history.is_some() {
        history_panel(buf, app, areas, &colors);
    }
    result_view(buf, app, areas.result, &colors);
    for (button, rect) in BUTTONS.iter().zip(&areas.buttons) {
        die_button(buf, app, button, *rect, &colors, hovered(*rect));
    }
    if app.focus == Focus::Theme {
        theme_popup(buf, app, areas, &colors);
    }
    if let Some(position) = cursor {
        f.set_cursor_position(position);
    }
}

// ── Top bar ───────────────────────────────────────────────────────────────────

/// Draws the expression box; returns where the cursor goes while typing.
fn input_bar(
    buf: &mut Buffer,
    app: &App,
    areas: &Areas,
    colors: &Colors,
    roll_hovered: bool,
) -> Option<Position> {
    let focused = app.focus == Focus::Input;
    pill(
        buf,
        areas.input,
        colors,
        if focused { colors.accent } else { colors.line },
        colors.panel,
    );
    let row = areas.input.y + 1;
    buf.set_string(areas.input.x + 2, row, "roll", colors.muted());

    let field = areas.input_text;
    let room = usize::from(field.width);
    if app.input.is_empty() && !focused {
        buf.set_stringn(
            field.x,
            row,
            "2d6+3, adv d20+5, preset…",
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
    let mut style = Style::default()
        .fg(colors.text)
        .add_modifier(Modifier::BOLD);
    if focused && app.selected {
        style = style.bg(colors.panel_hi).fg(colors.accent);
    }
    buf.set_string(field.x, row, shown, style);

    buf.set_string(
        areas.roll_button.x,
        row,
        "Roll",
        Style::default().fg(if roll_hovered {
            colors.text
        } else {
            colors.muted
        }),
    );

    focused.then(|| {
        let offset = u16::try_from(cursor - start).unwrap_or(0);
        Position::new(field.x + offset.min(field.width), row)
    })
}

fn theme_chip(buf: &mut Buffer, app: &App, rect: Rect, colors: &Colors, hovered: bool) {
    let open = app.focus == Focus::Theme;
    pill(
        buf,
        rect,
        colors,
        if hovered || open {
            colors.accent
        } else {
            colors.line
        },
        colors.panel,
    );
    let row = rect.y + 1;
    buf.set_string(
        rect.x + 2,
        row,
        "●",
        Style::default().fg(rgb(app.settings.tray_rgb())),
    );
    buf.set_string(
        rect.x + 3,
        row,
        "●",
        Style::default().fg(rgb(app.settings.dice_rgb())),
    );
    let text = if hovered || open {
        colors.text
    } else {
        colors.muted
    };
    buf.set_string(rect.x + 5, row, "Theme", Style::default().fg(text));
}

// ── Tray ──────────────────────────────────────────────────────────────────────

fn tray(buf: &mut Buffer, app: &App, areas: &Areas) {
    let colors = app.settings.colors();
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(colors.rim_hi))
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
        let text = "Pick a die below to roll";
        let x = felt.x + felt.width.saturating_sub(width(text)) / 2;
        let y = felt.y + felt.height / 2;
        for (i, ch) in text.chars().enumerate() {
            let pos = (x + u16::try_from(i).unwrap_or(0), y);
            if let Some(out) = buf.cell_mut(pos) {
                out.set_char(ch)
                    .set_fg(ratatui::style::Color::Rgb(0xd8, 0xd0, 0xc8));
            }
        }
    }
}

// ── History ───────────────────────────────────────────────────────────────────

fn history_panel(buf: &mut Buffer, app: &App, areas: &Areas, colors: &Colors) {
    let Some(panel) = areas.history else {
        return;
    };
    buf.set_string(panel.x + 1, panel.y, "HISTORY", colors.heading());
    if app.history.is_empty() {
        buf.set_string(panel.x + 1, panel.y + 2, "No rolls yet", colors.muted());
        return;
    }
    for (i, entry) in app
        .history
        .iter()
        .enumerate()
        .take(areas.history_capacity())
    {
        let Some(row) = areas.history_entry(i) else {
            break;
        };
        let selected = app.history_selected == Some(i);
        let hovered = app.hover.is_some_and(|(x, y)| hit(row, x, y));
        let bg = if selected || hovered {
            colors.panel_hi
        } else {
            colors.panel
        };
        buf.set_style(row, Style::default().bg(bg));
        if selected {
            buf.set_string(row.x, row.y, "▌", Style::default().fg(colors.accent));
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
        let room = usize::from(total_x.saturating_sub(row.x + 3));
        buf.set_stringn(
            row.x + 2,
            row.y,
            truncate(&entry.expression, room),
            room,
            colors.muted(),
        );
    }
}

// ── Bottom bar ────────────────────────────────────────────────────────────────

fn die_button(
    buf: &mut Buffer,
    app: &App,
    button: &super::layout::Button,
    rect: Rect,
    colors: &Colors,
    hovered: bool,
) {
    pill(
        buf,
        rect,
        colors,
        if hovered { colors.accent } else { colors.line },
        if hovered {
            colors.panel_hi
        } else {
            colors.panel
        },
    );
    let key = button.key.to_string();
    centered(buf, rect, rect.y, &key, colors.muted());
    let icon = die_icon(button.sides);
    let ink = Style::default().fg(rgb(app.settings.dice_rgb()));
    for (i, line) in icon.iter().enumerate() {
        centered(
            buf,
            rect,
            rect.y + 1 + u16::try_from(i).unwrap_or(0),
            line,
            ink,
        );
    }
    centered(
        buf,
        rect,
        rect.y + 3,
        button.label,
        Style::default().fg(colors.text),
    );
}

/// Two-line ASCII outline of a die.
fn die_icon(sides: u32) -> [&'static str; 2] {
    match sides {
        4 => ["/\\", "/__\\"],
        6 => [".--.", "|__|"],
        8 => ["/\\", "\\/"],
        10 => ["/|\\", "\\|/"],
        12 => ["/^\\", "\\_/"],
        _ => ["/\\/\\", "\\/\\/"],
    }
}

fn result_view(buf: &mut Buffer, app: &App, rect: Rect, colors: &Colors) {
    let right = rect.right();
    match &app.shown {
        Shown::Idle if app.animation.is_none() => {
            let hints = [
                "1-6 roll a die · a adv · d dis",
                "r reroll · / type · t theme · q quit",
            ];
            for (i, hint) in hints.iter().enumerate() {
                buf.set_stringn(
                    rect.x,
                    rect.y + 1 + u16::try_from(i).unwrap_or(0),
                    hint,
                    usize::from(rect.width),
                    colors.muted(),
                );
            }
        }
        Shown::Idle => {}
        Shown::Error(message) => {
            let style = Style::default().fg(colors.bad).add_modifier(Modifier::BOLD);
            let room = usize::from(rect.width);
            let mut lines = wrap(message, room).into_iter();
            for y in rect.y + 1..rect.bottom() {
                let Some(line) = lines.next() else { break };
                buf.set_stringn(rect.x, y, line, room, style);
            }
        }
        Shown::Result(rolled) => {
            let total = rolled.roll.total.to_string();
            let style = Style::default()
                .fg(colors.total)
                .add_modifier(Modifier::BOLD);
            let mut x = rect.x;
            for ch in total.chars() {
                for (i, line) in big_digit(ch).iter().enumerate() {
                    buf.set_string(x, rect.y + 1 + u16::try_from(i).unwrap_or(0), line, style);
                }
                x += 4;
            }
            let x0 = x + 1;
            if x0 >= right {
                return;
            }
            let room = usize::from(right - x0);
            buf.set_stringn(
                x0,
                rect.y + 1,
                truncate(&rolled.expression, room),
                room,
                colors.muted(),
            );

            // Dice chips, wrapped over two rows.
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
            let (mut cx, mut cy) = (x0, rect.y + 2);
            for (text, style) in pieces {
                let w = width(&text);
                if cx > x0 && cx + w > right {
                    cx = x0;
                    cy += 1;
                }
                if cy > rect.y + 3 {
                    buf.set_string(right.saturating_sub(1), rect.y + 3, "…", colors.muted());
                    break;
                }
                buf.set_stringn(cx, cy, &text, usize::from(right.saturating_sub(cx)), style);
                cx += w + 1;
            }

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
                let text = notes.join(" · ");
                buf.set_stringn(x0, rect.y + 4, truncate(&text, room), room, colors.muted());
            }
        }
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

// ── Theme panel ───────────────────────────────────────────────────────────────

fn theme_popup(buf: &mut Buffer, app: &App, areas: &Areas, colors: &Colors) {
    let popup = areas.theme_popup;
    Clear.render(popup, buf);
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(colors.line))
        .style(Style::default().bg(colors.panel).fg(colors.text))
        .title_bottom(" ↑↓ ←→ · esc ")
        .title_style(colors.muted())
        .render(popup, buf);

    let targets = areas.theme_targets();
    let x = popup.x + 2;
    let heading = |row: ThemeRow| {
        if app.theme_row == row {
            Style::default()
                .fg(colors.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            colors.heading()
        }
    };

    buf.set_string(x, popup.y + 1, "APPEARANCE", heading(ThemeRow::Mode));
    for (rect, label, light) in [
        (targets.dark, "[ Dark ]", false),
        (targets.light, "[ Light ]", true),
    ] {
        let style = if app.settings.light == light {
            Style::default()
                .fg(colors.text)
                .bg(colors.panel_hi)
                .add_modifier(Modifier::BOLD)
        } else {
            colors.muted()
        };
        buf.set_string(rect.x, rect.y, label, style);
        if app.settings.light == light {
            buf.set_string(rect.x, rect.y, "[", Style::default().fg(colors.accent));
            buf.set_string(
                rect.x + width(label) - 1,
                rect.y,
                "]",
                Style::default().fg(colors.accent),
            );
        }
    }

    let swatches = |buf: &mut Buffer,
                    y: u16,
                    title: &str,
                    row: ThemeRow,
                    list: &[(&str, [u8; 3])],
                    rects: &[Rect],
                    chosen: usize| {
        let name = list.get(chosen).map_or("", |c| c.0);
        buf.set_string(x, y, title, heading(row));
        buf.set_string(x + width(title), y, format!(" · {name}"), colors.muted());
        for (i, (rect, (_, colour))) in rects.iter().zip(list).enumerate() {
            if i == chosen {
                buf.set_string(rect.x, rect.y, "[ ]", Style::default().fg(colors.accent));
            }
            buf.set_string(rect.x + 1, rect.y, "●", Style::default().fg(rgb(*colour)));
        }
    };
    swatches(
        buf,
        popup.y + 4,
        "TRAY",
        ThemeRow::Tray,
        &TRAYS,
        &targets.trays,
        app.settings.tray,
    );
    swatches(
        buf,
        popup.y + 7,
        "DICE",
        ThemeRow::Dice,
        &DICE,
        &targets.dice,
        app.settings.dice,
    );

    let reset = if app.theme_row == ThemeRow::Reset {
        Style::default().fg(colors.accent)
    } else {
        colors.muted()
    };
    buf.set_string(
        targets.reset.x,
        targets.reset.y,
        "Reset to defaults",
        reset.add_modifier(Modifier::UNDERLINED),
    );
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// A rounded box filled with `fill`.
fn pill(
    buf: &mut Buffer,
    rect: Rect,
    colors: &Colors,
    border: ratatui::style::Color,
    fill: ratatui::style::Color,
) {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border))
        .style(Style::default().bg(fill).fg(colors.text))
        .render(rect, buf);
}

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
    fn empty_screen_shows_the_window_parts() {
        let app = app(None);
        let text = screen(&app, 120, 36);
        for part in [
            "roll",
            "Theme",
            "HISTORY",
            "Pick a die below to roll",
            "d20",
            "Adv",
            "Dis",
            "r reroll",
        ] {
            assert!(text.contains(part), "missing {part}:\n{text}");
        }
        assert!(!text.contains("Distribution"));
    }

    #[test]
    fn a_roll_draws_dice_the_total_and_history() {
        let mut app = app(Some("2d6+3"));
        app.tray_cells = (Areas::new(Rect::new(0, 0, 120, 36)).felt.width, 31 - 3 - 2);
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
        assert!(text.contains('╭'));
        let Shown::Result(rolled) = &app.shown else {
            panic!("no result")
        };
        for die in &rolled.roll.attempts[0].dice {
            assert!(text.contains(&format!(" {} ", die.value)));
        }
    }

    #[test]
    fn theme_panel_errors_and_small_terminals_render() {
        let mut app = app(None);
        app.toggle_theme();
        let text = screen(&app, 80, 24);
        assert!(
            text.contains("APPEARANCE") && text.contains("Reset to defaults"),
            "{text}"
        );
        app.toggle_theme();
        app.request_roll("2x9");
        app.advance();
        assert!(!screen(&app, 80, 24).contains("HISTORY"));
        assert!(screen(&app, 40, 10).contains("bigger"));
        app.focus_input();
        app.settings.light = true;
        let _ = screen(&app, 60, 16);
    }

    #[test]
    fn truncate_and_wrap() {
        assert_eq!(truncate("abcdef", 4), "abc…");
        assert_eq!(truncate("abc", 4), "abc");
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
    }
}
