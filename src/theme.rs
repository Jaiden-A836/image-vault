//! Industrial Forge color palette for the TUI.

use ratatui::style::Color;

pub const GRAPHITE: Color = Color::Rgb(0x17, 0x1B, 0x21);
pub const SLATE: Color = Color::Rgb(0x34, 0x3B, 0x46);
pub const BURNT_ORANGE: Color = Color::Rgb(0xD9, 0x78, 0x39);
pub const RUST_RED: Color = Color::Rgb(0xA9, 0x4E, 0x3B);
pub const STEEL: Color = Color::Rgb(0x8F, 0x9C, 0xAC);
pub const WARM_LIGHT: Color = Color::Rgb(0xE5, 0xE8, 0xEE);

pub fn title_style() -> ratatui::style::Style {
    ratatui::style::Style::default()
        .fg(WARM_LIGHT)
        .bg(SLATE)
        .add_modifier(ratatui::style::Modifier::BOLD)
}

pub fn accent_style() -> ratatui::style::Style {
    ratatui::style::Style::default().fg(BURNT_ORANGE)
}

pub fn muted_style() -> ratatui::style::Style {
    ratatui::style::Style::default().fg(STEEL)
}

pub fn error_style() -> ratatui::style::Style {
    ratatui::style::Style::default().fg(RUST_RED)
}

pub fn selected_style() -> ratatui::style::Style {
    ratatui::style::Style::default()
        .fg(WARM_LIGHT)
        .bg(BURNT_ORANGE)
}

pub fn panel_style() -> ratatui::style::Style {
    ratatui::style::Style::default().fg(WARM_LIGHT).bg(GRAPHITE)
}
