//! Library: collection chips, thumbnail grid or list, and the preview and details panel.

use forge_ui::text::truncate;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Wrap,
};
use ratatui::Frame;
use ratatui_image::Image;

use crate::app::{AppState, LibraryLayout};
use crate::library::ImageRecord;
use crate::render::{RenderSlot, Source, View};
use crate::theme;
use crate::ui::hit::Hit;
use crate::ui::widgets::chip_span;

/// Thumbnail cell size in terminal cells: border, picture, name, details, border.
const CELL_WIDTH: u16 = 22;
const CELL_HEIGHT: u16 = 11;
const THUMB_ROWS: u16 = 7;
/// The preview panel needs this much width to be worth showing.
const PREVIEW_MIN_AREA: u16 = 96;

pub fn draw(f: &mut Frame, app: &mut AppState, area: Rect) {
    let (left, right) = if area.width >= PREVIEW_MIN_AREA {
        let [left, right] =
            Layout::horizontal([Constraint::Min(40), Constraint::Length(38)]).areas(area);
        (left, Some(right))
    } else {
        (area, None)
    };
    draw_list_area(f, app, left);
    if let Some(right) = right {
        draw_preview(f, app, right);
    }
}

fn draw_list_area(f: &mut Frame, app: &mut AppState, area: Rect) {
    let title = format!(
        " Library \u{b7} {} of {} ",
        app.visible_len(),
        app.images.len()
    );
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border_focus())
        .style(theme::panel())
        .title(Span::styled(title, theme::accent_style()));
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height < 3 || inner.width < 10 {
        return;
    }
    let [chips, body] = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(inner);
    draw_chips(f, app, chips);
    app.hits.push(body, Hit::Library);
    if app.visible_len() == 0 {
        draw_empty(f, app, body);
        return;
    }
    match app.layout {
        LibraryLayout::Grid => draw_grid(f, app, body),
        LibraryLayout::List => draw_list(f, app, body),
    }
}

fn draw_chips(f: &mut Frame, app: &mut AppState, area: Rect) {
    let mut spans: Vec<Span> = Vec::new();
    let mut x = area.x;
    let mut put =
        |f: &mut Frame, label: String, on: bool, hit: Hit, hits: &mut crate::ui::hit::HitMap| {
            let (span, width) = chip_span(&label, on);
            if x + width > area.right() {
                return false;
            }
            hits.push(Rect::new(x, area.y, width, 1), hit);
            spans.push(span);
            spans.push(Span::raw(" "));
            x += width + 1;
            let _ = f;
            true
        };
    let all = app.filter.collection_id.is_none();
    put(f, "All".into(), all, Hit::Collection(None), &mut app.hits);
    let collections = app.collections.clone();
    for collection in &collections {
        let on = app.filter.collection_id == Some(collection.id);
        if !put(
            f,
            truncate(&collection.name, 18),
            on,
            Hit::Collection(Some(collection.id)),
            &mut app.hits,
        ) {
            break;
        }
    }
    if !app.filter.query.is_empty() {
        let label = format!("search: {} \u{d7}", truncate(&app.filter.query, 16));
        put(
            f,
            label,
            true,
            Hit::Command(crate::app::Command::ClearSearch),
            &mut app.hits,
        );
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)).style(theme::panel()),
        area,
    );
}

fn draw_empty(f: &mut Frame, app: &AppState, area: Rect) {
    let message = if app.images.is_empty() {
        vec![
            Line::from(Span::styled("The library is empty.", theme::accent_style())),
            Line::from(""),
            Line::from("Click Import and type a path, or drop image files or a folder here."),
            Line::from("Imports are copied into the library. Your originals stay where they are."),
        ]
    } else {
        vec![
            Line::from(Span::styled("No images match.", theme::accent_style())),
            Line::from(""),
            Line::from("Clear the search, the collection, or the favorites filter."),
        ]
    };
    f.render_widget(
        Paragraph::new(message)
            .style(theme::panel())
            .wrap(Wrap { trim: true }),
        Rect::new(
            area.x + 1,
            area.y + 1,
            area.width.saturating_sub(2),
            area.height.saturating_sub(1),
        ),
    );
}

