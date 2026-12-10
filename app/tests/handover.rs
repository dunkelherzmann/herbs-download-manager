//! Links handed to the running app from outside (a second launch's files, a copy seen by Monitor the clipboard) open
//! Add Links in front (§5.3): the main window is brought back first, and Add Links takes the focus a frame later, so
//! its focus is the last one the system is asked for. Sent in the same frame, the main window's won on Windows and
//! Add Links stayed hidden behind it.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use egui::{ViewportCommand, ViewportId, vec2};
use egui_kittest::Harness;
use hd_core::manager::{Manager, Row};
use hd_core::scratch::Scratch;
use hdm_app::desktop::Desktop;
use hdm_app::drops;
use hdm_app::main_window::MainWindow;
use hdm_app::system::System;

/// Notes each show of the main window, and asks for its focus as every system's own code does.
#[derive(Clone, Default)]
struct Shows(Rc<RefCell<usize>>);

impl Shows {
    fn take(&self) -> usize {
        std::mem::take(&mut self.0.borrow_mut())
    }
}

impl Desktop for Shows {
    fn hide(&mut self, _: &egui::Context) {}
    fn show(&mut self, ctx: &egui::Context) {
        *self.0.borrow_mut() += 1;
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }
    fn keep_awake(&mut self, _: bool) {}
    fn finished(&mut self, _: &Row) {}
    fn failed(&mut self, _: &Row, _: &str) {}
}

struct App(MainWindow);

/// As the app runs it: `logic` before each frame.
impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.0.logic(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.draw(ui);
    }
}

/// What is handed over is the app's own (one inbox per app): these tests take turns.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The window over a real manager (Add Links needs one); the windows it opens are drawn inside it, as the harness
/// can't open windows, so their viewport commands arrive with the main window's.
fn harness(manager: &Manager, desktop: &Shows) -> Harness<'static, App> {
    let window = MainWindow::new(Box::new(manager.clone()), System::CURRENT).with_manager(manager.clone()).with_clipboard(|| None).with_desktop(desktop.clone());
    harness_of(window, desktop)
}

fn harness_of(window: MainWindow, desktop: &Shows) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(vec2(hdm_app::FIRST_SIZE[0], hdm_app::FIRST_SIZE[1]))
        .with_os(common::OS)
        .with_context_setup(|ctx| {
            hdm_app::theme::install(ctx);
            ctx.set_embed_viewports(true);
        })
        .build_eframe(|_| App(window));
    h.run_steps(2);
    desktop.take();
    h
}

/// How many times the last frame asked the system for the focus (the main window's and its windows' together).
fn focuses(h: &Harness<'static, App>) -> usize {
    let asked = |id: &ViewportId| h.output().viewport_output.get(id).map(|o| o.commands.iter().filter(|c| matches!(c, ViewportCommand::Focus)).count()).unwrap_or(0);
    h.output().viewport_output.keys().map(asked).sum()
}

fn links_file(root: &std::path::Path, name: &str, links: &str) -> std::path::PathBuf {
    let file = root.join(name);
    std::fs::write(&file, links).unwrap();
    file
}

#[test]
fn a_second_launchs_links_open_add_links_and_it_takes_the_focus_after_the_main_window() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let root = Scratch::dir("hdm-handover-new");
    let manager = Manager::open(&root.join("data")).unwrap();
    let desktop = Shows::default();
    let mut h = harness(&manager, &desktop);

    drops::hand_and_show(vec![links_file(&root, "links.txt", "https://example.invalid/one.zip")], None);
    h.step();
    assert_eq!(h.state().0.window_titles(), vec!["Add 1 Link"]);
    assert_eq!(desktop.take(), 1, "the main window comes back");
    assert_eq!(focuses(&h), 1, "in this frame only the main window asks for the focus");
    h.step();
    assert_eq!(desktop.take(), 0);
    assert_eq!(focuses(&h), 1, "Add Links asks for it a frame later, so it is in front");
    h.step();
    assert_eq!(focuses(&h), 0, "once");
    manager.quit(std::time::Duration::from_secs(5));
}

