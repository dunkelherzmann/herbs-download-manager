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
    /// The total download speed where the app lives while its window is away (S30, Part II §2): on the Dock icon,
    /// on the status area's or notification area's icon. `None` puts the app's own icon back. Asked once a second
    /// while anything downloads and S30 is on.
    fn speed(&mut self, _speed: Option<&Speed>) {}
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

/// What the speed shows (S30): the total of every running download, and how many run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speed {
    pub bytes_per_second: u64,
    pub downloading: usize,
}

impl Speed {
    /// What `rows` give, none when nothing runs.
    pub fn of(rows: &[Row]) -> Option<Speed> {
        let running: Vec<&Row> = rows.iter().filter(|r| r.status.is_running()).collect();
        (!running.is_empty()).then(|| Speed { bytes_per_second: running.iter().map(|r| r.speed).sum(), downloading: running.len() })
    }

    /// The Dock's label: "↓ 2.1 MB/s".
    pub fn label(&self) -> String {
        format!("↓ {}/s", hd_core::format::bytes(self.bytes_per_second))
    }

    /// The status icon's label on GNOME: "2.1 MB/s".
    pub fn short_label(&self) -> String {
        format!("{}/s", hd_core::format::bytes(self.bytes_per_second))
    }

    /// The icon's hover text: "Herb's Download Manager · ↓ 2.1 MB/s · 2 downloading".
    pub fn tip(&self) -> String {
        hd_core::language::plural("desktop.main.speedTip", self.downloading as u64, &[("app", crate::APP_NAME), ("speed", &self.short_label())])
    }

    /// The number the icon is drawn as, in MB/s: one decimal under 10 ("2.1"), whole from 10 ("12"), 999 at most.
    pub fn number(&self) -> String {
        let tenths = (self.bytes_per_second as f64 / 100_000.0).round() as u64;
        if tenths < 100 {
            format!("{}{}{}", tenths / 10, hd_core::language::text("number.decimal"), tenths % 10)
        } else {
            ((self.bytes_per_second as f64 / 1_000_000.0).round() as u64).min(999).to_string()
        }
    }
}

/// The app icon's blue, behind the icon's number.
const SPEED_BLUE: [u8; 3] = [0x2f, 0x6f, 0xd6];

/// A 4×7 pixel font made for a 16 px icon (design/desktop/gd3-features P7): each digit 4 pixels wide, the decimal
/// point 1, the decimal comma 2.
fn pixel_glyph(c: char) -> &'static [&'static str; 7] {
    match c {
        '0' => &["0110", "1001", "1011", "1101", "1001", "1001", "0110"],
        '1' => &["0010", "0110", "0010", "0010", "0010", "0010", "0111"],
        '2' => &["0110", "1001", "0001", "0010", "0100", "1000", "1111"],
        '3' => &["1110", "0001", "0001", "0110", "0001", "0001", "1110"],
        '4' => &["0010", "0110", "1010", "1010", "1111", "0010", "0010"],
        '5' => &["1111", "1000", "1110", "0001", "0001", "1001", "0110"],
        '6' => &["0110", "1000", "1000", "1110", "1001", "1001", "0110"],
        '7' => &["1111", "0001", "0010", "0010", "0100", "0100", "0100"],
        '8' => &["0110", "1001", "1001", "0110", "1001", "1001", "0110"],
        '9' => &["0110", "1001", "1001", "0111", "0001", "0001", "0110"],
        ',' => &["00", "00", "00", "00", "00", "01", "10"],
        _ => &["0", "0", "0", "0", "0", "0", "1"],
    }
}

/// The icon drawn as `number` (`Speed::number`), `size` pixels square, RGBA row by row: white pixel digits on the
/// app icon's blue, in a square with rounded corners. The digits are centred; from 32 px on, each of their pixels
/// is drawn 2×2 (3×3 from 48), so they keep their share of the icon at 200% and above.
pub fn speed_picture(number: &str, size: u32) -> Vec<u8> {
    let n = size as i64;
    let mut out = vec![0u8; (n * n * 4) as usize];
    let radius = n as f64 * 0.2;
    for y in 0..n {
        for x in 0..n {
            // Coverage of the rounded square at this pixel, sampled 4×4, so its corners are smooth.
            let mut inside = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let (px, py) = (x as f64 + (sx as f64 + 0.5) / 4.0, y as f64 + (sy as f64 + 0.5) / 4.0);
                    let cx = px.clamp(radius, n as f64 - radius);
                    let cy = py.clamp(radius, n as f64 - radius);
                    if (px - cx).powi(2) + (py - cy).powi(2) <= radius * radius {
                        inside += 1;
                    }
                }
            }
            let at = ((y * n + x) * 4) as usize;
            out[at..at + 3].copy_from_slice(&SPEED_BLUE);
            out[at + 3] = (inside * 255 / 16) as u8;
        }
    }
    let scale = (n / 16).max(1);
    let glyphs: Vec<&[&str; 7]> = number.chars().map(pixel_glyph).collect();
    let width = glyphs.iter().map(|g| g[0].len() as i64).sum::<i64>() + glyphs.len().saturating_sub(1) as i64;
    let mut left = (n - width * scale) / 2;
    let top = (n - 7 * scale) / 2;
    for glyph in glyphs {
        for (row, bits) in glyph.iter().enumerate() {
            for (col, bit) in bits.bytes().enumerate() {
                if bit != b'1' {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        let (x, y) = (left + col as i64 * scale + dx, top + row as i64 * scale + dy);
                        if (0..n).contains(&x) && (0..n).contains(&y) {
                            let at = ((y * n + x) * 4) as usize;
                            out[at..at + 4].copy_from_slice(&[255, 255, 255, 255]);
                        }
                    }
                }
            }
        }
        left += (glyph[0].len() as i64 + 1) * scale;
    }
    out
}

/// GNOME's symbolic status icon while anything downloads (design/desktop/gd3-features P7): a white down arrow with
/// 2 px strokes centred on a 16 px grid (rows 2 to 13) and scaled to `size`, RGBA row by row. GNOME's top bar is dark in light and
/// dark mode alike, and its other status icons are white.
const ARROW: [&str; 16] = [
    "................",
    "................",
    ".......##.......",
    ".......##.......",
    ".......##.......",
    ".......##.......",
    ".......##.......",
    ".......##.......",
    "..##...##...##..",
    "...##..##..##...",
    "....##.##.##....",
    ".....######.....",
    "......####......",
    ".......##.......",
    "................",
    "................",
];

pub fn arrow_picture(size: u32) -> Vec<u8> {
    let n = size as usize;
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            if ARROW[y * 16 / n].as_bytes()[x * 16 / n] == b'#' {
                out[(y * n + x) * 4..][..4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
    }
    out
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
