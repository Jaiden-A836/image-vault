//! Ratatui widgets and layout.

pub mod convert_panel;
pub mod hit;
pub mod library_panel;
pub mod viewer_panel;
pub mod widgets;

use forge_ui::text::truncate;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};
use ratatui::Frame;

use crate::app::{AppMode, AppState, Command, Confirm, InputMode, LibraryLayout, ViewerTool};
use crate::theme;
use crate::ui::hit::Hit;
use crate::ui::widgets::{draw_buttons, Button};

pub fn draw(f: &mut Frame, app: &mut AppState) {
    app.hits.clear();
    let area = f.area();
    f.render_widget(Block::new().style(theme::base()), area);
    let [top, tools, body, status] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .areas(area);
    draw_top(f, app, top);
    draw_toolbar(f, app, tools);
    match app.mode {
        AppMode::Library => library_panel::draw(f, app, body),
        AppMode::Viewer => viewer_panel::draw(f, app, body),
        AppMode::Convert => convert_panel::draw(f, app, body),
    }
    draw_status(f, app, status);
    if app.confirm.is_some() {
        draw_confirm(f, app, area);
    }
}

fn draw_top(f: &mut Frame, app: &mut AppState, area: Rect) {
    f.render_widget(Block::new().style(theme::bar()), area);
    let mut x = area.x;
    let name = " Image-Vault ";
    let width = name.chars().count() as u16;
    f.render_widget(
        Paragraph::new(name).style(theme::chip()),
        Rect::new(x, area.y, width, 1),
    );
    x += width + 1;
    for (index, mode) in AppMode::ALL.into_iter().enumerate() {
        let label = format!(" {} {} ", index + 1, mode.title());
        let width = label.chars().count() as u16;
        if x + width > area.right() {
            break;
        }
        let rect = Rect::new(x, area.y, width, 1);
        let style = if app.mode == mode {
            theme::button_on()
        } else {
            theme::bar()
        };
        f.render_widget(Paragraph::new(label).style(style), rect);
        app.hits.push(rect, Hit::Tab(mode));
        x += width;
    }
    let summary = format!(
        "{} images \u{b7} {} selected \u{b7} {} ",
        app.images.len(),
        app.selected.len(),
        app.protocol_label
    );
    let width = summary.chars().count() as u16;
    if area.right() > x + width {
        f.render_widget(
            Paragraph::new(summary).style(theme::bar_dim()),
            Rect::new(area.right() - width, area.y, width, 1),
        );
    }
}

fn draw_toolbar(f: &mut Frame, app: &mut AppState, area: Rect) {
    f.render_widget(Block::new().style(theme::panel()), area);
    let has_image = app.selected_record().is_some();
    let (left, right): (Vec<Button>, Vec<Button>) = match app.mode {
        AppMode::Library => (
            vec![
                Button::new("Import", Command::Import),
                Button::new("Search", Command::Search).on(!app.filter.query.is_empty()),
                Button::new("\u{2605} Favorites", Command::ToggleFavoritesFilter)
                    .on(app.filter.favorites_only),
                Button::new(
                    match app.layout {
                        LibraryLayout::Grid => "List",
                        LibraryLayout::List => "Grid",
                    },
                    Command::ToggleLayout,
                ),
                Button::new("Open", Command::OpenViewer).enabled(has_image),
                Button::new("Select", Command::ToggleSelect).enabled(has_image),
                Button::new("Favorite", Command::ToggleFavorite).enabled(has_image),
                Button::new("Rename", Command::Rename).enabled(has_image),
                Button::new("Collection", Command::AddToCollection).enabled(has_image),
                Button::new("Export", Command::ExportOriginal).enabled(has_image),
            ],
            vec![Button::new("Delete", Command::Delete).enabled(has_image)],
        ),
        AppMode::Viewer => {
            let loaded = app.editor.is_some();
            let (can_undo, can_redo) = app
                .editor
                .as_ref()
                .map_or((false, false), |e| (e.can_undo(), e.can_redo()));
            (
                vec![
                    Button::new("\u{25c0} Prev", Command::PreviousImage).enabled(has_image),
                    Button::new("Next \u{25b6}", Command::NextImage).enabled(has_image),
                    Button::new("Rotate", Command::Rotate).enabled(loaded),
                    Button::new("Flip H", Command::FlipHorizontal).enabled(loaded),
                    Button::new("Flip V", Command::FlipVertical).enabled(loaded),
                    Button::new("Crop", Command::ToolCrop)
                        .on(app.viewer_tool == ViewerTool::Crop)
                        .enabled(loaded),
                    Button::new("Erase", Command::ToolErase)
                        .on(app.viewer_tool == ViewerTool::Erase)
                        .enabled(loaded),
                    Button::new("Apply", Command::ApplyRegion)
                        .enabled(app.viewer_tool != ViewerTool::Navigate && app.region.is_some()),
                    Button::new("Resize", Command::Resize).enabled(loaded),
                    Button::new("Undo", Command::Undo).enabled(can_undo),
                    Button::new("Redo", Command::Redo).enabled(can_redo),
                    Button::new("\u{2212}", Command::ZoomOut).enabled(loaded),
                    Button::new("Fit", Command::ZoomFit).enabled(loaded),
                    Button::new("+", Command::ZoomIn).enabled(loaded),
                ],
                vec![
                    Button::new("Save copy", Command::SaveCopy).enabled(loaded),
                    Button::new("Library", Command::SetMode(AppMode::Library)),
                ],
            )
        }
        AppMode::Convert => (
            vec![
                Button::new("Library", Command::SetMode(AppMode::Library)),
                Button::new("Output folder", Command::SetOutputDir),
            ],
            vec![Button::new(
                format!(
                    "Convert {} \u{2192} {}",
                    app.convert_targets().len(),
                    app.convert_format
                ),
                Command::RunConvert,
            )
            .on(true)
            .enabled(!app.convert_targets().is_empty())],
        ),
    };
    draw_buttons(f, &mut app.hits, area, &left, &right);
}

