//! aria2 compatibility (SPECIFICATION.md Part I §23): with S33 on, the app answers aria2's JSON-RPC at
//! `http://localhost:PORT/jsonrpc`, by HTTP POST and by WebSocket at the same path, so browser add-ons and tools made
//! for aria2 can send their downloads here. It listens on 127.0.0.1 and ::1 only, never the network, and every call
//! must carry `token:SECRET` first, as aria2's `--rpc-secret` asks. The token is never logged or put in an answer.
//!
//! What a call adds goes through the same steps as the browser extension's `add` (control.rs): the folder, a name that
//! never replaces a file, the page's sign-in for the session, the headers sent as given.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::cell::Cell;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::manager::{Manager, NewDownload, Plan, Row, Status};

/// aria2's own port (S34's default).
pub const DEFAULT_PORT: u16 = 6800;
/// The ports S34 takes: none of the system's own.
pub const PORTS: RangeInclusive<u16> = 1024..=65535;
/// The path aria2 answers at.
pub const PATH: &str = "/jsonrpc";
/// The version `aria2.getVersion` gives: aria2's own, whose calls these answer as it does.
pub const ARIA2_VERSION: &str = "1.37.0";
/// The longest request read (a call with many links is far shorter).
const MAX_BODY: usize = 8 * 1024 * 1024;
/// The longest request line and headers read.
const MAX_HEAD: usize = 32 * 1024;
/// Connections answered at once; more are closed at once (a flood can't take the app's threads).
const MAX_CONNECTIONS: usize = 32;
/// The most calls one request holds, a batch's and its system.multicalls' together: far more than any app made
/// for aria2 sends.
const MAX_CALLS: usize = 1000;

/// One open connection's place among MAX_CONNECTIONS, given back when dropped.
struct Place(Arc<AtomicUsize>);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}
/// How long a read waits before the connection checks it should still be open.
const TICK: Duration = Duration::from_secs(2);
/// An HTTP connection with no new request for this long is closed (a WebSocket stays open until the address closes).
const IDLE: Duration = Duration::from_secs(60);
/// How often the address checks Settings for S33 to S35.
const WATCH: Duration = Duration::from_millis(300);
/// aria2's error code for every refused call.
const ERROR: i64 = 1;

/// The calls answered, as `system.listMethods` lists them.
pub const METHODS: [&str; 15] = [
    "aria2.addUri",
    "aria2.tellStatus",
    "aria2.tellActive",
    "aria2.tellWaiting",
    "aria2.tellStopped",
    "aria2.pause",
    "aria2.forcePause",
    "aria2.unpause",
    "aria2.remove",
    "aria2.forceRemove",
    "aria2.getGlobalStat",
    "aria2.getVersion",
    "system.multicall",
    "system.listMethods",
    "system.listNotifications",
];

/// Where the address stands, for Settings ▸ Connections.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// S33 is off (or has no token yet): nothing listens.
    Off,
    Listening(u16),
    /// Another app holds the port: nothing listens until S34 changes.
    PortInUse(u16),
    /// The port couldn't be listened on for another reason, given by the system.
    Failed(u16, String),
}

static STATE: Mutex<State> = Mutex::new(State::Off);

/// Where the address stands now.
pub fn state() -> State {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set_state(s: State) {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = s;
}

/// A new S35: 16 random letters and digits (about 95 bits).
pub fn new_token() -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let random = ring::rand::SystemRandom::new();
    let mut out = String::with_capacity(16);
    while out.len() < 16 {
        let mut b = [0u8; 32];
        if ring::rand::SecureRandom::fill(&random, &mut b).is_err() {
            continue;
        }
        // 248 is the largest multiple of 62 under 256: the rest would favour the first letters.
        out.extend(b.iter().filter(|&&x| x < 248).map(|&x| CHARS[(x % 62) as usize] as char).take(16 - out.len()));
    }
    out
}

/// The address apps are given: `http://localhost:6800/jsonrpc`.
pub fn address(port: u16) -> String {
    format!("http://localhost:{port}{PATH}")
}

