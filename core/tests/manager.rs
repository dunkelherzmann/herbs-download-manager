//! The download list (SPECIFICATION.md §2.2, §10) against the local test server.

mod common;

use std::time::{Duration, Instant};

use hd_core::manager::{Added, Clash, Manager, NewDownload, Plan, Status};
use hd_core::media::StreamChoice;
use hd_mock::{MockFile, MockServer, pattern};

const MIB: usize = 1024 * 1024;

/// The test's own folder (with `files` in it for downloads), removed when the test ends.
fn folder(name: &str) -> common::Scratch {
    let dir = common::Scratch::new(&format!("manager-{name}"));
    std::fs::create_dir_all(dir.join("files")).unwrap();
    dir
}

/// A test server on its own runtime, so the manager's runtime is never dropped inside another one.
fn server(data: &[u8], rate: Option<u64>) -> (tokio::runtime::Runtime, MockServer) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut f = MockFile::new(data.to_vec());
    f.rate = rate;
    s.put("/f.bin", f);
    (rt, s)
}

fn new(url: String, dir: &std::path::Path, start: bool) -> NewDownload {
    NewDownload { url, folder: dir.join("files"), connections: 4, connections_per_server: 32, retries: 2, start, ..Default::default() }
}

fn wait(m: &Manager, id: u64, what: impl Fn(&Status) -> bool) -> Status {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let status = m.rows().into_iter().find(|r| r.id == id).unwrap().status;
        if what(&status) {
            return status;
        }
        assert!(Instant::now() < until, "still {status:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_download_runs_to_the_end_and_is_remembered() {
    let data = pattern(3 * MIB, 1);
    let (_rt, s) = server(&data, None);
    let dir = folder("finish");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, id, |s| *s == Status::Finished);
    let row = m.rows().remove(0);
    assert_eq!(row.name, "f.bin");
    assert_eq!(row.status_text, "Finished");
    assert_eq!(row.size, Some(data.len() as u64));
    assert!(row.finished.is_some());
    assert_eq!(std::fs::read(row.path.unwrap()).unwrap(), data);
    drop(m);
    let again = Manager::open(&dir).unwrap();
    assert_eq!(again.rows().len(), 1);
    assert_eq!(again.rows()[0].status, Status::Finished);
}

#[test]
fn a_download_added_without_starting_waits() {
    let dir = folder("waits");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new("http://127.0.0.1:9/never.zip".into(), &dir, false));
    let row = m.rows().remove(0);
    assert_eq!((row.id, row.status, row.name.as_str()), (id, Status::Waiting, "never.zip"));
    assert_eq!(row.sources_known, 1);
    // Never run: no connections used, none of its one source.
    assert_eq!((row.connections_text.as_str(), row.mirrors_text.as_str()), ("", "0 of 1"));
}

#[test]
fn pause_keeps_the_bytes_and_resume_finishes() {
    let data = pattern(8 * MIB, 2);
    let (_rt, s) = server(&data, Some(MIB as u64));
    let dir = folder("pause");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, id, |s| *s == Status::Downloading);
    let row = m.rows().remove(0);
    assert!(row.resumable);
    assert!(row.status_text.starts_with("Downloading "), "{}", row.status_text);
    assert_eq!(row.allowed_connections, 4);
    std::thread::sleep(Duration::from_millis(600));
    // While it runs, the columns are live: "connections now / allowed", "sources in use / known".
    let live = m.rows().remove(0);
    assert_eq!(live.connections_text, format!("{} / 4", live.active_connections));
    assert!(live.active_connections >= 1, "{}", live.connections_text);
    assert_eq!(live.mirrors_text, "1 / 1");
    m.pause(&[id]);
    wait(&m, id, |s| *s == Status::Paused);
    let paused = m.rows().remove(0);
    assert!(paused.downloaded > 0 && paused.status_text.starts_with("Paused "));
    // Stopped, they show what it used: the most connections at once, and the sources that gave data.
    let most: u32 = paused.connections_text.parse().expect("a number of connections");
    assert!((1..=4).contains(&most), "{}", paused.connections_text);
    assert_eq!((paused.mirrors_text.as_str(), paused.connections_sort), ("1 of 1", most));
    s.update("/f.bin", |f| f.rate = None);
    m.resume(&[id]);
    wait(&m, id, |s| *s == Status::Finished);
    assert_eq!(std::fs::read(m.rows()[0].path.clone().unwrap()).unwrap(), data);
    let done = m.rows().remove(0);
    assert!(done.connections_text.parse::<u32>().unwrap() >= most, "the most over both runs");
    assert_eq!(done.mirrors_text, "1 of 1");
    // Kept in the list: the same after the app starts again.
    drop(m);
    let again = Manager::open(&dir).unwrap();
    assert_eq!(again.rows()[0].connections_text, done.connections_text);
}

#[test]
fn downloads_running_at_quit_come_back_paused() {
    let data = pattern(8 * MIB, 3);
    let (_rt, s) = server(&data, Some(MIB as u64));
    let dir = folder("quit");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, id, |s| *s == Status::Downloading);
    std::thread::sleep(Duration::from_millis(300));
    // What a crash leaves: the list saved as running.
    let text = std::fs::read_to_string(dir.join("downloads.json")).unwrap().replace("\"Connecting\"", "\"Downloading\"");
    m.pause_all();
    assert!(m.wait_idle(Duration::from_secs(10)));
    drop(m);
    std::fs::write(dir.join("downloads.json"), text).unwrap();
    let again = Manager::open(&dir).unwrap();
    assert_eq!(again.rows()[0].status, Status::Paused);
    assert_eq!(again.rows()[0].size, Some(data.len() as u64), "numbers come from the saved state");
    assert!(again.rows()[0].downloaded > 0);
    s.update("/f.bin", |f| f.rate = None);
    again.resume(&[id]);
    wait(&again, id, |s| *s == Status::Finished);
    assert_eq!(std::fs::read(again.rows()[0].path.clone().unwrap()).unwrap(), data);
}

#[test]
fn delete_removes_the_entry_and_optionally_sends_the_file_to_the_trash() {
    let data = pattern(MIB, 4);
    let (_rt, s) = server(&data, None);
    let dir = folder("delete");
    let m = Manager::open(&dir).unwrap();
    m.use_trash_folder(&dir.join("Trash"));
    let a = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, a, |s| *s == Status::Finished);
    let b = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, b, |s| *s == Status::Finished);
    let rows = m.rows();
    assert_eq!(rows[0].id, b, "newest first");
    let (pa, pb) = (rows[1].path.clone().unwrap(), rows[0].path.clone().unwrap());
    assert_ne!(pa, pb);
    assert!(m.remove(&[a], false).is_empty());
    assert!(pa.exists());
    // Deleting the file sends it to the Trash: gone from the folder, whole in the Trash.
    assert!(m.remove(&[b], true).is_empty());
    assert!(!pb.exists());
    assert_eq!(std::fs::read(dir.join("Trash").join(pb.file_name().unwrap())).unwrap(), data);
    assert!(m.rows().is_empty());
}

// A running download deleted with its file: the download first stops writing, then its `.hdpart` goes to the Trash
// whole (on Windows an open file can't be moved, so without the wait it stayed behind as "kept"; reviewer, #89).
#[test]
fn deleting_a_running_download_stops_it_before_its_file_goes_to_the_trash() {
    let data = pattern(8 * MIB, 6);
    let (_rt, s) = server(&data, Some(256 * 1024));
    let dir = folder("delete-running");
    let m = Manager::open(&dir).unwrap();
    m.use_trash_folder(&dir.join("Trash"));
    let id = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, id, |s| *s == Status::Downloading);
    let until = Instant::now() + Duration::from_secs(30);
    while m.rows()[0].downloaded == 0 {
        assert!(Instant::now() < until, "no data came");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(m.remove(&[id], true).is_empty(), "every file went to the Trash");
    let trashed: Vec<_> = std::fs::read_dir(dir.join("Trash")).unwrap().flatten().map(|e| e.path()).collect();
    let part = trashed.iter().find(|p| p.extension().is_some_and(|e| e == "hdpart")).expect("the .hdpart in the Trash");
    let size = std::fs::metadata(part).unwrap().len();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(std::fs::metadata(part).unwrap().len(), size, "nothing writes to the file once it is in the Trash");
    assert!(std::fs::read_dir(dir.join("files")).unwrap().flatten().all(|e| e.path().extension().is_none_or(|x| x != "hdpart")));
}

