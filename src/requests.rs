use crate::{
    model::{Call, Id, Permission, State},
    policy::Policy,
};
use std::collections::BTreeMap;

const MAX_NOTE_BYTES: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Full,
    Conflict,
    Missing,
    InvalidTransition,
    InvalidNote,
    InvalidTarget,
}

#[derive(Clone, Debug)]
pub struct Record {
    call: Call,
    state: State,
    approved: bool,
}
impl Record {
    pub fn call(&self) -> &Call {
        &self.call
    }
    pub fn state(&self) -> &State {
        &self.state
    }
}

/// Single-owner, in-memory state machine. Retain every ID until session ends;
/// reject new work at capacity instead of evicting deduplication history.
/// No process/network execution happens here. Not durable across restart.
pub struct Requests {
    records: BTreeMap<Id, Record>,
    capacity: usize,
}
impl Requests {
    pub fn new(capacity: usize) -> Self {
        Self {
            records: BTreeMap::new(),
            capacity,
        }
    }
    pub fn get(&self, id: &Id) -> Option<&Record> {
        self.records.get(id)
    }

    /// Existing IDs return their original record, including denied/rejected ones.
    pub fn submit(&mut self, id: Id, call: Call, policy: &Policy) -> Result<&Record, Error> {
        if let Some(record) = self.records.get(&id) {
            if record.call != call {
                return Err(Error::Conflict);
            }
        } else {
            if self.records.len() >= self.capacity {
                return Err(Error::Full);
            }
            if call.studio_id.is_empty()
                || call.studio_id.len() > 512
                || call.studio_id.chars().any(char::is_control)
            {
                return Err(Error::InvalidTarget);
            }
            let state = match policy.permission(&call.tool) {
                Permission::Allow => State::Ready,
                Permission::Ask => State::PendingApproval,
                Permission::Deny => State::Denied,
            };
            self.records.insert(
                id.clone(),
                Record {
                    call,
                    state,
                    approved: false,
                },
            );
        }
        self.records.get(&id).ok_or(Error::Missing)
    }
    pub fn approve(&mut self, id: &Id) -> Result<(), Error> {
        let record = self.records.get_mut(id).ok_or(Error::Missing)?;
        if record.state != State::PendingApproval {
            return Err(Error::InvalidTransition);
        }
        record.approved = true;
        record.state = State::Ready;
        Ok(())
    }
    pub fn reject(&mut self, id: &Id, note: Option<String>) -> Result<(), Error> {
        if note
            .as_ref()
            .is_some_and(|s| s.len() > MAX_NOTE_BYTES || s.chars().any(char::is_control))
        {
            return Err(Error::InvalidNote);
        }
        let record = self.records.get_mut(id).ok_or(Error::Missing)?;
        if record.state != State::PendingApproval {
            return Err(Error::InvalidTransition);
        }
        record.state = State::Rejected { note };
        Ok(())
    }
    /// Must be serialized with policy updates by the future owning worker.
    /// A stricter current policy revokes an earlier auto-allow. An exact local
    /// approval remains valid under Ask, but never overrides a current Deny.
    pub fn begin(&mut self, id: &Id, policy: &Policy) -> Result<Option<Call>, Error> {
        let record = self.records.get_mut(id).ok_or(Error::Missing)?;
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
    pub fn finish(&mut self, id: &Id, outcome_known: bool) -> Result<(), Error> {
        let record = self.records.get_mut(id).ok_or(Error::Missing)?;
        if record.state != State::Executing {
            return Err(Error::InvalidTransition);
        }
        record.state = if outcome_known {
            State::Completed
        } else {
            State::OutcomeUnknown
        };
        Ok(())
    }
}
