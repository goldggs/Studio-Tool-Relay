use super::{App, render};
use crate::settings::{Job, Worker};
use crossterm::{
    event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind},
    execute,
};
use std::{
    io::{self, IsTerminal},
    path::PathBuf,
    time::{Duration, Instant},
};

// Created before try_init, so partial initialization and every Result exit restore.
struct TerminalGuard;
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), DisableBracketedPaste);
        ratatui::restore();
    }
}
pub fn run(path: PathBuf, ascii: bool, color: bool) -> io::Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other(
            "Interactive terminal required. Use --help for options.",
        ));
    }
    let worker = Worker::start(path.clone())?;
    let mut app = App::new(path.to_string_lossy().into_owned(), ascii, color);
    worker
        .submit(Job::Load)
        .map_err(|_| io::Error::other("Configuration worker unavailable"))?;
    terminal_scope(|terminal| {
        let frame_time = Duration::from_millis(50);
        let mut redraw = true;
        let mut last_draw = Instant::now();
        while !app.quit {
            let started = Instant::now();
            while let Some(reply) = worker.poll() {
                app.receive(reply);
                redraw = true;
            }
            redraw |= app.tick(Instant::now());
            if redraw || last_draw.elapsed() >= Duration::from_secs(1) {
                terminal.draw(|frame| render::draw(frame, &mut app))?;
                last_draw = Instant::now();
                redraw = false;
            }
            if event::poll(frame_time.saturating_sub(started.elapsed()))? {
                // Bound event consumption: floods cannot starve expiry/results/render.
                for _ in 0..32 {
                    let job = match event::read()? {
                        Event::Key(key) if key.kind == KeyEventKind::Press => {
                            redraw = true;
                            app.key(key)
                        }
                        Event::Paste(text) => {
                            app.paste(&text);
                            None
                        }
                        Event::Resize(_, _) => {
                            redraw = true;
                            None
                        }
                        _ => None,
                    };
                    if let Some(job) = job
                        && worker.submit(job).is_err()
                    {
                        app.io_unavailable();
                    }
                    if app.quit || !event::poll(Duration::ZERO)? {
                        break;
                    }
                }
            }
        }
        // Dropping the worker never joins a blocked filesystem operation. A save
        // already in flight may commit; the quit warning explicitly describes this.
        Ok(())
    })
}

/// One terminal lifetime, shared by runtime and restoration subprocess tests.
/// Call only from the main thread; the panic hook is process-global.
pub fn terminal_scope<T>(
    body: impl FnOnce(&mut ratatui::DefaultTerminal) -> io::Result<T>,
) -> io::Result<T> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other("Interactive terminal required"));
    }
    // Ratatui's panic hook restores raw mode/alternate screen. Also restore paste.
    // Never echo a panic's payload: future upstream strings must not reach a TTY.
    std::panic::set_hook(Box::new(|_| {
        let _ = execute!(io::stdout(), DisableBracketedPaste);
        ratatui::restore();
        eprintln!(
            "Studio Tool Relay stopped after an internal error. Terminal restored; inspect request outcomes before retrying."
        );
    }));
    let _guard = TerminalGuard;
    let mut terminal = ratatui::try_init()?;
    execute!(io::stdout(), EnableBracketedPaste)?;
    body(&mut terminal)
}
