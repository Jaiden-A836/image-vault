//! Library grid, search, and metadata panel.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, List, ListItem, Paragraph, Row, Table};
use ratatui::Frame;
use ratatui_image::Image;

use crate::app::AppState;
use crate::theme::{accent_style, muted_style, panel_style, selected_style, WARM_LIGHT};

pub fn draw(f: &mut Frame, app: &mut AppState, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(65), Constraint::Percentage(35)])
        .split(area);

    draw_grid(f, app, cols[0]);
    draw_details(f, app, cols[1]);
}

fn draw_grid(f: &mut Frame, app: &mut AppState, area: Rect) {
    let filter_line = format!(
        "Search: {} | Favorites: {}",
        if app.filter.query.is_empty() {
            "(none)".into()
        } else {
            app.filter.query.clone()
        },
        if app.filter.favorites_only {
            "on"
        } else {
            "off"
        }
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Library ")
        .title_style(accent_style())
        .style(panel_style());
    let inner = block.inner(area);
    f.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(inner);
    f.render_widget(Paragraph::new(filter_line).style(muted_style()), chunks[0]);

    let owned: Vec<(usize, bool, bool, String, String, String)> = app
        .filtered_images()
        .iter()
        .enumerate()
        .map(|(i, img)| {
            (
                i,
                img.favorite,
                app.convert_selected.contains(&img.id),
                img.original_filename.clone(),
                format!("{}×{}", img.width, img.height),
                img.format.clone(),
            )
        })
        .collect();
    let visible = chunks[1].height.saturating_sub(2) as usize;
    let visible = visible.max(1);
    if app.library_selection < app.list_scroll {
        app.list_scroll = app.library_selection;
    } else if app.library_selection >= app.list_scroll + visible {
        app.list_scroll = app.library_selection + 1 - visible;
    }
    app.list_hit = Some((chunks[1].y + 1, chunks[1].height));
    let rows: Vec<Row> = owned
        .into_iter()
        .skip(app.list_scroll)
        .take(visible)
        .map(|(i, favorite, picked, name, dims, format)| {
            let mark = if picked { "✓ " } else { "  " };
            let star = if favorite { "★ " } else { "  " };
            let style = if i == app.library_selection {
                selected_style()
            } else {
                panel_style()
            };
            Row::new(vec![
                Cell::from(format!("{mark}{star}{name}")).style(style),
                Cell::from(dims).style(style),
                Cell::from(format).style(style),
            ])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Percentage(55),
            Constraint::Percentage(25),
            Constraint::Percentage(20),
        ],
    )
    .header(
        Row::new(vec!["Name", "Size", "Format"])
            .style(accent_style())
            .bottom_margin(1),
    )
    .column_spacing(1);
    f.render_widget(table, chunks[1]);
}

fn draw_details(f: &mut Frame, app: &mut AppState, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Details ")
        .title_style(accent_style())
        .style(panel_style());
    let inner = block.inner(area);
    f.render_widget(block, area);

    let Some(record) = app.selected_record() else {
        f.render_widget(
            Paragraph::new("Select an image or import with `i`.").style(muted_style()),
            inner,
        );
        return;
    };

    let size_kb = record.file_size as f64 / 1024.0;
    let mut lines = vec![
        Line::from(vec![
            Span::styled("File: ", accent_style()),
            Span::styled(&record.original_filename, Style::default().fg(WARM_LIGHT)),
        ]),
        Line::from(format!("Dimensions: {} × {}", record.width, record.height)),
        Line::from(format!("Format: {}", record.format)),
        Line::from(format!("Size: {size_kb:.1} KiB")),
        Line::from(format!(
            "Imported: {}",
            record.imported_at.format("%Y-%m-%d %H:%M")
        )),
    ];
    if let Some(t) = record.taken_at {
        lines.push(Line::from(format!("Taken: {}", t.format("%Y-%m-%d %H:%M"))));
    }
    if let Some(ref exif) = record.exif_json {
        let preview: String = exif.chars().take(200).collect();
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled("EXIF (preview):", accent_style())));
        lines.push(Line::from(preview));
    }

    let collection_names: Vec<String> = app.collections.iter().map(|c| c.name.clone()).collect();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(6),
            Constraint::Length(8),
            Constraint::Length(6),
        ])
        .split(inner);
    f.render_widget(Paragraph::new(lines), chunks[0]);
    let path = app.library.absolute_path(&record.relative_path);
    let (pw, ph) = (chunks[1].width.max(1), chunks[1].height.max(1));
    app.request_preview(path, pw, ph, crate::render::RenderSlot::Library);
    if let Some(protocol) = app.library_protocol.as_ref() {
        f.render_widget(Image::new(protocol.as_ref()), chunks[1]);
    } else {
        f.render_widget(
            Paragraph::new(
                "Preview loading (half-blocks if the terminal has no graphics protocol).",
            )
            .style(muted_style()),
            chunks[1],
        );
    }
    let collections: Vec<ListItem> = collection_names
        .iter()
        .map(|n| ListItem::new(n.as_str()))
        .collect();
    f.render_widget(
        List::new(collections).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Collections ")
                .style(panel_style()),
        ),
        chunks[1],
    );
}