/// Starts watching Settings: from then on the address listens while S33 is on, at S34, with S35, and stops when it's
/// turned off. `downloads` is the Downloads folder, used when Settings ▸ Save to (S1) is unset or gone.
pub fn start(manager: &Manager, downloads: PathBuf) {
    let manager = manager.detached();
    let _ = std::thread::Builder::new().name("aria2 address".into()).spawn(move || {
        let mut open: Option<(u16, Listening)> = None;
        // The port that couldn't be listened on, tried again only once S33 or S34 changes.
        let mut refused: Option<u16> = None;
        loop {
            let s = manager.settings().aria2;
            let want = (s.on && !s.token.is_empty() && PORTS.contains(&s.port)).then_some(s.port);
            match want {
                None => {
                    open = None;
                    refused = None;
                    set_state(State::Off);
                }
                Some(port) if open.as_ref().is_some_and(|(p, _)| *p == port) => {}
                Some(port) if refused == Some(port) => {
                    open = None;
                }
                Some(port) => {
                    open = None;
                    match Listening::on(port, &manager, &downloads) {
                        Ok(l) => {
                            open = Some((port, l));
                            refused = None;
                            set_state(State::Listening(port));
                        }
                        Err(e) => {
                            refused = Some(port);
                            set_state(if e.kind() == std::io::ErrorKind::AddrInUse { State::PortInUse(port) } else { State::Failed(port, e.to_string()) });
                        }
                    }
                }
            }
            std::thread::sleep(WATCH);
        }
    });
}

/// The listening sockets of one port; dropped, they close, and so do their connections.
struct Listening {
    stop: Arc<AtomicBool>,
    addresses: Vec<SocketAddr>,
}

impl Listening {
    fn on(port: u16, manager: &Manager, downloads: &Path) -> std::io::Result<Listening> {
        let v4 = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let v6 = SocketAddr::from((Ipv6Addr::LOCALHOST, port));
        // Something already answers there (aria2 itself, on every address): the system may still let this app listen
        // on 127.0.0.1 beside it, but the apps that call would reach either.
        for a in [v4, v6] {
            if TcpStream::connect_timeout(&a, Duration::from_millis(300)).is_ok() {
                return Err(std::io::ErrorKind::AddrInUse.into());
            }
        }
        let mut listeners = vec![TcpListener::bind(v4)?];
        match TcpListener::bind(v6) {
            Ok(l) => listeners.push(l),
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => return Err(e),
            // A computer without IPv6: localhost is 127.0.0.1 there.
            Err(_) => {}
        }
        let stop = Arc::new(AtomicBool::new(false));
        let open = Arc::new(AtomicUsize::new(0));
        let mut addresses = Vec::new();
        for listener in listeners {
            addresses.push(listener.local_addr()?);
            let (stop, open, manager, downloads) = (stop.clone(), open.clone(), manager.clone(), downloads.to_path_buf());
            std::thread::Builder::new().name("aria2 listen".into()).spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    let Ok(stream) = stream else { continue };
                    if open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                        open.fetch_sub(1, Ordering::SeqCst);
                        continue;
                    }
                    let (stop, place, manager, downloads) = (stop.clone(), Place(open.clone()), manager.clone(), downloads.clone());
                    // The place is given back when the call ends, even by a panic, or at once when no thread starts.
                    let _ = std::thread::Builder::new().name("aria2 call".into()).spawn(move || {
                        let _place = place;
                        let _ = serve(stream, &manager, &downloads, &stop);
                    });
                }
            })?;
        }
        Ok(Listening { stop, addresses })
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes each accept, which then sees the stop.
        for a in &self.addresses {
            let _ = TcpStream::connect_timeout(a, Duration::from_millis(300));
        }
    }
}

