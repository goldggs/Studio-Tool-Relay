use serde_json::json;
use std::time::Instant;
use studio_tool_relay::{
    model::{Call, Completion, Failure, Id, Permission, State},
    policy::Policy,
    requests::{Error, Requests},
};

fn id(s: &str) -> Id {
    match s.to_owned().try_into() {
        Ok(id) => id,
        Err(e) => panic!("test fixture: {e}"),
    }
}
fn call() -> Call {
    Call {
        tool: id("fixture_edit"),
        studio_id: "studio-1".into(),
        arguments: serde_json::Map::new(),
    }
}
fn configured(permission: Permission) -> Policy {
    let mut p = Policy::default();
    p.set(id("fixture_edit"), permission);
    p
}
#[test]
fn unknown_tools_ask() {
    assert_eq!(
        Policy::default().permission(&id("new_tool")),
        Permission::Ask
    );
}
#[test]
fn invalid_identifiers_and_envelopes_rejected() {
    for name in ["", "tool\n", "tool name", "🦀", "../tool"] {
        assert!(Id::try_from(name.to_string()).is_err());
    }
    assert!(
        serde_json::from_value::<Call>(
            json!({"tool":"ok", "studio_id":"s", "arguments":{}, "extra":true})
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<Call>(json!({"tool":"ok", "studio_id":"s", "arguments":[]}))
            .is_err()
    );
}
#[test]
fn exact_approval_and_one_dispatch() -> Result<(), Error> {
    let p = Policy::default();
    let mut r = Requests::new(4);
    let key = id("one");
    assert_eq!(
        r.submit(key.clone(), call(), &p, Instant::now())?.state(),
        &State::PendingApproval
    );
    assert_eq!(
        r.begin(&key, &p, Instant::now()),
        Err(Error::InvalidTransition)
    );
    r.approve(&key, Instant::now())?;
    assert!(r.begin(&key, &p, Instant::now())?.is_some());
    assert_eq!(
        r.begin(&key, &p, Instant::now()),
        Err(Error::InvalidTransition)
    );
    r.finish(&key, Completion::ToolResult(json!({"content":[]})))?;
    assert_eq!(
        r.submit(key, call(), &p, Instant::now())?.state(),
        &State::Completed
    );
    Ok(())
}
#[test]
fn payload_or_target_change_conflicts() -> Result<(), Error> {
    let p = Policy::default();
    let mut r = Requests::new(4);
    let key = id("one");
    r.submit(key.clone(), call(), &p, Instant::now())?;
    r.approve(&key, Instant::now())?;
    let mut changed = call();
    changed.arguments.insert("code".into(), json!("different"));
    assert!(matches!(
        r.submit(key.clone(), changed, &p, Instant::now()),
        Err(Error::Conflict)
    ));
    let mut changed = call();
    changed.studio_id = "studio-2".into();
    assert!(matches!(
        r.submit(key, changed, &p, Instant::now()),
        Err(Error::Conflict)
    ));
    Ok(())
}
#[test]
fn rejection_note_is_preserved_and_does_not_change_policy() -> Result<(), Error> {
    let p = Policy::default();
    let mut r = Requests::new(4);
    let key = id("one");
    r.submit(key.clone(), call(), &p, Instant::now())?;
    r.reject(&key, Some("Wrong script".into()), Instant::now())?;
    assert_eq!(
        r.submit(key.clone(), call(), &p, Instant::now())?.state(),
        &State::Rejected {
            note: Some("Wrong script".into())
        }
    );
    assert_eq!(
        r.approve(&key, Instant::now()),
        Err(Error::InvalidTransition)
    );
    assert_eq!(p.permission(&id("fixture_edit")), Permission::Ask);
    Ok(())
}
#[test]
fn denial_cannot_be_approved() -> Result<(), Error> {
    let p = configured(Permission::Deny);
    let mut r = Requests::new(2);
    let key = id("one");
    assert_eq!(
        r.submit(key.clone(), call(), &p, Instant::now())?.state(),
        &State::Denied
    );
    assert_eq!(
        r.approve(&key, Instant::now()),
        Err(Error::InvalidTransition)
    );
    assert_eq!(
        r.begin(&key, &p, Instant::now()),
        Err(Error::InvalidTransition)
    );
    Ok(())
}
#[test]
fn policy_tightening_applies_before_dispatch() -> Result<(), Error> {
    let mut p = configured(Permission::Allow);
    let mut r = Requests::new(2);
    let key = id("one");
    r.submit(key.clone(), call(), &p, Instant::now())?;
    p.set(id("fixture_edit"), Permission::Ask);
    assert!(r.begin(&key, &p, Instant::now())?.is_none());
    r.approve(&key, Instant::now())?;
    p.set(id("fixture_edit"), Permission::Deny);
    assert!(r.begin(&key, &p, Instant::now())?.is_none());
    assert_eq!(r.get(&key).map(|v| v.state()), Some(&State::Denied));
    Ok(())
}
#[test]
fn uncertain_outcome_never_replays() -> Result<(), Error> {
    let p = configured(Permission::Allow);
    let mut r = Requests::new(2);
    let key = id("one");
    r.submit(key.clone(), call(), &p, Instant::now())?;
    r.begin(&key, &p, Instant::now())?;
    r.finish(
        &key,
        Completion::Unknown {
            reason: Failure::Timeout,
        },
    )?;
    assert_eq!(
        r.submit(key.clone(), call(), &p, Instant::now())?.state(),
        &State::OutcomeUnknown
    );
    assert_eq!(
        r.begin(&key, &p, Instant::now()),
        Err(Error::InvalidTransition)
    );
    Ok(())
}
#[test]
fn full_store_keeps_dedup_history() -> Result<(), Error> {
    let p = Policy::default();
    let mut r = Requests::new(1);
    r.submit(id("one"), call(), &p, Instant::now())?;
    assert!(matches!(
        r.submit(id("two"), call(), &p, Instant::now()),
        Err(Error::Full)
    ));
    assert!(r.submit(id("one"), call(), &p, Instant::now()).is_ok());
    Ok(())
}
#[test]
fn note_limits_and_invalid_target() -> Result<(), Error> {
    let p = Policy::default();
    let mut r = Requests::new(2);
    let key = id("one");
    r.submit(key.clone(), call(), &p, Instant::now())?;
    for note in ["\u{1b}[31m".to_string(), "x".repeat(2049)] {
        assert_eq!(
            r.reject(&key, Some(note), Instant::now()),
            Err(Error::InvalidNote)
        );
    }
    assert_eq!(
        r.get(&key).map(|v| v.state()),
        Some(&State::PendingApproval)
    );
    let mut bad = call();
    bad.studio_id.clear();
    assert!(matches!(
        r.submit(id("two"), bad, &p, Instant::now()),
        Err(Error::InvalidTarget)
    ));
    Ok(())
}
