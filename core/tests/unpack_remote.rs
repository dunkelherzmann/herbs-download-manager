//! Listing a zip online from its end (SPECIFICATION.md Part I §22) against servers that answer oddly.

mod common;

use std::io::{Read, Write};
use std::net::TcpListener;

use hd_core::manager::Manager;
use hd_core::unpack::remote::Unlisted;
use hd_mock::{MockFile, MockServer};

/// A server that gives every request `head` and `body`, and the link it serves.
fn answering(head: &'static str, body: Vec<u8>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/a.zip", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            let _ = s.write_all(format!("{head}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
            let _ = s.write_all(&body);
        }
    });
    url
}

fn manager(label: &str) -> (common::Scratch, Manager) {
    let dir = common::Scratch::new(&format!("unpack-remote-{label}"));
    let m = Manager::open(&dir).unwrap();
    (dir, m)
}

#[test]
fn a_part_from_somewhere_else_is_taken_as_the_whole_file() {
    // Asked for the last 65,577 bytes of 100,000, the server sends its first 22.
    let mut end = b"PK\x05\x06".to_vec();
    end.extend([0u8; 18]);
    let url = answering("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-21/100000\r\n", end);
    let (_dir, m) = manager("elsewhere");
    assert_eq!(m.list_zip(&url, 100_000).unwrap_err(), Unlisted::WholeOnly);
}

#[test]
fn a_missing_file_isnt_listed() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let (_dir, m) = manager("missing");
    assert_eq!(m.list_zip(&s.url("/gone.zip"), 100_000).unwrap_err(), Unlisted::Unreadable);
}

#[test]
fn a_zip_as_short_as_its_end_record_is_asked_for() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut empty = b"PK\x05\x06".to_vec();
    empty.extend([0u8; 18]);
    s.put("/empty.zip", MockFile::new(empty));
    let (_dir, m) = manager("short");
    // An empty zip: read, and nothing in it to list.
    assert_eq!(m.list_zip(&s.url("/empty.zip"), 22).unwrap_err(), Unlisted::Unreadable);
    assert_eq!(s.stats("/empty.zip").requests, 1);
}