/// One HTTP request as read.
struct Request {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

/// Waits for the next byte of a connection, checking every tick that the address is still open; false at its end,
/// when the address closes, or after `idle` with nothing (when given).
fn wait(reader: &mut BufReader<TcpStream>, stop: &AtomicBool, idle: Option<Duration>) -> std::io::Result<bool> {
    let since = Instant::now();
    loop {
        if stop.load(Ordering::SeqCst) {
            return Ok(false);
        }
        match reader.fill_buf() {
            Ok(b) => return Ok(!b.is_empty()),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                if idle.is_some_and(|i| since.elapsed() >= i) {
                    return Ok(false);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

/// Reads one request; `Err` with the status to answer for one that can't be read.
fn read_request(reader: &mut BufReader<TcpStream>) -> Result<Request, u16> {
    let mut head = Vec::new();
    loop {
        let mut line = Vec::new();
        let n = reader.by_ref().take((MAX_HEAD - head.len()) as u64 + 1).read_until(b'\n', &mut line).map_err(|_| 400u16)?;
        if n == 0 {
            return Err(400);
        }
        head.extend_from_slice(&line);
        if head.len() > MAX_HEAD {
            return Err(431);
        }
        if line == b"\r\n" || line == b"\n" {
            break;
        }
    }
    let text = String::from_utf8(head).map_err(|_| 400u16)?;
    let mut lines = text.lines();
    let mut first = lines.next().unwrap_or_default().split_whitespace();
    let (method, target) = (first.next().unwrap_or_default().to_string(), first.next().unwrap_or_default().to_string());
    if method.is_empty() || target.is_empty() {
        return Err(400);
    }
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    let mut r = Request { method, target, headers, body: Vec::new() };
    // A body in chunks: aria2's callers send a length.
    if r.header("transfer-encoding").is_some() {
        return Err(411);
    }
    let length: usize = match r.header("content-length") {
        Some(l) => l.parse().map_err(|_| 400u16)?,
        None => 0,
    };
    if length > MAX_BODY {
        return Err(413);
    }
    // Memory follows the bytes that arrive, not the length a request claims.
    reader.by_ref().take(length as u64).read_to_end(&mut r.body).map_err(|_| 400u16)?;
    if r.body.len() < length {
        return Err(400);
    }
    Ok(r)
}

/// Only names that mean this computer: a web page whose own name was made to point here (DNS rebinding) sends its
/// own name and is refused.
fn local_host(host: Option<&str>) -> bool {
    let Some(host) = host else { return true };
    let name = if host.starts_with('[') { host.split(']').next().map(|h| format!("{h}]")).unwrap_or_default() } else { host.rsplit_once(':').map_or(host, |(h, _)| h).to_string() };
    matches!(name.to_ascii_lowercase().as_str(), "localhost" | "127.0.0.1" | "[::1]")
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        411 => "Length Required",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
        _ => "Error",
    }
}

/// Every answer may be read by a web page's script (AriaNg runs in one): what it can do needs the token anyway.
const CORS: &str = "Access-Control-Allow-Origin: *\r\n";

fn respond(out: &mut TcpStream, status: u16, extra: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status} {}\r\n{CORS}{extra}Content-Length: {}\r\nCache-Control: no-cache\r\n\r\n",
        reason(status),
        body.len()
    );
    out.write_all(head.as_bytes())?;
    out.write_all(body)?;
    out.flush()
}

/// Answers one connection: HTTP requests until it closes, or a WebSocket once it asks for one.
fn serve(stream: TcpStream, manager: &Manager, downloads: &Path, stop: &AtomicBool) -> std::io::Result<()> {
    stream.set_read_timeout(Some(TICK))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let _ = stream.set_nodelay(true);
    let mut out = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    loop {
        if !wait(&mut reader, stop, Some(IDLE))? {
            return Ok(());
        }
        let r = match read_request(&mut reader) {
            Ok(r) => r,
            Err(status) => return respond(&mut out, status, "Connection: close\r\n", b""),
        };
        if !local_host(r.header("host")) {
            return respond(&mut out, 403, "Connection: close\r\n", b"");
        }
        let path = r.target.split('?').next().unwrap_or_default();
        if path != PATH {
            respond(&mut out, 404, "", b"")?;
            continue;
        }
        let upgrade = r.header("upgrade").is_some_and(|u| u.eq_ignore_ascii_case("websocket"));
        match r.method.as_str() {
            "OPTIONS" => {
                let asked = r.header("access-control-request-headers").unwrap_or("Content-Type");
                // Only header names: a value with a line break would start a header of its own.
                let asked: String = asked.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | ',' | ' ')).collect();
                let extra = format!("Access-Control-Allow-Methods: POST, GET, OPTIONS\r\nAccess-Control-Allow-Headers: {asked}\r\nAccess-Control-Max-Age: 1728000\r\n");
                respond(&mut out, 204, &extra, b"")?;
            }
            "POST" => {
                let token = manager.settings().aria2.token;
                let body = answer(manager, downloads, &token, &r.body);
                respond(&mut out, 200, "Content-Type: application/json-rpc\r\n", &body)?;
            }
            "GET" if upgrade => {
                let Some(key) = r.header("sec-websocket-key") else { return respond(&mut out, 400, "Connection: close\r\n", b"") };
                return websocket(reader, out, key, manager, downloads, stop);
            }
            _ => respond(&mut out, 405, "Allow: POST, GET, OPTIONS\r\n", b"")?,
        }
        if r.header("connection").is_some_and(|c| c.eq_ignore_ascii_case("close")) {
            return Ok(());
        }
    }
}

