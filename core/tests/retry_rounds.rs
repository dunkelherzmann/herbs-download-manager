//! Rounds of retrying failed downloads once the queue is done (SPECIFICATION.md §11.2, Q5–Q7), on a real list: the
//! scheduler's clock is moved forward instead of waiting for the rounds.

mod common;

use std::time::{Duration, Instant};

use hd_core::manager::{Manager, NewDownload, Status};
use hd_core::schedule::{Retry, WhenDone};
use hd_core::transfer::Tuning;
use hd_mock::{MockFile, MockServer, pattern};

fn folder(name: &str) -> common::Scratch {
    let dir = common::Scratch::new(&format!("retry-rounds-{name}"));
    std::fs::create_dir_all(dir.join("files")).unwrap();
    dir
}

/// A list whose downloads give up at the first refusal (S6 is 0), with Q5 on, `times` rounds `wait` minutes apart.
fn open(dir: &std::path::Path, times: u32, wait: u32) -> Manager {
    open_tuned(dir, times, wait, Tuning::default())
}

fn open_tuned(dir: &std::path::Path, times: u32, wait: u32, tuning: Tuning) -> Manager {
    let tuning = Tuning { retry_delays: vec![Duration::from_millis(50)], refusal_wait: Duration::from_millis(50), ..tuning };
    let m = Manager::open_with(dir, tuning).unwrap();
    let mut settings = m.settings();
    settings.retries = 0;
    settings.schedule.retry = Retry { on: true, times, wait_minutes: wait };
    settings.schedule.when_done = WhenDone::Sleep;
    m.set_settings(settings);
    m
}

/// A file the server refuses with 503 until `serve` is called.
fn busy(s: &MockServer, path: &str) {
    let mut file = MockFile::new(pattern(2000, 7));
    file.max_connections = Some(0);
    s.put(path, file);
}

fn serve(s: &MockServer, path: &str) {
    s.update(path, |f| f.max_connections = None);
}

fn add(m: &Manager, dir: &std::path::Path, url: String) -> u64 {
    m.add(NewDownload { url, folder: dir.join("files"), start: false, ..NewDownload::default() })
}

fn status(m: &Manager, id: u64) -> Status {
    m.rows().into_iter().find(|r| r.id == id).unwrap().status
}

fn status_text(m: &Manager, id: u64) -> String {
    m.rows().into_iter().find(|r| r.id == id).unwrap().status_text
}

fn failed(m: &Manager, id: u64) -> bool {
    matches!(status(m, id), Status::Failed(_))
}

