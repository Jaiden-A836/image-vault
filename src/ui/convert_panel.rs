//! Batch conversion UI.

use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::app::AppState;
use crate::convert::supported_format_names;
use crate::theme::{accent_style, panel_style};

pub fn draw(f: &mut Frame, app: &AppState, area: ratatui::layout::Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Convert ")
        .title_style(accent_style())
        .style(panel_style());
    let inner = block.inner(area);
    f.render_widget(block, area);

    let formats = supported_format_names().join(", ");
    let selection_count = app.convert_selected.len();
    let lines = vec![
        Line::from(format!("Output format: {}", app.convert_format)),
        Line::from(format!("JPEG quality: {}", app.convert_quality)),
        Line::from(format!(
            "Output directory: {}",
            app.convert_output_dir.display()
        )),
        Line::from(format!("Selected images: {selection_count}")),
        Line::from(""),
        Line::from(Span::styled("Supported formats:", accent_style())),
        Line::from(formats),
        Line::from(""),
        Line::from("Enter writes new files. Existing names gain a numeric suffix."),
        Line::from("Library originals are not replaced. JPEG quality applies to jpeg only."),
        Line::from("Empty selection converts the current filtered library list."),
    ];
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0)])
        .split(inner);
    f.render_widget(Paragraph::new(lines), chunks[0]);
}
