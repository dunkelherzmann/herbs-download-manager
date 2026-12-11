//! Files from inside a zip online (SPECIFICATION.md Part I §22): the list read from the zip's end by range, only the
//! picked files' parts downloaded and then unpacked into a folder, a pause going on from where it stopped, and a zip
//! that changed, a server without ranges or a file that isn't a zip left to New Download as before.

mod common;

use std::io::{Cursor, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use hd_core::addflow::{AddSession, PendingLink, Step};
use hd_core::manager::{Manager, NewDownload, Row, Status};
use hd_core::unpack::remote::{Listing, Unlisted};
use hd_mock::{MockFile, MockServer, pattern};

/// A zip of `files` (path, size), each filled with its own pattern: stored as photos are, a text deflated.
fn zip_of(files: &[(&str, usize)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (i, (name, size)) in files.iter().enumerate() {
        let method = if name.ends_with(".txt") { zip::CompressionMethod::Deflated } else { zip::CompressionMethod::Stored };
        w.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(method)).unwrap();
        w.write_all(&pattern(*size, i as u8)).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// Four photos of 200 KB and a note, stored, as a zip of photos would be.
fn photos() -> Vec<u8> {
    zip_of(&[("photos/a.jpg", 200_000), ("photos/b.jpg", 200_000), ("photos/raw/c.jpg", 200_000), ("photos/raw/d.jpg", 200_000), ("notes.txt", 2_000)])
}

fn served(path: &str, file: MockFile) -> (tokio::runtime::Runtime, MockServer) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    s.put(path, file);
    (rt, s)
}

fn folder(label: &str) -> common::Scratch {
    let dir = common::Scratch::new(&format!("remote-zip-{label}"));
    std::fs::create_dir_all(dir.join("files")).unwrap();
    dir
}

fn row(m: &Manager, id: u64) -> Row {
    m.rows().into_iter().find(|r| r.id == id).unwrap()
}

fn wait_text(m: &Manager, id: u64, text: &str) -> Row {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let r = row(m, id);
        if r.status_text == text && !m.unpacking() {
            return r;
        }
        assert!(Instant::now() < until, "row {id} still says {:?}, not {text:?}", r.status_text);
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The indexes of the files whose paths end with these names.
fn picked(l: &Listing, names: &[&str]) -> Vec<usize> {
    l.files.iter().filter(|f| names.iter().any(|n| f.path.join("/").ends_with(n))).map(|f| f.index).collect()
}

/// Adds the picks as New Download does: through the add flow, named after the zip.
fn add(m: &Manager, s: &MockServer, dir: &Path, l: &Listing, chosen: &[usize], start: bool) -> u64 {
    let link = PendingLink { url: s.url("/photos.zip"), name: Some("photos.zip".into()), size: Some(l.size), zip: Some(l.pick(chosen)), ..Default::default() };
    let mut session = AddSession::new(m, vec![link], &dir.join("files"), 4, start);
    assert!(matches!(session.step(m), Step::Done(_)), "added without a question");
    m.rows().into_iter().map(|r| r.id).max().unwrap()
}

#[test]
fn only_the_picked_files_are_downloaded_and_unpacked_into_a_folder() {
    let zip = photos();
    let size = zip.len() as u64;
    let (_rt, s) = served("/photos.zip", MockFile::new(zip.clone()));
    let dir = folder("picked");
    let m = Manager::open(&dir).unwrap();
    // S27 is off: picks are unpacked all the same, since the files were asked for, not the zip.
    assert!(!m.settings().unpack.on);

    let l = m.list_zip(&s.url("/photos.zip"), size).unwrap();
    let names: Vec<String> = l.files.iter().map(|f| f.path.join("/")).collect();
    assert_eq!(names, ["photos/a.jpg", "photos/b.jpg", "photos/raw/c.jpg", "photos/raw/d.jpg", "notes.txt"]);
    assert_eq!(l.unpacked(), 802_000);
    // Only the zip's end was read for the list.
    assert!(s.stats("/photos.zip").bytes < 70_000, "the list read {} bytes", s.stats("/photos.zip").bytes);

    let chosen = picked(&l, &["b.jpg", "d.jpg"]);
    assert_eq!(l.to_download(&chosen), l.files[1].packed() + l.files[3].packed());
    let before = s.stats("/photos.zip").bytes;
    let id = add(&m, &s, &dir, &l, &chosen, true);
    assert_eq!(row(&m, id).name, "photos.zip (2 files)");
    let r = wait_text(&m, id, "Finished · unpacked into photos");
    assert_eq!(r.status, Status::Finished);
    // A single folder at the top moves out as it is (§20); the smaller zip is gone and the row points at the folder.
    let out = dir.join("files/photos");
    assert_eq!(r.unpacked.as_deref(), Some(out.as_path()));
    assert_eq!(r.path.as_deref(), Some(out.as_path()));
    assert_eq!(std::fs::read(out.join("b.jpg")).unwrap(), pattern(200_000, 1));
    assert_eq!(std::fs::read(out.join("raw/d.jpg")).unwrap(), pattern(200_000, 3));
    assert!(!out.join("a.jpg").exists() && !out.join("raw/c.jpg").exists());
    assert!(!dir.join("files/photos.zip").exists(), "the smaller zip stays");
    assert!(!dir.join("files/photos.zip.hdpart").exists());
    // About half the zip came: the two photos and the directory, not the other three files.
    let fetched = s.stats("/photos.zip").bytes - before;
    assert!(fetched < 420_000 && fetched >= 400_000, "fetched {fetched} of {size}");
    // Kept across a restart of the app.
    drop(m);
    let m = Manager::open(&dir).unwrap();
    let r = row(&m, id);
    assert_eq!((r.name.as_str(), r.status_text.as_str()), ("photos.zip (2 files)", "Finished · unpacked into photos"));
}

#[test]
fn a_paused_pick_goes_on_from_where_it_stopped() {
    let zip = photos();
    let size = zip.len() as u64;
    let mut slow = MockFile::new(zip);
    slow.rate = Some(400_000);
    let (_rt, s) = served("/photos.zip", slow);
    let dir = folder("paused");
    let m = Manager::open(&dir).unwrap();
    let l = m.list_zip(&s.url("/photos.zip"), size).unwrap();
    let chosen = picked(&l, &["a.jpg", "c.jpg", "notes.txt"]);
    let id = add(&m, &s, &dir, &l, &chosen, true);
    let until = Instant::now() + Duration::from_secs(20);
    while row(&m, id).downloaded < 250_000 {
        assert!(Instant::now() < until, "never got going: {:?}", row(&m, id).status_text);
        std::thread::sleep(Duration::from_millis(10));
    }
    m.pause(&[id]);
    let until = Instant::now() + Duration::from_secs(10);
    while row(&m, id).status != Status::Paused {
        assert!(Instant::now() < until, "not paused: {:?}", row(&m, id).status);
        std::thread::sleep(Duration::from_millis(10));
    }
    let before = s.stats("/photos.zip").bytes;
    s.update("/photos.zip", |f| f.rate = None);
    m.resume(&[id]);
    wait_text(&m, id, "Finished · unpacked into photos");
    assert_eq!(std::fs::read(dir.join("files/photos/photos/raw/c.jpg")).unwrap(), pattern(200_000, 2));
    assert_eq!(std::fs::read(dir.join("files/photos/notes.txt")).unwrap(), pattern(2_000, 4));
    // What came before the pause wasn't fetched again: the rest and the directory, once more.
    let again = s.stats("/photos.zip").bytes - before;
    assert!(again < l.to_download(&chosen) - 200_000, "fetched {again} after the pause");
}

#[test]
fn a_zip_changed_on_the_server_fails_rather_than_mixing_two_zips() {
    let zip = photos();
    let size = zip.len() as u64;
    let (_rt, s) = served("/photos.zip", MockFile::new(zip));
    let dir = folder("changed");
    let m = Manager::open(&dir).unwrap();
    let l = m.list_zip(&s.url("/photos.zip"), size).unwrap();
    s.change("/photos.zip", zip_of(&[("other.bin", 900_000)]));
    let id = add(&m, &s, &dir, &l, &picked(&l, &["a.jpg"]), true);
    let until = Instant::now() + Duration::from_secs(20);
    while !matches!(row(&m, id).status, Status::Failed(_)) {
        assert!(Instant::now() < until, "still {:?}", row(&m, id).status);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(row(&m, id).status_text, "Failed (The zip changed on the server since its files were listed: pick them again)");
    assert!(!dir.join("files/photos").exists());
}

#[test]
fn a_zip_changed_on_a_server_that_gives_no_validator_fails_too() {
    let zip = photos();
    let size = zip.len() as u64;
    let mut file = MockFile::new(zip);
    file.validators = false;
    let (_rt, s) = served("/photos.zip", file);
    let dir = folder("changed-no-validator");
    let m = Manager::open(&dir).unwrap();
    let l = m.list_zip(&s.url("/photos.zip"), size).unwrap();
    assert_eq!(l.validator, None);
    s.change("/photos.zip", zip_of(&[("other.bin", 900_000)]));
    s.update("/photos.zip", |f| f.validators = false);
    let id = add(&m, &s, &dir, &l, &picked(&l, &["a.jpg"]), true);
    let until = Instant::now() + Duration::from_secs(20);
    while !matches!(row(&m, id).status, Status::Failed(_)) {
        assert!(Instant::now() < until, "still {:?}", row(&m, id).status);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(row(&m, id).status_text, "Failed (The zip changed on the server since its files were listed: pick them again)");
}

#[test]
fn a_pick_added_without_a_name_takes_the_links_and_fetches_only_the_picks() {
    let zip = photos();
    let size = zip.len() as u64;
    let (_rt, s) = served("/photos.zip", MockFile::new(zip));
    let dir = folder("no-name");
    let m = Manager::open(&dir).unwrap();
    let l = m.list_zip(&s.url("/photos.zip"), size).unwrap();
    let link = PendingLink { url: s.url("/photos.zip"), name: None, size: Some(size), zip: Some(l.pick(&picked(&l, &["a.jpg"]))), ..Default::default() };
    let mut session = AddSession::new(&m, vec![link], &dir.join("files"), 4, true);
    assert!(matches!(session.step(&m), Step::Done(_)));
    let id = m.rows().into_iter().map(|r| r.id).max().unwrap();
    let before = s.stats("/photos.zip").bytes;
    let r = wait_text(&m, id, "Finished · unpacked into photos");
    assert_eq!(r.name, "photos.zip (1 file)", "named after the link");
    let out = dir.join("files/photos");
    assert_eq!(std::fs::read(out.join("a.jpg")).unwrap(), pattern(200_000, 0));
    assert!(!out.join("b.jpg").exists(), "only the pick");
    assert!(s.stats("/photos.zip").bytes - before < size / 2, "not the whole zip");
}

#[test]
fn a_zip_of_no_bytes_is_unlisted_without_asking() {
    let (_rt, s) = served("/photos.zip", MockFile::new(Vec::new()));
    let dir = folder("empty");
    let m = Manager::open(&dir).unwrap();
    assert_eq!(m.list_zip(&s.url("/photos.zip"), 0).unwrap_err(), Unlisted::Unreadable);
    assert_eq!(m.list_zip(&s.url("/photos.zip"), 21).unwrap_err(), Unlisted::Unreadable);
}

#[test]
fn a_locked_pick_asks_for_its_password() {
    let locked = std::fs::read(hd_core::test_crate_dir().join("tests/fixtures/unpack/locked-zipcrypto.zip")).unwrap();
    let size = locked.len() as u64;
    let (_rt, s) = served("/photos.zip", MockFile::new(locked));
    let dir = folder("locked");
    let m = Manager::open(&dir).unwrap();
    let l = m.list_zip(&s.url("/photos.zip"), size).unwrap();
    let id = add(&m, &s, &dir, &l, &[0], true);
    let until = Instant::now() + Duration::from_secs(30);
    let ask = loop {
        if let Some(a) = m.password_asks().into_iter().next().filter(|_| !m.unpacking()) {
            break a;
        }
        assert!(Instant::now() < until, "no password asked for: {:?}", row(&m, id).status_text);
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!((ask.id, ask.name.as_str()), (id, "photos.zip"));
}

#[test]
fn a_server_without_ranges_or_a_file_that_isnt_a_zip_isnt_listed() {
    let zip = photos();
    let size = zip.len() as u64;
    let mut whole = MockFile::new(zip);
    whole.ranges = false;
    let (_rt, s) = served("/photos.zip", whole);
    s.put("/notes.zip", MockFile::new(pattern(100_000, 9)));
    let dir = folder("unlisted");
    let m = Manager::open(&dir).unwrap();
    assert_eq!(m.list_zip(&s.url("/photos.zip"), size), Err(Unlisted::WholeOnly));
    assert_eq!(m.list_zip(&s.url("/notes.zip"), 100_000), Err(Unlisted::Unreadable));
    assert_eq!(m.list_zip("ftp://example.com/a.zip", 100), Err(Unlisted::Unreadable));
    // A whole zip added as before is no pick: its name has no count.
    let id = m.add(NewDownload { url: s.url("/photos.zip"), folder: dir.join("files"), connections: 1, connections_per_server: 1, start: false, ..Default::default() });
    assert_eq!(row(&m, id).name, "photos.zip");
}
