use serde_json::json;
use std::time::{Duration, Instant};
use studio_tool_relay::{
    model::{Call, Completion, Failure, Id, Outcome, Permission, State},
    policy::Policy,
    requests::{Error, Limits, Requests},
};
fn id(s: &str) -> Id {
    match s.to_owned().try_into() {
        Ok(id) => id,
        Err(e) => panic!("fixture: {e}"),
    }
}
fn call() -> Call {
    Call {
        tool: id("fixture_edit"),
        studio_id: "studio-1".into(),
        arguments: serde_json::Map::new(),
    }
}
fn allow() -> Policy {
    let mut p = Policy::default();
    p.set(id("fixture_edit"), Permission::Allow);
    p
}
fn result() -> serde_json::Value {
    json!({"content":[{"type":"text","text":"done"}], "isError":false})
}

#[test]
fn duplicate_and_approval_never_renew_original_deadline() -> Result<(), Error> {
    let now = Instant::now();
    let mut r = Requests::new(4);
    let p = Policy::default();
    r.submit(id("one"), call(), &p, now)?;
    r.submit(id("one"), call(), &p, now + Duration::from_secs(29))?;
    r.approve(&id("one"), now + Duration::from_secs(29))?;
    let record = r.get(&id("one")).ok_or(Error::Missing)?;
    assert_eq!(
        record.remaining(now + Duration::from_secs(29)),
        Duration::from_secs(1)
    );
    assert_eq!(
        r.begin(&id("one"), &p, now + Duration::from_secs(30)),
        Err(Error::InvalidTransition)
    );
    assert_eq!(r.get(&id("one")).map(|r| r.state()), Some(&State::Expired));
    assert_eq!(
        r.approve(&id("one"), now + Duration::from_secs(31)),
        Err(Error::InvalidTransition)
    );
    Ok(())
}
#[test]
fn expiry_is_enforced_at_approval_without_a_prior_tick() -> Result<(), Error> {
    let now = Instant::now();
    let mut r = Requests::new(2);
    let p = Policy::default();
    r.submit(id("one"), call(), &p, now)?;
    assert_eq!(
        r.approve(&id("one"), now + Duration::from_secs(30)),
        Err(Error::InvalidTransition)
    );
    assert_eq!(r.get(&id("one")).map(|r| r.state()), Some(&State::Expired));
    Ok(())
}
#[test]
fn executing_work_does_not_expire_as_if_it_never_ran() -> Result<(), Error> {
    let now = Instant::now();
    let mut r = Requests::new(2);
    let p = allow();
    r.submit(id("one"), call(), &p, now)?;
    r.begin(&id("one"), &p, now)?;
    r.expire(now + Duration::from_secs(100));
    assert_eq!(
        r.get(&id("one")).map(|r| r.state()),
        Some(&State::Executing)
    );
    r.finish(
        &id("one"),
        Completion::Unknown {
            reason: Failure::Timeout,
        },
    )?;
    assert_eq!(
        r.get(&id("one")).map(|r| r.state()),
        Some(&State::OutcomeUnknown)
    );
    Ok(())
}
#[test]
fn queued_cancellation_is_terminal_and_retains_identity() -> Result<(), Error> {
    let now = Instant::now();
    let p = allow();
    let mut r = Requests::new(1);
    r.submit(id("one"), call(), &p, now)?;
    r.cancel(&id("one"), now)?;
    assert_eq!(
        r.submit(id("one"), call(), &p, now)?.state(),
        &State::Cancelled
    );
    assert_eq!(r.begin(&id("one"), &p, now), Err(Error::InvalidTransition));
    assert!(matches!(
        r.submit(id("two"), call(), &p, now),
        Err(Error::Full)
    ));
    Ok(())
}
#[test]
fn executing_cancellation_requires_owner_uncertainty_handling() -> Result<(), Error> {
    let now = Instant::now();
    let p = allow();
    let mut r = Requests::new(2);
    r.submit(id("one"), call(), &p, now)?;
    r.begin(&id("one"), &p, now)?;
    assert_eq!(r.cancel(&id("one"), now), Err(Error::InvalidTransition));
    r.disconnect(Failure::Cancelled, now);
    assert_eq!(
        r.get(&id("one")).and_then(|r| r.outcome()),
        Some(&Outcome::Unknown {
            reason: Failure::Cancelled
        })
    );
    assert_eq!(
        r.finish(&id("one"), Completion::ToolResult(result())),
        Err(Error::InvalidTransition)
    );
    Ok(())
}
#[test]
fn disconnect_separates_active_queued_and_known_outcomes() -> Result<(), Error> {
    let now = Instant::now();
    let p = allow();
    let mut r = Requests::new(4);
    for key in ["done", "active", "queued"] {
        r.submit(id(key), call(), &p, now)?;
    }
    r.begin(&id("done"), &p, now)?;
    r.finish(&id("done"), Completion::ToolResult(result()))?;
    r.begin(&id("active"), &p, now)?;
    r.disconnect(Failure::Io, now);
    r.disconnect(Failure::Disconnected, now);
    assert_eq!(
        r.get(&id("done")).and_then(|r| r.outcome()),
        Some(&Outcome::ToolResult { result: result() })
    );
    assert_eq!(
        r.get(&id("active")).and_then(|r| r.outcome()),
        Some(&Outcome::Unknown {
            reason: Failure::Io
        })
    );
    assert_eq!(
        r.get(&id("queued")).and_then(|r| r.outcome()),
        Some(&Outcome::NotDispatched {
            reason: Failure::Disconnected
        })
    );
    Ok(())
}
#[test]
fn individual_result_limit_is_explicit_and_does_not_allow_replay() -> Result<(), Error> {
    let now = Instant::now();
    let p = allow();
    let mut r = Requests::with_limits(Limits {
        result_bytes: 1,
        ..Limits::default()
    });
    r.submit(id("one"), call(), &p, now)?;
    r.begin(&id("one"), &p, now)?;
    r.finish(
        &id("one"),
        Completion::ToolResult(json!({"content":[], "isError":true})),
    )?;
    let record = r.submit(id("one"), call(), &p, now)?;
    assert_eq!(record.state(), &State::Completed);
    assert_eq!(
        record.outcome(),
        Some(&Outcome::ResultUnavailable { is_error: true })
    );
    assert_eq!(r.retained_result_bytes(), 0);
    assert_eq!(r.begin(&id("one"), &p, now), Err(Error::InvalidTransition));
    Ok(())
}
#[test]
fn total_result_budget_preserves_older_results() -> Result<(), Error> {
    let now = Instant::now();
    let p = allow();
    let size = serde_json::to_vec(&result())
        .map_err(|_| Error::RequestLimit)?
        .len();
    let mut r = Requests::with_limits(Limits {
        total_result_bytes: size,
        ..Limits::default()
    });
    for key in ["one", "two"] {
        r.submit(id(key), call(), &p, now)?;
        r.begin(&id(key), &p, now)?;
        r.finish(&id(key), Completion::ToolResult(result()))?;
    }
    assert_eq!(r.retained_result_bytes(), size);
    assert_eq!(
        r.get(&id("one")).and_then(|r| r.outcome()),
        Some(&Outcome::ToolResult { result: result() })
    );
    assert_eq!(
        r.get(&id("two")).and_then(|r| r.outcome()),
        Some(&Outcome::ResultUnavailable { is_error: false })
    );
    Ok(())
}
#[test]
fn oversized_calls_and_unrepresentable_deadlines_do_not_insert() {
    let now = Instant::now();
    let p = allow();
    let mut r = Requests::with_limits(Limits {
        call_bytes: 1,
        ..Limits::default()
    });
    assert!(matches!(
        r.submit(id("one"), call(), &p, now),
        Err(Error::RequestLimit)
    ));
    assert!(r.get(&id("one")).is_none());
    let mut r = Requests::with_limits(Limits {
        queue_lifetime: Duration::MAX,
        ..Limits::default()
    });
    assert!(matches!(
        r.submit(id("one"), call(), &p, now),
        Err(Error::InvalidDeadline)
    ));
    assert!(r.get(&id("one")).is_none());
}
#[test]
fn terminal_rejection_note_survives_expiry_and_disconnect() -> Result<(), Error> {
    let now = Instant::now();
    let p = Policy::default();
    let mut r = Requests::new(1);
    r.submit(id("one"), call(), &p, now)?;
    r.reject(&id("one"), Some("Wrong script".into()), now)?;
    r.expire(now + Duration::from_secs(60));
    r.disconnect(Failure::Disconnected, now + Duration::from_secs(60));
    assert_eq!(
        r.get(&id("one")).map(|r| r.state()),
        Some(&State::Rejected {
            note: Some("Wrong script".into())
        })
    );
    Ok(())
}
