//! Linux's page player runs in a real WebKitGTK (in a desktop session): the app's bodies script
//! (`app/src/webview/bodies.js`, put beside the catch script) passes on the JSON and plain text bodies that name a
//! playlist, got by fetch or XMLHttpRequest, and nothing else. The page's player here never fetches the stream its
//! settings name, as Vimeo's doesn't in WebKitGTK. Run in the GNOME SDK with a display:
//! `cargo test --manifest-path app/pages/Cargo.toml` (not in scripts/check.sh: the machines' checks have no WebKitGTK).

#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const BODIES_SCRIPT: &str = include_str!("../../src/webview/bodies.js");

/// A site on a free local port. `/` gets, by fetch and XMLHttpRequest, two player settings naming a playlist (escaped
/// as JSON escapes it), a plain text note naming one, JSON naming none, JSON over the limit, and a script and a
/// page naming one (neither JSON nor text). `/plain` gets only bodies naming none.
fn serve() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut head = [0u8; 2048];
            let n = stream.read(&mut head).unwrap_or(0);
            let path = String::from_utf8_lossy(&head[..n]).split_whitespace().nth(1).unwrap_or("/").to_string();
            let big = format!(r#"{{"pad":"{}","url":"https://cdn.test/big/playlist.m3u8"}}"#, "x".repeat(600 * 1024));
            let get = "const get = p => { const x = new XMLHttpRequest(); x.open('GET', p); x.send(); };";
            let (kind, body) = match path.as_str() {
                "/" => ("text/html", format!("<!doctype html><script>{get} fetch('/settings.json'); get('/xhr.json'); fetch('/note.txt').then(r => r.text()); get('/none.json'); fetch('/big.json'); fetch('/app.js'); get('/other.html');</script>")),
                "/plain" => ("text/html", format!("<!doctype html><script>{get} fetch('/none.json'); get('/note-none.txt');</script>")),
                "/settings.json" => ("application/json; charset=utf-8", r#"{"files":{"hls":{"url":"https:\/\/cdn.test\/v\/playlist.m3u8?sig=1"}}}"#.into()),
                "/xhr.json" => ("application/vnd.test+json", r#"{"dash":"https://cdn.test/v/playlist.mpd"}"#.into()),
                "/note.txt" => ("text/plain", "the stream: https://cdn.test/n/master.m3u8".into()),
                "/note-none.txt" => ("text/plain", "nothing here".into()),
                "/none.json" => ("application/json", r#"{"likes":3,"poster":"https://i.test/p.jpg"}"#.into()),
                "/big.json" => ("application/json", big),
                "/app.js" => ("text/javascript", "const demo = 'https://cdn.test/script/playlist.m3u8';".into()),
                "/other.html" => ("text/html", "<a href=https://cdn.test/html/playlist.m3u8>x</a>".into()),
                _ => ("text/plain", String::new()),
            };
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    base
}

/// The addresses of the bodies the page at `path` passed on in 6 seconds, relative to the site.
fn passed(path: &str) -> Vec<String> {
    let base = serve();
    let mut helper = Command::new(env!("CARGO_BIN_EXE_hdm-pages")).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut input = helper.stdin.take().unwrap();
    let output = helper.stdout.take().unwrap();
    let (tx, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let _ = tx.send(line);
        }
    });
    let open = serde_json::json!({ "open": 1, "url": format!("{base}{path}"), "scripts": [BODIES_SCRIPT], "all_frames": true });
    writeln!(input, "{open}").unwrap();
    let mut urls = Vec::new();
    let end = Instant::now() + Duration::from_secs(6);
    while Instant::now() < end {
        let Ok(line) = lines.recv_timeout(Duration::from_millis(200)) else { continue };
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();
        let Some(message) = v["message"].as_str() else { continue };
        let m: serde_json::Value = serde_json::from_str(message).unwrap();
        assert_eq!(m["frame"], format!("{base}{path}"), "the page that got it: {m}");
        let body = m["hdmBody"].as_str().unwrap();
        if m["url"].as_str().unwrap().ends_with("/settings.json") {
            assert!(body.contains(r"https:\/\/cdn.test\/v\/playlist.m3u8?sig=1"), "the body as it came: {m}");
        }
        urls.push(m["url"].as_str().unwrap().replace(&base, ""));
    }
    let _ = helper.kill();
    urls.sort();
    urls
}

#[test]
fn a_player_run_passes_on_json_and_text_bodies_that_name_a_playlist() {
    assert_eq!(passed("/"), ["/note.txt", "/settings.json", "/xhr.json"]);
}

#[test]
fn a_page_whose_bodies_name_no_playlist_passes_on_nothing() {
    assert_eq!(passed("/plain"), Vec::<String>::new());
}
