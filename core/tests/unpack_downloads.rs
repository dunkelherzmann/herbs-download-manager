//! Unpacking finished downloads (SPECIFICATION.md Part I §20 with S27 and S28): the list unpacks a finished archive
//! when S27 is on and by hand whatever it is, says each step on the row, asks for a password at most three times,
//! waits for a split archive's parts, and starts again at launch an unpack the app quit in. A torrent's archives stay
//! where it shares them, and an archive whose entries were left out stays too.

mod common;

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use hd_core::addflow::{AddSession, PendingLink, Step};
use hd_core::manager::{Manager, NewDownload, PasswordAsk, Row, Status};
use hd_core::unpack::Then;
use hd_mock::{MockFile, MockServer};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(hd_core::test_crate_dir().join("tests/fixtures/unpack").join(name)).unwrap()
}

/// A server with these fixtures, each at "/<name>".
fn server(names: &[&str]) -> (tokio::runtime::Runtime, MockServer) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    for n in names {
        s.put(&format!("/{n}"), MockFile::new(fixture(n)));
    }
    (rt, s)
}

fn folder(label: &str) -> common::Scratch {
    let dir = common::Scratch::new(&format!("unpack-downloads-{label}"));
    std::fs::create_dir_all(dir.join("files")).unwrap();
    dir
}

/// The list, with S27 and S28 set and "the Trash" a folder of the test's own.
fn open(dir: &Path, on: bool, then: Then) -> Manager {
    let m = common::unsorted(dir);
    m.use_trash_folder(&dir.join("Trash"));
    let mut s = m.settings();
    s.unpack.on = on;
    s.unpack.then = then;
    m.set_settings(s);
    m
}

fn add(m: &Manager, s: &MockServer, dir: &Path, name: &str, start: bool) -> u64 {
    m.add(NewDownload { url: s.url(&format!("/{name}")), folder: dir.join("files"), connections: 2, connections_per_server: 32, retries: 2, start, ..Default::default() })
}

fn row(m: &Manager, id: u64) -> Row {
    m.rows().into_iter().find(|r| r.id == id).unwrap()
}

/// Waits until the row's text is `text`.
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

