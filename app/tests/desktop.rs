//! What the window asks of the system around it (§2, §9 S9, §10): closing it hides it while downloads carry on, the
//! computer is kept awake while downloads run, a finished download is announced, and a second launch (or the status
//! area's icon) brings the window back. Each system's own code sits behind `Desktop`; here a recorder stands in.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{Fake, noon, sample};
use egui::{Theme, ViewportEvent, ViewportId, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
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
    harness_as(fake, desktop, System::CURRENT)
}

/// The window as it is on `system`; the windows it opens are drawn inside it, as the harness can't open windows.
fn harness_as(fake: &Fake, desktop: &Recorder, system: System) -> Harness<'static, App> {
    let window = MainWindow::new(Box::new(fake.clone()), system)
        .with_clipboard(|| None)
        .with_clock(noon)
        .with_desktop(desktop.clone());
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
fn check_for_updates_from_the_app_menu_brings_the_window_back_and_quit_still_outranks_it() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    let mut h = harness(&fake, &desktop);
    h.state_mut().0.run_command(hdm_app::commands::Command::Hide);
    h.run_steps(2);
    desktop.clear();
    // The Mac app menu's Check for Updates… while the window is closed to the menu bar.
    hdm_app::desktop::ask(hdm_app::desktop::Asked::CheckForUpdates);
    h.run_steps(2);
    assert_eq!(desktop.calls(), ["show"], "the check's answer is shown over the main window, so it comes back");

    // Quit and Check for Updates asked in one frame: Quit wins.
    let finished: Vec<Row> = sample().into_iter().filter(|r| !r.status.is_running()).collect();
    let mut h = harness(&Fake::with(finished), &Recorder::default());
    hdm_app::desktop::ask(hdm_app::desktop::Asked::Quit);
    hdm_app::desktop::ask(hdm_app::desktop::Asked::CheckForUpdates);
    h.run_steps(2);
    assert!(h.state().0.quitting(), "Quit isn't lost to a later ask");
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
fn quit_keys_in_another_window_ask_first_in_the_main_window_brought_forward() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    let mut h = harness_as(&fake, &desktop, System::Linux);
    h.state_mut().0.windows.push(hdm_app::windows::Open::new(hdm_app::windows::Kind::Batch(hdm_app::windows::batch::Batch::new())));
    h.run_steps(2);
    desktop.clear();
    let modifiers = common::as_pressed(egui::Modifiers::COMMAND);
    for pressed in [true, false] {
        h.event(egui::Event::Key { key: egui::Key::Q, physical_key: None, pressed, repeat: false, modifiers });
        h.step();
    }
    h.run_steps(2);
    assert_eq!(h.state().0.dialog(), Some(&Dialog::Quit), "downloads run: Pause and Quit is asked");
    assert!(desktop.calls().contains(&"show".to_string()), "the main window comes forward to ask: {:?}", desktop.calls());
    assert!(!h.state().0.quitting());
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
fn links_dragged_from_a_browser_and_files_handed_to_the_app_open_add_links() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    use hdm_app::drops::{self, Handed};
    let root = hd_core::scratch::Scratch::dir("hdm-desktop-handed");
    let manager = hd_core::manager::Manager::open(&root.join("data")).unwrap();
    let window = MainWindow::new(Box::new(manager.clone()), System::CURRENT).with_manager(manager.clone()).with_clipboard(|| None).with_desktop(Recorder::default());
    let mut h = Harness::builder()
        .with_size(vec2(hdm_app::FIRST_SIZE[0], hdm_app::FIRST_SIZE[1]))
        .with_os(common::OS)
        .with_context_setup(|ctx| {
            hdm_app::theme::install(ctx);
            ctx.set_embed_viewports(true);
        })
        .build_eframe(|_| App(window));
    h.run_steps(2);
    // Text without links, dropped: said, nothing opened.
    drops::hand(Handed::Text("just words".into()));
    h.run_steps(2);
    assert!(matches!(h.state().0.dialog(), Some(Dialog::Tell { heading, .. }) if *heading == hdm_app::text::text("desktop.add.dropNoLinks")));
    // A link dragged from a browser.
    drops::hand(Handed::Text("https://example.invalid/one.zip".into()));
    h.run_steps(2);
    assert_eq!(h.state().0.window_titles(), vec!["Add 1 Link"]);
    // A second launch's files (Open With): their links join the open Add Links window, and the window comes back.
    let file = root.join("links.txt");
    std::fs::write(&file, "https://example.invalid/two.zip\nhttps://example.invalid/three.zip").unwrap();
    drops::hand_and_show(vec![file], None);
    h.run_steps(2);
    assert_eq!(h.state().0.window_titles(), vec!["Add 3 Links"]);
    assert!(drops::take().is_empty(), "each is taken once");
    manager.quit(std::time::Duration::from_secs(5));
}