// Delete Files for Good (his request, 2026-12-04): the files are erased, not sent to the Trash, a running download's
// `.hdpart` too once it has stopped, and Undo brings nothing back.
#[test]
fn deleting_for_good_erases_the_files_and_leaves_nothing_to_undo() {
    let data = pattern(4 * MIB, 7);
    let (_rt, s) = server(&data, None);
    let slow = pattern(8 * MIB, 8);
    s.put("/slow.bin", { let mut f = MockFile::new(slow); f.rate = Some(256 * 1024); f });
    let dir = folder("delete-for-good");
    let m = Manager::open(&dir).unwrap();
    m.use_trash_folder(&dir.join("Trash"));
    let done = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, done, |s| *s == Status::Finished);
    let finished = m.rows()[0].path.clone().unwrap();
    // An earlier Remove from List, whose Undo a delete for good must not leave behind.
    let listed = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, listed, |s| *s == Status::Finished);
    let listed_file = m.rows()[0].path.clone().unwrap();
    assert!(m.remove(&[listed], false).is_empty());
    let running = m.add(new(s.url("/slow.bin"), &dir, true));
    wait(&m, running, |s| *s == Status::Downloading);
    let until = Instant::now() + Duration::from_secs(30);
    while m.rows().iter().find(|r| r.id == running).unwrap().downloaded == 0 {
        assert!(Instant::now() < until, "no data came");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(m.remove_for_good(&[done, running]).is_empty(), "every file erased");
    assert!(!finished.exists());
    assert!(m.rows().is_empty());
    let left: Vec<_> = std::fs::read_dir(dir.join("files")).unwrap().flatten().map(|e| e.path()).collect();
    assert_eq!(left, vec![listed_file], "only the file removed from the list (not deleted) is left");
    assert!(!dir.join("Trash").exists() || std::fs::read_dir(dir.join("Trash")).unwrap().next().is_none(), "nothing in the Trash");
    for id in [done, running] {
        assert!(!dir.join("state").join(format!("{id}.json")).exists(), "no progress file left for {id}");
    }
    assert_eq!(m.undo_remove(), 0, "nothing to bring back");
    assert!(m.rows().is_empty());
}

#[test]
fn restart_discards_the_data_and_downloads_again() {
    let data = pattern(4 * MIB, 5);
    let (_rt, s) = server(&data, None);
    let dir = folder("restart");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, id, |s| *s == Status::Finished);
    let first = m.rows()[0].path.clone().unwrap();
    let before = s.stats("/f.bin").bytes;
    m.restart(&[id]);
    wait(&m, id, |s| *s == Status::Finished);
    let row = m.rows().remove(0);
    assert_eq!(row.path.as_ref(), Some(&first), "the same file name, not a numbered copy");
    assert_eq!(std::fs::read(&first).unwrap(), data);
    assert!(s.stats("/f.bin").bytes - before >= data.len() as u64, "downloaded again");
    // While running: it stops, discards and starts over.
    s.update("/f.bin", |f| f.rate = Some(MIB as u64));
    m.restart(&[id]);
    wait(&m, id, |s| *s == Status::Downloading);
    std::thread::sleep(Duration::from_millis(500));
    m.restart(&[id]);
    std::thread::sleep(Duration::from_millis(300));
    s.update("/f.bin", |f| f.rate = None);
    wait(&m, id, |s| *s == Status::Finished);
    assert_eq!(std::fs::read(m.rows()[0].path.clone().unwrap()).unwrap(), data);
    assert_eq!(std::fs::read_dir(dir.join("files")).unwrap().count(), 1, "no leftovers");
}

#[test]
fn connections_change_while_running_and_are_remembered() {
    let data = pattern(16 * MIB, 6);
    // 64 KiB/s a connection: 16 MiB outlasts the test's 20 s even on 7. At 1 MiB/s it finished within seconds, and on a
    // slow runner the sources list was already empty when the test read it.
    let (_rt, s) = server(&data, Some(64 * 1024));
    let dir = folder("connections");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(s.url("/f.bin"), &dir, true));
    let until = Instant::now() + Duration::from_secs(20);
    while m.rows()[0].active_connections < 4 {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
    m.set_connections(id, 7);
    while m.rows()[0].active_connections < 7 {
        assert!(Instant::now() < until, "{}", m.rows()[0].active_connections);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(m.rows()[0].allowed_connections, 7);
    // The sources list is refreshed on the engine's 1-second tick.
    while !m.rows()[0].live.first().is_some_and(|l| l.ends_with("— 7 connections")) {
        assert!(Instant::now() < until, "{:?}", m.rows()[0].live);
        std::thread::sleep(Duration::from_millis(50));
    }
    m.pause(&[id]);
    wait(&m, id, |s| *s == Status::Paused);
    drop(m);
    let again = Manager::open(&dir).unwrap();
    assert_eq!(again.rows()[0].allowed_connections, 7);
}

/// While auto speed-up holds a download below its ceiling, the row's number is the one in use, so the app's − takes
/// one away from what it uses and + adds one to it (− on 4 of a ceiling of 8 once made it 7).
#[test]
fn the_row_counts_the_connections_auto_speed_up_uses_so_minus_takes_one_away() {
    let data = pattern(16 * MIB, 7);
    let (_rt, s) = server(&data, Some(64 * 1024));
    let dir = folder("auto-row");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(NewDownload { connections: 8, ..new(s.url("/f.bin"), &dir, true) });
    let until = Instant::now() + Duration::from_secs(20);
    while m.rows()[0].active_connections < 4 {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
    let row = m.rows().remove(0);
    assert_eq!((row.allowed_connections, row.connections_text.as_str()), (4, "4 / 4"));
    m.set_connections(id, row.allowed_connections - 1);
    while m.rows()[0].active_connections != 3 {
        assert!(Instant::now() < until, "{}", m.rows()[0].connections_text);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(m.rows()[0].allowed_connections, 3);
    m.pause(&[id]);
    wait(&m, id, |s| *s == Status::Paused);
}

#[test]
fn quitting_pauses_and_the_next_launch_continues() {
    let data = pattern(8 * MIB, 7);
    let (_rt, s) = server(&data, Some(MIB as u64));
    let dir = folder("quit-resume");
    let m = Manager::open(&dir).unwrap();
    let running = m.add(new(s.url("/f.bin"), &dir, true));
    let waiting = m.add(new(s.url("/f.bin"), &dir, false));
    wait(&m, running, |s| *s == Status::Downloading);
    std::thread::sleep(Duration::from_millis(300));
    assert!(m.quit(Duration::from_secs(10)));
    assert_eq!(m.rows().iter().find(|r| r.id == running).unwrap().status, Status::Paused);
    drop(m);
    s.update("/f.bin", |f| f.rate = None);
    let again = Manager::open(&dir).unwrap();
    wait(&again, running, |s| *s == Status::Finished);
    assert_eq!(again.rows().iter().find(|r| r.id == waiting).unwrap().status, Status::Waiting, "only what was running");
    drop(again);
    // Started once: the next launch doesn't start it again.
    let third = Manager::open(&dir).unwrap();
    assert!(!third.any_running());
}

#[test]
fn an_update_pauses_what_runs_holds_the_queue_and_the_next_launch_continues() {
    let data = pattern(8 * MIB, 7);
    let (_rt, s) = server(&data, Some(MIB as u64));
    let dir = folder("update-resume");
    let m = Manager::open(&dir).unwrap();
    let running = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, running, |s| *s == Status::Downloading);
    assert_eq!(m.pause_for_update(), vec![running]);
    wait(&m, running, |s| *s == Status::Paused);
    let waiting = m.add(new(s.url("/f.bin"), &dir, false));
    m.start_queue();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(m.rows().iter().find(|r| r.id == waiting).unwrap().status, Status::Waiting, "nothing new starts while it updates");
    // The update put in place: the app quits and the new copy opens.
    assert!(m.quit(Duration::from_secs(10)));
    drop(m);
    s.update("/f.bin", |f| f.rate = None);
    let again = Manager::open(&dir).unwrap();
    wait(&again, running, |s| *s == Status::Finished);
}

#[test]
fn an_update_that_stops_lets_the_paused_downloads_and_the_queue_go_on() {
    let data = pattern(8 * MIB, 7);
    let (_rt, s) = server(&data, Some(MIB as u64));
    let dir = folder("update-stopped");
    let m = Manager::open(&dir).unwrap();
    let running = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, running, |s| *s == Status::Downloading);
    let paused = m.pause_for_update();
    wait(&m, running, |s| *s == Status::Paused);
    m.resume_after_update(&paused);
    wait(&m, running, |s| *s == Status::Downloading);
    m.pause(&[running]);
    wait(&m, running, |s| *s == Status::Paused);
    drop(m);
    // Paused by hand afterwards: the next launch leaves it paused.
    let again = Manager::open(&dir).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(again.rows()[0].status, Status::Paused);
}

#[test]
fn an_update_that_stops_at_once_lets_the_downloads_go_on_though_their_pause_hadnt_landed() {
    let data = pattern(8 * MIB, 7);
    let (_rt, s) = server(&data, Some(MIB as u64));
    let dir = folder("update-stopped-at-once");
    let m = Manager::open(&dir).unwrap();
    let running = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, running, |s| *s == Status::Downloading);
    // A fast failure (no checksum published): the update stops before the engine has paused.
    let paused = m.pause_for_update();
    m.resume_after_update(&paused);
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(m.rows()[0].status, Status::Downloading, "it goes on once its pause lands");
    assert!(m.any_running());
    m.pause(&[running]);
    wait(&m, running, |s| *s == Status::Paused);
}

