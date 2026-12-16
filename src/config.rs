//! Bounded YAML configuration. Parsing/reload performs no filesystem/network I/O.
use crate::{
    model::{Id, Permission},
    policy::Policy,
    requests::Limits,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt, time::Duration};

const MAX_CONFIG_BYTES: usize = 64 * 1024;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct File {
    schema_version: u32,
    mcp_timeout_seconds: u64,
    limits: LimitFile,
    tools: BTreeMap<Id, Permission>,
}
impl Default for File {
    fn default() -> Self {
        Self {
            schema_version: 1,
            mcp_timeout_seconds: 30,
            limits: LimitFile::default(),
            tools: BTreeMap::new(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct LimitFile {
    records: usize,
    call_bytes: usize,
    result_bytes: usize,
    total_result_bytes: usize,
    queue_seconds: u64,
}
impl Default for LimitFile {
    fn default() -> Self {
        Self {
            records: 128,
            call_bytes: 32768,
            result_bytes: 65536,
            total_result_bytes: 8388608,
            queue_seconds: 30,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    TooLarge,
    Syntax,
    Version,
    Field(&'static str),
    Encode,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Field(field) => write!(f, "Invalid configuration field: {field}"),
            other => write!(f, "Configuration error: {other:?}"),
        }
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Debug, Default)]
pub struct Config {
    file: File,
}
impl Config {
    pub fn parse(input: &str) -> Result<Self, Error> {
        if input.len() > MAX_CONFIG_BYTES {
            return Err(Error::TooLarge);
        }
        let options = serde_saphyr::options! {
            budget: serde_saphyr::budget! {
                max_depth:16, max_nodes:4096, max_events:8192,
                max_aliases:0, max_anchors:0, flow_nesting_limit:16,
            },
        };
        let file: File =
            serde_saphyr::from_str_with_options(input, options).map_err(|_| Error::Syntax)?;
        if file.schema_version != 1 {
            return Err(Error::Version);
        }
        let limits = &file.limits;
        for (valid, name) in [
            ((1..=4096).contains(&limits.records), "limits.records"),
            (
                (1024..=32768).contains(&limits.call_bytes),
                "limits.call_bytes",
            ),
            (
                (1024..=65536).contains(&limits.result_bytes),
                "limits.result_bytes",
            ),
            (
                (limits.result_bytes..=16 * 1024 * 1024).contains(&limits.total_result_bytes),
                "limits.total_result_bytes",
            ),
            (
                (1..=300).contains(&limits.queue_seconds),
                "limits.queue_seconds",
            ),
            (
                (1..=600).contains(&file.mcp_timeout_seconds),
                "mcp_timeout_seconds",
            ),
            (file.tools.len() <= 256, "tools"),
        ] {
            if !valid {
                return Err(Error::Field(name));
            }
        }
        Ok(Self { file })
    }
    /// A staged exact-name edit. No policy, file or active request changes here.
    pub fn with_permission(&self, tool: Id, permission: Permission) -> Result<Self, Error> {
        let mut next = self.clone();
        next.file.tools.insert(tool, permission);
        if next.file.tools.len() > 256 {
            return Err(Error::Field("tools"));
        }
        Ok(next)
    }
    pub fn limits(&self) -> Limits {
        let l = &self.file.limits;
        Limits {
            records: l.records,
            call_bytes: l.call_bytes,
            result_bytes: l.result_bytes,
            total_result_bytes: l.total_result_bytes,
            queue_lifetime: Duration::from_secs(l.queue_seconds),
        }
    }
    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.file.mcp_timeout_seconds)
    }
    pub fn policy(&self) -> Policy {
        let mut policy = Policy::balanced();
        for (tool, permission) in &self.file.tools {
            policy.set(tool.clone(), *permission);
        }
        policy
    }
    pub fn to_yaml(&self) -> Result<String, Error> {
        serde_saphyr::to_string(&self.file).map_err(|_| Error::Encode)
    }
    /// Parse and validate fully before replacement. Caller separately persists
    /// the accepted configuration; active request limits never change implicitly.
    pub fn replace(&mut self, input: &str) -> Result<(), Error> {
        let next = Self::parse(input)?;
        *self = next;
        Ok(())
    }
}
