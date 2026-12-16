use super::mock::{Mock, Scenario, error_label};
use crate::{
    config::Config,
    model::{Failure, Id, Permission, State},
    settings::{Job, Reply},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::{collections::VecDeque, time::Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Requests,
    Review,
    Activity,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Status,
    Permissions,
    Logs,
    Help,
    Quit,
}
impl Command {
    pub const ALL: [Self; 5] = [
        Self::Status,
        Self::Permissions,
        Self::Logs,
        Self::Help,
        Self::Quit,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Permissions => "permissions",
            Self::Logs => "logs",
            Self::Help => "help",
            Self::Quit => "quit",
        }
    }
}
#[derive(Clone)]
pub enum Overlay {
    Help,
    Status,
    Quit,
    Cancel(Id),
    Picker {
        query: String,
        index: usize,
    },
    Scenarios(usize),
    Note {
        id: Id,
        text: String,
        confirm: bool,
    },
    Permissions {
        draft: Config,
        index: usize,
        dirty: bool,
    },
    Yaml(String),
}
#[derive(Clone, Copy)]
pub enum Action {
    Inspect,
    Approve,
    Reject,
    Note,
    Cancel,
    Permissions,
    Reload,
    Yaml,
    Picker,
    Help,
    Quit,
    MockMenu,
    Disconnect,
    Focus,
    Up,
    Down,
    PageUp,
    PageDown,
}
#[derive(Clone, Copy)]
pub enum Log {
    Submitted,
    Decision,
    Cancelled,
    Disconnected,
    ConfigLoaded,
    ConfigSaved,
    ConfigFailed,
    RequestChanged,
}
impl Log {
    pub fn label(self) -> &'static str {
        match self {
            Self::Submitted => "Mock request received",
            Self::Decision => "Local decision recorded",
            Self::Cancelled => "Cancellation requested; dispatched effects may be unknown",
            Self::Disconnected => "Mock session disconnected; no automatic replay",
            Self::ConfigLoaded => "Validated configuration loaded",
            Self::ConfigSaved => "Configuration atomically saved and policy activated",
            Self::ConfigFailed => "Configuration unchanged; correct the draft or file and reload",
            Self::RequestChanged => "Request state changed; inspect its retained outcome",
        }
    }
}

