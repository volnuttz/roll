//! Full-screen terminal UI (`roll --tui`): an ASCII version of the `--3d`
//! window, with the dice thrown by the same physics and drawn as text.

pub mod app;
pub mod ascii3d;
pub mod event;
pub mod layout;
pub mod theme;
pub mod ui;

use crossterm::ExecutableCommand as _;
use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use rand::SeedableRng;
use rand::rngs::StdRng;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Rect;
use std::collections::HashMap;
use std::io::{self, stdout};
use std::time::Duration;

use app::App;
use layout::Areas;

// ── Terminal wrapper with drop-based cleanup ─────────────────────────────────

struct TerminalGuard {
    terminal: Terminal<CrosstermBackend<io::Stdout>>,
}

impl TerminalGuard {
    fn new() -> io::Result<Self> {
        enable_raw_mode()?;
        stdout().execute(EnterAlternateScreen)?;
        stdout().execute(EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout());
        let terminal = Terminal::new(backend)?;
        Ok(Self { terminal })
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = stdout().execute(DisableMouseCapture);
        let _ = disable_raw_mode();
        let _ = stdout().execute(LeaveAlternateScreen);
    }
}

// ── Public entry point ───────────────────────────────────────────────────────

/// Run the TUI. `initial` is rolled straight away; `presets` maps preset
/// names to expressions. Every roll is printed once the screen is restored.
pub fn run(initial: Option<&str>, presets: HashMap<String, String>) -> io::Result<()> {
    let presets = presets
        .into_iter()
        .map(|(name, expr)| (name.to_lowercase(), expr))
        .collect();
    let mut app = App::new(initial, presets, StdRng::from_rng(&mut rand::rng()));

    {
        let mut guard = TerminalGuard::new()?;
        loop {
            let size = guard.terminal.size()?;
            let areas = Areas::new(Rect::new(0, 0, size.width, size.height));
            app.tray_cells = (areas.felt.width.max(1), areas.felt.height.max(1));
            app.advance();
            guard.terminal.draw(|f| ui::draw(f, &app, &areas))?;

            let timeout = if app.is_busy() {
                Duration::from_millis(16)
            } else {
                Duration::from_millis(250)
            };
            if let Some(event) = event::poll_event(timeout)? {
                event::handle_event(&mut app, &event, &areas);
            }
            if app.should_quit {
                break;
            }
        }
    }

    for line in &app.log {
        println!("{line}");
    }
    Ok(())
}
