//! What the window tests share: a download list of every kind of download, held by a fake engine that does what
//! the real one does to the list and remembers each call, and a fixed clock.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use hd_core::format::FileKind;
use hd_core::manager::{Row, Status};
use hdm_app::engine::Engine;

/// 4 Dec 2026 at 12:00 in the computer's time zone, so "Today at …" reads the same on every run.
pub fn noon() -> i64 {
    use chrono::{Local, TimeZone};
    Local.with_ymd_and_hms(2026, 12, 4, 12, 0, 0).single().unwrap().timestamp()
}

pub fn row(id: u64, name: &str, status: Status) -> Row {
    let finished = status == Status::Finished;
    let running = status.is_running();
    Row {
        id,
        name: name.into(),
        kind: FileKind::of(name),
        status_text: hd_core::format::status_text(&status, (!finished).then_some(0.47)),
        status,
        downloaded: if finished { 2_400_000 } else { 2_800_000_000 },
        size: Some(if finished { 2_400_000 } else { 5_900_000_000 }),
        fraction: Some(if finished { 1.0 } else { 0.47 }),
        speed: if running { 9_100_000 } else { 0 },
        time_left: running.then_some(360),
        active_connections: if running { 4 } else { 0 },
        allowed_connections: 32,
        sources_in_use: 1,
        sources_known: 1,
        connections_text: if running { "4 / 32".into() } else { "4".into() },
        mirrors_text: if running { "1 / 1".into() } else { "1 of 1".into() },
        connections_sort: 4,
        mirrors_sort: 1,
        added: (noon() - 3_600 * id as i64) as u64,
        finished: finished.then(|| (noon() - 1_800) as u64),
        folder: PathBuf::from("/Users/test/Downloads"),
        url: format!("https://example.org/files/{name}"),
        path: Some(PathBuf::from(format!("/Users/test/Downloads/{name}"))),
        live: if running { vec!["example.org — 4 connections".into()] } else { Vec::new() },
        resumable: true,
        needs_login: None,
        note: String::new(),
    }
}

/// Eight downloads as the mockup `main` draws them, newest first.
pub fn sample() -> Vec<Row> {
    let mut big = row(1, "ubuntu-24.04-desktop-amd64.iso", Status::Downloading);
    big.mirrors_text = "2 / 3".into();
    let mut bunny = row(2, "Big Buck Bunny.mp4", Status::Downloading);
    bunny.note = "for the demo".into();
    bunny.fraction = Some(0.12);
    bunny.status_text = "Downloading 12%".into();
    let mut photos = row(3, "photos-2026.zip", Status::Paused);
    photos.note = "Anna's trip".into();
    photos.fraction = Some(0.63);
    photos.status_text = "Paused 63%".into();
    let mut setup = row(4, "setup-tools.dmg", Status::Waiting);
    setup.status_text = "Waiting".into();
    setup.downloaded = 0;
    setup.fraction = Some(0.0);
    let mut podcast = row(5, "podcast-ep12.mp3", Status::Failed("404 Not Found".into()));
    podcast.downloaded = 0;
    podcast.size = None;
    podcast.fraction = None;
    let mut report = row(6, "report.pdf", Status::Finished);
    report.note = "tax 2026".into();
    let readme = row(7, "README.md", Status::Finished);
    let archive = row(8, "archive-part2.rar", Status::Finished);
    vec![big, bunny, photos, setup, podcast, report, readme, archive]
}

#[derive(Default)]
pub struct State {
    pub rows: Vec<Row>,
    pub queue_running: bool,
    pub calls: Vec<String>,
    pub removed: Vec<Row>,
}

/// A fake engine over a shared list; the test keeps a handle to look at it.
#[derive(Clone, Default)]
pub struct Fake(pub Arc<Mutex<State>>);

impl Fake {
    pub fn with(rows: Vec<Row>) -> Fake {
        Fake(Arc::new(Mutex::new(State { rows, ..Default::default() })))
    }
    pub fn calls(&self) -> Vec<String> {
        self.0.lock().unwrap().calls.clone()
    }
    pub fn ids(&self) -> Vec<u64> {
        self.0.lock().unwrap().rows.iter().map(|r| r.id).collect()
    }
    fn call(&self, what: String) {
        self.0.lock().unwrap().calls.push(what);
    }
}

impl Engine for Fake {
    fn rows(&self) -> Vec<Row> {
        self.0.lock().unwrap().rows.clone()
    }
    fn queue_running(&self) -> bool {
        self.0.lock().unwrap().queue_running
    }
    fn queue_text(&self) -> Option<String> {
        let s = self.0.lock().unwrap();
        let waiting = s.rows.iter().filter(|r| r.status == Status::Waiting).count();
        // As the engine words it (Manager::queue_text).
        match (s.queue_running, waiting) {
            (true, 0) => Some("Queue running".into()),
            (true, n) => Some(format!("Queue running, {n} waiting")),
            (false, 0) => None,
            (false, n) => Some(format!("Queue stopped, {n} waiting")),
        }
    }
    fn any_running(&self) -> bool {
        self.0.lock().unwrap().rows.iter().any(|r| r.status.is_running())
    }
    fn resume(&self, ids: &[u64]) {
        self.call(format!("resume {ids:?}"));
    }
    fn pause(&self, ids: &[u64]) {
        self.call(format!("pause {ids:?}"));
    }
    fn pause_all(&self) {
        self.call("pause_all".into());
    }
    fn restart(&self, ids: &[u64]) {
        self.call(format!("restart {ids:?}"));
    }
    fn start_queue(&self) {
        self.call("start_queue".into());
        self.0.lock().unwrap().queue_running = true;
    }
    fn stop_queue(&self) {
        self.call("stop_queue".into());
        self.0.lock().unwrap().queue_running = false;
    }
    fn remove(&self, ids: &[u64], delete_files: bool) -> Vec<PathBuf> {
        self.call(format!("remove {ids:?} files {delete_files}"));
        let mut s = self.0.lock().unwrap();
        let (gone, kept): (Vec<Row>, Vec<Row>) = s.rows.drain(..).partition(|r| ids.contains(&r.id));
        s.rows = kept;
        s.removed = gone;
        Vec::new()
    }
    fn remove_for_good(&self, ids: &[u64]) -> Vec<PathBuf> {
        self.call(format!("remove_for_good {ids:?}"));
        let mut s = self.0.lock().unwrap();
        s.rows.retain(|r| !ids.contains(&r.id));
        s.removed.clear();
        Vec::new()
    }
    fn undo_remove(&self) -> usize {
        self.call("undo_remove".into());
        let mut s = self.0.lock().unwrap();
        let back = std::mem::take(&mut s.removed);
        let n = back.len();
        s.rows.extend(back);
        s.rows.sort_by_key(|r| r.id);
        n
    }
    fn set_connections(&self, id: u64, n: u32) {
        self.call(format!("set_connections {id} {n}"));
    }
}
