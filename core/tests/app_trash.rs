//! The app's own Trash (Android has no system Trash for files; design/android/layout.md, decision 2) and Undo after
//! Delete: deleted files keep their download, so Restore and Undo put both back.

mod common;

use std::time::{Duration, Instant};

use hd_core::manager::{Manager, NewDownload, Status};
use hd_mock::{MockFile, MockServer, pattern};

const MIB: usize = 1024 * 1024;

fn folder(name: &str) -> common::Scratch {
    let dir = common::Scratch::new(&format!("app-trash-{name}"));
    std::fs::create_dir_all(dir.join("files")).unwrap();
    dir
}

fn server(data: &[u8], rate: Option<u64>) -> (tokio::runtime::Runtime, MockServer) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut f = MockFile::new(data.to_vec());
    f.rate = rate;
    s.put("/f.bin", f);
    s.put("/g.bin", MockFile::new(pattern(MIB, 9)));
    (rt, s)
}

fn new(url: String, dir: &std::path::Path) -> NewDownload {
    NewDownload { url, folder: dir.join("files"), connections: 4, connections_per_server: 32, retries: 2, start: true, ..Default::default() }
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

fn open(dir: &std::path::Path) -> Manager {
    let m = Manager::open(dir).unwrap();
    m.use_app_trash(&dir.join("Trash"));
    m
}

#[test]
fn a_deleted_file_waits_in_the_trash_and_restore_puts_it_and_its_download_back() {
    let data = pattern(2 * MIB, 1);
    let (_rt, s) = server(&data, None);
    let dir = folder("restore");
    let m = open(&dir);
    let id = m.add(new(s.url("/f.bin"), &dir));
    wait(&m, id, |s| *s == Status::Finished);
    let path = m.rows()[0].path.clone().unwrap();
    assert!(m.remove(&[id], true).is_empty());
    assert!(!path.exists() && m.rows().is_empty());
    let items = m.trash_items();
    assert_eq!(items.len(), 1);
    assert_eq!((items[0].name.as_str(), items[0].size), ("f.bin", data.len() as u64));
    assert_eq!(items[0].folder, dir.join("files"));
    assert!(items[0].deleted > 0);
    // The Trash outlives the app.
    drop(m);
    let m = open(&dir);
    let items = m.trash_items();
    assert_eq!(items.len(), 1);
    assert!(m.restore_from_trash(&[items[0].id]).is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), data);
    assert!(m.trash_items().is_empty());
    let rows = m.rows();
    assert_eq!((rows.len(), rows[0].name.as_str(), &rows[0].status), (1, "f.bin", &Status::Finished));
    assert_eq!(rows[0].path.as_deref(), Some(path.as_path()));
}

#[test]
fn two_deleted_files_of_one_name_are_both_kept() {
    let data = pattern(MIB, 2);
    let (_rt, s) = server(&data, None);
    let dir = folder("same-name");
    let m = open(&dir);
    let a = m.add(new(s.url("/f.bin"), &dir));
    wait(&m, a, |s| *s == Status::Finished);
    m.remove(&[a], true);
    let b = m.add(new(s.url("/f.bin"), &dir));
    wait(&m, b, |s| *s == Status::Finished);
    m.remove(&[b], true);
    let items = m.trash_items();
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|i| i.name == "f.bin"));
}

#[test]
fn restoring_where_a_file_of_that_name_now_is_keeps_both() {
    let data = pattern(MIB, 3);
    let (_rt, s) = server(&data, None);
    let dir = folder("clash");
    let m = open(&dir);
    let id = m.add(new(s.url("/f.bin"), &dir));
    wait(&m, id, |s| *s == Status::Finished);
    let path = m.rows()[0].path.clone().unwrap();
    m.remove(&[id], true);
    std::fs::write(&path, b"someone else's").unwrap();
    let item = m.trash_items()[0].id;
    assert!(m.restore_from_trash(&[item]).is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), b"someone else's");
    let restored = m.rows()[0].path.clone().unwrap();
    assert_ne!(restored, path);
    assert_eq!(std::fs::read(&restored).unwrap(), data);
}