#[test]
fn an_update_that_stops_starts_only_what_it_paused() {
    let data = pattern(MIB, 7);
    let (_rt, s) = server(&data, None);
    let dir = folder("update-only-its-own");
    let m = Manager::open(&dir).unwrap();
    let failed = m.add(new(s.url("/later.bin"), &dir, true));
    wait(&m, failed, |s| matches!(s, Status::Failed(_)));
    s.put("/later.bin", MockFile::new(data.clone()));
    // Not one the update paused (it failed on its own): it stays failed.
    m.resume_after_update(&[failed]);
    std::thread::sleep(Duration::from_millis(800));
    assert!(matches!(m.rows()[0].status, Status::Failed(_)), "{:?}", m.rows()[0].status);
}

#[test]
fn a_download_without_ranges_says_it_cant_resume() {
    let data = pattern(8 * MIB, 8);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut f = MockFile::new(data);
    f.ranges = false;
    f.rate = Some(MIB as u64);
    s.put("/f.bin", f);
    let dir = folder("no-ranges");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, id, |s| *s == Status::Downloading);
    assert!(!m.rows()[0].resumable);
    m.pause(&[id]);
    wait(&m, id, |s| *s == Status::Paused);
}

#[test]
fn probing_a_link_gives_its_name_size_and_resume_support() {
    let data = pattern(3 * MIB, 9);
    let (_rt, s) = server(&data, None);
    let mut plain = MockFile::new(data.clone());
    plain.ranges = false;
    s.put("/plain.iso", plain);
    let dir = folder("probe");
    let m = Manager::open(&dir).unwrap();
    let p = m.probe(&s.url("/f.bin")).unwrap();
    assert_eq!((p.name.as_str(), p.size, p.resumable), ("f.bin", Some(data.len() as u64), true));
    let p = m.probe(&s.url("/plain.iso")).unwrap();
    assert_eq!((p.name.as_str(), p.size, p.resumable), ("plain.iso", Some(data.len() as u64), false));
    assert_eq!(m.probe(&s.url("/missing")).unwrap_err(), "404 Not Found");
    assert_eq!(m.probe("not a link").unwrap_err(), "That isn't a web link");
    std::fs::write(dir.join("files/f.bin"), b"x").unwrap();
    assert_eq!(hd_core::manager::free_name(&dir.join("files"), "f.bin"), "f (2).bin");
}

#[test]
fn mirrors_are_added_and_removed_before_during_and_after() {
    let data = pattern(16 * MIB, 10);
    // The first link is slow enough (1 MiB/s over its 4 connections) that it can't finish the file before the mirror
    // is checked and joins, however late a busy runner lets that happen (it did once on GitHub's Windows runner).
    let (_rt, a) = server(&data, Some(MIB as u64 / 4));
    let (_rt2, b) = server(&data, Some(MIB as u64));
    let (_rt3, c) = server(&data, None);
    let dir = folder("mirrors");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(a.url("/f.bin"), &dir, true));
    wait(&m, id, |s| *s == Status::Downloading);
    // M2: added while running, used without a pause; a repeat of the link is ignored.
    assert_eq!(m.add_mirrors(id, &[b.url("/f.bin"), a.url("/f.bin")]), 1);
    let until = Instant::now() + Duration::from_secs(20);
    while b.stats("/f.bin").bytes < MIB as u64 {
        assert!(Instant::now() < until, "the mirror sent {} bytes; the download is {:?}, its sources {:?}", b.stats("/f.bin").bytes, m.rows()[0].status, m.detail(id).map(|d| d.sources));
        std::thread::sleep(Duration::from_millis(20));
    }
    let d = m.detail(id).unwrap();
    assert_eq!(d.sources.len(), 2);
    assert!(!d.segments.is_empty());
    m.pause(&[id]);
    wait(&m, id, |s| *s == Status::Paused);
    // Stopped: the saved state gives the detail; M3 adds c; Remove drops b; the original stays.
    let d = m.detail(id).unwrap();
    assert!(d.connections.is_empty() && !d.segments.is_empty());
    assert_eq!(m.add_mirrors(id, &[c.url("/f.bin")]), 1);
    m.remove_source(id, &b.url("/f.bin"));
    m.remove_source(id, &a.url("/f.bin"));
    m.set_source_enabled(id, &a.url("/f.bin"), false);
    let urls: Vec<(String, bool)> = m.detail(id).unwrap().sources.into_iter().map(|s| (s.url, s.enabled)).collect();
    assert_eq!(urls, vec![(a.url("/f.bin"), false), (c.url("/f.bin"), true)]);
    // Bytes already in flight at the pause may still be counted; new requests would not be.
    std::thread::sleep(Duration::from_millis(300));
    let before = b.stats("/f.bin").requests;
    m.resume(&[id]);
    wait(&m, id, |s| *s == Status::Finished);
    assert_eq!(std::fs::read(m.rows()[0].path.clone().unwrap()).unwrap(), data);
    assert_eq!(b.stats("/f.bin").requests, before, "the removed mirror isn't asked again");
    let finished = m.detail(id).unwrap();
    assert_eq!(finished.segments.len(), 1);
}

fn running(m: &Manager) -> usize {
    m.rows().iter().filter(|r| r.status.is_running()).count()
}

#[test]
fn the_queue_runs_waiting_downloads_a_few_at_a_time_oldest_first() {
    let data = pattern(2 * MIB, 7);
    let (_rt, s) = server(&data, Some(4 * MIB as u64));
    let dir = folder("queue");
    let m = Manager::open(&dir).unwrap();
    m.set_downloads_at_once(2);
    let ids: Vec<u64> = (0..4).map(|_| m.add(new(s.url("/f.bin"), &dir, false))).collect();
    assert_eq!(running(&m), 0, "nothing starts while the queue is stopped");
    m.start_queue();
    assert!(m.queue_running());
    let rows = m.rows();
    let started: Vec<u64> = rows.iter().filter(|r| r.status.is_running()).map(|r| r.id).collect();
    assert_eq!(started.len(), 2);
    assert!(started.contains(&ids[0]) && started.contains(&ids[1]), "oldest first: {started:?}");
    let until = Instant::now() + Duration::from_secs(30);
    while m.rows().iter().any(|r| r.status != Status::Finished) {
        assert!(running(&m) <= 2, "never more than Simultaneous downloads");
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(10));
    }
    // A download added while the queue runs starts by itself.
    let late = m.add(new(s.url("/f.bin"), &dir, false));
    wait(&m, late, |s| *s == Status::Finished);
}

#[test]
fn stopping_the_queue_lets_running_downloads_finish_and_starts_no_more() {
    let data = pattern(2 * MIB, 8);
    let (_rt, s) = server(&data, Some(2 * MIB as u64));
    let dir = folder("queue-stop");
    let m = Manager::open(&dir).unwrap();
    m.set_downloads_at_once(1);
    let a = m.add(new(s.url("/f.bin"), &dir, false));
    let b = m.add(new(s.url("/f.bin"), &dir, false));
    m.start_queue();
    m.stop_queue();
    wait(&m, a, |s| *s == Status::Finished);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(m.rows().into_iter().find(|r| r.id == b).unwrap().status, Status::Waiting);
    // Download/Resume ignores the queue.
    m.resume(&[b]);
    wait(&m, b, |s| *s == Status::Finished);
}