fn wait_until(what: &str, mut ok: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(30);
    while !ok() {
        assert!(Instant::now() < until, "{what} never happened");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The scheduler looks (as it does every second), with its clock `seconds` on.
fn look(m: &Manager, seconds: i64) {
    m.advance_clock(seconds);
}

#[test]
fn a_busy_server_is_retried_after_the_wait_and_a_missing_file_is_not() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    busy(&s, "/busy.bin");
    let dir = folder("busy");
    let m = open(&dir, 3, 5);
    let busy_id = add(&m, &dir, s.url("/busy.bin"));
    let gone_id = add(&m, &dir, s.url("/gone.bin"));
    m.start_queue();
    wait_until("both failed", || failed(&m, busy_id) && failed(&m, gone_id));
    look(&m, 1);

    assert_eq!(m.take_queue_done(), None, "Q4 waits while a round is due");
    // Q7's 5 minutes from when the queue was done; real time runs on under the clock, so a busy machine shows less.
    let due = m.retry_due().expect("round 1 is due");
    let most = due - m.scheduler_now();
    assert!((240..=300).contains(&most), "round 1 starts Q7's 5 minutes after the queue was done, not {most} s from now");
    let footer = m.queue_text().unwrap_or_default();
    let row = status_text(&m, busy_id);
    let least = due - m.scheduler_now();
    assert!(footer.starts_with("Queue done · 2 failed, 1 to retry · retry 1 of 3 in "), "{footer}");
    assert!(row.starts_with("Failed · retry 1 of 3 in "), "{row}");
    for text in [&footer, &row] {
        let shown = text.rsplit(' ').next().and_then(|t| t.split_once(':')).map(|(m, s)| m.parse::<i64>().unwrap() * 60 + s.parse::<i64>().unwrap());
        assert!(shown.is_some_and(|t| (least..=most).contains(&t)), "{text}: the wait left is {least}..{most} s");
    }
    assert_eq!(status_text(&m, gone_id), "Failed (404 Not Found)", "a missing file isn't retried");
    // What the main window's Retry Now and Stop Retrying act on, and a waiting download's status hover.
    let round = m.retry_round().expect("a round is due");
    assert_eq!((round.number, round.times, round.failed, round.to_retry), (1, 3, 2, 1));
    let hover = m.retry_hover(busy_id).unwrap_or_default();
    assert!(hover.starts_with("Failed (503 Service Unavailable). Retry 1 of 3 starts in "), "{hover}");
    assert!(hover.ends_with(", when the queue's failed downloads go back in it"), "{hover}");
    assert_eq!(m.retry_hover(gone_id), None, "no round for a missing file");

    serve(&s, "/busy.bin");
    look(&m, 4 * 60);
    assert!(failed(&m, busy_id), "the round waits Q7");
    let gone_asked = s.stats("/gone.bin").requests;
    look(&m, 60);
    wait_until("the busy file downloaded in round 1", || status(&m, busy_id) == Status::Finished);
    assert!(failed(&m, gone_id), "the missing file stays failed");
    assert_eq!(s.stats("/gone.bin").requests, gone_asked, "the missing file isn't asked for in the round");
    look(&m, 1);
    assert_eq!(m.take_queue_done(), Some(WhenDone::Sleep), "the queue is done after the last round");
    assert_eq!(m.queue_text().unwrap_or_default(), "Queue running, then sleeps");
    assert_eq!(m.retry_round(), None, "no round once the queue is done");
}

#[test]
fn the_rounds_stop_at_q6_and_q4_waits_for_the_last() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    busy(&s, "/busy.bin");
    let dir = folder("q6");
    // Each round pauses as it starts, so the scheduler's own look every second comes in the middle: it must wait.
    let m = open_tuned(&dir, 2, 1, Tuning { round_start_pause: Duration::from_millis(1200), ..Tuning::default() });
    let id = add(&m, &dir, s.url("/busy.bin"));
    m.start_queue();
    wait_until("the first run failed", || failed(&m, id));
    for round in 1..=2 {
        look(&m, 1);
        assert_eq!(m.take_queue_done(), None, "round {round} is still due");
        assert!(status_text(&m, id).starts_with(&format!("Failed · retry {round} of 2 in ")), "{}", status_text(&m, id));
        let asked = s.stats("/busy.bin").requests;
        look(&m, 60);
        wait_until(&format!("round {round} ran and failed"), || s.stats("/busy.bin").requests > asked && failed(&m, id));
    }
    look(&m, 1);
    assert_eq!(m.take_queue_done(), Some(WhenDone::Sleep), "no third round");
    assert!(status_text(&m, id).starts_with("Failed (503"), "{}", status_text(&m, id));
    look(&m, 3600);
    assert!(failed(&m, id), "it stays failed");
}

/// A download whose first run failed for a busy server, with round 1 due: the list and its id.
fn one_due(name: &str, s: &MockServer, times: u32) -> (common::Scratch, Manager, u64) {
    busy(s, "/busy.bin");
    let dir = folder(name);
    let m = open(&dir, times, 5);
    let id = add(&m, &dir, s.url("/busy.bin"));
    m.start_queue();
    wait_until("the first run failed", || failed(&m, id));
    look(&m, 1);
    assert!(m.retry_due().is_some(), "round 1 is due");
    (dir, m, id)
}