fn draw_status(f: &mut Frame, app: &AppState, area: Rect) {
    f.render_widget(Block::new().style(theme::bar()), area);
    if app.input_mode != InputMode::Normal {
        let prompt = format!(" {} \u{25b8} ", app.input_mode.label());
        let cursor = "\u{2588}";
        let hint = "  Enter confirm, Esc cancel";
        let line = Line::from(vec![
            Span::styled(prompt, theme::chip()),
            Span::styled(
                format!(" {}{cursor}", app.input_buffer),
                theme::bar().add_modifier(Modifier::BOLD),
            ),
            Span::styled(hint, theme::bar_dim()),
        ]);
        f.render_widget(Paragraph::new(line).style(theme::bar()), area);
        return;
    }
    let hint = match app.mode {
        AppMode::Library => {
            "click select \u{b7} double-click open \u{b7} wheel scroll \u{b7} drop files to import \u{b7} q quit"
        }
        AppMode::Viewer => {
            "wheel zoom \u{b7} drag pan or mark a region \u{b7} \u{2190}\u{2192} images \u{b7} Esc back"
        }
        AppMode::Convert => "click a format, drag the quality track \u{b7} Enter converts \u{b7} Esc back",
    };
    let width = area.width as usize;
    let text = if app.status_message.is_empty() {
        format!(" {hint}")
    } else {
        format!(" {}  \u{b7}  {hint}", app.status_message)
    };
    f.render_widget(
        Paragraph::new(truncate(&text, width)).style(theme::bar_dim()),
        area,
    );
}

fn draw_confirm(f: &mut Frame, app: &mut AppState, area: Rect) {
    let Some(Confirm::Delete { label, .. }) = app.confirm.clone() else {
        return;
    };
    forge_ui::dim_backdrop(f, area);
    let rect = forge_ui::centered(area, 56.min(area.width), 7.min(area.height));
    f.render_widget(Clear, rect);
    let block = forge_ui::overlay_block(
        " Delete from library ".to_string(),
        " y / Enter delete \u{b7} n / Esc cancel ".to_string(),
    );
    let inner = block.inner(rect);
    f.render_widget(block, rect);
    let message = format!(
        "Delete {label}? The library copy is removed. Original files elsewhere are not touched."
    );
    f.render_widget(
        Paragraph::new(message)
            .style(theme::panel())
            .wrap(ratatui::widgets::Wrap { trim: true }),
        Rect::new(
            inner.x + 1,
            inner.y,
            inner.width.saturating_sub(2),
            inner.height.saturating_sub(2),
        ),
    );
    let row = Rect::new(inner.x, inner.bottom().saturating_sub(1), inner.width, 1);
    let left = [Button::new("Delete", Command::ConfirmYes).on(true)];
    let right = [Button::new("Cancel", Command::ConfirmNo)];
    draw_buttons(
        f,
        &mut app.hits,
        Rect::new(row.x + 1, row.y, row.width.saturating_sub(2), 1),
        &left,
        &right,
    );
}