#[test]
fn a_second_launchs_links_joining_an_open_add_links_bring_it_in_front_too() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let root = Scratch::dir("hdm-handover-open");
    let manager = Manager::open(&root.join("data")).unwrap();
    let desktop = Shows::default();
    let mut h = harness(&manager, &desktop);

    drops::hand(drops::Handed::Text("https://example.invalid/one.zip".into()));
    h.run_steps(3);
    assert_eq!(h.state().0.window_titles(), vec!["Add 1 Link"]);
    assert_eq!(desktop.take(), 0, "a drop on the window brings nothing back");
    assert_eq!(focuses(&h), 0);

    drops::hand_and_show(vec![links_file(&root, "more.txt", "https://example.invalid/two.zip")], None);
    h.step();
    assert_eq!(h.state().0.window_titles(), vec!["Add 2 Links"]);
    assert_eq!((desktop.take(), focuses(&h)), (1, 1), "the main window first");
    h.step();
    assert_eq!((desktop.take(), focuses(&h)), (0, 1), "then Add Links");
    manager.quit(std::time::Duration::from_secs(5));
}

#[test]
fn a_show_alone_leaves_the_focus_with_the_main_window() {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let root = Scratch::dir("hdm-handover-show");
    let manager = Manager::open(&root.join("data")).unwrap();
    let desktop = Shows::default();
    let mut h = harness(&manager, &desktop);

    // Add Links is open from an earlier drop; a later launch without files asks only for the main window.
    drops::hand(drops::Handed::Text("https://example.invalid/one.zip".into()));
    h.run_steps(3);
    hdm_app::desktop::ask(hdm_app::desktop::Asked::Show);
    h.step();
    assert_eq!((desktop.take(), focuses(&h)), (1, 1));
    h.step();
    assert_eq!(focuses(&h), 0, "no window is put in front of it");
    manager.quit(std::time::Duration::from_secs(5));
}

#[test]
fn a_link_copied_while_the_clipboard_is_monitored_opens_add_links_in_front() {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let root = Scratch::dir("hdm-handover-copy");
    let manager = Manager::open(&root.join("data")).unwrap();
    let mut settings = manager.settings();
    settings.watch_clipboard = true;
    manager.set_settings(settings);
    let clip: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let read = {
        let c = clip.clone();
        move || c.lock().unwrap().clone().map(|text| hdm_app::work::Copied { text, html: String::new() })
    };
    let desktop = Shows::default();
    let window = MainWindow::new(Box::new(manager.clone()), System::CURRENT).with_manager(manager.clone()).with_clipboard(|| None).with_clipboard_watch(read).with_desktop(desktop.clone());
    let mut h = harness_of(window, &desktop);
    let steps_until = |h: &mut Harness<'static, App>, most: Duration, done: &dyn Fn(&MainWindow) -> bool| {
        let start = Instant::now();
        while start.elapsed() < most && !done(&h.state().0) {
            std::thread::sleep(Duration::from_millis(50));
            h.step();
        }
    };
    // The watcher starts and reads what is there before anything is copied.
    steps_until(&mut h, Duration::from_millis(1500), &|_| false);
    assert_eq!(desktop.take(), 0);

    *clip.lock().unwrap() = Some("TEST see https://example.invalid/one.zip".into());
    steps_until(&mut h, Duration::from_secs(20), &|m| !m.window_titles().is_empty());
    assert_eq!(h.state().0.window_titles(), vec!["Add 1 Link"], "the frame that opened it is the last one run");
    assert_eq!((desktop.take(), focuses(&h)), (1, 1), "the main window first");
    h.step();
    assert_eq!((desktop.take(), focuses(&h)), (0, 1), "then Add Links");
    manager.quit(Duration::from_secs(5));
}
