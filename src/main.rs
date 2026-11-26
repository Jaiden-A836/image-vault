use image_vault::app::{open_library, AppState};
use image_vault::graphics::{self, Preference};
use std::io::{self, stdout, Stdout};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event, KeyEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use forge_ui::QuietKitty;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

const USAGE: &str =
    "Usage: image-vault [--graphics auto|kitty|iterm2|sixel|halfblocks] [LIBRARY_ROOT]";

struct Options {
    graphics: Preference,
    root: Option<PathBuf>,
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Option<Options>, String> {
    let mut options = Options {
        graphics: Preference::Auto,
        root: None,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--graphics" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--graphics needs a value".to_string())?;
                options.graphics = value.parse()?;
            }
            flag if flag.starts_with("--graphics=") => {
                options.graphics = flag["--graphics=".len()..].parse()?;
            }
            flag if flag.starts_with('-') => return Err(format!("unknown option `{flag}`")),
            _ => options.root = Some(PathBuf::from(arg)),
        }
    }
    Ok(Some(options))
}

fn main() -> anyhow::Result<()> {
    // Resolve the palette to what this terminal can show (256 or 16 colors, or none).
    forge_ui::theme::init_default();
    let options = match parse_args(std::env::args().skip(1)) {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!("{USAGE}");
            return Ok(());
        }
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            std::process::exit(2);
        }
    };
    let (library, _paths) = open_library(options.root).context("open image library")?;

    enable_raw_mode()?;
    let mut out = stdout();
    execute!(
        out,
        EnterAlternateScreen,
        EnableMouseCapture,
        EnableBracketedPaste
    )?;
    // The terminal is asked what it can draw after raw mode starts and before keys are read.
    let picker = graphics::detect(options.graphics);
    let backend = CrosstermBackend::new(QuietKitty::new(out));
    let mut terminal = Terminal::new(backend)?;
    let mut app = AppState::new(library, picker);

    let result = run_loop(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        DisableBracketedPaste,
        DisableMouseCapture,
        LeaveAlternateScreen
    )?;
    terminal.show_cursor()?;
    result
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<QuietKitty<Stdout>>>,
    app: &mut AppState,
) -> anyhow::Result<()> {
    // Redraw about 20 times a second while pictures load, and at once on input.
    let tick = Duration::from_millis(50);
    loop {
        app.poll_background();
        terminal.draw(|f| image_vault::ui::draw(f, app))?;
        if app.should_quit {
            break;
        }
        if event::poll(tick)? {
            // Handle everything already waiting before drawing again.
            loop {
                match event::read()? {
                    Event::Key(key) if key.kind == KeyEventKind::Press => app.handle_key(key),
                    Event::Mouse(mouse) => app.handle_mouse(mouse),
                    Event::Paste(text) => app.handle_paste(&text),
                    _ => {}
                }
                if !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
    }
    let _ = io::Write::flush(&mut io::stdout());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Option<Options>, String> {
        parse_args(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn reads_a_root_and_a_graphics_mode() {
        let options = parse(&["--graphics", "kitty", "/tmp/vault"])
            .unwrap()
            .unwrap();
        assert_eq!(options.graphics, Preference::Kitty);
        assert_eq!(options.root, Some(PathBuf::from("/tmp/vault")));
    }

    #[test]
    fn rejects_unknown_options_and_modes() {
        assert!(parse(&["--nope"]).is_err());
        assert!(parse(&["--graphics", "vga"]).is_err());
        assert!(parse(&["--graphics"]).is_err());
    }

    #[test]
    fn help_stops_early() {
        assert!(parse(&["--help"]).unwrap().is_none());
    }
}
