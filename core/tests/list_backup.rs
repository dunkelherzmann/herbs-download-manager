//! The list's kept copy after a damaged list that couldn't be moved aside (SPECIFICATION.md §10,
//! bugs.d/fix-startup-safety.md): a list held open on Windows is copied aside instead, and stays where it is. The next
//! save must not put that damaged file in `downloads.json.bak` over the good copy it was read from.
//! A file that can be read but not moved: on the Mac one marked immutable (`chflags uchg`), on Windows one held open
//! without sharing its deletion, as another program holds it. Linux has neither without root.
#![cfg(any(target_os = "macos", windows))]

mod common;

use std::path::Path;

use hd_core::manager::{Manager, NewDownload};

fn folder(name: &str) -> common::Scratch {
    let dir = common::Scratch::new(&format!("list-backup-{name}"));
    std::fs::create_dir_all(dir.join("files")).unwrap();
    dir
}

fn add(m: &Manager, dir: &Path, url: &str) {
    m.add(NewDownload { url: url.to_string(), folder: dir.join("files"), start: false, ..Default::default() });
}

fn names(m: &Manager) -> Vec<String> {
    let mut n: Vec<String> = m.rows().into_iter().map(|r| r.name).collect();
    n.sort();
    n
}

const DAMAGED: &[u8] = b"[{\"id\": 1, \"url\": ";

/// Opens the list while `downloads.json` can be read but not moved, then lets it go.
#[cfg(target_os = "macos")]
fn open_held(dir: &Path) -> Manager {
    let list = dir.join("downloads.json");
    let flags = |f: &str| assert!(std::process::Command::new("chflags").arg(f).arg(&list).status().unwrap().success());
    flags("uchg");
    assert!(std::fs::rename(&list, dir.join("moved")).is_err(), "the list can still be moved");
    let m = Manager::open(dir).expect("a damaged list never stops the app");
    flags("nouchg");
    // The copy set aside may carry the flag too: the folder must go when the test ends.
    let _ = std::process::Command::new("chflags").args(["-R", "nouchg"]).arg(dir).status();
    m
}

#[cfg(windows)]
fn open_held(dir: &Path) -> Manager {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let held = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(dir.join("downloads.json")).unwrap();
    assert!(std::fs::rename(dir.join("downloads.json"), dir.join("moved")).is_err(), "the list can still be moved");
    let m = Manager::open(dir).expect("a damaged list never stops the app");
    drop(held);
    m
}

#[test]
fn a_damaged_list_left_in_place_never_becomes_the_kept_copy() {
    let dir = folder("held");
    {
        let m = Manager::open(&dir).unwrap();
        add(&m, &dir, "http://example.com/a.zip");
        add(&m, &dir, "http://example.com/b.zip");
        m.quit(std::time::Duration::from_secs(5));
    }
    // One more save, so the list before it is kept as downloads.json.bak.
    {
        let m = Manager::open(&dir).unwrap();
        add(&m, &dir, "http://example.com/c.zip");
        m.quit(std::time::Duration::from_secs(5));
    }
    std::fs::write(dir.join("downloads.json"), DAMAGED).unwrap();

    let m = open_held(&dir);
    assert_eq!(names(&m), ["a.zip", "b.zip"], "read from the kept copy");
    assert_eq!(m.damaged().len(), 1, "{:?}", m.damaged());
    assert_eq!(std::fs::read(dir.join("downloads.json")).unwrap(), DAMAGED, "the damaged list was moved after all");
    add(&m, &dir, "http://example.com/d.zip");
    m.quit(std::time::Duration::from_secs(5));

    let bak = std::fs::read(dir.join("downloads.json.bak")).unwrap();
    assert_ne!(bak, DAMAGED, "the damaged list became the kept copy");
    let kept: serde_json::Value = serde_json::from_slice(&bak).expect("the kept copy reads");
    assert_eq!(kept.as_array().map(Vec::len), Some(2), "the kept copy is the good list it was read from: {kept}");
    // And the list itself holds what was added.
    let m = Manager::open(&dir).unwrap();
    assert_eq!(names(&m), ["a.zip", "b.zip", "d.zip"]);
    assert!(m.damaged().is_empty());
    // Saves after that one keep the list before them again.
    add(&m, &dir, "http://example.com/e.zip");
    m.quit(std::time::Duration::from_secs(5));
    let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("downloads.json.bak")).unwrap()).unwrap();
    assert_eq!(kept.as_array().map(Vec::len), Some(3), "the next save keeps the list before it: {kept}");
}
