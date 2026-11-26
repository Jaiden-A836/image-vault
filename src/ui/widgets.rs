//! Small drawing helpers shared by the panels: buttons, chips, and tracks.

use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::Command;
use crate::theme;
use crate::ui::hit::{Hit, HitMap};

/// How a button looks and whether it reacts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Normal,
    On,
    Off,
}

#[derive(Clone, Debug)]
pub struct Button {
    pub label: String,
    pub command: Command,
    pub state: State,
}

impl Button {
    pub fn new(label: impl Into<String>, command: Command) -> Self {
        Self {
            label: label.into(),
            command,
            state: State::Normal,
        }
    }

    pub fn on(mut self, on: bool) -> Self {
        if on {
            self.state = State::On;
        }
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        if !enabled {
            self.state = State::Off;
        }
        self
    }

    fn width(&self) -> u16 {
        self.label.chars().count() as u16 + 2
    }

    fn style(&self) -> Style {
        match self.state {
            State::Normal => theme::button(),
            State::On => theme::button_on(),
            State::Off => theme::button_off(),
        }
    }
}

/// Draw buttons left to right from `row.x`, and a second group right-aligned. A button that
/// does not fit is skipped. Returns the column where the left group ended.
pub fn draw_buttons(
    f: &mut Frame,
    hits: &mut HitMap,
    row: Rect,
    left: &[Button],
    right: &[Button],
) -> u16 {
    let right_width: u16 = right.iter().map(|b| b.width() + 1).sum();
    let mut x = row.x;
    let limit = row.right().saturating_sub(right_width);
    for button in left {
        let width = button.width();
        if x + width > limit {
            break;
        }
        place(f, hits, Rect::new(x, row.y, width, 1), button);
        x += width + 1;
    }
    let mut rx = row.right().saturating_sub(right_width);
    for button in right {
        let width = button.width();
        if rx < x {
            break;
        }
        place(f, hits, Rect::new(rx, row.y, width, 1), button);
        rx += width + 1;
    }
    x
}

fn place(f: &mut Frame, hits: &mut HitMap, rect: Rect, button: &Button) {
    f.render_widget(
        Paragraph::new(format!(" {} ", button.label)).style(button.style()),
        rect,
    );
    if button.state != State::Off {
        hits.push(rect, Hit::Command(button.command.clone()));
    }
}

/// A thin track with a filled part and a knob: `━━━━●────`.
pub fn draw_track(f: &mut Frame, area: Rect, ratio: f32) {
    if area.width == 0 {
        return;
    }
    let ratio = ratio.clamp(0.0, 1.0);
    let knob = ((area.width.saturating_sub(1)) as f32 * ratio).round() as u16;
    let buffer = f.buffer_mut();
    for offset in 0..area.width {
        let (symbol, style) = if offset == knob {
            ("\u{25cf}", theme::accent_style())
        } else if offset < knob {
            ("\u{2501}", theme::accent_style())
        } else {
            ("\u{2500}", theme::muted())
        };
        buffer[(area.x + offset, area.y)]
            .set_symbol(symbol)
            .set_style(style);
    }
}

/// A one-line chip row item; returns its width.
pub fn chip_span(label: &str, on: bool) -> (Span<'static>, u16) {
    let text = format!(" {label} ");
    let width = text.chars().count() as u16;
    let style = if on {
        theme::button_on()
    } else {
        theme::button()
    };
    (Span::styled(text, style), width)
}

/// Draw `text` in the given style, clipped to `area`'s first row.
pub fn line(f: &mut Frame, area: Rect, text: impl Into<String>, style: Style) {
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(text.into(), style))),
        area,
    );
}
