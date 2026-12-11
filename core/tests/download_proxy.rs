//! A download's own proxy (SPECIFICATION.md Part II §9.2): it goes through the proxy set on its Options tab, and a
//! change while it runs reconnects through the new choice, going on from where it was.

mod common;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hd_core::http::DownloadProxy;
use hd_core::manager::{Manager, NewDownload, Status};
use hd_mock::{MockFile, MockServer, pattern};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const MIB: usize = 1024 * 1024;

/// A forwarding HTTP proxy for plain `http://` links: keeps the request line of each connection it is asked to
/// make ("GET http://127.0.0.1:PORT/f.bin HTTP/1.1"), then passes the request on in origin form and the answer back.
async fn forwarding_proxy() -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = seen.clone();
    tokio::spawn(async move {
        while let Ok((mut client, _)) = listener.accept().await {
            let kept = kept.clone();
            tokio::spawn(async move {
                let mut head = Vec::new();
                let mut buf = [0u8; 4096];
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match client.read(&mut buf).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => head.extend_from_slice(&buf[..n]),
                    }
                }
                let text = String::from_utf8_lossy(&head).into_owned();
                let line = text.lines().next().unwrap_or("").to_string();
                kept.lock().unwrap().push(line.clone());
                let mut parts = line.split(' ');
                let (method, target, version) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                let Some(rest) = target.strip_prefix("http://") else { return };
                let (authority, path) = rest.split_once('/').map_or((rest, "/".to_string()), |(a, p)| (a, format!("/{p}")));
                let Ok(mut server) = tokio::net::TcpStream::connect(authority).await else { return };
                let forwarded = text.replacen(&line, &format!("{method} {path} {version}"), 1);
                if server.write_all(forwarded.as_bytes()).await.is_err() {
                    return;
                }
                let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
            });
        }
    });
    (port, seen)
}

fn row(m: &Manager, id: u64) -> hd_core::manager::Row {
    m.rows().into_iter().find(|r| r.id == id).unwrap()
}