/// The handshake's answer key (RFC 6455).
fn accept_key(key: &str) -> String {
    use base64::Engine;
    let digest = ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes());
    base64::engine::general_purpose::STANDARD.encode(digest.as_ref())
}

fn frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut f = vec![0x80 | opcode];
    match payload.len() {
        n if n < 126 => f.push(n as u8),
        n if n <= u16::MAX as usize => {
            f.push(126);
            f.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            f.push(127);
            f.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    f.extend_from_slice(payload);
    f
}

/// A WebSocket: each text message a call (or a batch), each answered with one.
fn websocket(mut reader: BufReader<TcpStream>, mut out: TcpStream, key: &str, manager: &Manager, downloads: &Path, stop: &AtomicBool) -> std::io::Result<()> {
    let head = format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", accept_key(key));
    out.write_all(head.as_bytes())?;
    let mut message = Vec::new();
    loop {
        if !wait(&mut reader, stop, None)? {
            let _ = out.write_all(&frame(8, &1001u16.to_be_bytes()));
            return Ok(());
        }
        let mut two = [0u8; 2];
        reader.read_exact(&mut two)?;
        let (fin, opcode, masked) = (two[0] & 0x80 != 0, two[0] & 0x0f, two[1] & 0x80 != 0);
        let length = match two[1] & 0x7f {
            126 => {
                let mut b = [0u8; 2];
                reader.read_exact(&mut b)?;
                u16::from_be_bytes(b) as u64
            }
            127 => {
                let mut b = [0u8; 8];
                reader.read_exact(&mut b)?;
                u64::from_be_bytes(b)
            }
            n => n as u64,
        };
        // A client must mask what it sends; a message too long is refused (1009) rather than read.
        if !masked {
            let _ = out.write_all(&frame(8, &1002u16.to_be_bytes()));
            return Ok(());
        }
        // Compared without adding, so a length near u64::MAX can't wrap past the limit.
        if length > (MAX_BODY - message.len()) as u64 {
            let _ = out.write_all(&frame(8, &1009u16.to_be_bytes()));
            return Ok(());
        }
        let mut mask = [0u8; 4];
        reader.read_exact(&mut mask)?;
        // Memory follows the bytes that arrive, not the length a frame claims.
        let mut payload = Vec::new();
        reader.by_ref().take(length).read_to_end(&mut payload)?;
        if payload.len() as u64 != length {
            return Ok(());
        }
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= mask[i % 4];
        }
        match opcode {
            0..=2 => {
                message.extend_from_slice(&payload);
                if fin {
                    let token = manager.settings().aria2.token;
                    let body = answer(manager, downloads, &token, &std::mem::take(&mut message));
                    out.write_all(&frame(1, &body))?;
                }
            }
            8 => {
                let _ = out.write_all(&frame(8, &payload[..payload.len().min(2)]));
                return Ok(());
            }
            9 => out.write_all(&frame(10, &payload))?,
            _ => {}
        }
    }
}

