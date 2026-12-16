//! Downloads started together (one Add Links, one add-on batch, Start All) are announced once, when the last of them
//! stops: one summary of what finished and what failed (S9). A download started on its own keeps its own notice, and
//! so does one already running when the window first read the list.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use common::{Fake, noon, row, sample};
use egui::{Theme, vec2};
use egui_kittest::Harness;
use hd_core::manager::{Row, Status};
use hdm_app::desktop::{Batches, Desktop, Notice};
use hdm_app::main_window::MainWindow;
use hdm_app::system::System;

fn failed(reason: &str) -> Status {
    Status::Failed(reason.into())
}

/// The list as it is now, each download by name and status.
fn list(items: &[(u64, &str, Status)]) -> Vec<Row> {
    items.iter().map(|(id, name, status)| row(*id, name, status.clone())).collect()
}

fn summary(notices: &[Notice]) -> Vec<(String, String)> {
    notices.iter().filter_map(|n| if let Notice::Summary { title, body } = n { Some((title.to_string(), body.clone())) } else { None }).collect()
}

#[test]
fn downloads_added_together_are_announced_once_when_the_last_one_stops() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut b = Batches::default();
    // The first read: nothing yet.
    assert!(b.update(&[], &[], true, at(0)).is_empty());
    // Three links added together, waiting in the queue.
    let added = list(&[(1, "a.zip", Status::Waiting), (2, "b.zip", Status::Waiting), (3, "c.zip", Status::Waiting)]);
    assert!(b.update(&[], &added, true, at(250)).is_empty());
    // Two finish and one fails while the others still run: nothing yet.
    let one = list(&[(1, "a.zip", Status::Finished), (2, "b.zip", Status::Downloading), (3, "c.zip", Status::Waiting)]);
    assert!(b.update(&added, &one, true, at(500)).is_empty(), "the batch hasn't ended");
    let two = list(&[(1, "a.zip", Status::Finished), (2, "b.zip", failed("404 Not Found")), (3, "c.zip", Status::Downloading)]);
    assert!(b.update(&one, &two, true, at(750)).is_empty(), "the batch hasn't ended");
    let three = list(&[(1, "a.zip", Status::Finished), (2, "b.zip", failed("404 Not Found")), (3, "c.zip", Status::Finished)]);
    let notices = b.update(&two, &three, true, at(1000));
    assert_eq!(notices.len(), 1, "one notice for the batch: {notices:?}");
    assert_eq!(summary(&notices), [("Some downloads failed".to_string(), "2 downloaded, 1 failed\nb.zip, a.zip, c.zip".to_string())], "failed names first");
    // Nothing more once it was told.
    assert!(b.update(&three, &three, true, at(1250)).is_empty());
}

#[test]
fn a_batch_of_many_names_three_and_counts_the_rest() {
    let start = Instant::now();
    let mut b = Batches::default();
    b.update(&[], &[], true, start);
    let names: Vec<String> = (1..=200).map(|i| format!("file {i}.mp3")).collect();
    let waiting: Vec<Row> = names.iter().enumerate().map(|(i, n)| row(i as u64 + 1, n, Status::Waiting)).collect();
    b.update(&[], &waiting, true, start + Duration::from_millis(250));
    let done: Vec<Row> = names.iter().enumerate().map(|(i, n)| row(i as u64 + 1, n, Status::Finished)).collect();
    let notices = b.update(&waiting, &done, true, start + Duration::from_millis(500));
    assert_eq!(summary(&notices), [("Downloads finished".to_string(), "200 downloaded\nfile 1.mp3, file 2.mp3, file 3.mp3 and 197 more".to_string())]);
    // All failed.
    let mut b = Batches::default();
    b.update(&[], &[], true, start);
    let added = list(&[(1, "a.zip", Status::Waiting), (2, "b.zip", Status::Waiting)]);
    b.update(&[], &added, true, start + Duration::from_millis(250));
    let gone = list(&[(1, "a.zip", failed("404")), (2, "b.zip", failed("403"))]);
    assert_eq!(summary(&b.update(&added, &gone, true, start + Duration::from_millis(500))), [("Downloads failed".to_string(), "2 failed\na.zip, b.zip".to_string())]);
}

