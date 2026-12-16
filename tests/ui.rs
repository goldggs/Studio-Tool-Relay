use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend, style::Color};
use std::time::{Duration, Instant};
use studio_tool_relay::{
    config::Config,
    model::{Failure, Id, Outcome, Permission, State},
    settings::{self, Job, Loaded, Reply},
    ui::{
        App,
        app::{Action, Focus, Log, Overlay},
        mock::Scenario,
        render,
    },
};
fn id(s: &str) -> Id {
    match Id::try_from(s.to_owned()) {
        Ok(id) => id,
        Err(e) => panic!("fixture: {e}"),
    }
}
fn app() -> App {
    let mut app = App::new("test-config.yaml".into(), true, false);
    app.receive(Reply::Loaded(Loaded {
        raw: None,
        config: Ok(Config::default()),
    }));
    app
}
fn press(app: &mut App, key: KeyCode) -> Option<Job> {
    app.key(KeyEvent::new(key, KeyModifiers::NONE))
}
fn submit(app: &mut App, scenario: Scenario) {
    let Some(mock) = app.mock.as_mut() else {
        panic!("mock")
    };
    assert!(mock.submit(scenario).is_ok());
}
fn state(app: &App, n: usize) -> State {
    let Some(mock) = &app.mock else {
        panic!("mock")
    };
    match mock.relay.get(&mock.ids[n]) {
        Some(r) => r.state().clone(),
        None => panic!("record"),
    }
}
fn screenshot(app: &mut App, width: u16, height: u16) -> String {
    let mut terminal = match Terminal::new(TestBackend::new(width, height)) {
        Ok(t) => t,
        Err(e) => panic!("terminal: {e}"),
    };
    assert!(terminal.draw(|f| render::draw(f, app)).is_ok());
    let b = terminal.backend().buffer();
    assert!(
        b.content
            .iter()
            .all(|cell| cell.fg == Color::Reset && cell.bg == Color::Reset)
    );
    let mut out = String::new();
    for y in 0..height {
        let mut row = String::new();
        for x in 0..width {
            row.push_str(b[(x, y)].symbol());
        }
        out.push_str(row.trim_end());
        out.push('\n');
    }
    format!("{}\n", out.trim_end())
}
#[test]
fn mock_disabled_until_valid_configuration_and_recovery_editor_available() {
    let mut app = App::new("test-config.yaml".into(), true, false);
    app.receive(Reply::Loaded(Loaded {
        raw: Some("bad: true".into()),
        config: Err(settings::Error::Invalid(
            studio_tool_relay::config::Error::Syntax,
        )),
    }));
    assert!(app.mock.is_none());
    press(&mut app, KeyCode::Char('e'));
    assert!(matches!(app.overlay,Some(Overlay::Yaml(ref s)) if s=="bad: true"));
}
#[test]
fn enter_never_approves_and_approval_requires_focused_review() {
    let mut app = app();
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Char('a'));
    assert_eq!(state(&app, 0), State::PendingApproval);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.focus, Focus::Review);
    assert_eq!(state(&app, 0), State::PendingApproval);
    let before = app
        .mock
        .as_ref()
        .and_then(|m| m.relay.get(&id("mock-001")))
        .map(|r| r.call().clone());
    press(&mut app, KeyCode::Char('a'));
    assert_eq!(state(&app, 0), State::Ready);
    app.tick(Instant::now());
    assert_eq!(state(&app, 0), State::Executing);
    app.tick(Instant::now() + Duration::from_secs(1));
    assert_eq!(state(&app, 0), State::Completed);
    assert_eq!(
        before,
        app.mock
            .as_ref()
            .and_then(|m| m.relay.get(&id("mock-001")))
            .map(|r| r.call().clone())
    );
    submit(&mut app, Scenario::Edit);
    assert_eq!(state(&app, 1), State::PendingApproval);
}
#[test]
fn reject_note_is_explicit_optional_agent_visible_and_cannot_approve() {
    let mut app = app();
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('R'));
    for c in "a revised request please".chars() {
        press(&mut app, KeyCode::Char(c));
    }
    assert_eq!(state(&app, 0), State::PendingApproval);
    press(&mut app, KeyCode::Enter);
    assert_eq!(state(&app, 0), State::PendingApproval);
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        state(&app, 0),
        State::Rejected {
            note: Some("a revised request please".into())
        }
    );
    assert_eq!(
        app.config
            .as_ref()
            .map(|c| c.policy().permission(&id("multi_edit"))),
        Some(Permission::Ask)
    );
    assert!(
        render::review(&app).contains("Agent-visible rejection note: a revised request please")
    );
}
#[test]
fn escape_note_or_review_does_not_resolve_pending_work() {
    let mut app = app();
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('R'));
    app.paste("draft");
    press(&mut app, KeyCode::Esc);
    assert!(app.overlay.is_none());
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.focus, Focus::Requests);
    assert_eq!(state(&app, 0), State::PendingApproval);
}
#[test]
fn note_rejects_pasted_controls_and_byte_overflow() {
    let mut app = app();
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('R'));
    app.paste("secret\x1b[2J");
    app.paste(&"x".repeat(2049));
    assert!(matches!(app.overlay,Some(Overlay::Note{ref text,..}) if text.is_empty()));
    app.paste(&"x".repeat(2048));
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Enter);
    assert!(matches!(state(&app,0),State::Rejected{note:Some(ref note)} if note.len()==2048));
}
#[test]
fn arrivals_never_steal_selection_or_overlay() {
    let mut app = app();
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('R'));
    submit(&mut app, Scenario::Read);
    assert_eq!(app.selected, 0);
    assert!(matches!(app.overlay, Some(Overlay::Note { .. })));
    app.tick(Instant::now());
    assert_eq!(state(&app, 1), State::Executing);
    assert_eq!(app.selected, 0);
}
#[test]
fn permission_draft_is_separate_and_activates_only_after_successful_save() {
    let mut app = app();
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Char('p'));
    // multi_edit sorts third in the synthetic catalog.
    let index = app
        .tools()
        .iter()
        .position(|t| t.as_ref() == "multi_edit")
        .unwrap_or(usize::MAX);
    assert!(index < 4);
    for _ in 0..index {
        press(&mut app, KeyCode::Down);
    }
    press(&mut app, KeyCode::Char('3'));
    assert_eq!(
        app.config
            .as_ref()
            .map(|c| c.policy().permission(&id("multi_edit"))),
        Some(Permission::Ask)
    );
    assert_eq!(state(&app, 0), State::PendingApproval);
    let Some(Job::Save(config)) = press(&mut app, KeyCode::Char('s')) else {
        panic!("save")
    };
    app.receive(Reply::Saved(Err(settings::Error::Conflict)));
    assert!(matches!(
        app.overlay,
        Some(Overlay::Permissions { dirty: true, .. })
    ));
    assert_eq!(
        app.config
            .as_ref()
            .map(|c| c.policy().permission(&id("multi_edit"))),
        Some(Permission::Ask)
    );
    app.receive(Reply::Saved(Ok(config)));
    assert_eq!(
        app.config
            .as_ref()
            .map(|c| c.policy().permission(&id("multi_edit"))),
        Some(Permission::Deny)
    );
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('a'));
    app.tick(Instant::now());
    assert_eq!(state(&app, 0), State::Denied);
}
#[test]
fn invalid_yaml_draft_and_reload_never_loosen_active_policy() {
    let mut app = app();
    let config = match Config::default().with_permission(id("multi_edit"), Permission::Deny) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    app.receive(Reply::Saved(Ok(config)));
    app.overlay = Some(Overlay::Yaml("tools: {multi_edit: alow}".into()));
    assert!(
        app.key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL))
            .is_none()
    );
    assert!(app.overlay.is_some());
    assert!(!app.config_busy);
    app.receive(Reply::Loaded(Loaded {
        raw: Some("invalid".into()),
        config: Err(settings::Error::Invalid(
            studio_tool_relay::config::Error::Syntax,
        )),
    }));
    assert_eq!(
        app.config
            .as_ref()
            .map(|c| c.policy().permission(&id("multi_edit"))),
        Some(Permission::Deny)
    );
    submit(&mut app, Scenario::Edit);
    assert_eq!(state(&app, 0), State::Denied);
}
#[test]
fn cancelled_active_call_retires_session_and_queued_work() {
    let mut app = app();
    submit(&mut app, Scenario::Slow);
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('a'));
    app.tick(Instant::now());
    press(&mut app, KeyCode::Char('c'));
    assert!(matches!(app.overlay, Some(Overlay::Cancel(_))));
    press(&mut app, KeyCode::Char('y'));
    assert_eq!(state(&app, 0), State::OutcomeUnknown);
    assert_eq!(state(&app, 1), State::Failed);
    assert!(app.mock.as_ref().is_some_and(|m| m.closed));
    app.tick(Instant::now() + Duration::from_secs(70));
    assert_eq!(state(&app, 0), State::OutcomeUnknown);
}
#[test]
fn predispatch_cancel_does_not_disconnect_and_reject_has_no_note_by_default() {
    let mut app = app();
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('c'));
    press(&mut app, KeyCode::Char('y'));
    assert_eq!(state(&app, 0), State::Cancelled);
    assert!(app.mock.as_ref().is_some_and(|m| !m.closed));
    submit(&mut app, Scenario::Edit);
    app.selected = 1;
    press(&mut app, KeyCode::Char('r'));
    assert_eq!(state(&app, 1), State::Rejected { note: None });
}
#[test]
fn disconnect_and_timeout_preserve_uncertainty() {
    for timeout in [false, true] {
        let mut app = app();
        submit(&mut app, Scenario::Slow);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('a'));
        app.tick(Instant::now());
        if timeout {
            app.tick(Instant::now() + Duration::from_secs(31));
        } else {
            press(&mut app, KeyCode::Char('D'));
        }
        assert_eq!(state(&app, 0), State::OutcomeUnknown);
        let expected = if timeout {
            Failure::Timeout
        } else {
            Failure::Disconnected
        };
        assert!(
            app.mock
                .as_ref()
                .and_then(|m| m.relay.get(&id("mock-001")))
                .is_some_and(|r| r.outcome() == Some(&Outcome::Unknown { reason: expected }))
        );
    }
}
#[test]
fn unavailable_result_is_known_completed_and_never_replayed() {
    let mut app = app();
    submit(&mut app, Scenario::Unavailable);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('a'));
    app.tick(Instant::now());
    app.tick(Instant::now() + Duration::from_secs(1));
    assert_eq!(state(&app, 0), State::Completed);
    assert!(render::review(&app).contains("Result unavailable: known response exceeded retention"));
    press(&mut app, KeyCode::Char('a'));
    app.tick(Instant::now() + Duration::from_secs(2));
    assert_eq!(state(&app, 0), State::Completed);
}
#[test]
fn picker_uses_exact_typed_commands_not_interpretation() {
    let mut app = app();
    press(&mut app, KeyCode::Char('/'));
    for c in "permissions".chars() {
        press(&mut app, KeyCode::Char(c));
    }
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.overlay, Some(Overlay::Permissions { .. })));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('/'));
    for c in "approve everything".chars() {
        press(&mut app, KeyCode::Char(c));
    }
    press(&mut app, KeyCode::Enter);
    assert!(app.overlay.is_none());
    assert!(!app.quit);
}
#[test]
fn pending_work_requires_explicit_quit_confirmation() {
    let mut app = app();
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Char('q'));
    assert!(!app.quit);
    assert!(matches!(app.overlay, Some(Overlay::Quit)));
    press(&mut app, KeyCode::Esc);
    assert!(!app.quit);
    press(&mut app, KeyCode::Char('q'));
    press(&mut app, KeyCode::Char('y'));
    assert!(app.quit);
}
#[test]
fn full_long_payload_is_scrollable_and_rendering_cannot_change_call() {
    let mut app = app();
    submit(&mut app, Scenario::Long);
    press(&mut app, KeyCode::Enter);
    let call = app
        .mock
        .as_ref()
        .and_then(|m| m.relay.get(&id("mock-001")))
        .map(|r| r.call().clone());
    let top = screenshot(&mut app, 80, 24);
    assert!(top.contains("Exact immutable prepared call"));
    app.scroll = u16::MAX;
    let bottom = screenshot(&mut app, 40, 18);
    assert!(bottom.contains("mock-studio-1"));
    let mut saw_last_line = false;
    for _ in 0..10 {
        press(&mut app, KeyCode::Up);
        if screenshot(&mut app, 40, 18).contains("150") {
            saw_last_line = true;
            break;
        }
    }
    assert!(saw_last_line, "Last code line must be reachable");
    assert!(app.scroll < 65535);
    assert_eq!(
        call,
        app.mock
            .as_ref()
            .and_then(|m| m.relay.get(&id("mock-001")))
            .map(|r| r.call().clone())
    );
    let ascii = render::review(&app);
    assert!(ascii.is_ascii());
    assert!(ascii.contains("\\u6a21"));
}
#[test]
fn hostile_terminal_text_is_escaped_without_secret_logging() {
    let secret = "Bearer private-token\x1b]52;c;payload\x07\u{202e}evil";
    let shown = render::safe(secret, false);
    assert!(!shown.contains('\x1b'));
    assert!(!shown.contains('\x07'));
    assert!(!shown.contains('\u{202e}'));
    assert!(shown.contains("\\u{1b}"));
    let mut app = app();
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('R'));
    app.paste("private-token");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Enter);
    assert!(
        app.logs
            .iter()
            .all(|(_, e)| !e.label().contains("private-token"))
    );
    assert!(render::review(&app).contains("private-token")); // Exact review intentionally isn't a redacted audit log.
}
#[test]
fn logs_remain_bounded_and_payload_free() {
    let mut app = app();
    for _ in 0..1000 {
        app.log(Log::Submitted);
    }
    assert_eq!(app.logs.len(), 128);
    app.focus = Focus::Activity;
    for _ in 0..1000 {
        app.action(Action::Up);
    }
    screenshot(&mut app, 80, 24);
    assert!(app.log_scroll < 256);
}
#[test]
fn narrow_resize_and_every_overlay_render_without_color_or_unicode() {
    let mut app = app();
    submit(&mut app, Scenario::Edit);
    for (width, height) in [(100, 30), (80, 24), (40, 18), (39, 11), (1, 1)] {
        app.overlay = None;
        let screen = screenshot(&mut app, width, height);
        assert!(screen.is_ascii());
        assert_eq!(state(&app, 0), State::PendingApproval);
        for overlay in [
            Overlay::Help,
            Overlay::Status,
            Overlay::Quit,
            Overlay::Scenarios(0),
            Overlay::Picker {
                query: "".into(),
                index: 0,
            },
            Overlay::Note {
                id: id("mock-001"),
                text: "Note".into(),
                confirm: false,
            },
            Overlay::Yaml("{}".into()),
            Overlay::Permissions {
                draft: Config::default(),
                index: 0,
                dirty: false,
            },
            Overlay::Cancel(id("mock-001")),
        ] {
            app.overlay = Some(overlay);
            assert!(screenshot(&mut app, width, height).is_ascii());
        }
    }
}
#[test]
fn invalid_draft_preserved_while_worker_is_busy() {
    let mut app = app();
    app.overlay = Some(Overlay::Yaml("{}".into()));
    let job = app.key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL));
    assert!(matches!(job, Some(Job::Save(_))));
    app.paste("bad");
    press(&mut app, KeyCode::Backspace);
    assert!(matches!(app.overlay,Some(Overlay::Yaml(ref s)) if s=="{}"));
    app.io_unavailable();
    assert!(!app.config_busy);
}
#[test]
fn expiry_happens_even_with_an_open_note_overlay() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = app();
    app.mock = Some(
        studio_tool_relay::ui::mock::Mock::new(&Config::parse("limits: {queue_seconds: 1}")?)
            .map_err(std::io::Error::other)?,
    );
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('R'));
    std::thread::sleep(Duration::from_millis(1100));
    app.tick(Instant::now());
    assert_eq!(state(&app, 0), State::Expired);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Enter);
    assert_eq!(state(&app, 0), State::Expired);
    Ok(())
}
#[test]
fn snapshot_idle_approval_note_permissions_and_narrow() {
    let mut app = app();
    let mut snapshots = vec![("idle", screenshot(&mut app, 100, 30))];
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Enter);
    snapshots.push(("approval", screenshot(&mut app, 100, 30)));
    press(&mut app, KeyCode::Char('R'));
    app.paste("Please narrow the edit to the selected script.");
    snapshots.push(("note", screenshot(&mut app, 100, 30)));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('p'));
    snapshots.push(("permissions", screenshot(&mut app, 100, 30)));
    press(&mut app, KeyCode::Esc);
    snapshots.push(("narrow", screenshot(&mut app, 40, 18)));
    for (name, mut actual) in snapshots {
        // Monotonic queue countdown is not snapshot content.
        for n in 0..=30 {
            actual = actual.replace(
                &format!("Queue time remaining: {n:02}s"),
                "Queue time remaining: XXs",
            );
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/snapshots")
            .join(format!("{name}.txt"));
        if std::env::var_os("UPDATE_UI_SNAPSHOTS").is_some() {
            assert!(
                std::fs::create_dir_all(path.parent().unwrap_or(std::path::Path::new("."))).is_ok()
            );
            assert!(std::fs::write(&path, &actual).is_ok());
        }
        let expected = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => panic!("{}: {e}", path.display()),
        };
        assert_eq!(
            actual.replace("\r\n", "\n"),
            expected.replace("\r\n", "\n"),
            "snapshot {name}"
        );
    }
}

