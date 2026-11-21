mod app;
mod board;
mod engine;
mod net;
mod puzzle;
mod ui;

use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use crossterm::execute;
use std::io::stdout;
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let mut terminal = ratatui::init(); 
    execute!(stdout(), EnableMouseCapture)?;
    let mut app = app::App::new();
    let result = run(&mut terminal, &mut app);
    app.shutdown();
    let _ = execute!(stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut app::App) -> std::io::Result<()> {
    while app.running {
        terminal.draw(|f| ui::draw(f, app))?;
        if event::poll(Duration::from_millis(40))? {
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => app.on_key(k),
                Event::Mouse(m) => app.on_mouse(m),
                _ => {}
            }
        }
        app.tick();
    }
    Ok(())
}
