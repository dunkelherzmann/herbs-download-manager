//! The download engine against the local test server (tools/hd-mock).

mod common;

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use hd_core::transfer::{self, Outcome, Progress, Request, Tuning};
use hd_mock::{MockFile, MockServer, pattern};

const MIB: usize = 1024 * 1024;

/// The test's own folder (with `files` in it for downloads), removed when the test ends.
fn folder(name: &str) -> common::Scratch {
    let dir = common::Scratch::new(&format!("engine-{name}"));
    dir
}

fn request(url: String, dir: &std::path::Path, connections: u32) -> Request {
    Request { url, folder: dir.to_path_buf(), name: None, connections, connections_per_server: 32, retries: 5, ..Request::default() }
}

/// How long a test waits for something the engine must do: generous, since on a loaded machine (8 copies of this
/// binary at once on Windows) a pause took over 5 s to end. The tests wait on the thing itself, so a fast machine
/// never waits this long; it only bounds a hang.
const PATIENCE: Duration = Duration::from_secs(60);

fn fast() -> Tuning {
    Tuning {
        stall_timeout: Duration::from_millis(500),
        retry_delays: vec![Duration::from_millis(50)],
        refusal_wait: Duration::from_millis(200),
        ..Tuning::default()
    }
}

async fn run(req: Request, tuning: Tuning) -> (Outcome, std::sync::Arc<Progress>) {
    let progress = Progress::new();
    let control = transfer::control();
    let outcome = tokio::time::timeout(
        Duration::from_secs(60),
        transfer::download(&hd_core::http::client(), req, tuning, progress.clone(), control.clone()),
    )
    .await
    .expect("the download should end");
    (outcome, progress)
}

fn finished(outcome: &Outcome) -> PathBuf {
    match outcome {
        Outcome::Finished(p) => p.clone(),
        other => panic!("expected Finished, got {other:?}"),
    }
}