fn wait(m: &Manager, id: u64, what: &str, done: impl Fn(&hd_core::manager::Row) -> bool) -> hd_core::manager::Row {
    let until = Instant::now() + Duration::from_secs(60);
    loop {
        let r = row(m, id);
        if done(&r) {
            return r;
        }
        assert!(Instant::now() < until, "waited for {what}; still {:?} ({}), {} bytes", r.status, r.status_text, r.downloaded);
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_downloads_own_proxy_carries_it_and_a_change_reconnects_from_where_it_was() {
    // The server and the proxy on a runtime of their own, so the manager's is never dropped inside another one.
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let data = pattern(8 * MIB, 7);
    let mut f = MockFile::new(data.clone());
    f.rate = Some(256 * 1024);
    s.put("/f.bin", f);
    let (port, seen) = rt.block_on(forwarding_proxy());
    let dir = common::Scratch::new("download-proxy");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = common::unsorted(&dir);
    let id = m.add(NewDownload { url: s.url("/f.bin"), folder: dir.join("files"), connections: 4, connections_per_server: 32, retries: 2, start: false, ..Default::default() });

    // Its own proxy, set before it starts: every request goes through it, this computer's own server too.
    m.set_proxy(id, DownloadProxy::Custom(format!("http://127.0.0.1:{port}")));
    m.resume(&[id]);
    wait(&m, id, "data through the proxy", |r| r.downloaded > MIB as u64);
    let asked = seen.lock().unwrap().clone();
    assert!(asked.iter().any(|l| l == &format!("GET {} HTTP/1.1", s.url("/f.bin"))), "asked the proxy in proxy form: {asked:?}");

    // No proxy, while it runs: it says it reconnects, then goes on straight to the server from where it was.
    let ranges_before = s.ranges("/f.bin").len();
    m.set_proxy(id, DownloadProxy::None);
    let r = row(&m, id);
    assert_eq!(r.status_text, "Reconnecting without a proxy…");
    assert!(m.detail(id).unwrap().reconnecting);
    let r = wait(&m, id, "the new run's data", |r| r.status == Status::Downloading && r.status_text != "Reconnecting without a proxy…");
    assert!(r.downloaded < data.len() as u64, "still running after the reconnect");
    let through_proxy = seen.lock().unwrap().len();
    let r = wait(&m, id, "the end", |r| r.status == Status::Finished);
    assert_eq!(std::fs::read(r.path.unwrap()).unwrap(), data);
    assert_eq!(seen.lock().unwrap().len(), through_proxy, "nothing more went through the proxy after the change");
    let after: Vec<Option<String>> = s.ranges("/f.bin").split_off(ranges_before);
    assert!(
        after.iter().flatten().any(|range| range.trim_start_matches("bytes=").split('-').next().and_then(|n| n.parse::<u64>().ok()).is_some_and(|n| n > 0)),
        "went on from where it was, not from the start: {after:?}"
    );

    // Kept with the download.
    assert_eq!(m.detail(id).unwrap().proxy, DownloadProxy::None);
    drop(m);
    let again = common::unsorted(&dir);
    assert_eq!(again.detail(id).unwrap().proxy, DownloadProxy::None);
}

#[test]
fn pausing_while_it_reconnects_leaves_it_paused() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut f = MockFile::new(pattern(4 * MIB, 3));
    f.rate = Some(128 * 1024);
    s.put("/p.bin", f);
    let dir = common::Scratch::new("download-proxy-pause");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = common::unsorted(&dir);
    let id = m.add(NewDownload { url: s.url("/p.bin"), folder: dir.join("files"), connections: 2, connections_per_server: 32, retries: 2, start: true, ..Default::default() });
    wait(&m, id, "data", |r| r.downloaded > 0);
    m.set_proxy(id, DownloadProxy::None);
    m.pause(&[id]);
    let r = wait(&m, id, "the pause", |r| r.status == Status::Paused);
    assert_eq!(r.status_text.split(' ').next(), Some("Paused"), "no reconnect once paused: {}", r.status_text);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(row(&m, id).status, Status::Paused, "it didn't start again");
}

#[test]
fn a_proxy_changed_after_pause_leaves_it_paused() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut f = MockFile::new(pattern(4 * MIB, 5));
    f.rate = Some(128 * 1024);
    s.put("/q.bin", f);
    let dir = common::Scratch::new("download-proxy-after-pause");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = common::unsorted(&dir);
    let id = m.add(NewDownload { url: s.url("/q.bin"), folder: dir.join("files"), connections: 2, connections_per_server: 32, retries: 2, start: true, ..Default::default() });
    wait(&m, id, "data", |r| r.downloaded > 0);
    // The pause first, the change before its run has ended: the change doesn't start it again.
    m.pause(&[id]);
    m.set_proxy(id, DownloadProxy::None);
    wait(&m, id, "the pause", |r| r.status == Status::Paused);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(row(&m, id).status, Status::Paused, "it didn't start again");
    assert_eq!(m.detail(id).unwrap().proxy, DownloadProxy::None, "the new proxy is kept for its next run");
}

#[test]
fn an_ftp_download_keeps_the_systems_proxy() {
    let dir = common::Scratch::new("download-proxy-ftp");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = common::unsorted(&dir);
    let id = m.add(NewDownload { url: "ftp://127.0.0.1:1/f.bin".into(), folder: dir.join("files"), start: false, ..Default::default() });
    m.set_proxy(id, DownloadProxy::None);
    assert_eq!(m.detail(id).unwrap().proxy, DownloadProxy::System, "its engine has no proxy of its own");
}

#[test]
fn a_proxys_password_is_never_written_to_disk() {
    let dir = common::Scratch::new("download-proxy-password");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = common::unsorted(&dir);
    let id = m.add(NewDownload { url: "http://127.0.0.1:1/f.bin".into(), folder: dir.join("files"), start: false, ..Default::default() });
    m.set_proxy(id, DownloadProxy::Custom("http://someone:s3cret-word@127.0.0.1:8080".into()));
    assert_eq!(m.detail(id).unwrap().proxy, DownloadProxy::Custom("http://someone:s3cret-word@127.0.0.1:8080".into()), "used until the app quits");
    drop(m);
    fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.path().is_dir() { files(&e.path(), out) } else { out.push(e.path()) }
        }
    }
    let mut all = Vec::new();
    files(&dir, &mut all);
    for f in &all {
        let bytes = std::fs::read(f).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("s3cret-word"), "the password is in {}", f.display());
    }
    let again = common::unsorted(&dir);
    assert_eq!(again.detail(id).unwrap().proxy, DownloadProxy::Custom("http://127.0.0.1:8080".into()), "kept without its sign-in");
}