#[test]
fn delete_forever_and_empty_trash_erase_the_files() {
    let (_rt, s) = server(&pattern(MIB, 4), None);
    let dir = folder("forever");
    let m = open(&dir);
    let a = m.add(new(s.url("/f.bin"), &dir));
    let b = m.add(new(s.url("/g.bin"), &dir));
    wait(&m, a, |s| *s == Status::Finished);
    wait(&m, b, |s| *s == Status::Finished);
    m.remove(&[a, b], true);
    let items = m.trash_items();
    assert_eq!(items.len(), 2);
    let gone = items.iter().find(|i| i.name == "g.bin").unwrap().id;
    m.delete_forever(&[gone]);
    let left = m.trash_items();
    assert_eq!((left.len(), left[0].name.as_str()), (1, "f.bin"));
    m.empty_trash();
    assert!(m.trash_items().is_empty());
    let trash = dir.join("Trash");
    assert_eq!(std::fs::read_dir(&trash).map(|d| d.count()).unwrap_or(0), 0, "nothing left in {}", trash.display());
    assert!(m.restore_from_trash(&[gone]).len() == 1, "a lost item says why");
}

#[test]
fn undo_puts_removed_entries_back_where_they_were() {
    let (_rt, s) = server(&pattern(MIB, 5), None);
    let dir = folder("undo-entries");
    let m = open(&dir);
    let a = m.add(new(s.url("/f.bin"), &dir));
    let b = m.add(new(s.url("/g.bin"), &dir));
    wait(&m, a, |s| *s == Status::Finished);
    wait(&m, b, |s| *s == Status::Finished);
    let before: Vec<(u64, String)> = m.rows().into_iter().map(|r| (r.id, r.name)).collect();
    let paths: Vec<_> = m.rows().into_iter().map(|r| r.path.unwrap()).collect();
    m.remove(&[a, b], false);
    assert!(m.rows().is_empty());
    assert_eq!(m.undo_remove(), 2);
    let after: Vec<(u64, String)> = m.rows().into_iter().map(|r| (r.id, r.name)).collect();
    assert_eq!(after, before);
    assert!(paths.iter().all(|p| p.exists()));
    assert_eq!(m.undo_remove(), 0, "only once");
    // Remembered across a restart, as any change to the list.
    drop(m);
    assert_eq!(open(&dir).rows().len(), 2);
}

#[test]
fn undo_after_deleting_files_takes_them_out_of_the_trash() {
    let data = pattern(MIB, 6);
    let (_rt, s) = server(&data, None);
    let dir = folder("undo-files");
    let m = open(&dir);
    let id = m.add(new(s.url("/f.bin"), &dir));
    wait(&m, id, |s| *s == Status::Finished);
    let path = m.rows()[0].path.clone().unwrap();
    m.remove(&[id], true);
    assert!(!path.exists());
    assert_eq!(m.undo_remove(), 1);
    assert_eq!(std::fs::read(&path).unwrap(), data);
    assert!(m.trash_items().is_empty());
    assert_eq!(m.rows()[0].status, Status::Finished);
}