#[test]
fn a_download_started_on_its_own_keeps_its_own_notice() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut b = Batches::default();
    // Already running at the first read: announced on its own.
    let running = list(&[(1, "old.iso", Status::Downloading), (2, "older.iso", Status::Downloading)]);
    assert!(b.update(&[], &running, true, at(0)).is_empty());
    let one = list(&[(1, "old.iso", Status::Finished), (2, "older.iso", Status::Downloading)]);
    assert!(matches!(&b.update(&running, &one, true, at(250))[..], [Notice::Finished(r)] if r.name == "old.iso"));
    // One added on its own, long after any other: its own notice, with the reason when it fails.
    let lone = list(&[(1, "old.iso", Status::Finished), (2, "older.iso", Status::Downloading), (3, "new.zip", Status::Connecting)]);
    assert!(b.update(&one, &lone, true, at(10_000)).is_empty());
    let lone_failed = list(&[(1, "old.iso", Status::Finished), (2, "older.iso", Status::Downloading), (3, "new.zip", failed("Connection refused"))]);
    assert!(matches!(&b.update(&lone, &lone_failed, true, at(10_250))[..], [Notice::Failed(r, why)] if r.name == "new.zip" && why == "Connection refused"));
    // Started again and failing again: announced again.
    let again = list(&[(1, "old.iso", Status::Finished), (2, "older.iso", Status::Downloading), (3, "new.zip", Status::Connecting)]);
    assert!(b.update(&lone_failed, &again, true, at(20_000)).is_empty());
    assert!(matches!(&b.update(&again, &lone_failed, true, at(20_250))[..], [Notice::Failed(r, _)] if r.name == "new.zip"));
}

#[test]
fn a_batch_where_only_one_ends_finished_or_failed_gives_that_ones_notice() {
    let start = Instant::now();
    let mut b = Batches::default();
    b.update(&[], &[], true, start);
    let added = list(&[(1, "a.zip", Status::Waiting), (2, "b.zip", Status::Waiting)]);
    b.update(&[], &added, true, start + Duration::from_millis(250));
    // One paused, one finished: only the finished one is told, by its own notice.
    let stopped = list(&[(1, "a.zip", Status::Paused), (2, "b.zip", Status::Finished)]);
    assert!(matches!(&b.update(&added, &stopped, true, start + Duration::from_millis(500))[..], [Notice::Finished(r)] if r.name == "b.zip"));
    // Both removed before ending: nothing.
    let mut b = Batches::default();
    b.update(&[], &[], true, start);
    b.update(&[], &added, true, start + Duration::from_millis(250));
    assert!(b.update(&added, &[], true, start + Duration::from_millis(500)).is_empty());
}

#[test]
fn a_member_retried_inside_its_batch_counts_once() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut b = Batches::default();
    b.update(&[], &[], true, at(0));
    let added = list(&[(1, "a.zip", Status::Waiting), (2, "b.zip", Status::Waiting)]);
    b.update(&[], &added, true, at(250));
    let failed_once = list(&[(1, "a.zip", failed("timeout")), (2, "b.zip", Status::Downloading)]);
    assert!(b.update(&added, &failed_once, true, at(500)).is_empty());
    // The queue tries it again (a later round) and it finishes this time.
    let retried = list(&[(1, "a.zip", Status::Connecting), (2, "b.zip", Status::Downloading)]);
    assert!(b.update(&failed_once, &retried, true, at(30_000)).is_empty());
    let done = list(&[(1, "a.zip", Status::Finished), (2, "b.zip", Status::Finished)]);
    assert_eq!(summary(&b.update(&retried, &done, true, at(30_250))), [("Downloads finished".to_string(), "2 downloaded\na.zip, b.zip".to_string())]);
}

