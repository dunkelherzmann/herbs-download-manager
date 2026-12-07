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
    let tuning = Tuning { retry_delays: vec![Duration::from_millis(50)], refusal_wait: Duration::from_millis(50), ..Tuning::default() };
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
    let footer = m.queue_text().unwrap_or_default();
    assert!(footer.starts_with("Queue done · 2 failed, 1 to retry · retry 1 of 3 in "), "{footer}");
    assert!(footer.ends_with("5:00") || footer.ends_with("4:59"), "{footer}");
    assert!(status_text(&m, busy_id).starts_with("Failed · retry 1 of 3 in "), "{}", status_text(&m, busy_id));
    assert_eq!(status_text(&m, gone_id), "Failed (404 Not Found)", "a missing file isn't retried");

    serve(&s, "/busy.bin");
    look(&m, 4 * 60);
    assert!(failed(&m, busy_id), "the round waits Q7");
    look(&m, 60);
    wait_until("the busy file downloaded in round 1", || status(&m, busy_id) == Status::Finished);
    assert!(failed(&m, gone_id), "the missing file stays failed");
    look(&m, 1);
    assert_eq!(m.take_queue_done(), Some(WhenDone::Sleep), "the queue is done after the last round");
    assert_eq!(m.queue_text().unwrap_or_default(), "Queue running, then sleeps");
}

#[test]
fn the_rounds_stop_at_q6_and_q4_waits_for_the_last() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    busy(&s, "/busy.bin");
    let dir = folder("q6");
    let m = open(&dir, 2, 1);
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
        if name != "delete" {
            wait_until(&format!("{name}: it failed again"), || failed(&m, id));
        }
        assert_eq!(m.retry_due(), None, "{name}: it left the rounds");
    }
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
