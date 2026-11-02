use image_vault::app::{open_library, AppState};
use std::io::{self, stdout};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Context;
use crossterm::event::{self, Event, KeyEventKind, MouseEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

fn main() -> anyhow::Result<()> {
    let custom = std::env::args().nth(1).map(PathBuf::from);
    let (library, _paths) = open_library(custom).context("open image library")?;

    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(
        stdout,
        EnterAlternateScreen,
        crossterm::event::EnableMouseCapture
    )?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let picker = ratatui_image::picker::Picker::from_query_stdio()
        .unwrap_or_else(|_| ratatui_image::picker::Picker::from_fontsize((8, 16)));
    let mut app = AppState::new(library, picker);

    let tick = Duration::from_millis(100);
    let mut last_tick = Instant::now();
    let result = run_loop(&mut terminal, &mut app, tick, &mut last_tick);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        crossterm::event::DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    result
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AppState,
    tick: Duration,
    last_tick: &mut Instant,
) -> anyhow::Result<()> {
    loop {
        app.poll_background();
        terminal.draw(|f| image_vault::ui::draw(f, app))?;

        let timeout = tick.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => app.handle_key(key),
                Event::Mouse(mouse)
                    if mouse.kind == MouseEventKind::Down(crossterm::event::MouseButton::Left)
                        && mouse.row <= 2 =>
                {
                    app.mode = match mouse.column / 10 {
                        0 => image_vault::app::AppMode::Library,
                        1 => image_vault::app::AppMode::Viewer,
                        _ => image_vault::app::AppMode::Convert,
                    };
                }
                _ => {}
            }
        }
        if last_tick.elapsed() >= tick {
            *last_tick = Instant::now();
        }
        if app.should_quit {
            break;
        }
    }
    Ok(())
}
