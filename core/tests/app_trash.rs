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
