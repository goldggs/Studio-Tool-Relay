//! Opt-in subprocess fixture, never linked into the default executable.
fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let result = studio_tool_relay::ui::runtime::terminal_scope(|terminal| {
        terminal.draw(|frame| {
            frame.render_widget(
                ratatui::widgets::Paragraph::new("terminal-probe"),
                frame.area(),
            )
        })?;
        match mode.as_str() {
            "error" => Err(std::io::Error::other("deliberate draw-loop failure")),
            "panic" => panic!("PRIVATE-PANIC-PAYLOAD\x1b[2J"),
            _ => Ok(()),
        }
    });
    if result.is_err() {
        std::process::exit(2);
    }
}
