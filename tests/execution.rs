#![cfg(feature = "test-fixtures")]
use serde_json::json;
use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};
use studio_tool_relay::{
    execution::{Error, Session},
    model::{Call, Failure, Id, Outcome, Permission, State},
    policy::Policy,
    requests::Limits,
};
fn id(s: &str) -> Id {
    match s.to_owned().try_into() {
        Ok(id) => id,
        Err(e) => panic!("fixture: {e}"),
    }
}
fn call() -> Call {
    match serde_json::from_value(
        json!({"tool":"fixture_edit", "studio_id":"studio-1", "arguments":{"code":"fixture"}}),
    ) {
        Ok(call) => call,
        Err(e) => panic!("fixture: {e}"),
    }
}
fn session(mode: &str, permission: Permission) -> Session {
    let mut policy = Policy::default();
    policy.set(id("fixture_edit"), permission);
    match Session::connect(
        Command::new(env!("CARGO_BIN_EXE_mock-mcp")).arg(mode),
        Duration::from_secs(2),
        policy,
        Limits::default(),
    ) {
        Ok(s) => s,
        Err(e) => panic!("fixture connect: {e:?}"),
    }
}
fn wait(s: &mut Session) {
    let until = Instant::now() + Duration::from_secs(6);
    loop {
        match s.poll() {
            Ok(Some(_)) => return,
            Ok(None) => {}
            Err(e) => panic!("poll: {e:?}"),
        }
        assert!(Instant::now() < until, "test owner failed to complete");
        thread::sleep(Duration::from_millis(5));
    }
}
#[test]
fn owner_stores_results_and_deduplicates_without_manual_finish() {
    let mut s = session("", Permission::Ask);
    let key = id("one");
    assert!(s.submit(key.clone(), call()).is_ok());
    assert!(s.start(&key).is_err());
    assert!(s.approve(&key).is_ok());
    assert_eq!(s.start(&key), Ok(true));
    wait(&mut s);
    let Some(Outcome::ToolResult { result }) = s.get(&key).and_then(|r| r.outcome()) else {
        panic!("missing result");
    };
    assert_eq!(
        result.pointer("/structuredContent/arguments/studio_id"),
        Some(&json!("studio-1"))
    );
    assert!(s.retained_result_bytes() > 0);
    assert!(matches!(s.submit(key.clone(), call()), Ok(r) if r.state() == &State::Completed));
    assert!(s.start(&key).is_err());
    assert!(!s.is_closed());
}
#[test]
fn queued_cancel_leaves_transport_usable() {
    let mut s = session("", Permission::Ask);
    assert!(s.submit(id("one"), call()).is_ok());
    assert!(s.cancel(&id("one")).is_ok());
    assert_eq!(
        s.get(&id("one")).map(|r| r.state()),
        Some(&State::Cancelled)
    );
    assert!(!s.is_closed());
    assert!(s.submit(id("two"), call()).is_ok());
    assert!(s.approve(&id("two")).is_ok());
    assert_eq!(s.start(&id("two")), Ok(true));
    wait(&mut s);
}
#[test]
fn active_cancel_retires_session_and_late_work_cannot_overwrite_it() {
    let mut s = session("slow", Permission::Allow);
    for key in ["one", "two"] {
        assert!(s.submit(id(key), call()).is_ok());
    }
    assert_eq!(s.start(&id("one")), Ok(true));
    assert_eq!(s.start(&id("two")), Err(Error::Busy));
    assert!(s.cancel(&id("one")).is_ok());
    assert!(s.is_closed());
    assert!(s.active().is_none());
    assert_eq!(
        s.get(&id("one")).and_then(|r| r.outcome()),
        Some(&Outcome::Unknown {
            reason: Failure::Cancelled
        })
    );
    assert_eq!(
        s.get(&id("two")).and_then(|r| r.outcome()),
        Some(&Outcome::NotDispatched {
            reason: Failure::Disconnected
        })
    );
    assert_eq!(s.poll(), Ok(None));
    assert!(matches!(s.submit(id("one"), call()), Ok(r) if r.state() == &State::OutcomeUnknown));
    assert!(matches!(s.submit(id("new"), call()), Err(Error::Closed)));
}
#[test]
fn transport_failures_automatically_record_unknown_and_fail_queued_work() {
    for (mode, reason) in [
        ("disconnect", Failure::Disconnected),
        ("malformed", Failure::Protocol),
        ("invalid-result", Failure::Protocol),
        ("oversized", Failure::FrameLimit),
        ("wrong-id", Failure::Protocol),
        ("slow", Failure::Timeout),
    ] {
        let mut s = session(mode, Permission::Allow);
        assert!(s.submit(id("one"), call()).is_ok());
        assert!(s.submit(id("two"), call()).is_ok());
        assert_eq!(s.start(&id("one")), Ok(true));
        wait(&mut s);
        assert_eq!(
            s.get(&id("one")).and_then(|r| r.outcome()),
            Some(&Outcome::Unknown { reason }),
            "{mode}"
        );
        assert_eq!(
            s.get(&id("two")).map(|r| r.state()),
            Some(&State::Failed),
            "{mode}"
        );
        assert!(s.is_closed());
        assert_eq!(s.start(&id("one")), Err(Error::Closed));
    }
}
#[test]
fn protocol_error_is_retained_separately_and_does_not_claim_success() {
    let mut s = session("protocol-error", Permission::Allow);
    assert!(s.submit(id("one"), call()).is_ok());
    assert_eq!(s.start(&id("one")), Ok(true));
    wait(&mut s);
    assert_eq!(
        s.get(&id("one")).and_then(|r| r.outcome()),
        Some(&Outcome::ProtocolError { code: -32602 })
    );
    assert!(!s.is_closed());
}
#[test]
fn tool_error_is_a_retained_completed_result_not_an_implicit_retry() {
    let mut s = session("tool-error", Permission::Allow);
    assert!(s.submit(id("one"), call()).is_ok());
    assert_eq!(s.start(&id("one")), Ok(true));
    wait(&mut s);
    assert!(
        matches!(s.get(&id("one")).and_then(|r|r.outcome()), Some(Outcome::ToolResult {result}) if result.get("isError")==Some(&json!(true)))
    );
    assert!(s.start(&id("one")).is_err());
    assert!(!s.is_closed());
}
#[test]
fn permission_tightening_before_start_prevents_execution() {
    let mut s = session("", Permission::Allow);
    assert!(s.submit(id("one"), call()).is_ok());
    s.set_permission(id("fixture_edit"), Permission::Ask);
    assert_eq!(s.start(&id("one")), Ok(false));
    assert!(s.approve(&id("one")).is_ok());
    s.set_permission(id("fixture_edit"), Permission::Deny);
    assert_eq!(s.start(&id("one")), Ok(false));
    assert_eq!(s.get(&id("one")).map(|r| r.state()), Some(&State::Denied));
}
#[test]
fn explicit_disconnect_is_idempotent_and_preserves_completed_results() {
    let mut s = session("", Permission::Allow);
    assert!(s.submit(id("done"), call()).is_ok());
    assert_eq!(s.start(&id("done")), Ok(true));
    wait(&mut s);
    assert!(s.submit(id("queued"), call()).is_ok());
    s.disconnect();
    s.disconnect();
    assert_eq!(
        s.get(&id("done")).map(|r| r.state()),
        Some(&State::Completed)
    );
    assert_eq!(
        s.get(&id("queued")).map(|r| r.state()),
        Some(&State::Failed)
    );
}

