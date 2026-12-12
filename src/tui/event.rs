//! Keyboard and mouse handling.

use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use std::time::Duration;

use super::app::{App, Focus, ThemeRow};
use super::layout::{Areas, BUTTONS, hit};

/// Poll for a crossterm event with the given timeout.
/// Returns None on timeout.
pub fn poll_event(timeout: Duration) -> std::io::Result<Option<Event>> {
    if event::poll(timeout)? {
        Ok(Some(event::read()?))
    } else {
        Ok(None)
    }
}

pub fn handle_event(app: &mut App, event: &Event, areas: &Areas) {
    match event {
        Event::Key(key) => handle_key(app, *key),
        Event::Mouse(mouse) => handle_mouse(app, *mouse, areas),
        _ => {}
    }
}

pub fn handle_key(app: &mut App, key: KeyEvent) {
    if key.kind != KeyEventKind::Press {
        return;
    }
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    if ctrl && key.code == KeyCode::Char('c') {
        app.should_quit = true;
        return;
    }
    match app.focus {
        Focus::Input => handle_input(app, key, ctrl),
        Focus::Theme => handle_theme(app, key),
        Focus::Tray => handle_tray(app, key),
    }
}

fn handle_tray(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char(c) => {
            if let Some(button) = BUTTONS.iter().find(|b| b.key == c) {
                app.request_roll(button.expr);
            } else {
                match c {
                    'r' | 'R' => app.reroll(),
                    '/' | 'i' | 'e' => app.focus_input(),
                    't' | 'T' => app.toggle_theme(),
                    'k' => app.history_move(-1),
                    'j' => app.history_move(1),
                    'q' => app.should_quit = true,
                    _ => {}
                }
            }
        }
        KeyCode::Up => app.history_move(-1),
        KeyCode::Down => app.history_move(1),
        KeyCode::Enter => match app.history_selected {
            Some(i) => app.roll_history_entry(i),
            None => app.focus_input(),
        },
        KeyCode::Esc => {
            if app.history_selected.is_some() {
                app.history_selected = None;
            } else {
                app.should_quit = true;
            }
        }
        _ => {}
    }
}

fn handle_input(app: &mut App, key: KeyEvent, ctrl: bool) {
    match key.code {
        KeyCode::Enter => app.submit_input(),
        KeyCode::Esc | KeyCode::Tab => app.focus = Focus::Tray,
        KeyCode::Char('a') if ctrl => app.move_cursor_home(),
        KeyCode::Char('e') if ctrl => app.move_cursor_end(),
        KeyCode::Char('u') if ctrl => app.clear_input(),
        KeyCode::Char(_) if ctrl => {}
        KeyCode::Char(c) => app.insert_char(c),
        KeyCode::Backspace => app.delete_char_before(),
        KeyCode::Delete => app.delete_char_after(),
        KeyCode::Left => app.move_cursor_left(),
        KeyCode::Right => app.move_cursor_right(),
        KeyCode::Home => app.move_cursor_home(),
        KeyCode::End => app.move_cursor_end(),
        KeyCode::Up => app.input_history_up(),
        KeyCode::Down => app.input_history_down(),
        _ => {}
    }
}

fn handle_theme(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Esc | KeyCode::Char('t' | 'T' | 'q') => app.focus = Focus::Tray,
        KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => app.theme_move(-1),
        KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => app.theme_move(1),
        KeyCode::Left | KeyCode::Char('h') => app.theme_change(-1),
        KeyCode::Right | KeyCode::Char('l') => app.theme_change(1),
        KeyCode::Enter | KeyCode::Char(' ') => {
            if matches!(app.theme_row, ThemeRow::Mode | ThemeRow::Reset) {
                app.theme_change(1);
            }
        }
        _ => {}
    }
}

fn handle_mouse(app: &mut App, mouse: MouseEvent, areas: &Areas) {
    let (x, y) = (mouse.column, mouse.row);
    match mouse.kind {
        MouseEventKind::Moved | MouseEventKind::Drag(_) => app.hover = Some((x, y)),
        MouseEventKind::Down(MouseButton::Left) => {
            app.hover = Some((x, y));
            click(
                app,
                x,
                y,
                mouse.modifiers.contains(KeyModifiers::SHIFT),
                areas,
            );
        }
        MouseEventKind::ScrollUp if areas.history.is_some_and(|r| hit(r, x, y)) => {
            app.history_move(-1);
        }
        MouseEventKind::ScrollDown if areas.history.is_some_and(|r| hit(r, x, y)) => {
            app.history_move(1);
        }
        _ => {}
    }
}

