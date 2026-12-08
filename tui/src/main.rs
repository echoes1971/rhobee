mod api;
mod app;
mod config;
mod rendering;

use std::{
    error::Error,
    io::{self, Stdout},
    time::Duration,
};

use app::App;
use config::{normalize_language, AppConfig};
use crossterm::{
    event::{self, Event, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};

fn main() -> Result<(), Box<dyn Error>> {
    let config = AppConfig::load_or_create()?;
    let mut terminal = setup_terminal()?;
    let result = run_app(&mut terminal, config);
    let restore_result = restore_terminal(&mut terminal);

    result?;
    restore_result?;
    Ok(())
}

fn setup_terminal() -> Result<Terminal<CrosstermBackend<Stdout>>, Box<dyn Error>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    if let Err(error) = execute!(stdout, EnterAlternateScreen) {
        let _ = disable_raw_mode();
        return Err(error.into());
    }
    Ok(Terminal::new(CrosstermBackend::new(stdout))?)
}

fn restore_terminal(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
) -> Result<(), Box<dyn Error>> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}

fn run_app(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    mut config: AppConfig,
) -> io::Result<()> {
    if let Ok(base_url) = std::env::var("RHOBEE_URL") {
        config.url = base_url;
    }
    if let Ok(language) = std::env::var("RHOBEE_LANGUAGE") {
        config.language = language;
    }
    let mut app = App::new(
        config.url,
        config.home_obj_id,
        normalize_language(&config.language),
    );

    loop {
        terminal.draw(|frame| app.draw(frame))?;
        if event::poll(Duration::from_millis(200))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press && app.handle_key(key) {
                    break;
                }
            }
        }
    }
    Ok(())
}
