#![cfg_attr(windows, windows_subsystem = "windows")]


use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use hd_core::manager::{Manager, NewDownload};
use hdm_app::main_window::MainWindow;
use hdm_app::system::System;
use hdm_app::text::{fill, main_window as t};
use hdm_app::{APP_NAME, ICON_PNG};

/// Where the window keeps its layout in eframe's storage (`window.ron` in the data folder).
const LAYOUT_KEY: &str = "main-window";

struct App {
    window: MainWindow,
    manager: Manager,
    /// Frames left to learn the screen's width at the first start, to fit the first size to it (`first_width`).
    fit_first: u32,
}

/// The app outlives its window where a window closes for real (Wayland, `Desktop::closes_for_real`): each window
/// eframe opens shares it.
#[derive(Clone, Default)]
struct Shared(Rc<RefCell<Option<App>>>);

impl Shared {
    fn with<R>(&self, f: impl FnOnce(&mut App) -> R) -> R {
        f(self.0.borrow_mut().as_mut().expect("the app is made with the first window"))
    }
}

impl eframe::App for Shared {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.with(|app| {
            if app.fit_first > 0 {
                app.fit_first -= 1;
                if let Some(screen) = ctx.input(|i| i.viewport().monitor_size) {
                    app.fit_first = 0;
                    let width = hdm_app::first_width(screen.x);
                    if width < hdm_app::FIRST_SIZE[0] {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(width, hdm_app::FIRST_SIZE[1])));
                    }
                }
            }
            app.window.logic(ctx)
        });
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.with(|app| app.window.draw(ui));
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(LAYOUT_KEY, self.with(|app| app.window.layout_text()));
    }

    /// Quitting (§10): running downloads pause and start again at the next launch. A window closed for real
    /// (Wayland) isn't quitting: the app runs on in `main`.
    fn on_exit(&mut self) {
        if !hdm_app::desktop::away() {
            self.with(|app| app.manager.quit(QUIT_WAIT));
        }
    }
}

const QUIT_WAIT: Duration = Duration::from_secs(5);
/// How long a second launch waits for the copy holding the list to answer.
const LOCK_WAIT: Duration = Duration::from_secs(30);

/// A second launch's request to the copy that holds the list: bring its window back with the files this launch was
/// handed (§5.4), unless it came `--background`.
fn hand_over(data_dir: &std::path::Path, background: bool, files: &[std::path::PathBuf]) {
    if background && files.is_empty() {
        return;
    }
    let files = files.iter().map(|f| f.to_string_lossy().into_owned()).collect();
    // GNOME's launcher starts the app with an activation token: the running copy needs it to raise its window there.
    let activation = std::env::var("XDG_ACTIVATION_TOKEN").ok().filter(|t| !t.is_empty());
    let show = hd_core::control::Request { command: "show".into(), files, activation, ..Default::default() };
    if !hd_core::control::send(data_dir, &show).is_ok_and(|a| a.ok) {
        eprintln!("{}", fill(t::ANOTHER_COPY(), &[("folder", &data_dir.display().to_string())]));
    }
}

/// The message for what was set aside at the start, or `None` when nothing was.
fn damaged_text(damaged: &[hd_core::settings::SetAside]) -> Option<(String, String)> {
    if damaged.is_empty() {
        return None;
    }
    let lines: Vec<String> = damaged
        .iter()
        .map(|d| {
            let what = match (d.file, d.from_backup) {
                ("settings.json", true) => t::DAMAGED_SETTINGS_KEPT(),
                ("settings.json", false) => t::DAMAGED_SETTINGS_EMPTY(),
                (_, true) => t::DAMAGED_LIST_KEPT(),
                (_, false) => t::DAMAGED_LIST_EMPTY(),
            };
            let file = d.moved_to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            format!("{what} {}", fill(t::DAMAGED_WHERE(), &[("file", &file)]))
        })
        .collect();
    Some((t::DAMAGED().to_string(), lines.join("\n\n")))
}

