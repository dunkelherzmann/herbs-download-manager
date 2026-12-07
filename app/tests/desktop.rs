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
    assert!(matches!(h.state().0.dialog(), Some(Dialog::Tell { heading, .. }) if heading == hdm_app::text::add::DROP_NO_LINKS));
    // A link dragged from a browser.
    drops::hand(Handed::Text("https://example.invalid/one.zip".into()));
    h.run_steps(2);
    assert_eq!(h.state().0.window_titles(), vec!["Add 1 Link"]);
    // A second launch's files (Open With): their links join the open Add Links window, and the window comes back.
    let file = root.join("links.txt");
    std::fs::write(&file, "https://example.invalid/two.zip\nhttps://example.invalid/three.zip").unwrap();
    drops::hand_and_show(vec![file]);
    h.run_steps(2);
    assert_eq!(h.state().0.window_titles(), vec!["Add 3 Links"]);
    assert!(drops::take().is_empty(), "each is taken once");
    manager.quit(std::time::Duration::from_secs(5));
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

// Open at login (Part II §1.1, S19): each system's entry, written to a scratch folder or registry key of the test's
// own, never the computer's.

mod login {
    use std::path::{Path, PathBuf};

    use hdm_app::desktop_native::login::*;

    fn scratch(name: &str) -> hd_core::scratch::Scratch {
        hd_core::scratch::Scratch::dir(&format!("hdm-app-login-{name}"))
    }

    /// A copy of the app in a folder whose name needs quoting.
    fn exe() -> PathBuf {
        if cfg!(windows) { PathBuf::from(r"C:\Program Files\Herb's DM & Co\herbs-download-manager.exe") } else { PathBuf::from("/Applications/Herb's DM & \"Co\" $1.app/Contents/MacOS/herbs-download-manager") }
    }

    #[test]
    fn the_launch_agent_starts_this_copy_in_the_background() {
        let plist = launch_agent(LABEL, &exe());
        assert_eq!(launch_agent_program(&plist).as_deref(), Some(exe().to_string_lossy().as_ref()));
        assert!(plist.contains("<string>--background</string>") && plist.contains("<key>RunAtLoad</key>\n\t<true/>"), "{plist}");
        assert!(plist.contains("&amp; \"Co\""), "the path is escaped for XML: {plist}");
    }

    #[test]
    fn the_launch_agent_is_on_only_for_this_copy_and_goes_when_turned_off() {
        let dir = scratch("agent");
        let agents = dir.join("LaunchAgents");
        assert!(!agent_in(&agents, LABEL, &exe()), "none yet");
        set_agent_in(&agents, LABEL, &exe(), true).unwrap();
        assert!(agent_in(&agents, LABEL, &exe()));
        assert!(!agent_in(&agents, LABEL, Path::new("/Applications/Older copy.app/Contents/MacOS/herbs-download-manager")), "another copy's entry shows off");
        set_agent_in(&agents, LABEL, &exe(), false).unwrap();
        assert!(!agent_in(&agents, LABEL, &exe()));
        assert!(!agents.join(format!("{LABEL}.plist")).exists());
        set_agent_in(&agents, LABEL, &exe(), false).expect("turning off twice is fine");
    }