#[test]
fn json_review_escaping_preserves_semantics_including_supplementary_unicode()
-> Result<(), Box<dyn std::error::Error>> {
    let original = serde_json::json!({"path":"Workspace.模型😀\u{202e}","code":"print('x')\n\x1b[2J", "literal":"\\u{a}"});
    let json = serde_json::to_string_pretty(&original)?;
    for ascii in [false, true] {
        let escaped = render::json_text(&json, ascii);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&escaped)?,
            original
        );
        assert!(!escaped.contains('\u{202e}'));
        if ascii {
            assert!(escaped.is_ascii());
        }
    }
    Ok(())
}

#[test]
fn modified_approval_keys_and_actions_behind_overlays_do_nothing() {
    let mut app = app();
    submit(&mut app, Scenario::Edit);
    press(&mut app, KeyCode::Enter);
    for modifiers in [
        KeyModifiers::CONTROL,
        KeyModifiers::ALT,
        KeyModifiers::SUPER,
    ] {
        for c in ['a', 'r', 'R'] {
            app.key(KeyEvent::new(KeyCode::Char(c), modifiers));
            assert_eq!(state(&app, 0), State::PendingApproval);
            assert!(app.overlay.is_none());
        }
    }
    press(&mut app, KeyCode::Char('?'));
    app.action(Action::Approve);
    assert_eq!(state(&app, 0), State::PendingApproval);
}
#[test]
fn rendered_failure_states_and_unicode_mode_remain_inspectable() {
    let mut app = app();
    submit(&mut app, Scenario::Slow);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('a'));
    app.tick(Instant::now());
    press(&mut app, KeyCode::Char('D'));
    let failure = screenshot(&mut app, 100, 30);
    assert!(failure.contains("Outcome unknown"));
    assert!(failure.contains("MOCK disconnected"));
    app.scroll = u16::MAX;
    let retained = screenshot(&mut app, 100, 30);
    assert!(retained.contains("No automatic replay"));
    assert!(retained.contains("disconnected"));
    app.ascii = false;
    submit_unicode_fixture(&mut app);
    assert!(screenshot(&mut app, 100, 30).contains("MOCK"));
}
fn submit_unicode_fixture(app: &mut App) {
    // Separate fresh mock session; synthetic unicode/hostile call never executes.
    let mut fresh = match studio_tool_relay::ui::mock::Mock::new(&Config::default()) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };
    let call = studio_tool_relay::model::Call {
        tool: id("multi_edit"),
        studio_id: "Studio.模型".into(),
        arguments: serde_json::Map::from_iter([(
            "code".into(),
            serde_json::json!("print('模型')\u{202e}\x1b]52;c;secret\x07"),
        )]),
    };
    assert!(fresh.relay.submit(id("unicode"), call).is_ok());
    fresh.ids.push(id("unicode"));
    app.mock = Some(fresh);
    app.selected = 0;
    app.scroll = 0;
    assert!(render::review(app).contains("模型"));
    assert!(!render::review(app).contains('\x1b'));
    assert!(!render::review(app).contains('\u{202e}'));
}

#[test]
fn overlay_paging_direction_matches_navigation_and_clamps() {
    let mut app = app();
    press(&mut app, KeyCode::Char('?'));
    let top = screenshot(&mut app, 40, 18);
    press(&mut app, KeyCode::PageDown);
    let down = screenshot(&mut app, 40, 18);
    assert_ne!(top, down);
    assert!(app.overlay_scroll > 0);
    press(&mut app, KeyCode::PageUp);
    assert_eq!(screenshot(&mut app, 40, 18), top);
    for _ in 0..100 {
        press(&mut app, KeyCode::PageDown);
    }
    screenshot(&mut app, 40, 18);
    assert!(app.overlay_scroll < 100);
}
