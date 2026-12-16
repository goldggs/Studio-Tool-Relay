use crate::{
    model::{Call, Completion, Failure, Id, Outcome, Permission, State},
    policy::Policy,
};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

const MAX_NOTE_BYTES: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Full,
    Conflict,
    Missing,
    InvalidTransition,
    InvalidNote,
    InvalidTarget,
    RequestLimit,
    InvalidDeadline,
}

/// Byte limits measure serialized JSON, not exact heap usage. Records and their
/// deduplication identities are retained for the entire process session.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub records: usize,
    pub call_bytes: usize,
    pub result_bytes: usize,
    pub total_result_bytes: usize,
    pub queue_lifetime: Duration,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            records: 128,
            call_bytes: 32 * 1024,
            result_bytes: 64 * 1024,
            total_result_bytes: 8 * 1024 * 1024,
            queue_lifetime: Duration::from_secs(30),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Record {
    call: Call,
    state: State,
    approved: bool,
    deadline: Instant,
    outcome: Option<Outcome>,
}
impl Record {
    pub fn call(&self) -> &Call {
        &self.call
    }
    pub fn state(&self) -> &State {
        &self.state
    }
    pub fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }
    pub fn remaining(&self, now: Instant) -> Duration {
        self.deadline.saturating_duration_since(now)
    }
    fn queued(&self) -> bool {
        matches!(self.state, State::PendingApproval | State::Ready)
    }
    fn expire(&mut self, now: Instant) {
        if self.queued() && now >= self.deadline {
            self.state = State::Expired;
        }
    }
}

/// Single-owner, in-memory state machine. No I/O and no durable crash recovery.
pub struct Requests {
    records: BTreeMap<Id, Record>,
    limits: Limits,
    retained_result_bytes: usize,
}
impl Requests {
    pub fn new(capacity: usize) -> Self {
        Self::with_limits(Limits {
            records: capacity,
            ..Limits::default()
        })
    }
    pub fn with_limits(limits: Limits) -> Self {
        Self {
            records: BTreeMap::new(),
            limits,
            retained_result_bytes: 0,
        }
    }
    pub fn get(&self, id: &Id) -> Option<&Record> {
        self.records.get(id)
    }
    pub fn retained_result_bytes(&self) -> usize {
        self.retained_result_bytes
    }

    /// Duplicates do not renew the original deadline, including at capacity.
    pub fn submit(
        &mut self,
        id: Id,
        call: Call,
        policy: &Policy,
        now: Instant,
    ) -> Result<&Record, Error> {
        if let Some(record) = self.records.get_mut(&id) {
            if record.call != call {
                return Err(Error::Conflict);
            }
            record.expire(now);
        } else {
            if self.records.len() >= self.limits.records {
                return Err(Error::Full);
            }
            if call.studio_id.is_empty()
                || call.studio_id.len() > 512
                || call.studio_id.chars().any(char::is_control)
            {
                return Err(Error::InvalidTarget);
            }
            if serde_json::to_vec(&call)
                .map_err(|_| Error::RequestLimit)?
                .len()
                > self.limits.call_bytes
            {
                return Err(Error::RequestLimit);
            }
            let deadline = now
                .checked_add(self.limits.queue_lifetime)
                .ok_or(Error::InvalidDeadline)?;
            let state = match policy.permission(&call.tool) {
                Permission::Allow => State::Ready,
                Permission::Ask => State::PendingApproval,
                Permission::Deny => State::Denied,
            };
            let mut record = Record {
                call,
                state,
                approved: false,
                deadline,
                outcome: None,
            };
            record.expire(now);
            self.records.insert(id.clone(), record);
        }
        self.records.get(&id).ok_or(Error::Missing)
    }
    pub fn approve(&mut self, id: &Id, now: Instant) -> Result<(), Error> {
        let record = self.records.get_mut(id).ok_or(Error::Missing)?;
        record.expire(now);
        if record.state != State::PendingApproval {
            return Err(Error::InvalidTransition);
        }
        record.approved = true;
        record.state = State::Ready;
        Ok(())
    }
    pub fn reject(&mut self, id: &Id, note: Option<String>, now: Instant) -> Result<(), Error> {
        let record = self.records.get_mut(id).ok_or(Error::Missing)?;
        record.expire(now);
        if record.state != State::PendingApproval {
            return Err(Error::InvalidTransition);
        }
        if note
            .as_ref()
            .is_some_and(|s| s.len() > MAX_NOTE_BYTES || s.chars().any(char::is_control))
        {
            return Err(Error::InvalidNote);
        }
        record.state = State::Rejected { note };
        Ok(())
    }
    /// A cancellation before dispatch is final. Executing work must be handled
    /// by the execution owner as uncertain, never marked safely cancelled here.
    pub fn cancel(&mut self, id: &Id, now: Instant) -> Result<(), Error> {
        let record = self.records.get_mut(id).ok_or(Error::Missing)?;
        record.expire(now);
        if !record.queued() {
            return Err(Error::InvalidTransition);
        }
        record.state = State::Cancelled;
        Ok(())
    }
    pub fn expire(&mut self, now: Instant) {
        for record in self.records.values_mut() {
            record.expire(now);
        }
    }

