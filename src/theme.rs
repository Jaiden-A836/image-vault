//! Industrial Forge styles for the TUI, resolved through `forge-ui` so they follow the
//! terminal's color support.

use forge_ui::theme as forge;
use ratatui::style::{Color, Modifier, Style};

pub fn background() -> Color {
    forge::background()
}

pub fn surface() -> Color {
    forge::surface()
}

pub fn raised() -> Color {
    forge::surface_raised()
}

pub fn accent() -> Color {
    forge::accent()
}

/// Page text on the app background.
pub fn base() -> Style {
    Style::new().fg(forge::text()).bg(forge::background())
}

/// Text on a panel.
pub fn panel() -> Style {
    Style::new().fg(forge::text()).bg(forge::surface())
}

pub fn muted() -> Style {
    Style::new().fg(forge::muted()).bg(forge::surface())
}

pub fn accent_style() -> Style {
    Style::new()
        .fg(forge::accent())
        .bg(forge::surface())
        .add_modifier(Modifier::BOLD)
}

pub fn border() -> Style {
    Style::new().fg(forge::border()).bg(forge::surface())
}

pub fn border_focus() -> Style {
    Style::new().fg(forge::accent()).bg(forge::surface())
}

/// A clickable control.
pub fn button() -> Style {
    Style::new().fg(forge::text()).bg(forge::surface_raised())
}

/// A control that is switched on, or the main action.
pub fn button_on() -> Style {
    forge::emphasis_style().add_modifier(Modifier::BOLD)
}

/// A control that cannot be used right now.
pub fn button_off() -> Style {
    Style::new().fg(forge::muted()).bg(forge::surface())
}

/// The selected row or cell.
pub fn selected() -> Style {
    Style::new()
        .fg(forge::text())
        .bg(forge::surface_raised())
        .add_modifier(forge::highlight_mod() | Modifier::BOLD)
}

pub fn ok() -> Style {
    Style::new().fg(forge::ok()).bg(forge::surface())
}

pub fn warn() -> Style {
    Style::new().fg(forge::warn()).bg(forge::surface())
}

pub fn error() -> Style {
    Style::new().fg(forge::err()).bg(forge::surface())
}

/// Top and bottom bars.
pub fn bar() -> Style {
    forge_ui::chrome::bar_style()
}

pub fn bar_dim() -> Style {
    forge_ui::chrome::dim_style()
}

/// The app name chip.
pub fn chip() -> Style {
    forge_ui::chrome::chip_style()
}
