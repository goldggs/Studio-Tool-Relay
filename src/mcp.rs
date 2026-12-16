//! Bounded newline-delimited stdio client for a controlled child process.
//! No shell construction, network transport, retries or automatic tool selection.
use crate::{catalog::Tool, model::Call};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant},
};

pub const PROTOCOL_VERSION: &str = "2025-11-25";
const MAX_FRAME: usize = 64 * 1024;
const MAX_NOTIFICATIONS: usize = 16;
const MAX_PAGES: usize = 16;
const MAX_TOOLS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Spawn,
    Busy,
    Io,
    Timeout,
    FrameLimit,
    Protocol,
    Remote { code: i64 },
    Closed,
    CatalogLimit,
}
struct Work {
    frame: Vec<u8>,
    id: Option<u64>,
}

pub struct Client {
    child: Child,
    tx: Option<SyncSender<Work>>,
    rx: Receiver<Result<Value, Error>>,
    deadline: Duration,
    next_id: u64,
    pending_call: Option<Instant>,
}
impl Client {
    /// `Command` must be constructed by trusted local setup, never agent input.
    /// Timeout or protocol corruption kills the session; a write may have happened.
    pub fn spawn(command: &mut Command, deadline: Duration) -> Result<Self, Error> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Error::Spawn)?;
        let pipes = child.stdin.take().zip(child.stdout.take());
        let Some((mut input, output)) = pipes else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Spawn);
        };
        let (tx, work_rx) = mpsc::sync_channel::<Work>(1);
        let (result_tx, rx) = mpsc::sync_channel(1);
        // Writes run on the I/O worker too: a child not reading stdin must not
        // block the caller past its receive deadline.
        let worker = thread::Builder::new()
            .name("mcp-stdio".into())
            .spawn(move || {
                let mut output = BufReader::new(output);
                while let Ok(work) = work_rx.recv() {
                    let result = (|| {
                        input.write_all(&work.frame).map_err(|_| Error::Io)?;
                        input.flush().map_err(|_| Error::Io)?;
                        match work.id {
                            Some(id) => read_response(&mut output, id),
                            None => Ok(Value::Null),
                        }
                    })();
                    if result_tx.send(result).is_err() {
                        break;
                    }
                }
            });
        if worker.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Spawn);
        }
        let mut client = Self {
            child,
            tx: Some(tx),
            rx,
            deadline,
            next_id: 1,
            pending_call: None,
        };
        let initialized = client.request(
            "initialize",
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "studio-tool-relay", "version": env!("CARGO_PKG_VERSION")}
            }),
        )?;
        if initialized.get("protocolVersion").and_then(Value::as_str) != Some(PROTOCOL_VERSION)
            || !initialized
                .pointer("/capabilities/tools")
                .is_some_and(Value::is_object)
        {
            return Err(Error::Protocol);
        }
        client.exchange(
            json!({"jsonrpc":"2.0", "method":"notifications/initialized"}),
            None,
        )?;
        Ok(client)
    }
    fn close(&mut self) {
        self.pending_call = None;
        self.tx.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
    pub fn is_closed(&self) -> bool {
        self.tx.is_none()
    }
    pub fn disconnect(&mut self) {
        self.close();
    }
    fn enqueue(&mut self, frame: Value, id: Option<u64>) -> Result<(), Error> {
        let mut frame = serde_json::to_vec(&frame).map_err(|_| Error::Protocol)?;
        if frame.len() >= MAX_FRAME {
            return Err(Error::FrameLimit);
        }
        frame.push(b'\n');
        let sent = self
            .tx
            .as_ref()
            .ok_or(Error::Closed)?
            .try_send(Work { frame, id });
        if sent.is_err() {
            self.close();
            return Err(Error::Closed);
        }
        Ok(())
    }
    fn exchange(&mut self, frame: Value, id: Option<u64>) -> Result<Value, Error> {
        if self.pending_call.is_some() {
            return Err(Error::Busy);
        }
        self.enqueue(frame, id)?;
        let response = match self.rx.recv_timeout(self.deadline) {
            Ok(value) => value,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(Error::Timeout),
            Err(_) => Err(Error::Closed),
        };
        self.check_transport(response)
    }
    fn check_transport(&mut self, response: Result<Value, Error>) -> Result<Value, Error> {
        if response
            .as_ref()
            .is_err_and(|error| !matches!(error, Error::Remote { .. }))
        {
            self.close();
        }
        response
    }
    fn finish_call(&mut self, response: Result<Value, Error>) -> Result<Value, Error> {
        self.pending_call = None;
        let response = response.and_then(|result| {
            if !result.get("content").is_some_and(Value::is_array)
                || result
                    .get("isError")
                    .is_some_and(|value| !value.is_boolean())
            {
                return Err(Error::Protocol);
            }
            Ok(result)
        });
        self.check_transport(response)
    }
    fn request(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        let id = self.next_id;
        self.next_id = self.next_id.checked_add(1).ok_or(Error::Closed)?;
        self.exchange(
            json!({"jsonrpc":"2.0", "id":id, "method":method, "params":params}),
            Some(id),
        )
    }
    pub fn discover(&mut self) -> Result<Vec<Tool>, Error> {
        let mut tools = Vec::new();
        let mut cursors = BTreeSet::new();
        let mut params = json!({});
        for _ in 0..MAX_PAGES {
            let page = self.request("tools/list", params)?;
            let items: Vec<Tool> =
                serde_json::from_value(page.get("tools").cloned().ok_or(Error::Protocol)?)
                    .map_err(|_| Error::Protocol)?;
            tools.extend(items);
            if tools.len() > MAX_TOOLS {
                return Err(Error::CatalogLimit);
            }
            match page.get("nextCursor") {
                None => return Ok(tools),
                Some(Value::String(cursor))
                    if !cursor.is_empty()
                        && cursor.len() <= 512
                        && cursors.insert(cursor.clone()) =>
                {
                    params = json!({"cursor":cursor});
                }
                _ => return Err(Error::Protocol),
            }
        }
        Err(Error::CatalogLimit)
    }
    /// Enqueue once without blocking on child I/O. Any error returned here means
    /// this call was not enqueued. Only use a payload from Relay::begin.
    pub fn start_call(&mut self, call: &Call) -> Result<(), Error> {
        if self.pending_call.is_some() {
            return Err(Error::Busy);
        }
        let id = self.next_id;
        self.next_id = self.next_id.checked_add(1).ok_or(Error::Closed)?;
        let started = Instant::now();
        self.enqueue(
            json!({"jsonrpc":"2.0", "id":id, "method":"tools/call",
            "params":{"name":call.tool, "arguments":call.arguments}}),
            Some(id),
        )?;
        self.pending_call = Some(started);
        Ok(())
    }
    /// None means no completed response yet (or no active call). The local
    /// execution owner polls this regularly; no implicit retries occur.
    pub fn poll_call(&mut self) -> Option<Result<Value, Error>> {
        let started = self.pending_call?;
        let response = match self.rx.try_recv() {
            Ok(response) => response,
            Err(mpsc::TryRecvError::Disconnected) => Err(Error::Closed),
            Err(mpsc::TryRecvError::Empty) if started.elapsed() >= self.deadline => {
                Err(Error::Timeout)
            }
            Err(mpsc::TryRecvError::Empty) => return None,
        };
        Some(self.finish_call(response))
    }
    /// Blocking convenience for controlled tests. Runtime UI uses start/poll.
    pub fn call(&mut self, call: &Call) -> Result<Value, Error> {
        self.start_call(call)?;
        let response = match self.rx.recv_timeout(self.deadline) {
            Ok(response) => response,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(Error::Timeout),
            Err(_) => Err(Error::Closed),
        };
        self.finish_call(response)
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        self.close();
    }
}
fn read_response(output: &mut impl BufRead, id: u64) -> Result<Value, Error> {
    for _ in 0..=MAX_NOTIFICATIONS {
        let mut line = Vec::new();
        let read = (&mut *output)
            .take((MAX_FRAME + 1) as u64)
            .read_until(b'\n', &mut line)
            .map_err(|_| Error::Io)?;
        if read == 0 {
            return Err(Error::Closed);
        }
        if read > MAX_FRAME {
            return Err(Error::FrameLimit);
        }
        if line.last() != Some(&b'\n') {
            return Err(Error::Protocol);
        }
        let frame: Value = serde_json::from_slice(&line).map_err(|_| Error::Protocol)?;
        if frame.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Err(Error::Protocol);
        }
        if frame.get("id").is_none()
            && frame
                .get("method")
                .and_then(Value::as_str)
                .is_some_and(|method| method.starts_with("notifications/"))
        {
            continue;
        }
        if frame.get("id").and_then(Value::as_u64) != Some(id) || frame.get("method").is_some() {
            return Err(Error::Protocol);
        }
        match (frame.get("result"), frame.get("error")) {
            (Some(result), None) => return Ok(result.clone()),
            (None, Some(error)) => {
                let code = error
                    .get("code")
                    .and_then(Value::as_i64)
                    .ok_or(Error::Protocol)?;
                if !error.get("message").is_some_and(Value::is_string) {
                    return Err(Error::Protocol);
                }
                return Err(Error::Remote { code });
            }
            _ => return Err(Error::Protocol),
        }
    }
    Err(Error::Protocol)
}
