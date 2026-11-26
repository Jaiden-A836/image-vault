//! Batch conversion: format chips, quality track, output folder, and the images to convert.

use forge_ui::text::{truncate, truncate_start};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};
use ratatui::Frame;

use crate::app::AppState;
use crate::convert::supported_format_names;
use crate::theme;
use crate::ui::hit::Hit;
use crate::ui::widgets::{chip_span, draw_track};

pub fn draw(f: &mut Frame, app: &mut AppState, area: Rect) {
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border_focus())
        .style(theme::panel())
        .title(Span::styled(" Convert ", theme::accent_style()));
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height < 8 || inner.width < 30 {
        return;
    }
    let pad = Rect::new(
        inner.x + 2,
        inner.y + 1,
        inner.width.saturating_sub(4),
        inner.height - 1,
    );
    let [format_label, formats, _, quality_label, quality, _, folder_label, folder, _, images_label, images] =
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .areas(pad);
    f.render_widget(
        Paragraph::new("Output format").style(theme::accent_style()),
        format_label,
    );
    let mut x = formats.x;
    let mut spans = Vec::new();
    for name in supported_format_names() {
        let on = app.convert_format == *name;
        let (span, width) = chip_span(name, on);
        if x + width > formats.right() {
            break;
        }
        app.hits.push(
            Rect::new(x, formats.y, width, 1),
            Hit::Format((*name).to_string()),
        );
        spans.push(span);
        spans.push(Span::raw(" "));
        x += width + 1;
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)).style(theme::panel()),
        formats,
    );

    let jpeg = app.convert_format.eq_ignore_ascii_case("jpeg")
        || app.convert_format.eq_ignore_ascii_case("jpg");
    f.render_widget(
        Paragraph::new(if jpeg {
            "JPEG quality"
        } else {
            "JPEG quality (applies when the format is jpeg)"
        })
        .style(theme::accent_style()),
        quality_label,
    );
    let value = format!(" {:>3} ", app.convert_quality);
    let value_width = value.chars().count() as u16;
    let track = Rect::new(
        quality.x,
        quality.y,
        quality.width.saturating_sub(value_width + 1).min(60),
        1,
    );
    draw_track(f, track, (app.convert_quality as f32 - 1.0) / 99.0);
    app.hits.push(track, Hit::Quality);
    f.render_widget(
        Paragraph::new(value).style(theme::button()),
        Rect::new(track.right() + 1, quality.y, value_width, 1),
    );

    f.render_widget(
        Paragraph::new("Output folder (click Output folder in the toolbar to change it)")
            .style(theme::accent_style()),
        folder_label,
    );
    f.render_widget(
        Paragraph::new(truncate_start(
            &app.convert_output_dir.display().to_string(),
            folder.width as usize,
        ))
        .style(theme::panel()),
        folder,
    );

    let targets = app.convert_targets();
    let heading = if app.selected.is_empty() {
        format!("Images: all {} shown in the library", targets.len())
    } else {
        format!("Images: {} selected in the library", targets.len())
    };
    f.render_widget(
        Paragraph::new(heading).style(theme::accent_style()),
        images_label,
    );
    let mut lines: Vec<Line> = targets
        .iter()
        .take(images.height.saturating_sub(3) as usize)
        .map(|record| {
            Line::from(vec![
                Span::styled(
                    truncate(
                        &record.original_filename,
                        images.width.saturating_sub(24) as usize,
                    ),
                    theme::panel(),
                ),
                Span::styled(
                    format!(
                        "  {}\u{d7}{}  {}",
                        record.width, record.height, record.format
                    ),
                    theme::muted(),
                ),
            ])
        })
        .collect();
    if targets.len() > lines.len() {
        lines.push(Line::from(Span::styled(
            format!("\u{2026} and {} more", targets.len() - lines.len()),
            theme::muted(),
        )));
    }
    if targets.is_empty() {
        lines.push(Line::from(Span::styled(
            "Nothing to convert. Import images first.",
            theme::muted(),
        )));
    }
    if let Some(report) = app.last_report.as_ref() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(report.clone(), theme::ok())));
    }
    lines.push(Line::from(Span::styled(
        "Conversions write new files. Existing names gain -2, -3. Library originals are never replaced.",
        theme::muted(),
    )));
    f.render_widget(Paragraph::new(lines).style(theme::panel()), images);
}