pub struct App {
    pub mock: Option<Mock>,
    pub config: Option<Config>,
    pub raw_draft: Option<String>,
    pub focus: Focus,
    pub selected: usize,
    pub scroll: u16,
    pub log_scroll: u16,
    pub overlay: Option<Overlay>,
    pub overlay_scroll: u16,
    pub message: String,
    pub logs: VecDeque<(u64, Log)>,
    pub config_busy: bool,
    pub quit: bool,
    pub ascii: bool,
    pub color: bool,
    pub path: String,
    started: Instant,
}
impl App {
    pub fn new(path: String, ascii: bool, color: bool) -> Self {
        Self {
            mock: None,
            config: None,
            raw_draft: None,
            focus: Focus::Requests,
            selected: 0,
            scroll: 0,
            log_scroll: 0,
            overlay: None,
            overlay_scroll: 0,
            message: "Loading configuration. Mock workflow disabled until validation succeeds."
                .into(),
            logs: VecDeque::new(),
            config_busy: true,
            quit: false,
            ascii,
            color,
            path,
            started: Instant::now(),
        }
    }
    pub fn log(&mut self, event: Log) {
        if self.logs.len() == 128 {
            self.logs.pop_front();
        }
        self.logs
            .push_back((self.started.elapsed().as_secs(), event));
    }
    pub fn selected_id(&self) -> Option<Id> {
        self.mock.as_ref()?.ids.get(self.selected).cloned()
    }
    pub fn tools(&self) -> Vec<Id> {
        self.mock
            .as_ref()
            .map(|m| m.relay.catalog().tools().map(|t| t.name.clone()).collect())
            .unwrap_or_default()
    }
    pub fn receive(&mut self, reply: Reply) {
        self.config_busy = false;
        let (result, saved) = match reply {
            Reply::Loaded(loaded) => {
                self.raw_draft = loaded.raw;
                (loaded.config, false)
            }
            Reply::Saved(result) => (result, true),
        };
        match result {
            Ok(config) => {
                if let Some(mock) = &mut self.mock {
                    let policy = config.policy();
                    let names: Vec<_> = mock
                        .relay
                        .catalog()
                        .tools()
                        .map(|t| t.name.clone())
                        .collect();
                    for tool in names {
                        mock.relay
                            .set_permission(tool.clone(), policy.permission(&tool));
                    }
                    self.message="Policy active. Limits and timeout changes require a new session (restart).".into();
                } else {
                    match Mock::new(&config) {
                        Ok(mock) => {
                            self.mock = Some(mock);
                            self.message="Mock ready. n opens synthetic scenarios. No Studio or tunnel is running.".into();
                        }
                        Err(e) => {
                            self.message = e;
                            return;
                        }
                    }
                }
                self.config = Some(config);
                self.raw_draft = None;
                self.overlay = None;
                self.log(if saved {
                    Log::ConfigSaved
                } else {
                    Log::ConfigLoaded
                });
            }
            Err(e) => {
                self.message = e.to_string();
                self.log(Log::ConfigFailed);
            }
        }
    }
    fn config_job(&mut self, job: Job) -> Option<Job> {
        if self.config_busy {
            self.message = "Configuration I/O pending. Wait for completion.".into();
            None
        } else {
            self.config_busy = true;
            self.message = "Configuration I/O pending; active policy is unchanged.".into();
            Some(job)
        }
    }
    pub fn io_unavailable(&mut self) {
        self.config_busy = false;
        self.message =
            "Configuration worker unavailable. Active policy unchanged; quit and restart.".into();
        self.log(Log::ConfigFailed);
    }
    pub fn tick(&mut self, now: Instant) -> bool {
        let mut changed = false;
        if let Some(mock) = &mut self.mock {
            let before: Vec<_> = mock
                .ids
                .iter()
                .filter_map(|id| {
                    mock.relay
                        .get(id)
                        .map(|r| std::mem::discriminant(r.state()))
                })
                .collect();
            mock.tick(now);
            changed = mock.ids.iter().zip(before).any(|(id, state)| {
                mock.relay
                    .get(id)
                    .is_some_and(|r| std::mem::discriminant(r.state()) != state)
            });
            if changed {
                self.log(Log::RequestChanged);
            }
        }
        changed
    }
    pub fn action(&mut self, action: Action) -> Option<Job> {
        if self.overlay.is_some()
            && matches!(
                action,
                Action::Approve | Action::Reject | Action::Note | Action::Cancel
            )
        {
            return None;
        }
        match action {
            Action::Inspect => {
                self.focus = Focus::Review;
                self.scroll = 0;
            }
            Action::Focus => {
                self.focus = match self.focus {
                    Focus::Requests => Focus::Review,
                    Focus::Review => Focus::Activity,
                    Focus::Activity => Focus::Requests,
                };
            }
            Action::Up | Action::Down | Action::PageUp | Action::PageDown => {
                let up = matches!(action, Action::Up | Action::PageUp);
                let amount = if matches!(action, Action::PageUp | Action::PageDown) {
                    10
                } else {
                    1
                };
                match self.focus {
                    Focus::Requests => {
                        let count = self.mock.as_ref().map_or(0, |m| m.ids.len());
                        self.selected = if up {
                            self.selected.saturating_sub(amount)
                        } else {
                            (self.selected + amount).min(count.saturating_sub(1))
                        };
                        self.scroll = 0;
                    }
                    Focus::Review => {
                        self.scroll = if up {
                            self.scroll.saturating_sub(amount as u16)
                        } else {
                            self.scroll.saturating_add(amount as u16)
                        }
                    }
                    Focus::Activity => {
                        self.log_scroll = if up {
                            self.log_scroll.saturating_add(amount as u16)
                        } else {
                            self.log_scroll.saturating_sub(amount as u16)
                        }
                    }
                }
            }
            Action::Approve | Action::Reject | Action::Note if self.focus == Focus::Review => {
                let id = self.selected_id()?;
                if !self.mock.as_ref().is_some_and(|m| {
                    m.relay
                        .get(&id)
                        .is_some_and(|r| *r.state() == State::PendingApproval)
                }) {
                    self.message =
                        "Request is not pending approval. Inspect its current state.".into();
                    return None;
                }
                if matches!(action, Action::Note) {
                    self.overlay = Some(Overlay::Note {
                        id,
                        text: String::new(),
                        confirm: false,
                    });
                } else if let Some(mock) = &mut self.mock {
                    let result = if matches!(action, Action::Approve) {
                        mock.relay.approve(&id)
                    } else {
                        mock.relay.reject(&id, None)
                    };
                    self.decision(result);
                }
            }
            Action::Cancel if self.focus == Focus::Review => {
                if let Some(id) = self.selected_id() {
                    self.overlay = Some(Overlay::Cancel(id));
                }
            }
            Action::Permissions => {
                if let Some(config) = &self.config {
                    self.overlay = Some(Overlay::Permissions {
                        draft: config.clone(),
                        index: 0,
                        dirty: false,
                    });
                }
            }
            Action::Yaml => {
                let raw = self.raw_draft.clone().or_else(|| {
                    self.config
                        .as_ref()
                        .unwrap_or(&Config::default())
                        .to_yaml()
                        .ok()
                });
                if let Some(raw) = raw {
                    self.overlay = Some(Overlay::Yaml(raw));
                }
            }
            Action::Reload => return self.config_job(Job::Load),
            Action::Picker => {
                self.overlay = Some(Overlay::Picker {
                    query: String::new(),
                    index: 0,
                })
            }
            Action::Help => self.overlay = Some(Overlay::Help),
            Action::Quit => {
                if self.config_busy || self.mock.as_ref().is_some_and(Mock::has_work) {
                    self.overlay = Some(Overlay::Quit);
                } else {
                    self.quit = true;
                }
            }
            Action::MockMenu => self.overlay = Some(Overlay::Scenarios(0)),
            Action::Disconnect => {
                if let Some(mock) = &mut self.mock {
                    mock.disconnect(Failure::Disconnected);
                    self.log(Log::Disconnected);
                    self.message="Disconnected. Dispatched work may have effects. No replay; restart for a fresh mock session.".into();
                }
            }
            _ => {}
        }
        None
    }
    fn decision(&mut self, result: Result<(), crate::relay::Error>) {
        match result {
            Ok(()) => {
                self.message =
                    "Decision recorded for this exact request only. Policy unchanged.".into();
                self.log(Log::Decision);
            }
            Err(e) => self.message = error_label(&e).into(),
        }
    }
    fn command(&mut self, command: Command) -> Option<Job> {
        self.overlay_scroll = 0;
        match command {
            Command::Status => self.overlay = Some(Overlay::Status),
            Command::Permissions => return self.action(Action::Permissions),
            Command::Logs => {
                self.focus = Focus::Activity;
                self.log_scroll = 0;
            }
            Command::Help => return self.action(Action::Help),
            Command::Quit => return self.action(Action::Quit),
        }
        None
    }
    pub fn paste(&mut self, text: &str) {
        self.overlay_scroll = 0;
        if self.config_busy
            && matches!(
                self.overlay,
                Some(Overlay::Yaml(_) | Overlay::Permissions { .. })
            )
        {
            return;
        }
        match &mut self.overlay {
            Some(Overlay::Yaml(raw)) => {
                if raw.len() + text.len() <= 65536 {
                    raw.push_str(text);
                } else {
                    self.message = "Draft exceeds 64 KiB. Nothing pasted.".into();
                }
            }
            Some(Overlay::Note {
                text: note,
                confirm,
                ..
            }) => {
                if !*confirm
                    && !text.chars().any(char::is_control)
                    && note.len() + text.len() <= 2048
                {
                    note.push_str(text);
                } else {
                    self.message =
                        "Note accepts at most 2048 bytes, without control characters.".into();
                }
            }
            _ => {}
        }
    }
    pub fn key(&mut self, key: KeyEvent) -> Option<Job> {
        if key.modifiers.intersects(
            KeyModifiers::CONTROL
                | KeyModifiers::ALT
                | KeyModifiers::SUPER
                | KeyModifiers::HYPER
                | KeyModifiers::META,
        ) {
            if key.modifiers == KeyModifiers::CONTROL
                && key.code == KeyCode::Char('c')
                && self.overlay.is_none()
            {
                return self.action(Action::Quit);
            }
            if !(key.modifiers == KeyModifiers::CONTROL
                && key.code == KeyCode::Char('s')
                && matches!(self.overlay, Some(Overlay::Yaml(_))))
            {
                return None;
            }
        }
        if let Some(mut overlay) = self.overlay.take() {
            if self.config_busy
                && matches!(overlay, Overlay::Yaml(_) | Overlay::Permissions { .. })
                && key.code != KeyCode::Esc
            {
                self.overlay = Some(overlay);
                return None;
            }
            if matches!(key.code, KeyCode::PageUp | KeyCode::PageDown) {
                let follows_end = matches!(overlay, Overlay::Note { .. } | Overlay::Yaml(_));
                self.overlay_scroll = if (key.code == KeyCode::PageUp) == follows_end {
                    self.overlay_scroll.saturating_add(10)
                } else {
                    self.overlay_scroll.saturating_sub(10)
                };
                self.overlay = Some(overlay);
                return None;
            }
            if key.code == KeyCode::Esc {
                return None;
            }
            let mut keep = true;
            let mut job = None;
            match &mut overlay {
                Overlay::Help | Overlay::Status => {}
                Overlay::Quit => {
                    if key.code == KeyCode::Char('y') {
                        self.quit = true;
                        keep = false;
                    }
                }
                Overlay::Cancel(id) => {
                    if key.code == KeyCode::Char('y') {
                        if let Some(mock) = &mut self.mock {
                            match mock.cancel(id) {
                                Ok(()) => {
                                    self.message=if mock.closed {"Cancellation recorded. Dispatched work has unknown effects; session retired."}else{"Request cancelled before dispatch. Mock session remains available."}.into();
                                    self.log(Log::Cancelled);
                                }
                                Err(e) => self.message = error_label(&e).into(),
                            }
                        }
                        keep = false;
                    }
                }
                Overlay::Scenarios(index) => match key.code {
                    KeyCode::Up | KeyCode::Char('k') => *index = index.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => *index = (*index + 1).min(4),
                    KeyCode::Enter => {
                        if let Some(mock) = &mut self.mock {
                            match mock.submit(Scenario::ALL[*index]) {
                                Ok(()) => {
                                    self.message="Synthetic request received; selection unchanged. Enter inspects.".into();
                                    self.log(Log::Submitted);
                                }
                                Err(e) => self.message = e,
                            }
                        }
                        keep = false;
                    }
                    _ => {}
                },
                Overlay::Picker { query, index } => match key.code {
                    KeyCode::Char(c)
                        if !key.modifiers.contains(KeyModifiers::CONTROL) && query.len() < 32 =>
                    {
                        query.push(c);
                        *index = 0;
                    }
                    KeyCode::Backspace => {
                        query.pop();
                        *index = 0;
                    }
                    KeyCode::Up => *index = index.saturating_sub(1),
                    KeyCode::Down => {
                        *index = (*index + 1).min(commands(query).len().saturating_sub(1))
                    }
                    KeyCode::Enter => {
                        if let Some(command) = commands(query).get(*index) {
                            return self.command(*command);
                        }
                        keep = false;
                    }
                    _ => {}
                },
                Overlay::Note { id, text, confirm } => match key.code {
                    KeyCode::Tab => *confirm = !*confirm,
                    KeyCode::Enter if *confirm => {
                        if let Some(mock) = &mut self.mock {
                            let result = mock.relay.reject(
                                id,
                                if text.is_empty() {
                                    None
                                } else {
                                    Some(text.clone())
                                },
                            );
                            self.decision(result);
                        }
                        keep = false;
                    }
                    KeyCode::Enter => *confirm = true,
                    KeyCode::Backspace if !*confirm => {
                        text.pop();
                    }
                    KeyCode::Char(c)
                        if !*confirm
                            && !c.is_control()
                            && !key.modifiers.contains(KeyModifiers::CONTROL)
                            && text.len() + c.len_utf8() <= 2048 =>
                    {
                        text.push(c)
                    }
                    _ => {}
                },
                Overlay::Permissions {
                    draft,
                    index,
                    dirty,
                } => {
                    let tools = self.tools();
                    match key.code {
                        KeyCode::Up | KeyCode::Char('k') => *index = index.saturating_sub(1),
                        KeyCode::Down | KeyCode::Char('j') => {
                            *index = (*index + 1).min(tools.len().saturating_sub(1))
                        }
                        KeyCode::Char('1' | '2' | '3') => {
                            if let Some(tool) = tools.get(*index) {
                                let permission = match key.code {
                                    KeyCode::Char('1') => Permission::Allow,
                                    KeyCode::Char('2') => Permission::Ask,
                                    _ => Permission::Deny,
                                };
                                match draft.with_permission(tool.clone(), permission) {
                                    Ok(next) => {
                                        *draft = next;
                                        *dirty = true;
                                    }
                                    Err(e) => self.message = e.to_string(),
                                }
                            }
                        }
                        KeyCode::Char('s') => {
                            job = self.config_job(Job::Save(draft.clone()));
                        }
                        _ => {}
                    }
                }
                Overlay::Yaml(raw) => match key.code {
                    KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        match Config::parse(raw) {
                            Ok(config) => job = self.config_job(Job::Save(config)),
                            Err(e) => {
                                self.message =
                                    format!("{e}. Draft retained; active policy unchanged.")
                            }
                        }
                    }
                    KeyCode::Backspace => {
                        raw.pop();
                    }
                    KeyCode::Enter if raw.len() < 65536 => raw.push('\n'),
                    KeyCode::Char(c)
                        if !key.modifiers.contains(KeyModifiers::CONTROL)
                            && raw.len() + c.len_utf8() <= 65536 =>
                    {
                        raw.push(c)
                    }
                    _ => {}
                },
            }
            if keep {
                self.overlay = Some(overlay);
            }
            return job;
        }
        self.overlay_scroll = 0;
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return self.action(Action::Quit);
        }
        let action = match key.code {
            KeyCode::Tab => Action::Focus,
            KeyCode::Enter => Action::Inspect,
            KeyCode::Up | KeyCode::Char('k') => Action::Up,
            KeyCode::Down | KeyCode::Char('j') => Action::Down,
            KeyCode::PageUp => Action::PageUp,
            KeyCode::PageDown => Action::PageDown,
            KeyCode::Char('a') => Action::Approve,
            KeyCode::Char('r') => Action::Reject,
            KeyCode::Char('R') => Action::Note,
            KeyCode::Char('c') => Action::Cancel,
            KeyCode::Char('p') => Action::Permissions,
            KeyCode::Char('e') => Action::Yaml,
            KeyCode::Char('L') => Action::Reload,
            KeyCode::Char('/') => Action::Picker,
            KeyCode::Char('?') => Action::Help,
            KeyCode::Char('q') => Action::Quit,
            KeyCode::Char('n') => Action::MockMenu,
            KeyCode::Char('D') => Action::Disconnect,
            KeyCode::Esc => {
                self.focus = Focus::Requests;
                return None;
            }
            _ => return None,
        };
        self.action(action)
    }
}
pub fn commands(query: &str) -> Vec<Command> {
    Command::ALL
        .into_iter()
        .filter(|c| c.label().starts_with(query))
        .collect()
}
pub fn state_label(state: &State) -> &'static str {
    match state {
        State::PendingApproval => "Ask",
        State::Ready => "Ready",
        State::Executing => "Executing",
        State::Completed => "Completed (inspect outcome)",
        State::Failed => "Failed / not dispatched",
        State::Expired => "Expired / not dispatched",
        State::Cancelled => "Cancelled / not dispatched",
        State::Rejected { .. } => "Rejected",
        State::Denied => "Denied",
        State::OutcomeUnknown => "Outcome unknown / no replay",
    }
}
