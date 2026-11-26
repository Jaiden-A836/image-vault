//! Viewer and editor: the picture with zoom, pan, and region marking, and the info panel.

use forge_ui::text::truncate;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph, Wrap};
use ratatui::Frame;
use ratatui_image::Image;

use crate::app::{AppState, ViewerTool};
use crate::render::{RenderSlot, Source, View};
use crate::theme;
use crate::ui::hit::Hit;

const INFO_WIDTH: u16 = 32;
const INFO_MIN_AREA: u16 = 84;

pub fn draw(f: &mut Frame, app: &mut AppState, area: Rect) {
    app.ensure_viewer_loaded();
    let (canvas, info) = if area.width >= INFO_MIN_AREA {
        let [canvas, info] =
            Layout::horizontal([Constraint::Min(30), Constraint::Length(INFO_WIDTH)]).areas(area);
        (canvas, Some(info))
    } else {
        (area, None)
    };
    draw_canvas(f, app, canvas);
    if let Some(info) = info {
        draw_info(f, app, info);
    }
}

fn draw_canvas(f: &mut Frame, app: &mut AppState, area: Rect) {
    let title = match (app.selected_record(), app.document_size()) {
        (Some(record), Some((width, height))) => format!(
            " {} \u{b7} {width}\u{d7}{height} \u{b7} {:.0}% ",
            truncate(&record.original_filename, 40),
            app.viewer_zoom * 100.0
        ),
        _ => " Viewer ".to_string(),
    };
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border_focus())
        .style(theme::panel())
        .title(Span::styled(title, theme::accent_style()));
    let inner = block.inner(area);
    f.render_widget(block, area);
    app.hits.push(inner, Hit::Canvas);
    app.viewer_fit = Rect::default();
    if app.selected_record().is_none() {
        f.render_widget(
            Paragraph::new("No image selected. Pick one in the Library and open it.")
                .style(theme::muted()),
            inner,
        );
        return;
    }
    let Some(image) = app.viewer_image.clone() else {
        f.render_widget(
            Paragraph::new("Opening\u{2026}").style(theme::muted()),
            inner,
        );
        return;
    };
    let visible = app.visible_source();
    let overlay = app.overlay();
    let key = format!("view:{}:{visible:?}:{overlay:?}", app.viewer_rev);
    let cells = (inner.width, inner.height);
    if let Some(protocol) = app.picture(
        key,
        || Source::Image(image),
        View {
            crop: visible,
            overlay,
            upscale: true,
        },
        cells,
        RenderSlot::Viewer,
    ) {
        app.viewer_last = Some((protocol, visible));
    }
    match app.viewer_last.clone() {
        Some((protocol, shown)) => {
            let size = protocol.size();
            let target = forge_ui::centered(inner, size.width, size.height);
            app.viewer_fit = target;
            app.viewer_visible = shown;
            f.render_widget(Image::new(protocol.as_ref()), target);
        }
        None => {
            f.render_widget(
                Paragraph::new("Preparing the picture\u{2026}").style(theme::muted()),
                inner,
            );
        }
    }
}

fn draw_info(f: &mut Frame, app: &AppState, area: Rect) {
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border())
        .style(theme::panel())
        .title(Span::styled(" Editor ", theme::accent_style()));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let label = |text: &str| Span::styled(format!("{text:<9}"), theme::muted());
    let value = |text: String| Span::styled(text, theme::panel());
    let tool = match app.viewer_tool {
        ViewerTool::Navigate => "Navigate",
        ViewerTool::Crop => "Crop",
        ViewerTool::Erase => "Erase",
    };
    let (undo, redo) = app
        .editor
        .as_ref()
        .map_or((false, false), |e| (e.can_undo(), e.can_redo()));
    let mut lines = vec![
        Line::from(Span::styled("View", theme::accent_style())),
        Line::from(vec![
            label("Zoom"),
            value(format!("{:.0}%", app.viewer_zoom * 100.0)),
        ]),
        Line::from(vec![label("Tool"), value(tool.to_string())]),
        Line::from(vec![
            label("Graphics"),
            value(app.protocol_label.to_string()),
        ]),
        Line::from(""),
    ];
    if let Some(region) = app
        .region
        .filter(|_| app.viewer_tool != ViewerTool::Navigate)
    {
        lines.push(Line::from(Span::styled("Region", theme::accent_style())));
        lines.push(Line::from(vec![
            label("Origin"),
            value(format!("{}, {}", region.x, region.y)),
        ]));
        lines.push(Line::from(vec![
            label("Size"),
            value(format!("{} \u{d7} {}", region.width, region.height)),
        ]));
        lines.push(Line::from(Span::styled(
            "Drag on the picture to move the corner. Apply or Enter commits.",
            theme::muted(),
        )));
        lines.push(Line::from(""));
    }
    lines.push(Line::from(Span::styled("History", theme::accent_style())));
    lines.push(Line::from(vec![
        label("Undo"),
        value(if undo { "available" } else { "-" }.to_string()),
    ]));
    lines.push(Line::from(vec![
        label("Redo"),
        value(if redo { "available" } else { "-" }.to_string()),
    ]));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled("Keys", theme::accent_style())));
    for text in [
        "\u{2190} \u{2192}  previous, next",
        "wheel  zoom at the pointer",
        "drag  pan when zoomed",
        "r H V  rotate, flip",
        "c e  crop, erase a region",
        "a  resize   u y  undo, redo",
        "s  save an edited copy",
    ] {
        lines.push(Line::from(Span::styled(text, theme::muted())));
    }
    f.render_widget(
        Paragraph::new(lines)
            .style(theme::panel())
            .wrap(Wrap { trim: false }),
        inner,
    );
}
