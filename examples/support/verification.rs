//! Disposable verification harness. Never wired to the production relay.
#[path = "studio_readiness.rs"]
pub mod studio_readiness;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use studio_tool_relay::{catalog::Catalog, mcp::Client, model::Call};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const CLOUD_NAME: &str = "cloudflared-2026.12.0-windows-amd64.exe";
const CLOUD_SHA: &str = "d0e5ea55d46d0d28e5b55029f5a960b08751594634eb75e43652aeeb0082bcba";
const MAX_HEADER: usize = 8192;
const MAX_IMAGE: usize = 4 * 1024 * 1024;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn random_hex() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
fn prompt(text: &str) -> Result<String> {
    print!("{text}");
    io::stdout().flush()?;
    let mut line = Vec::new();
    io::stdin().lock().take(1026).read_until(b'\n', &mut line)?;
    if line.is_empty() {
        return Err("Input closed; test stopped".into());
    }
    if line.len() > 1024 {
        return Err("Input exceeds 1024 bytes".into());
    }
    Ok(String::from_utf8(line)?.trim().to_owned())
}
fn write_json(path: &Path, value: &Value) -> Result<()> {
    let mut file = OpenOptions::new().create_new(true).write(true).open(path)?;
    serde_json::to_writer_pretty(&mut file, value)?;
    file.write_all(b"\n")?;
    Ok(())
}
fn safe_console(text: &str) -> String {
    text.chars()
        .take(4096)
        .flat_map(|c| {
            if c.is_control() && c != '\n' && c != '\t' {
                c.escape_default().collect::<Vec<_>>()
            } else {
                vec![c]
            }
        })
        .collect()
}