#[test]
fn stop_queue_stop_all_and_stop_retrying_end_the_rounds() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    for (name, stop) in [("stop-queue", Manager::stop_queue as fn(&Manager)), ("stop-all", Manager::pause_all), ("stop-retrying", Manager::stop_retrying)] {
        let (_dir, m, id) = one_due(name, &s, 3);
        stop(&m);
        assert_eq!(m.retry_due(), None, "{name} ends the rounds");
        assert!(status_text(&m, id).starts_with("Failed (503"), "{name}: {}", status_text(&m, id));
        m.start_queue();
        look(&m, 3600);
        assert!(failed(&m, id), "{name}: no round runs later");
    }
}

#[test]
fn stop_retrying_during_a_round_is_not_undone_when_that_round_fails() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    busy(&s, "/a.bin");
    busy(&s, "/b.bin");
    let dir = folder("stop-in-round");
    let m = open(&dir, 3, 5);
    let mut settings = m.settings();
    settings.downloads_at_once = 1;
    m.set_settings(settings);
    let a = add(&m, &dir, s.url("/a.bin"));
    let b = add(&m, &dir, s.url("/b.bin"));
    m.start_queue();
    wait_until("both failed", || failed(&m, a) && failed(&m, b));
    look(&m, 1);
    // In round 1, a downloads slowly and b waits behind it, still busy, when the rounds end.
    s.update("/a.bin", |f| {
        f.max_connections = None;
        f.rate = Some(1000);
    });
    let b_asked = s.stats("/b.bin").requests;
    look(&m, 5 * 60);
    wait_until("round 1 is under way", || status(&m, a) == Status::Downloading);
    assert_eq!(status(&m, b), Status::Waiting, "b waits its turn in round 1");
    m.stop_retrying();
    wait_until("round 1 ended", || status(&m, a) == Status::Finished && failed(&m, b) && s.stats("/b.bin").requests > b_asked);
    look(&m, 1);
    assert_eq!(m.retry_due(), None, "no round after Stop Retrying");
    assert_eq!(m.take_queue_done(), Some(WhenDone::Sleep), "the queue is done");
    look(&m, 3600);
    assert!(failed(&m, b), "b stays failed");
}

#[test]
fn a_download_left_waiting_by_stop_queue_gets_rounds_in_the_next_queue_run() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    busy(&s, "/a.bin");
    busy(&s, "/b.bin");
    let dir = folder("stop-queue-in-round");
    let m = open(&dir, 3, 5);
    let mut settings = m.settings();
    settings.downloads_at_once = 1;
    m.set_settings(settings);
    let a = add(&m, &dir, s.url("/a.bin"));
    let b = add(&m, &dir, s.url("/b.bin"));
    m.start_queue();
    wait_until("both failed", || failed(&m, a) && failed(&m, b));
    look(&m, 1);
    s.update("/a.bin", |f| {
        f.max_connections = None;
        f.rate = Some(1000);
    });
    look(&m, 5 * 60);
    wait_until("round 1 is under way", || status(&m, a) == Status::Downloading);
    m.stop_queue();
    wait_until("a finished", || status(&m, a) == Status::Finished);
    assert_eq!(status(&m, b), Status::Waiting, "b waits for the queue");
    // The next queue run (a scheduled start) runs b, which fails again: it gets rounds as in any run.
    let b_asked = s.stats("/b.bin").requests;
    m.start_queue();
    wait_until("b failed again", || failed(&m, b) && s.stats("/b.bin").requests > b_asked);
    look(&m, 1);
    assert!(m.retry_due().is_some(), "b gets a round");
    assert!(status_text(&m, b).starts_with("Failed · retry 1 of 3 in "), "{}", status_text(&m, b));
}

#[test]
fn turning_q5_off_while_the_queue_runs_doesnt_make_it_done() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut slow = MockFile::new(pattern(200_000, 3));
    slow.rate = Some(20_000);
    s.put("/slow.bin", slow);
    let dir = folder("q5-off-running");
    let m = open(&dir, 3, 5);
    let id = add(&m, &dir, s.url("/slow.bin"));
    m.start_queue();
    wait_until("it is under way", || status(&m, id) == Status::Downloading);
    let mut settings = m.settings();
    settings.schedule.retry.on = false;
    m.set_settings(settings);
    assert_eq!(m.take_queue_done(), None, "Q4 doesn't run while a download does");
    m.pause_all();
}

