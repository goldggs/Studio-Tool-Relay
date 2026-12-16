//! Nonblocking local execution owner. No remote approval route or reconnect.
use crate::{
    catalog::{self, Catalog},
    mcp::{self, Client},
    model::{Call, Completion, Failure, Id, Permission},
    policy::Policy,
    relay::{self, Relay},
    requests::{Limits, Record},
};
use std::{process::Command, time::Duration};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Mcp(mcp::Error),
    Catalog(catalog::Error),
    Relay(relay::Error),
    Busy,
    Closed,
}

/// Owns the catalog, local policy, request records and exactly one MCP client.
/// The event loop must poll regularly even while no request is executing.
pub struct Session {
    relay: Relay,
    client: Client,
    active: Option<Id>,
    closed: bool,
}
impl Session {
    /// Trusted local process setup only. Initialization/discovery block during
    /// startup; per-tool execution uses start/poll so UI controls remain usable.
    pub fn connect(
        command: &mut Command,
        timeout: Duration,
        policy: Policy,
        limits: Limits,
    ) -> Result<Self, Error> {
        let mut client = Client::spawn(command, timeout).map_err(Error::Mcp)?;
        let tools = client.discover().map_err(Error::Mcp)?;
        let catalog = Catalog::new(tools).map_err(Error::Catalog)?;
        Ok(Self {
            relay: Relay::with_limits(catalog, policy, limits),
            client,
            active: None,
            closed: false,
        })
    }
    pub fn catalog(&self) -> &Catalog {
        self.relay.catalog()
    }
    pub fn get(&self, id: &Id) -> Option<&Record> {
        self.relay.get(id)
    }
    pub fn is_closed(&self) -> bool {
        self.closed
    }
    pub fn active(&self) -> Option<&Id> {
        self.active.as_ref()
    }
    pub fn retained_result_bytes(&self) -> usize {
        self.relay.retained_result_bytes()
    }
    pub fn submit(&mut self, id: Id, call: Call) -> Result<&Record, Error> {
        self.observe_idle();
        // Existing identities remain retrievable after session retirement.
        if self.closed && self.relay.get(&id).is_none() {
            return Err(Error::Closed);
        }
        self.relay.submit(id, call).map_err(Error::Relay)
    }
    /// These are local operator actions, not callable through the agent API.
    pub fn approve(&mut self, id: &Id) -> Result<(), Error> {
        self.observe_idle();
        self.relay.approve(id).map_err(Error::Relay)
    }
    pub fn reject(&mut self, id: &Id, note: Option<String>) -> Result<(), Error> {
        self.relay.reject(id, note).map_err(Error::Relay)
    }
    pub fn set_permission(&mut self, tool: Id, permission: Permission) {
        self.relay.set_permission(tool, permission);
    }
    /// Returns false when a stricter policy returned the request to Ask/Denied.
    pub fn start(&mut self, id: &Id) -> Result<bool, Error> {
        self.observe_idle();
        if self.closed {
            return Err(Error::Closed);
        }
        if self.active.is_some() {
            return Err(Error::Busy);
        }
        let Some(call) = self.relay.begin(id).map_err(Error::Relay)? else {
            return Ok(false);
        };
        match self.client.start_call(&call) {
            Ok(()) => {
                self.active = Some(id.clone());
                Ok(true)
            }
            Err(error) => {
                self.relay
                    .finish(
                        id,
                        Completion::NotDispatched {
                            reason: cause(&error),
                        },
                    )
                    .map_err(Error::Relay)?;
                if self.client.is_closed() {
                    self.retire(Failure::Disconnected);
                }
                Err(Error::Mcp(error))
            }
        }
    }
    /// Returns the ID whose final outcome was stored. Does not auto-start work.
    pub fn poll(&mut self) -> Result<Option<Id>, Error> {
        self.relay.expire();
        let Some(id) = self.active.clone() else {
            self.observe_idle();
            return Ok(None);
        };
        let Some(response) = self.client.poll_call() else {
            return Ok(None);
        };
        self.active = None;
        let (completion, retire) = match response {
            Ok(result) => (Completion::ToolResult(result), None),
            Err(mcp::Error::Remote { code }) => (Completion::ProtocolError { code }, None),
            Err(error) => {
                let reason = cause(&error);
                (Completion::Unknown { reason }, Some(reason))
            }
        };
        self.relay.finish(&id, completion).map_err(Error::Relay)?;
        if let Some(reason) = retire {
            self.retire(reason);
        }
        Ok(Some(id))
    }
    /// Queued cancellation is safely not-dispatched. In-flight cancellation
    /// closes this entire transport session and records uncertainty, not rollback.
    pub fn cancel(&mut self, id: &Id) -> Result<(), Error> {
        if self.active.as_ref() == Some(id) {
            self.retire(Failure::Cancelled);
            Ok(())
        } else {
            self.relay.cancel(id).map_err(Error::Relay)
        }
    }
    pub fn disconnect(&mut self) {
        self.retire(Failure::Disconnected);
    }
    fn observe_idle(&mut self) {
        if !self.closed
            && self.active.is_none()
            && let Err(error) = self.client.check_idle()
        {
            self.retire(cause(&error));
        }
    }
    fn retire(&mut self, reason: Failure) {
        self.relay.disconnect(reason);
        self.active = None;
        self.closed = true;
        self.client.disconnect();
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.disconnect();
    }
}
fn cause(error: &mcp::Error) -> Failure {
    match error {
        mcp::Error::Timeout => Failure::Timeout,
        mcp::Error::Io | mcp::Error::Spawn => Failure::Io,
        mcp::Error::FrameLimit => Failure::FrameLimit,
        mcp::Error::Closed => Failure::Disconnected,
        _ => Failure::Protocol,
    }
}
