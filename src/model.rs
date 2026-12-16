use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt;

/// Bounded opaque identifier. No whitespace or terminal control characters.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Id(String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidId;
impl fmt::Display for InvalidId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("identifier must be 1-128 ASCII letters, digits, underscores, hyphens, or dots")
    }
}
impl std::error::Error for InvalidId {}
impl TryFrom<String> for Id {
    type Error = InvalidId;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.is_empty()
            || value.len() > 128
            || !value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        {
            return Err(InvalidId);
        }
        Ok(Self(value))
    }
}
impl From<Id> for String {
    fn from(value: Id) -> Self {
        value.0
    }
}
impl AsRef<str> for Id {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// One resolved immutable target and payload. Tool schemas are validated by a
/// catalog adapter before this value is submitted through Relay.
/// studio_id is intentionally opaque: do not assume Roblox's identifier format.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub tool: Id,
    pub studio_id: String,
    pub arguments: Map<String, Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Allow,
    Ask,
    Deny,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum State {
    PendingApproval,
    Ready,
    Executing,
    Completed,
    Failed,
    Expired,
    Cancelled,
    Rejected { note: Option<String> },
    Denied,
    OutcomeUnknown,
}

/// Transport/lifecycle causes contain no upstream prose or secret argument values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    Disconnected,
    Timeout,
    Protocol,
    Io,
    FrameLimit,
    Cancelled,
}

/// Typed completion supplied by the local execution owner, never remote input.
#[derive(Clone, Debug, PartialEq)]
pub enum Completion {
    ToolResult(Value),
    ProtocolError { code: i64 },
    NotDispatched { reason: Failure },
    Unknown { reason: Failure },
}

/// Retained outcome. Completed does not imply successful tool execution.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    ToolResult { result: Value },
    ProtocolError { code: i64 },
    NotDispatched { reason: Failure },
    Unknown { reason: Failure },
    ResultUnavailable { is_error: bool },
}
