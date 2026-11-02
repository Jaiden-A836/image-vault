//! Ratatui widgets and layout.

pub mod convert_panel;
pub mod library_panel;
pub mod viewer_panel;

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Tabs};
use ratatui::Frame;

use crate::app::{AppMode, AppState};
use crate::theme::{accent_style, panel_style, title_style, GRAPHITE, SLATE};

pub fn draw(f: &mut Frame, app: &mut AppState) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .split(f.area());

    draw_header(f, app, outer[0]);
    draw_body(f, app, outer[1]);
    draw_status(f, app, outer[2]);
}

fn draw_header(f: &mut Frame, app: &AppState, area: Rect) {
    let titles: Vec<Line> = ["Library", "Viewer / Editor", "Convert"]
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let mode_index = match app.mode {
                AppMode::Library => 0,
                AppMode::Viewer => 1,
                AppMode::Convert => 2,
            };
            let style = if mode_index == i {
                accent_style().add_modifier(Modifier::BOLD)
            } else {
                panel_style()
            };
            Line::from(Span::styled(format!(" {t} "), style))
        })
        .collect();
    let tabs = Tabs::new(titles)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(panel_style())
                .title(Span::styled(" Image-Vault ", title_style())),
        )
        .select(app.mode as usize)
        .style(panel_style())
        .highlight_style(accent_style());
    f.render_widget(tabs, area);
}

fn draw_body(f: &mut Frame, app: &mut AppState, area: Rect) {
    match app.mode {
        AppMode::Library => library_panel::draw(f, app, area),
        AppMode::Viewer => viewer_panel::draw(f, app, area),
        AppMode::Convert => convert_panel::draw(f, app, area),
    }
}

fn draw_status(f: &mut Frame, app: &AppState, area: Rect) {
    let help = match app.mode {
        AppMode::Library => "i import | / search | f favorites | x batch | e export original | Del delete | Enter viewer",
        AppMode::Viewer => "z/x/0 zoom | a resize | r/H/V | c/e crop-erase | u/y undo | s export",
        AppMode::Convert => "f format | [/] jpeg quality | d folder | Enter convert copies",
    };
    let msg = if app.input_mode != crate::app::InputMode::Normal {
        let label = match app.input_mode {
            crate::app::InputMode::Search => "Search",
            crate::app::InputMode::ImportPath => "Import",
            crate::app::InputMode::Rename => "Rename",
            crate::app::InputMode::SetOutputDir => "Output dir",
            crate::app::InputMode::CollectionName => "Collection",
            crate::app::InputMode::Normal => "",
        };
        format!("{label}: {} (Esc cancel, Enter confirm)", app.input_buffer)
    } else if app.status_message.is_empty() {
        help.to_string()
    } else {
        format!("{} | {}", app.status_message, help)
    };
    let p = Paragraph::new(msg).style(panel_style()).block(
        Block::default()
            .borders(Borders::TOP)
            .border_style(ratatui::style::Style::default().fg(SLATE))
            .style(ratatui::style::Style::default().bg(GRAPHITE)),
    );
    f.render_widget(p, area);
}