#[test]
fn with_q5_off_a_failed_download_gets_no_round() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    busy(&s, "/busy.bin");
    let dir = folder("q5-off");
    let m = open(&dir, 3, 5);
    let mut settings = m.settings();
    settings.schedule.retry.on = false;
    m.set_settings(settings);
    let id = add(&m, &dir, s.url("/busy.bin"));
    m.start_queue();
    wait_until("it failed", || failed(&m, id));
    look(&m, 1);
    assert_eq!(m.retry_due(), None);
    assert_eq!(m.take_queue_done(), Some(WhenDone::Sleep), "the queue is done at once");
}

#[test]
fn a_look_while_a_failure_is_being_recorded_never_makes_the_queue_done() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    for i in 0..40 {
        let path = format!("/busy-{i}.bin");
        busy(&s, &path);
        let dir = folder(&format!("race-{i}"));
        let m = std::sync::Arc::new(open(&dir, 3, 5));
        let id = add(&m, &dir, s.url(&path));
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let looker = {
            let (m, stop) = (m.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                    m.advance_clock(0);
                }
            })
        };
        m.start_queue();
        wait_until("it failed", || failed(&m, id));
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        looker.join().unwrap();
        look(&m, 1);
        assert_eq!(m.take_queue_done(), None, "run {i}: Q4 waits for the round");
        assert!(m.retry_due().is_some(), "run {i}: the round is due");
    }
}

#[test]
fn a_failure_while_q5_was_off_gets_no_round_once_it_is_on() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    busy(&s, "/old.bin");
    busy(&s, "/new.bin");
    let dir = folder("q5-off-then-on");
    let m = open(&dir, 3, 5);
    let mut settings = m.settings();
    settings.schedule.retry.on = false;
    m.set_settings(settings.clone());
    let old = add(&m, &dir, s.url("/old.bin"));
    m.start_queue();
    wait_until("it failed with Q5 off", || failed(&m, old));
    look(&m, 1);
    settings.schedule.retry.on = true;
    m.set_settings(settings);
    let new = add(&m, &dir, s.url("/new.bin"));
    wait_until("the new one failed with Q5 on", || failed(&m, new));
    look(&m, 1);
    assert!(status_text(&m, new).starts_with("Failed · retry 1 of 3 in "), "{}", status_text(&m, new));
    assert!(status_text(&m, old).starts_with("Failed (503"), "{}", status_text(&m, old));
}

/// A round is due, and a download added since runs slowly: the list, the server, and the new download's id.
fn due_beside_a_running_one(name: &str) -> (common::Scratch, Manager, MockServer, tokio::runtime::Runtime, u64) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let (dir, m, _id) = one_due(name, &s, 3);
    let mut slow = MockFile::new(pattern(100_000, 3));
    slow.rate = Some(50_000);
    s.put("/slow.bin", slow);
    let running = add(&m, &dir, s.url("/slow.bin"));
    wait_until("the new download is under way", || status(&m, running) == Status::Downloading);
    (dir, m, s, rt, running)
}

#[test]
fn stop_retrying_while_another_download_runs_waits_for_it_before_q4() {
    for name in ["stop-retrying-busy", "q5-off-busy"] {
        let (_dir, m, _s, _rt, running) = due_beside_a_running_one(name);
        if name == "stop-retrying-busy" {
            m.stop_retrying();
        } else {
            let mut settings = m.settings();
            settings.schedule.retry.on = false;
            m.set_settings(settings);
        }
        look(&m, 1);
        assert_eq!(m.take_queue_done(), None, "{name}: Q4 waits for the running download");
        wait_until("the running download finished", || status(&m, running) == Status::Finished);
        look(&m, 1);
        assert_eq!(m.take_queue_done(), Some(WhenDone::Sleep), "{name}: then the queue is done");
    }
}

