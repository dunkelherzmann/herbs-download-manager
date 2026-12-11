//! aria2 compatibility (SPECIFICATION.md Part I §23): the aria2 address as an app made for aria2 calls it, over real
//! sockets, by HTTP POST and by WebSocket. One test, since the address is the app's one (its state is shared).

mod common;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use hd_core::aria2::{self, State};
use hd_mock::{MockFile, MockServer, pattern};
use serde_json::{Value, json};

const TOKEN: &str = "TestToken1234567";

/// A port nothing listens on now.
fn free_port() -> u16 {
    TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port()
}

fn wait_state(want: &State) {
    let until = Instant::now() + Duration::from_secs(10);
    while aria2::state() != *want {
        assert!(Instant::now() < until, "the address never became {want:?}; it is {:?}", aria2::state());
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// One HTTP request; the status and the body.
fn http(port: u16, host: &str, method: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let head = format!("{method} /jsonrpc HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    s.write_all(head.as_bytes()).unwrap();
    s.write_all(body.as_bytes()).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let status = out.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    (status, out.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or_default())
}

/// A call as an app sends it: the token first, then the call's own parameters.
fn call(port: u16, method: &str, params: Value) -> Value {
    let mut p = vec![json!(format!("token:{TOKEN}"))];
    p.extend(params.as_array().cloned().unwrap_or_default());
    let (status, body) = http(port, &format!("localhost:{port}"), "POST", &json!({"jsonrpc": "2.0", "id": "t", "method": method, "params": p}).to_string());
    assert_eq!(status, 200, "{body}");
    serde_json::from_str(&body).unwrap()
}

fn result(port: u16, method: &str, params: Value) -> Value {
    let answer = call(port, method, params);
    assert!(answer.get("error").is_none(), "{method}: {answer}");
    answer["result"].clone()
}

fn wait_status(port: u16, gid: &str, want: &str) -> Value {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let s = result(port, "aria2.tellStatus", json!([gid]));
        if s["status"] == want {
            return s;
        }
        assert!(Instant::now() < until, "{gid} never became {want}: {s}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A WebSocket text message from the client (masked, as a client must), and the answer's text.
fn ws_call(s: &mut TcpStream, text: &str) -> String {
    let mask = [1u8, 2, 3, 4];
    let mut f = vec![0x81, 0x80 | 126];
    f.extend_from_slice(&(text.len() as u16).to_be_bytes());
    f.extend_from_slice(&mask);
    f.extend(text.bytes().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    s.write_all(&f).unwrap();
    let mut two = [0u8; 2];
    s.read_exact(&mut two).unwrap();
    assert_eq!(two[0], 0x81, "a whole text message");
    let len = match two[1] {
        126 => {
            let mut b = [0u8; 2];
            s.read_exact(&mut b).unwrap();
            u16::from_be_bytes(b) as usize
        }
        n => n as usize,
    };
    let mut body = vec![0u8; len];
    s.read_exact(&mut body).unwrap();
    String::from_utf8(body).unwrap()
}

#[test]
fn apps_made_for_aria2_add_and_follow_downloads_with_the_token_only_while_it_is_on() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt.block_on(MockServer::start()).unwrap();
    // Served only with the headers, cookie, referer and user agent the call gave.
    let mut guarded = MockFile::new(pattern(300_000, 5));
    guarded.requires = vec![
        ("cookie".into(), "session=abc".into()),
        ("referer".into(), "https://page.example/watch".into()),
        ("user-agent".into(), "TestAgent/1.0".into()),
        ("x-test".into(), "yes".into()),
    ];
    server.put("/guarded.bin", guarded.clone());
    server.put("/mirror/guarded.bin", guarded);
    let mut slow = MockFile::new(pattern(4 * 1024 * 1024, 9));
    slow.rate = Some(32 * 1024);
    server.put("/slow.bin", slow);

    let dir = common::Scratch::new("aria2");
    let m = common::unsorted(&dir);
    m.use_trash_folder(&dir.join("Trash"));
    let port = free_port();
    aria2::start(&m, dir.join("files"));

    // Off (as it starts): nothing listens.
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(aria2::state(), State::Off);
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err(), "nothing listens while it's off");

    // On without a token yet: still nothing.
    let mut s = m.settings();
    s.aria2 = hd_core::settings::Aria2 { on: true, port, token: String::new() };
    m.set_settings(s.clone());
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(aria2::state(), State::Off, "never without a token");

    s.aria2.token = TOKEN.into();
    m.set_settings(s.clone());
    wait_state(&State::Listening(port));

    // No token, a wrong one, and one of another length: aria2's Unauthorized.
    for p in [json!([]), json!(["token:WrongToken123456"]), json!(["token:short"]), json!([TOKEN])] {
        let (_, body) = http(port, "localhost", "POST", &json!({"jsonrpc": "2.0", "id": 1, "method": "aria2.getVersion", "params": p}).to_string());
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["error"]["message"], "Unauthorized", "{p}: {v}");
        assert!(!body.contains(TOKEN), "the token never comes back");
    }
    // A web page whose name was made to point here is refused.
    assert_eq!(http(port, "evil.example", "POST", "{}").0, 403);
    // The browser's question before a page's call.
    assert_eq!(http(port, "localhost", "OPTIONS", "").0, 204);
    // Not JSON.
    assert_eq!(serde_json::from_str::<Value>(&http(port, "localhost", "POST", "{nope").1).unwrap()["error"]["code"], -32700);

    // As aria2: these need no token.
    let (_, body) = http(port, "localhost", "POST", &json!({"jsonrpc": "2.0", "id": 1, "method": "system.listMethods"}).to_string());
    assert!(body.contains("aria2.addUri") && body.contains("aria2.tellStatus"), "{body}");
    assert_eq!(result(port, "aria2.getVersion", json!([]))["version"], aria2::ARIA2_VERSION);
    assert!(call(port, "aria2.nothing", json!([]))["error"]["message"].as_str().unwrap().contains("No such method"));

    // addUri: two links of one file (a mirror), the folder, the name, headers with a cookie, referer, user agent and
    // connections.
    let folder = dir.join("from aria2");
    let options = json!({
        "dir": folder.to_str().unwrap(),
        "out": "TEST from aria2.bin",
        "header": ["Cookie: session=abc", "X-Test: yes"],
        "referer": "https://page.example/watch",
        "user-agent": "TestAgent/1.0",
        "split": "4",
        "all-proxy": "",
    });
    let gid = result(port, "aria2.addUri", json!([[server.url("/guarded.bin"), server.url("/mirror/guarded.bin")], options]));
    let gid = gid.as_str().unwrap().to_string();
    assert_eq!(gid.len(), 16);
    let done = wait_status(port, &gid, "complete");
    assert_eq!(done["totalLength"], "300000");
    assert_eq!(done["completedLength"], "300000");
    assert_eq!(done["dir"], folder.to_str().unwrap());
    assert_eq!(std::fs::read(folder.join("TEST from aria2.bin")).unwrap(), pattern(300_000, 5));
    let row = m.rows().into_iter().find(|r| aria2::gid(r.id) == gid).unwrap();
    assert_eq!(row.sources_known, 2, "the second link is a mirror");

    // The same name again: kept both, never replaced.
    let again = result(port, "aria2.addUri", json!([[server.url("/guarded.bin")], options]));
    wait_status(port, again.as_str().unwrap(), "complete");
    assert!(folder.join("TEST from aria2 2.bin").exists());

    // Only the keys asked for.
    let some = result(port, "aria2.tellStatus", json!([gid, ["gid", "status"]]));
    assert_eq!(some.as_object().unwrap().len(), 2, "{some}");
    let stopped = result(port, "aria2.tellStopped", json!([0, 10]));
    assert_eq!(stopped.as_array().unwrap().len(), 2);
    assert_eq!(result(port, "aria2.getGlobalStat", json!([]))["numStopped"], "2");

    // A slow one: active, paused, going again, out of the list.
    let slow = result(port, "aria2.addUri", json!([[server.url("/slow.bin")]]));
    let slow = slow.as_str().unwrap();
    wait_status(port, slow, "active");
    assert!(result(port, "aria2.tellActive", json!([])).as_array().unwrap().iter().any(|d| d["gid"] == slow));
    assert_eq!(result(port, "aria2.pause", json!([slow])), json!(slow));
    wait_status(port, slow, "paused");
    assert!(result(port, "aria2.tellWaiting", json!([0, 10])).as_array().unwrap().iter().any(|d| d["gid"] == slow));
    assert_eq!(result(port, "aria2.unpause", json!([slow])), json!(slow));
    wait_status(port, slow, "active");
    assert_eq!(result(port, "aria2.remove", json!([slow])), json!(slow));
    assert!(call(port, "aria2.tellStatus", json!([slow]))["error"]["message"].as_str().unwrap().contains("is not found"));

    // Several calls in one: each carries its own token.
    let many = json!({"jsonrpc": "2.0", "id": 2, "method": "system.multicall", "params": [[
        {"methodName": "aria2.getVersion", "params": [format!("token:{TOKEN}")]},
        {"methodName": "aria2.getVersion", "params": ["token:nope"]},
    ]]});
    let (_, body) = http(port, "localhost", "POST", &many.to_string());
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["result"][0][0]["version"], aria2::ARIA2_VERSION, "{v}");
    assert_eq!(v["result"][1]["message"], "Unauthorized", "{v}");

    // A WebSocket at the same path.
    let mut ws = TcpStream::connect(("127.0.0.1", port)).unwrap();
    ws.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    // RFC 6455's sample key, the base64 of "the sample nonce", made here so it never reads as a secret.
    let key = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b"the sample nonce");
    let hello = format!("GET /jsonrpc HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n");
    ws.write_all(hello.as_bytes()).unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut b = [0u8; 1];
        ws.read_exact(&mut b).unwrap();
        head.push(b[0]);
    }
    let head = String::from_utf8(head).unwrap();
    assert!(head.starts_with("HTTP/1.1 101") && head.contains("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="), "{head}");
    let text = json!({"jsonrpc": "2.0", "id": "w", "method": "aria2.getGlobalStat", "params": [format!("token:{TOKEN}")]}).to_string();
    let answer: Value = serde_json::from_str(&ws_call(&mut ws, &text)).unwrap();
    assert_eq!(answer["id"], "w");
    assert_eq!(answer["result"]["numStopped"], "2", "{answer}");

    // A message whose length would overflow the size check is refused (1009) before any token is read, and each such
    // connection gives its place back: after more of them than there are places, an app is still answered.
    let open_ws = || {
        let mut w = TcpStream::connect(("127.0.0.1", port)).unwrap();
        w.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        w.write_all(hello.as_bytes()).unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let mut b = [0u8; 1];
            w.read_exact(&mut b).unwrap();
            head.push(b[0]);
        }
        assert!(head.starts_with(b"HTTP/1.1 101"), "{}", String::from_utf8_lossy(&head));
        w
    };
    for _ in 0..40 {
        let mut bad = open_ws();
        // A first fragment of one byte (mask 0), then a last fragment claiming u64::MAX bytes.
        bad.write_all(&[0x01, 0x81, 0, 0, 0, 0, b'x']).unwrap();
        let mut huge = vec![0x80, 0xff];
        huge.extend(u64::MAX.to_be_bytes());
        huge.extend([0, 0, 0, 0]);
        bad.write_all(&huge).unwrap();
        let mut close = [0u8; 4];
        bad.read_exact(&mut close).expect("a close frame, not a dropped connection");
        assert_eq!(close, [0x88, 2, 0x03, 0xf1], "close code 1009");
        let _ = bad.read_to_end(&mut Vec::new());
    }
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let answered = std::panic::catch_unwind(|| result(port, "aria2.getVersion", json!([]))).is_ok();
        if answered {
            break;
        }
        assert!(Instant::now() < until, "no place left for an app after the refused messages");
        std::thread::sleep(Duration::from_millis(100));
    }

    // Wrong tokens cost one wait per request, not per call: a batch of a thousand is answered at once, every call
    // refused; more than a thousand calls in one request, or in one multicall, are refused whole.
    let unauthorized: Vec<Value> = (0..1000).map(|i| json!({"jsonrpc": "2.0", "id": i, "method": "aria2.getVersion"})).collect();
    let started = Instant::now();
    let (_, body) = http(port, "localhost", "POST", &Value::Array(unauthorized.clone()).to_string());
    assert!(started.elapsed() < Duration::from_secs(2), "a refused batch took {:?}", started.elapsed());
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v.as_array().map(Vec::len), Some(1000));
    assert!(v.as_array().unwrap().iter().all(|c| c["error"]["message"] == "Unauthorized"), "{}", &body[..200]);
    let mut too_many = unauthorized;
    too_many.push(json!({"jsonrpc": "2.0", "id": "x", "method": "aria2.getVersion"}));
    let (_, body) = http(port, "localhost", "POST", &Value::Array(too_many).to_string());
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["error"]["code"], -32600, "{v}");
    let calls: Vec<Value> = (0..1001).map(|_| json!({"methodName": "aria2.getVersion", "params": [format!("token:{TOKEN}")]})).collect();
    let multicall = json!({"jsonrpc": "2.0", "id": "m", "method": "system.multicall", "params": [calls]});
    let (_, body) = http(port, "localhost", "POST", &multicall.to_string());
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["error"]["code"], 1, "{v}");

    // The thousand counts every call in the request, a multicall's included: a batch of multicalls of calls that
    // need no token can't turn a few megabytes into gigabytes of work.
    let inner: Vec<Value> = (0..100).map(|_| json!({"methodName": "system.listMethods"})).collect();
    let nested: Vec<Value> = (0..100).map(|i| json!({"jsonrpc": "2.0", "id": i, "method": "system.multicall", "params": [inner]})).collect();
    let (_, body) = http(port, "localhost", "POST", &Value::Array(nested).to_string());
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["error"]["code"], -32600, "{}", &body[..body.len().min(300)]);
    let fits: Vec<Value> = (0..9).map(|i| json!({"jsonrpc": "2.0", "id": i, "method": "system.multicall", "params": [inner]})).collect();
    let (_, body) = http(port, "localhost", "POST", &Value::Array(fits).to_string());
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v.as_array().map(Vec::len), Some(9), "{}", &body[..body.len().min(300)]);

    // A new token: the old one is refused at once.
    s.aria2.token = "OtherToken123456".into();
    m.set_settings(s.clone());
    assert_eq!(call(port, "aria2.getVersion", json!([]))["error"]["message"], "Unauthorized");
    s.aria2.token = TOKEN.into();
    m.set_settings(s.clone());

    // A port another app holds: nothing listens until it changes.
    let taken = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let taken_port = taken.local_addr().unwrap().port();
    s.aria2.port = taken_port;
    m.set_settings(s.clone());
    wait_state(&State::PortInUse(taken_port));
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err(), "the old port closed");
    drop(taken);

    // Off again: nothing listens, and an open WebSocket is closed.
    s.aria2.port = port;
    m.set_settings(s.clone());
    wait_state(&State::Listening(port));
    s.aria2.on = false;
    m.set_settings(s.clone());
    wait_state(&State::Off);
    let until = Instant::now() + Duration::from_secs(10);
    while TcpStream::connect(("127.0.0.1", port)).is_ok() {
        assert!(Instant::now() < until, "still listening once off");
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut rest = Vec::new();
    let _ = ws.read_to_end(&mut rest);
    assert!(rest.first().is_none_or(|b| *b == 0x88), "a close frame, or the end");
}
