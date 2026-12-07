//! What the window asks of the system around it (§2, §9 S9, §10): closing it hides it while downloads carry on, the
//! computer is kept awake while downloads run, a finished download is announced, and a second launch (or the status
//! area's icon) brings the window back. Each system's own code sits behind `Desktop`; here a recorder stands in.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{Fake, noon, sample};
use egui::{Theme, ViewportEvent, ViewportId, vec2};
use egui_kittest::Harness;
use hd_core::manager::{Row, Status};
use hdm_app::desktop::Desktop;
use hdm_app::main_window::{Dialog, MainWindow};
use hdm_app::system::System;

#[derive(Clone, Default)]
struct Recorder(Rc<RefCell<Vec<String>>>);

impl Recorder {
    fn calls(&self) -> Vec<String> {
        self.0.borrow().clone()
    }
    fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

impl Desktop for Recorder {
    fn hide(&mut self, _: &egui::Context) {
        self.0.borrow_mut().push("hide".into());
    }
    fn show(&mut self, _: &egui::Context) {
        self.0.borrow_mut().push("show".into());
    }
    fn keep_awake(&mut self, downloading: bool) {
        self.0.borrow_mut().push(format!("awake {downloading}"));
    }
    fn finished(&mut self, row: &Row) {
        self.0.borrow_mut().push(format!("finished {}", row.name));
    }
    fn failed(&mut self, row: &Row, reason: &str) {
        self.0.borrow_mut().push(format!("failed {}: {reason}", row.name));
    }
}

struct App(MainWindow);

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.draw(ui);
    }
}

/// The asks from outside are the app's own (one window per app): these tests take turns.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn harness(fake: &Fake, desktop: &Recorder) -> Harness<'static, App> {
    let window = MainWindow::new(Box::new(fake.clone()), System::CURRENT)
        .with_clipboard(|| None)
        .with_clock(noon)
        .with_desktop(desktop.clone());
    let mut h = Harness::builder()
        .with_size(vec2(hdm_app::FIRST_SIZE[0], hdm_app::FIRST_SIZE[1]))
        .with_theme(Theme::Light)
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_context_setup(hdm_app::theme::install)
        .build_eframe(|_| App(window));
    h.run_steps(3);
    h
}

/// Moves the list on past the window's refresh, so it reads the rows again.
fn later(h: &mut Harness<'static, App>) {
    std::thread::sleep(hdm_app::main_window::REFRESH);
    h.run_steps(2);
}

fn close(h: &mut Harness<'static, App>) {
    h.input_mut().viewports.entry(ViewportId::ROOT).or_default().events.push(ViewportEvent::Close);
    h.run_steps(2);
}

#[test]
fn closing_the_window_hides_it_and_the_downloads_carry_on() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    let mut h = harness(&fake, &desktop);
    desktop.clear();
    close(&mut h);
    assert_eq!(desktop.calls(), ["hide"], "out of sight, the app still running");
    assert!(h.state().0.dialog().is_none(), "nothing asks: downloads carry on");
    assert!(!h.state().0.quitting());
    assert!(fake.calls().is_empty(), "nothing paused");
}

#[test]
fn hide_hides_and_a_show_asked_from_outside_brings_the_window_back() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    let mut h = harness(&fake, &desktop);
    desktop.clear();
    h.state_mut().0.run_command(hdm_app::commands::Command::Hide);
    h.run_steps(2);
    assert_eq!(desktop.calls(), ["hide"]);
    // A second launch, or a click on the status area's icon, from another thread.
    hdm_app::desktop::ask(hdm_app::desktop::Asked::Show);
    h.run_steps(2);
    assert_eq!(desktop.calls(), ["hide", "show"]);
}

#[test]
fn quit_asked_from_the_icon_quits_or_asks_first_while_downloads_run() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    let mut h = harness(&fake, &desktop);
    hdm_app::desktop::ask(hdm_app::desktop::Asked::Quit);
    h.run_steps(2);
    assert_eq!(h.state().0.dialog(), Some(&Dialog::Quit), "downloads run: Pause and Quit is asked");
    assert!(desktop.calls().contains(&"show".to_string()), "the question brings the window back");

    let finished: Vec<Row> = sample().into_iter().filter(|r| !r.status.is_running()).collect();
    let mut h = harness(&Fake::with(finished), &Recorder::default());
    hdm_app::desktop::ask(hdm_app::desktop::Asked::Quit);
    h.run_steps(2);
    assert!(h.state().0.quitting());
}

#[test]
fn the_computer_is_kept_awake_while_downloads_run() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    let mut h = harness(&fake, &desktop);
    assert_eq!(desktop.calls(), ["awake true"], "two downloads run; asked once");
    later(&mut h);
    assert_eq!(desktop.calls(), ["awake true"], "not asked again while nothing changes");
    for row in fake.0.lock().unwrap().rows.iter_mut().filter(|r| r.status.is_running()) {
        row.status = Status::Paused;
    }
    later(&mut h);
    assert_eq!(desktop.calls(), ["awake true", "awake false"]);
}

#[test]
fn a_download_that_finishes_is_announced_once() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    let mut h = harness(&fake, &desktop);
    assert!(!desktop.calls().iter().any(|c| c.starts_with("finished")), "those finished before aren't announced");
    fake.0.lock().unwrap().rows[1].status = Status::Finished;
    later(&mut h);
    later(&mut h);
    let announced: Vec<String> = desktop.calls().into_iter().filter(|c| c.starts_with("finished")).collect();
    assert_eq!(announced, ["finished Big Buck Bunny.mp4"]);

    // With Settings ▸ Show a notification (S9) off, nothing is announced.
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    fake.0.lock().unwrap().quiet = true;
    let mut h = harness(&fake, &desktop);
    fake.0.lock().unwrap().rows[1].status = Status::Finished;
    later(&mut h);
    assert!(!desktop.calls().iter().any(|c| c.starts_with("finished")));
}

#[test]
fn a_download_that_fails_is_announced_once_with_its_reason() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let failed = |d: &Recorder| -> Vec<String> { d.calls().into_iter().filter(|c| c.starts_with("failed")).collect() };
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    fake.0.lock().unwrap().rows[0].status = Status::Failed("404 Not Found".into());
    let mut h = harness(&fake, &desktop);
    assert!(failed(&desktop).is_empty(), "those that failed before aren't announced");
    fake.0.lock().unwrap().rows[1].status = Status::Failed("Connection refused".into());
    later(&mut h);
    later(&mut h);
    assert_eq!(failed(&desktop), ["failed Big Buck Bunny.mp4: Connection refused"]);

    // Tried again and failing again: announced again, once.
    fake.0.lock().unwrap().rows[1].status = Status::Connecting;
    later(&mut h);
    fake.0.lock().unwrap().rows[1].status = Status::Failed("Connection refused".into());
    later(&mut h);
    later(&mut h);
    assert_eq!(failed(&desktop).len(), 2);

    // With Settings ▸ Show a notification (S9) off, nothing is announced.
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    fake.0.lock().unwrap().quiet = true;
    let mut h = harness(&fake, &desktop);
    fake.0.lock().unwrap().rows[1].status = Status::Failed("Connection refused".into());
    later(&mut h);
    assert!(failed(&desktop).is_empty());
}
