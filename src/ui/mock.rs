//! Explicitly synthetic Studio adapter. Timers, not sleeps; real Relay lifecycle.
use crate::{
    catalog::{Catalog, Tool},
    config::Config,
    model::{Call, Completion, Failure, Id, State},
    relay::{self, Relay},
};
use serde_json::json;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    Read,
    Edit,
    Long,
    Unavailable,
    Slow,
}
impl Scenario {
    pub const ALL: [Self; 5] = [
        Self::Read,
        Self::Edit,
        Self::Long,
        Self::Unavailable,
        Self::Slow,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Read => "Read (Allow)",
            Self::Edit => "Edit (Ask)",
            Self::Long => "Long code (Ask)",
            Self::Unavailable => "Oversized result (Ask)",
            Self::Slow => "Slow call (Ask, cancel/disconnect)",
        }
    }
}
pub struct Mock {
    pub relay: Relay,
    pub ids: Vec<Id>,
    pub closed: bool,
    active: Option<(Id, Instant, Scenario)>,
    timeout: Duration,
    scenarios: Vec<Scenario>,
}
impl Mock {
    pub fn new(config: &Config) -> Result<Self, String> {
        let mut tools = Vec::new();
        for name in ["script_read", "multi_edit", "mock_unavailable", "mock_slow"] {
            tools.push(Tool {
                name: Id::try_from(name.to_owned()).map_err(|_| "Invalid mock tool")?,
                description: "Synthetic Phase 2 fixture. No Studio connection.".into(),
                input_schema: json!({
                    "type":"object",
                    "properties":{"studio_id":{"type":"string"},"code":{"type":"string"}},
                    "required":["code"],
                    "additionalProperties":false
                }),
            });
        }
        let catalog = Catalog::new(tools).map_err(|_| "Invalid mock catalog")?;
        Ok(Self {
            relay: Relay::with_limits(catalog, config.policy(), config.limits()),
            ids: Vec::new(),
            closed: false,
            active: None,
            timeout: config.timeout(),
            scenarios: Vec::new(),
        })
    }
    pub fn submit(&mut self, scenario: Scenario) -> Result<(), String> {
        if self.closed {
            return Err("Mock disconnected. Quit and restart for a new session.".into());
        }
        let id = Id::try_from(format!("mock-{:03}", self.ids.len() + 1))
            .map_err(|_| "Invalid mock ID")?;
        let tool = match scenario {
            Scenario::Read => "script_read",
            Scenario::Edit | Scenario::Long => "multi_edit",
            Scenario::Unavailable => "mock_unavailable",
            Scenario::Slow => "mock_slow",
        };
        let code = if scenario == Scenario::Long {
            (1..=150)
                .map(|n| format!("print({n}, 'Workspace.模型')\n"))
                .collect::<String>()
        } else {
            "print('Synthetic Phase 2 request; no Studio effects')".into()
        };
        self.relay
            .submit(
                id.clone(),
                Call {
                    tool: Id::try_from(tool.to_owned()).map_err(|_| "Invalid mock tool")?,
                    studio_id: "mock-studio-1".into(),
                    arguments: serde_json::Map::from_iter([("code".into(), code.into())]),
                },
            )
            .map_err(|e| format!("Mock submission refused: {}", error_label(&e)))?;
        self.ids.push(id);
        self.scenarios.push(scenario);
        Ok(())
    }
    pub fn tick(&mut self, now: Instant) {
        self.relay.expire();
        if let Some((id, due, scenario)) = &self.active
            && now >= *due
        {
            if *scenario == Scenario::Slow && self.timeout < Duration::from_secs(60) {
                self.disconnect(Failure::Timeout);
                return;
            }
            let result = if *scenario == Scenario::Unavailable {
                "x".repeat(65537)
            } else {
                "Mock operation completed. No Studio effects.".into()
            };
            let _ = self.relay.finish(
                id,
                Completion::ToolResult(
                    json!({"isError":false,"content":[{"type":"text","text":result}]}),
                ),
            );
            self.active = None;
        }
        if self.closed || self.active.is_some() {
            return;
        }
        for (index, id) in self.ids.iter().enumerate() {
            if self
                .relay
                .get(id)
                .is_some_and(|r| *r.state() == State::Ready)
                && matches!(self.relay.begin(id), Ok(Some(_)))
            {
                let scenario = self.scenarios[index];
                let duration = if scenario == Scenario::Slow {
                    Duration::from_secs(60)
                } else {
                    Duration::from_millis(800)
                };
                self.active = Some((id.clone(), now + duration.min(self.timeout), scenario));
                break;
            }
        }
    }
    pub fn cancel(&mut self, id: &Id) -> Result<(), relay::Error> {
        if self
            .active
            .as_ref()
            .is_some_and(|(active, _, _)| active == id)
        {
            self.disconnect(Failure::Cancelled);
            Ok(())
        } else {
            self.relay.cancel(id)
        }
    }
    pub fn disconnect(&mut self, reason: Failure) {
        self.relay.disconnect(reason);
        self.active = None;
        self.closed = true;
    }
    pub fn has_work(&self) -> bool {
        self.ids.iter().any(|id| {
            self.relay.get(id).is_some_and(|r| {
                matches!(
                    r.state(),
                    State::PendingApproval | State::Ready | State::Executing
                )
            })
        })
    }
}
pub fn error_label(error: &relay::Error) -> &'static str {
    use crate::{catalog::Error as C, requests::Error as R};
    match error {
        relay::Error::Catalog(C::UnknownTool) => {
            "unknown tool; no correction or dispatch attempted"
        }
        relay::Error::Catalog(C::InvalidArguments(_)) => {
            "arguments fail the declared schema; no request queued"
        }
        relay::Error::Catalog(C::ArgumentLimit) => {
            "argument byte/depth limit exceeded; reduce the request"
        }
        relay::Error::Catalog(C::InvalidTarget) => {
            "invalid Studio target; supply an exact resolved target"
        }
        relay::Error::Catalog(C::TargetConflict) => {
            "target conflicts with arguments; submit a new consistent request"
        }
        relay::Error::Catalog(_) => "catalog contract unavailable; start a fresh session",
        relay::Error::Request(R::Full) => {
            "request capacity reached; retained identities are not evicted"
        }
        relay::Error::Request(R::Conflict) => {
            "request ID conflicts with an immutable call; use a new ID"
        }
        relay::Error::Request(R::Missing) => "request not found; select a retained request",
        relay::Error::Request(R::InvalidTransition) => {
            "request is no longer actionable; inspect its current state"
        }
        relay::Error::Request(R::InvalidNote) => {
            "note must be at most 2048 bytes without control characters"
        }
        relay::Error::Request(R::InvalidTarget) => {
            "invalid Studio target; submit an exact resolved target"
        }
        relay::Error::Request(R::RequestLimit) => {
            "prepared call exceeds retention limit; reduce the request"
        }
        relay::Error::Request(R::InvalidDeadline) => {
            "queue deadline is invalid; correct the session limits"
        }
    }
}