#[test]
fn stop_all_stops_the_queue_and_a_running_queue_is_remembered() {
    let data = pattern(4 * MIB, 9);
    let (_rt, s) = server(&data, Some(MIB as u64));
    let dir = folder("queue-launch");
    {
        let m = Manager::open(&dir).unwrap();
        m.set_downloads_at_once(1);
        m.add(new(s.url("/f.bin"), &dir, false));
        m.add(new(s.url("/f.bin"), &dir, false));
        m.start_queue();
        assert_eq!(running(&m), 1);
        assert!(m.quit(Duration::from_secs(10)));
        assert_eq!(running(&m), 0, "quitting starts nothing new");
    }
    let m = Manager::open(&dir).unwrap();
    assert!(m.queue_running(), "the queue runs again after launch");
    assert_eq!(running(&m), 1);
    m.pause_all();
    assert!(m.wait_idle(Duration::from_secs(10)));
    assert!(!m.queue_running());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(running(&m), 0, "Stop All starts nothing from the queue");
}

#[test]
fn a_link_to_a_file_already_in_the_list_becomes_its_mirror() {
    let data = pattern(4 * MIB, 11);
    let (_rt, a) = server(&data, None);
    let (_rt2, b) = server(&data, None);
    let dir = folder("match");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(a.url("/f.bin"), &dir, false));

    // Same file name on another server: a mirror, not a second download.
    assert_eq!(m.add_or_mirror(new(b.url("/f.bin"), &dir, false)), Added::MirrorOf(id));
    let rows = m.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].sources_known, 2);

    // Another name, or the same name with another size, is a download of its own.
    assert!(matches!(m.add_or_mirror(new(b.url("/other.bin"), &dir, false)), Added::New(_)));
    m.resume(&[id]);
    wait(&m, id, |s| *s == Status::Finished);
    let sized = NewDownload { size: Some(1), ..new(b.url("/x/f.bin"), &dir, false) };
    assert!(matches!(m.add_or_mirror(sized), Added::New(_)), "a finished download takes no mirrors");
    let late = m.rows().into_iter().find(|r| r.url.ends_with("/x/f.bin")).unwrap().id;
    let other_size = NewDownload { size: Some(2), ..new(a.url("/y/f.bin"), &dir, false) };
    assert!(matches!(m.add_or_mirror(other_size), Added::New(_)), "sizes differ");
    let unknown = NewDownload { size: None, ..new(a.url("/z/f.bin"), &dir, false) };
    assert_eq!(m.add_or_mirror(unknown), Added::MirrorOf(late), "an unknown size matches by name, oldest first");
}

#[test]
fn the_same_link_in_another_format_is_a_download_of_its_own() {
    // The extension's "Download as" on a video already downloading (bugs.md 2026-12-05, a Facebook reel's MKV, AAC and
    // MP3): each format makes its own file, so it's never folded into the running download as a mirror.
    let dir = folder("formats");
    let m = Manager::open(&dir).unwrap();
    let stream = |choice: Option<StreamChoice>| NewDownload { stream: true, choice, ..new("https://example.com/v/master.m3u8".into(), &dir, false) };
    let format = |mkv: bool, sound_only: bool, mp3: bool| Some(StreamChoice { mkv, sound_only, mp3, ..m.settings().stream_choice() });
    let mp4 = m.add(stream(None));
    let mkv = m.add_or_mirror(stream(format(true, false, false)));
    let aac = m.add_or_mirror(stream(format(false, true, false)));
    let mp3 = m.add_or_mirror(stream(format(false, false, true)));
    for added in [mkv, aac, mp3] {
        assert!(matches!(added, Added::New(_)), "another format is a new download, not a mirror: {added:?}");
    }
    let names: Vec<String> = m.rows().into_iter().map(|r| r.name).collect();
    assert_eq!(names.len(), 4, "{names:?}");
    assert!(["v.mp4", "v.mkv", "v.aac", "v.mp3"].iter().all(|n| names.iter().any(|x| x == n)), "{names:?}");
    // The same format again is still the same file: a mirror of it.
    assert_eq!(m.add_or_mirror(stream(None)), Added::MirrorOf(mp4));
    assert_eq!(m.add_or_mirror(stream(format(true, false, false))), Added::MirrorOf(mkv.id()));
    // A whole MP4 file asked for as MKV is its own download too.
    let file = m.add(new("https://example.com/w/clip.mp4".into(), &dir, false));
    let as_mkv = m.add_or_mirror(NewDownload { choice: format(true, false, false), ..new("https://example.com/w/clip.mp4".into(), &dir, false) });
    assert!(matches!(as_mkv, Added::New(n) if n != file), "{as_mkv:?}");
}

#[test]
fn a_different_file_with_the_same_name_is_a_clash_with_a_numbered_name() {
    let data = pattern(MIB, 12);
    let (_rt, s) = server(&data, None);
    let dir = folder("clash");
    let files = dir.join("files");
    let m = Manager::open(&dir).unwrap();
    assert_eq!(m.plan_add(&s.url("/f.bin"), None, &files, None), Plan::New);

    let id = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, id, |s| *s == Status::Finished);
    // The same link again, or the same name from elsewhere: a finished download is never added to, so it clashes.
    let Plan::Clash(c) = m.plan_add("http://other.example/f.bin", None, &files, Some(5)) else { panic!() };
    assert_eq!(
        c,
        Clash { id: Some(id), path: Some(files.join("f.bin")), size: Some(MIB as u64), finished: true, kept_name: "f 2.bin".into() }
    );

    // A file already in the folder clashes too, and the numbers count up past the names in use.
    std::fs::write(files.join("notes.txt"), b"hi").unwrap();
    std::fs::write(files.join("notes 2.txt"), b"hi").unwrap();
    let Plan::Clash(c) = m.plan_add("http://a.example/notes.txt", None, &files, None) else { panic!() };
    assert_eq!((c.id, c.size, c.kept_name.as_str()), (None, Some(2), "notes 3.txt"));
    // A name without an extension.
    std::fs::write(files.join("README"), b"x").unwrap();
    let Plan::Clash(c) = m.plan_add("http://a.example/README", None, &files, None) else { panic!() };
    assert_eq!(c.kept_name, "README 2");

    // Keep Both: added under the numbered name, which the next clash then skips.
    let kept = m.add(NewDownload { name: Some("f 2.bin".into()), ..new("http://127.0.0.1:9/f.bin".into(), &dir, false) });
    // A link the kept download already uses (as its link or a mirror) is that download, whatever its name.
    m.add_mirrors(kept, &["http://c.example/f.bin".to_string()]);
    assert_eq!(m.plan_add("http://c.example/f.bin", None, &files, None), Plan::Mirror(kept));
    let Plan::Clash(c) = m.plan_add("http://b.example/f.bin", None, &files, Some(7)) else { panic!() };
    assert_eq!((c.id, c.kept_name.as_str()), (Some(id), "f 3.bin"));
}

#[test]
fn settings_are_saved_and_an_old_queue_limit_carries_over() {
    use hd_core::settings::{Settings, WhenFileExists};
    let dir = folder("settings");
    // Before settings.json, downloads at once lived in queue.json.
    std::fs::write(
        dir.join("queue.json"),
        r#"{"running": false, "at_once": 7}"#,
    )
    .unwrap();
    let m = Manager::open(&dir).unwrap();
    assert_eq!(m.settings().downloads_at_once, 7);
    let s = Settings {
        save_to: Some("/tmp/elsewhere".into()),
        connections: 8,
        retries: 0,
        speed_limit: Some(2 * MIB as u64),
        when_file_exists: WhenFileExists::Replace,
        notify_when_finished: false,
        ..m.settings()
    };
    m.set_settings(s.clone());
    drop(m);
    let again = Manager::open(&dir).unwrap();
    assert_eq!(again.settings(), s);
    again.set_downloads_at_once(99);
    assert_eq!(again.settings().downloads_at_once, 10);
}