/// A refused call: aria2's code and message.
type Fault = (i64, String);

fn fault(message: impl Into<String>) -> Fault {
    (ERROR, message.into())
}

/// Answers a request's body: one call or a batch (a JSON array), as JSON-RPC 2.0. `token` is S35.
pub fn answer(manager: &Manager, downloads: &Path, token: &str, body: &[u8]) -> Vec<u8> {
    let refused = Cell::new(false);
    let reply = match serde_json::from_slice::<Value>(body) {
        Err(_) => error_reply(Value::Null, (-32700, "Parse error.".into())),
        Ok(Value::Array(calls)) if calls.is_empty() || calls.iter().map(calls_in).sum::<usize>() > MAX_CALLS => {
            error_reply(Value::Null, (-32600, "Invalid Request.".into()))
        }
        Ok(Value::Array(calls)) => Value::Array(calls.iter().map(|c| one(manager, downloads, token, c, &refused)).collect()),
        Ok(call) if calls_in(&call) > MAX_CALLS => error_reply(call.get("id").cloned().unwrap_or(Value::Null), fault(format!("At most {MAX_CALLS} calls in one request."))),
        Ok(call) => one(manager, downloads, token, &call, &refused),
    };
    // A wrong guess costs time, so trying many takes long; once per request, so a batch of them can't hold a
    // connection for hours.
    if refused.get() {
        std::thread::sleep(Duration::from_millis(100));
    }
    serde_json::to_vec(&reply).unwrap_or_default()
}

/// How many calls one call of a request makes: itself, and a system.multicall's calls too.
fn calls_in(call: &Value) -> usize {
    match (call.get("method").and_then(Value::as_str), call.get("params").and_then(|p| p.get(0))) {
        (Some("system.multicall"), Some(Value::Array(inner))) => 1 + inner.len(),
        _ => 1,
    }
}

fn error_reply(id: Value, (code, message): Fault) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn one(manager: &Manager, downloads: &Path, token: &str, call: &Value, refused: &Cell<bool>) -> Value {
    let id = call.get("id").cloned().unwrap_or(Value::Null);
    let Some(method) = call.get("method").and_then(Value::as_str) else { return error_reply(id, (-32600, "Invalid Request.".into())) };
    let params = match call.get("params") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(p)) => p.clone(),
        Some(_) => return error_reply(id, (-32602, "Invalid params.".into())),
    };
    match call_method(manager, downloads, token, method, params, refused) {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(f) => error_reply(id, f),
    }
}

