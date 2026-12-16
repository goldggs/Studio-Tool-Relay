use super::{
    app::{App, Focus, Overlay, commands, state_label},
    mock::Scenario,
};
use crate::model::{Outcome, Permission, State};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use std::time::Instant;

/// Escape terminal controls, invisible direction/format controls and ASCII fallback.
/// Only the presentation changes. Stored calls and approval bytes are untouched.
fn needs_escape(c: char, ascii: bool) -> bool {
    c.is_control()
        || matches!(c,'\u{00ad}'|'\u{061c}'|'\u{200b}'..='\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2060}'..='\u{206f}'|'\u{feff}')
        || (ascii && !c.is_ascii())
}
pub fn safe(text: &str, ascii: bool) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if needs_escape(c, ascii) {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out
}
/// Presentation remains valid JSON, including surrogate pairs in ASCII mode.
pub fn json_text(text: &str, ascii: bool) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for c in text.chars() {
        if c != '\n' && needs_escape(c, ascii) {
            for unit in c.encode_utf16(&mut [0; 2]) {
                let _ = write!(out, "\\u{unit:04x}");
            }
        } else {
            out.push(c);
        }
    }
    out
}
fn style(app: &App, color: Color) -> Style {
    if app.color {
        Style::default().fg(color)
    } else {
        Style::default()
    }
}
fn block<'a>(app: &App, title: &str, focused: bool) -> Block<'a> {
    Block::default()
        .title(format!(" {title} "))
        .borders(Borders::ALL)
        .border_type(if app.ascii {
            ratatui::widgets::BorderType::Plain
        } else {
            ratatui::widgets::BorderType::Rounded
        })
        .border_set(if app.ascii {
            ratatui::symbols::border::Set {
                top_left: "+",
                top_right: "+",
                bottom_left: "+",
                bottom_right: "+",
                vertical_left: "|",
                vertical_right: "|",
                horizontal_top: "-",
                horizontal_bottom: "-",
            }
        } else {
            ratatui::symbols::border::ROUNDED
        })
        .border_style(if focused {
            style(app, Color::Cyan)
        } else {
            Style::default()
        })
}
/// Character-cell wrapping without trimming code spaces. All content stays reachable.
fn lines(text: &str, width: u16) -> Vec<Line<'static>> {
    let width = usize::from(width.max(1));
    let mut output = Vec::new();
    for source in text.split('\n') {
        let mut row = String::new();
        let mut cells = 0;
        for c in source.chars() {
            let s = c.to_string();
            let w = Span::raw(s.as_str()).width();
            if cells + w > width && !row.is_empty() {
                output.push(Line::raw(std::mem::take(&mut row)));
                cells = 0;
            }
            row.push(c);
            cells += w;
        }
        output.push(Line::raw(row));
    }
    output
}
fn scroll_panel(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    title: &str,
    text: &str,
    offset: u16,
    focus: bool,
) -> u16 {
    let border = block(app, title, focus);
    let inner = border.inner(area);
    frame.render_widget(border, area);
    let content = lines(text, inner.width);
    let max = content
        .len()
        .saturating_sub(inner.height as usize)
        .min(u16::MAX as usize) as u16;
    let offset = offset.min(max);
    frame.render_widget(Paragraph::new(content).scroll((offset, 0)), inner);
    offset
}
pub fn review(app: &App) -> String {
    let Some(id) = app.selected_id() else {
        return "No request selected.\nn opens synthetic scenarios. Enter inspects.\nStudio: not connected\nRelay: disabled (mock mode)".into();
    };
    let Some(record) = app.mock.as_ref().and_then(|m| m.relay.get(&id)) else {
        return "Request unavailable".into();
    };
    let permission = app
        .config
        .as_ref()
        .map(|c| c.policy().permission(&record.call().tool));
    let call = serde_json::to_string_pretty(record.call())
        .unwrap_or_else(|_| "Unable to encode retained call".into());
    let mut output = format!(
        "ID: {}\nState: {}\nQueue time remaining: {}s\nActive policy: {}\n\nExact immutable prepared call (JSON, escaped controls):\n{}\n\n",
        id.as_ref(),
        state_label(record.state()),
        record.remaining(Instant::now()).as_secs(),
        permission
            .map(|p| match p {
                Permission::Allow => "Allow",
                Permission::Ask => "Ask",
                Permission::Deny => "Deny",
            })
            .unwrap_or("Unavailable"),
        json_text(&call, app.ascii)
    );
    // JSON indentation newlines are layout, not untrusted terminal controls.
    if let State::Rejected { note } = record.state() {
        output.push_str(&format!(
            "Agent-visible rejection note: {}\n",
            safe(note.as_deref().unwrap_or("(none)"), app.ascii)
        ));
    }
    if let Some(outcome) = record.outcome() {
        let label = match outcome {
            Outcome::ResultUnavailable { .. } => {
                "Result unavailable: known response exceeded retention. Do not replay."
            }
            Outcome::Unknown { .. } => {
                "Outcome unknown: Studio may have received it. No automatic replay."
            }
            Outcome::ToolResult { .. } => {
                "Known response, not proof of success or absence of partial effects."
            }
            Outcome::ProtocolError { .. } => "Known protocol error, not proof of no effects.",
            Outcome::NotDispatched { .. } => "Not dispatched.",
        };
        output.push_str(label);
        output.push('\n');
        if let Ok(json) = serde_json::to_string_pretty(outcome) {
            output.push_str(&json_text(&json, app.ascii));
        }
    }
    output
}
pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    if area.width < 40 || area.height < 14 {
        frame.render_widget(Paragraph::new("Studio Tool Relay | MOCK\nResize to at least 40 x 14.\nState retained. q requests quit."),area);
        return;
    }
    let chunks = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(3),
        Constraint::Length(if area.height >= 22 { 5 } else { 3 }),
        Constraint::Length(3),
        Constraint::Length(2),
    ])
    .split(area);
    let status = if app.mock.as_ref().is_some_and(|m| m.closed) {
        "disconnected"
    } else if app.mock.is_some() {
        "ready"
    } else {
        "config blocked"
    };
    frame.render_widget(
        Paragraph::new(format!(
            "Studio Tool Relay | MOCK {status}\nNo Studio | No relay | n Mock"
        ))
        .style(style(app, Color::Cyan)),
        chunks[0],
    );
    let narrow = area.width < 80;
    if narrow {
        if app.focus == Focus::Requests {
            requests(frame, app, chunks[1]);
        } else {
            review_panel(frame, app, chunks[1]);
        }
    } else {
        let cols =
            Layout::horizontal([Constraint::Length(31), Constraint::Min(20)]).split(chunks[1]);
        requests(frame, app, cols[0]);
        review_panel(frame, app, cols[1]);
    }
    let text = app
        .logs
        .iter()
        .rev()
        .map(|(s, e)| format!("{s:>4}s  {}", e.label()))
        .collect::<Vec<_>>()
        .join("\n");
    app.log_scroll = scroll_panel(
        frame,
        app,
        chunks[2],
        "Activity / newest first",
        &text,
        app.log_scroll,
        app.focus == Focus::Activity,
    );
    let mut message = lines(&safe(&app.message, app.ascii), chunks[3].width);
    if message.len() > chunks[3].height as usize {
        message.truncate(chunks[3].height as usize);
        if let Some(last) = message.last_mut() {
            *last = Line::raw("/ status Enter: full message");
        }
    }
    frame.render_widget(Paragraph::new(message), chunks[3]);
    let keys = if area.width < 80 {
        if app.focus == Focus::Review {
            "a Once  r Reject  R Note  c Cancel\nTab Focus  ? Help  q Quit"
        } else {
            "Tab Focus  Enter Inspect  p Policy\nn Mock  / Commands  ? Help  q Quit"
        }
    } else if app.focus == Focus::Review {
        "a Approve once  r Reject  R Note  c Cancel\nTab Focus  PgUp/PgDn Scroll  ? Help  q Quit"
    } else {
        "Tab Focus  Enter Inspect  p Permissions\nn Mock  / Commands  ? Help  q Quit"
    };
    frame.render_widget(Paragraph::new(keys), chunks[4]);
    if let Some(overlay) = app.overlay.clone() {
        draw_overlay(frame, app, &overlay, area);
    }
}
fn requests(frame: &mut Frame, app: &App, area: Rect) {
    let mut rows: Vec<Line<'static>> = Vec::new();
    if let Some(mock) = &app.mock {
        let available = area.height.saturating_sub(2) as usize;
        let start = app.selected.saturating_sub(available.saturating_sub(1) / 2);
        for (i, id) in mock.ids.iter().enumerate().skip(start).take(available) {
            if let Some(record) = mock.relay.get(id) {
                let marker = if i == app.selected {
                    if app.ascii { ">" } else { "▸" }
                } else {
                    " "
                };
                let short = match record.state() {
                    State::PendingApproval => "Ask",
                    State::Ready => "Ready",
                    State::Executing => "Run",
                    State::Completed => "Done",
                    State::OutcomeUnknown => "Unknown",
                    State::Rejected { .. } => "Reject",
                    State::Denied => "Deny",
                    State::Expired => "Expired",
                    State::Cancelled => "Cancel",
                    State::Failed => "Failed",
                };
                let color = match record.state() {
                    State::Completed => Color::Green,
                    State::Denied | State::Rejected { .. } | State::Failed => Color::Red,
                    State::PendingApproval | State::OutcomeUnknown | State::Expired => {
                        Color::Yellow
                    }
                    _ => Color::Reset,
                };
                let tool_width = (area.width as usize)
                    .saturating_sub(6 + id.as_ref().len() + short.len())
                    .min(16);
                let name = record.call().tool.as_ref();
                let tool = if name.len() > tool_width {
                    format!(
                        "{}~",
                        name.chars()
                            .take(tool_width.saturating_sub(1))
                            .collect::<String>()
                    )
                } else {
                    name.to_owned()
                };
                rows.push(Line::from(vec![
                    Span::styled(format!("{marker} "), style(app, Color::Cyan)),
                    Span::raw(format!("{} {tool:<tool_width$} ", id.as_ref())),
                    Span::styled(short, style(app, color)),
                ]));
            }
        }
        if mock.ids.is_empty() {
            rows = vec![
                Line::raw("No requests"),
                Line::raw("n opens mock scenarios"),
            ];
        }
    } else {
        rows = vec![
            Line::raw("Config not loaded"),
            Line::raw("L reload | e edit YAML"),
        ];
    }
    frame.render_widget(
        Paragraph::new(rows).block(block(
            app,
            &format!(
                "Requests [{}]",
                app.mock.as_ref().map_or(0, |m| m.ids.len())
            ),
            app.focus == Focus::Requests,
        )),
        area,
    );
}
fn review_panel(frame: &mut Frame, app: &mut App, area: Rect) {
    let title = format!(
        "{} | {}",
        app.selected_id()
            .map(|id| id.as_ref().to_owned())
            .unwrap_or_else(|| "Review".into()),
        if app.focus == Focus::Review {
            "PgUp/PgDn"
        } else {
            "Enter Inspect"
        }
    );
    app.scroll = scroll_panel(
        frame,
        app,
        area,
        &title,
        &review(app),
        app.scroll,
        app.focus == Focus::Review,
    );
}
fn overlay_content(app: &App, overlay: &Overlay, height: u16) -> (&'static str, String, bool) {
    match overlay {
        Overlay::Help => (
            "Help",
            concat!(
                "Tab cycles Requests / Review / Activity. Arrows or j/k navigate.\n",
                "Enter inspects, never approves. PgUp/PgDn scroll the full exact call.\n",
                "a / r / R work only in focused review: approve once / reject / note.\n",
                "Note: type, Tab or Enter focuses Reject, Enter confirms. Esc cancels.\n",
                "c cancels with warning. Active cancellation retires the session.\n",
                "p permissions: arrows select, 1 Allow / 2 Ask / 3 Deny, s save.\n",
                "e YAML draft: append/backspace/paste, Ctrl+S validates and saves.\n",
                "Manual edits: edit the YAML file externally, L validates and reloads.\n",
                "/ deterministic commands: status, permissions, logs, help, quit.\n",
                "n mock scenarios. D disconnects the mock session (no reconnect).\n",
                "q or Ctrl+C requests quit; active work requires y confirmation.\n",
                "Esc abandons one overlay/draft, never approves or quits.\n",
                "--ascii / --no-color or NO_COLOR provide terminal fallbacks."
            )
            .into(),
            false,
        ),
        Overlay::Status => (
            "Status",
            format!(
                concat!(
                    "MOCK MODE: no real Studio, HTTP listener or cloudflared.\n{}\n",
                    "Config I/O pending: {}\nMessage: {}\nYAML path: {}\n",
                    "Current limits fixed for this session; policy changes after successful save/reload only.\n",
                    "No automatic retries. Restart loses request history.\n",
                    "No crash-recovery or production security claim."
                ),
                if app.mock.as_ref().is_some_and(|m| m.closed) {
                    "Mock disconnected"
                } else {
                    "Mock local session"
                },
                app.config_busy,
                safe(&app.message, app.ascii),
                safe(&app.path, app.ascii)
            ),
            false,
        ),
        Overlay::Quit => (
            "Confirm quit",
            concat!(
                "Active work or configuration I/O exists. Dispatched actions may have effects; ",
                "quit does not roll back Studio. An in-flight save may already commit.\n\n",
                "y Quit   Esc Cancel"
            )
            .into(),
            false,
        ),
        Overlay::Cancel(id) => (
            "Confirm cancellation",
            format!(
                concat!(
                    "Request {}\nQueued work cancels before dispatch. Executing work becomes ",
                    "outcome unknown and retires the whole session, including queued work. ",
                    "No rollback or automatic replay.\n\ny Cancel request   Esc Keep request"
                ),
                id.as_ref()
            ),
            false,
        ),
        Overlay::Picker { query, index } => {
            let rows = commands(query)
                .iter()
                .enumerate()
                .map(|(i, c)| format!("{} {}", if i == *index { ">" } else { " " }, c.label()))
                .collect::<Vec<_>>()
                .join("\n");
            (
                "Commands",
                format!(
                    "/{}\n{rows}\nEnter Select | Esc Cancel",
                    safe(query, app.ascii)
                ),
                false,
            )
        }
        Overlay::Scenarios(index) => {
            let rows = Scenario::ALL
                .iter()
                .enumerate()
                .map(|(i, s)| format!("{} {}", if i == *index { ">" } else { " " }, s.label()))
                .collect::<Vec<_>>()
                .join("\n");
            (
                "Synthetic mock requests",
                format!(
                    "No Studio effects. Selection never moves on arrival.\n{rows}\nEnter Submit | Esc Cancel"
                ),
                false,
            )
        }
        Overlay::Note { id, text, confirm } => (
            "Reject note (agent-visible)",
            format!(
                concat!(
                    "Request {} | {} / 2048 bytes\n{}\n\n{} Reject | Esc Cancel\n",
                    "Tab switches note / Reject. Enter confirms only on Reject.\n{}"
                ),
                id.as_ref(),
                text.len(),
                if *confirm {
                    "Reject focused"
                } else {
                    "Note focused"
                },
                if *confirm { ">" } else { " " },
                safe(text, app.ascii)
            ),
            true,
        ),
        Overlay::Permissions {
            draft,
            index,
            dirty,
        } => {
            let policy = draft.policy();
            let tools = app.tools();
            let start = index.saturating_sub(height.saturating_sub(8) as usize);
            let rows = tools
                .iter()
                .enumerate()
                .skip(start)
                .map(|(i, tool)| {
                    let permission = match policy.permission(tool) {
                        Permission::Allow => "Allow",
                        Permission::Ask => "Ask",
                        Permission::Deny => "Deny",
                    };
                    format!(
                        "{} {}: {permission}",
                        if i == *index { ">" } else { " " },
                        tool.as_ref()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            (
                "Permissions draft",
                format!(
                    concat!(
                        "{} | Active policy unchanged until save succeeds.\n",
                        "1 Allow  2 Ask  3 Deny | s Save | Esc Discard\n{}"
                    ),
                    if *dirty {
                        "Unsaved draft"
                    } else {
                        "Unchanged draft"
                    },
                    rows
                ),
                false,
            )
        }
        Overlay::Yaml(raw) => {
            let escaped = raw
                .split('\n')
                .map(|line| safe(line, app.ascii))
                .collect::<Vec<_>>()
                .join("\n");
            (
                "YAML draft",
                format!(
                    concat!(
                        "{} / 65536 bytes | Ctrl+S Validate and save | Esc Discard\n",
                        "External editor supported; L reloads. Active policy unchanged.\n{}"
                    ),
                    raw.len(),
                    escaped
                ),
                true,
            )
        }
    }
}
fn draw_overlay(frame: &mut Frame, app: &mut App, overlay: &Overlay, area: Rect) {
    let popup = Rect::new(
        area.x + 1,
        area.y + 1,
        area.width.saturating_sub(2),
        area.height.saturating_sub(2),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new("Studio Tool Relay | MOCK"),
        Rect::new(area.x, area.y, area.width, 1),
    );
    let (title, mut text, tail) = overlay_content(app, overlay, popup.height);
    if app.config_busy && matches!(overlay, Overlay::Permissions { .. } | Overlay::Yaml(_)) {
        text = format!("Config I/O pending; draft frozen. Active policy unchanged.\n{text}");
    }
    let border = block(app, title, true).title_bottom(" PgUp/PgDn Scroll | Esc Cancel ");
    let inner = border.inner(popup);
    frame.render_widget(border, popup);
    let wrapped = lines(&text, inner.width);
    let max = wrapped
        .len()
        .saturating_sub(inner.height as usize)
        .min(u16::MAX as usize) as u16;
    app.overlay_scroll = app.overlay_scroll.min(max);
    let offset = if tail {
        max.saturating_sub(app.overlay_scroll)
    } else {
        app.overlay_scroll
    };
    frame.render_widget(Paragraph::new(wrapped).scroll((offset, 0)), inner);
}