/// 512 KiB at a limit of 256 KiB/s takes about two seconds, however many connections share it.
fn timed_download(
    dir: &std::path::Path,
    url: String,
    limit_all: Option<u64>,
    limit_one: Option<u64>,
) -> Duration {
    let m = Manager::open(dir).unwrap();
    m.set_settings(hd_core::settings::Settings {
        speed_limit: limit_all,
        ..m.settings()
    });
    let id = m.add(new(url, dir, false));
    m.set_speed_limit(id, limit_one);
    let t = Instant::now();
    m.resume(&[id]);
    wait(&m, id, |s| *s == Status::Finished);
    t.elapsed()
}

#[test]
fn the_speed_limit_for_all_downloads_holds() {
    let data = pattern(MIB / 2, 21);
    let (_rt, s) = server(&data, None);
    let took = timed_download(
        &folder("limit-all"),
        s.url("/f.bin"),
        Some(256 * 1024),
        None,
    );
    assert!(
        took >= Duration::from_millis(1500) && took < Duration::from_secs(6),
        "took {took:?}"
    );
}

#[test]
fn a_limited_download_s_count_moves_while_it_runs() {
    // Under 64 KB/s a 256 KB write buffer took seconds to fill, so the count stood still until a pause wrote it.
    let data = pattern(MIB, 23);
    let (_rt, s) = server(&data, None);
    let dir = folder("limit-count");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(s.url("/f.bin"), &dir, false));
    m.set_speed_limit(id, Some(64 * 1024));
    m.resume(&[id]);
    let row = |m: &Manager| m.rows().into_iter().find(|r| r.id == id).unwrap();
    std::thread::sleep(Duration::from_millis(2500));
    let first = row(&m).downloaded;
    std::thread::sleep(Duration::from_millis(1500));
    let then = row(&m).downloaded;
    assert!(first > 0 && then > first && then < MIB as u64, "{first} then {then}");
    m.pause(&[id]);
}

#[test]
fn one_download_s_own_limit_holds_and_can_be_lifted() {
    let data = pattern(MIB / 2, 22);
    let (_rt, s) = server(&data, None);
    let took = timed_download(
        &folder("limit-one"),
        s.url("/f.bin"),
        None,
        Some(256 * 1024),
    );
    assert!(
        took >= Duration::from_millis(1500) && took < Duration::from_secs(6),
        "took {took:?}"
    );
    let took = timed_download(&folder("limit-none"), s.url("/f.bin"), None, None);
    assert!(
        took < Duration::from_millis(1500),
        "took {took:?} without a limit"
    );
}

#[test]
fn an_add_session_gathers_mirrors_and_asks_about_a_name_in_use() {
    use hd_core::addflow::{AddSession, Choice, PendingLink, Step};
    let first = pattern(MIB, 31);
    let other = pattern(2 * MIB, 32);
    let (_rt1, s1) = server(&first, None);
    let (_rt2, s2) = server(&other, None);
    let (_rt3, s3) = server(&other, None);
    let dir = folder("addflow");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(s1.url("/f.bin"), &dir, true));
    wait(&m, id, |s| *s == Status::Finished);
    let link = |url: String, size: u64| PendingLink { url, name: Some("f.bin".into()), size: Some(size), ..Default::default() };
    // A different f.bin (other size) from two servers: one question, then its second link follows the answer.
    let links = vec![link(s2.url("/f.bin"), other.len() as u64), link(s3.url("/f.bin"), other.len() as u64)];
    let mut session = AddSession::new(&m, links, &dir.join("files"), 4, false);
    let Step::Ask(question) = session.step(&m) else { panic!("expected a question") };
    assert_eq!(question.clash.kept_name, "f 2.bin");
    assert!(question.more);
    assert!(question.title().contains("A different “f.bin” is already in the list"), "{}", question.title());
    session.answer(&m, Choice::KeepBoth, false);
    let Step::Done(summary) = session.step(&m) else { panic!("expected the end") };
    assert_eq!((summary.new, summary.kept, summary.mirrored), (1, 1, 1));
    assert_eq!(summary.text().as_deref(), Some("1 download added, 1 link added as a mirror, 1 kept under a new name"));
    let rows = m.rows();
    let kept = rows.iter().find(|r| r.name == "f 2.bin").expect("kept under a new name");
    assert_eq!(kept.sources_known, 2, "the second link became its mirror");

    // Skip, for the rest: nothing more is added.
    let links = vec![link(s2.url("/f.bin?again"), 5), link(s3.url("/f.bin?again"), 6)];
    let mut session = AddSession::new(&m, links, &dir.join("files"), 4, false);
    let Step::Ask(_) = session.step(&m) else { panic!("expected a question") };
    session.answer(&m, Choice::Skip, true);
    let Step::Done(summary) = session.step(&m) else { panic!("expected the end") };
    assert_eq!((summary.new, summary.skipped), (0, 2));
    assert_eq!(m.rows().len(), 2);
}

/// A stream added in a format (MKV, sound only, MP3, a section) is asked about the name it will be saved under, not
/// the one its link came with: a file there under the link's name ("Rain.mp4") is no clash for "Rain.mkv", and one
/// under the saved name is asked about, Keep Both numbering the saved name (bugs.md 2026-12-05).
#[test]
fn an_add_session_asks_about_the_name_a_stream_is_saved_under() {
    use hd_core::addflow::{AddSession, Choice, PendingLink, Step};
    let mkv = StreamChoice { mkv: true, ..Default::default() };
    let sound = StreamChoice { sound_only: true, ..Default::default() };
    let mp3 = StreamChoice { mp3: true, ..Default::default() };
    let part = StreamChoice { mkv: true, section: Some((0, 60)), ..Default::default() };
    for (i, (choice, saved, kept)) in [
        (mkv, "Rain.mkv", "Rain 2.mkv"),
        (sound, "Rain.aac", "Rain 2.aac"),
        (mp3, "Rain.mp3", "Rain 2.mp3"),
        (part, "Rain (0m00s\u{2013}1m00s).mkv", "Rain (0m00s\u{2013}1m00s) 2.mkv"),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = folder(&format!("addflow-saved-{i}"));
        let files = dir.join("files");
        std::fs::create_dir_all(&files).unwrap();
        let m = Manager::open(&dir).unwrap();
        let link = || PendingLink {
            url: format!("http://127.0.0.1:9/{i}/rain.m3u8"),
            name: Some("Rain.mp4".into()),
            stream: true,
            choice: Some(choice.clone()),
            ..Default::default()
        };
        // The link's own name is a file there: the stream is saved beside it, under its own name, unasked.
        std::fs::write(files.join("Rain.mp4"), b"TEST video already here").unwrap();
        let mut session = AddSession::new(&m, vec![link()], &files, 4, false);
        let Step::Done(summary) = session.step(&m) else { panic!("{saved}: asked about Rain.mp4") };
        assert_eq!(summary.new, 1, "{saved}");
        assert!(files.join("Rain.mp4").exists(), "{saved}: Rain.mp4 was left alone");
        assert_eq!(m.rows()[0].name, saved);
        // Now its saved name is held (by that download): the next one is asked about it, and Keep Both numbers it.
        let mut session = AddSession::new(&m, vec![PendingLink { url: format!("http://127.0.0.1:9/{i}/other.m3u8"), ..link() }], &files, 4, false);
        let Step::Ask(question) = session.step(&m) else { panic!("{saved}: not asked about its saved name") };
        assert_eq!(question.name, saved);
        assert_eq!(question.clash.kept_name, kept);
        session.answer(&m, Choice::KeepBoth, false);
        let Step::Done(_) = session.step(&m) else { panic!() };
        assert_eq!(m.rows()[0].name, kept, "{saved}: Keep Both saves it under the name it was shown");
    }
}

