//! Undo after a Delete that stopped waiting for a finishing download (SPECIFICATION.md Part I §10): the row is back,
//! so its finish ends it Finished with its file, and what the Delete said no longer counts. Before, the finish still
//! sent the restored row's file to the Trash. With it, two other presses in the finish's last instants, and the resume
//! state of a run that stopped after its Delete.

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hd_core::manager::{Manager, NewDownload, Row, Status};
use hd_core::transfer::ResumeState;
use hd_mock::{MockFile, MockServer, pattern};

const SIZE: usize = 1 << 20;

struct Setup {
    m: Manager,
    files: PathBuf,
    trash: PathBuf,
    url: String,
    /// How often the hook ran.
    runs: Arc<AtomicUsize>,
    _rt: tokio::runtime::Runtime,
    _s: MockServer,
    dir: common::Scratch,
}

fn setup(name: &str, app_trash: bool) -> Setup {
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
    Setup { m, files, trash, url: s.url("/song.mp3"), runs: Arc::default(), _rt: rt, _s: s, dir }
}

impl Setup {
    fn add(&self) -> u64 {
        add(&self.m, &self.url, &self.files)
    }

    /// Runs `press` once, on the download's own thread, just before its file moves into Music (a Delete pressed
    /// there waits its 5 s, then leaves the file to the finish).
    fn at_move(&self, press: impl Fn(&Manager, u64) + Send + Sync + 'static) {
        self.m.on_moving(self.once(press));
    }

