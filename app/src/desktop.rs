//! What the window asks of the system around it (§2, §9 S9, §10): to hide and bring it back, to keep the computer
//! awake while downloads run, and to announce a finished or failed download, or one summary for downloads started
//! together (`Batches`). `Plain` does only what egui itself can (the
//! tests); `crate::system_desktop::Native` is each system's own code. Other threads (a second launch through `hdm`'s
//! door, the status area's icon) ask through `ask`, which the window reads in its next frame.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use hd_core::manager::{Row, Status};

use crate::text::main_window as t;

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
    /// The language changed: menus the system draws take its words (the Mac's menu bar, Linux's status-area menu;
    /// Windows builds its notification-area menu each time it opens).
    fn language_changed(&mut self) {}
    /// A download just finished and Settings ▸ Show a notification (S9) is on.
    fn finished(&mut self, row: &Row);
    /// A download just failed, for `reason`, and S9 is on: announced as a finished one is, so a failure while the
    /// window is out of sight isn't missed.
    fn failed(&mut self, row: &Row, reason: &str);
    /// Downloads started together all stopped, and S9 is on: one notice for them, `title` and `body` from
    /// `Batches`; a click brings the window back.
    fn summary(&mut self, _title: &str, _body: &str) {}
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

/// What a look at the list announces (S9).
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// A download on its own finished.
    Finished(Row),
    /// A download on its own failed, and why.
    Failed(Row, String),
    /// Downloads started together all stopped: "Some downloads failed", "2 downloaded, 1 failed" and the names,
    /// failed ones first.
    Summary { title: &'static str, body: String },
}

/// Downloads that start within this of the last one to start join its batch: one Add Links, one add-on batch or
/// Start All, however long adding them takes.
const GATHER: Duration = Duration::from_secs(2);
/// Seconds since it was added within which a download first seen already ended counts as just started.
const FRESH: u64 = 5;
/// Names a summary gives before "and N more".
const NAMES: usize = 3;

/// Downloads started together, told once when the last of them stops (S9): Add Links with 200 files gives one
/// notice, not 200. A download started on its own, or already running at the first look, keeps its own notice.
#[derive(Default)]
pub struct Batches {
    looked: bool,
    /// Whether the queue ran at the last read.
    queue_ran: bool,
    batches: Vec<Batch>,
}

struct Batch {
    ids: Vec<u64>,
    last_joined: Instant,
    /// What each member ended as, in the order they ended; a member started again loses its entry.
    ended: Vec<Notice>,
}

/// Running, or waiting in a queue that runs: a download waiting in a stopped queue doesn't hold back its batch's
/// summary, and starts again with the queue.
fn active(status: &Status, queue_running: bool) -> bool {
    (queue_running && matches!(status, Status::Waiting)) || status.is_running()
}

fn id_of(notice: &Notice) -> Option<u64> {
    match notice {
        Notice::Finished(r) | Notice::Failed(r, _) => Some(r.id),
        Notice::Summary { .. } => None,
    }
}

impl Batches {
    /// Compares the list `before` with the list `now` (read at `at`) and says what to announce; nothing at the first
    /// look. Call it at every read, notifications on or off, so it knows which downloads started together.
    pub fn update(&mut self, before: &[Row], now: &[Row], queue_running: bool, at: Instant) -> Vec<Notice> {
        let queue_ran = std::mem::replace(&mut self.queue_ran, queue_running);
        if !self.looked {
            self.looked = true;
            return Vec::new();
        }
        let mut told = Vec::new();
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        for row in now {
            let was = before.iter().find(|b| b.id == row.id).map(|b| &b.status);
            let mut member = self.batches.iter().position(|b| b.ids.contains(&row.id));
            if active(&row.status, queue_running) && !was.is_some_and(|s| active(s, queue_ran)) {
                match member {
                    Some(i) => self.batches[i].ended.retain(|n| id_of(n) != Some(row.id)),
                    None => {
                        self.join(row.id, at);
                    }
                }
                continue;
            }
            // Added just now and already ended (a fast server, between two reads): it started with the others.
            // One brought back by Undo was added long ago.
            let fresh = was.is_none() && row.added.saturating_add(FRESH) >= clock;
            let notice = match &row.status {
                Status::Finished if fresh || was.is_some_and(|s| *s != Status::Finished) => Notice::Finished(row.clone()),
                Status::Failed(reason) if fresh || was.is_some_and(|s| !matches!(s, Status::Failed(_))) => Notice::Failed(row.clone(), reason.clone()),
                _ => continue,
            };
            if fresh {
                member = Some(self.join(row.id, at));
            }
            match member {
                Some(i) => self.batches[i].ended.push(notice),
                None => told.push(notice),
            }
        }
        let still = |id: &u64| now.iter().any(|r| r.id == *id && active(&r.status, queue_running));
        let (running, over): (Vec<Batch>, Vec<Batch>) = std::mem::take(&mut self.batches).into_iter().partition(|b| b.ids.iter().any(still));
        self.batches = running;
        for mut batch in over {
            match batch.ended.len() {
                0 => {}
                1 => told.push(batch.ended.remove(0)),
                _ => told.push(summary(&batch.ended)),
            }
        }
        told
    }
}

impl Batches {
    /// `id` started at `at`: it joins the batch the last download started within `GATHER` of, or a new one. Its index.
    fn join(&mut self, id: u64, at: Instant) -> usize {
        match self.batches.iter().rposition(|b| at.saturating_duration_since(b.last_joined) <= GATHER) {
            Some(i) => {
                self.batches[i].ids.push(id);
                self.batches[i].last_joined = at;
                i
            }
            None => {
                self.batches.push(Batch { ids: vec![id], last_joined: at, ended: Vec::new() });
                self.batches.len() - 1
            }
        }
    }
}

/// "Some downloads failed", "2 downloaded, 1 failed", then up to three names, failed ones first.
fn summary(ended: &[Notice]) -> Notice {
    let failed: Vec<&str> = ended.iter().filter_map(|n| if let Notice::Failed(r, _) = n { Some(r.name.as_str()) } else { None }).collect();
    let finished: Vec<&str> = ended.iter().filter_map(|n| if let Notice::Finished(r) = n { Some(r.name.as_str()) } else { None }).collect();
    let title = match (finished.is_empty(), failed.is_empty()) {
        (_, true) => t::BATCH_FINISHED_TITLE(),
        (true, false) => t::BATCH_FAILED_TITLE(),
        (false, false) => t::BATCH_SOME_FAILED_TITLE(),
    };
    let mut counts = Vec::new();
    if !finished.is_empty() {
        counts.push(t::N_DOWNLOADED().replace("{n}", &finished.len().to_string()));
    }
    if !failed.is_empty() {
        counts.push(t::N_FAILED().replace("{n}", &failed.len().to_string()));
    }
    let names: Vec<&str> = failed.iter().chain(&finished).copied().collect();
    let mut line = names.iter().take(NAMES).copied().collect::<Vec<_>>().join(", ");
    if names.len() > NAMES {
        line = format!("{line} {}", t::AND_N_MORE().replace("{n}", &(names.len() - NAMES).to_string()));
    }
    Notice::Summary { title, body: format!("{}\n{line}", counts.join(", ")) }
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