#[test]
fn a_long_titled_section_keeps_its_part_and_the_name_keep_both_showed() {
    use hd_core::addflow::{AddSession, Choice, PendingLink, Step};
    let dir = folder("addflow-long-section");
    let files = dir.join("files");
    std::fs::create_dir_all(&files).unwrap();
    let m = Manager::open(&dir).unwrap();
    let part = "(0m00s\u{2013}1m00s)";
    let link = |n: u32| PendingLink {
        url: format!("http://127.0.0.1:9/long/{n}.m3u8"),
        name: Some(format!("{}.mp4", "Rain ".repeat(60))),
        stream: true,
        choice: Some(StreamChoice { mkv: true, section: Some((0, 60)), ..Default::default() }),
        ..Default::default()
    };
    let mut session = AddSession::new(&m, vec![link(1)], &files, 4, false);
    let Step::Done(_) = session.step(&m) else { panic!("asked about a free name") };
    let saved = m.rows()[0].name.clone();
    assert!(saved.ends_with(&format!(" {part}.mkv")), "the part is kept, the title shortened: {saved}");
    assert!(saved.len() <= 230, "{saved}");
    let mut session = AddSession::new(&m, vec![link(2)], &files, 4, false);
    let Step::Ask(question) = session.step(&m) else { panic!("not asked about {saved}") };
    assert_eq!(question.name, saved);
    let shown = question.clash.kept_name.clone();
    session.answer(&m, Choice::KeepBoth, false);
    let Step::Done(_) = session.step(&m) else { panic!() };
    assert_eq!(m.rows()[0].name, shown, "Keep Both saves it under the name it showed");
    assert_eq!(shown.matches(part).count(), 1, "{shown}");
}

#[test]
fn a_stream_is_known_by_its_flag_or_its_address() {
    use hd_core::addflow::{AddSession, PendingLink, Step};
    // Marked as a stream with an address that doesn't say so, or a playlist's address not marked: either way the
    // question is about the name the stream is saved under.
    for (i, (url, stream)) in [("http://127.0.0.1:9/a/master", true), ("http://127.0.0.1:9/b/rain.m3u8", false)].into_iter().enumerate() {
        let dir = folder(&format!("addflow-stream-kind-{i}"));
        let files = dir.join("files");
        std::fs::create_dir_all(&files).unwrap();
        std::fs::write(files.join("Rain.mkv"), b"TEST video already here").unwrap();
        let m = Manager::open(&dir).unwrap();
        let link = PendingLink {
            url: url.into(),
            name: Some("Rain.mp4".into()),
            stream,
            choice: Some(StreamChoice { mkv: true, ..Default::default() }),
            ..Default::default()
        };
        assert_eq!(m.saved_name(url, Some("Rain.mp4"), &files, stream, link.choice.as_ref()), "Rain.mkv", "{url}");
        let mut session = AddSession::new(&m, vec![link], &files, 4, false);
        let Step::Ask(question) = session.step(&m) else { panic!("{url}: not asked about Rain.mkv") };
        assert_eq!(question.name, "Rain.mkv", "{url}");
    }
}

#[test]
fn link_files_are_read_as_text_and_binary_files_are_refused() {
    let dir = folder("linkfiles");
    let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("see https://example.com/a.zip".encode_utf16().flat_map(|u| u.to_le_bytes())).collect();
    std::fs::write(dir.join("links.txt"), &utf16).unwrap();
    std::fs::write(dir.join("photo.png"), [0x89, b'P', b'N', b'G', 0, 0, 0]).unwrap();
    let text = hd_core::links::text_of_file(&dir.join("links.txt")).unwrap();
    assert_eq!(hd_core::links::find(&text), vec!["https://example.com/a.zip".to_string()]);
    assert_eq!(hd_core::links::text_of_file(&dir.join("photo.png")), None);
}

fn sha256_of(data: &[u8], dir: &std::path::Path) -> String {
    let path = dir.join("expected.bin");
    std::fs::write(&path, data).unwrap();
    hd_core::checksum::hash_file(&path, hd_core::checksum::Algorithm::Sha256).unwrap()
}

#[test]
fn a_checksum_is_verified_before_the_file_gets_its_name() {
    use hd_core::checksum::{Algorithm, Checksum};
    let data = pattern(MIB, 41);
    let (_rt, s) = server(&data, None);
    let dir = folder("checksum");
    let good = sha256_of(&data, &dir);
    let m = Manager::open(&dir).unwrap();
    // Right: finished, and the note says so.
    let id = m.add(new(s.url("/f.bin"), &dir, false));
    m.set_checksum(id, Some(Checksum::new(Algorithm::Sha256, &good.to_uppercase()).unwrap()));
    m.resume(&[id]);
    wait(&m, id, |s| *s == Status::Finished);
    assert_eq!(m.detail(id).unwrap().verified.as_deref(), Some("SHA-256 matches"));
    // Wrong: failed, with the data kept for Restart and no file under the final name.
    let wrong = Checksum::new(Algorithm::Sha256, &"0".repeat(64)).unwrap();
    s.put("/f2.bin", MockFile::new(data.clone()));
    let id = m.add(new(s.url("/f2.bin"), &dir, false));
    m.set_checksum(id, Some(wrong.clone()));
    m.resume(&[id]);
    let status = wait(&m, id, |s| matches!(s, Status::Failed(_)));
    assert!(matches!(&status, Status::Failed(r) if r.contains("SHA-256 checksum doesn't match")), "{status:?}");
    // Set on a finished file: checked at once.
    let first = m.rows().into_iter().find(|r| r.status == Status::Finished).unwrap().id;
    m.set_checksum(first, Some(wrong));
    let until = Instant::now() + Duration::from_secs(10);
    while m.detail(first).unwrap().verified.is_none() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(m.detail(first).unwrap().verified.unwrap().contains("doesn't match"));
}

#[test]
fn a_checksum_file_next_to_the_link_is_found_and_used() {
    let data = pattern(MIB, 42);
    let (_rt, s) = server(&data, None);
    let dir = folder("checksum-file");
    let good = sha256_of(&data, &dir);
    s.put("/f.bin.sha256", MockFile::new(format!("{good}  f.bin\n").into_bytes()));
    s.put("/g.bin", MockFile::new(data.clone()));
    s.put("/g.bin.sha256", MockFile::new(format!("{}  g.bin\n", "1".repeat(64)).into_bytes()));
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(s.url("/f.bin"), &dir, true));
    wait(&m, id, |s| *s == Status::Finished);
    assert_eq!(m.detail(id).unwrap().verified.as_deref(), Some("SHA-256 matches (f.bin.sha256)"));
    let id = m.add(new(s.url("/g.bin"), &dir, true));
    let status = wait(&m, id, |s| matches!(s, Status::Failed(_)));
    assert!(matches!(&status, Status::Failed(r) if r.contains("(g.bin.sha256)")), "{status:?}");
}

#[test]
fn the_feature_scenario_passes_against_the_core() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let servers = rt.block_on(hd_mock::feature_servers(None)).unwrap();
    let ftp = hd_mock::feature_ftp(None).unwrap();
    let dir = folder("scenario");
    let m = Manager::open(&dir).unwrap();
    m.use_trash_folder(&dir.join("Trash"));
    let base = |i: usize| servers[i].url("").trim_end_matches('/').to_string();
    let vars: Vec<(String, String)> = vec![
        ("L".into(), base(0)),
        ("M1".into(), base(1)),
        ("M2".into(), base(2)),
        ("F".into(), ftp.url("").trim_end_matches('/').to_string()),
        ("DL".into(), dir.join("files").display().to_string()),
        ("SMALL_SHA256".into(), hd_mock::feature_small_sha256()),
    ];
    let script = std::fs::read_to_string(hd_core::test_crate_dir().join("../tests/features.scenario")).unwrap();
    let results = hd_core::scenario::run(&m, &hd_core::scenario::DirectHost(m.clone()), &script, &vars);
    let report = hd_core::scenario::report(&results);
    assert!(results.len() >= 11 && results.iter().all(|r| r.passed), "{report}");
}

#[test]
fn a_checksum_the_server_announces_is_verified() {
    use base64::Engine;
    let data = pattern(MIB, 43);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let dir = folder("announced");
    let good = sha256_of(&data, &dir);
    let bytes: Vec<u8> = (0..good.len()).step_by(2).map(|i| u8::from_str_radix(&good[i..i + 2], 16).unwrap()).collect();
    let mut right = MockFile::new(data.clone());
    right.headers.push(format!("Repr-Digest: sha-256=:{}:", base64::engine::general_purpose::STANDARD.encode(&bytes)));
    s.put("/right.bin", right);
    let mut wrong = MockFile::new(data.clone());
    wrong.headers.push(format!("Repr-Digest: sha-256=:{}:", base64::engine::general_purpose::STANDARD.encode([0u8; 32])));
    s.put("/wrong.bin", wrong);
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(s.url("/right.bin"), &dir, true));
    wait(&m, id, |s| *s == Status::Finished);
    assert_eq!(m.detail(id).unwrap().verified.as_deref(), Some("SHA-256 matches (announced by the server)"));
    let id = m.add(new(s.url("/wrong.bin"), &dir, true));
    let status = wait(&m, id, |s| matches!(s, Status::Failed(_)));
    assert!(matches!(&status, Status::Failed(r) if r.contains("announced by the server")), "{status:?}");
}

