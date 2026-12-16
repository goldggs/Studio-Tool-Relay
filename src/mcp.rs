//! Bounded stdio MCP client with continuous idle-event observation.
use crate::{catalog::Tool, model::Call};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

pub const PROTOCOL_VERSION: &str = "2025-11-25";
const MAX_FRAME: usize = 64 * 1024;
// A tools/list response aggregates many schemas, unlike an individual call.
const MAX_DISCOVERY_FRAME: usize = 2 * 1024 * 1024;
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
    CatalogChanged,
    Remote { code: i64 },
    Closed,
    CatalogLimit,
}
struct Work {
    frame: Vec<u8>,
    acknowledge: bool,
}
enum Event {
    Frame(Value),
    Written,
    Failed(Error),
}
type Fault = Arc<Mutex<Option<Error>>>;

pub struct Client {
    child: Child,
    tx: Option<SyncSender<Work>>,
    rx: Receiver<Event>,
    fault: Fault,
    receive_limit: Arc<AtomicUsize>,
    deadline: Duration,
    next_id: u64,
    pending_call: Option<(u64, Instant)>,
}
impl Client {
    /// Trusted local command only. Startup does not execute any Studio tool.
    pub fn spawn(command: &mut Command, deadline: Duration) -> Result<Self, Error> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Error::Spawn)?;
        let Some((mut input, output)) = child.stdin.take().zip(child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Spawn);
        };
        let (tx, work_rx) = mpsc::sync_channel::<Work>(1);
        let (events, rx) = mpsc::sync_channel(16);
        let fault: Fault = Arc::new(Mutex::new(None));
        let receive_limit = Arc::new(AtomicUsize::new(MAX_FRAME));
        let read_limit = receive_limit.clone();
        let read_events = events.clone();
        let read_fault = fault.clone();
        let reader = thread::Builder::new()
            .name("mcp-read".into())
            .spawn(move || {
                let mut output = BufReader::new(output);
                loop {
                    match read_frame(&mut output, &read_limit) {
                        Ok(frame) => {
                            if frame.get("method").and_then(Value::as_str)
                                == Some("notifications/tools/list_changed")
                            {
                                signal_failure(&read_fault, &read_events, Error::CatalogChanged);
                                break;
                            }
                            if read_events.try_send(Event::Frame(frame)).is_err() {
                                signal_failure(&read_fault, &read_events, Error::Protocol);
                                break;
                            }
                        }
                        Err(error) => {
                            signal_failure(&read_fault, &read_events, error);
                            break;
                        }
                    }
                }
            });
        let write_fault = fault.clone();
        let writer = thread::Builder::new()
            .name("mcp-write".into())
            .spawn(move || {
                while let Ok(work) = work_rx.recv() {
                    if input
                        .write_all(&work.frame)
                        .and_then(|_| input.flush())
                        .is_err()
                    {
                        signal_failure(&write_fault, &events, Error::Io);
                        break;
                    }
                    if work.acknowledge && events.try_send(Event::Written).is_err() {
                        signal_failure(&write_fault, &events, Error::Protocol);
                        break;
                    }
                }
            });
        if reader.is_err() || writer.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Spawn);
        }
        let mut client = Self {
            child,
            tx: Some(tx),
            rx,
            fault,
            receive_limit,
            deadline,
            next_id: 1,
            pending_call: None,
        };
        let initialized=client.request("initialize",json!({"protocolVersion":PROTOCOL_VERSION,"capabilities":{},"clientInfo":{"name":"studio-tool-relay","version":env!("CARGO_PKG_VERSION")}}))?;
        if initialized.get("protocolVersion").and_then(Value::as_str) != Some(PROTOCOL_VERSION)
            || !initialized
                .pointer("/capabilities/tools")
                .is_some_and(Value::is_object)
        {
            return Err(Error::Protocol);
        }
        client.exchange(
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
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
    fn fault(&self) -> Option<Error> {
        self.fault
            .lock()
            .map(|f| f.clone())
            .unwrap_or(Some(Error::Protocol))
    }
    /// Drain idle notices and reject a stale catalog, stray response, EOF or flood.
    /// Call immediately before dispatch as well as on each idle event-loop tick.
    pub fn check_idle(&mut self) -> Result<(), Error> {
        if self.pending_call.is_some() {
            return Err(Error::Busy);
        }
        if self.is_closed() {
            return Err(Error::Closed);
        }
        let check = (|| {
            if let Some(error) = self.fault() {
                return Err(error);
            }
            for _ in 0..MAX_NOTIFICATIONS {
                match self.rx.try_recv() {
                    Ok(Event::Frame(frame)) if is_notification(&frame) => {}
                    Ok(Event::Failed(error)) => return Err(error),
                    Ok(_) => return Err(Error::Protocol),
                    Err(mpsc::TryRecvError::Empty) => return Ok(()),
                    Err(_) => return Err(Error::Closed),
                }
            }
            Err(Error::Protocol)
        })();
        if check.is_err() {
            self.close();
        }
        check
    }
    fn enqueue(&mut self, frame: Value, id: Option<u64>) -> Result<(), Error> {
        let mut frame = serde_json::to_vec(&frame).map_err(|_| Error::Protocol)?;
        if frame.len() >= MAX_FRAME {
            return Err(Error::FrameLimit);
        }
        frame.push(b'\n');
        if self
            .tx
            .as_ref()
            .ok_or(Error::Closed)?
            .try_send(Work {
                frame,
                acknowledge: id.is_none(),
            })
            .is_err()
        {
            self.close();
            return Err(Error::Closed);
        }
        Ok(())
    }
    fn next_id(&mut self) -> Result<u64, Error> {
        let id = self.next_id;
        let Some(next) = id.checked_add(1) else {
            self.close();
            return Err(Error::Closed);
        };
        self.next_id = next;
        Ok(id)
    }
    fn exchange(&mut self, frame: Value, id: Option<u64>) -> Result<Value, Error> {
        self.check_idle()?;
        self.enqueue(frame, id)?;
        let result = self.wait_response(id);
        self.check_transport(result)
    }
    fn wait_response(&mut self, id: Option<u64>) -> Result<Value, Error> {
        let start = Instant::now();
        for _ in 0..=MAX_NOTIFICATIONS {
            let remaining = self.deadline.saturating_sub(start.elapsed());
            let event = self.rx.recv_timeout(remaining).map_err(|e| match e {
                mpsc::RecvTimeoutError::Timeout => Error::Timeout,
                _ => Error::Closed,
            })?;
            if let Some(response) = response(event, id) {
                return response;
            }
        }
        Err(Error::Protocol)
    }
    fn check_transport(&mut self, result: Result<Value, Error>) -> Result<Value, Error> {
        if result
            .as_ref()
            .is_err_and(|error| !matches!(error, Error::Remote { .. }))
        {
            self.close();
        }
        result
    }
    fn finish_call(&mut self, result: Result<Value, Error>) -> Result<Value, Error> {
        self.pending_call = None;
        let result = result.and_then(|result| {
            if !result.get("content").is_some_and(Value::is_array)
                || result.get("isError").is_some_and(|v| !v.is_boolean())
            {
                return Err(Error::Protocol);
            }
            Ok(result)
        });
        self.check_transport(result)
    }
    fn request(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        let id = self.next_id()?;
        // Set before enqueue. The reader may already be blocked on fill_buf, so
        // it loads the current bound after each read, not when waiting begins.
        let limit = if method == "tools/list" {
            MAX_DISCOVERY_FRAME
        } else {
            MAX_FRAME
        };
        self.receive_limit.store(limit, Ordering::SeqCst);
        let result = self.exchange(
            json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}),
            Some(id),
        );
        self.receive_limit.store(MAX_FRAME, Ordering::SeqCst);
        result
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
    /// Only a prepared payload from the local execution owner may reach here.
    /// An enqueue error means no new work was accepted for this call.
    pub fn start_call(&mut self, call: &Call) -> Result<(), Error> {
        self.check_idle()?;
        let id = self.next_id()?;
        let started = Instant::now();
        self.enqueue(json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":call.tool,"arguments":call.arguments}}),Some(id))?;
        self.pending_call = Some((id, started));
        Ok(())
    }
    pub fn poll_call(&mut self) -> Option<Result<Value, Error>> {
        let (id, started) = self.pending_call?;
        for _ in 0..=MAX_NOTIFICATIONS {
            match self.rx.try_recv() {
                Ok(event) => {
                    if let Some(result) = response(event, Some(id)) {
                        return Some(self.finish_call(result));
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Some(self.finish_call(Err(Error::Closed)));
                }
                Err(mpsc::TryRecvError::Empty) => {
                    if let Some(error) = self.fault() {
                        return Some(self.finish_call(Err(error)));
                    }
                    if started.elapsed() >= self.deadline {
                        return Some(self.finish_call(Err(Error::Timeout)));
                    }
                    return None;
                }
            }
        }
        Some(self.finish_call(Err(Error::Protocol)))
    }
    /// Trusted local verification only. Temporarily receive a bounded larger
    /// result (for example a screenshot). Ordinary execution stays at 64 KiB.
    /// This is not a caller-supplied HTTP option or large-media runtime support.
    pub fn call_with_response_limit(&mut self, call: &Call, limit: usize) -> Result<Value, Error> {
        self.check_idle()?;
        if !(MAX_FRAME..=8 * 1024 * 1024).contains(&limit) {
            return Err(Error::FrameLimit);
        }
        self.receive_limit.store(limit, Ordering::SeqCst);
        let result = self.call(call);
        self.receive_limit.store(MAX_FRAME, Ordering::SeqCst);
        result
    }
    /// Blocking convenience used by controlled tests, not the interactive UI.
    pub fn call(&mut self, call: &Call) -> Result<Value, Error> {
        self.start_call(call)?;
        let id = self.pending_call.map(|(id, _)| id).ok_or(Error::Closed)?;
        let result = self.wait_response(Some(id));
        self.finish_call(result)
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        self.close();
    }
}
fn signal_failure(fault: &Fault, events: &SyncSender<Event>, error: Error) {
    if let Ok(mut first) = fault.lock()
        && first.is_none()
    {
        *first = Some(error.clone());
    }
    let _ = events.try_send(Event::Failed(error));
}
fn is_notification(frame: &Value) -> bool {
    frame.get("id").is_none()
        && frame
            .get("method")
            .and_then(Value::as_str)
            .is_some_and(|s| s.starts_with("notifications/"))
        && frame.get("result").is_none()
        && frame.get("error").is_none()
}
fn response(event: Event, id: Option<u64>) -> Option<Result<Value, Error>> {
    match event {
        Event::Failed(error) => Some(Err(error)),
        Event::Written => Some(if id.is_none() {
            Ok(Value::Null)
        } else {
            Err(Error::Protocol)
        }),
        Event::Frame(frame) if is_notification(&frame) => None,
        Event::Frame(frame) => Some((|| {
            if frame.get("id").and_then(Value::as_u64) != id
                || id.is_none()
                || frame.get("method").is_some()
            {
                return Err(Error::Protocol);
            }
            match (frame.get("result"), frame.get("error")) {
                (Some(result), None) => Ok(result.clone()),
                (None, Some(error)) if error.get("message").is_some_and(Value::is_string) => {
                    Err(Error::Remote {
                        code: error
                            .get("code")
                            .and_then(Value::as_i64)
                            .ok_or(Error::Protocol)?,
                    })
                }
                _ => Err(Error::Protocol),
            }
        })()),
    }
}
fn read_frame(output: &mut impl BufRead, limit: &AtomicUsize) -> Result<Value, Error> {
    let mut line = Vec::new();
    loop {
        let chunk = output.fill_buf().map_err(|_| Error::Io)?;
        if chunk.is_empty() {
            return Err(if line.is_empty() {
                Error::Closed
            } else {
                Error::Protocol
            });
        }
        let end = chunk.iter().position(|b| *b == b'\n').map(|i| i + 1);
        let used = end.unwrap_or(chunk.len());
        if line.len().saturating_add(used) > limit.load(Ordering::SeqCst) {
            return Err(Error::FrameLimit);
        }
        line.extend_from_slice(&chunk[..used]);
        output.consume(used);
        if end.is_some() {
            break;
        }
    }
    let frame: Value = serde_json::from_slice(&line).map_err(|_| Error::Protocol)?;
    if frame.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(Error::Protocol);
    }
    Ok(frame)
}
