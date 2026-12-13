//! Keyboard and mouse handling.

use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use std::time::Duration;

use super::app::{App, Focus};
use super::layout::{Areas, BUTTONS, Button, hit};
use roll::Modifier;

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
        Focus::Tray => handle_tray(app, key),
    }
}

fn handle_tray(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char(c) => {
            if let Some(button) = BUTTONS.iter().find(|b| b.key == c) {
                press_button(app, button, 1);
            } else {
                match c {
                    ' ' => throw(app),
                    '+' | '=' => app.add_bonus(1),
                    '-' | '_' => app.add_bonus(-1),
                    'r' | 'R' => app.reroll(),
                    '/' | 'i' | 'e' => app.focus_input(),
                    '[' => app.nudge_target(-1),
                    ']' => app.nudge_target(1),
                    'x' | 'X' => app.clear_target(),
                    'h' | 'H' => app.toggle_history(),
                    't' | 'T' => app.toggle_light(),
                    'c' => app.next_tray(),
                    'C' => app.next_dice(),
                    'k' => app.history_move(-1),
                    'j' => app.history_move(1),
                    'q' => app.should_quit = true,
                    _ => {}
                }
            }
        }
        KeyCode::Up => app.history_move(-1),
        KeyCode::Down => app.history_move(1),
        KeyCode::Enter => throw(app),
        KeyCode::Backspace | KeyCode::Delete => {
            if app.pending() {
                app.remove_die();
            }
        }
        KeyCode::Esc => {
            if app.history_open {
                app.toggle_history();
            } else if app.pending() {
                app.clear_pool();
            } else {
                app.should_quit = true;
            }
        }
        _ => {}
    }
}

/// Enter or Space: roll the selected history entry, or else the prompt.
fn throw(app: &mut App) {
    match app.history_selected.filter(|_| app.history_open) {
        Some(i) => app.roll_history_entry(i),
        None => app.submit_input(),
    }
}

/// A die button adds `count` dice to the pool; adv/dis toggle the modifier.
fn press_button(app: &mut App, button: &Button, count: u32) {
    match button.key {
        'a' => app.toggle_modifier(Modifier::Advantage),
        'd' => app.toggle_modifier(Modifier::Disadvantage),
        _ => app.add_die(button.sides, count),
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

fn handle_mouse(app: &mut App, mouse: MouseEvent, areas: &Areas) {
    let (x, y) = (mouse.column, mouse.row);
    let over_history = app.history_open && hit(areas.history_panel(app.history.len()), x, y);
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
        MouseEventKind::ScrollUp if over_history => app.history_move(-1),
        MouseEventKind::ScrollDown if over_history => app.history_move(1),
        _ => {}
    }
}

fn click(app: &mut App, x: u16, y: u16, shift: bool, areas: &Areas) {
    if app.history_open {
        let entries = app.history.len();
        if let Some(i) = (0..entries.min(areas.history_capacity())).find(|&i| {
            areas
                .history_entry(entries, i)
                .is_some_and(|r| hit(r, x, y))
        }) {
            app.history_selected = Some(i);
            app.roll_history_entry(i);
            app.focus = Focus::Tray;
            return;
        }
        if hit(areas.history_panel(entries), x, y) {
            return;
        }
    }

    if app.pending() && hit(areas.roll_hint, x, y) {
        app.submit_input();
    } else if hit(areas.prompt, x, y) {
        app.focus_input();
    } else if hit(areas.history_toggle, x, y) {
        app.toggle_history();
    } else if hit(areas.tray_dot, x, y) {
        app.next_tray();
    } else if hit(areas.dice_dot, x, y) {
        app.next_dice();
    } else if hit(areas.mode_toggle, x, y) {
        app.toggle_light();
    } else if let Some(i) = areas.buttons.iter().position(|r| hit(*r, x, y)) {
        press_button(app, &BUTTONS[i], if shift { 2 } else { 1 });
        app.focus = Focus::Tray;
    } else if hit(areas.felt, x, y) {
        app.focus = Focus::Tray;
        if app.history_open {
            app.toggle_history();
        } else if app.pending() {
            app.submit_input();
        }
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
    fn shortcuts_build_a_pool_that_enter_throws() {
        let mut app = app(None);
        for c in ['2', '2', '2', '6', '+', '+'] {
            press(&mut app, KeyCode::Char(c));
        }
        assert_eq!(app.input, "3d6+d20+2");
        assert!(!app.is_busy());
        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.input, "3d6+2");
        press(&mut app, KeyCode::Enter);
        assert!(app.is_busy());
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(app.input, "adv d20");
        press(&mut app, KeyCode::Char(' '));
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
    fn brackets_set_the_target_and_x_clears_it() {
        let mut app = app(None);
        press(&mut app, KeyCode::Char('6'));
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.target, Some(11));
        press(&mut app, KeyCode::Char(']'));
        press(&mut app, KeyCode::Char(']'));
        press(&mut app, KeyCode::Char('['));
        assert_eq!(app.target, Some(12));
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.target, None);
    }

    #[test]
    fn esc_closes_history_then_clears_the_pool_then_quits() {
        let mut app = app(None);
        press(&mut app, KeyCode::Char('h'));
        assert!(app.history_open);
        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Esc);
        assert!(!app.history_open);
        assert!(app.pending());
        press(&mut app, KeyCode::Esc);
        assert!(!app.pending() && !app.should_quit);
        press(&mut app, KeyCode::Char('t'));
        assert!(app.settings.light);
        press(&mut app, KeyCode::Esc);
        assert!(app.should_quit);
    }

    #[test]
    fn mouse_builds_throws_and_picks_history() {
        let areas = Areas::new(Rect::new(0, 0, 120, 36));
        let mut app = app(None);
        click_at(&mut app, areas.buttons[1], &areas);
        click_at(&mut app, areas.buttons[1], &areas);
        assert_eq!(app.input, "2d6");
        assert!(!app.is_busy());
        click_at(&mut app, areas.felt, &areas);
        assert!(app.is_busy());
        for _ in 0..2 {
            app.advance();
            crate::tui::app::tests::skip_animation(&mut app);
        }
        app.advance();
        assert_eq!(app.history.len(), 1);
        assert_eq!(app.history[0].expression, "2d6");

        click_at(&mut app, areas.history_toggle, &areas);
        assert!(app.history_open);
        click_at(&mut app, areas.history_entry(1, 0).unwrap(), &areas);
        assert!(app.is_busy());

        click_at(&mut app, areas.prompt, &areas);
        assert_eq!(app.focus, Focus::Input);

        click_at(&mut app, areas.tray_dot, &areas);
        assert_eq!(app.settings.tray, 1);
        click_at(&mut app, areas.dice_dot, &areas);
        assert_eq!(app.settings.dice, 1);
        click_at(&mut app, areas.mode_toggle, &areas);
        assert!(app.settings.light);
        click_at(&mut app, areas.buttons[6], &areas);
        assert_eq!(app.input, "adv d20");
        assert_eq!(app.focus, Focus::Tray);
    }
}