fn draw_grid(f: &mut Frame, app: &mut AppState, area: Rect) {
    let scroll_width = 1;
    let usable = area.width.saturating_sub(scroll_width);
    let columns = (usable / CELL_WIDTH).max(1);
    let cell_width = usable / columns;
    let rows_visible = (area.height / CELL_HEIGHT).max(1);
    app.grid_columns = columns as usize;
    app.grid_rows = rows_visible as usize;
    app.keep_selection_visible();
    let total = app.visible_len();
    let total_rows = total.div_ceil(columns as usize);
    app.scroll_row = app
        .scroll_row
        .min(total_rows.saturating_sub(rows_visible as usize));
    let first = app.scroll_row * columns as usize;
    let last = (first + (rows_visible * columns) as usize).min(total);
    for index in first..last {
        let local = index - first;
        let column = (local % columns as usize) as u16;
        let row = (local / columns as usize) as u16;
        let cell = Rect::new(
            area.x + column * cell_width,
            area.y + row * CELL_HEIGHT,
            cell_width,
            CELL_HEIGHT,
        );
        draw_cell(f, app, index, cell);
    }
    if total_rows > rows_visible as usize {
        let track = Rect::new(area.right() - 1, area.y, 1, area.height);
        let mut state =
            ScrollbarState::new(total_rows - rows_visible as usize).position(app.scroll_row);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .thumb_style(theme::accent_style())
                .track_style(theme::muted()),
            track,
            &mut state,
        );
    }
}

fn draw_cell(f: &mut Frame, app: &mut AppState, index: usize, cell: Rect) {
    let Some(record) = app.record_at(index).cloned() else {
        return;
    };
    let highlighted = index == app.library_selection;
    let checked = app.selected.contains(&record.id);
    let border = if highlighted {
        theme::border_focus()
    } else {
        theme::border()
    };
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(if highlighted {
            BorderType::Thick
        } else {
            BorderType::Rounded
        })
        .border_style(border)
        .style(theme::panel());
    let inner = block.inner(cell);
    f.render_widget(block, cell);
    app.hits.push(cell, Hit::Item(index));
    if inner.height < 3 || inner.width < 4 {
        return;
    }
    let thumb = Rect::new(
        inner.x,
        inner.y,
        inner.width,
        inner.height.saturating_sub(2).min(THUMB_ROWS),
    );
    let key = format!("thumb:{}", record.relative_path);
    let path = app.image_path(&record);
    let cells = (thumb.width, thumb.height);
    let picture = app.picture(
        key.clone(),
        || Source::Path(path),
        View {
            upscale: true,
            ..View::default()
        },
        cells,
        RenderSlot::Thumb,
    );
    match picture {
        Some(protocol) => {
            let area = protocol.size();
            let target = forge_ui::centered(thumb, area.width, area.height);
            f.render_widget(Image::new(protocol.as_ref()), target);
        }
        None => {
            let failed = app.thumb_failures.contains_key(&key);
            let text = if failed {
                "cannot show"
            } else {
                "loading\u{2026}"
            };
            f.render_widget(
                Paragraph::new(text)
                    .style(theme::muted())
                    .alignment(ratatui::layout::Alignment::Center),
                Rect::new(thumb.x, thumb.y + thumb.height / 2, thumb.width, 1),
            );
        }
    }
    let name_row = Rect::new(inner.x, inner.bottom() - 2, inner.width, 1);
    let mark = if checked { "[\u{2713}]" } else { "[ ]" };
    let star = if record.favorite { "\u{2605}" } else { " " };
    let name_style = if highlighted {
        theme::selected()
    } else {
        theme::panel()
    };
    let name = truncate(
        &record.original_filename,
        inner.width.saturating_sub(5) as usize,
    );
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                mark,
                if checked {
                    theme::accent_style()
                } else {
                    theme::muted()
                },
            ),
            Span::styled(star, theme::accent_style()),
            Span::styled(format!(" {name}"), name_style),
        ]))
        .style(name_style),
        name_row,
    );
    app.hits
        .push(Rect::new(name_row.x, name_row.y, 3, 1), Hit::Check(index));
    let meta = format!("{}\u{d7}{} {}", record.width, record.height, record.format);
    f.render_widget(
        Paragraph::new(truncate(&meta, inner.width as usize)).style(theme::muted()),
        Rect::new(inner.x, inner.bottom() - 1, inner.width, 1),
    );
}