fn main() -> eframe::Result {
    if std::env::args().any(|arg| arg == "--self-check") {
        std::process::exit(if hdm_app::self_check() { 0 } else { 1 });
    }
    // The same data folder as today's three apps, so the list carries over; a test copy's is $HD_DATA_DIR.
    let data_dir = hd_core::control::default_data_dir();
    // The language Settings picked, else the system's (Part I, Languages), before anything says a word.
    hdm_app::text::follow(&data_dir);
    hdm_app::text::follow_system_live(data_dir.clone());
    let test_copy = std::env::var_os("HD_DATA_DIR").is_some_and(|d| !d.is_empty());
    let args: Vec<String> = std::env::args().collect();
    // The extension's right-click menu opens the app with `--background` (§13): minimized, without the focus.
    let background = args.iter().any(|a| a == "--background");
    // Files handed to the app (§5.4): Open With, a drop on the `.exe` or its shortcut, Linux's `--open %F`. Their
    // links open Add Links. The Mac hands them as an Apple Event instead (`drop_target`).
    let files = hdm_app::drops::file_args(&args);
    // One copy per list (§10): another copy answering for this data folder keeps it and brings its window back. One
    // still starting doesn't answer yet and one quitting no longer does, but both hold the list's lock: this launch
    // waits for an answer (and hands over) or for the lock to come free (and starts), so two never write the list.
    let ping = hd_core::control::Request { command: "list".into(), filter: Some("downloading".into()), ..Default::default() };
    let answers = || hd_core::control::send(&data_dir, &ping).is_ok();
    let _list_lock = match hd_core::manager::claim_list(&data_dir, answers, LOCK_WAIT) {
        hd_core::manager::Claim::Mine(lock) => Some(lock),
        hd_core::manager::Claim::Running => {
            hand_over(&data_dir, background, &files);
            return Ok(());
        }
        // A folder that can't be locked (some network drives) runs as before.
        hd_core::manager::Claim::Unlockable(e) => {
            eprintln!("Herb's Download Manager can't lock its list in {}: {e}", data_dir.display());
            None
        }
    };
    hdm_app::crash::install(data_dir.join("crashes"));
    // §9.2: the system's proxy for each address, set before the Manager makes its client.
    hdm_app::proxy::install(hdm_app::proxy::test_pac(&args, test_copy));
    let manager = match Manager::open(&data_dir) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Herb's Download Manager can't open its download list in {}: {e}", data_dir.display());
            std::process::exit(1);
        }
    };
    // A test copy never fills the system's Trash.
    if test_copy {
        manager.use_trash_folder(&data_dir.join("Trash"));
    }
    // A launch handed over (a second copy, `hdm show`) brings the window back, asked before the window exists too: it
    // is shown at its first frame.
    hd_core::control::on_show(|files, activation| hdm_app::drops::hand_and_show(files.into_iter().map(std::path::PathBuf::from).collect(), activation));
    // The browser extension's Downloads: Open, Show in Finder and a click on a download (§13.2).
    hd_core::control::on_window_ask(hdm_app::drops::window_ask);
    if !files.is_empty() {
        hdm_app::drops::hand_and_show(files, None);
    }
    // hdm, the command line and MCP server, reaches the app through it (§12).
    if let Err(e) = hd_core::control::serve(&manager, hdm_app::downloads_folder()) {
        eprintln!("hdm can't reach the app: {e}");
    }
    // Apps made for aria2 send downloads to its address while Settings ▸ Connections has it on (Part I §23).
    hd_core::aria2::start(&manager, hdm_app::downloads_folder());
    // Feeds the YouTube downloads Add Links made, each from its page out of sight, once it starts (§15).
    hdm_app::webview::start();
    // Test hook, as the Mac and Linux apps have: `--add URL` (repeatable) adds and starts a download.
    for pair in args.windows(2).filter(|p| p[0] == "--add") {
        let s = manager.settings();
        let folder = hdm_app::save_folder(&manager);
        manager.add(NewDownload {
            url: pair[1].clone(),
            folder,
            connections: s.connections,
            connections_per_server: s.connections_per_server,
            retries: s.retries,
            start: true,
            ..Default::default()
        });
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_app_id(hdm_app::app_id())
        .with_inner_size(hdm_app::FIRST_SIZE)
        .with_min_inner_size([760.0, 420.0])
        // Windows shows it without taking the focus; the Mac hands the focus back below.
        .with_active(!background);
    // Windows: the app's own drop target takes links and text as well as files (drop_target.rs), in place of winit's.
    #[cfg(windows)]
    {
        viewport = viewport.with_drag_and_drop(false);
    }
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }
    let mut options = eframe::NativeOptions { viewport, persistence_path: Some(data_dir.join("window.ron")), ..Default::default() };
    hdm_app::graphics(&mut options.wgpu_options.wgpu_setup);
    hdm_app::drop_target::before_launch();
    // Test hook: `--add-links URL` (repeatable) opens Add Links with those links, as pasting them would.
    let add_links: Vec<String> = args.windows(2).filter(|p| p[0] == "--add-links").map(|p| p[1].clone()).collect();
    let shared = Shared::default();
    loop {
        let app = shared.clone();
        // A first start (no window size kept yet) fits its width to a narrow screen once the screen is known.
        let fit_first = if data_dir.join("window.ron").exists() { 0 } else { 30 };
        let (manager, data_dir, add_links) = (manager.clone(), data_dir.clone(), add_links.clone());
        let shown = eframe::run_native(
            APP_NAME,
            options.clone(),
            Box::new(move |cc| {
                hdm_app::theme::install(&cc.egui_ctx);
                #[cfg(target_os = "linux")]
                hdm_app::theme::follow_desktop(&cc.egui_ctx);
                if app.0.borrow().is_some() {
                    hdm_app::desktop::wake_with(&cc.egui_ctx);
                    app.with(|a| a.window.reopened(&cc.egui_ctx));
                    return Ok(Box::new(app));
                }
                let layout = cc.storage.and_then(|s| s.get_string(LAYOUT_KEY)).unwrap_or_default();
                let desktop = hdm_app::desktop_native::Native::new(&cc.egui_ctx, &manager);
                hdm_app::drop_target::install(cc);
                #[cfg(windows)]
                hdm_app::desktop_native::quit_at_sign_out(cc);
                // The browser extension reaches the app through hdm beside it (§13): tell the browsers where it is. A test
                // copy leaves them pointing at the installed app.
                if !test_copy && let Some(hdm) = hdm_app::hdm_path() {
                    let data_dir = data_dir.clone();
                    std::thread::spawn(move || {
                        for problem in hd_core::browser::register(&hdm, &data_dir) {
                            eprintln!("{problem}");
                        }
                    });
                }
                let mut window = MainWindow::new(Box::new(manager.clone()), System::CURRENT)
                    .with_layout(&layout)
                    .with_manager(manager.clone())
                    .with_updater(hdm_app::update::window::Updater::new())
                    .with_desktop(desktop);
                // `--features SCRIPT OUT NAME=VALUE…`: the feature tests, each step through the window's own code.
                if let Some((script, out, vars)) = hdm_app::features::asked() {
                    let (host, bridge) = hdm_app::features::pair(cc.egui_ctx.clone());
                    window = window.with_features(bridge);
                    hdm_app::features::start(manager.clone(), host, script, out, vars);
                }
                if !add_links.is_empty() {
                    window.add_links(add_links);
                }
                // A list or settings set aside is said once (§10); a crash report then waits for the next start.
                if let Some((heading, body)) = damaged_text(&manager.damaged()) {
                    window.tell(heading, body);
                } else if let Some(report) = hdm_app::crash::last(&data_dir.join("crashes")) {
                    window.crashed(report);
                }
                if background {
                    cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    // winit brings the app forward at launch: give the focus back to the app the person was in.
                    #[cfg(target_os = "macos")]
                    if let Some(mtm) = objc2::MainThreadMarker::new() {
                        objc2_app_kit::NSApplication::sharedApplication(mtm).deactivate();
                    }
                }
                *app.0.borrow_mut() = Some(App { window, manager, fit_first });
                Ok(Box::new(app))
            }),
        );
        if !hdm_app::desktop::away() {
            return shown;
        }
        // The window closed for real (Wayland): the app runs on without one, the list read and questions noticed
        // as the window would, until something wants the window (Show, a question) or Quit.
        let ctx = egui::Context::default();
        hdm_app::desktop::wake_with(&ctx);
        loop {
            shared.with(|app| app.window.logic(&ctx));
            if shared.with(|app| app.window.quitting()) {
                shared.with(|app| app.manager.quit(QUIT_WAIT));
                return Ok(());
            }
            if hdm_app::desktop::take_wanted() {
                break;
            }
            hdm_app::desktop::wait(Duration::from_millis(500));
        }
        hdm_app::desktop::set_away(false);
    }
}