#[test]
fn members_waiting_in_a_stopped_queue_dont_hold_back_the_summary() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut b = Batches::default();
    b.update(&[], &[], true, at(0));
    let added = list(&[(1, "a.zip", Status::Waiting), (2, "b.zip", Status::Waiting), (3, "c.zip", Status::Waiting)]);
    assert!(b.update(&[], &added, true, at(250)).is_empty());
    let one = list(&[(1, "a.zip", Status::Finished), (2, "b.zip", Status::Downloading), (3, "c.zip", Status::Waiting)]);
    assert!(b.update(&added, &one, true, at(500)).is_empty(), "the batch hasn't ended");
    // Stop Queue: b.zip carries on, c.zip waits for the next start. Once b.zip ends, the batch is told.
    assert!(b.update(&one, &one, false, at(750)).is_empty(), "b.zip still runs");
    let two = list(&[(1, "a.zip", Status::Finished), (2, "b.zip", Status::Finished), (3, "c.zip", Status::Waiting)]);
    assert_eq!(summary(&b.update(&one, &two, false, at(1000))), [("Downloads finished".to_string(), "2 downloaded\na.zip, b.zip".to_string())]);
    assert!(b.update(&two, &two, false, at(60_000)).is_empty(), "told once");
    // Start Queue much later: c.zip starts on its own and gets its own notice.
    assert!(b.update(&two, &two, true, at(120_000)).is_empty());
    let three = list(&[(1, "a.zip", Status::Finished), (2, "b.zip", Status::Finished), (3, "c.zip", Status::Finished)]);
    assert!(matches!(&b.update(&two, &three, true, at(120_250))[..], [Notice::Finished(r)] if r.name == "c.zip"));
}

#[test]
fn downloads_waiting_in_a_stopped_queue_start_together_with_the_queue() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut b = Batches::default();
    b.update(&[], &[], false, at(0));
    // Added while the queue is stopped: they don't run yet.
    let added = list(&[(1, "a.zip", Status::Waiting), (2, "b.zip", Status::Waiting), (3, "c.zip", Status::Waiting)]);
    assert!(b.update(&[], &added, false, at(250)).is_empty());
    // Start Queue a minute later: the queue runs two at a time, so c.zip waits its turn.
    assert!(b.update(&added, &added, true, at(60_000)).is_empty());
    let one = list(&[(1, "a.zip", Status::Finished), (2, "b.zip", Status::Downloading), (3, "c.zip", Status::Waiting)]);
    assert!(b.update(&added, &one, true, at(70_000)).is_empty(), "the batch hasn't ended");
    let two = list(&[(1, "a.zip", Status::Finished), (2, "b.zip", Status::Finished), (3, "c.zip", Status::Downloading)]);
    assert!(b.update(&one, &two, true, at(80_000)).is_empty(), "the batch hasn't ended");
    let three = list(&[(1, "a.zip", Status::Finished), (2, "b.zip", Status::Finished), (3, "c.zip", Status::Finished)]);
    assert_eq!(summary(&b.update(&two, &three, true, at(90_000))), [("Downloads finished".to_string(), "3 downloaded\na.zip, b.zip, c.zip".to_string())]);
}

/// A row added just now (its `added` is the clock's), as a fast download is when the window first sees it.
fn fresh(id: u64, name: &str, status: Status) -> Row {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    Row { added: now, ..row(id, name, status) }
}

