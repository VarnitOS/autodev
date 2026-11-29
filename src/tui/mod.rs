pub mod app;
pub mod ui;
pub mod events;

use std::io::{self, stdout};
use crossterm::{
    ExecutableCommand,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, enable_raw_mode, disable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use app::App;
use events::EventResult;
use ui::render;

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = stdout().execute(LeaveAlternateScreen);
    }
}

pub fn run_tui(
    app: &mut App,
    mut tick: impl FnMut(&mut App) -> anyhow::Result<bool>,
) -> anyhow::Result<()> {
    enable_raw_mode()?;
    stdout().execute(EnterAlternateScreen)?;
    let _guard = TerminalGuard;

    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(backend)?;

    loop {
        terminal.draw(|f| render(f, app))?;

        match events::handle_events(app)? {
            EventResult::Quit => break,
            EventResult::Continue => {}
        }

        if !tick(app)? || app.should_quit {
            break;
        }
    }

    Ok(())
}