#[test]
fn links_dropped_on_an_unfinished_download_become_its_mirrors() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    use hdm_app::drops::{self, Handed};
    let fake = Fake::with(sample());
    let window = MainWindow::new(Box::new(fake.clone()), System::CURRENT).with_clipboard(|| None).with_clock(noon).with_desktop(Recorder::default());
    let mut h = Harness::builder()
        .with_size(vec2(hdm_app::FIRST_SIZE[0], hdm_app::FIRST_SIZE[1]))
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_context_setup(|ctx| {
            hdm_app::theme::install(ctx);
            ctx.set_embed_viewports(true);
        })
        .build_eframe(|_| App(window));
    h.run_steps(3);
    let on = |h: &Harness<'_, App>, name: &str| {
        let at = h.get_by_label_contains(&format!("{name}, ")).rect().center();
        Some((at.x, at.y))
    };
    // On a paused download: its mirror, said in the footer; no Add Links.
    drops::hand_at(Handed::Text("https://mirror.example.invalid/photos-2026.zip".into()), on(&h, "photos-2026.zip"));
    h.run_steps(2);
    assert_eq!(fake.calls().last().map(String::as_str), Some("add_mirrors 3 [\"https://mirror.example.invalid/photos-2026.zip\"]"));
    assert_eq!(h.state().0.notice_text(), Some("Added as a mirror of “photos-2026.zip”"));
    assert!(h.state().0.window_titles().is_empty());
    // A file of links on a running one: both become mirrors.
    let root = hd_core::scratch::Scratch::dir("hdm-desktop-mirror-drop");
    let file = root.join("mirrors.txt");
    std::fs::write(&file, "https://a.example.invalid/bunny.mp4\nhttps://b.example.invalid/bunny.mp4").unwrap();
    drops::hand_at(Handed::Files(vec![file]), on(&h, "Big Buck Bunny.mp4"));
    h.run_steps(2);
    assert!(fake.calls().last().is_some_and(|c| c.starts_with("add_mirrors 2 [")), "{:?}", fake.calls());
    assert_eq!(h.state().0.notice_text(), Some("Added 2 mirrors to “Big Buck Bunny.mp4”"));
    // Words without links on a download: said as a mirror's; on a finished one, as any drop's (Add Links' way).
    let before = fake.calls().len();
    drops::hand_at(Handed::Text("just words".into()), on(&h, "setup-tools.dmg"));
    h.run_steps(2);
    assert!(matches!(h.state().0.dialog(), Some(Dialog::Tell { heading, .. }) if heading == hdm_app::text::main_window::MIRRORS_NONE()));
    drops::hand_at(Handed::Text("just words".into()), on(&h, "report.pdf"));
    h.run_steps(2);
    assert!(matches!(h.state().0.dialog(), Some(Dialog::Tell { heading, .. }) if *heading == hdm_app::text::text("desktop.add.dropNoLinks")));
    assert!(fake.calls()[before..].iter().all(|c| !c.starts_with("add_mirrors")), "{:?}", fake.calls());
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