    fn once(&self, press: impl Fn(&Manager, u64) + Send + Sync + 'static) -> impl Fn(u64) + Send + Sync + 'static {
        let (m, runs) = (self.m.clone(), self.runs.clone());
        move |id| {
            if runs.fetch_add(1, Ordering::SeqCst) == 0 {
                press(&m, id);
            }
        }
    }

    fn state(&self, id: u64) -> PathBuf {
        self.dir.join(format!("data/state/{id}.json"))
    }

    /// The one row, Finished with its whole file in Music, and nothing in the Trash.
    fn finished_in_music(&self, case: &str) -> Row {
        wait(&format!("{case}: it never finished"), || self.m.rows().iter().any(|r| r.status == Status::Finished));
        // Anything the finish still did with the file (the Trash) comes in this time.
        std::thread::sleep(Duration::from_millis(300));
        let rows = self.m.rows();
        assert_eq!(rows.len(), 1, "{case}");
        let moved = self.files.join("Music/song.mp3");
        assert_eq!(rows[0].path.as_deref(), Some(moved.as_path()), "{case}");
        assert_eq!(tree(&self.files), ["Music/song.mp3"], "{case}");
        assert_eq!(std::fs::metadata(&moved).unwrap().len(), SIZE as u64, "{case}");
        assert_eq!(tree(&self.trash), Vec::<String>::new(), "{case}: the Trash");
        assert!(!self.state(rows[0].id).exists(), "{case}: a Finished download has no resume state");
        rows[0].clone()
    }
}

fn add(m: &Manager, url: &str, folder: &Path) -> u64 {
    m.add(NewDownload { url: url.into(), folder: folder.into(), connections: 2, start: true, ..Default::default() })
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(30);
    while !done() {
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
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

#[test]
fn an_undo_before_the_finish_ends_keeps_the_file() {
    for (app_trash, delete_files) in [(false, true), (true, true), (true, false)] {
        let case = format!("app trash {app_trash}, files {delete_files}");
        let s = setup(&format!("undo-late-{app_trash}-{delete_files}"), app_trash);
        s.at_move(move |m, id| {
            m.remove(&[id], delete_files);
            assert!(m.rows().is_empty());
            assert_eq!(m.undo_remove(), 1);
        });
        let id = s.add();
        assert_eq!(s.finished_in_music(&case).id, id, "{case}");
        assert_eq!(s.m.undo_remove(), 0, "{case}: a second Undo does nothing");
    }
}

#[test]
fn an_undo_in_the_last_instant_before_it_reads_finished_keeps_the_file() {
    let s = setup("undo-late-last-instant", false);
    s.m.on_finishing(s.once(|m, id| {
        m.remove(&[id], true);
        assert_eq!(m.undo_remove(), 1);
    }));
    s.add();
    s.finished_in_music("last instant");
}

#[test]
fn a_second_delete_after_the_undo_sends_the_file_to_the_trash() {
    let s = setup("undo-late-deleted-again", false);
    s.at_move(|m, id| {
        // Kept by the first Delete, trashed by the second: the first one's word is gone with its Undo.
        m.remove(&[id], false);
        assert_eq!(m.undo_remove(), 1);
        m.remove(&[id], true);
    });
    s.add();
    wait("its file never went to the Trash", || tree(&s.trash) == ["song.mp3"]);
    assert_eq!(tree(&s.files), Vec::<String>::new());
    assert!(s.m.rows().is_empty());
}

/// A download added between the Delete and its Undo takes the freed number, so the one put back gets another; its
/// finish still finds it.
#[test]
fn an_undo_under_a_new_number_still_gets_its_file() {
    let s = setup("undo-late-renumbered", false);
    let other = s.dir.join("Other");
    let (url, folder) = (s.url.replace("song.mp3", "gone.bin"), other);
    s.at_move(move |m, id| {
        m.remove(&[id], true);
        assert_eq!(add(m, &url, &folder), id, "the freed number is used again");
        assert_eq!(m.undo_remove(), 1);
    });
    let id = s.add();
    wait("it never finished", || s.m.rows().iter().any(|r| r.status == Status::Finished));
    let moved = s.files.join("Music/song.mp3");
    let row = s.m.rows().into_iter().find(|r| r.status == Status::Finished).unwrap();
    assert_ne!(row.id, id);
    assert_eq!(row.path.as_deref(), Some(moved.as_path()));
    std::thread::sleep(Duration::from_millis(300));
    assert!(moved.is_file());
    assert_eq!(tree(&s.trash), Vec::<String>::new());
}

#[test]
fn a_delete_that_took_the_finished_file_keeps_no_resume_state_for_undo() {
    for app_trash in [false, true] {
        let s = setup(&format!("undo-late-state-{app_trash}"), app_trash);
        let state = s.state(1);
        s.at_move(move |m, id| {
            assert_eq!(id, 1);
            std::fs::create_dir_all(state.parent().unwrap()).unwrap();
            std::fs::write(&state, "{}").unwrap();
            // From another thread, so the move ends while the Delete waits for it.
            let m = m.clone();
            std::thread::spawn(move || m.remove(&[id], true));
            std::thread::sleep(Duration::from_millis(300));
        });
        let id = s.add();
        wait("the Delete never took the file", || !tree(&s.trash).is_empty() && s.m.rows().is_empty());
        wait("the Delete was never remembered", || s.m.undo_remove() == 1);
        assert_eq!(s.m.rows()[0].status, Status::Finished, "app trash {app_trash}");
        assert!(!s.state(id).exists(), "app trash {app_trash}: a stale resume state beside a Finished row");
    }
}

#[test]
fn a_restart_in_the_last_instant_before_it_reads_finished_downloads_it_again() {
    let s = setup("undo-late-restart", false);
    s.m.on_finishing(s.once(|m, id| m.restart(&[id])));
    s.add();
    wait("it wasn't downloaded again", || s.runs.load(Ordering::SeqCst) == 2);
    s.finished_in_music("restarted");
}

/// Bytes a resume state counts as downloaded; 0 without one.
fn saved(file: &Path) -> u64 {
    ResumeState::load(file).map_or(0, |s| s.segments.iter().map(|g| g.pos - g.start).sum())
}

/// A slow download, deleted (its files kept) well after its last saved resume state; the Delete doesn't wait for its
/// run, which saves a newer one as it stops. Returns its number and what the state the Delete kept counts.
fn deleted_before_it_stopped(s: &Setup, data: &[u8]) -> (u64, u64) {
    let mut file = MockFile::new(data.to_vec());
    // Over 5 s of it: a running download's state is saved every 5 s.
    file.rate = Some(1 << 19);
    s._s.put("/slow.bin", file);
    let id = add(&s.m, &s.url.replace("song.mp3", "slow.bin"), &s.files);
    let state = s.state(id);
    let downloaded = || s.m.rows().iter().find(|r| r.id == id).unwrap().downloaded;
    wait("no resume state worth keeping", || saved(&state) > 0 && downloaded() > saved(&state) + (256 << 10));
    let kept = saved(&state);
    s.m.remove(&[id], false);
    wait("its run never saved a newer state", || saved(&state) > kept);
    // The run ends right after that save.
    std::thread::sleep(Duration::from_secs(1));
    (id, kept)
}

#[test]
fn an_undo_keeps_the_newer_resume_state_a_slow_stop_saved() {
    let s = setup("undo-late-newer-state", false);
    let data = pattern(12 << 20, 3);
    let (id, kept) = deleted_before_it_stopped(&s, &data);
    let newer = saved(&s.state(id));
    assert_eq!(s.m.undo_remove(), 1);
    assert_eq!(saved(&s.state(id)), newer, "the Delete had kept {kept}");
    wait("it never read Paused with what it has", || {
        let row = s.m.rows().remove(0);
        (row.status, row.downloaded) == (Status::Paused, newer)
    });
    s._s.put("/slow.bin", MockFile::new(data.clone()));
    s.m.resume(&[id]);
    wait("it never finished", || s.m.rows()[0].status == Status::Finished);
    assert!(std::fs::read(s.m.rows()[0].path.clone().unwrap()).unwrap() == data, "the file's bytes");
}

#[test]
fn an_undo_never_takes_another_downloads_resume_state() {
    let s = setup("undo-late-other-state", false);
    let data = pattern(12 << 20, 3);
    let (id, kept) = deleted_before_it_stopped(&s, &data);
    // Under its number, saved by the late stop of another download that had the number before it.
    let mut other = ResumeState::load(&s.state(id)).unwrap();
    other.dest = s.files.join("other.bin");
    other.save(&s.state(id)).unwrap();
    assert_eq!(s.m.undo_remove(), 1);
    assert_eq!(saved(&s.state(id)), kept);
    assert_eq!(ResumeState::load(&s.state(id)).unwrap().dest, s.files.join("slow.bin"));
}

#[test]
fn an_undo_never_counts_bytes_a_part_in_the_trash_may_lack() {
    let s = setup("undo-late-trashed-part", false);
    let data = pattern(12 << 20, 3);
    let (id, kept) = deleted_before_it_stopped(&s, &data);
    // As a Delete with its files leaves it, when the run outlasts the Delete's wait.
    std::fs::rename(s.files.join("slow.bin.hdpart"), s.dir.join("slow.bin.hdpart")).unwrap();
    assert_eq!(s.m.undo_remove(), 1);
    assert_eq!(saved(&s.state(id)), kept);
}

#[test]
fn an_undo_under_a_new_number_leaves_the_state_of_the_one_that_took_its_own() {
    let s = setup("undo-late-number-taken", false);
    let (id, kept) = deleted_before_it_stopped(&s, &pattern(12 << 20, 3));
    let taken = s.m.add(NewDownload { url: s.url.clone(), folder: s.files.clone(), start: false, ..Default::default() });
    assert_eq!(taken, id, "the freed number is used again");
    let theirs = saved(&s.state(id));
    assert_eq!(s.m.undo_remove(), 1);
    let back = s.m.rows().iter().map(|r| r.id).find(|r| *r != id).unwrap();
    assert_eq!((saved(&s.state(back)), saved(&s.state(id))), (kept, theirs));
}

/// Deleted before its first resume state, it has no file named in the list yet: its link says the late state is its
/// own. Another download in the list changes nothing.
#[test]
fn an_undo_of_one_deleted_before_its_first_state_goes_on_from_the_late_one() {
    let s = setup("undo-late-first-state", false);
    let mut file = MockFile::new(pattern(12 << 20, 3));
    file.rate = Some(1 << 19);
    s._s.put("/slow.bin", file);
    s.m.add(NewDownload { url: s.url.clone(), folder: s.files.clone(), start: false, ..Default::default() });
    let id = add(&s.m, &s.url.replace("song.mp3", "slow.bin"), &s.files);
    let row = || s.m.rows().into_iter().find(|r| r.id == id).unwrap();
    wait("nothing came", || row().downloaded > 256 << 10);
    let _ = std::fs::remove_file(s.state(id));
    s.m.remove(&[id], false);
    wait("its run never saved a state", || saved(&s.state(id)) > 0);
    std::thread::sleep(Duration::from_secs(1));
    let late = saved(&s.state(id));
    assert_eq!(s.m.undo_remove(), 1);
    assert_eq!((row().downloaded, saved(&s.state(id))), (late, late));
}