#[test]
fn an_unfinished_download_restored_from_the_trash_goes_on_where_it_stopped() {
    let data = pattern(8 * MIB, 7);
    let (_rt, s) = server(&data, Some(2 * MIB as u64));
    let dir = folder("unfinished");
    let m = open(&dir);
    let id = m.add(new(s.url("/f.bin"), &dir));
    let until = Instant::now() + Duration::from_secs(20);
    while m.rows()[0].downloaded < 2 * MIB as u64 {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
    m.remove(&[id], true);
    let item = m.trash_items();
    assert_eq!(item.len(), 1);
    assert!(item[0].size >= 2 * MIB as u64, "the part already downloaded is kept: {}", item[0].size);
    // Listed by the download's name and folder, whatever its unfinished file is called.
    assert_eq!((item[0].name.as_str(), item[0].folder.clone()), ("f.bin", dir.join("files")));
    let sent = s.stats("/f.bin").bytes;
    assert!(m.restore_from_trash(&[item[0].id]).is_empty());
    let row = m.rows().remove(0);
    assert_eq!(row.status, Status::Paused, "restored, not started");
    assert!(row.downloaded >= 2 * MIB as u64);
    // Its progress is what its resume state says it has, never more than the file.
    assert!(row.downloaded < 8 * MIB as u64, "{}", row.downloaded);
    m.resume(&[row.id]);
    wait(&m, row.id, |s| *s == Status::Finished);
    assert_eq!(std::fs::read(m.rows()[0].path.clone().unwrap()).unwrap(), data);
    assert!(s.stats("/f.bin").bytes - sent < 7 * MIB as u64, "went on, didn't start over");
}

#[test]
fn a_file_outside_the_list_goes_to_the_trash_and_comes_back_alone() {
    let dir = folder("lone-file");
    let m = open(&dir);
    let file = dir.join("files").join("old.zip");
    std::fs::write(&file, b"old contents").unwrap();
    m.trash_file(&file).unwrap();
    assert!(!file.exists());
    let items = m.trash_items();
    assert_eq!((items.len(), items[0].name.as_str(), items[0].size), (1, "old.zip", 12));
    assert_eq!(items[0].folder, dir.join("files"));
    assert!(m.restore_from_trash(&[items[0].id]).is_empty());
    assert_eq!(std::fs::read(&file).unwrap(), b"old contents");
    assert!(m.rows().is_empty(), "no download was made up for it");
}

#[test]
fn a_delete_that_removes_nothing_keeps_the_last_ones_undo() {
    let dir = folder("undo-kept");
    let m = open(&dir);
    let id = m.add(NewDownload { start: false, ..new("http://127.0.0.1:9/a.zip".into(), &dir) });
    m.remove(&[id], false);
    m.remove(&[id + 100], false);
    assert_eq!(m.undo_remove(), 1);
    assert_eq!(m.rows().len(), 1);
}

/// A download that was added but never started: in the list, with no files.
fn idle(m: &Manager, dir: &std::path::Path, name: &str) -> u64 {
    m.add(NewDownload { start: false, ..new(format!("http://127.0.0.1:9/{name}"), dir) })
}

fn numbered(m: &Manager) -> Vec<(u64, String)> {
    let mut rows: Vec<(u64, String)> = m.rows().into_iter().map(|r| (r.id, r.name)).collect();
    rows.sort();
    rows
}

#[test]
fn a_download_put_back_keeps_its_number_unless_another_took_it() {
    let dir = folder("numbers");
    let m = open(&dir);
    let a = idle(&m, &dir, "a.zip");
    let b = idle(&m, &dir, "b.zip");
    // Its number is free: it keeps it.
    m.remove(&[a], false);
    assert_eq!(m.undo_remove(), 1);
    assert_eq!(numbered(&m), [(a, "a.zip".into()), (b, "b.zip".into())]);
    // A download added meanwhile got its number: it takes a new one.
    m.remove(&[b], false);
    assert_eq!(idle(&m, &dir, "c.zip"), b);
    assert_eq!(m.undo_remove(), 1);
    assert_eq!(numbered(&m), [(a, "a.zip".into()), (b, "c.zip".into()), (b + 1, "b.zip".into())]);
}

#[test]
fn undo_after_delete_forever_brings_back_only_what_wasnt_erased() {
    let (_rt, s) = server(&pattern(MIB, 10), None);
    let dir = folder("forgotten");
    let m = open(&dir);
    let a = m.add(new(s.url("/f.bin"), &dir));
    let b = m.add(new(s.url("/g.bin"), &dir));
    wait(&m, a, |s| *s == Status::Finished);
    wait(&m, b, |s| *s == Status::Finished);
    m.remove(&[a, b], true);
    let erased = m.trash_items().into_iter().find(|i| i.name == "f.bin").unwrap().id;
    m.delete_forever(&[erased]);
    assert_eq!(m.undo_remove(), 1);
    assert_eq!(numbered(&m), [(b, "g.bin".into())]);
}

#[test]
fn undo_after_delete_forever_leaves_a_later_item_of_the_same_number_alone() {
    let (_rt, s) = server(&pattern(MIB, 11), None);
    let dir = folder("reused-number");
    let m = open(&dir);
    let id = m.add(new(s.url("/f.bin"), &dir));
    wait(&m, id, |s| *s == Status::Finished);
    m.remove(&[id], true);
    let erased = m.trash_items()[0].id;
    m.delete_forever(&[erased]);
    // A file replaced in New Download takes the free number.
    let other = dir.join("files").join("other.zip");
    std::fs::write(&other, b"other").unwrap();
    m.trash_file(&other).unwrap();
    assert_eq!(m.trash_items()[0].id, erased);
    assert_eq!(m.undo_remove(), 0);
    assert!(!other.exists() && m.rows().is_empty());
    assert_eq!(m.trash_items()[0].name, "other.zip");
}

#[test]
fn restoring_an_unfinished_download_whose_name_a_file_took_keeps_both() {
    let data = pattern(4 * MIB, 12);
    let (_rt, s) = server(&data, Some(2 * MIB as u64));
    let dir = folder("clash-unfinished");
    let m = open(&dir);
    let id = m.add(new(s.url("/f.bin"), &dir));
    let until = Instant::now() + Duration::from_secs(20);
    while m.rows()[0].downloaded < MIB as u64 {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
    m.remove(&[id], true);
    // Only the finished name is taken: no `.hdpart` there.
    let taken = dir.join("files").join("f.bin");
    std::fs::write(&taken, b"someone else's").unwrap();
    let item = m.trash_items()[0].id;
    assert!(m.restore_from_trash(&[item]).is_empty());
    let row = m.rows().remove(0);
    assert_ne!(row.name, "f.bin");
    m.resume(&[row.id]);
    wait(&m, row.id, |s| *s == Status::Finished);
    assert_eq!(std::fs::read(m.rows()[0].path.clone().unwrap()).unwrap(), data);
    assert_eq!(std::fs::read(&taken).unwrap(), b"someone else's");
}

#[test]
fn restoring_where_another_download_now_has_its_part_file_takes_a_free_name() {
    let data = pattern(MIB, 13);
    let (_rt, s) = server(&data, None);
    let dir = folder("clash-part");
    let m = open(&dir);
    let id = m.add(new(s.url("/f.bin"), &dir));
    wait(&m, id, |s| *s == Status::Finished);
    let path = m.rows()[0].path.clone().unwrap();
    m.remove(&[id], true);
    let part = dir.join("files").join("f.bin.hdpart");
    std::fs::write(&part, b"half of another").unwrap();
    let item = m.trash_items()[0].id;
    assert!(m.restore_from_trash(&[item]).is_empty());
    let restored = m.rows()[0].path.clone().unwrap();
    assert_ne!(restored, path);
    assert!(!path.exists());
    assert_eq!(std::fs::read(&restored).unwrap(), data);
    assert_eq!(std::fs::read(&part).unwrap(), b"half of another");
}

#[test]
fn a_restore_that_fails_partway_leaves_the_item_whole() {
    let dir = folder("partway");
    let m = open(&dir);
    let files = [dir.join("files").join("one.bin"), dir.join("files").join("two.bin")];
    // An item of two files, the second of which has gone from the Trash.
    let item = dir.join("Trash").join("1");
    std::fs::create_dir_all(&item).unwrap();
    std::fs::write(item.join("one.bin"), b"one").unwrap();
    let record = serde_json::json!({ "files": files, "deleted": 1 });
    std::fs::write(item.join("item.json"), record.to_string()).unwrap();
    let problems = m.restore_from_trash(&[1]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("two.bin"), "{problems:?}");
    assert!(!files[0].exists(), "what came back went in again");
    assert_eq!(std::fs::read(item.join("one.bin")).unwrap(), b"one");
    assert_eq!(m.trash_items().len(), 1);
}

#[test]
fn an_items_size_counts_what_its_folders_hold() {
    let dir = folder("folder-size");
    let m = open(&dir);
    let pieces = dir.join("files").join("clip.mp4.hdparts");
    std::fs::create_dir_all(pieces.join("audio")).unwrap();
    std::fs::write(pieces.join("1"), vec![0; 5000]).unwrap();
    std::fs::write(pieces.join("audio").join("1"), vec![0; 700]).unwrap();
    m.trash_file(&pieces).unwrap();
    assert_eq!(m.trash_items()[0].size, 5700);
}

#[test]
fn a_file_that_cant_be_moved_makes_no_item() {
    let dir = folder("nothing-moved");
    let m = open(&dir);
    assert!(m.trash_file(&dir.join("files").join("gone.zip")).is_err());
    assert_eq!(std::fs::read_dir(dir.join("Trash")).unwrap().count(), 0, "no empty item left");
}

/// The desktop apps have no Trash of their own (files go to the system's), yet Remove from List can be undone there
/// too (design/desktop/layout.md, "Ways back"): the entries come back; files that went to the system's Trash stay
/// there, to be put back from it.
#[test]
fn undo_puts_entries_back_without_an_app_trash() {
    let data = pattern(MIB, 12);
    let (_rt, s) = server(&data, None);
    let dir = folder("undo-desktop");
    let m = Manager::open(&dir).unwrap();
    m.use_trash_folder(&dir.join("system-trash"));
    let a = idle(&m, &dir, "a.zip");
    let b = idle(&m, &dir, "b.zip");
    m.remove(&[a, b], false);
    assert!(m.rows().is_empty());
    assert_eq!(m.undo_remove(), 2);
    assert_eq!(numbered(&m), [(a, "a.zip".into()), (b, "b.zip".into())]);
    assert_eq!(m.undo_remove(), 0, "only once");

    let id = m.add(new(s.url("/f.bin"), &dir));
    wait(&m, id, |s| *s == Status::Finished);
    let path = m.rows().into_iter().find(|r| r.id == id).unwrap().path.unwrap();
    assert!(m.remove(&[id], true).is_empty());
    assert!(!path.exists() && dir.join("system-trash").join("f.bin").exists(), "the file is in the system's Trash");
    assert_eq!(m.undo_remove(), 1);
    assert!(m.rows().iter().any(|r| r.id == id && r.name == "f.bin"), "its entry is back");
}

/// A stream that waits in the list under the name it will be saved under: it holds that name from the start.
fn idle_stream(m: &Manager, dir: &std::path::Path, name: &str) -> u64 {
    m.add(NewDownload {
        stream: true,
        name: Some(name.into()),
        choice: Some(Default::default()),
        start: false,
        ..new(format!("http://127.0.0.1:9/{name}"), dir)
    })
}

/// Whether two rows' names are one place on a disk that ignores case (the Mac's, Windows').
fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Undo after a Delete whose files went to the system's Trash: a stream added since may hold the name, even spelled
/// in another case. The one put back takes a free name, as adding does, so two downloads never share a name (nor a
/// stream's folder of pieces).
#[test]
fn undo_takes_a_free_name_when_a_newer_stream_holds_it() {
    for (old, newer) in [("Show.mp4", "Show.mp4"), ("Show.mp4", "show.mp4")] {
        let dir = folder(&format!("undo-held-{newer}"));
        let m = Manager::open(&dir).unwrap();
        m.use_trash_folder(&dir.join("system-trash"));
        let id = idle_stream(&m, &dir, old);
        m.remove(&[id], true);
        let newer_id = idle_stream(&m, &dir, newer);
        assert_eq!(m.rows()[0].name, newer, "the newer stream has the name");
        assert_eq!(m.undo_remove(), 1);
        let rows = m.rows();
        let back = rows.iter().find(|r| r.id != newer_id).unwrap();
        let other = rows.iter().find(|r| r.id == newer_id).unwrap();
        assert_eq!(other.name, newer, "the newer stream keeps its name");
        assert!(!same_name(&back.name, newer), "{old} came back as {}, beside {newer}", back.name);
        assert_eq!(back.name, "Show (2).mp4");
    }
}

/// Restore from the app's Trash, while a stream added since holds the name in another case and has nothing on the
/// disk yet: the download restored takes a free name, its file with it.
#[test]
fn restore_takes_a_free_name_when_a_newer_stream_holds_it_in_another_case() {
    let data = pattern(MIB, 14);
    let (_rt, s) = server(&data, None);
    let dir = folder("restore-held");
    let m = open(&dir);
    let id = m.add(new(s.url("/f.bin"), &dir));
    wait(&m, id, |s| *s == Status::Finished);
    m.remove(&[id], true);
    let newer = idle_stream(&m, &dir, "F.bin");
    let item = m.trash_items()[0].id;
    assert!(m.restore_from_trash(&[item]).is_empty());
    let rows = m.rows();
    let back = rows.iter().find(|r| r.id != newer).unwrap();
    assert_eq!(rows.iter().find(|r| r.id == newer).unwrap().name, "F.bin");
    assert!(!same_name(&back.name, "F.bin"), "f.bin came back as {} beside F.bin", back.name);
    assert_eq!(back.name, "f (2).bin");
    assert_eq!(std::fs::read(back.path.as_ref().unwrap()).unwrap(), data);
}

/// Undo, while the name is held by a download waiting in the list that hasn't been given its file yet (only its name
/// holds the place), and "name (2)" is a file already there: it comes back as "name (3)".
#[test]
fn undo_skips_a_name_held_by_a_waiting_download_and_a_file_on_the_disk() {
    let dir = folder("undo-held-waiting");
    let m = Manager::open(&dir).unwrap();
    m.use_trash_folder(&dir.join("system-trash"));
    let id = idle_stream(&m, &dir, "Clip.mp4");
    m.remove(&[id], true);
    let waiting = m.add(NewDownload { name: Some("clip.mp4".into()), start: false, ..new("http://127.0.0.1:9/clip.mp4".into(), &dir) });
    std::fs::create_dir_all(dir.join("files")).unwrap();
    std::fs::write(dir.join("files").join("Clip (2).mp4"), b"TEST already here").unwrap();
    assert_eq!(m.undo_remove(), 1);
    let rows = m.rows();
    assert_eq!(rows.iter().find(|r| r.id == waiting).unwrap().name, "clip.mp4");
    assert_eq!(rows.iter().find(|r| r.id != waiting).unwrap().name, "Clip (3).mp4");
}
