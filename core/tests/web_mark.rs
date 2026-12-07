//! A finished download carries the system's "from the internet" mark, as a browser's does (SPECIFICATION.md §10):
//! the quarantine attribute on the Mac, the Zone.Identifier stream on Windows. Linux has no such mark.
#![cfg(any(target_os = "macos", windows))]

mod common;

use std::time::{Duration, Instant};

use hd_core::manager::{Manager, NewDownload, Status};
use hd_core::transfer::Dress;
use hd_mock::{MockFile, MockServer, pattern};

/// Downloads one file through the list, as the app does, and returns where it was saved.
fn download(label: &str, dress: Option<Dress>) -> (common::Scratch, std::path::PathBuf, String) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    s.put("/setup.zip", MockFile::new(pattern(64 * 1024, 3)));
    let dir = common::Scratch::new(&format!("web-mark-{label}"));
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let url = s.url("/setup.zip");
    let path = {
        let m = Manager::open(&dir).unwrap();
        let id = m.add(NewDownload { url: url.clone(), folder: dir.join("files"), connections: 2, retries: 1, start: true, dress, ..Default::default() });
        let until = Instant::now() + Duration::from_secs(30);
        loop {
            let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
            if row.status == Status::Finished {
                break row.path.unwrap();
            }
            assert!(Instant::now() < until, "still {:?}", row.status);
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    drop(rt);
    (dir, path, url)
}

#[cfg(target_os = "macos")]
fn quarantine(path: &std::path::Path) -> Option<String> {
    let out = std::process::Command::new("/usr/bin/xattr").arg("-p").arg("com.apple.quarantine").arg(path).output().unwrap();
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Get Info's "Where from" links: the attribute's bytes (as hex, from `xattr -px`) are a binary plist of strings.
#[cfg(target_os = "macos")]
fn where_froms(path: &std::path::Path) -> Vec<String> {
    let out = std::process::Command::new("/usr/bin/xattr").args(["-px", "com.apple.metadata:kMDItemWhereFroms"]).arg(path).output().unwrap();
    assert!(out.status.success(), "the file should carry kMDItemWhereFroms");
    let hex: String = String::from_utf8_lossy(&out.stdout).split_whitespace().collect();
    let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    let value = plist::Value::from_reader(std::io::Cursor::new(bytes)).expect("a plist");
    value.into_array().expect("a list").into_iter().map(|v| v.into_string().expect("a link")).collect()
}

#[cfg(target_os = "macos")]
#[test]
fn a_finished_file_is_quarantined_on_the_mac() {
    let dress = Dress { referer: Some("https://example.org/page".into()), ..Default::default() };
    let (_dir, path, url) = download("mac", Some(dress));
    let mark = quarantine(&path).expect("the file should carry com.apple.quarantine");
    let fields: Vec<&str> = mark.split(';').collect();
    assert_eq!(fields.len(), 4, "{mark}");
    // A download's flag, and the app named as the one that saved it (Gatekeeper's dialog shows it).
    assert_eq!(fields[0], "0081", "{mark}");
    assert!(u64::from_str_radix(fields[1], 16).is_ok(), "{mark}");
    assert_eq!(fields[2], "Herb's Download Manager", "{mark}");
    // Get Info's "Where from": the link and the page it came from.
    assert_eq!(where_froms(&path), vec![url, "https://example.org/page".to_string()]);
}

#[cfg(windows)]
#[test]
fn a_finished_file_has_a_zone_identifier_on_windows() {
    let dress = Dress { referer: Some("https://example.org/page".into()), ..Default::default() };
    let (_dir, path, url) = download("windows", Some(dress));
    let mut stream = path.clone().into_os_string();
    stream.push(":Zone.Identifier");
    let text = std::fs::read_to_string(&stream).expect("the file should carry a Zone.Identifier stream");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines, vec!["[ZoneTransfer]", "ZoneId=3", "ReferrerUrl=https://example.org/page", &format!("HostUrl={url}")]);
}

/// A link's sign-in (user:password@) never goes into the mark.
#[cfg(windows)]
#[test]
fn the_mark_leaves_out_a_links_sign_in() {
    let dir = common::Scratch::new("web-mark-signin");
    let file = dir.join("a.bin");
    std::fs::write(&file, b"x").unwrap();
    hd_core::web_mark::mark(&file, "https://me:secret@example.org/a.bin", None);
    let mut stream = file.into_os_string();
    stream.push(":Zone.Identifier");
    let text = std::fs::read_to_string(&stream).unwrap();
    assert!(text.contains("HostUrl=https://example.org/a.bin"), "{text}");
    assert!(!text.contains("secret"), "{text}");
}
