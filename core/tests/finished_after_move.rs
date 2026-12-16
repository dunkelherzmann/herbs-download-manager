//! A download that S31 moves into its category's folder (SPECIFICATION.md Part I §21) reads Finished only once it is
//! there: the path its row shows the moment it reads Finished is the file's last place, whole, so a notification or an
//! Open made from it then opens the file. Android's shared storage refuses hard links, so the move copies there; the
//! copy's last step removes the first file, and a Finished row still naming it named a file that was gone.

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hd_core::manager::{Manager, NewDownload, Row, Status};
use hd_mock::{MockFile, MockServer};

fn server(name: &str, body: &[u8]) -> (tokio::runtime::Runtime, MockServer) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    s.put(&format!("/{name}"), MockFile::new(body.to_vec()));
    (rt, s)
}

#[cfg(unix)]
fn inode(p: &Path) -> u64 {
    std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(p).unwrap())
}

#[cfg(windows)]
fn inode(p: &Path) -> u64 {
    // Windows' file index needs a handle; the created time tells a copy (new now) from the same file just as well.
    std::fs::metadata(p).unwrap().created().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64
}

fn row(m: &Manager, id: u64) -> Row {
    m.rows().into_iter().find(|r| r.id == id).unwrap()
}

/// What a Finished row named, and whether that file was there, whole, when it was read.
type Reading = (Option<PathBuf>, Option<u64>);
type Seen = Arc<Mutex<Vec<Reading>>>;

fn look(m: &Manager, id: u64, seen: &Seen) {
    let r = row(m, id);
    if r.status == Status::Finished {
        let size = r.path.as_deref().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len());
        seen.lock().unwrap().push((r.path, size));
    }
}

/// Downloads `song.mp3` with S31 on, reading its row at the moment it is marked Finished and, from another thread,
/// as often as it can until its file is in Music.
fn download(name: &str, copy: bool) -> (PathBuf, Vec<Reading>) {
    let dir = common::Scratch::new(name);
    let body = vec![7u8; 4 << 20];
    let (_rt, s) = server("song.mp3", &body);
    let files = dir.join("Downloads");
    std::fs::create_dir_all(&files).unwrap();
    let m = Manager::open(&dir.join("data")).unwrap();
    m.use_trash_folder(&dir.join("Trash"));
    if copy {
        hd_core::names::refuse_links_for_tests(true);
    }
    let seen: Seen = Arc::default();
    let marked = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (at_mark, said, told) = (m.clone(), seen.clone(), marked.clone());
    m.on_marked_finished(move |id| {
        look(&at_mark, id, &said);
        told.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    // The file's number on the disk just before it moves: a hard link keeps it, a copy is a new file.
    let before = Arc::new(Mutex::new(None));
    let (saved, number) = (files.join("song.mp3"), before.clone());
    m.on_moving(move |_| *number.lock().unwrap() = Some(inode(&saved)));
    let id = m.add(NewDownload { url: s.url("/song.mp3"), folder: files.clone(), connections: 2, start: true, ..Default::default() });
    let moved = files.join("Music/song.mp3");
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        look(&m, id, &seen);
        let r = row(&m, id);
        if r.status == Status::Finished && r.path.as_deref() == Some(moved.as_path()) {
            break;
        }
        assert!(Instant::now() < until, "{:?} at {:?}", r.status, r.path);
    }
    // The hook runs on the download's thread just after it is marked: its reading may come a moment after ours.
    while !marked.load(std::sync::atomic::Ordering::SeqCst) {
        assert!(Instant::now() < until, "the hook never ran");
        std::thread::sleep(Duration::from_millis(5));
    }
    hd_core::names::refuse_links_for_tests(false);
    assert_eq!(std::fs::metadata(&moved).unwrap().len(), body.len() as u64);
    let before = before.lock().unwrap().expect("it moved");
    // Android refuses hard links in the tests' folder as on its shared storage: there the move copies either way.
    if copy || !cfg!(target_os = "android") {
        assert_eq!(before == inode(&moved), !copy, "a copy is a new file, a hard link the same one");
    }
    let seen = seen.lock().unwrap().clone();
    (moved, seen)
}

fn every_finished_row_names_the_whole_moved_file(moved: &Path, seen: &[Reading]) {
    assert!(!seen.is_empty(), "never read Finished");
    for (path, size) in seen {
        assert_eq!(path.as_deref(), Some(moved), "a Finished row named another place");
        assert_eq!(*size, Some(4 << 20), "a Finished row named {path:?}, not there whole");
    }
}

#[test]
fn a_finished_row_names_the_file_in_its_categorys_folder_whether_the_move_links_or_copies() {
    // One after the other: refusing links holds for the whole process. A copy is how Android's shared storage moves,
    // where a hard link is refused and the first file is removed once the copy is whole.
    for (name, copy) in [("finished-after-move-link", false), ("finished-after-move-copy", true)] {
        let (moved, seen) = download(name, copy);
        every_finished_row_names_the_whole_moved_file(&moved, &seen);
    }
}