#[test]
fn the_queue_says_done_only_when_nothing_runs() {
    let (_dir, m, _s, _rt, running) = due_beside_a_running_one("text-busy");
    look(&m, 1);
    let footer = m.queue_text().unwrap_or_default();
    assert!(!footer.starts_with("Queue done"), "{footer}");
    wait_until("the running download finished", || status(&m, running) == Status::Finished);
    look(&m, 1);
    let footer = m.queue_text().unwrap_or_default();
    assert!(footer.starts_with("Queue done · 1 failed, 1 to retry · retry 1 of 3 in "), "{footer}");
}

#[test]
fn a_round_kept_from_before_q5_was_turned_off_ends() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let (dir, m, id) = one_due("q5-off-kept", &s, 3);
    assert!(m.quit(Duration::from_secs(10)));
    drop(m);
    // settings.json says Q5 is off, but queue.json still holds the round (written by another copy, or by hand).
    let path = dir.join("settings.json");
    let mut json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    json["schedule"]["retry"]["on"] = serde_json::Value::Bool(false);
    std::fs::write(&path, json.to_string()).unwrap();
    let m = Manager::open_with(&dir, Tuning::default()).unwrap();
    look(&m, 1);
    assert_eq!(m.retry_due(), None, "the round ends");
    assert!(status_text(&m, id).starts_with("Failed (503"), "{}", status_text(&m, id));
    look(&m, 3600);
    assert!(failed(&m, id), "no round runs");
}

#[test]
fn stop_retrying_lets_the_queue_be_done() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let (_dir, m, _id) = one_due("stop-retrying-done", &s, 3);
    m.stop_retrying();
    look(&m, 1);
    assert_eq!(m.take_queue_done(), Some(WhenDone::Sleep));
}

#[test]
fn resume_restart_and_delete_take_a_download_out_of_the_rounds() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    for name in ["resume", "restart", "delete"] {
        let (_dir, m, id) = one_due(name, &s, 3);
        match name {
            "resume" => m.resume(&[id]),
            "restart" => m.restart(&[id]),
            _ => {
                m.remove(&[id], false);
            }
        }
        // At once: once it fails again it may get rounds of its own when the queue is done (§11.2).
        assert_eq!(m.retry_due(), None, "{name}: it left the rounds");
        if name != "delete" {
            wait_until(&format!("{name}: it failed again"), || failed(&m, id));
        }
    }
}

#[test]
fn deleting_the_last_download_waiting_for_a_round_lets_the_queue_be_done() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let (_dir, m, id) = one_due("delete-last", &s, 3);
    m.remove(&[id], false);
    look(&m, 1);
    assert_eq!(m.take_queue_done(), Some(WhenDone::Sleep), "the queue is done (Q4)");
    look(&m, 1);
    assert_eq!(m.take_queue_done(), None, "once");
}

#[test]
fn retry_now_starts_the_round_at_once() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let (_dir, m, id) = one_due("retry-now", &s, 3);
    serve(&s, "/busy.bin");
    m.retry_now();
    wait_until("the round ran at once", || status(&m, id) == Status::Finished);
}

#[test]
fn a_round_due_while_the_app_was_closed_runs_at_the_next_launch() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let (dir, m, id) = one_due("closed", &s, 3);
    assert!(m.quit(Duration::from_secs(10)));
    drop(m);
    serve(&s, "/busy.bin");
    let m = open(&dir, 3, 5);
    assert!(m.retry_due().is_some(), "the round is kept in queue.json");
    look(&m, 5 * 60 + 5);
    wait_until("the round ran once the app looked", || status(&m, id) == Status::Finished);
}

/// Serves the test stream `h264-ts` at `/h264-ts/…`, with its second piece refused (503) or missing (404).
fn serve_stream(s: &MockServer, second_piece: &str) {
    let base = hd_core::test_crate_dir().join("tests/media/h264-ts");
    for entry in std::fs::read_dir(&base).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let mut file = MockFile::new(std::fs::read(&path).unwrap());
        if name == "s1.ts" {
            match second_piece {
                "missing" => continue,
                _ => file.max_connections = Some(0),
            }
        }
        s.put(&format!("/h264-ts/{name}"), file);
    }
}

