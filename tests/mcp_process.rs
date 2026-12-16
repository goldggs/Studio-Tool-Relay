#![cfg(feature = "test-fixtures")]
use serde_json::json;
use std::{process::Command, time::Duration};
use studio_tool_relay::{
    catalog::Catalog,
    mcp::{Client, Error},
    model::{Call, Completion, Id, State},
    policy::Policy,
    relay::Relay,
};

fn client(mode: &str) -> Result<Client, Error> {
    Client::spawn(
        Command::new(env!("CARGO_BIN_EXE_mock-mcp")).arg(mode),
        Duration::from_secs(2),
    )
}
fn call() -> Call {
    match serde_json::from_value(
        json!({"tool":"fixture_edit", "studio_id":"studio-1", "arguments":{"code":"fixture"}}),
    ) {
        Ok(value) => value,
        Err(e) => panic!("fixture: {e}"),
    }
}
#[test]
fn initialize_discover_validate_approve_and_forward() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = client("").map_err(|e| format!("{e:?}"))?;
    let catalog = Catalog::new(client.discover().map_err(|e| format!("{e:?}"))?)
        .map_err(|e| format!("{e:?}"))?;
    let mut relay = Relay::new(catalog, Policy::default(), 4);
    let id: Id = "one".to_string().try_into()?;
    assert!(
        matches!(relay.submit(id.clone(), call()), Ok(record) if record.state() == &State::PendingApproval)
    );
    assert!(relay.approve(&id).is_ok());
    let prepared = match relay.begin(&id) {
        Ok(Some(call)) => call,
        other => panic!("unexpected: {other:?}"),
    };
    let result = client.call(&prepared).map_err(|e| format!("{e:?}"))?;
    assert_eq!(
        result.pointer("/structuredContent/arguments/studio_id"),
        Some(&json!("studio-1"))
    );
    assert_eq!(result.pointer("/content/1/type"), Some(&json!("image")));
    assert!(relay.finish(&id, Completion::ToolResult(result)).is_ok());
    assert!(matches!(relay.submit(id, call()), Ok(record) if record.state() == &State::Completed));
    Ok(())
}
#[test]
fn transport_failures_close_instead_of_replaying() {
    for (mode, expected) in [
        ("disconnect", Error::Closed),
        ("malformed", Error::Protocol),
        ("oversized", Error::FrameLimit),
        ("wrong-id", Error::Protocol),
        ("slow", Error::Timeout),
    ] {
        let mut c = match client(mode) {
            Ok(c) => c,
            Err(e) => panic!("startup: {e:?}"),
        };
        assert_eq!(c.call(&call()), Err(expected), "{mode}");
        assert_eq!(c.call(&call()), Err(Error::Closed), "{mode}");
    }
}
#[test]
fn tool_failure_is_a_result_not_transport_success_claim() {
    let mut c = match client("tool-error") {
        Ok(c) => c,
        Err(e) => panic!("startup: {e:?}"),
    };
    assert!(matches!(c.call(&call()), Ok(result) if result.get("isError") == Some(&json!(true))));
}
#[test]
fn protocol_errors_are_distinct_and_framing_survives() {
    let mut c = match client("protocol-error") {
        Ok(c) => c,
        Err(e) => panic!("startup: {e:?}"),
    };
    assert_eq!(c.call(&call()), Err(Error::Remote { code: -32602 }));
    assert!(c.discover().is_ok());
}
#[test]
fn pagination_is_bounded_and_detects_repeated_cursor() {
    let mut c = match client("pagination") {
        Ok(c) => c,
        Err(e) => panic!("startup: {e:?}"),
    };
    assert!(matches!(c.discover(), Ok(tools) if tools.len() == 1));
    let mut c = match client("cursor-loop") {
        Ok(c) => c,
        Err(e) => panic!("startup: {e:?}"),
    };
    assert!(matches!(c.discover(), Err(Error::Protocol)));
}
#[test]
fn incompatible_protocol_is_rejected_at_startup() {
    assert!(matches!(client("wrong-version"), Err(Error::Protocol)));
}

#[test]
fn nonblocking_client_rejects_concurrent_calls() {
    let mut c = match client("slow") {
        Ok(c) => c,
        Err(e) => panic!("startup: {e:?}"),
    };
    assert_eq!(c.start_call(&call()), Ok(()));
    assert_eq!(c.start_call(&call()), Err(Error::Busy));
    assert!(matches!(c.discover(), Err(Error::Busy)));
    assert!(c.poll_call().is_none());
    c.disconnect();
    assert!(c.is_closed());
    assert!(c.poll_call().is_none());
}
#[test]
fn oversized_outbound_call_is_not_enqueued_and_does_not_break_framing() {
    let mut c = match client("") {
        Ok(c) => c,
        Err(e) => panic!("startup: {e:?}"),
    };
    let mut request = call();
    request
        .arguments
        .insert("code".into(), json!("x".repeat(65536)));
    assert_eq!(c.start_call(&request), Err(Error::FrameLimit));
    assert!(!c.is_closed());
    assert!(c.discover().is_ok());
}

#[test]
fn discovery_above_64k_is_accepted_but_call_limit_is_restored() -> Result<(), String> {
    let mut c = client("large-catalog").map_err(|e| format!("{e:?}"))?;
    for _ in 0..2 {
        let tools = c.discover().map_err(|e| format!("{e:?}"))?;
        assert_eq!(tools.len(), 40);
        assert!(serde_json::to_vec(&tools).map_err(|e| e.to_string())?.len() > 65536);
        assert!(Catalog::new(tools).is_ok());
    }
    assert_eq!(c.call(&call()), Err(Error::FrameLimit));
    assert!(c.is_closed());
    Ok(())
}

#[test]
fn discovery_still_rejects_frames_above_two_mib() -> Result<(), String> {
    let mut c = client("discovery-over-limit").map_err(|e| format!("{e:?}"))?;
    assert_eq!(c.discover().map(|_| ()), Err(Error::FrameLimit));
    assert!(c.is_closed());
    Ok(())
}

#[test]
fn explicit_larger_local_result_budget_is_scoped_and_bounded() -> Result<(), String> {
    let mut c = client("large-catalog").map_err(|e| format!("{e:?}"))?;
    assert!(c.call_with_response_limit(&call(), 128 * 1024).is_ok());
    assert_eq!(
        c.call_with_response_limit(&call(), 8 * 1024 * 1024 + 1),
        Err(Error::FrameLimit)
    );
    assert!(!c.is_closed());
    assert_eq!(c.call(&call()), Err(Error::FrameLimit));
    assert!(c.is_closed());
    let mut c = client("slow").map_err(|e| format!("{e:?}"))?;
    assert_eq!(c.start_call(&call()), Ok(()));
    assert_eq!(
        c.call_with_response_limit(&call(), 128 * 1024),
        Err(Error::Busy)
    );
    c.disconnect();
    Ok(())
}