fn wait_finished(m: &Manager, id: u64) {
    let until = Instant::now() + Duration::from_secs(30);
    while row(m, id).status != Status::Finished {
        assert!(Instant::now() < until, "still {:?}", row(m, id).status);
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn wait_ask(m: &Manager) -> PasswordAsk {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(a) = m.password_asks().into_iter().next()
            && !m.unpacking()
        {
            return a;
        }
        assert!(Instant::now() < until, "no password asked for");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn read(path: PathBuf) -> String {
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn s27_unpacks_a_finished_archive_and_s28_sends_it_to_the_trash() {
    let (_rt, s) = server(&["album.zip", "loose.tar"]);
    let dir = folder("s27-s28");
    let m = open(&dir, true, Then::Trash);
    let id = add(&m, &s, &dir, "album.zip", true);
    // A single folder at the archive's top moves out as it is; the archive goes to the Trash.
    let r = wait_text(&m, id, "Finished · unpacked into Album");
    assert_eq!(r.unpacked.as_deref(), Some(dir.join("files/Album").as_path()));
    assert_eq!(read(dir.join("files/Album/hello.txt")), "hello from the archive\n");
    assert!(!dir.join("files/album.zip").exists() && dir.join("Trash/album.zip").exists());
    assert!(!m.can_unpack(id), "an archive in the Trash can't be unpacked again");
    // The row's text stays after a restart of the app.
    drop(m);
    let m = open(&dir, true, Then::Stays);
    assert_eq!(row(&m, id).status_text, "Finished · unpacked into Album");
    // With S28 at Stays the archive stays; loose files go into a folder named after it.
    let tar = add(&m, &s, &dir, "loose.tar", true);
    wait_text(&m, tar, "Finished · unpacked into loose");
    assert!(dir.join("files/loose.tar").exists());
    assert_eq!(read(dir.join("files/loose/hello.txt")), "hello from the archive\n");
}

#[test]
fn on_android_s28_sends_the_archive_to_the_apps_own_trash() {
    let dir = folder("app-trash");
    let (_rt, s) = server(&["album.zip"]);
    let m = open(&dir, true, Then::Trash);
    m.use_app_trash(&dir.join("AppTrash"));
    let id = add(&m, &s, &dir, "album.zip", true);
    wait_text(&m, id, "Finished · unpacked into Album");
    assert!(!dir.join("files/album.zip").exists());
    assert_eq!(m.trash_items().iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["album.zip"], "Restore can put it back");
    assert!(!dir.join("Trash").exists(), "not the system's Trash");
}

#[test]
fn with_s27_off_nothing_unpacks_until_unpack_is_asked_for() {
    let (_rt, s) = server(&["album.7z", "album.tar.gz"]);
    let dir = folder("by-hand");
    let m = open(&dir, false, Then::Trash);
    let id = add(&m, &s, &dir, "album.7z", true);
    wait_finished(&m, id);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(row(&m, id).status_text, "Finished");
    assert!(!dir.join("files/Album").exists());
    assert!(m.can_unpack(id));
    m.unpack(&[id]);
    wait_text(&m, id, "Finished · unpacked into Album");
    assert_eq!(read(dir.join("files/Album/hello.txt")), "hello from the archive\n");
    // S28 is dimmed while S27 is off: the archive stays.
    assert!(dir.join("files/album.7z").exists());
    // Another one of the same name goes beside the first.
    let other = add(&m, &s, &dir, "album.tar.gz", true);
    wait_finished(&m, other);
    m.unpack(&[other]);
    wait_text(&m, other, "Finished · unpacked into Album 2");
    // A file that isn't an archive has no Unpack.
    s.put("/note.txt", MockFile::new(b"not an archive".to_vec()));
    let note = add(&m, &s, &dir, "note.txt", true);
    wait_finished(&m, note);
    assert!(!m.can_unpack(note));
    m.unpack(&[note]);
    assert_eq!(row(&m, note).status_text, "Finished");
}

#[test]
fn a_locked_archive_asks_for_its_password_at_most_three_times() {
    let (_rt, s) = server(&["locked-aes.zip", "locked-zipcrypto.zip"]);
    let dir = folder("password");
    let m = open(&dir, true, Then::Stays);
    let id = add(&m, &s, &dir, "locked-aes.zip", true);
    let ask = wait_ask(&m);
    assert_eq!(ask, PasswordAsk { id, name: "locked-aes.zip".into(), wrong: false, tries_left: 3 });
    assert_eq!(row(&m, id).status_text, "locked-aes.zip needs a password");
    assert!(!row(&m, id).unpack_failed, "a password being asked for isn't a failure (Android's row stays its colour)");
    // Two wrong ones say how many tries are left; the right one unpacks it.
    m.answer_password(id, Some("wrong".into()));
    assert_eq!(wait_ask(&m), PasswordAsk { id, name: "locked-aes.zip".into(), wrong: true, tries_left: 2 });
    m.answer_password(id, Some("still wrong".into()));
    assert_eq!(wait_ask(&m).tries_left, 1);
    m.answer_password(id, Some("secret".into()));
    wait_text(&m, id, "Finished · unpacked into Album");
    assert!(!row(&m, id).unpack_failed);
    assert!(m.detail(id).unwrap().row.unpacked.is_some_and(|f| f.ends_with("Album")), "the download's own view says where it went too");
    assert!(m.password_asks().is_empty());
    assert_eq!(read(dir.join("files/Album/hello.txt")), "hello from the archive\n");

    // Three wrong ones leave it packed, and Skip does too; Unpack from its menu asks again.
    let other = add(&m, &s, &dir, "locked-zipcrypto.zip", true);
    wait_ask(&m);
    for _ in 0..3 {
        m.answer_password(other, Some("nope".into()));
        let until = Instant::now() + Duration::from_secs(30);
        while m.unpacking() || (m.password_asks().is_empty() && row(&m, other).status_text != "Wrong password") {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    assert!(m.password_asks().is_empty());
    assert_eq!(row(&m, other).status_text, "Wrong password");
    assert!(row(&m, other).unpack_failed, "a failed unpack is marked, for Android's red row");
    m.unpack(&[other]);
    assert_eq!(wait_ask(&m).tries_left, 3);
    m.answer_password(other, None);
    assert_eq!(row(&m, other).status_text, "Finished");
    assert!(!row(&m, other).unpack_failed);
    assert!(m.password_asks().is_empty());
    assert!(!dir.join("files/Album 2").exists());
}

#[test]
fn two_archives_asked_at_once_keep_each_its_own_ask() {
    // A wrong password asks that archive again, Skip ends its ask: the other archive's ask stays either way.
    let (_rt, s) = server(&["locked-aes.zip", "locked-zipcrypto.zip"]);
    let dir = folder("two-asks");
    let m = open(&dir, true, Then::Stays);
    let aes = add(&m, &s, &dir, "locked-aes.zip", true);
    let zc = add(&m, &s, &dir, "locked-zipcrypto.zip", true);
    let until = Instant::now() + Duration::from_secs(30);
    while m.password_asks().len() < 2 || m.unpacking() {
        assert!(Instant::now() < until, "both archives ask: {:?}", m.password_asks());
        std::thread::sleep(Duration::from_millis(20));
    }
    m.answer_password(aes, Some("wrong".into()));
    let until = Instant::now() + Duration::from_secs(30);
    while !m.password_asks().iter().any(|a| a.id == aes && a.wrong) || m.unpacking() {
        assert!(Instant::now() < until, "asked again after a wrong one: {:?}", m.password_asks());
        std::thread::sleep(Duration::from_millis(20));
    }
    let ids = |m: &Manager| { let mut v: Vec<u64> = m.password_asks().iter().map(|a| a.id).collect(); v.sort(); v };
    let mut both = vec![aes, zc];
    both.sort();
    assert_eq!(ids(&m), both, "a wrong password asks again and keeps the other ask");
    m.answer_password(aes, None);
    assert_eq!(ids(&m), vec![zc], "Skip ends only its own ask");
    m.answer_password(zc, None);
    assert!(m.password_asks().is_empty());
}

#[test]
fn a_password_asked_for_or_being_tried_never_reads_as_failed() {
    // Android posts one failure notice when a row first reads as failed: between an answer and its try, and between
    // a wrong try's end and the next ask, the row must not read so, or a notice comes before the last try.
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
    let (_rt, s) = server(&["locked-zipcrypto.zip"]);
    let dir = folder("asked");
    let m = open(&dir, true, Then::Stays);
    let id = add(&m, &s, &dir, "locked-zipcrypto.zip", true);
    let (stop, tries, failed_after) = (AtomicBool::new(false), AtomicUsize::new(0), std::sync::Mutex::new(Vec::new()));
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !stop.load(SeqCst) {
                let n = tries.load(SeqCst);
                if row(&m, id).unpack_failed {
                    failed_after.lock().unwrap().push(n);
                }
            }
        });
        wait_ask(&m);
        for n in 1..=3 {
            tries.store(n, SeqCst);
            m.answer_password(id, Some("nope".into()));
            let until = Instant::now() + Duration::from_secs(30);
            while m.unpacking() || (m.password_asks().is_empty() && row(&m, id).status_text != "Wrong password") {
                assert!(Instant::now() < until);
                std::thread::yield_now();
            }
        }
        std::thread::sleep(Duration::from_millis(100));
        stop.store(true, SeqCst);
    });
    let seen = failed_after.into_inner().unwrap();
    assert!(!seen.is_empty(), "the third wrong password leaves it failed");
    assert!(seen.iter().all(|&n| n == 3), "read as failed after tries {seen:?}, before the last one ended");
}

/// A locked 7z cut in two, both parts downloaded, its password asked for: the server, the folder, the manager, the
/// two parts' ids and the ask.
fn locked_split(label: &str) -> (tokio::runtime::Runtime, MockServer, common::Scratch, Manager, u64, u64, PasswordAsk) {
    let mut w = sevenz_rust2::ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    w.set_content_methods(vec![
        sevenz_rust2::encoder_options::AesEncoderOptions::new("secret".into()).into(),
        sevenz_rust2::EncoderConfiguration::new(sevenz_rust2::EncoderMethod::LZMA2),
    ]);
    w.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file("inside.txt"), Some(vec![7u8; 4000].as_slice())).unwrap();
    let whole = w.finish().unwrap().into_inner();
    let (one_bytes, two_bytes) = whole.split_at(whole.len() / 2);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    s.put("/sealed.7z.001", MockFile::new(one_bytes.to_vec()));
    s.put("/sealed.7z.002", MockFile::new(two_bytes.to_vec()));
    let dir = folder(label);
    let m = open(&dir, true, Then::Stays);
    let two = add(&m, &s, &dir, "sealed.7z.002", false);
    let one = add(&m, &s, &dir, "sealed.7z.001", true);
    wait_text(&m, one, "Waiting for part 2");
    m.resume(&[two]);
    let ask = wait_ask(&m);
    (rt, s, dir, m, one, two, ask)
}

#[test]
fn every_part_of_a_locked_split_archive_reads_as_asked_not_failed() {
    // The ask is the first part's, but every part's row shows "needs a password", and none of them may read as
    // failed (Android would turn it red and post a failure notice).
    let (_rt, _s, _dir, m, one, two, ask) = locked_split("split-locked");
    for id in [one, two] {
        let r = wait_text(&m, id, &format!("{} needs a password", ask.name));
        assert!(!r.unpack_failed, "part {id} reads as failed while its password is asked for");
    }
    // Skip leaves every part packed, and none of them failed.
    m.answer_password(ask.id, None);
    for id in [one, two] {
        let r = wait_text(&m, id, "Finished");
        assert!(!r.unpack_failed, "part {id} reads as failed after Skip");
    }
}

#[test]
fn a_password_given_for_a_split_archive_that_has_gone_leaves_no_part_unpacking() {
    let (_rt, _s, dir, m, one, two, ask) = locked_split("split-gone");
    for n in ["001", "002"] {
        std::fs::remove_file(dir.join(format!("files/sealed.7z.{n}"))).unwrap();
    }
    m.answer_password(ask.id, Some("secret".into()));
    for id in [one, two] {
        wait_text(&m, id, "Finished");
    }
}

#[test]
fn a_split_archive_waits_for_its_parts_then_unpacks_once() {
    let (_rt, s) = server(&["big.7z.001", "big.7z.002", "big.7z.003"]);
    let dir = folder("split");
    let m = open(&dir, true, Then::Stays);
    // Parts 2 and 3 are in the list, not downloaded yet: the set waits for them.
    let three = add(&m, &s, &dir, "big.7z.003", false);
    let two = add(&m, &s, &dir, "big.7z.002", false);
    let one = add(&m, &s, &dir, "big.7z.001", true);
    wait_text(&m, one, "Waiting for parts 2 and 3");
    m.resume(&[two]);
    wait_text(&m, two, "Waiting for part 3");
    assert_eq!(row(&m, one).status_text, "Waiting for part 3");
    m.resume(&[three]);
    for id in [one, two, three] {
        wait_text(&m, id, "Finished · unpacked into Big");
    }
    assert_eq!(read(dir.join("files/Big/end.txt")), "last\n");
    assert!(!dir.join("files/Big 2").exists(), "unpacked once");
}

#[test]
fn an_unpack_the_app_quit_in_starts_again_at_launch() {
    let (_rt, s) = server(&["album.tar.xz"]);
    let dir = folder("relaunch");
    let m = open(&dir, false, Then::Stays);
    let id = add(&m, &s, &dir, "album.tar.xz", true);
    wait_finished(&m, id);
    drop(m);
    // As the app leaves it when it quits midway: the row saved as unpacking, half of it in the hidden folder.
    let list = dir.join("downloads.json");
    let mut entries: serde_json::Value = serde_json::from_slice(&std::fs::read(&list).unwrap()).unwrap();
    entries[0]["unpack"] = serde_json::json!("running");
    std::fs::write(&list, serde_json::to_vec(&entries).unwrap()).unwrap();
    std::fs::create_dir_all(dir.join("files/.album.unpacking/Album")).unwrap();
    let m = open(&dir, false, Then::Stays);
    wait_text(&m, id, "Finished · unpacked into Album");
    assert!(!dir.join("files/.album.unpacking").exists(), "the half-done folder is gone");
    assert!(!dir.join("files/Album 2").exists());
}

#[test]
fn restart_forgets_what_the_unpack_said() {
    let (_rt, s) = server(&["loose.zip"]);
    let dir = folder("restart");
    let m = open(&dir, true, Then::Stays);
    let id = add(&m, &s, &dir, "loose.zip", true);
    wait_text(&m, id, "Finished · unpacked into loose");
    let mut settings = m.settings();
    settings.unpack.on = false;
    m.set_settings(settings);
    m.restart(&[id]);
    wait_finished(&m, id);
    assert_eq!(row(&m, id).status_text, "Finished");
    assert_eq!(row(&m, id).unpacked, None);
}

#[test]
fn a_wrong_password_skipped_past_isnt_tried_again_by_unpack() {
    let (_rt, s) = server(&["locked-aes.zip"]);
    let dir = folder("skip-wrong");
    let m = open(&dir, true, Then::Stays);
    let id = add(&m, &s, &dir, "locked-aes.zip", true);
    wait_ask(&m);
    m.answer_password(id, Some("wrong".into()));
    assert!(wait_ask(&m).wrong);
    m.answer_password(id, None);
    // Unpack asks afresh: no wrong password said, every try left.
    m.unpack(&[id]);
    assert_eq!(wait_ask(&m), PasswordAsk { id, name: "locked-aes.zip".into(), wrong: false, tries_left: 3 });
}

#[test]
fn restart_after_a_password_worked_asks_again_with_every_try() {
    let (_rt, s) = server(&["locked-aes.zip"]);
    let dir = folder("restart-password");
    let m = open(&dir, true, Then::Stays);
    let id = add(&m, &s, &dir, "locked-aes.zip", true);
    wait_ask(&m);
    m.answer_password(id, Some("wrong".into()));
    wait_ask(&m);
    m.answer_password(id, Some("still wrong".into()));
    wait_ask(&m);
    m.answer_password(id, Some("secret".into()));
    wait_text(&m, id, "Finished · unpacked into Album");
    // The file downloaded again is asked for afresh: the old password isn't used and no wrong tries are counted.
    m.restart(&[id]);
    assert_eq!(wait_ask(&m), PasswordAsk { id, name: "locked-aes.zip".into(), wrong: false, tries_left: 3 });
    assert!(!dir.join("files/Album 2").exists(), "not unpacked with the old password");
}

/// Turns finished download `id` of the list in `dir` into a finished torrent whose files are at `dest` (a file for a
/// torrent of one file, a folder for one of several), as the torrent engine leaves one. The list must be closed.
fn as_torrent(dir: &Path, id: u64, dest: &Path) {
    let list = dir.join("downloads.json");
    let mut entries: serde_json::Value = serde_json::from_slice(&std::fs::read(&list).unwrap()).unwrap();
    let e = entries.as_array_mut().unwrap().iter_mut().find(|e| e["id"] == id).unwrap();
    assert_eq!(e["status"], "Finished");
    e["torrent"] = serde_json::json!({ "existing": true });
    e["dest"] = serde_json::json!(dest);
    std::fs::write(&list, serde_json::to_vec(&entries).unwrap()).unwrap();
}

/// Downloads `name` with S27 off and closes the list: a finished file to make a torrent of.
fn finished(s: &MockServer, dir: &Path, name: &str) -> u64 {
    let m = open(dir, false, Then::Stays);
    let id = add(&m, s, dir, name, true);
    wait_finished(&m, id);
    id
}

#[test]
fn a_torrent_of_one_locked_file_asks_for_its_password_and_keeps_its_archive() {
    let (_rt, s) = server(&["locked-aes.zip"]);
    let dir = folder("torrent-one-file");
    let id = finished(&s, &dir, "locked-aes.zip");
    as_torrent(&dir, id, &dir.join("files/locked-aes.zip"));
    let m = open(&dir, true, Then::Trash);
    assert!(m.can_unpack(id));
    m.unpack(&[id]);
    assert_eq!(wait_ask(&m), PasswordAsk { id, name: "locked-aes.zip".into(), wrong: false, tries_left: 3 });
    m.answer_password(id, Some("secret".into()));
    wait_text(&m, id, "Finished · unpacked into Album");
    assert_eq!(read(dir.join("files/Album/hello.txt")), "hello from the archive\n");
    // S28 leaves a torrent's archive: the torrent shares it.
    assert!(dir.join("files/locked-aes.zip").exists() && !dir.join("Trash").exists());
}

#[test]
fn a_torrents_folder_offers_unpack_while_it_holds_an_archive_and_unpacks_them_all_without_a_password() {
    let (_rt, s) = server(&["album.zip", "loose.7z", "locked-aes.zip"]);
    let dir = folder("torrent-folder");
    let id = finished(&s, &dir, "album.zip");
    let files = dir.join("files/TEST torrent");
    std::fs::create_dir_all(files.join("Sub")).unwrap();
    std::fs::write(files.join("notes.txt"), "not an archive").unwrap();
    as_torrent(&dir, id, &files);
    let m = open(&dir, true, Then::Trash);
    assert!(!m.can_unpack(id), "no archive among its files");
    // Its menu doesn't walk the folder each time it draws: an archive added deep inside is seen only once the folder
    // itself changes.
    std::fs::write(files.join("Sub/album.zip"), fixture("album.zip")).unwrap();
    assert!(!m.can_unpack(id), "the answer is remembered");
    std::fs::write(files.join("loose.7z"), fixture("loose.7z")).unwrap();
    std::fs::write(files.join("locked.zip"), fixture("locked-aes.zip")).unwrap();
    assert!(m.can_unpack(id), "asked again once the folder changed");
    // Each archive unpacks beside itself; a locked one among several files fails without asking, and all stay.
    m.unpack(&[id]);
    wait_text(&m, id, "locked.zip needs a password");
    assert!(m.password_asks().is_empty(), "a torrent of several files asks for no password");
    assert_eq!(read(files.join("Sub/Album/hello.txt")), "hello from the archive\n");
    assert_eq!(read(files.join("loose/hello.txt")), "hello from the archive\n");
    for kept in ["Sub/album.zip", "loose.7z", "locked.zip"] {
        assert!(files.join(kept).exists(), "{kept} went, though the torrent shares it");
    }
}

#[test]
fn a_split_archive_started_from_two_parts_at_once_unpacks_once() {
    let (_rt, s) = server(&["big.7z.001", "big.7z.002", "big.7z.003"]);
    let dir = folder("split-twice");
    let m = open(&dir, false, Then::Stays);
    let parts = ["big.7z.001", "big.7z.002", "big.7z.003"].map(|n| add(&m, &s, &dir, n, true));
    for id in parts {
        wait_finished(&m, id);
    }
    m.unpack(&[parts[0], parts[1]]);
    for id in parts {
        wait_text(&m, id, "Finished · unpacked into Big");
    }
    assert_eq!(read(dir.join("files/Big/end.txt")), "last\n");
    assert!(!dir.join("files/Big 2").exists(), "unpacked once");
}

/// A zip of Album/hello.txt and a link beside it, which unpacking leaves out.
fn zip_with_a_link() -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    w.start_file("Album/hello.txt", options).unwrap();
    w.write_all(b"hello from the archive\n").unwrap();
    w.add_symlink("Album/link.txt", "hello.txt", options).unwrap();
    w.finish().unwrap().into_inner()
}

