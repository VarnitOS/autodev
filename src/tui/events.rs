use std::time::Duration;
use crossterm::event::{self, Event, KeyCode, KeyModifiers};

pub enum EventResult {
    Continue,
    Quit,
}

pub fn handle_events(app: &mut super::app::App) -> anyhow::Result<EventResult> {
    if event::poll(Duration::from_millis(50))? {
        if let Event::Key(key) = event::read()? {
            match key.code {
                KeyCode::Char('q') => {
                    app.should_quit = true;
                    return Ok(EventResult::Quit);
                }
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    app.should_quit = true;
                    return Ok(EventResult::Quit);
                }
                _ => {}
            }
        }
    }
    Ok(EventResult::Continue)
}