/// A pause can come before the engine has begun (quitting, or Pause, right after a download is added): it's kept.
#[tokio::test(flavor = "multi_thread")]
async fn a_download_paused_before_it_begins_doesnt_run() {
    let s = MockServer::start().await.unwrap();
    s.put("/early.bin", MockFile::new(pattern(MIB, 7)));
    let dir = folder("paused-before");
    let control = transfer::control();
    control.pause();
    let outcome = transfer::download(&hd_core::http::client(), request(s.url("/early.bin"), &dir, 1), fast(), Progress::new(), control).await;
    assert_eq!(outcome, Outcome::Paused);
    assert_eq!(s.stats("/early.bin").requests, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_connection_downloads_the_whole_file() {
    let server = MockServer::start().await.unwrap();
    let data = pattern(3 * MIB + 17, 1);
    server.put("/one.bin", MockFile::new(data.clone()));
    let dir = folder("one");
    // No stall timeout to reconnect on (see the test without ranges): this counts the requests.
    let tuning = Tuning { stall_timeout: PATIENCE, ..fast() };
    let (outcome, progress) = run(request(server.url("/one.bin"), &dir, 1), tuning).await;
    let path = finished(&outcome);
    assert_eq!(path, dir.join("one.bin"));
    assert_eq!(std::fs::read(&path).unwrap(), data);
    assert!(!transfer::part_path(&path).exists(), "the .hdpart file is renamed");
    assert_eq!(server.stats("/one.bin").requests, 1);
    assert_eq!(progress.size(), Some(data.len() as u64));
    assert!(progress.resumable.load(Ordering::SeqCst));
}

#[tokio::test(flavor = "multi_thread")]
async fn many_connections_split_the_file_and_put_it_together() {
    let server = MockServer::start().await.unwrap();
    let data = pattern(24 * MIB + 5, 2);
    let mut file = MockFile::new(data.clone());
    file.rate = Some(8 * MIB as u64); // slow enough that every connection gets a share
    server.put("/many.bin", file);
    let dir = folder("many");
    // The number given, as set by hand: auto speed-up would stop short of 32 on a server this fast.
    let (outcome, progress) = run(request(server.url("/many.bin"), &dir, 32), Tuning { speed_up_every: None, ..fast() }).await;
    let path = finished(&outcome);
    assert_eq!(std::fs::read(&path).unwrap(), data);
    let peak = progress.peak.load(Ordering::SeqCst);
    assert!(peak > 16, "up to 32 connections at once, saw {peak}");
    assert!(peak <= 32);
    assert!(server.stats("/many.bin").requests >= 32);
}

#[tokio::test(flavor = "multi_thread")]
async fn small_files_are_not_split_below_256_kib() {
    let server = MockServer::start().await.unwrap();
    let data = pattern(700 * 1024, 3);
    let mut file = MockFile::new(data.clone());
    file.rate = Some(1024 * 1024);
    server.put("/small.bin", file);
    let dir = folder("small");
    let (outcome, progress) = run(request(server.url("/small.bin"), &dir, 32), fast()).await;
    assert_eq!(std::fs::read(finished(&outcome)).unwrap(), data);
    assert!(progress.peak.load(Ordering::SeqCst) <= 2, "700 KiB splits once at most");
}

#[tokio::test(flavor = "multi_thread")]
async fn without_ranges_one_connection_reads_to_the_end() {
    let server = MockServer::start().await.unwrap();
    let data = pattern(2 * MIB, 4);
    let mut file = MockFile::new(data.clone());
    file.ranges = false;
    server.put("/plain.bin", file);
    let dir = folder("plain");
    // No stall timeout to reconnect on: a loaded machine paused the one connection past 500 ms once, and the reconnect
    // (from the start, as there are no ranges) was the second request.
    let tuning = Tuning { stall_timeout: PATIENCE, ..fast() };
    let (outcome, progress) = run(request(server.url("/plain.bin"), &dir, 32), tuning).await;
    assert_eq!(std::fs::read(finished(&outcome)).unwrap(), data);
    assert_eq!(server.stats("/plain.bin").requests, 1);
    assert!(!progress.resumable.load(Ordering::SeqCst));
}

#[tokio::test(flavor = "multi_thread")]
async fn unknown_size_reads_until_the_server_closes() {
    let server = MockServer::start().await.unwrap();
    let data = pattern(MIB + 3, 5);
    let mut file = MockFile::new(data.clone());
    file.ranges = false;
    file.content_length = false;
    server.put("/stream", file);
    let dir = folder("stream");
    let (outcome, progress) = run(request(server.url("/stream"), &dir, 8), fast()).await;
    assert_eq!(std::fs::read(finished(&outcome)).unwrap(), data);
    assert_eq!(progress.size(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stalled_connection_hands_its_range_back() {
    let server = MockServer::start().await.unwrap();
    let data = pattern(4 * MIB, 6);
    let mut file = MockFile::new(data.clone());
    file.stall_after = Some(100 * 1024);
    file.stall_first = 3; // the first three connections go silent
    server.put("/stall.bin", file);
    let dir = folder("stall");
    let started = Instant::now();
    let (outcome, _) = run(request(server.url("/stall.bin"), &dir, 4), fast()).await;
    assert_eq!(std::fs::read(finished(&outcome)).unwrap(), data);
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_refuses_extra_connections_keeps_the_ones_it_accepted() {
    let server = MockServer::start().await.unwrap();
    let data = pattern(8 * MIB, 7);
    let mut file = MockFile::new(data.clone());
    file.max_connections = Some(3);
    file.rate = Some(4 * MIB as u64);
    server.put("/limited.bin", file);
    let dir = folder("limited");
    let (outcome, _) = run(request(server.url("/limited.bin"), &dir, 16), fast()).await;
    assert_eq!(std::fs::read(finished(&outcome)).unwrap(), data);
    // No check on the most connections at once here: the server frees a slot when it has sent a range's last byte,
    // while the engine still counts that connection until it has read it, so one more it tries after a refusal can be
    // let in a moment early (a slow machine saw four). The test below checks the limit where no range can finish.
    let refused = server.stats("/limited.bin").refused;
    assert!(refused >= 1, "the server turned some away");
    assert!(refused < 40, "refused connections wait instead of hammering ({refused})");
}

#[tokio::test(flavor = "multi_thread")]
async fn connections_a_server_turns_away_never_count_as_receiving() {
    let server = MockServer::start().await.unwrap();
    let mut file = MockFile::new(pattern(8 * MIB, 11));
    file.max_connections = Some(3);
    // So slow that no range (256 KiB at least) can end within the minutes this test could take: the server never
    // frees a slot, so every connection past the three is refused and nothing else can be let in.
    file.rate = Some(1024);
    server.put("/full.bin", file);
    let dir = folder("full");
    let tuning = Tuning { stall_timeout: Duration::from_secs(120), ..fast() };
    let (control, progress, task) = spawn(request(server.url("/full.bin"), &dir, 16), tuning);
    let started = Instant::now();
    while progress.active.load(Ordering::SeqCst) < 3 {
        assert!(started.elapsed() < PATIENCE, "three connections should start");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    // Let it try again after a few refusal waits (200 ms each).
    let refused = server.stats("/full.bin").refused;
    let started = Instant::now();
    while server.stats("/full.bin").refused < refused + 3 {
        assert!(started.elapsed() < PATIENCE, "it should try again after each wait");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(progress.active.load(Ordering::SeqCst), 3, "it keeps the three the server accepted");
    assert_eq!(progress.peak.load(Ordering::SeqCst), 3, "never more than the server accepted");
    control.pause();
    let outcome = tokio::time::timeout(PATIENCE, task).await.expect("the pause should end the download").unwrap();
    assert_eq!(outcome, Outcome::Paused);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_changes_on_the_server_fails_the_download() {
    let server = MockServer::start().await.unwrap();
    let mut file = MockFile::new(pattern(4 * MIB, 8));
    file.stall_after = Some(MIB as u64); // the first connection goes silent after 1 MiB…
    file.stall_first = 1;
    server.put("/changing.bin", file);
    let dir = folder("changing");
    let req = request(server.url("/changing.bin"), &dir, 1);
    let progress = Progress::new();
    let control = transfer::control();
    let client = hd_core::http::client();
    // Longer than the test waits: the only thing that can make it reconnect is the change itself, which cuts the
    // silent response. (With a short stall timeout the reconnect raced the change, and on a busy machine got there
    // first and finished the old file.)
    let tuning = Tuning { stall_timeout: Duration::from_secs(60), ..fast() };
    let task = tokio::spawn({
        let progress = progress.clone();
        let control = control.clone();
        async move { transfer::download(&client, req, tuning, progress, control).await }
    });
    // Once its first bytes arrive, the file changes; the reconnect's If-Range then no longer matches.
    while progress.downloaded.load(Ordering::SeqCst) == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    server.change("/changing.bin", pattern(4 * MIB, 9));
    let outcome = tokio::time::timeout(Duration::from_secs(30), task).await.unwrap().unwrap();
    assert_eq!(outcome, Outcome::Failed("File changed on the server".into()));
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_files_fail_at_once_with_the_reason() {
    let server = MockServer::start().await.unwrap();
    let dir = folder("missing");
    let started = Instant::now();
    let (outcome, _) = run(request(server.url("/nope.bin"), &dir, 8), Tuning::default()).await;
    assert_eq!(outcome, Outcome::Failed("404 Not Found".into()));
    assert!(started.elapsed() < Duration::from_secs(2), "no retries for a 404");
}

#[tokio::test(flavor = "multi_thread")]
async fn pausing_stops_every_connection() {
    let server = MockServer::start().await.unwrap();
    let mut file = MockFile::new(pattern(16 * MIB, 10));
    file.rate = Some(MIB as u64);
    server.put("/pause.bin", file);
    let dir = folder("pause");
    let req = request(server.url("/pause.bin"), &dir, 8);
    let progress = Progress::new();
    let control = transfer::control();
    let client = hd_core::http::client();
    let task = tokio::spawn({
        let progress = progress.clone();
        let control = control.clone();
        async move { transfer::download(&client, req, fast(), progress, control).await }
    });
    while progress.downloaded.load(Ordering::SeqCst) < 256 * 1024 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    control.pause();
    // Ending saves the state and syncs the partial file, which a loaded disk can hold up for seconds; a pause that
    // didn't stop it would let the 16 MiB finish in about 2 s instead, and the outcome below says Finished.
    let outcome = tokio::time::timeout(PATIENCE, task).await.expect("the pause should end the download").unwrap();
    assert_eq!(outcome, Outcome::Paused);
    assert_eq!(progress.active.load(Ordering::SeqCst), 0);
    assert!(dir.join("pause.bin.hdpart").exists(), "the partial file stays for resuming");
}

#[test]
fn taken_names_get_a_number() {
    let dir = folder("names");
    std::fs::write(dir.join("a.zip"), b"x").unwrap();
    std::fs::write(dir.join("a (2).zip.hdpart"), b"x").unwrap();
    assert_eq!(transfer::unique_path(&dir, "a.zip"), dir.join("a (3).zip"));
    assert_eq!(transfer::unique_path(&dir, "b.zip"), dir.join("b.zip"));
}

/// Starts a download in the background; returns its pause control, live progress and task.
fn spawn(req: Request, tuning: Tuning) -> (transfer::Control, std::sync::Arc<Progress>, tokio::task::JoinHandle<Outcome>) {
    let progress = Progress::new();
    let control = transfer::control();
    let client = hd_core::http::client();
    let task = tokio::spawn({
        let progress = progress.clone();
        let control = control.clone();
        async move { transfer::download(&client, req, tuning, progress, control).await }
    });
    (control, progress, task)
}

async fn wait_for_bytes(progress: &Progress, n: u64) {
    while progress.downloaded.load(Ordering::SeqCst) < n {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

fn saving(dir: &std::path::Path, url: String, connections: u32) -> Request {
    Request { state_file: Some(dir.join("state.json")), ..request(url, dir, connections) }
}

#[tokio::test(flavor = "multi_thread")]
async fn resume_fetches_only_the_remaining_ranges() {
    let server = MockServer::start().await.unwrap();
    let data = pattern(12 * MIB, 11);
    let mut file = MockFile::new(data.clone());
    file.rate = Some(3 * MIB as u64);
    server.put("/r.bin", file);
    let dir = folder("resume");
    let req = saving(&dir, server.url("/r.bin"), 8);

    let (control, progress, task) = spawn(req.clone(), fast());
    wait_for_bytes(&progress, 6 * MIB as u64).await;
    control.pause();
    assert_eq!(task.await.unwrap(), Outcome::Paused);
    let state = transfer::ResumeState::load(&dir.join("state.json")).unwrap();
    let saved: u64 = state.segments.iter().map(|s| s.pos - s.start).sum();
    assert!(saved >= 6 * MIB as u64, "the state counts what is on disk ({saved})");
    let sent_before = server.stats("/r.bin").bytes;

    // A new run (as after quitting the app) continues from the state file.
    server.update("/r.bin", |f| f.rate = None);
    let (outcome, _) = run(req, fast()).await;
    assert_eq!(std::fs::read(finished(&outcome)).unwrap(), data);
    let sent_after = server.stats("/r.bin").bytes - sent_before;
    // Splitting cuts some responses short, and what was already in flight counts as sent, so allow half the saved
    // bytes for that: a refetch of the saved bytes would send all of them again.
    assert!(sent_after <= data.len() as u64 - saved / 2, "only the rest was fetched ({sent_after}, saved {saved})");
    assert!(!dir.join("state.json").exists(), "the state goes once the file is finished");
}

#[tokio::test(flavor = "multi_thread")]
async fn state_is_saved_while_downloading() {
    let server = MockServer::start().await.unwrap();
    // 32 MiB at 2 MiB/s a connection runs for about 4 s, time for a save slowed by a loaded disk (each one syncs the
    // file and writes the state through a synced temp file, which took over 300 ms on Windows under load).
    let mut file = MockFile::new(pattern(32 * MIB, 12));
    file.rate = Some(2 * MIB as u64);
    server.put("/s.bin", file);
    let dir = folder("saving");
    let tuning = Tuning { save_interval: Duration::from_millis(100), ..fast() };
    let (control, progress, task) = spawn(saving(&dir, server.url("/s.bin"), 4), tuning);
    wait_for_bytes(&progress, 2 * MIB as u64).await;
    // Read while it runs, as a crash would leave it, until a save shows at least 1 MiB.
    let state = loop {
        assert!(!task.is_finished(), "no save showed 1 MiB while it downloaded");
        if let Ok(state) = transfer::ResumeState::load(&dir.join("state.json")) {
            let saved: u64 = state.segments.iter().map(|s| s.pos - s.start).sum();
            if saved >= MIB as u64 {
                break state;
            }
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert!(state.resumable && state.sources[0].validator.is_some());
    assert_eq!(state.dest, dir.join("s.bin"));
    control.pause();
    task.await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn resuming_a_file_that_changed_fails() {
    let server = MockServer::start().await.unwrap();
    let mut file = MockFile::new(pattern(8 * MIB, 13));
    file.rate = Some(2 * MIB as u64);
    server.put("/c.bin", file);
    let dir = folder("resume-changed");
    let req = saving(&dir, server.url("/c.bin"), 4);
    let (control, progress, task) = spawn(req.clone(), fast());
    wait_for_bytes(&progress, MIB as u64).await;
    control.pause();
    task.await.unwrap();
    server.change("/c.bin", pattern(8 * MIB, 14));
    let (outcome, _) = run(req, fast()).await;
    assert_eq!(outcome, Outcome::Failed("File changed on the server".into()));
    assert!(dir.join("state.json").exists(), "the state stays, so a mirror can still finish it");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_changed_file_on_a_server_without_validators_is_caught_by_the_overlap() {
    let server = MockServer::start().await.unwrap();
    let mut file = MockFile::new(pattern(8 * MIB, 13));
    file.rate = Some(2 * MIB as u64);
    file.validators = false;
    server.put("/v.bin", file);
    let dir = folder("resume-overlap");
    let req = saving(&dir, server.url("/v.bin"), 4);
    let (control, progress, task) = spawn(req.clone(), fast());
    wait_for_bytes(&progress, MIB as u64).await;
    control.pause();
    task.await.unwrap();
    server.change("/v.bin", pattern(8 * MIB, 14));
    let (outcome, _) = run(req, fast()).await;
    assert_eq!(outcome, Outcome::Failed("File changed on the server".into()));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unchanged_file_on_a_server_without_validators_resumes_whole() {
    let server = MockServer::start().await.unwrap();
    let data = pattern(8 * MIB, 17);
    let mut file = MockFile::new(data.clone());
    file.rate = Some(2 * MIB as u64);
    file.validators = false;
    server.put("/u.bin", file);
    let dir = folder("resume-overlap-same");
    let req = saving(&dir, server.url("/u.bin"), 4);
    let (control, progress, task) = spawn(req.clone(), fast());
    wait_for_bytes(&progress, MIB as u64).await;
    control.pause();
    task.await.unwrap();
    server.update("/u.bin", |f| f.rate = None);
    let (outcome, _) = run(req, fast()).await;
    assert_eq!(std::fs::read(finished(&outcome)).unwrap(), data);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_partial_file_starts_over_under_the_same_name() {
    let server = MockServer::start().await.unwrap();
    let data = pattern(4 * MIB, 15);
    let mut file = MockFile::new(data.clone());
    file.rate = Some(2 * MIB as u64);
    server.put("/m.bin", file);
    let dir = folder("missing-part");
    let req = saving(&dir, server.url("/m.bin"), 4);
    let (control, progress, task) = spawn(req.clone(), fast());
    wait_for_bytes(&progress, MIB as u64).await;
    control.pause();
    task.await.unwrap();
    std::fs::remove_file(dir.join("m.bin.hdpart")).unwrap();
    server.update("/m.bin", |f| f.rate = None);
    let (outcome, _) = run(req, fast()).await;
    let path = finished(&outcome);
    assert_eq!(path, dir.join("m.bin"));
    assert_eq!(std::fs::read(path).unwrap(), data);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_download_that_cannot_resume_starts_over() {
    let server = MockServer::start().await.unwrap();
    let data = pattern(4 * MIB, 16);
    let mut file = MockFile::new(data.clone());
    file.ranges = false;
    file.rate = Some(2 * MIB as u64);
    server.put("/n.bin", file);
    let dir = folder("no-resume");
    let req = saving(&dir, server.url("/n.bin"), 4);
    let (control, progress, task) = spawn(req.clone(), fast());
    wait_for_bytes(&progress, MIB as u64).await;
    assert!(!progress.resumable.load(Ordering::SeqCst), "the app asks before pausing such a download");
    control.pause();
    assert_eq!(task.await.unwrap(), Outcome::Paused);
    server.update("/n.bin", |f| f.rate = None);
    let (outcome, _) = run(req, fast()).await;
    let path = finished(&outcome);
    assert_eq!(path, dir.join("n.bin"), "same name, not a numbered copy");
    assert_eq!(std::fs::read(path).unwrap(), data);
}

#[tokio::test(flavor = "multi_thread")]
async fn connections_can_be_added_and_removed_while_running() {
    let data = pattern(24 * MIB, 40);
    let server = MockServer::start().await.unwrap();
    let mut f = MockFile::new(data.clone());
    f.rate = Some(MIB as u64);
    server.put("/f.bin", f);
    let dir = folder("live-connections");
    let progress = Progress::new();
    let control = transfer::control();
    let task = tokio::spawn({
        let (p, c) = (progress.clone(), control.clone());
        let req = request(server.url("/f.bin"), &dir, 2);
        async move { transfer::download(&hd_core::http::client(), req, fast(), p, c).await }
    });
    let until = Instant::now() + Duration::from_secs(20);
    let wait = |what: &'static str, ok: &dyn Fn() -> bool| {
        assert!(Instant::now() < until, "timed out waiting for {what}");
        ok()
    };
    while !wait("2 connections", &|| progress.active.load(Ordering::SeqCst) == 2) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(progress.allowed.load(Ordering::SeqCst), 2);
    control.set_connections(6);
    while !wait("6 connections", &|| progress.active.load(Ordering::SeqCst) == 6) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(progress.allowed.load(Ordering::SeqCst), 6);
    control.set_connections(1);
    while !wait("1 connection", &|| progress.active.load(Ordering::SeqCst) == 1) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    server.update("/f.bin", |f| f.rate = None);
    let outcome = tokio::time::timeout(Duration::from_secs(60), task).await.unwrap().unwrap();
    assert_eq!(std::fs::read(finished(&outcome)).unwrap(), data);
    assert_eq!(progress.peak.load(Ordering::SeqCst), 6);
}

/// Several downloads of one link starting together each get their own name. The queue hit this race (two chose
/// "test (2).bin"); the gap is microseconds, so this test guards the fix rather than reproducing the race every time.
#[tokio::test(flavor = "multi_thread")]
async fn downloads_of_one_file_starting_together_get_different_names() {
    let data = pattern(64 * 1024, 21);
    let s = MockServer::start().await.unwrap();
    s.put("/same.bin", MockFile::new(data.clone()));
    let dir = folder("same-name");
    let runs: Vec<_> = (0..24).map(|_| tokio::spawn(run(request(s.url("/same.bin"), &dir, 2), fast()))).collect();
    let mut paths = Vec::new();
    for r in runs {
        let (outcome, _) = r.await.unwrap();
        paths.push(finished(&outcome));
    }
    paths.sort();
    paths.dedup();
    assert_eq!(paths.len(), 24, "{paths:?}");
    for p in &paths {
        assert_eq!(std::fs::read(p).unwrap(), data);
    }
}

/// Ticks of 100 ms and auto speed-up measuring every `every`.
fn speedy(every: Duration) -> Tuning {
    Tuning { tick: Duration::from_millis(100), speed_up_every: Some(every), ..fast() }
}

#[tokio::test(flavor = "multi_thread")]
async fn auto_speed_up_adds_connections_while_each_makes_the_download_faster() {
    // A server that sends each connection 512 KiB/s: every one added makes it faster, up to the six allowed. Six, not
    // eight: the last one's gain is a fifth, not a seventh, against the tenth it needs. Real time: on a starved machine
    // a 1 s period can take 3 s and bring a tenth of the bytes (8 copies beside 12 burners), which reads as no gain,
    // so this asserts that it adds while it gains and never passes the ceiling. The paused-clock tests in
    // transfer.rs prove the exact steps.
    let server = MockServer::start().await.unwrap();
    let data = pattern(16 * MIB, 50);
    let mut file = MockFile::new(data.clone());
    file.rate = Some(512 * 1024);
    server.put("/grow.bin", file);
    let dir = folder("speed-up-grows");
    let (outcome, progress) = run(request(server.url("/grow.bin"), &dir, 6), speedy(Duration::from_secs(1))).await;
    assert_eq!(std::fs::read(finished(&outcome)).unwrap(), data);
    let peak = progress.peak.load(Ordering::SeqCst);
    assert!((5..=6).contains(&peak), "added while each made it faster, never past six: {peak}");
    assert_eq!(progress.allowed.load(Ordering::SeqCst), 6);
}

#[tokio::test(flavor = "multi_thread")]
async fn auto_speed_up_keeps_four_when_a_speed_limit_holds_the_download_back() {
    // Each connection could take 2 MiB/s, but the line (a speed limit) gives 4 MiB/s in all. Periods of 4 s, near
    // the app's 5: the quarter second a limit saves up while connections change ranges is under a tenth of one.
    let server = MockServer::start().await.unwrap();
    let data = pattern(64 * MIB, 51);
    let mut file = MockFile::new(data.clone());
    file.rate = Some(2 * MIB as u64);
    server.put("/line.bin", file);
    let dir = folder("speed-up-line");
    let line = std::sync::Arc::new(hd_core::limit::Limiter::new(Some(4 * MIB as u64)));
    let req = Request { limits: vec![line], ..request(server.url("/line.bin"), &dir, 16) };
    let (outcome, progress) = run(req, speedy(Duration::from_secs(4))).await;
    assert_eq!(std::fs::read(finished(&outcome)).unwrap(), data);
    assert_eq!(progress.using.load(Ordering::SeqCst), 4);
    // The limit holds four back (they wait on it half the time), so none is tried (transfer_speed_up.rs).
    assert_eq!(progress.speed_up.load(Ordering::SeqCst), transfer::SPEED_UP_LIMITED);
    assert_eq!(progress.peak.load(Ordering::SeqCst), 4, "none tried");
    assert_eq!(progress.allowed.load(Ordering::SeqCst), 16, "the ceiling is still the one set");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_that_falls_silent_leaves_as_soon_as_it_is_handed_off() {
    // The mirror sends each request 64 KiB and then nothing, without closing. Its connections are handed off once
    // slow; they must leave then, not at the stall timeout (longer than the test), holding their ranges till then.
    let data = pattern(8 * MIB, 52);
    let fast_server = MockServer::start().await.unwrap();
    let mut file = MockFile::new(data.clone());
    file.rate = Some(4 * MIB as u64);
    fast_server.put("/f.bin", file);
    let silent_server = MockServer::start().await.unwrap();
    let mut file = MockFile::new(data.clone());
    file.stall_after = Some(64 * 1024);
    silent_server.put("/f.bin", file);
    let dir = folder("silent-handoff");
    let tuning = Tuning { stall_timeout: PATIENCE, slow_after: Duration::from_secs(1), speed_up_every: None, ..speedy(Duration::from_secs(5)) };
    let req = Request { mirrors: vec![silent_server.url("/f.bin")], ..request(fast_server.url("/f.bin"), &dir, 4) };
    let started = Instant::now();
    let (outcome, _) = run(req, tuning).await;
    assert_eq!(std::fs::read(finished(&outcome)).unwrap(), data);
    assert!(started.elapsed() < Duration::from_secs(20), "{:?}", started.elapsed());
}