#[test]
fn downloads_that_end_before_the_window_sees_them_run_are_counted_too() {
    let start = Instant::now();
    let mut b = Batches::default();
    b.update(&[], &[], true, start);
    // A fast server: one is still waiting, two already finished or failed at the first read after the add.
    let first = vec![fresh(1, "a.zip", Status::Finished), fresh(2, "b.zip", failed("404 Not Found")), fresh(3, "c.zip", Status::Waiting)];
    assert!(b.update(&[], &first, true, start + Duration::from_millis(250)).is_empty(), "c.zip still waits");
    let done = vec![fresh(1, "a.zip", Status::Finished), fresh(2, "b.zip", failed("404 Not Found")), fresh(3, "c.zip", Status::Finished)];
    assert_eq!(summary(&b.update(&first, &done, true, start + Duration::from_millis(500))), [("Some downloads failed".to_string(), "2 downloaded, 1 failed\nb.zip, a.zip, c.zip".to_string())]);
    // All of them ended at once: one summary straight away.
    let mut b = Batches::default();
    b.update(&[], &[], true, start);
    let quick = vec![fresh(1, "a.zip", Status::Finished), fresh(2, "b.zip", Status::Finished)];
    assert_eq!(summary(&b.update(&[], &quick, true, start + Duration::from_millis(250))), [("Downloads finished".to_string(), "2 downloaded\na.zip, b.zip".to_string())]);
    // One on its own: its own notice.
    let mut b = Batches::default();
    b.update(&[], &[], true, start);
    assert!(matches!(&b.update(&[], &[fresh(1, "a.zip", Status::Finished)], true, start + Duration::from_millis(250))[..], [Notice::Finished(r)] if r.name == "a.zip"));
    // Finished downloads brought back (Undo of a remove) were added long ago: not announced.
    let mut b = Batches::default();
    b.update(&[], &[], true, start);
    assert!(b.update(&[], &list(&[(1, "old.zip", Status::Finished), (2, "older.zip", failed("404"))]), true, start + Duration::from_millis(250)).is_empty());
}

// ── In the window ────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Default)]
struct Recorder(Rc<RefCell<Vec<String>>>);

impl Desktop for Recorder {
    fn hide(&mut self, _: &egui::Context) {}
    fn show(&mut self, _: &egui::Context) {}
    fn keep_awake(&mut self, _: bool) {}
    fn finished(&mut self, row: &Row) {
        self.0.borrow_mut().push(format!("finished {}", row.name));
    }
    fn failed(&mut self, row: &Row, reason: &str) {
        self.0.borrow_mut().push(format!("failed {}: {reason}", row.name));
    }
    fn summary(&mut self, title: &str, body: &str) {
        self.0.borrow_mut().push(format!("{title} | {body}"));
    }
}

struct App(MainWindow);

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.draw(ui);
    }
}

fn later(h: &mut Harness<'static, App>) {
    std::thread::sleep(hdm_app::main_window::REFRESH);
    h.run_steps(2);
}

#[test]
fn the_window_sends_one_summary_for_a_batch() {
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    fake.0.lock().unwrap().queue_running = true;
    let window = MainWindow::new(Box::new(fake.clone()), System::CURRENT).with_clipboard(|| None).with_clock(noon).with_desktop(desktop.clone());
    let mut h = Harness::builder()
        .with_size(vec2(hdm_app::FIRST_SIZE[0], hdm_app::FIRST_SIZE[1]))
        .with_theme(Theme::Light)
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_context_setup(|ctx| {
            hdm_app::theme::install(ctx);
            ctx.set_embed_viewports(true);
        })
        .build_eframe(|_| App(window));
    h.run_steps(3);
    // Three links added together.
    let added = list(&[(901, "TEST one.zip", Status::Waiting), (902, "TEST two.zip", Status::Waiting), (903, "TEST three.zip", Status::Waiting)]);
    fake.0.lock().unwrap().rows.extend(added);
    later(&mut h);
    for (i, status) in [Status::Finished, failed("404 Not Found"), Status::Finished].into_iter().enumerate() {
        let mut state = fake.0.lock().unwrap();
        let at = state.rows.iter().position(|r| r.id == 901 + i as u64).unwrap();
        state.rows[at].status = status;
        drop(state);
        later(&mut h);
    }
    later(&mut h);
    let told = desktop.0.borrow().clone();
    assert_eq!(told, ["Some downloads failed | 2 downloaded, 1 failed\nTEST two.zip, TEST one.zip, TEST three.zip"]);
}
