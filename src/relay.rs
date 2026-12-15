//! Validating local coordinator. Not an HTTP API or authentication boundary.
use crate::{
    catalog::{self, Catalog},
    model::{Call, Id, Permission},
    policy::Policy,
    requests::{self, Record, Requests},
};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Catalog(catalog::Error),
    Request(requests::Error),
}

/// One immutable catalog per session. Refresh requires a new session so stale
/// approvals cannot cross a changed tool contract. No caller can mutate records.
pub struct Relay {
    catalog: Catalog,
    policy: Policy,
    requests: Requests,
}
impl Relay {
    pub fn new(catalog: Catalog, policy: Policy, capacity: usize) -> Self {
        Self {
            catalog,
            policy,
            requests: Requests::new(capacity),
        }
    }
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }
    pub fn get(&self, id: &Id) -> Option<&Record> {
        self.requests.get(id)
    }
    pub fn set_permission(&mut self, tool: Id, permission: Permission) {
        self.policy.set(tool, permission);
    }
    pub fn submit(&mut self, id: Id, call: Call) -> Result<&Record, Error> {
        let prepared = self.catalog.prepare(call).map_err(Error::Catalog)?;
        self.requests
            .submit(id, prepared, &self.policy)
            .map_err(Error::Request)
    }
    /// Local operator action only. Never expose as a remote agent command.
    pub fn approve(&mut self, id: &Id) -> Result<(), Error> {
        self.requests.approve(id).map_err(Error::Request)
    }
    pub fn reject(&mut self, id: &Id, note: Option<String>) -> Result<(), Error> {
        self.requests.reject(id, note).map_err(Error::Request)
    }
    pub fn begin(&mut self, id: &Id) -> Result<Option<Call>, Error> {
        self.requests
            .begin(id, &self.policy)
            .map_err(Error::Request)
    }
    pub fn finish(&mut self, id: &Id, outcome_known: bool) -> Result<(), Error> {
        self.requests
            .finish(id, outcome_known)
            .map_err(Error::Request)
    }
}
