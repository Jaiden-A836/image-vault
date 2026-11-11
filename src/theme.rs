//! Industrial Forge color palette for the TUI (via `forge-tui`).

use forge_tui::rgb;
use ratatui::style::Color;

pub const GRAPHITE: Color = Color::Rgb(rgb::GRAPHITE.0, rgb::GRAPHITE.1, rgb::GRAPHITE.2);
pub const SLATE: Color = Color::Rgb(rgb::SLATE.0, rgb::SLATE.1, rgb::SLATE.2);
pub const BURNT_ORANGE: Color =
    Color::Rgb(rgb::BURNT_ORANGE.0, rgb::BURNT_ORANGE.1, rgb::BURNT_ORANGE.2);
pub const RUST_RED: Color = Color::Rgb(rgb::RUST_RED.0, rgb::RUST_RED.1, rgb::RUST_RED.2);
pub const STEEL: Color = Color::Rgb(rgb::STEEL.0, rgb::STEEL.1, rgb::STEEL.2);
pub const WARM_LIGHT: Color = Color::Rgb(rgb::WARM_LIGHT.0, rgb::WARM_LIGHT.1, rgb::WARM_LIGHT.2);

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
