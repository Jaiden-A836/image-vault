//! Terminal graphics selection.
//!
//! The terminal is asked which graphics protocol it answers (Kitty, Sixel, or iTerm2) and how
//! many pixels one cell is. If it does not answer, the environment is consulted, and the last
//! resort is Unicode half-blocks.

use std::str::FromStr;

use ratatui_image::picker::{Picker, ProtocolType};

/// Which graphics path the person asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Preference {
    /// Ask the terminal and use what it answers.
    #[default]
    Auto,
    Kitty,
    Iterm2,
    Sixel,
    /// Unicode half-blocks: works in any true-color terminal.
    Halfblocks,
}

impl FromStr for Preference {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        match text.to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "kitty" => Ok(Self::Kitty),
            "iterm2" | "iterm" => Ok(Self::Iterm2),
            "sixel" => Ok(Self::Sixel),
            "halfblocks" | "half-blocks" | "blocks" => Ok(Self::Halfblocks),
            other => Err(format!(
                "unknown graphics mode `{other}`; use auto, kitty, iterm2, sixel, or halfblocks"
            )),
        }
    }
}

/// Build the picker for this terminal. Call after raw mode is on and before keys are read.
pub fn detect(preference: Preference) -> Picker {
    let mut picker = match preference {
        Preference::Halfblocks => fallback_picker(),
        _ => Picker::from_query_stdio().unwrap_or_else(|_| fallback_picker()),
    };
    match preference {
        Preference::Auto => {
            if picker.protocol_type() == ProtocolType::Halfblocks {
                if let Some(protocol) = protocol_from_env(&Env::read()) {
                    picker.set_protocol_type(protocol);
                }
            }
        }
        Preference::Kitty => picker.set_protocol_type(ProtocolType::Kitty),
        Preference::Iterm2 => picker.set_protocol_type(ProtocolType::Iterm2),
        Preference::Sixel => picker.set_protocol_type(ProtocolType::Sixel),
        Preference::Halfblocks => {}
    }
    picker
}

/// Half-blocks with a typical cell size, for when the terminal cannot be asked.
fn fallback_picker() -> Picker {
    Picker::halfblocks()
}

/// Human label for the status line.
pub fn label(protocol: ProtocolType) -> &'static str {
    match protocol {
        ProtocolType::Halfblocks => "half-blocks",
        ProtocolType::Kitty => "Kitty",
        ProtocolType::Sixel => "Sixel",
        ProtocolType::Iterm2 => "iTerm2",
    }
}

/// The environment variables that identify a terminal.
#[derive(Default)]
pub struct Env {
    pub term: String,
    pub program: String,
    pub kitty_window: bool,
    pub multiplexed: bool,
}

impl Env {
    fn read() -> Self {
        let var = |name: &str| std::env::var(name).unwrap_or_default();
        Self {
            term: var("TERM"),
            program: var("TERM_PROGRAM"),
            kitty_window: std::env::var_os("KITTY_WINDOW_ID").is_some(),
            multiplexed: std::env::var_os("TMUX").is_some() || std::env::var_os("STY").is_some(),
        }
    }
}

/// A protocol the environment names, used only when the terminal did not answer the query.
pub fn protocol_from_env(env: &Env) -> Option<ProtocolType> {
    // A multiplexer swallows graphics sequences unless it passes them through.
    if env.multiplexed {
        return None;
    }
    let program = env.program.to_ascii_lowercase();
    if env.kitty_window
        || env.term.contains("kitty")
        || env.term.contains("ghostty")
        || program == "ghostty"
    {
        return Some(ProtocolType::Kitty);
    }
    match program.as_str() {
        "iterm.app" | "wezterm" | "mintty" | "vscode" | "tabby" | "hyper" => {
            Some(ProtocolType::Iterm2)
        }
        _ if env.term.contains("foot") || env.term.contains("mlterm") => Some(ProtocolType::Sixel),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(term: &str, program: &str) -> Env {
        Env {
            term: term.into(),
            program: program.into(),
            ..Env::default()
        }
    }

    #[test]
    fn parses_every_graphics_name() {
        assert_eq!("auto".parse(), Ok(Preference::Auto));
        assert_eq!("Kitty".parse(), Ok(Preference::Kitty));
        assert_eq!("iterm".parse(), Ok(Preference::Iterm2));
        assert_eq!("sixel".parse(), Ok(Preference::Sixel));
        assert_eq!("blocks".parse(), Ok(Preference::Halfblocks));
        assert!("nope".parse::<Preference>().is_err());
    }

    #[test]
    fn names_a_protocol_from_the_environment() {
        assert_eq!(
            protocol_from_env(&env("xterm-kitty", "")),
            Some(ProtocolType::Kitty)
        );
        assert_eq!(
            protocol_from_env(&env("xterm-256color", "iTerm.app")),
            Some(ProtocolType::Iterm2)
        );
        assert_eq!(protocol_from_env(&env("xterm-256color", "")), None);
    }

    #[test]
    fn a_multiplexer_hides_the_protocol() {
        let mut inside = env("xterm-kitty", "");
        inside.multiplexed = true;
        assert_eq!(protocol_from_env(&inside), None);
    }
}