    /// Serialize with policy edits. Exact approval survives Ask, never Deny.
    pub fn begin(&mut self, id: &Id, policy: &Policy, now: Instant) -> Result<Option<Call>, Error> {
        let record = self.records.get_mut(id).ok_or(Error::Missing)?;
        record.expire(now);
        if record.state != State::Ready {
            return Err(Error::InvalidTransition);
        }
        match policy.permission(&record.call.tool) {
            Permission::Deny => {
                record.state = State::Denied;
                Ok(None)
            }
            Permission::Ask if !record.approved => {
                record.state = State::PendingApproval;
                Ok(None)
            }
            _ => {
                record.state = State::Executing;
                Ok(Some(record.call.clone()))
            }
        }
    }
    pub fn finish(&mut self, id: &Id, completion: Completion) -> Result<(), Error> {
        let record = self.records.get_mut(id).ok_or(Error::Missing)?;
        if record.state != State::Executing {
            return Err(Error::InvalidTransition);
        }
        let (state, outcome) = match completion {
            Completion::ToolResult(result) => {
                let size = serde_json::to_vec(&result)
                    .ok()
                    .map(|bytes| bytes.len())
                    .filter(|size| *size <= self.limits.result_bytes)
                    .filter(|size| {
                        self.retained_result_bytes
                            .checked_add(*size)
                            .is_some_and(|total| total <= self.limits.total_result_bytes)
                    });
                let outcome = if let Some(size) = size {
                    self.retained_result_bytes += size;
                    Outcome::ToolResult { result }
                } else {
                    Outcome::ResultUnavailable {
                        is_error: result
                            .get("isError")
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(false),
                    }
                };
                (State::Completed, outcome)
            }
            Completion::ProtocolError { code } => {
                (State::Completed, Outcome::ProtocolError { code })
            }
            Completion::NotDispatched { reason } => {
                (State::Failed, Outcome::NotDispatched { reason })
            }
            Completion::Unknown { reason } => (State::OutcomeUnknown, Outcome::Unknown { reason }),
        };
        record.state = state;
        record.outcome = Some(outcome);
        Ok(())
    }
    /// Retire a transport session without reusing queued approvals. A known
    /// terminal outcome is immutable, including after a late worker response.
    pub fn disconnect(&mut self, reason: Failure, now: Instant) {
        for record in self.records.values_mut() {
            record.expire(now);
            if record.state == State::Executing {
                record.state = State::OutcomeUnknown;
                record.outcome = Some(Outcome::Unknown { reason });
            } else if record.queued() {
                record.state = State::Failed;
                record.outcome = Some(Outcome::NotDispatched {
                    reason: Failure::Disconnected,
                });
            }
        }
    }
}