    /// macOS doesn't take a freshly written agent as switched off in Login Items, or the checkbox would turn itself
    /// off again at once.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_new_launch_agent_is_not_taken_as_switched_off() {
        let dir = scratch("agent-status");
        let agents = dir.join("LaunchAgents");
        let label = format!("org.herbsdownloadmanager.app.login.status-{}", std::process::id());
        set_agent_in(&agents, &label, &exe(), true).unwrap();
        assert!(!switched_off(&agents.join(format!("{label}.plist"))));
    }

    #[test]
    fn the_autostart_entry_starts_this_copy_in_the_background() {
        let entry = autostart_entry(&exe());
        let exec = autostart_exec(&entry).expect("on");
        assert!(exec.ends_with(" --background"), "{exec}");
        assert_eq!(exec_program(&exec), exe().to_string_lossy());
        assert_eq!(exec_line(Path::new("/opt/hdm/herbs-download-manager")), "/opt/hdm/herbs-download-manager --background", "quoted only when it must be");
        // A field code's % is written %% (the desktop entry spec), and read back as one.
        let percent = Path::new("/home/h/100% done/herbs-download-manager");
        assert_eq!(exec_line(percent), "\"/home/h/100%% done/herbs-download-manager\" --background");
        assert_eq!(exec_program(&exec_line(percent)), percent.to_string_lossy());
        // Turned off in the desktop's settings.
        assert_eq!(autostart_exec(&format!("{entry}Hidden=true\n")), None);
        assert_eq!(autostart_exec(&entry.replace("X-GNOME-Autostart-enabled=true", "X-GNOME-Autostart-enabled=false")), None);
        // A key of another group doesn't count.
        assert!(autostart_exec(&format!("{entry}[Desktop Action New]\nHidden=true\n")).is_some());
        // The portal's entry for the Flatpak.
        let portal = "[Desktop Entry]\nType=Application\nName=org.herbsdownloadmanager.app\nExec=flatpak run --command=herbs-download-manager org.herbsdownloadmanager.app --background\nX-Flatpak=org.herbsdownloadmanager.app\n";
        assert!(autostart_exec(portal).is_some_and(|e| e.contains(FLATPAK_ID)));
    }

    #[test]
    fn the_autostart_entry_is_on_only_for_this_copy_and_goes_when_turned_off() {
        let dir = scratch("autostart");
        let autostart = dir.join("autostart");
        set_autostart_in(&autostart, &exe(), true).unwrap();
        assert!(autostart_in(&autostart, &exe()));
        assert!(!autostart_in(&autostart, Path::new("/home/h/old/herbs-download-manager")), "another copy's entry shows off");
        set_autostart_in(&autostart, &exe(), false).unwrap();
        assert!(!autostart_in(&autostart, &exe()));
        set_autostart_in(&autostart, &exe(), false).expect("turning off twice is fine");
    }

    #[test]
    fn the_run_value_starts_this_copy_in_the_background() {
        let exe = Path::new(r"C:\Program Files\Herb's DM & Co\herbs-download-manager.exe");
        let value = run_value(exe);
        assert!(value.starts_with('"') && value.ends_with("\" --background"), "{value}");
        assert_eq!(run_program(&value), exe.to_string_lossy());
        assert_eq!(run_program(r"C:\hdm\hdm.exe --background"), r"C:\hdm\hdm.exe");
        // Task Manager's switch: 02… on, 03… off, none on.
        assert!(approved(None));
        assert!(approved(Some(&[2, 0, 0, 0])));
        assert!(!approved(Some(&[3, 0, 0, 0])));
    }

    #[test]
    fn a_test_copy_never_opens_at_login() {
        assert!(!allowed_for(Some(std::ffi::OsStr::new("/tmp/hdm-test"))));
        assert!(allowed_for(None));
        assert!(allowed_for(Some(std::ffi::OsStr::new(""))), "an empty $HD_DATA_DIR is no test copy");
    }

    /// launchd itself loads the agent and starts the program with `--background`, as it does at login.
    #[cfg(target_os = "macos")]
    #[test]
    fn launchd_starts_the_agent_with_background() {
        let dir = scratch("launchd");
        let ran = dir.join("ran.txt");
        let program = dir.join("recorder.sh");
        std::fs::write(&program, format!("#!/bin/sh\necho \"$@\" > '{}'\n", ran.display())).unwrap();
        std::process::Command::new("chmod").arg("+x").arg(&program).status().unwrap();
        let label = format!("org.herbsdownloadmanager.app.login.test-{}", std::process::id());
        let agents = dir.join("LaunchAgents");
        set_agent_in(&agents, &label, &program, true).unwrap();
        let uid = unsafe { libc::getuid() };
        let plist = agents.join(format!("{label}.plist"));
        let loaded = std::process::Command::new("/bin/launchctl").arg("bootstrap").arg(format!("gui/{uid}")).arg(&plist).status().unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !ran.exists() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let _ = std::process::Command::new("/bin/launchctl").arg("bootout").arg(format!("gui/{uid}/{label}")).status();
        assert!(loaded.success(), "launchd refused the agent");
        assert_eq!(std::fs::read_to_string(&ran).expect("launchd started it").trim(), "--background");
    }

    #[cfg(windows)]
    #[test]
    fn the_run_entry_is_on_only_for_this_copy_and_task_managers_switch_counts() {
        let base = format!(r"Software\HerbsDownloadManagerTests\login-{}", std::process::id());
        let (run, approved_key) = (format!(r"{base}\Run"), format!(r"{base}\StartupApproved\Run"));
        let check = || {
            assert!(!run_in(&run, &approved_key, &exe()), "none yet");
            set_run_in(&run, &approved_key, &exe(), true).unwrap();
            assert!(run_in(&run, &approved_key, &exe()));
            assert!(run_in(&run, &approved_key, Path::new(&exe().to_string_lossy().to_uppercase())), "Windows paths ignore case");
            assert!(!run_in(&run, &approved_key, Path::new(r"C:\old\herbs-download-manager.exe")), "another copy's entry shows off");
            // Turned off in Task Manager, then on again here.
            reg::set_bytes(&approved_key, RUN_NAME, &[3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
            assert!(!run_in(&run, &approved_key, &exe()), "Task Manager's switch shows off");
            set_run_in(&run, &approved_key, &exe(), true).unwrap();
            assert!(run_in(&run, &approved_key, &exe()));
            set_run_in(&run, &approved_key, &exe(), false).unwrap();
            assert!(!run_in(&run, &approved_key, &exe()));
            set_run_in(&run, &approved_key, &exe(), false).expect("turning off twice is fine");
        };
        let result = std::panic::catch_unwind(check);
        reg::delete_tree(&base);
        result.unwrap();
    }
}
