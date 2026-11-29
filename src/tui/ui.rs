use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    widgets::{Block, Borders, Gauge, List, ListItem, Paragraph},
    style::{Style, Color},
};
use crate::cost::format_cost;
use super::app::{App, IterationEntryStatus};

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.size();

    let outer = Block::default()
        .borders(Borders::ALL)
        .title(format!(" autodev — {} ", app.project_name));

    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    render_inner(frame, app, inner);
}

fn render_inner(frame: &mut Frame, app: &App, area: Rect) {
    let ms_height = (app.milestones.len() as u16 + 2).max(3).min(10);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(ms_height),
            Constraint::Min(5),
            Constraint::Length(2),
        ])
        .split(area);

    // Milestones panel
    let ms_block = Block::default().borders(Borders::ALL).title("Milestones");
    let ms_inner = ms_block.inner(chunks[0]);
    frame.render_widget(ms_block, chunks[0]);

    if !app.milestones.is_empty() {
        let ms_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints(app.milestones.iter().map(|_| Constraint::Length(1)).collect::<Vec<_>>())
            .split(ms_inner);

        for (i, m) in app.milestones.iter().enumerate() {
            if i >= ms_rows.len() { break; }
            let ratio = if m.total == 0 { 0.0 } else { m.done as f64 / m.total as f64 };
            let gauge = Gauge::default()
                .label(format!("{} ({}/{})", m.name, m.done, m.total))
                .ratio(ratio);
            frame.render_widget(gauge, ms_rows[i]);
        }
    }

    // Log panel
    let log_block = Block::default().borders(Borders::ALL).title("Log");
    let log_inner = log_block.inner(chunks[1]);
    frame.render_widget(log_block, chunks[1]);

    let mut items: Vec<ListItem> = app.iterations.iter().map(|e| {
        let icon = match e.status {
            IterationEntryStatus::Done => "✓",
            IterationEntryStatus::Running => "⟳",
            IterationEntryStatus::Blocked => "✗",
        };
        let dur = e.duration_secs.map(|d| format!(" {}s", d)).unwrap_or_default();
        let hash = e.commit_hash.as_deref().unwrap_or("");
        ListItem::new(format!(
            "[{}] iter {}/{}  {} {}{}  {}",
            e.timestamp, e.iter_num, e.max_iter, icon, e.task, dur, hash
        ))
    }).collect();

    if !app.last_files.is_empty() {
        items.push(ListItem::new(format!("  files: {}", app.last_files.join(", ")))
            .style(Style::default().fg(Color::DarkGray)));
    }
    if let Some(t) = &app.last_tests {
        items.push(ListItem::new(format!("  tests: {}", t))
            .style(Style::default().fg(Color::DarkGray)));
    }

    let list = List::new(items);
    frame.render_widget(list, log_inner);

    // Cost footer
    let footer = Paragraph::new(format!(
        "cost: {}  tokens: ~{}k    q to quit",
        format_cost(app.cost.total_cost()),
        app.cost.total_tokens() / 1000
    ));
    frame.render_widget(footer, chunks[2]);
}
