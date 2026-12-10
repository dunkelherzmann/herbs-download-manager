//! Secure DNS (SPECIFICATION.md §9.3, S24): with a provider chosen, names are looked up over HTTPS at that provider
//! (RFC 8484), never quietly by the system; this computer's own names stay with the system. Its own process, since
//! the setting is global.

use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use hd_core::dns::SecureDns;

/// A stand-in DoH provider: answers `files.example.test` with 127.0.0.1 (A only), or every query with `status` when
/// it isn't 200. Keeps the names it was asked.
async fn provider(status: u16) -> (String, Arc<Mutex<Vec<String>>>) {
    provider_with(status, false).await
}

/// `provider`, whose first AAAA question gets a 500 when `aaaa_fails_once`.
async fn provider_with(status: u16, aaaa_fails_once: bool) -> (String, Arc<Mutex<Vec<String>>>) {
    let aaaa_failed = Arc::new(std::sync::atomic::AtomicBool::new(!aaaa_fails_once));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let kept = asked.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let kept = kept.clone();
            let aaaa_failed = aaaa_failed.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                loop {
                    let n = socket.read(&mut buf).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    let head = String::from_utf8_lossy(&buf[..n]).lines().next().unwrap_or("").to_string();
                    let query = head.split("dns=").nth(1).and_then(|q| q.split([' ', '&']).next()).unwrap_or("");
                    use base64::Engine;
                    let query = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(query).unwrap_or_default();
                    let (name, end) = name_at(&query, 12);
                    let qtype = u16::from_be_bytes([query[end], query[end + 1]]);
                    kept.lock().unwrap().push(name.clone());
                    let fail_now = qtype == 28 && !aaaa_failed.swap(true, std::sync::atomic::Ordering::SeqCst);
                    let reply = if fail_now {
                        b"HTTP/1.1 500 Error\r\nContent-Length: 0\r\n\r\n".to_vec()
                    } else if status != 200 {
                        format!("HTTP/1.1 {status} Error\r\nContent-Length: 0\r\n\r\n").into_bytes()
                    } else {
                        let mut msg = query[..end + 4].to_vec();
                        msg[2] = 0x81;
                        msg[3] = 0x80;
                        let found = name == "files.example.test" && qtype == 1;
                        msg[7] = found as u8;
                        if found {
                            msg.extend_from_slice(&[0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 127, 0, 0, 1]);
                        }
                        let mut r = format!("HTTP/1.1 200 OK\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\n\r\n", msg.len()).into_bytes();
                        r.extend_from_slice(&msg);
                        r
                    };
                    if socket.write_all(&reply).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    (format!("http://127.0.0.1:{port}/dns-query"), asked)
}

fn name_at(msg: &[u8], mut pos: usize) -> (String, usize) {
    let mut labels = Vec::new();
    while msg[pos] != 0 {
        let len = msg[pos] as usize;
        labels.push(String::from_utf8_lossy(&msg[pos + 1..pos + 1 + len]).to_string());
        pos += 1 + len;
    }
    (labels.join("."), pos + 1)
}

/// A web server that answers every request with "hello".
async fn server() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let _ = socket.read(&mut buf).await;
                let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello").await;
            });
        }
    });
    port
}

/// The whole chain of an error's messages.
fn chain(e: &dyn std::error::Error) -> String {
    let mut text = e.to_string();
    let mut source = e.source();
    while let Some(s) = source {
        text.push_str(" / ");
        text.push_str(&s.to_string());
        source = s.source();
    }
    text
}

#[tokio::test(flavor = "multi_thread")]
async fn names_are_looked_up_at_the_chosen_provider_and_never_quietly_by_the_system() {
    let port = server().await;
    let url = format!("http://files.example.test:{port}/report.pdf");

    // Off: the system looks the name up, and `.test` names don't exist there.
    hd_core::dns::set(SecureDns::Off);
    let err = hd_core::http::client().get(&url).send().await.unwrap_err();
    assert!(!chain(&err).contains("Secure DNS"), "{}", chain(&err));

    // A provider: the name is asked there, and the download reaches the address it gave.
    let (endpoint, asked) = provider(200).await;
    hd_core::dns::set(SecureDns::Custom(endpoint.clone()));
    let body = hd_core::http::client().get(&url).send().await.unwrap().text().await.unwrap();
    assert_eq!(body, "hello");
    assert!(asked.lock().unwrap().iter().all(|n| n == "files.example.test"), "{:?}", asked.lock().unwrap());
    assert!(!asked.lock().unwrap().is_empty());

    // A provider that fails: the download fails and says so; the system isn't asked instead.
    let (failing, failing_asked) = provider(500).await;
    hd_core::dns::set(SecureDns::Custom(failing.clone()));
    let err = hd_core::http::client().get(&url).send().await.unwrap_err();
    assert!(chain(&err).contains("Secure DNS (127.0.0.1) couldn't look up files.example.test"), "{}", chain(&err));

    // This computer's own names stay with the system, even with a provider that fails.
    let asked_before = failing_asked.lock().unwrap().len();
    let body = hd_core::http::client().get(format!("http://localhost:{port}/x")).send().await.unwrap().text().await.unwrap();
    assert_eq!(body, "hello");
    assert_eq!(failing_asked.lock().unwrap().len(), asked_before, "localhost went to the provider");

    // Custom…'s check: one lookup as it is set.
    assert_eq!(hd_core::dns::check(&endpoint).await, Ok(SecureDns::Custom(endpoint.clone())));
    assert_eq!(hd_core::dns::check(&failing).await, Err("Couldn't reach 127.0.0.1: it stays Off".to_string()));
    assert!(hd_core::dns::check("ftp://dns.example.com/q").await.unwrap_err().contains("https://"));

    // A whole answer is kept for its time to live: the provider isn't asked again.
    hd_core::dns::set(SecureDns::Custom(endpoint.clone()));
    let host = "files.example.test";
    hd_core::dns::lookup(host).await.unwrap();
    let before = asked.lock().unwrap().len();
    hd_core::dns::lookup(host).await.unwrap();
    assert_eq!(asked.lock().unwrap().len(), before, "a whole answer was asked again");

    // A half answer (the AAAA question failed) is used but not kept, so the next lookup asks again.
    let (half, half_asked) = provider_with(200, true).await;
    hd_core::dns::set(SecureDns::Custom(half.clone()));
    assert_eq!(hd_core::dns::lookup(host).await.unwrap(), ["127.0.0.1".parse::<std::net::IpAddr>().unwrap()]);
    assert_eq!(half_asked.lock().unwrap().len(), 2);
    hd_core::dns::lookup(host).await.unwrap();
    assert_eq!(half_asked.lock().unwrap().len(), 4, "the half answer was kept");

    // Custom…'s check from a window's thread (its own runtime, gone after it) leaves the lookups working.
    for _ in 0..20 {
        let e = endpoint.clone();
        let checked = tokio::task::spawn_blocking(move || hd_core::dns::check_now(&e)).await.unwrap();
        assert_eq!(checked, Ok(SecureDns::Custom(endpoint.clone())));
        hd_core::dns::set(SecureDns::Off);
        hd_core::dns::set(SecureDns::Custom(endpoint.clone()));
        hd_core::dns::lookup(host).await.unwrap();
    }
    hd_core::dns::set(SecureDns::Off);
}