fn draw_list(f: &mut Frame, app: &mut AppState, area: Rect) {
    if area.height < 2 {
        return;
    }
    let header = Rect::new(area.x, area.y, area.width, 1);
    let rows_area = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    let wide = area.width >= 64;
    let name_width = if wide {
        area.width
            .saturating_sub(4 + 1 + 11 + 1 + 7 + 1 + 8 + 1 + 11) as usize
    } else {
        area.width.saturating_sub(6) as usize
    };
    let head = if wide {
        format!(
            "    {:<name_width$} {:>11} {:>7} {:>8} {:>11}",
            "Name", "Size", "Format", "Weight", "Imported"
        )
    } else {
        format!("    {:<name_width$}", "Name")
    };
    f.render_widget(
        Paragraph::new(truncate(&head, area.width as usize)).style(theme::accent_style()),
        header,
    );
    let visible = rows_area.height as usize;
    app.list_rows = visible.max(1);
    app.keep_selection_visible();
    let total = app.visible_len();
    app.list_scroll = app.list_scroll.min(total.saturating_sub(visible));
    for offset in 0..visible {
        let index = app.list_scroll + offset;
        let Some(record) = app.record_at(index).cloned() else {
            break;
        };
        let row = Rect::new(rows_area.x, rows_area.y + offset as u16, rows_area.width, 1);
        let style = if index == app.library_selection {
            theme::selected()
        } else {
            theme::panel()
        };
        let checked = app.selected.contains(&record.id);
        let mark = if checked { "[\u{2713}]" } else { "[ ]" };
        let star = if record.favorite { "\u{2605}" } else { " " };
        let name = truncate(&record.original_filename, name_width);
        let mut text = format!("{mark}{star}{name:<name_width$}");
        if wide {
            text.push_str(&format!(
                " {:>11} {:>7} {:>8} {:>11}",
                format!("{}\u{d7}{}", record.width, record.height),
                record.format,
                human_size(record.file_size),
                record.imported_at.format("%Y-%m-%d"),
            ));
        }
        f.render_widget(
            Paragraph::new(truncate(&text, row.width as usize)).style(style),
            row,
        );
        app.hits.push(row, Hit::Item(index));
        app.hits
            .push(Rect::new(row.x, row.y, 3, 1), Hit::Check(index));
    }
    if total > visible {
        let track = Rect::new(area.right() - 1, rows_area.y, 1, rows_area.height);
        let mut state = ScrollbarState::new(total - visible).position(app.list_scroll);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .thumb_style(theme::accent_style())
                .track_style(theme::muted()),
            track,
            &mut state,
        );
    }
}

fn draw_preview(f: &mut Frame, app: &mut AppState, area: Rect) {
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border())
        .style(theme::panel())
        .title(Span::styled(" Preview ", theme::accent_style()));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let Some(record) = app.selected_record() else {
        f.render_widget(
            Paragraph::new("Select an image to preview it.").style(theme::muted()),
            inner,
        );
        return;
    };
    let picture_height = (inner.height * 55 / 100).clamp(4, inner.height.saturating_sub(4));
    let [picture, details] =
        Layout::vertical([Constraint::Length(picture_height), Constraint::Min(0)]).areas(inner);
    let path = app.image_path(&record);
    let key = format!("preview:{}", record.relative_path);
    let cells = (picture.width, picture.height);
    if let Some(protocol) = app.picture(
        key,
        || Source::Path(path),
        View {
            upscale: true,
            ..View::default()
        },
        cells,
        RenderSlot::Library,
    ) {
        app.preview_last = Some(protocol);
    }
    if let Some(protocol) = app.preview_last.as_ref() {
        let size = protocol.size();
        let target = forge_ui::centered(picture, size.width, size.height);
        f.render_widget(Image::new(protocol.as_ref()), target);
    } else {
        f.render_widget(
            Paragraph::new("Loading preview\u{2026}").style(theme::muted()),
            picture,
        );
    }
    draw_details(f, &record, details);
}

fn draw_details(f: &mut Frame, record: &ImageRecord, area: Rect) {
    let label = |text: &str| Span::styled(format!("{text:<9}"), theme::muted());
    let value = |text: String| Span::styled(text, theme::panel());
    let mut lines = vec![
        Line::from(Span::styled(
            truncate(&record.original_filename, area.width as usize),
            Style::new().patch(theme::accent_style()),
        )),
        Line::from(vec![
            label("Size"),
            value(format!("{} \u{d7} {}", record.width, record.height)),
        ]),
        Line::from(vec![label("Format"), value(record.format.clone())]),
        Line::from(vec![label("File"), value(human_size(record.file_size))]),
        Line::from(vec![
            label("Imported"),
            value(record.imported_at.format("%Y-%m-%d %H:%M").to_string()),
        ]),
    ];
    if let Some(taken) = record.taken_at {
        lines.push(Line::from(vec![
            label("Taken"),
            value(taken.format("%Y-%m-%d %H:%M").to_string()),
        ]));
    }
    if let Some(exif) = record.exif_json.as_deref() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled("EXIF", theme::accent_style())));
        for part in exif.split(',').take(6) {
            lines.push(Line::from(Span::styled(
                truncate(
                    part.trim()
                        .trim_matches(|c| c == '{' || c == '}' || c == '"'),
                    area.width as usize,
                ),
                theme::muted(),
            )));
        }
    }
    f.render_widget(Paragraph::new(lines).style(theme::panel()), area);
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sizes() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(2048), "2.0 KiB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MiB");
    }
}