/// Compares in constant time, so the time an answer takes says nothing about how much of a guess was right.
fn same_token(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn call_method(manager: &Manager, downloads: &Path, token: &str, method: &str, mut params: Vec<Value>, refused: &Cell<bool>) -> Result<Value, Fault> {
    match method {
        // As aria2: these two need no token (they say nothing about the downloads), and multicall's calls carry their own.
        "system.listMethods" => return Ok(json!(METHODS)),
        "system.listNotifications" => return Ok(json!([])),
        "system.multicall" => {
            let Some(Value::Array(calls)) = params.first() else { return Err(fault("system.multicall takes a list of calls.")) };
            let results = calls
                .iter()
                .map(|c| {
                    let name = c.get("methodName").and_then(Value::as_str).unwrap_or_default();
                    let inner = match c.get("params") {
                        Some(Value::Array(p)) => p.clone(),
                        _ => Vec::new(),
                    };
                    let result = if name == "system.multicall" {
                        Err(fault("Recursive system.multicall forbidden."))
                    } else {
                        call_method(manager, downloads, token, name, inner, refused)
                    };
                    match result {
                        Ok(v) => json!([v]),
                        Err((code, message)) => json!({ "code": code, "message": message }),
                    }
                })
                .collect();
            return Ok(Value::Array(results));
        }
        _ => {}
    }
    let given = params.first().and_then(Value::as_str).and_then(|t| t.strip_prefix("token:"));
    if token.is_empty() || !given.is_some_and(|g| same_token(g, token)) {
        refused.set(true);
        return Err(fault("Unauthorized"));
    }
    params.remove(0);
    let rows = || manager.rows();
    match method {
        "aria2.addUri" => add_uri(manager, downloads, &params),
        "aria2.tellStatus" => {
            let row = find(&rows(), params.first())?;
            Ok(status(&row, keys(params.get(1))))
        }
        "aria2.tellActive" => {
            let keys = keys(params.first());
            Ok(rows().iter().filter(|r| kind(&r.status) == "active").map(|r| status(r, keys.clone())).collect())
        }
        "aria2.tellWaiting" | "aria2.tellStopped" => {
            let wanted: &[&str] = if method == "aria2.tellWaiting" { &["waiting", "paused"] } else { &["complete", "error"] };
            let list: Vec<Row> = rows().into_iter().filter(|r| wanted.contains(&kind(&r.status))).collect();
            let offset = number(params.first())?;
            let count = number(params.get(1))?.max(0) as usize;
            let keys = keys(params.get(2));
            Ok(page(&list, offset, count).iter().map(|r| status(r, keys.clone())).collect())
        }
        "aria2.pause" | "aria2.forcePause" => {
            let row = find(&rows(), params.first())?;
            manager.pause(&[row.id]);
            Ok(json!(gid(row.id)))
        }
        "aria2.unpause" => {
            let row = find(&rows(), params.first())?;
            manager.resume(&[row.id]);
            Ok(json!(gid(row.id)))
        }
        // Out of the list; its files stay where they are, as aria2 leaves them.
        "aria2.remove" | "aria2.forceRemove" => {
            let row = find(&rows(), params.first())?;
            manager.remove(&[row.id], false);
            Ok(json!(gid(row.id)))
        }
        "aria2.getGlobalStat" => {
            let all = rows();
            let count = |k: &[&str]| all.iter().filter(|r| k.contains(&kind(&r.status))).count().to_string();
            let speed: u64 = all.iter().map(|r| r.speed).sum();
            Ok(json!({
                "downloadSpeed": speed.to_string(),
                "uploadSpeed": "0",
                "numActive": count(&["active"]),
                "numWaiting": count(&["waiting", "paused"]),
                "numStopped": count(&["complete", "error"]),
                "numStoppedTotal": count(&["complete", "error"]),
            }))
        }
        "aria2.getVersion" => Ok(json!({ "version": ARIA2_VERSION, "enabledFeatures": ["Async DNS", "GZip", "HTTPS"] })),
        other => Err(fault(format!("No such method: {other}"))),
    }
}

/// A GID as aria2 writes one: 16 hex digits. Ours is the download's id.
pub fn gid(id: u64) -> String {
    format!("{id:016x}")
}

fn find(rows: &[Row], given: Option<&Value>) -> Result<Row, Fault> {
    let text = given.and_then(Value::as_str).unwrap_or_default();
    let id = (text.len() == 16).then(|| u64::from_str_radix(text, 16).ok()).flatten();
    id.and_then(|id| rows.iter().find(|r| r.id == id).cloned()).ok_or_else(|| fault(format!("GID {text} is not found")))
}

fn number(v: Option<&Value>) -> Result<i64, Fault> {
    match v {
        Some(Value::Number(n)) => n.as_i64().ok_or_else(|| fault("Bad number.")),
        Some(Value::String(s)) => s.parse().map_err(|_| fault("Bad number.")),
        _ => Err(fault("Give an offset and a count.")),
    }
}

/// aria2's paging: from `offset` on, or with a negative one counted from the end, backwards.
fn page<T: Clone>(list: &[T], offset: i64, count: usize) -> Vec<T> {
    if offset >= 0 {
        list.iter().skip(offset as usize).take(count).cloned().collect()
    } else {
        let end = list.len() as i64 + offset + 1;
        if end <= 0 {
            return Vec::new();
        }
        list[..end as usize].iter().rev().take(count).cloned().collect()
    }
}

fn keys(v: Option<&Value>) -> Option<Vec<String>> {
    match v {
        Some(Value::Array(k)) if !k.is_empty() => Some(k.iter().filter_map(|k| k.as_str().map(str::to_string)).collect()),
        _ => None,
    }
}

/// aria2's word for a download's state.
fn kind(s: &Status) -> &'static str {
    match s {
        Status::Waiting => "waiting",
        Status::Connecting | Status::Downloading | Status::Finishing => "active",
        Status::Paused => "paused",
        Status::Finished => "complete",
        Status::Failed(_) => "error",
    }
}

