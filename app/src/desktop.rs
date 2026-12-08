//! What the window asks of the system around it (§2, §9 S9, §10): to hide and bring it back, to keep the computer
//! awake while downloads run, and to announce a finished or failed download. `Plain` does only what egui itself can (the
//! tests); `crate::system_desktop::Native` is each system's own code. Other threads (a second launch through `hdm`'s
//! door, the status area's icon) ask through `ask`, which the window reads in its next frame.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use hd_core::manager::Row;

pub trait Desktop {
    /// Out of sight, the app still running: in the Dock (Mac), the status area (Linux), the notification area
    /// (Windows).
    fn hide(&mut self, ctx: &egui::Context);
    /// The window's close button or Close Window: out of sight as Hide is, on the Mac the window alone.
    fn closed(&mut self, ctx: &egui::Context) {
        self.hide(ctx);
    }
    /// Back on screen and in front.
    fn show(&mut self, ctx: &egui::Context);
    /// Keep on Top (T11): the window above other apps' windows, or not.
    fn keep_on_top(&mut self, ctx: &egui::Context, on: bool) {
        let level = if on { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
    }
    /// A window of the app's own just opened: it follows Keep on Top as the others do.
    fn window_opened(&mut self, _on_top: bool) {}
    /// How the last Keep on Top turned out, once, where the system needs a helper for it (GNOME); None meanwhile.
    fn keep_on_top_outcome(&mut self) -> Option<crate::gnome_keep_on_top::Outcome> {
        None
    }
    /// Called when downloads start or stop running: the computer doesn't sleep on its own while they run (§10).
    fn keep_awake(&mut self, downloading: bool);
    /// A download just finished and Settings ▸ Show a notification (S9) is on.
    fn finished(&mut self, row: &Row);
    /// A download just failed, for `reason`, and S9 is on: announced as a finished one is, so a failure while the
    /// window is out of sight isn't missed.
    fn failed(&mut self, row: &Row, reason: &str);
    /// True where a window can't be hidden, only closed (Wayland): closing it closes it for real, the app runs on
    /// without one (`away`), and Show opens a new one.
    fn closes_for_real(&self) -> bool {
        false
    }
}

/// Only what egui does itself: the window shown or not.
pub struct Plain;

impl Desktop for Plain {
    fn hide(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }
    fn show(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
    fn keep_awake(&mut self, _: bool) {}
    fn finished(&mut self, _: &Row) {}
    fn failed(&mut self, _: &Row, _: &str) {}
}

/// What another thread asks of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Bring the window back (a second launch, a click on the icon, Show in its menu).
    Show = 1,
    /// The Mac app menu's About Herb's Download Manager.
    About = 2,
    /// The Mac app menu's Settings….
    Settings = 3,
    /// The Mac app menu's Check for Updates….
    CheckForUpdates = 4,
    /// Quit, asking first while downloads run (Quit in the icon's menu, the Mac app menu's Quit); the highest, so it
    /// outranks every other ask made in the same frame.
    Quit = 5,
}

static ASKED: AtomicU8 = AtomicU8::new(0);
static CONTEXT: Mutex<Option<egui::Context>> = Mutex::new(None);
/// Closed for real (`Desktop::closes_for_real`): no window until something wants one.
static AWAY: AtomicBool = AtomicBool::new(false);
static WANTED: AtomicBool = AtomicBool::new(false);
static WOKEN: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// The window's context, so an ask wakes it while it's hidden; a window opened again brings its own.
pub fn wake_with(ctx: &egui::Context) {
    *CONTEXT.lock().unwrap() = Some(ctx.clone());
}

/// Asks the window from any thread; it answers in its next frame (Quit outranks Show).
pub fn ask(what: Asked) {
    ASKED.fetch_max(what as u8, Ordering::SeqCst);
    wake_window();
}

/// Wakes the window (or the app, while it has none) to look at what was handed to it.
pub fn wake_window() {
    if let Some(ctx) = CONTEXT.lock().unwrap().as_ref() {
        ctx.request_repaint();
    }
    wake();
}

/// The window closed for real, or opened again.
pub fn set_away(away: bool) {
    AWAY.store(away, Ordering::SeqCst);
}

pub fn away() -> bool {
    AWAY.load(Ordering::SeqCst)
}

/// While away: something wants the window (Show, a question); `take_wanted` tells the app to open it again.
pub fn want_window() {
    WANTED.store(true, Ordering::SeqCst);
    wake();
}

pub fn take_wanted() -> bool {
    WANTED.swap(false, Ordering::SeqCst)
}

fn wake() {
    *WOKEN.0.lock().unwrap() = true;
    WOKEN.1.notify_all();
}

/// While away: waits for an ask or `want_window`, at most `most`.
pub fn wait(most: Duration) {
    let woken = WOKEN.0.lock().unwrap();
    let mut woken = WOKEN.1.wait_timeout_while(woken, most, |w| !*w).unwrap().0;
    *woken = false;
}

/// What was asked since the last frame, once.
pub fn take_asked() -> Option<Asked> {
    match ASKED.swap(0, Ordering::SeqCst) {
        1 => Some(Asked::Show),
        2 => Some(Asked::About),
        3 => Some(Asked::Settings),
        4 => Some(Asked::CheckForUpdates),
        5 => Some(Asked::Quit),
        _ => None,
    }
}
