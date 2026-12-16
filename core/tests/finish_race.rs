//! A Restart or Delete pressed while a download finishes (SPECIFICATION.md Part I §10): its MP3 made, its pieces
//! joined, or its S31 move into its category's folder (§21), a copy on Android's shared storage. The finish looks for
//! one again once those steps end: a Restart throws the file away and starts over, and a deleted download's file goes
//! as its Delete said. Before, one pressed during the move was lost: the download read Finished, or its moved file
//! stayed behind with no download.

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hd_core::manager::{Manager, NewDownload, Row, Status};
use hd_mock::{MockFile, MockServer};

const SIZE: usize = 1 << 20;

/// What the `on_moving` hook does, on the download's own thread, just before its file moves into Music.
#[derive(Clone, Copy, PartialEq)]
enum Press {
    Restart,
    /// Delete, sending the file to the Trash (the system's, or the app's own on Android).
    Delete,
    /// Delete Files for Good.
    Erase,
    /// Delete, keeping the file.
    Remove,
    /// Restart, then Delete before the run ends.
    RestartThenDelete,
}

struct Run {
    m: Manager,
    id: u64,
    files: PathBuf,
    trash: PathBuf,
    moves: Arc<AtomicUsize>,
    _rt: tokio::runtime::Runtime,
    _s: MockServer,
    _dir: common::Scratch,
}

