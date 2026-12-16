//! A real kill mid-save (SPECIFICATION.md §10, Stop and resume): a child process saves the list and every download's
//! resume state in a loop and is killed for real while it writes (SIGKILL on the Mac and Linux, TerminateProcess on
//! Windows: `Child::kill`), round after round. After each kill the list must load whole, nothing set aside as damaged,
//! every download back and Paused (the list saved before the kill may say it was downloading), and each resume state
//! readable, its ranges from one save, not a mix. A plain write in place of the temporary file and rename fails it.
//!
//! The child is this test binary run again for `child_saves_until_killed`, with `HD_KILL_CHILD` naming its folder.

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use hd_core::manager::{Manager, NewDownload, Status};
use hd_core::scratch::Scratch;
use hd_core::segments::Segment;
use hd_core::transfer::{ResumeState, SavedSource, SourceStatus};

const DOWNLOADS: u64 = 30;
const ROUNDS: u64 = 60;
const SIZE: u64 = 1 << 30;
const PARTS: u64 = 4;
const CHILD: &str = "HD_KILL_CHILD";
const READY: &str = "kill-child ready";

fn state_file(dir: &Path, id: u64) -> PathBuf {
    dir.join("state").join(format!("{id}.json"))
}

/// Download `id`'s resume state at save number `round`: every range has moved on by the same `round` bytes.
fn state(dir: &Path, id: u64, round: u64) -> ResumeState {
    let part = SIZE / PARTS;
    ResumeState {
        url: format!("http://example.com/test-{id}.bin"),
        dest: dir.join("files").join(format!("test-{id}.bin")),
        size: Some(SIZE),
        resumable: true,
        segments: (0..PARTS)
            .map(|p| Segment { start: p * part, end: (p + 1) * part, pos: p * part + round % part, owner: None })
            .collect(),
        sources: vec![SavedSource {
            url: format!("http://example.com/test-{id}.bin"),
            validator: Some("\"v1\"".into()),
            enabled: true,
            status: SourceStatus::Working,
        }],
        announced: None,
        server_date: None,
    }
}

/// The child: saves the list (a note per save, long enough that the list takes a while to write) and the resume
/// states until it is killed. It stops by itself after 30 s, so a parent that died never leaves it running.
#[test]
fn child_saves_until_killed() {
    let Some(dir) = std::env::var_os(CHILD).map(PathBuf::from) else { return };
    let m = Manager::open(&dir).unwrap();
    let ids: Vec<u64> = m.rows().iter().map(|r| r.id).collect();
    println!("{READY}");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let until = Instant::now() + Duration::from_secs(30);
    let mut round = 1;
    while Instant::now() < until {
        for &id in &ids {
            m.set_note(id, &format!("TEST note {round} {}", "x".repeat(1000 + (round % 500) as usize)));
            state(&dir, id, round).save(&state_file(&dir, id)).unwrap();
            round += 1;
        }
    }
    std::process::exit(0);
}

/// Next number of a small fixed sequence, so every run kills at the same moments.
fn next(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    *seed >> 33
}

/// Rewrites the list as a crash would leave it: every download still downloading.
fn mark_downloading(dir: &Path) {
    let path = dir.join("downloads.json");
    let mut list: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    for entry in list.as_array_mut().unwrap() {
        entry["status"] = serde_json::json!("Downloading");
    }
    std::fs::write(&path, serde_json::to_vec_pretty(&list).unwrap()).unwrap();
}

/// Runs the child and kills it: odd rounds `wait` ms after it starts (while it opens the list and makes its first
/// save), even rounds `wait` ms after it says it is saving.
fn kill_child(dir: &Path, round: u64, wait: u64) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_saves_until_killed", "--nocapture", "--test-threads=1"])
        .env(CHILD, dir)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    if round.is_multiple_of(2) {
        let out = child.stdout.take().unwrap();
        let ready = std::io::BufReader::new(out).lines().map_while(Result::ok).any(|l| l.contains(READY));
        assert!(ready, "round {round}: the child ended without saving");
    }
    std::thread::sleep(Duration::from_millis(wait));
    child.kill().unwrap();
    let status = child.wait().unwrap();
    assert!(!status.success(), "round {round}: the child finished before it was killed");
}

/// What a launch after the kill finds.
fn check(dir: &Path, ids: &[u64], round: u64) {
    let m = Manager::open(dir).unwrap();
    assert!(m.damaged().is_empty(), "round {round}: a save left a damaged file: {:?}", m.damaged());
    let rows = m.rows();
    let mut found: Vec<u64> = rows.iter().map(|r| r.id).collect();
    found.sort();
    assert_eq!(found, ids, "round {round}: downloads lost");
    for row in &rows {
        assert_eq!(row.status, Status::Paused, "round {round}: download {} came back {:?}", row.id, row.status);
        let saved = ResumeState::load(&state_file(dir, row.id))
            .unwrap_or_else(|e| panic!("round {round}: download {}'s resume state can't be read: {e}", row.id));
        let moved: Vec<u64> = saved.segments.iter().map(|g| g.pos - g.start).collect();
        assert_eq!(saved.size, Some(SIZE), "round {round}: download {}", row.id);
        assert_eq!(saved.segments.len() as u64, PARTS, "round {round}: download {}", row.id);
        assert!(moved.iter().all(|&b| b == moved[0]), "round {round}: download {} mixes saves: {moved:?}", row.id);
        assert_eq!(saved, state(dir, row.id, moved[0]), "round {round}: download {}", row.id);
        assert_eq!(row.downloaded, moved.iter().sum::<u64>(), "round {round}: download {}'s ranges", row.id);
    }
    m.quit(Duration::from_secs(5));
    // The child's first save may already have written them Paused: a list that still says downloading must too.
    mark_downloading(dir);
    let m = Manager::open(dir).unwrap();
    let running: Vec<_> = m.rows().into_iter().filter(|r| r.status != Status::Paused).map(|r| (r.id, r.status)).collect();
    assert!(running.is_empty(), "round {round}: downloads that were running came back {running:?}");
    m.quit(Duration::from_secs(5));
}

#[test]
fn saved_state_survives_a_kill_mid_save() {
    if std::env::var_os(CHILD).is_some() {
        return;
    }
    let dir = Scratch::dir("kill-mid-save");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let mut ids = {
        let m = Manager::open(&dir).unwrap();
        let ids: Vec<u64> = (0..DOWNLOADS)
            .map(|i| {
                m.add(NewDownload {
                    url: format!("http://example.com/test-{i}.bin"),
                    folder: dir.join("files"),
                    start: false,
                    ..Default::default()
                })
            })
            .collect();
        m.quit(Duration::from_secs(5));
        ids
    };
    ids.sort();
    for &id in &ids {
        state(&dir, id, 0).save(&state_file(&dir, id)).unwrap();
    }
    let mut seed = 7;
    for round in 1..=ROUNDS {
        mark_downloading(&dir);
        let wait = if round % 2 == 0 { next(&mut seed) % 40 } else { 20 + next(&mut seed) % 120 };
        kill_child(&dir, round, wait);
        check(&dir, &ids, round);
    }
}