#[test]
fn a_stream_piece_refused_by_a_busy_server_is_retried_and_a_missing_one_is_not() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    for (case, retried) in [("busy", true), ("missing", false)] {
        let s = rt.block_on(MockServer::start()).unwrap();
        serve_stream(&s, case);
        let dir = folder(&format!("stream-{case}"));
        let m = open(&dir, 3, 5);
        let id = add(&m, &dir, s.url("/h264-ts/index.m3u8"));
        m.start_queue();
        wait_until(&format!("the {case} stream failed"), || failed(&m, id));
        look(&m, 1);
        assert_eq!(m.retry_due().is_some(), retried, "{case}: {}", status_text(&m, id));
        if retried {
            serve(&s, "/h264-ts/s1.ts");
            look(&m, 5 * 60 + 1);
            wait_until("the stream downloaded in round 1", || status(&m, id) == Status::Finished);
        }
        assert!(m.quit(Duration::from_secs(5)));
    }
}

#[test]
fn no_round_starts_while_the_app_quits() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let (_dir, m, id) = one_due("quitting", &s, 3);
    assert!(m.quit(Duration::from_secs(10)));
    serve(&s, "/busy.bin");
    let asked = s.stats("/busy.bin").requests;
    look(&m, 5 * 60 + 5);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(s.stats("/busy.bin").requests, asked, "a round started while quitting");
    assert!(failed(&m, id));
    assert!(m.retry_due().is_some(), "the round is kept for the next launch");
}

#[test]
fn a_download_that_left_the_rounds_stays_out_after_a_relaunch() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    // Two due, one deleted: the other keeps its round, the deleted one's is gone from queue.json too.
    busy(&s, "/a.bin");
    busy(&s, "/b.bin");
    let dir = folder("left-relaunch");
    let m = open(&dir, 3, 5);
    let a = add(&m, &dir, s.url("/a.bin"));
    let b = add(&m, &dir, s.url("/b.bin"));
    m.start_queue();
    wait_until("both failed", || failed(&m, a) && failed(&m, b));
    look(&m, 1);
    m.remove(&[a], false);
    std::thread::sleep(Duration::from_millis(100));
    let kept = std::fs::read_to_string(dir.join("queue.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&kept).unwrap();
    let ids: Vec<String> = json["retry"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    assert_eq!(ids, [b.to_string()], "queue.json still lists the deleted download's round: {kept}");
    assert!(m.quit(Duration::from_secs(10)));
}

#[test]
fn a_server_that_doesnt_answer_gets_a_round() {
    // Nothing listens on the port: the network's failure may pass.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let dir = folder("no-server");
    let m = open(&dir, 3, 5);
    let id = add(&m, &dir, format!("http://127.0.0.1:{port}/gone.bin"));
    m.start_queue();
    wait_until("it failed", || failed(&m, id));
    look(&m, 1);
    assert!(m.retry_due().is_some(), "a server that doesn't answer may later: {}", status_text(&m, id));
}

#[test]
fn a_download_whose_server_goes_away_midway_gets_a_round() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut slow = MockFile::new(pattern(400_000, 9));
    slow.rate = Some(20_000);
    s.put("/slow.bin", slow);
    let dir = folder("server-gone");
    let m = open(&dir, 3, 5);
    let id = add(&m, &dir, s.url("/slow.bin"));
    m.start_queue();
    wait_until("it is under way", || status(&m, id) == Status::Downloading && m.rows().iter().any(|r| r.id == id && r.downloaded > 0));
    // The server stops in the middle: its connections drop.
    drop(s);
    rt.shutdown_timeout(Duration::from_secs(1));
    wait_until("it failed", || failed(&m, id));
    look(&m, 1);
    assert!(m.retry_due().is_some(), "a dropped connection may pass: {}", status_text(&m, id));
}