#[test]
fn s28_leaves_an_archive_whose_entries_were_left_out() {
    let (_rt, s) = server(&["album.zip"]);
    s.put("/linked.zip", MockFile::new(zip_with_a_link()));
    let dir = folder("left-out");
    let m = open(&dir, true, Then::Trash);
    let id = add(&m, &s, &dir, "linked.zip", true);
    wait_text(&m, id, "Finished · unpacked into Album");
    assert_eq!(read(dir.join("files/Album/hello.txt")), "hello from the archive\n");
    assert!(!dir.join("files/Album/link.txt").exists(), "a link is never made");
    // The link lives only in the archive: it stays.
    assert!(dir.join("files/linked.zip").exists() && !dir.join("Trash/linked.zip").exists());
    // One with nothing left out goes, as before.
    let whole = add(&m, &s, &dir, "album.zip", true);
    wait_text(&m, whole, "Finished · unpacked into Album 2");
    assert!(dir.join("Trash/album.zip").exists());
}

#[test]
fn files_picked_from_a_zip_online_move_only_their_own_row() {
    let (_rt, s) = server(&["loose.tar"]);
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for name in ["photos/a.txt", "photos/b.txt"] {
        w.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(name.as_bytes()).unwrap();
    }
    let zip = w.finish().unwrap().into_inner();
    let size = zip.len() as u64;
    s.put("/photos.zip", MockFile::new(zip));
    let dir = folder("picked-row");
    let m = open(&dir, false, Then::Stays);
    // A finished download above it in the list.
    let other = add(&m, &s, &dir, "loose.tar", true);
    wait_finished(&m, other);
    let l = m.list_zip(&s.url("/photos.zip"), size).unwrap();
    let link = PendingLink { url: s.url("/photos.zip"), name: Some("photos.zip".into()), size: Some(size), zip: Some(l.pick(&[1])), ..Default::default() };
    let mut session = AddSession::new(&m, vec![link], &dir.join("files"), 4, true);
    assert!(matches!(session.step(&m), Step::Done(_)));
    let id = m.rows().into_iter().map(|r| r.id).max().unwrap();
    let r = wait_text(&m, id, "Finished · unpacked into photos");
    assert_eq!(r.path.as_deref(), Some(dir.join("files/photos").as_path()), "the row points at the picked files");
    assert_eq!(row(&m, other).path.as_deref(), Some(dir.join("files/loose.tar").as_path()), "the other row is left alone");
}

#[test]
fn a_download_not_finished_offers_no_unpack_though_its_archive_is_there() {
    let (_rt, s) = server(&["album.zip"]);
    let dir = folder("not-finished");
    let id = finished(&s, &dir, "album.zip");
    // As a finished download put back in the queue leaves it: its file whole on the disk, the row not finished.
    let list = dir.join("downloads.json");
    let mut entries: serde_json::Value = serde_json::from_slice(&std::fs::read(&list).unwrap()).unwrap();
    entries[0]["status"] = serde_json::json!("Paused");
    std::fs::write(&list, serde_json::to_vec(&entries).unwrap()).unwrap();
    let m = open(&dir, false, Then::Stays);
    assert!(dir.join("files/album.zip").is_file());
    assert!(!m.can_unpack(id));
}
