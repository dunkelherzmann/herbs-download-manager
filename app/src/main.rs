#![cfg_attr(windows, windows_subsystem = "windows")]

use hdm_app::{APP_ID, APP_NAME, ICON_PNG};

/// Until the mockups are approved the window is an empty frame: it proves the build, the icon, the theme and the
/// crash reports on each system, and nothing else.
struct Window {
    report: Option<std::path::PathBuf>,
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if let Some(report) = &self.report {
            ui.label(format!("The app closed by mistake last time. What happened is in {}. It stays on this computer and is sent nowhere.", report.display()));
        }
    }
}

fn main() -> eframe::Result {
    if std::env::args().any(|arg| arg == "--self-check") {
        std::process::exit(if hdm_app::self_check() { 0 } else { 1 });
    }
    let data_dir = hd_core::control::default_data_dir();
    hdm_app::crash::install(data_dir.join("crashes"));
    let mut viewport = egui::ViewportBuilder::default().with_title(APP_NAME).with_app_id(APP_ID).with_inner_size([1000.0, 640.0]).with_min_inner_size([720.0, 400.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }
    let mut options = eframe::NativeOptions { viewport, persistence_path: Some(data_dir.join("window.ron")), ..Default::default() };
    hdm_app::graphics(&mut options.wgpu_options.wgpu_setup);
    eframe::run_native(APP_NAME, options, Box::new(move |_cc| Ok(Box::new(Window { report: hdm_app::crash::last(&data_dir.join("crashes")) }))))
}