fn click(app: &mut App, x: u16, y: u16, shift: bool, areas: &Areas) {
    if app.focus == Focus::Theme {
        if hit(areas.theme_popup, x, y) {
            let targets = areas.theme_targets();
            if hit(targets.dark, x, y) {
                app.settings.light = false;
            } else if hit(targets.light, x, y) {
                app.settings.light = true;
            } else if hit(targets.reset, x, y) {
                app.settings = super::theme::Settings::default();
            } else if let Some(i) = targets.trays.iter().position(|r| hit(*r, x, y)) {
                app.settings.tray = i;
            } else if let Some(i) = targets.dice.iter().position(|r| hit(*r, x, y)) {
                app.settings.dice = i;
            }
            return;
        }
        app.focus = Focus::Tray;
        if hit(areas.theme_chip, x, y) {
            return;
        }
    }

    if hit(areas.roll_button, x, y) {
        app.submit_input();
    } else if hit(areas.input, x, y) {
        app.focus_input();
    } else if hit(areas.theme_chip, x, y) {
        app.toggle_theme();
    } else if let Some(i) = areas.buttons.iter().position(|r| hit(*r, x, y)) {
        let expr = BUTTONS[i].expr;
        if shift && expr.starts_with('d') {
            app.request_roll(&format!("2{expr}"));
        } else {
            app.request_roll(expr);
        }
        app.focus = Focus::Tray;
    } else if let Some(i) = (0..app.history.len().min(areas.history_capacity()))
        .find(|&i| areas.history_entry(i).is_some_and(|r| hit(r, x, y)))
    {
        app.history_selected = Some(i);
        app.roll_history_entry(i);
        app.focus = Focus::Tray;
    } else {
        app.focus = Focus::Tray;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::tests::app;
    use ratatui::layout::Rect;

    fn press(app: &mut App, code: KeyCode) {
        handle_key(app, KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn click_at(app: &mut App, rect: Rect, areas: &Areas) {
        let mouse = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x + rect.width / 2,
            row: rect.y + rect.height / 2,
            modifiers: KeyModifiers::NONE,
        };
        handle_event(app, &Event::Mouse(mouse), areas);
    }

    #[test]
    fn shortcuts_roll_dice_only_outside_the_input() {
        let mut app = app(None);
        press(&mut app, KeyCode::Char('6'));
        press(&mut app, KeyCode::Char('a'));
        assert!(app.is_busy());
        press(&mut app, KeyCode::Char('/'));
        assert_eq!(app.focus, Focus::Input);
        for c in "3d8".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        assert_eq!(app.input, "3d8");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.focus, Focus::Tray);
        press(&mut app, KeyCode::Char('q'));
        assert!(app.should_quit);
    }

    #[test]
    fn esc_closes_the_theme_panel_then_quits() {
        let mut app = app(None);
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.focus, Focus::Theme);
        press(&mut app, KeyCode::Right);
        assert!(app.settings.light);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.focus, Focus::Tray);
        assert!(!app.should_quit);
        press(&mut app, KeyCode::Esc);
        assert!(app.should_quit);
    }

    #[test]
    fn mouse_clicks_buttons_input_theme_and_history() {
        let areas = Areas::new(Rect::new(0, 0, 120, 36));
        let mut app = app(None);
        click_at(&mut app, areas.buttons[1], &areas);
        assert!(app.is_busy());
        for _ in 0..2 {
            app.advance();
            crate::tui::app::tests::skip_animation(&mut app);
        }
        app.advance();
        assert_eq!(app.history.len(), 1);
        assert_eq!(app.history[0].expression, "1d6");

        click_at(&mut app, areas.history_entry(0).unwrap(), &areas);
        assert!(app.is_busy());

        click_at(&mut app, areas.input, &areas);
        assert_eq!(app.focus, Focus::Input);

        click_at(&mut app, areas.theme_chip, &areas);
        assert_eq!(app.focus, Focus::Theme);
        let targets = areas.theme_targets();
        click_at(&mut app, targets.trays[2], &areas);
        assert_eq!(app.settings.tray, 2);
        click_at(&mut app, areas.felt, &areas);
        assert_eq!(app.focus, Focus::Tray);
    }
}