fn row(m: &Manager, id: u64) -> Option<Row> {
    m.rows().into_iter().find(|r| r.id == id)
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(30);
    while !done() {
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Downloads `song.mp3` with S31 on and presses `press` once, while it moves. With `apart`, the Delete is pressed
/// from another thread and the move goes on a moment later, so it ends while the Delete waits for it; otherwise the
/// Delete stops waiting first (the move holds it longer) and the finish ends after it.
fn run(name: &str, press: Press, app_trash: bool, apart: bool) -> Run {
    let dir = common::Scratch::new(name);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    s.put("/song.mp3", MockFile::new(vec![7u8; SIZE]));
    let files = dir.join("Downloads");
    std::fs::create_dir_all(&files).unwrap();
    let m = Manager::open(&dir.join("data")).unwrap();
    let trash = dir.join("Trash");
    if app_trash {
        m.use_app_trash(&trash);
    } else {
        m.use_trash_folder(&trash);
    }
    let moves = Arc::new(AtomicUsize::new(0));
    let (at_move, count) = (m.clone(), moves.clone());
    m.on_moving(move |id| {
        if count.fetch_add(1, Ordering::SeqCst) > 0 {
            return;
        }
        let m = at_move.clone();
        let pressed = move || match press {
            Press::Restart => m.restart(&[id]),
            Press::Delete => drop(m.remove(&[id], true)),
            Press::Erase => drop(m.remove_for_good(&[id])),
            Press::Remove => drop(m.remove(&[id], false)),
            Press::RestartThenDelete => {
                m.restart(&[id]);
                drop(m.remove(&[id], true));
            }
        };
        if apart {
            std::thread::spawn(pressed);
            std::thread::sleep(Duration::from_millis(300));
        } else {
            pressed();
        }
    });
    let id = m.add(NewDownload { url: s.url("/song.mp3"), folder: files.clone(), connections: 2, start: true, ..Default::default() });
    Run { m, id, files, trash, moves, _rt: rt, _s: s, _dir: dir }
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|d| d.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// The files in a folder and the folders under it, by their path under it.
fn tree(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for d in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = d.file_name().to_string_lossy().into_owned();
        if d.path().is_dir() {
            found.extend(tree(&d.path()).into_iter().map(|n| format!("{name}/{n}")));
        } else {
            found.push(name);
        }
    }
    found.sort();
    found
}

/// Waits until the download's folder holds `expected`, or 15 s (a Delete pressed on the download's own thread waits
/// 5 s for the finish it holds up), and says what it held.
fn settled(r: &Run, expected: &[&str]) -> Vec<String> {
    wait("the hook never ran", || r.moves.load(Ordering::SeqCst) > 0);
    let until = Instant::now() + Duration::from_secs(15);
    while tree(&r.files) != expected && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    // Anything still to come (a second copy, a stray name) comes in this time.
    std::thread::sleep(Duration::from_millis(300));
    tree(&r.files)
}

#[test]
fn a_restart_pressed_while_a_download_moves_into_its_category_downloads_it_again() {
    let r = run("finish-race-restart", Press::Restart, false, false);
    let moved = r.files.join("Music/song.mp3");
    wait("it never finished again", || {
        r.moves.load(Ordering::SeqCst) >= 2 && row(&r.m, r.id).is_some_and(|x| x.status == Status::Finished)
    });
    let x = row(&r.m, r.id).unwrap();
    assert_eq!(x.path.as_deref(), Some(moved.as_path()), "the second run's file, in Music under its own name");
    assert_eq!(std::fs::metadata(&moved).unwrap().len(), SIZE as u64);
    assert_eq!(tree(&r.files), ["Music/song.mp3"], "the first run's file was thrown away");
}

/// Presses a Delete while the download moves; `expected` is what its folder holds once it is over.
fn deleted(name: &str, press: Press, app_trash: bool, apart: bool, expected: &[&str]) -> Run {
    let r = run(name, press, app_trash, apart);
    assert_eq!(settled(&r, expected), expected, "apart {apart}: what the download's folder held");
    assert!(row(&r.m, r.id).is_none(), "the Delete took the row");
    r
}

#[test]
fn a_delete_pressed_while_a_download_moves_sends_the_moved_file_to_the_trash() {
    for apart in [false, true] {
        let r = deleted(&format!("finish-race-delete-{apart}"), Press::Delete, false, apart, &[]);
        assert_eq!(names(&r.trash), ["song.mp3"], "apart {apart}");
        // Undo brings it back Finished, where it was when it went (its file is put back from the Trash itself).
        assert_eq!(r.m.undo_remove(), 1);
        let x = row(&r.m, r.id).unwrap();
        assert_eq!(x.status, Status::Finished, "apart {apart}");
        assert_eq!(x.path, Some(r.files.join("Music/song.mp3")), "apart {apart}");
    }
}

#[test]
fn a_delete_pressed_while_a_download_moves_puts_it_in_the_apps_trash_with_its_file() {
    for apart in [false, true] {
        let r = deleted(&format!("finish-race-app-trash-{apart}"), Press::Delete, true, apart, &[]);
        let items = r.m.trash_items();
        assert_eq!(items.len(), 1, "apart {apart}");
        assert_eq!(items[0].name, "song.mp3");
        assert_eq!(items[0].size, SIZE as u64, "apart {apart}: the item holds the whole file");
        // Undo puts back the download, Finished, and its file.
        assert_eq!(r.m.undo_remove(), 1);
        let x = row(&r.m, r.id).unwrap();
        assert_eq!(x.status, Status::Finished, "apart {apart}");
        let back = x.path.expect("a file");
        assert_eq!(std::fs::metadata(&back).unwrap().len(), SIZE as u64, "apart {apart}: {back:?}");
    }
}

#[test]
fn a_delete_for_good_pressed_while_a_download_moves_erases_the_moved_file() {
    for apart in [false, true] {
        let r = deleted(&format!("finish-race-erase-{apart}"), Press::Erase, false, apart, &[]);
        assert_eq!(names(&r.trash), Vec::<String>::new(), "apart {apart}: erased, not put in the Trash");
    }
}

#[test]
fn a_delete_pressed_after_a_restart_while_a_download_moves_sends_the_moved_file_to_the_trash() {
    let r = deleted("finish-race-restart-delete", Press::RestartThenDelete, false, false, &[]);
    assert_eq!(names(&r.trash), ["song.mp3"]);
}

#[test]
fn a_delete_keeping_files_pressed_while_a_download_moves_keeps_the_moved_file() {
    let r = deleted("finish-race-keep", Press::Remove, false, false, &["Music/song.mp3"]);
    assert_eq!(names(&r.trash), Vec::<String>::new());
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for d in std::fs::read_dir(from).unwrap().flatten() {
        if d.path().is_dir() {
            copy_tree(&d.path(), &to.join(d.file_name()));
        } else {
            std::fs::copy(d.path(), to.join(d.file_name())).unwrap();
        }
    }
}

/// The app killed while a download's file is copied into Music (Android's shared storage): what the disk and the list
/// hold then, copied aside when the move begins, with `cut` making the copy's state. Returns the launch's folder.
fn killed_mid_copy(name: &str, cut: impl Fn(&Path) + Send + Sync + 'static) -> (Manager, u64, PathBuf, common::Scratch) {
    let dir = common::Scratch::new(name);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    s.put("/song.mp3", MockFile::new(vec![7u8; SIZE]));
    let files = dir.join("Downloads");
    std::fs::create_dir_all(&files).unwrap();
    let m = Manager::open(&dir.join("data")).unwrap();
    let (root, data, first) = (dir.join("after"), dir.join("data"), files.clone());
    let snap = root.clone();
    m.on_moving(move |_| {
        copy_tree(&data, &snap.join("data"));
        copy_tree(&first, &snap.join("Downloads"));
        std::fs::create_dir_all(snap.join("Downloads/Music")).unwrap();
        cut(&snap.join("Downloads"));
    });
    let id = m.add(NewDownload { url: s.url("/song.mp3"), folder: files.clone(), connections: 2, start: true, ..Default::default() });
    wait("it never finished", || row(&m, id).is_some_and(|x| x.status == Status::Finished));
    drop(m);
    // The list names the first folder: it names the copy's, as the app's own list would after the kill.
    let json = |p: &Path| serde_json::to_string(p).unwrap().trim_matches('"').to_string();
    let after = root.join("Downloads");
    for f in [root.join("data/downloads.json"), root.join(format!("data/state/{id}.json"))] {
        if let Ok(t) = std::fs::read_to_string(&f) {
            std::fs::write(&f, t.replace(&json(&files), &json(&after))).unwrap();
        }
    }
    let m = Manager::open(&root.join("data")).unwrap();
    (m, id, after, dir)
}

/// A launch after a kill mid-copy finds the download Finished and its file whole in Music, under its own name, with
/// no half copy or first file left; before, it read Paused at 0 and a Resume downloaded it again as "song (2).mp3".
fn launched_whole(m: &Manager, id: u64, files: &Path) {
    let moved = files.join("Music/song.mp3");
    let until = Instant::now() + Duration::from_secs(15);
    while tree(files) != ["Music/song.mp3"] && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(tree(files), ["Music/song.mp3"]);
    let x = row(m, id).unwrap();
    assert_eq!(x.status, Status::Finished);
    assert_eq!(x.path.as_deref(), Some(moved.as_path()));
    assert_eq!(std::fs::metadata(&moved).unwrap().len(), SIZE as u64);
}

#[test]
fn a_launch_after_the_app_was_killed_mid_copy_finishes_the_move() {
    let (m, id, files, _dir) = killed_mid_copy("finish-race-killed-copying", |files| {
        std::fs::write(files.join("Music/song.mp3.hdpart"), vec![7u8; SIZE / 2]).unwrap();
    });
    // At launch it reads Finished at once, in its first place until it has moved.
    assert_eq!(row(&m, id).unwrap().status, Status::Finished);
    launched_whole(&m, id, &files);
}

#[test]
fn a_launch_after_the_app_was_killed_once_the_copy_was_whole_keeps_the_copy() {
    let (m, id, files, _dir) = killed_mid_copy("finish-race-killed-copied", |files| {
        std::fs::write(files.join("Music/song.mp3"), vec![7u8; SIZE]).unwrap();
    });
    launched_whole(&m, id, &files);
}
