//! Image preview, zoom, and simple editing controls.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;
use ratatui_image::Image;

use crate::app::{AppState, ViewerTool};
use crate::theme::{accent_style, muted_style, panel_style};

pub fn draw(f: &mut Frame, app: &mut AppState, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
        .split(area);

    draw_preview(f, app, cols[0]);
    draw_tools(f, app, cols[1]);
}

fn draw_preview(f: &mut Frame, app: &mut AppState, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Preview ")
        .title_style(accent_style())
        .style(panel_style());
    let inner = block.inner(area);
    f.render_widget(block, area);

    let Some(record) = app.selected_record() else {
        f.render_widget(
            Paragraph::new("No image selected. Open from Library (o).").style(muted_style()),
            inner,
        );
        return;
    };

    let library_path = app.library.absolute_path(&record.relative_path);
    app.ensure_viewer_loaded(&library_path);
    let path = app.viewer_image_path().unwrap_or(library_path);

    let (w, h) = app.scaled_cells(inner.width.max(1), inner.height.max(1));
    app.request_preview(path, w, h, crate::render::RenderSlot::Viewer);
    if let Some(protocol) = app.viewer_protocol.as_ref() {
        let widget = Image::new(protocol.as_ref());
        f.render_widget(widget, inner);
    } else {
        f.render_widget(
            Paragraph::new("Loading preview… Unicode half-blocks are used when Kitty, Sixel, and iTerm2 are unavailable.")
                .style(muted_style()),
            inner,
        );
    }
}

fn draw_tools(f: &mut Frame, app: &AppState, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Editor ")
        .title_style(accent_style())
        .style(panel_style());
    let inner = block.inner(area);
    f.render_widget(block, area);

    let tool = match app.viewer_tool {
        ViewerTool::Navigate => "Navigate",
        ViewerTool::Crop => "Crop (set region with h/j/k/l then Enter)",
        ViewerTool::Erase => "Eraser (h/j/k/l size, Enter apply)",
    };
    let undo = app
        .editor
        .as_ref()
        .map(|e| format!("undo:{} redo:{}", e.can_undo(), e.can_redo()))
        .unwrap_or_else(|| "no document".into());

    let lines = vec![
        Line::from(format!(
            "Zoom: {:.0}% ({:?})",
            app.viewer_zoom * 100.0,
            app.render.picker.protocol_type()
        )),
        Line::from(format!("Tool: {tool}")),
        Line::from(format!(
            "Region x:{} y:{} {}×{} (Shift+hjkl moves)",
            app.selection_rect.x,
            app.selection_rect.y,
            app.selection_rect.width,
            app.selection_rect.height
        )),
        Line::from(undo),
        Line::from(""),
        Line::from(Span::styled("Keys", accent_style())),
        Line::from("z/x/0 zoom | a apply resize"),
        Line::from("r rotate | H/V flip"),
        Line::from("c crop | e erase | Enter apply"),
        Line::from("u undo | y redo | s export copy"),
    ];
    f.render_widget(Paragraph::new(lines), inner);
}