#[test]
fn rejection_note_returns_to_agent_without_permission_side_effects() {
    let mut s = session("", Permission::Ask);
    assert!(s.submit(id("one"), call()).is_ok());
    assert!(s.reject(&id("one"), Some("Wrong script".into())).is_ok());
    assert!(s.start(&id("one")).is_err());
    assert_eq!(
        s.get(&id("one")).map(|r| r.state()),
        Some(&State::Rejected {
            note: Some("Wrong script".into())
        })
    );
    assert!(matches!(s.submit(id("two"), call()), Ok(r) if r.state()==&State::PendingApproval));
}
#[test]
fn zero_queue_lifetime_fails_closed_before_any_dispatch() {
    let mut policy = Policy::default();
    policy.set(id("fixture_edit"), Permission::Allow);
    let mut s = match Session::connect(
        &mut Command::new(env!("CARGO_BIN_EXE_mock-mcp")),
        Duration::from_secs(2),
        policy,
        Limits {
            queue_lifetime: Duration::ZERO,
            ..Limits::default()
        },
    ) {
        Ok(s) => s,
        Err(e) => panic!("fixture: {e:?}"),
    };
    assert!(matches!(s.submit(id("one"), call()), Ok(r) if r.state()==&State::Expired));
    assert!(s.start(&id("one")).is_err());
    assert!(s.active().is_none());
}

#[test]
fn idle_exit_and_catalog_changes_retire_queued_approvals_without_a_second_call() {
    for mode in ["idle-exit", "idle-change", "notification-flood"] {
        let mut s = session(mode, Permission::Allow);
        assert!(s.submit(id("one"), call()).is_ok());
        assert!(s.submit(id("queued"), call()).is_ok());
        assert_eq!(s.start(&id("one")), Ok(true));
        let until = Instant::now() + Duration::from_secs(4);
        while !s.is_closed() {
            assert!(s.poll().is_ok());
            assert!(Instant::now() < until, "{mode}");
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            s.get(&id("queued")).map(|r| r.state()),
            Some(&State::Failed),
            "{mode}"
        );
        assert_eq!(s.start(&id("queued")), Err(Error::Closed));
    }
}
#[test]
fn phase1_acceptance_invalid_denied_altered_and_duplicate_calls_do_not_dispatch() {
    let mut s = session("", Permission::Ask);
    let mut invalid = call();
    invalid.arguments.insert("code".into(), json!(5));
    assert!(s.submit(id("invalid"), invalid).is_err());
    assert!(s.get(&id("invalid")).is_none());
    s.set_permission(id("fixture_edit"), Permission::Deny);
    assert!(s.submit(id("denied"), call()).is_ok());
    assert!(s.start(&id("denied")).is_err());
    s.set_permission(id("fixture_edit"), Permission::Ask);
    assert!(s.submit(id("one"), call()).is_ok());
    assert!(s.approve(&id("one")).is_ok());
    let mut changed = call();
    changed.arguments.insert("code".into(), json!("changed"));
    assert!(s.submit(id("one"), changed).is_err());
    assert_eq!(s.start(&id("one")), Ok(true));
    wait(&mut s);
    assert!(
        matches!(s.get(&id("one")).and_then(|r|r.outcome()),Some(Outcome::ToolResult{result}) if result.pointer("/structuredContent/calls")==Some(&json!(1)))
    );
    assert!(s.submit(id("one"), call()).is_ok());
    assert!(s.start(&id("one")).is_err());
}
