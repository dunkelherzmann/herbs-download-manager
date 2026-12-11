//! The window of Herb's Download Manager, the same on the Mac, Linux and Windows. `main.rs` only opens it.
//! It follows the approved mockups in `design/desktop/`; so far the main window (`main_window`).

pub mod commands;
pub mod crash;
pub mod desktop;
pub mod desktop_native;
pub mod drop_target;
pub mod drops;
pub mod engine;
pub mod features;
pub mod gnome_keep_on_top;
pub mod icons;
pub mod list;
pub mod main_window;
pub mod open_with;
pub mod proxy;
pub mod queue_done;
pub mod segments_bar;
pub mod system;
pub mod text;
pub mod theme;
pub mod update;
pub mod webview;
pub mod widgets;
pub mod windows;
pub mod work;

pub const APP_NAME: &str = "Herb\u{2019}s Download Manager";
pub const APP_ID: &str = "org.herbsdownloadmanager.app";

/// The app id its windows carry (Wayland's app id, X11's class): a test copy ($HD_DATA_DIR) has its own, so the GNOME
/// Keep on Top helper never lifts the user's own copy for a test.
pub fn app_id() -> String {
    match std::env::var_os("HD_DATA_DIR") {
        Some(dir) if !dir.is_empty() => {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            dir.hash(&mut h);
            format!("{APP_ID}.Test{:016x}", h.finish())
        }
        _ => APP_ID.to_string(),
    }
}
pub const VERSION: &str = env!("HDM_VERSION");
/// The main window's size at its first start (the approved mockup's, design/desktop/main.svg).
pub const FIRST_SIZE: [f32; 2] = [1312.0, 700.0];
/// The main window's first width on a screen `screen` points wide: FIRST_SIZE's, or 40 narrower than a screen
/// that leaves less than a 40 margin, so it keeps its borders on a 1280-wide screen.
pub fn first_width(screen: f32) -> f32 {
    if screen < FIRST_SIZE[0] + 40.0 { (screen - 40.0).max(760.0) } else { FIRST_SIZE[0] }
}
/// The app's icon for its window, tray, notifications and alerts, in its system's icon grid (icon/make.sh).
#[cfg(not(windows))]
pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon-128.png");
#[cfg(windows)]
pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon-128-windows.png");

/// Leaves OpenGL out of the graphics choices on Windows, where Direct3D 12 and Vulkan cover every PC: some OpenGL
/// drivers put up a "LoadLibrary failed with error 126" box when merely asked whether they work (Herb's Contacts
/// Optimizer). `WGPU_BACKEND` still overrides.
pub fn graphics(setup: &mut eframe::egui_wgpu::WgpuSetup) {
    use eframe::wgpu::Backends;
    if let (true, eframe::egui_wgpu::WgpuSetup::CreateNew(new)) = (cfg!(windows) && Backends::from_env().is_none(), setup) {
        new.instance_descriptor.backends.remove(Backends::GL);
    }
}

/// `--self-check`: the built program starts and its engine answers, without opening a window.
pub fn self_check() -> bool {
    let engine = hd_core::version();
    let ok = !engine.is_empty() && !VERSION.is_empty();
    println!("{APP_NAME} {VERSION} self-check (engine {engine}): {}", if ok { "passed" } else { "FAILED" });
    ok
}

/// `hdm`, the command line and browser bridge, beside the app's own program (the .app's MacOS folder, the Flatpak's
/// bin, the Windows install folder).
pub fn hdm_path() -> Option<std::path::PathBuf> {
    let name = if cfg!(windows) { "hdm.exe" } else { "hdm" };
    std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(name))).filter(|p| p.exists())
}

/// S1 unset: the Downloads folder ($HD_DOWNLOADS_DIR for a test copy).
pub fn downloads_folder() -> std::path::PathBuf {
    match std::env::var_os("HD_DOWNLOADS_DIR").filter(|d| !d.is_empty()) {
        Some(dir) => std::path::PathBuf::from(dir),
        None => list::home().unwrap_or_default().join("Downloads"),
    }
}

/// Where new downloads go: Settings' folder while it's there, else the Downloads folder.
pub fn save_folder(manager: &hd_core::manager::Manager) -> std::path::PathBuf {
    manager.settings().save_to.map(std::path::PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(downloads_folder)
}