pub fn run() -> Result<()> {
    let root = std::env::current_exe()?
        .parent()
        .ok_or("Executable directory missing")?
        .to_owned();
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let random = random_hex()?;
    let out = root.join(format!("verification-results-{stamp}-{}", &random[..8]));
    fs::create_dir(&out)?;
    println!("Studio Tool Relay - Phase 0 verification\n");
    println!("Results: {}", out.display());
    println!(
        "1  Studio read test, optional screenshot\n2  Synthetic tunnel only\n3  Both\nQ  Quit"
    );
    let choice = prompt("Choose: ")?;
    let mut report = json!({"kind":"guided_phase0_verification","studio":null,"tunnel":null});
    let outcome = (|| -> Result<()> {
        match choice.as_str() {
            "1" => report["studio"] = studio(&out)?,
            "2" => report["tunnel"] = tunnel(&root, &out)?,
            "3" => {
                // Record either failure and still offer the independent tunnel test.
                report["studio"] = match studio(&out) {
                    Ok(r) => r,
                    Err(e) => json!({"passed":false,"error":e.to_string()}),
                };
                report["tunnel"] = tunnel(&root, &out)?;
            }
            "q" | "Q" => {
                report["cancelled"] = json!(true);
            }
            _ => return Err("Unknown selection; no tests started".into()),
        }
        Ok(())
    })();
    if let Err(ref error) = outcome {
        report["error"] = json!(error.to_string());
    }
    let progress = out.join("studio-progress.json");
    if progress.exists() {
        let mut partial: Value = serde_json::from_slice(&fs::read(progress)?)?;
        if let Some(error) = report["studio"].get("error").cloned() {
            partial["error"] = error;
        }
        report["studio"] = partial;
    }
    write_json(&out.join("verification-report.json"), &report)?;
    println!("\nReview and send verification-report.json from the results folder.");
    println!("Raw Studio results and any image stay local. Do not upload the whole folder.");
    outcome
}
fn studio(out: &Path) -> Result<Value> {
    println!(
        "\nSTUDIO TEST: Open an empty Baseplate or a saved TEST COPY in Edit mode, with MCP enabled."
    );
    println!("Close unrelated Studio instances or check the target carefully below.");
    println!("This sends list_roblox_studios, get_studio_state and a shallow search_game_tree.");
    println!(
        "Studio registration can lag startup: only enumeration may repeat for up to 20 seconds."
    );
    println!("No source reads, scripts, edits, saves, publishing, playtests or input simulation.");
    if prompt("Type READ to consent, or Enter to skip: ")? != "READ" {
        return Ok(json!({"skipped":true}));
    }
    let mut command = Command::new("cmd.exe");
    command.args(["/d", "/c", "%LOCALAPPDATA%\\Roblox\\mcp.bat"]);
    let mut client = Client::spawn(&mut command, Duration::from_secs(45))
        .map_err(|e| format!("Initialize: {e:?}"))?;
    let tools = client.discover().map_err(|e| format!("Discovery: {e:?}"))?;
    let count = tools.len();
    let catalog = Catalog::new(tools).map_err(|e| format!("Catalog: {e:?}"))?;
    let mut stages = Vec::new();
    // This tool's actual schema has no studio_id. The local target label is not
    // sent upstream; every targeted call below uses the explicitly entered ID.
    let enumeration = catalog
        .prepare(Call {
            tool: "list_roblox_studios".to_owned().try_into()?,
            studio_id: "enumeration-only".to_owned(),
            arguments: serde_json::Map::new(),
        })
        .map_err(|e| format!("Enumeration validation: {e:?}"))?;
    println!("Waiting up to 20 seconds for Studio registration...");
    let found = studio_readiness::wait_for_studios(
        |deadline| {
            if Instant::now() >= deadline {
                return Err("Studio registration deadline reached".into());
            }
            client
                .start_call(&enumeration)
                .map_err(|e| format!("Enumeration start: {e:?}"))?;
            loop {
                if Instant::now() >= deadline {
                    client.disconnect();
                    return Err("Studio enumeration timed out; no targeted calls were sent".into());
                }
                if let Some(result) = client.poll_call() {
                    return result.map_err(|e| format!("Enumeration transport: {e:?}").into());
                }
                thread::sleep(Duration::from_millis(10));
            }
        },
        Duration::from_secs(20),
        Duration::from_millis(500),
    )?;
    write_json(&out.join("private-studio-list.json"), &found.response)?;
    let mut summary = content_summary("list_roblox_studios", &found.response)?;
    summary["registration_attempts"] = json!(found.attempts);
    summary["registration_wait_ms"] = json!(found.elapsed_ms);
    summary["studio_count"] = json!(found.studios.len());
    stages.push(summary);
    save_progress(out, count, &stages, false)?;
    if found.studios.is_empty() {
        println!("No Studio instances registered during the wait. No ID is needed or requested.");
        println!("No targeted tool calls were sent. The independent tunnel test can still run.");
        println!("If this persists, report Studio's version and the MCP settings indicator/error.");
        println!("Do not change token enforcement, delete settings or disable security checks.");
        let report = json!({"passed":false,"reason":"no_registered_studio","tool_count":count,
            "studio_count":0,"registration_attempts":found.attempts,"registration_wait_ms":found.elapsed_ms,"stages":stages});
        fs::write(
            out.join("studio-progress.json"),
            serde_json::to_vec_pretty(&report)?,
        )?;
        return Ok(report);
    }
    println!("\nRegistered Studios (external names; choose only your test place):");
    for (index, studio) in found.studios.iter().enumerate() {
        println!(
            "{}  {}  [id: {}]",
            index + 1,
            safe_console(&studio.name),
            safe_console(&studio.id)
        );
    }
    println!("Full result stays local in private-studio-list.json.");
    let selection = prompt("Choose a listed number, or Enter to stop Studio tests: ")?;
    let Some(target) = studio_readiness::select_studio(&found.studios, &selection)? else {
        return Ok(json!({"tool_count":count,"stages":stages,"cancelled":true}));
    };
    println!("Target: {}", safe_console(&target));
    if prompt("Type TEST to confirm this is the intended test place: ")? != "TEST" {
        return Ok(json!({"tool_count":count,"stages":stages,"cancelled":true}));
    }
    for (name, arguments) in [
        ("get_studio_state", json!({})),
        (
            "search_game_tree",
            json!({"datamodel_type":"Edit","path":"Workspace","max_depth":1,"head_limit":20}),
        ),
    ] {
        let value = invoke(&mut client, &catalog, name, &target, arguments, None)?;
        write_json(&out.join(format!("private-{name}.json")), &value)?;
        stages.push(content_summary(name, &value)?);
        save_progress(out, count, &stages, false)?;
        println!("{name}: result shape verified");
    }
    println!("\nOPTIONAL SCREENSHOT: captures Studio's current edit-time view.");
    println!("No camera position is supplied. It may contain private visual information.");
    println!("The image stays local; the shared report includes only types, sizes and hashes.");
    let capture = prompt("Type CAPTURE to consent, or Enter to skip: ")? == "CAPTURE";
    if capture {
        let value = invoke(
            &mut client,
            &catalog,
            "screen_capture",
            &target,
            json!({"capture_id":"StudioToolRelayVerification"}),
            Some(8 * 1024 * 1024),
        )?;
        write_json(&out.join("private-screen-capture.json"), &value)?;
        let mut summary = content_summary("screen_capture", &value)?;
        let mut images = Vec::new();
        for (i, block) in value["content"]
            .as_array()
            .ok_or("Missing content")?
            .iter()
            .enumerate()
        {
            if block.get("type").and_then(Value::as_str) == Some("image") {
                let (bytes, extension) = decode_image(block)?;
                let name = format!("private-screen-capture-{i}.{extension}");
                fs::write(out.join(&name), &bytes)?;
                images.push(json!({"bytes":bytes.len(),"sha256":hex(&Sha256::digest(&bytes)),"format":extension}));
            }
        }
        if images.is_empty() {
            return Err(
                "Screenshot returned no inline image; inspect private-screen-capture.json locally"
                    .into(),
            );
        }
        summary["images"] = json!(images);
        stages.push(summary);
        println!(
            "Screenshot: base64 and file signatures verified; inspect the private image locally."
        );
    }
    let report = json!({"passed":true,"protocol":"2025-11-25","tool_count":count,"stages":stages,"screenshot_consented":capture});
    fs::write(
        out.join("studio-progress.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    write_json(&out.join("studio-summary.json"), &report)?;
    Ok(report)
}
fn save_progress(out: &Path, count: usize, stages: &[Value], passed: bool) -> Result<()> {
    fs::write(
        out.join("studio-progress.json"),
        serde_json::to_vec_pretty(&json!({
            "passed":passed,"tool_count":count,"stages":stages,"incomplete":!passed
        }))?,
    )?;
    Ok(())
}

fn invoke(
    client: &mut Client,
    catalog: &Catalog,
    name: &str,
    target: &str,
    arguments: Value,
    limit: Option<usize>,
) -> Result<Value> {
    let call = Call {
        tool: name.to_owned().try_into()?,
        studio_id: target.to_owned(),
        arguments: arguments
            .as_object()
            .ok_or("Arguments must be object")?
            .clone(),
    };
    let prepared = catalog
        .prepare(call)
        .map_err(|e| format!("{name}: validation: {e:?}"))?;
    println!("Running {name}...");
    let result = match limit {
        Some(n) => client.call_with_response_limit(&prepared, n),
        None => client.call(&prepared),
    };
    result.map_err(|e| format!("{name}: transport: {e:?}").into())
}
pub fn content_summary(name: &str, value: &Value) -> Result<Value> {
    if value.get("isError").is_some_and(|v| v != &json!(false)) {
        return Err(
            format!("{name}: upstream tool error; inspect its local private result").into(),
        );
    }
    let blocks = value
        .get("content")
        .and_then(Value::as_array)
        .ok_or("content must be an array")?;
    if blocks.is_empty() {
        return Err(format!("{name}: empty content; not a passing content check").into());
    }
    let mut types = Vec::new();
    for block in blocks {
        let kind = block
            .get("type")
            .and_then(Value::as_str)
            .ok_or("Missing content type")?;
        match kind {
            "text" if block.get("text").is_some_and(Value::is_string) => {}
            "image"
                if block.get("data").is_some_and(Value::is_string)
                    && block.get("mimeType").is_some_and(Value::is_string) => {}
            _ => return Err("Unsupported or malformed content block for this test profile".into()),
        }
        types.push(kind.to_owned());
    }
    Ok(
        json!({"tool":name,"content_types":types,"is_error":false,"result_json_bytes":serde_json::to_vec(value)?.len()}),
    )
}
pub fn decode_image(block: &Value) -> Result<(Vec<u8>, &'static str)> {
    let data = block
        .get("data")
        .and_then(Value::as_str)
        .ok_or("Image data missing")?;
    if data.len() > MAX_IMAGE.div_ceil(3) * 4 {
        return Err("Image exceeds 4 MiB decoded budget".into());
    }
    let bytes = STANDARD.decode(data)?;
    if bytes.len() > MAX_IMAGE {
        return Err("Image exceeds 4 MiB decoded budget".into());
    }
    let extension = match block.get("mimeType").and_then(Value::as_str) {
        Some("image/png") if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => "png",
        Some("image/jpeg") if bytes.starts_with(&[0xff, 0xd8, 0xff]) => "jpg",
        _ => return Err("Unsupported image MIME or file signature".into()),
    };
    Ok((bytes, extension))
}

// Authentication before route/method handling. No file, proxy, shell or Studio
// handler exists here. No request bodies or agent-selected URLs are forwarded.
pub fn classify(request: &[u8], token: &str) -> u16 {
    let Ok(text) = std::str::from_utf8(request) else {
        return 400;
    };
    if request.len() > MAX_HEADER || !text.ends_with("\r\n\r\n") {
        return 400;
    }
    let mut lines = text.split("\r\n");
    let first = lines.next().unwrap_or_default();
    let mut auth = None;
    for line in lines.filter(|l| !l.is_empty()) {
        let Some((name, value)) = line.split_once(':') else {
            return 400;
        };
        if name.eq_ignore_ascii_case("authorization") {
            if auth.is_some() {
                return 401;
            }
            auth = Some(value.trim());
        }
    }
    let expected = format!("Bearer {token}");
    let supplied = auth.unwrap_or_default().as_bytes();
    if supplied.len() != expected.len() {
        return 401;
    }
    let mut difference = 0u8;
    for (a, b) in supplied.iter().zip(expected.as_bytes()) {
        difference |= a ^ b;
    }
    if difference != 0 {
        return 401;
    }
    match first {
        "GET /probe HTTP/1.1" | "GET /probe HTTP/1.0" => 200,
        _ => 404,
    }
}

pub struct ProbeServer {
    pub address: SocketAddr,
    stop: Arc<AtomicBool>,
    accepted: Arc<AtomicUsize>,
    rejected: Arc<AtomicUsize>,
    worker: Option<thread::JoinHandle<()>>,
}
impl ProbeServer {
    pub fn start(token: String, nonce: String, duration: Duration) -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let accepted = Arc::new(AtomicUsize::new(0));
        let rejected = Arc::new(AtomicUsize::new(0));
        let flag = stop.clone();
        let yes = accepted.clone();
        let no = rejected.clone();
        let worker = thread::spawn(move || {
            let end = Instant::now() + duration;
            let body =
                json!({"probe":"studio-tool-relay-synthetic-only","nonce":nonce}).to_string();
            while !flag.load(Ordering::SeqCst) && Instant::now() < end {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
                        let until = Instant::now() + Duration::from_secs(2);
                        let mut request = Vec::new();
                        let mut chunk = [0u8; 1024];
                        while request.len() <= MAX_HEADER
                            && Instant::now() < until
                            && !request.ends_with(b"\r\n\r\n")
                        {
                            match stream.read(&mut chunk) {
                                Ok(0) | Err(_) => break,
                                Ok(n) => request.extend_from_slice(&chunk[..n]),
                            }
                        }
                        if Instant::now() >= end || flag.load(Ordering::SeqCst) {
                            break;
                        }
                        let status = classify(&request, &token);
                        if status == 200 {
                            yes.fetch_add(1, Ordering::SeqCst);
                        } else {
                            no.fetch_add(1, Ordering::SeqCst);
                        }
                        let payload = if status == 200 {
                            body.as_str()
                        } else {
                            "{\"error\":\"rejected\"}"
                        };
                        let reason = match status {
                            200 => "OK",
                            401 => "Unauthorized",
                            404 => "Not Found",
                            _ => "Bad Request",
                        };
                        let _ = write!(
                            stream,
                            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{payload}",
                            payload.len()
                        );
                    }
                    Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10))
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            address,
            stop,
            accepted,
            rejected,
            worker: Some(worker),
        })
    }
    pub fn counts(&self) -> (usize, usize) {
        (
            self.accepted.load(Ordering::SeqCst),
            self.rejected.load(Ordering::SeqCst),
        )
    }
}
impl Drop for ProbeServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
pub fn local_check(address: SocketAddr, token: Option<&str>) -> Result<u16> {
    let mut socket = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
    socket.set_read_timeout(Some(Duration::from_secs(3)))?;
    let auth = token
        .map(|s| format!("Authorization: Bearer {s}\r\n"))
        .unwrap_or_default();
    write!(
        socket,
        "GET /probe HTTP/1.1\r\nHost: localhost\r\n{auth}Connection: close\r\n\r\n"
    )?;
    let mut bytes = Vec::new();
    socket.take(2048).read_to_end(&mut bytes)?;
    let text = String::from_utf8(bytes)?;
    Ok(text
        .split_whitespace()
        .nth(1)
        .ok_or("Missing status")?
        .parse()?)
}
pub fn tunnel_url(line: &str) -> Option<String> {
    let prefix = "https://";
    let suffix = ".trycloudflare.com";
    let start = line.find(prefix)?;
    let rest = &line[start + prefix.len()..];
    let end = rest.find(suffix)?;
    let host = &rest[..end];
    let following = rest[end + suffix.len()..].chars().next();
    if following.is_some_and(|c| !c.is_whitespace() && !matches!(c, '|' | '\"' | '\'')) {
        return None;
    }
    if host.is_empty()
        || host.len() > 100
        || host.starts_with('-')
        || host.ends_with('-')
        || !host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return None;
    }
    Some(format!("{prefix}{host}{suffix}"))
}
struct OwnedProcess(Child);
impl Drop for OwnedProcess {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
struct ConnectionFile(PathBuf);
impl Drop for ConnectionFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn verify_cloud(path: &Path) -> Result<()> {
    let mut file = File::open(path)?;
    if file.metadata()?.len() > 100 * 1024 * 1024 {
        return Err("cloudflared exceeds binary size limit".into());
    }
    let mut hash = Sha256::new();
    let mut buf = [0u8; 32768];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    if hex(&hash.finalize()) != CLOUD_SHA {
        return Err(
            "cloudflared checksum mismatch; not executed. Delete it and retry the download".into(),
        );
    }
    Ok(())
}
fn tunnel(root: &Path, out: &Path) -> Result<Value> {
    println!("\nSYNTHETIC TUNNEL: exposes only a random test marker. No Studio endpoint exists.");
    println!(
        "It uses a fresh bearer token, binds the origin to 127.0.0.1 and expires in 15 minutes."
    );
    println!("You will explicitly share a temporary connection file with Arena for remote checks.");
    if prompt("Type TUNNEL to consent, or Enter to skip: ")? != "TUNNEL" {
        return Ok(json!({"skipped":true}));
    }
    let cloud = root.join(CLOUD_NAME);
    if !cloud.exists() {
        println!("cloudflared 2026.12.0 (Windows x64) is required, as a separate executable.");
        println!("Download from the official Cloudflare release and verify its pinned SHA-256?");
        println!(
            "Uses the bundled PowerShell downloader with process-only ExecutionPolicy Bypass; no system policy or Defender changes."
        );
        if prompt("Type DOWNLOAD to consent, or Enter to skip: ")? != "DOWNLOAD" {
            return Ok(json!({"skipped":true,"reason":"download_not_approved"}));
        }
        // Fixed local script and fixed publisher URL; no agent-supplied shell text.
        let status = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(root.join("download-cloudflared.ps1"))
            .status()?;
        if !status.success() {
            return Err("cloudflared download failed; see verification-errors.txt".into());
        }
    }
    verify_cloud(&cloud)?;
    let token = random_hex()?;
    let nonce = random_hex()?;
    let duration = Duration::from_secs(15 * 60);
    let started = Instant::now();
    let expiry = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() + duration.as_secs();
    let server = ProbeServer::start(token.clone(), nonce.clone(), duration)?;
    let checks = [
        local_check(server.address, None)?,
        local_check(server.address, Some("invalid"))?,
        local_check(server.address, Some(&token))?,
    ];
    if checks != [401, 401, 200] {
        return Err("Local authentication self-check failed; tunnel not started".into());
    }
    let config = out.join("private-cloudflared-config.yaml");
    fs::write(&config, b"{}\n")?;
    let mut process = OwnedProcess(
        Command::new(&cloud)
            .args(["tunnel", "--config"])
            .arg(&config)
            .args([
                "--no-autoupdate",
                "--protocol",
                "http2",
                "--edge-ip-version",
                "4",
                "--metrics",
                "127.0.0.1:0",
                "--url",
            ])
            .arg(format!("http://{}", server.address))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?,
    );
    let (tx, rx) = mpsc::sync_channel(1);
    // Always drain both streams; retain only the first valid random hostname.
    for pipe in [
        process
            .0
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
        process
            .0
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let tx = tx.clone();
        thread::spawn(move || {
            let mut reader = BufReader::new(pipe);
            let mut buffer = Vec::new();
            loop {
                buffer.clear();
                match reader.by_ref().take(8192).read_until(b'\n', &mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if let Some(url) = tunnel_url(&String::from_utf8_lossy(&buffer)) {
                            let _ = tx.try_send(url);
                        }
                    }
                }
            }
        });
    }
    drop(tx);
    println!("Starting temporary tunnel (up to 90 seconds)...");
    let url = rx
        .recv_timeout(Duration::from_secs(90))
        .map_err(|_| "No tunnel hostname received; check network/firewall or retry later")?;
    if process.0.try_wait()?.is_some() {
        return Err("cloudflared exited during startup".into());
    }
    let connection = ConnectionFile(out.join("arena-connection.json"));
    write_json(
        &connection.0,
        &json!({"kind":"synthetic_only_tunnel_connection","url":format!("{url}/probe"),"bearer_token":token,
        "expires_unix_seconds":expiry,"studio_access":false,"expected_response":{"probe":"studio-tool-relay-synthetic-only","nonce":nonce}}),
    )?;
    println!("\nTunnel hostname created; external reachability is NOT yet proven.");
    println!("Upload ONLY arena-connection.json from:\n{}", out.display());
    println!("The token grants access only to the disposable synthetic endpoint.");
    println!("Leave this window OPEN while Arena tests it. Press Enter afterwards to stop.");
    println!(
        "The connection file is removed on normal stop; the worker and descendants are job-owned."
    );
    let (stop_tx, stop_rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let _ = prompt("");
        let _ = stop_tx.send(());
    });
    let until = started + duration;
    let reason = loop {
        if Instant::now() >= until {
            break "expired";
        }
        if process.0.try_wait()?.is_some() {
            break "cloudflared_exited";
        }
        if stop_rx.recv_timeout(Duration::from_millis(200)).is_ok() {
            break "user_stopped";
        }
    };
    drop(connection);
    drop(process);
    let (accepted, rejected) = server.counts();
    drop(server);
    println!("Tunnel stopped. Ask Arena to confirm the old endpoint is no longer usable.");
    Ok(
        json!({"studio_access":false,"local_auth_statuses":checks,"hostname_created":true,"stop_reason":reason,
        "accepted_requests_including_local_check":accepted,"rejected_requests_including_local_checks":rejected,
        "external_roundtrip":"must_be_verified_independently_by_Arena","token_and_url_omitted":true}),
    )
}
