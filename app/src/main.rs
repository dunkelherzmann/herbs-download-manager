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
        self.with(|app| app.window.logic(ctx));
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

fn main() -> eframe::Result {
    if std::env::args().any(|arg| arg == "--self-check") {
        std::process::exit(if hdm_app::self_check() { 0 } else { 1 });
    }
    // The same data folder as today's three apps, so the list carries over; a test copy's is $HD_DATA_DIR.
    let data_dir = hd_core::control::default_data_dir();
    let test_copy = std::env::var_os("HD_DATA_DIR").is_some_and(|d| !d.is_empty());
    // One copy per list: another one already serving this data folder keeps it, and brings its window back.
    let ping = hd_core::control::Request { command: "list".into(), filter: Some("downloading".into()), ..Default::default() };
    if hd_core::control::send(&data_dir, &ping).is_ok() {
        let show = hd_core::control::Request { command: "show".into(), ..Default::default() };
        if !hd_core::control::send(&data_dir, &show).is_ok_and(|a| a.ok) {
            eprintln!("{}", fill(t::ANOTHER_COPY, &[("folder", &data_dir.display().to_string())]));
        }
        return Ok(());
    }
    hdm_app::crash::install(data_dir.join("crashes"));
    // §9.2: the system's proxy for each address, set before the Manager makes its client.
    let args: Vec<String> = std::env::args().collect();
    hdm_app::proxy::install(hdm_app::proxy::test_pac(&args, test_copy));
    let manager = match Manager::open_forgetting_sign_ins(&data_dir) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Herb's Download Manager can't open its download list in {}: {e}", data_dir.display());
            std::process::exit(1);
        }
    };
    // A test copy never fills the system's Trash (the Mac app does the same, AppModel.swift).
    if test_copy {
        manager.use_trash_folder(&data_dir.join("Trash"));
    }
    // hdm, the command line and MCP server, reaches the app through it (§12).
    if let Err(e) = hd_core::control::serve(&manager, hdm_app::downloads_folder()) {
        eprintln!("hdm can't reach the app: {e}");
    }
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
        .with_min_inner_size([760.0, 420.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }
    let mut options = eframe::NativeOptions { viewport, persistence_path: Some(data_dir.join("window.ron")), ..Default::default() };
    hdm_app::graphics(&mut options.wgpu_options.wgpu_setup);
    let shared = Shared::default();
    loop {
        let app = shared.clone();
        let (manager, data_dir) = (manager.clone(), data_dir.clone());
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
                #[cfg(windows)]
                hdm_app::desktop_native::quit_at_sign_out(cc);
                hd_core::control::on_show(|| hdm_app::desktop::ask(hdm_app::desktop::Asked::Show));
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
                    .with_desktop(desktop);
                // `--features SCRIPT OUT NAME=VALUE…`: the feature tests, each step through the window's own code.
                if let Some((script, out, vars)) = hdm_app::features::asked() {
                    let (host, bridge) = hdm_app::features::pair(cc.egui_ctx.clone());
                    window = window.with_features(bridge);
                    hdm_app::features::start(manager.clone(), host, script, out, vars);
                }
                if let Some(report) = hdm_app::crash::last(&data_dir.join("crashes")) {
                    window.crashed(report);
                }
                *app.0.borrow_mut() = Some(App { window, manager });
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
