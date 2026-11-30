//! The version the app gives servers is the one it was built as (core/build.rs), not a number copied by hand.

use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The version this build was given, read here again from where each platform's build script puts it.
fn built_version() -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let given = std::env::var("HDM_VERSION").ok().or_else(|| std::fs::read_to_string(root.join("version.txt")).ok());
    given.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| {
        format!("{}.0+dev", std::fs::read_to_string(root.join("VERSION")).unwrap().trim())
    })
}

#[tokio::test]
async fn servers_are_told_the_version_this_was_built_as() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/file.bin", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut head = Vec::new();
        let mut buf = [0u8; 4096];
        while !head.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = socket.read(&mut buf).await.unwrap();
            assert!(n > 0, "the request ended early");
            head.extend_from_slice(&buf[..n]);
        }
        socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
        String::from_utf8(head).unwrap()
    });
    hd_core::http::client().get(&url).send().await.unwrap();
    let head = server.await.unwrap();
    let agent = head.lines().find_map(|l| l.split_once(": ").filter(|(k, _)| k.eq_ignore_ascii_case("user-agent")).map(|(_, v)| v)).expect("a User-Agent is sent");
    assert_eq!(agent, format!("HerbsDownloadManager/{}", built_version()));
    assert_eq!(hd_core::version(), built_version(), "About's version");
}