#[test]
fn a_server_s_connection_limit_is_remembered_for_the_next_download() {
    let data = pattern(4 * MIB, 44);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    for path in ["/a.bin", "/b.bin"] {
        let mut f = MockFile::new(data.clone());
        f.rate = Some(2 * MIB as u64);
        f.max_connections = Some(2);
        s.put(path, f);
    }
    let dir = folder("host-limits");
    // A refused connection waits 60 s before trying again; the test shortens that.
    let quick = hd_core::transfer::Tuning { refusal_wait: Duration::from_millis(200), ..Default::default() };
    let m = Manager::open_with(&dir, quick.clone()).unwrap();
    let mut first = new(s.url("/a.bin"), &dir, true);
    first.connections = 8;
    let id = m.add(first);
    wait(&m, id, |s| *s == Status::Finished);
    let limits = m.host_limits();
    assert_eq!(limits.len(), 1, "{limits:?}");
    assert!(limits[0].1 <= 2, "{limits:?}");
    drop(m);
    // A new run reads it back; the second download stays within it from the start.
    let m = Manager::open_with(&dir, quick).unwrap();
    assert_eq!(m.host_limits().len(), 1);
    let mut second = new(s.url("/b.bin"), &dir, true);
    second.connections = 8;
    let id = m.add(second);
    let mut most = 0;
    loop {
        let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
        most = most.max(row.active_connections);
        if row.status == Status::Finished {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(most <= 2, "the second download opened {most} connections");
    m.forget_host_limits();
    assert!(m.host_limits().is_empty());
}

#[test]
fn a_link_that_needs_a_login_waits_for_one_then_finishes() {
    use hd_core::vault::SignIn;
    let data = pattern(MIB, 45);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut f = MockFile::new(data.clone());
    // "herb:test-password" in Basic auth.
    f.requires = vec![
        ("authorization".into(), "Basic aGVyYjp0ZXN0LXBhc3N3b3Jk".into()),
        ("cookie".into(), "s=1".into()),
        ("referer".into(), "https://example.com/page".into()),
    ];
    s.put("/locked.bin", f);
    let dir = folder("login");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new(s.url("/locked.bin"), &dir, true));
    wait(&m, id, |s| matches!(s, Status::Failed(_)));
    let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!(row.needs_login.as_deref(), Some("127.0.0.1"), "{:?}", row.status);
    assert_eq!(m.waiting_for_login("127.0.0.1"), vec![id]);

    let sign_in = SignIn {
        site: "127.0.0.1".into(),
        user: "herb".into(),
        password: "test-password".into(),
        cookies: "s=1".into(),
        referer: "https://example.com/page".into(),
    };
    m.vault().remember_for_session(sign_in);
    m.resume(&m.waiting_for_login("127.0.0.1"));
    wait(&m, id, |s| *s == Status::Finished);
    assert_eq!(std::fs::read(m.rows()[0].path.clone().unwrap()).unwrap(), data);
    assert!(m.rows()[0].needs_login.is_none());
    assert!(m.quit(Duration::from_secs(5)));
    assert!(!dir.join("sign-ins.json").exists(), "the sign-in was written to disk");
    let again = Manager::open(&dir).unwrap();
    assert_eq!(again.vault().for_host("127.0.0.1"), hd_core::vault::Lookup::None, "kept only until the app quits");
}

#[test]
fn a_finished_file_can_be_renamed_and_moved_and_keep_the_server_s_date() {
    let data = pattern(MIB, 46);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut f = MockFile::new(data.clone());
    f.headers = vec!["Last-Modified: Sun, 06 Nov 1994 08:49:37 GMT".into()];
    s.put("/dated.bin", f);
    let dir = folder("rename");
    let m = Manager::open(&dir).unwrap();
    m.set_settings(hd_core::settings::Settings { keep_server_date: true, ..m.settings() });
    let id = m.add(new(s.url("/dated.bin"), &dir, true));
    wait(&m, id, |s| *s == Status::Finished);
    let path = m.rows()[0].path.clone().unwrap();
    let date = std::fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(date.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs(), 784_111_777);

    assert!(m.rename_file(id, "a/b").is_err());
    let renamed = m.rename_file(id, "renamed.bin").unwrap();
    let files = path.parent().unwrap().to_path_buf();
    assert_eq!(renamed, files.join("renamed.bin"));
    assert!(!path.exists());
    assert_eq!(m.rows()[0].name, "renamed.bin");
    std::fs::write(files.join("taken.bin"), b"x").unwrap();
    assert!(m.rename_file(id, "taken.bin").unwrap_err().contains("already there"));

    let other = dir.join("elsewhere");
    std::fs::create_dir_all(&other).unwrap();
    let moved = m.move_file(id, &other.join("renamed.bin")).unwrap();
    assert_eq!(std::fs::read(&moved).unwrap(), data);
    assert_eq!(m.rows()[0].folder, other);
    drop(m);
    let m = Manager::open(&dir).unwrap();
    assert_eq!(m.rows()[0].path.as_deref(), Some(moved.as_path()), "the new place is saved");
}

#[test]
fn an_early_download_is_adopted_in_another_folder_without_fetching_again() {
    let data = pattern(8 * MIB, 47);
    let (_rt, s) = server(&data, Some(4 * MIB as u64));
    let dir = folder("early");
    let m = Manager::open(&dir).unwrap();
    let token = m.start_early(&s.url("/f.bin"), &[], &dir.join("files"), Some("f.bin"));
    // New Download stays open a while: the early download fetches meanwhile, and isn't in the list.
    let until = Instant::now() + Duration::from_secs(20);
    while m.early_progress(token).unwrap().0 < 2 * MIB as u64 {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(m.rows().is_empty());
    s.update("/f.bin", |f| f.rate = None);
    let whole = |s: &MockServer| s.ranges("/f.bin").iter().filter(|r| r.as_deref() == Some("bytes=0-")).count();
    let asked_before = whole(&s);
    // Download, with another folder and name.
    let other = dir.join("chosen");
    std::fs::create_dir_all(&other).unwrap();
    let id = m.add(NewDownload { name: Some("chosen.bin".into()), folder: other.clone(), early: Some(token), ..new(s.url("/f.bin"), &dir, true) });
    wait(&m, id, |s| *s == Status::Finished);
    assert_eq!(std::fs::read(other.join("chosen.bin")).unwrap(), data);
    assert!(!dir.join("files/f.bin.hdpart").exists() && !dir.join("files/f.bin").exists());
    assert!(m.early_progress(token).is_none());
    // Not fetched again: a fresh start asks for the whole file (`bytes=0-`); the adopted download asks only for the
    // ranges it lacks. Not judged by bytes sent: the early download splits the file over Settings' 32
    // connections, and when the test machine is busy a connection whose range was split has often been sent up to
    // 1 MiB more than it read (Windows' loopback takes it), which another connection fetches too (bugs.md).
    assert_eq!(whole(&s), asked_before, "{:?}", s.ranges("/f.bin"));
}

#[test]
fn cancel_discards_an_early_download_and_a_finished_one_is_adopted_as_finished() {
    let data = pattern(MIB, 48);
    let (_rt, s) = server(&data, Some(MIB as u64 / 2));
    let dir = folder("early-cancel");
    let m = Manager::open(&dir).unwrap();
    let token = m.start_early(&s.url("/f.bin"), &[], &dir.join("files"), None);
    std::thread::sleep(Duration::from_millis(300));
    m.cancel_early(token);
    assert!(m.early_progress(token).is_none());
    let left: Vec<_> = std::fs::read_dir(dir.join("files")).unwrap().collect();
    assert!(left.is_empty(), "{left:?}");
    assert!(m.rows().is_empty());

    s.update("/f.bin", |f| f.rate = None);
    let token = m.start_early(&s.url("/f.bin"), &[], &dir.join("files"), None);
    let until = Instant::now() + Duration::from_secs(20);
    while m.early_progress(token).unwrap().0 < MIB as u64 || !dir.join("files/f.bin").exists() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
    // Add (to the queue): the file is already whole, so it's listed as finished.
    let id = m.add(NewDownload { early: Some(token), ..new(s.url("/f.bin"), &dir, false) });
    assert_eq!(m.rows().into_iter().find(|r| r.id == id).unwrap().status, Status::Finished);
    assert_eq!(std::fs::read(dir.join("files/f.bin")).unwrap(), data);
}

#[test]
fn an_early_download_that_just_got_its_final_name_is_no_clash() {
    let data = pattern(MIB, 49);
    let (_rt, s) = server(&data, None);
    s.update("/f.bin", |f| f.stall_after = Some(256 * 1024));
    let dir = folder("early-renamed");
    let m = Manager::open(&dir).unwrap();
    // One connection, and each answer goes silent after a quarter of the file: with more connections, or half the file
    // an answer, the rest could arrive under a slow test (the second time after the 20 s stall timeout) and finish it.
    m.set_settings(hd_core::settings::Settings { connections: 1, ..m.settings() });
    let files = dir.join("files");
    let token = m.start_early(&s.url("/f.bin"), &[], &files, Some("f.bin"));
    let until = Instant::now() + Duration::from_secs(20);
    while m.early_progress(token).unwrap().0 == 0 {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
    // While its part file is there, a file under its name is someone else's: ask, or finishing would overwrite it.
    std::fs::write(files.join("f.bin"), b"theirs").unwrap();
    assert!(matches!(m.plan_add(&s.url("/f.bin"), Some("f.bin"), &files, Some(MIB as u64)), Plan::Clash(_)));
    std::fs::remove_file(files.join("f.bin")).unwrap();
    // What the engine leaves for a moment as the download ends: the file under its final name, the list not told yet.
    std::fs::rename(files.join("f.bin.hdpart"), files.join("f.bin")).unwrap();
    assert_eq!(m.plan_add(&s.url("/f.bin"), Some("f.bin"), &files, Some(MIB as u64)), Plan::New);
    // Someone else's file under another name there still asks.
    std::fs::write(files.join("other.bin"), b"x").unwrap();
    assert!(matches!(m.plan_add(&s.url("/other.bin"), Some("other.bin"), &files, None), Plan::Clash(_)));
    m.cancel_early(token);
}

#[test]
fn a_note_is_kept_found_by_the_search_and_removed_when_blank() {
    let dir = folder("note");
    let m = Manager::open(&dir).unwrap();
    let id = m.add(new("http://127.0.0.1:9/linux.iso".into(), &dir, false));
    assert_eq!(m.rows()[0].note, "");
    m.set_note(id, "  for the\nold laptop ");
    assert_eq!(m.rows()[0].note, "for the old laptop", "one line, trimmed");
    let row = m.rows()[0].clone();
    assert!(row.matches("OLD LAPTOP") && row.matches("linux") && row.matches("127.0.0.1") && row.matches(" "));
    assert!(!row.matches("desktop"));
    drop(m);
    let m = Manager::open(&dir).unwrap();
    assert_eq!(m.rows()[0].note, "for the old laptop", "the note is saved");
    m.set_note(id, "  ");
    assert_eq!(m.rows()[0].note, "");
    assert!(!m.rows()[0].matches("laptop"));
}

/// A good mirror takes the place of a link that failed (Herbert, 2026-11-11): the download finishes from it, and the
/// mirror becomes its main link, the old link its first mirror.
#[test]
fn a_mirror_that_served_the_file_replaces_a_dead_link() {
    let data = pattern(3 * MIB, 41);
    let (_rt, good) = server(&data, None);
    let (_rt2, dead) = server(&data, None);
    dead.remove("/f.bin");
    let dir = folder("promote-auto");
    let m = Manager::open(&dir).unwrap();
    let link = dead.url("/f.bin");
    let mirror = good.url("/f.bin");
    let id = m.add(NewDownload { mirrors: vec![mirror.clone()], ..new(link.clone(), &dir, true) });
    wait(&m, id, |s| *s == Status::Finished);
    assert_eq!(std::fs::read(m.rows()[0].path.clone().unwrap()).unwrap(), data);
    let row = m.rows().remove(0);
    assert_eq!(row.url, mirror, "the mirror is the main link now");
    let sources: Vec<String> = m.detail(id).unwrap().sources.into_iter().map(|s| s.url).collect();
    assert!(sources.contains(&link), "the old link stays as a mirror: {sources:?}");
}

/// Make Main Link on a paused download: what was downloaded is kept, and the new main link finishes it.
#[test]
fn make_main_link_keeps_what_was_downloaded() {
    let data = pattern(8 * MIB, 42);
    let (_rt, a) = server(&data, Some(MIB as u64));
    let (_rt2, b) = server(&data, Some(MIB as u64));
    let dir = folder("promote-hand");
    let m = Manager::open(&dir).unwrap();
    let (link, mirror) = (a.url("/f.bin"), b.url("/f.bin"));
    let id = m.add(NewDownload { mirrors: vec![mirror.clone()], ..new(link.clone(), &dir, true) });
    wait(&m, id, |s| *s == Status::Downloading);
    std::thread::sleep(Duration::from_millis(800));
    m.pause(&[id]);
    wait(&m, id, |s| *s == Status::Paused);
    let before = m.rows()[0].downloaded;
    assert!(before > 0);
    assert!(!m.make_main(id, "http://127.0.0.1:9/not-a-mirror.bin"), "only a mirror can become the main link");
    assert!(m.make_main(id, &mirror));
    assert_eq!(m.rows()[0].url, mirror);
    let asked_before = (a.ranges("/f.bin").len(), b.ranges("/f.bin").len());
    for s in [&a, &b] {
        s.update("/f.bin", |f| f.rate = None);
    }
    m.resume(&[id]);
    wait(&m, id, |s| *s == Status::Finished);
    assert_eq!(std::fs::read(m.rows()[0].path.clone().unwrap()).unwrap(), data);
    // Judged by what was asked for, not by bytes sent: a split connection's server has often sent up to 1 MiB past
    // the split before a busy client reads it, bytes the new connection is sent too (3 of 40 runs on Windows).
    let mut asked: Vec<Option<String>> = a.ranges("/f.bin").split_off(asked_before.0);
    asked.extend(b.ranges("/f.bin").split_off(asked_before.1));
    let asked = asked_bytes(&asked, data.len() as u64);
    assert!(asked + before <= data.len() as u64, "resumed, not fetched again (asked for {asked} bytes after {before} kept)");
}

/// How many bytes of a `len`-byte file a list of requests' Range headers asks for, overlaps counted once.
fn asked_bytes(ranges: &[Option<String>], len: u64) -> u64 {
    let mut spans: Vec<(u64, u64)> = ranges
        .iter()
        .map(|r| {
            let Some(spec) = r.as_deref().and_then(|r| r.strip_prefix("bytes=")) else { return (0, len) };
            let (a, b) = spec.split_once('-').unwrap();
            let end = if b.is_empty() { len } else { b.parse::<u64>().unwrap() + 1 };
            (a.parse().unwrap(), end.min(len))
        })
        .collect();
    spans.sort();
    let (mut total, mut reached) = (0, 0);
    for (a, b) in spans {
        let a = a.max(reached);
        if b > a {
            total += b - a;
            reached = b;
        }
    }
    total
}

/// A download that failed while its link and mirror were both down resumes from the mirror once it's back, even
/// though its link stays gone.
#[test]
fn a_failed_download_resumes_from_a_mirror_that_came_back() {
    let data = pattern(3 * MIB, 43);
    let (_rt, good) = server(&data, None);
    let (_rt2, dead) = server(&data, None);
    dead.remove("/f.bin");
    // The mirror wants a sign-in for now, so the download fails at once.
    let mut locked = MockFile::new(data.clone());
    locked.requires = vec![("authorization".into(), "Basic nobody".into())];
    good.put("/f.bin", locked);
    let dir = folder("promote-later");
    let m = Manager::open(&dir).unwrap();
    let mirror = good.url("/f.bin");
    let id = m.add(NewDownload { mirrors: vec![mirror.clone()], ..new(dead.url("/f.bin"), &dir, true) });
    wait(&m, id, |s| matches!(s, Status::Failed(_)));
    good.put("/f.bin", MockFile::new(data.clone()));
    m.resume(&[id]);
    wait(&m, id, |s| *s == Status::Finished);
    assert_eq!(std::fs::read(m.rows()[0].path.clone().unwrap()).unwrap(), data);
    assert_eq!(m.rows()[0].url, mirror);
}