/// A download as `tellStatus` gives it, every number a string as aria2 writes them; only `keys` when given.
fn status(r: &Row, keys: Option<Vec<String>>) -> Value {
    let size = r.size.unwrap_or(0).to_string();
    let done = r.downloaded.to_string();
    let path = r.path.clone().unwrap_or_else(|| r.folder.join(&r.name));
    let mut v = json!({
        "gid": gid(r.id),
        "status": kind(&r.status),
        "totalLength": size,
        "completedLength": done,
        "uploadLength": "0",
        "downloadSpeed": r.speed.to_string(),
        "uploadSpeed": "0",
        "connections": r.active_connections.to_string(),
        "numPieces": "1",
        "pieceLength": size,
        "dir": r.folder.display().to_string(),
        "files": [{
            "index": "1",
            "path": path.display().to_string(),
            "length": size,
            "completedLength": done,
            "selected": "true",
            "uris": [{ "uri": r.url, "status": "used" }],
        }],
    });
    if let Status::Failed(why) = &r.status {
        v["errorCode"] = json!("1");
        v["errorMessage"] = json!(why);
    } else if matches!(r.status, Status::Finished) {
        v["errorCode"] = json!("0");
    }
    match keys {
        Some(keys) => Value::Object(v.as_object().map(|o| o.iter().filter(|(k, _)| keys.contains(k)).map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default()),
        None => v,
    }
}

/// An option's text: aria2 sends them as strings, some tools as numbers.
fn option(options: &serde_json::Map<String, Value>, name: &str) -> Option<String> {
    match options.get(name)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// `aria2.addUri([links], {options})`: one download, its other links as mirrors. Options used: `dir`, `out`,
/// `header`, `referer`, `user-agent` and `split` (the connections); the rest are left out, as aria2's unknown ones are.
fn add_uri(manager: &Manager, downloads: &Path, params: &[Value]) -> Result<Value, Fault> {
    let uris: Vec<String> = match params.first() {
        Some(Value::Array(u)) => u.iter().filter_map(Value::as_str).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        _ => Vec::new(),
    };
    if uris.is_empty() {
        return Err(fault("Give at least one link."));
    }
    if let Some(bad) = uris.iter().find(|u| !reqwest::Url::parse(u).is_ok_and(|u| matches!(u.scheme(), "http" | "https" | "ftp"))) {
        return Err(fault(format!("Only http, https and ftp links can be sent this way: {bad}")));
    }
    let empty = serde_json::Map::new();
    let options = match params.get(1) {
        Some(Value::Object(o)) => o,
        _ => &empty,
    };
    let settings = manager.settings();
    let folder = match option(options, "dir").filter(|d| !d.is_empty()) {
        Some(d) => {
            let d = PathBuf::from(d);
            if !d.is_absolute() {
                return Err(fault(format!("The folder must be a full path: {}", d.display())));
            }
            d
        }
        None => settings.save_to.clone().map(PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(|| downloads.to_path_buf()),
    };
    std::fs::create_dir_all(&folder).map_err(|e| fault(format!("Can't use the folder {}: {e}", folder.display())))?;
    let name = option(options, "out").map(|n| crate::control::safe_name(&n)).filter(|n| !n.is_empty());
    // `header` is one "Name: value" or a list of them; a Cookie among them is the site's sign-in for this session, as
    // the browser extension's cookies are.
    let lines: Vec<String> = match options.get("header") {
        Some(Value::String(h)) => vec![h.clone()],
        Some(Value::Array(h)) => h.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    };
    let mut headers = Vec::new();
    let (mut cookies, mut referer, mut user_agent) = (None::<String>, option(options, "referer"), option(options, "user-agent"));
    for line in &lines {
        let Some((n, v)) = line.split_once(':') else { continue };
        let (n, v) = (n.trim(), v.trim().to_string());
        match n.to_ascii_lowercase().as_str() {
            "cookie" => cookies = Some(v),
            "referer" if referer.is_none() => referer = Some(v),
            "user-agent" if user_agent.is_none() => user_agent = Some(v),
            _ => headers.push((n.to_string(), v)),
        }
    }
    // aria2's "*" Referer means "the link itself".
    if referer.as_deref() == Some("*") {
        referer = Some(uris[0].clone());
    }
    if let Some(c) = cookies.filter(|c| !c.is_empty()) {
        for u in &uris {
            crate::control::remember_page_sign_in(manager, u, &c, referer.as_deref().unwrap_or(""));
        }
    }
    let dress = (user_agent.is_some() || referer.is_some() || !headers.is_empty())
        .then_some(crate::transfer::Dress { user_agent, referer, origin: None, headers });
    let connections = option(options, "split")
        .and_then(|s| s.parse::<u32>().ok())
        .map(|n| n.clamp(*crate::settings::CONNECTIONS.start(), *crate::settings::CONNECTIONS.end()))
        .unwrap_or(settings.connections);
    // A name already in use: keep both, never replacing a file without asking (the extension's add does the same).
    let name = match manager.plan_add_link(&uris[0], name.as_deref(), &folder, None, false, None) {
        Plan::Clash(clash) => Some(clash.kept_name),
        _ => name,
    };
    let added = manager.add_or_mirror(NewDownload {
        url: uris[0].clone(),
        mirrors: uris[1..].to_vec(),
        folder,
        name,
        connections,
        connections_per_server: settings.connections_per_server,
        retries: settings.retries,
        start: true,
        dress,
        ..Default::default()
    });
    Ok(json!(gid(added.id())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_16_letters_and_digits_and_new_each_time() {
        let (a, b) = (new_token(), new_token());
        assert_eq!(a.len(), 16);
        assert!(a.chars().all(|c| c.is_ascii_alphanumeric()), "{a}");
        assert_ne!(a, b);
    }

    #[test]
    fn only_this_computers_names_are_let_in() {
        for ok in [None, Some("localhost"), Some("localhost:6800"), Some("127.0.0.1:6800"), Some("[::1]:6800"), Some("LOCALHOST")] {
            assert!(local_host(ok), "{ok:?}");
        }
        for no in [Some("evil.example:6800"), Some("192.168.1.2:6800"), Some("localhost.evil.example"), Some("[::2]:6800")] {
            assert!(!local_host(no), "{no:?}");
        }
    }

    #[test]
    fn the_websocket_key_is_answered_as_rfc_6455_shows() {
        assert_eq!(accept_key(&base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b"the sample nonce")), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn paging_counts_back_from_the_end_with_a_negative_offset() {
        let rows: Vec<u64> = (1..=5).collect();
        assert_eq!(page(&rows, 1, 2), vec![2, 3]);
        assert_eq!(page(&rows, -1, 2), vec![5, 4]);
        assert_eq!(page(&rows, 9, 2), Vec::<u64>::new());
        assert_eq!(page(&rows, -9, 2), Vec::<u64>::new());
    }
}
