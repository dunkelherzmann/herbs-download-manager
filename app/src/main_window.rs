//! The main window (SPECIFICATION.md §2–§4, design/desktop/layout.md): the header row, the sidebar, the download
//! list with its find bar, the footer, the ☰ Main Menu and a download's context menu, and the questions they ask.
//! It draws what the engine's rows say, read a few times a second, and does each command on the engine.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Align, Atom, Button, Color32, Id, Key, Layout as EguiLayout, Modifiers, RichText, Sense, Stroke, Ui, vec2};
use egui_extras::{Column as TableColumn, TableBuilder};
use hd_core::categories::{Categories, Id as Category};
use hd_core::format::Filter;
use hd_core::manager::{Row, Status};
use hd_core::schedule::WhenDone;

use crate::commands::{Command, Facts, Window, can_resume, on_disk};
use crate::engine::Engine;
use crate::icons::{self, Icon};
use crate::list::{self, Column, Layout, Selection};
use crate::system::System;
use crate::text::{fill, main_window as t, text, text_with};
use crate::theme;
use crate::windows::{self, Action, Kind, Open};
use hd_core::addflow::{AddSession, Choice, PendingLink, Step};
use hd_core::manager::Manager;

/// The widest text a column usually shows, measured for its first width on each system (none: its set width). A
/// retry is sized for the default wait (5:00): a longer one's status is cut short and shows whole in its hover.
fn column_samples(c: Column) -> Vec<String> {
    use hd_core::format::{size_text, status_text, time_left_text};
    use hd_core::manager::Status;
    // The English samples, and the same texts in the language in use, whose words may run longer.
    let (english, spoken): (&[&str], Vec<String>) = match c {
        Column::Status => (
            &["Failed (404 Not Found)", "Downloading 100%", "Failed · retry 3 of 3 in 5:00", "Finished · unpacked into Photos"],
            vec![status_text(&Status::Failed("404 Not Found".into()), None), status_text(&Status::Downloading, Some(1.0)), status_text(&Status::Paused, Some(1.0))],
        ),
        Column::Size => (&["0 B / Unknown", "88.8 GB / 88.8 GB"], vec![size_text(0, None, false)]),
        Column::Speed => (&["10.5 MB/s"], Vec::new()),
        Column::TimeLeft => (&["1 h 05 min"], vec![time_left_text(Some(3_900))]),
        Column::Connections => (&["32 / 32"], Vec::new()),
        Column::Mirrors => (&["2 / 3", "1 of 1"], vec![hd_core::language::text_with("mirrors.usedOfKnown", &[("used", "1"), ("known", "1")])]),
        Column::Added | Column::Finished => (&["Yesterday at 88:88"], Vec::new()),
        Column::Name | Column::Note | Column::Location => (&[], Vec::new()),
    };
    english.iter().map(|s| s.to_string()).chain(spoken).collect()
}
/// Room in a column beside its text: the title's lead-in (4 pt) and a gap before the next column's line.
const COLUMN_PAD: f32 = 12.0;
/// Room for the sort mark beside a title.
const SORT_MARK_ROOM: f32 = 16.0;
/// The Name column's narrowest first width, when the other columns are widened to fit a system's text.
const NAME_AT_LEAST: f32 = 150.0;
/// The columns that give up room first when not all fit, down to their titles: their grey text matters least.
const GIVE_FIRST: [Column; 4] = [Column::Added, Column::Finished, Column::Location, Column::Note];

/// How often the list is read from the engine (about four times a second).
pub const REFRESH: Duration = Duration::from_millis(250);
/// How often the speed on the Dock or the icon changes (S30).
const SPEED_EVERY: Duration = Duration::from_secs(1);
/// How long a note stays in the footer.
const NOTICE_FOR: Duration = Duration::from_secs(8);
const ROW_HEIGHT: f32 = 34.0;

/// The search field's id, so the window knows when it has the keys.
pub fn search_id() -> Id {
    Id::unique("hdm-search-field")
}

struct Notice {
    text: String,
    at: Instant,
    /// Removed from the list: the footer offers Undo.
    undo: bool,
}

/// What Delete does with the files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Removal {
    ListOnly,
    Trash,
    Erase,
}

/// A question or message over the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    Delete { ids: Vec<u64>, heading: String, files_gone: bool },
    Restart { ids: Vec<u64>, heading: String },
    /// Pausing loses what some downloads have (no source can resume them); `all` is Stop All.
    PauseLost { ids: Vec<u64>, heading: String, all: bool },
    Quit,
    /// A link's file name is in use (§5.6): Skip · Replace · Keep Both; `rest` is "Do the same for the rest".
    NameInUse { heading: String, body: String, more: bool, rest: bool },
    NotBuilt(Window),
    /// Note…, Rename… and Add Mirror…: a field over the main window; `fresh` until its first frame (Rename then
    /// selects the name before its extension).
    Note { id: u64, name: String, text: String },
    Rename { id: u64, name: String, text: String, fresh: bool },
    AddMirror { id: u64, name: String, text: String },
    Tell { heading: String, body: String },
    /// At the first start after a crash: where its report is, its first lines, Show in Finder · Copy Report · OK.
    Crash { path: PathBuf, shown: String, report: String },
    /// The queue is done (§11.1): a minute's countdown to `action`, at the clock's second `until`; Cancel or Now.
    QueueDone { action: WhenDone, until: i64 },
    /// A server wants a login (§9.1); `again` when it refused the one given this session.
    SignIn { host: String, name: String, more: usize, user: String, password: String, again: bool },
    /// An archive needs a password to unpack (§20): Skip · Unpack; `wrong` when the last one given was wrong.
    Password { id: u64, name: String, text: String, wrong: bool, tries_left: u32 },
}

pub struct MainWindow {
    engine: std::rc::Rc<dyn Engine>,
    pub system: System,
    clock: std::rc::Rc<dyn Fn() -> i64>,
    rows: Vec<Row>,
    /// Whether the ☰ menu was open in the last frame, so its button looks pressed.
    menu_open: std::cell::Cell<bool>,
    /// The segments of each download whose bar shows, read with the rows.
    segments: std::collections::HashMap<u64, Vec<hd_core::segments::Segment>>,
    refreshed: Option<Instant>,
    pub layout: Layout,
    selection: Selection,
    /// A row to bring into view in the next frame (the browser extension's Downloads showed it).
    scroll_to: Option<u64>,
    /// Where each shown row was drawn last frame: a drop on an unfinished one adds mirrors (§7.1).
    row_rects: Vec<(u64, egui::Rect)>,
    /// Where the Name column ends: a row a drag is over says what a drop does right of it.
    name_right: Option<f32>,
    /// The row files are dragged over, from the last frame: its cells right of Name give way to "Drop to add as mirrors".
    mirror_row: Option<u64>,
    /// The find bar's text, while it is open.
    search: Option<String>,
    focus_search: bool,
    /// Whether the search field had the keys before a menu opened (a menu takes them while it's open).
    typing: bool,
    notice: Option<Notice>,
    dialog: Option<Dialog>,
    /// Hide was chosen: the window goes out of sight in its next frame, the app keeps downloading.
    hide: bool,
    /// How many downloads Undo would put back.
    undo_count: usize,
    /// Quit was asked and answered: the window closes without asking again.
    quitting: bool,
    applied_on_top: Option<bool>,
    /// Keep on Top was turned on at launch, not by the user: its outcome says nothing unless it failed.
    on_top_quiet: bool,
    /// How many windows were open over this one after the last frame, to tell when one opens.
    windows_shown: usize,
    /// An Edit command for the search field, handed to it in the next frame, once it has the keys again.
    edit: Vec<egui::Event>,
    home: Option<PathBuf>,
    /// The engine itself, for the windows that add downloads (none in the tests of the list alone).
    manager: Option<Manager>,
    /// New Download, Add Links, Batch and the rest, each its own window.
    pub windows: Vec<Open>,
    /// Adds under way, in turn; the first may be waiting for an answer about a name in use.
    adds: std::collections::VecDeque<AddSession>,
    /// What ⌘V brought with no field to take it.
    pasted: Option<String>,
    /// Reads the clipboard's text (the tests give their own).
    clipboard: Box<dyn Fn() -> Option<String>>,
    /// Reads a copied part of a web page beside it: its HTML and the page's address (§5.2).
    clipboard_page: Box<dyn Fn() -> Option<crate::drop_target::CopiedPage>>,
    /// Monitor the clipboard (S16): the thread reading it while the setting is on, and how it reads (text and HTML).
    watch: Option<crate::work::ClipboardWatch>,
    watch_read: std::sync::Arc<dyn Fn() -> Option<crate::work::Copied> + Send + Sync>,
    /// `--features`: the scenario's steps, run at the start of a frame.
    features: Option<crate::features::Bridge>,
    /// Downloads already asked about a login, so a cancelled prompt isn't shown again until the download runs again.
    asked_login: std::collections::HashSet<u64>,
    /// `logic` already ran for the coming frame.
    logic_done: bool,
    /// How many times `logic` ran, to tell this frame from the one before.
    frames: u64,
    /// The window that last took links (Add Links), and in which frame.
    linked: Option<(egui::ViewportId, u64)>,
    /// A window to bring in front in this frame: it took links from outside while the main window was brought back.
    /// The main window's own focus was asked for a frame earlier, so this one is the last the system hears (sent
    /// together, the main window's won on Windows and Add Links stayed hidden behind it).
    front: Option<egui::ViewportId>,
    /// The system around the window: hiding, keeping awake, notifications.
    desktop: Box<dyn crate::desktop::Desktop>,
    batches: crate::desktop::Batches,
    /// Whether the computer is being kept awake, as last asked.
    awake: Option<bool>,
    /// When the speed was last handed to the Dock or the icon (S30), and what it was.
    speed_shown: Option<(Instant, Option<crate::desktop::Speed>)>,
    /// The language change the desktop's own menus last took (`text::changes`).
    language: u64,
    /// A command asked for outside a frame (`run_command`), run in the next.
    queued: Option<Command>,
    /// The columns' widths were remembered, or already fitted to this system's text.
    columns_fitted: bool,
    /// The column whose title is being dragged.
    column_drag: Option<Column>,
    /// Software Update: the daily check, Check Now's answer and its window (main.rs gives it; the tests leave it out,
    /// so none asks GitHub).
    updater: Option<crate::update::window::Updater>,
}

impl MainWindow {
    pub fn new(engine: Box<dyn Engine>, system: System) -> MainWindow {
        MainWindow {
            engine: std::rc::Rc::from(engine),
            system,
            clock: std::rc::Rc::new(|| chrono::Utc::now().timestamp()),
            rows: Vec::new(),
            menu_open: Default::default(),
            segments: Default::default(),
            refreshed: None,
            layout: Layout::default(),
            selection: Selection::default(),
            scroll_to: None,
            row_rects: Vec::new(),
            name_right: None,
            mirror_row: None,
            search: None,
            focus_search: false,
            typing: false,
            notice: None,
            dialog: None,
            hide: false,
            undo_count: 0,
            quitting: false,
            applied_on_top: None,
            on_top_quiet: false,
            windows_shown: 0,
            edit: Vec::new(),
            home: list::home(),
            manager: None,
            windows: Vec::new(),
            adds: Default::default(),
            pasted: None,
            clipboard: Box::new(clipboard_text),
            clipboard_page: Box::new(clipboard_page),
            watch: None,
            watch_read: std::sync::Arc::new(clipboard_text_and_html),
            features: None,
            asked_login: Default::default(),
            logic_done: false,
            frames: 0,
            linked: None,
            front: None,
            desktop: Box::new(crate::desktop::Plain),
            batches: crate::desktop::Batches::default(),
            awake: None,
            speed_shown: None,
            language: crate::text::changes(),
            queued: None,
            columns_fitted: false,
            column_drag: None,
            updater: None,
        }
    }

    /// The system around the window (main.rs gives each system's own; the tests a recorder).
    pub fn with_desktop(mut self, desktop: impl crate::desktop::Desktop + 'static) -> MainWindow {
        self.desktop = Box::new(desktop);
        self
    }

    /// Runs `c` in the next frame, as its menu item would.
    pub fn run_command(&mut self, c: Command) {
        self.queued = Some(c);
    }

    /// Where the clipboard's text comes from (the tests fix it), with no copied page beside it.
    pub fn with_clipboard(mut self, read: impl Fn() -> Option<String> + 'static) -> MainWindow {
        self.clipboard = Box::new(read);
        self.clipboard_page = Box::new(|| None);
        self
    }

    /// Where a copied page's HTML and address come from (the tests fix it); after `with_clipboard`.
    pub fn with_clipboard_page(mut self, read: impl Fn() -> Option<crate::drop_target::CopiedPage> + 'static) -> MainWindow {
        self.clipboard_page = Box::new(read);
        self
    }

    /// How Monitor the clipboard reads it (the tests give their own).
    pub fn with_clipboard_watch(mut self, read: impl Fn() -> Option<crate::work::Copied> + Send + Sync + 'static) -> MainWindow {
        self.watch_read = std::sync::Arc::new(read);
        self
    }

    /// The engine the add windows use.
    pub fn with_manager(mut self, manager: Manager) -> MainWindow {
        self.manager = Some(manager);
        self
    }

    /// The app's Software Update (main.rs only).
    pub fn with_updater(mut self, updater: crate::update::window::Updater) -> MainWindow {
        self.updater = Some(updater);
        self
    }

    /// Software Update's window is open (the footer's Update… reopens it).
    pub fn update_window_open(&self) -> bool {
        self.updater.as_ref().is_some_and(|u| u.is_open())
    }

    /// The windows open over the main window, by title.
    pub fn window_titles(&self) -> Vec<String> {
        self.windows.iter().map(Open::title).collect()
    }

    /// The time the list's dates are written against (the tests fix it).
    pub fn with_clock(mut self, now: impl Fn() -> i64 + 'static) -> MainWindow {
        self.clock = std::rc::Rc::new(now);
        self
    }

    /// The home folder Location shows as ~ (the tests fix it).
    pub fn with_home(mut self, home: Option<PathBuf>) -> MainWindow {
        self.home = home;
        self
    }

    /// The remembered layout (`layout_text`), as the last start left it.
    pub fn with_layout(mut self, text: &str) -> MainWindow {
        self.layout = Layout::from_text(text);
        self.columns_fitted = text.contains("column ");
        self
    }

    pub fn layout_text(&self) -> String {
        self.layout.to_text()
    }

    /// A message over the window (the crash report at the next start).
    pub fn tell(&mut self, heading: String, body: String) {
        self.dialog = Some(Dialog::Tell { heading, body });
    }

    /// The crash notice for this report (main.rs, at the first start after a crash).
    pub fn crashed(&mut self, path: PathBuf) {
        let report = std::fs::read_to_string(&path).unwrap_or_default();
        let shown = path.file_name().map(|n| format!("crashes/{}", n.to_string_lossy())).unwrap_or_default();
        self.dialog = Some(Dialog::Crash { path, shown, report });
    }

    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }

    pub fn search_text(&self) -> Option<&str> {
        self.search.as_deref()
    }

    pub fn notice_text(&self) -> Option<&str> {
        self.notice.as_ref().map(|n| n.text.as_str())
    }

    pub fn is_selected(&self, id: u64) -> bool {
        self.selection.contains(id)
    }

    /// Quitting was asked for and answered (or nothing was running): the host may close.
    /// A new window after one closed for real (Wayland): what the old one had applied is applied again.
    pub fn reopened(&mut self, ctx: &egui::Context) {
        self.applied_on_top = None;
        self.desktop.show(ctx);
    }

    pub fn quitting(&self) -> bool {
        self.quitting
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        if self.refreshed.is_none_or(|at| at.elapsed() >= REFRESH) {
            let before = std::mem::replace(&mut self.rows, self.engine.rows());
            self.segments = self.rows.iter().filter(|r| list::shows_bar(r)).map(|r| (r.id, self.engine.segments(r.id))).collect();
            let first = self.refreshed.is_none();
            self.refreshed = Some(Instant::now());
            let downloading = self.rows.iter().any(|r| r.status.is_running());
            if self.awake != Some(downloading) {
                self.awake = Some(downloading);
                self.desktop.keep_awake(downloading);
            }
            if self.speed_shown.is_none_or(|(at, _)| at.elapsed() >= SPEED_EVERY) {
                let speed = if self.engine.show_speed() { crate::desktop::Speed::of(&self.rows) } else { None };
                if self.speed_shown.is_none_or(|(_, shown)| shown != speed) {
                    self.desktop.speed(speed.as_ref());
                }
                self.speed_shown = Some((Instant::now(), speed));
            }
            if self.language != crate::text::changes() {
                self.language = crate::text::changes();
                self.desktop.language_changed();
            }
            // A download that finished or failed, or one summary for downloads started together (S9); none at the
            // first read.
            let notices = self.batches.update(&before, &self.rows, self.engine.queue_running(), Instant::now());
            if !first && self.engine.notify_when_finished() {
                for notice in notices {
                    match notice {
                        crate::desktop::Notice::Finished(row) => self.desktop.finished(&row),
                        crate::desktop::Notice::Failed(row, reason) => self.desktop.failed(&row, &reason),
                        crate::desktop::Notice::Summary { title, body } => self.desktop.summary(title, &body),
                    }
                }
            }
        }
        ctx.request_repaint_after(REFRESH);
    }

    /// The footer's line: "1 selected · 2 active · 10.7 MB/s · Queue running, 1 waiting".
    pub fn footer_text(&self) -> String {
        let active: Vec<&Row> = self.rows.iter().filter(|r| r.status.is_running()).collect();
        // A part that would say 0 is left out (the Designer's rule), except active, which the line starts from.
        let mut parts = Vec::new();
        if !self.selection.is_empty() {
            parts.push(hd_core::language::plural("desktop.main.selected", self.selection.len() as u64, &[]));
        }
        parts.push(fill(t::ACTIVE(), &[("n", &active.len().to_string())]));
        let speed: u64 = active.iter().map(|r| r.speed).sum();
        if speed > 0 {
            parts.push(hd_core::format::speed_text(speed));
        }
        // The queue's state always shows (the mockups' footers), stopped too with nothing waiting.
        parts.push(self.engine.queue_text().unwrap_or_else(|| if self.engine.queue_running() { t::QUEUE_RUNNING().into() } else { t::QUEUE_STOPPED().into() }));
        parts.join(t::SEPARATOR())
    }

    /// What runs whether or not the window shows (eframe calls it while hidden too, when asked to repaint): the list
    /// read again, the feature tests' steps, and the questions that bring the window back (the queue-done
    /// countdown, a server's login).
    pub fn logic(&mut self, ctx: &egui::Context) {
        self.logic_done = true;
        self.frames += 1;
        if let Some(id) = self.front.take()
            && let Some(open) = self.windows.iter_mut().find(|o| o.id == id)
        {
            open.focus = true;
        }
        // egui's own Ctrl+Q closes the window in front, which quits nothing: on Windows it hid the main window to the
        // notification area or closed New Download, the app left running. Quit is the app's command, with each
        // system's key (none on Windows, where Exit has none).
        if ctx.options(|o| !o.quit_shortcuts.is_empty()) {
            ctx.options_mut(|o| o.quit_shortcuts.clear());
        }
        self.refresh(ctx);
        self.feature_steps(ctx);
        self.step_adds();
        crate::drop_target::cover_windows();
        let zoom = ctx.zoom_factor();
        for dropped in crate::drops::take() {
            self.drop_at(dropped.what, dropped.at.map(|(x, y)| egui::pos2(x / zoom, y / zoom)));
        }
        if let Some(id) = crate::drops::take_shown_download() {
            self.show_download(id);
        }
        self.watch_clipboard(ctx);
        let ctx = ctx.clone();
        // A second launch or the status area's icon: Show brings the window back; Quit asks first while downloads run.
        match crate::desktop::take_asked() {
            Some(crate::desktop::Asked::Show) => self.show_behind_links(&ctx),
            Some(crate::desktop::Asked::About) => {
                self.desktop.show(&ctx);
                self.run_command(Command::About);
            }
            Some(crate::desktop::Asked::Settings) => {
                self.desktop.show(&ctx);
                self.run_command(Command::Settings);
            }
            Some(crate::desktop::Asked::CheckForUpdates) => {
                self.desktop.show(&ctx);
                self.run_command(Command::CheckForUpdates);
            }
            Some(crate::desktop::Asked::Quit) if self.engine.any_running() => {
                self.dialog = Some(Dialog::Quit);
                self.desktop.show(&ctx);
            }
            Some(crate::desktop::Asked::Quit) => {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            None => {}
        }
        // The scheduler's "When the queue is done": a countdown with Cancel first, never over another question.
        if self.dialog.is_none()
            && let Some(action) = self.engine.take_queue_done()
        {
            self.dialog = Some(Dialog::QueueDone { action, until: (self.clock)() + crate::queue_done::SECONDS });
            self.desktop.show(&ctx);
        }

        // A download that met a server wanting a login: asked once per failure, never during the feature tests (their
        // scenario gives the login itself).
        let waiting: std::collections::HashSet<u64> = self.rows.iter().filter(|r| r.needs_login.is_some()).map(|r| r.id).collect();
        self.asked_login.retain(|id| waiting.contains(id));
        if self.dialog.is_none()
            && self.features.is_none()
            && let Some(row) = self.rows.iter().find(|r| r.needs_login.is_some() && !self.asked_login.contains(&r.id))
        {
            let host = row.needs_login.clone().unwrap_or_default();
            let name = row.name.clone();
            let more = self.rows.iter().filter(|r| r.id != row.id && r.needs_login.as_deref() == Some(host.as_str())).count();
            self.asked_login.insert(row.id);
            let user = self.engine.signed_in_user(&host);
            self.dialog = Some(Dialog::SignIn { again: user.is_some(), user: user.unwrap_or_default(), password: String::new(), host, name, more });
            self.desktop.show(&ctx);
        }

        // An archive that needs a password to unpack (§20): asked one at a time, oldest first.
        if self.dialog.is_none()
            && let Some(ask) = self.engine.password_asks().into_iter().next()
        {
            self.dialog = Some(Dialog::Password { id: ask.id, name: ask.name, text: String::new(), wrong: ask.wrong, tries_left: ask.tries_left });
            self.desktop.show(&ctx);
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        // Hide: out of sight in the Dock (Mac), the status area (Linux) or the notification area (Windows).
        if std::mem::take(&mut self.hide) {
            self.desktop.hide(ui.ctx());
        }
        let ctx = ui.ctx().clone();
        // eframe runs `logic` before each frame; the tests' harness may not, so it runs here then.
        if !std::mem::take(&mut self.logic_done) {
            self.logic(&ctx);
        }
        if self.notice.as_ref().is_some_and(|n| n.at.elapsed() >= NOTICE_FOR) {
            self.notice = None;
        }
        let search = self.search.clone().unwrap_or_default();
        let shown = list::shown(&self.rows, self.layout.filter, self.layout.category.as_ref(), &search, self.layout.sort);
        let ids: Vec<u64> = shown.iter().map(|r| r.id).collect();
        self.selection.keep(&ids);
        let popup_before = egui::Popup::is_any_open(&ctx);
        if !popup_before {
            self.typing = self.search.is_some() && ctx.memory(|m| m.has_focus(search_id()));
        }
        if !self.edit.is_empty() && ctx.memory(|m| m.has_focus(search_id())) {
            let events = std::mem::take(&mut self.edit);
            ctx.input_mut(|i| i.events.extend(events));
        }
        let mut command: Option<Command> = self.queued.take();

        // Closing the window leaves the app running, so downloads carry on (§2); only Quit quits.
        // Where a window can't be hidden (Wayland) it closes for real and the app runs on without it (main.rs).
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            if !self.desktop.closes_for_real() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            self.desktop.closed(&ctx);
        }

        let rows = self.rows.clone();
        let selected = self.selection.rows(&shown);
        let facts = Facts {
            selected: &selected,
            rows: &rows,
            queue_running: self.engine.queue_running(),
            typing: self.typing,
            can_undo: self.undo_count > 0,
        };
        // Embedded windows (the tests) share the main window's keys: they're theirs while one is open.
        let windows_have_keys = ctx.embed_viewports() && !self.windows.is_empty();
        if self.dialog.is_none() && !windows_have_keys {
            self.keys(ui, &ids, popup_before, &mut command);
        }

        let palette = theme::of(ui);
        let frame = |fill: Color32| egui::Frame::new().fill(fill);
        egui::Panel::top("header").frame(frame(palette.bar).inner_margin(egui::Margin::symmetric(10, 7))).show(ui, |ui| {
            self.header(ui, &facts, &mut command);
        });
        egui::Panel::bottom("footer").frame(frame(palette.bar).inner_margin(egui::Margin::symmetric(12, 5))).show(ui, |ui| {
            self.footer(ui, &mut command);
        });
        if self.layout.sidebar_shown {
            let side = egui::Panel::left("sidebar")
                .resizable(true)
                .default_size(self.layout.sidebar_width)
                .size_range(list::SIDEBAR_WIDTHS)
                .frame(frame(palette.sidebar).inner_margin(egui::Margin::symmetric(8, 10)))
                .show(ui, |ui| self.sidebar(ui));
            self.layout.sidebar_width = side.response.rect.width().round();
        }
        egui::CentralPanel::default().frame(frame(palette.content)).show(ui, |ui| {
            if self.search.is_some() {
                self.find_bar(ui, shown.len());
            }
            // An empty list keeps its column titles, with what to do in the middle.
            let area = ui.available_rect_before_wrap();
            self.table(ui, &shown, &ids, &facts, &mut command);
            if shown.is_empty() {
                let mut middle = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink2(vec2(40.0, 30.0))));
                self.empty(&mut middle);
            }
        });
        self.dialogs(ui);
        self.show_windows(&ctx);

        if let Some(c) = command
            && c.enabled(&facts)
        {
            let selected: Vec<Row> = selected.into_iter().cloned().collect();
            self.run(c, &ctx, &selected, &ids);
        }
        if self.applied_on_top != Some(self.layout.keep_on_top) {
            // Remembered from the last launch, it turns on quietly (a login still pending says so when toggled).
            self.on_top_quiet = self.applied_on_top.is_none();
            self.applied_on_top = Some(self.layout.keep_on_top);
            self.desktop.keep_on_top(&ctx, self.layout.keep_on_top);
        }
        if let Some(outcome) = self.desktop.keep_on_top_outcome() {
            self.keep_on_top_went(outcome);
        }
        self.drops(ui);
        crate::work::note_own_copies(&ctx);
    }

    /// Files dragged over the window dim it and say "Drop links here" ("Drop links to add them" while Add Links is
    /// open); dropped, their links open Add Links (§5.4).
    /// egui sees only files, and on Wayland nothing: links and text from a browser come through each system's own
    /// code (`drop_target`), taken in `logic`.
    fn drops(&mut self, ui: &mut Ui) {
        let (files_over, dropped, pointer) = ui.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.clone(), i.pointer.hover_pos()));
        // egui's own file drags (X11) say where they are through the pointer; the systems' drop targets, through `drops`.
        let zoom = ui.ctx().zoom_factor();
        let at = if files_over || !dropped.is_empty() { pointer } else { crate::drops::point().map(|(x, y)| egui::pos2(x / zoom, y / zoom)) };
        if files_over || crate::drops::hovering() {
            match at.and_then(|p| self.drop_row(p)).and_then(|(id, _)| self.row_rects.iter().find(|(r, _)| *r == id).copied()) {
                Some((id, rect)) => {
                    mirror_highlight(ui, rect, self.name_right, t::DROP_AS_MIRRORS());
                    if self.mirror_row != Some(id) {
                        self.mirror_row = Some(id);
                        ui.ctx().request_repaint();
                    }
                }
                None => {
                    self.mirror_row = None;
                    drop_overlay(ui, &self.drop_words());
                }
            }
        } else if self.mirror_row.take().is_some() {
            ui.ctx().request_repaint();
        }
        let paths: Vec<PathBuf> = dropped.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect();
        if !paths.is_empty() {
            self.drop_at(crate::drops::Handed::Files(paths), at);
        }
    }

    /// The unfinished download whose row is at `at`: its id and name.
    fn drop_row(&self, at: egui::Pos2) -> Option<(u64, String)> {
        let (id, _) = self.row_rects.iter().find(|(_, rect)| rect.contains(at))?;
        let r = self.rows.iter().find(|r| r.id == *id)?;
        (!matches!(r.status, Status::Finished | Status::Finishing)).then(|| (r.id, r.name.clone()))
    }

    /// A drop at `at` on this window (`None` elsewhere): on an unfinished download its links become that download's
    /// mirrors; anywhere else they open Add Links (§5.4, §7.1).
    pub fn drop_at(&mut self, what: crate::drops::Handed, at: Option<egui::Pos2>) {
        use crate::drops::Handed;
        let Some((id, name)) = at.and_then(|p| self.drop_row(p)) else {
            return match what {
                Handed::Files(paths) => self.drop_files(&paths),
                Handed::Text(text) => self.drop_text(&text),
            };
        };
        let text = match what {
            Handed::Files(paths) => paths.iter().filter_map(|p| hd_core::links::text_of_file(p)).collect::<Vec<_>>().join("\n"),
            Handed::Text(text) => text,
        };
        let links = hd_core::links::find(&text);
        if links.is_empty() {
            self.dialog = Some(Dialog::Tell { heading: t::MIRRORS_NONE().into(), body: t::MIRRORS_NONE_BODY().into() });
        } else {
            let one = fill(&crate::text::text("model.addedAsMirror"), &[("name", &name)]);
            self.mirrors_added(id, &name, &links, &one);
        }
    }

    /// Adds `links` as mirrors of download `id` and says so in the footer; `one` when a single one was added.
    fn mirrors_added(&mut self, id: u64, name: &str, links: &[String], one: &str) {
        let added = self.engine.add_mirrors(id, links);
        let n = added.to_string();
        let text = match (added, links.len()) {
            (0, 1) => fill(t::MIRRORS_ALREADY_ONE(), &[("name", name)]),
            (0, _) => fill(t::MIRRORS_ALREADY(), &[("name", name)]),
            (1, _) => one.to_string(),
            _ => fill(t::MIRRORS_ADDED(), &[("n", &n), ("name", name)]),
        };
        self.notice = Some(Notice { text, at: Instant::now(), undo: false });
    }

    /// What the drop overlay says: with Add Links open, what is dropped joins its list (§5.3).
    pub(crate) fn drop_words(&self) -> String {
        if self.windows.iter().any(|w| matches!(w.kind, Kind::AddLinks(_))) { crate::text::text("desktop.add.dropLinks") } else { t::DROP_LINKS_HERE().into() }
    }

    /// The links in dropped files: text, web pages, Markdown (§5.7), or a message when there are none.
    pub fn drop_files(&mut self, paths: &[PathBuf]) {
        let text: String = paths.iter().filter_map(|p| hd_core::links::text_of_file(p)).collect::<Vec<_>>().join("\n");
        let links = hd_core::links::find(&text);
        if links.is_empty() {
            self.dialog = Some(Dialog::Tell { heading: crate::text::text("desktop.add.dropNoLinks"), body: crate::text::text("desktop.add.noLinksIn.body") });
        } else {
            self.add_links(links);
        }
    }

    /// Links or text dropped from a browser: their links open Add Links, or a message says there are none.
    pub fn drop_text(&mut self, text: &str) {
        let links = hd_core::links::find(text);
        if links.is_empty() {
            self.dialog = Some(Dialog::Tell { heading: crate::text::text("desktop.add.dropNoLinks"), body: crate::text::text("desktop.add.dropTextNoLinks.body") });
        } else {
            self.add_links(links);
        }
    }

    /// The window's keys (layout.md's menu table). The search field keeps its own: Delete, F2, ⌘A, ⌘Z, ⌘X, ⌘C, ⌘V.
    fn keys(&mut self, ui: &mut Ui, ids: &[u64], popup_open: bool, command: &mut Option<Command>) {
        let system = self.system;
        let typing = self.typing;
        let search_open = self.search.is_some();
        let mut step: Option<(bool, bool)> = None;
        let mut close_search = false;
        let mut pasted_text = None;
        ui.input_mut(|i| {
            for c in Command::with_keys(system) {
                if typing && matches!(c, Command::DeleteSelected | Command::Rename | Command::Redo) {
                    continue;
                }
                if let Some(key) = c.key(system)
                    && i.consume_shortcut(&key)
                {
                    *command = Some(c);
                }
            }
            if typing {
                return;
            }
            for c in [Command::Undo, Command::SelectAll] {
                if let Some(key) = c.key(system)
                    && i.consume_shortcut(&key)
                {
                    *command = Some(c);
                }
            }
            // ⌘V arrives as the clipboard's text: with no field to take it, its links are added (§5.2).
            let pasted = i.events.iter().position(|e| matches!(e, egui::Event::Paste(_)));
            if let Some(at) = pasted {
                if let egui::Event::Paste(text) = i.events.remove(at) {
                    pasted_text = Some(text);
                }
                *command = Some(Command::Paste);
            }
            if popup_open {
                return;
            }
            for (key, down) in [(Key::ArrowDown, true), (Key::ArrowUp, false)] {
                if i.consume_key(Modifiers::SHIFT, key) {
                    step = Some((down, true));
                } else if i.consume_key(Modifiers::NONE, key) {
                    step = Some((down, false));
                }
            }
        });
        // Esc in an open menu is the menu's: it only closes that.
        if search_open && !popup_open && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            close_search = true;
        }
        if let Some((down, shift)) = step {
            self.selection.step(ids, down, shift);
        }
        if close_search {
            self.search = None;
        }
        if pasted_text.is_some() {
            self.pasted = pasted_text;
        }
    }

    fn header(&self, ui: &mut Ui, f: &Facts, command: &mut Option<Command>) {
        let s = self.system;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            tool(ui, Icon::NewDownload, t::NEW_DOWNLOAD(), Command::NewDownload, f, s, false, command);
            divider(ui);
            tool(ui, Icon::Resume, t::RESUME(), Command::Resume, f, s, false, command);
            tool(ui, Icon::Pause, t::PAUSE(), Command::Pause, f, s, false, command);
            divider(ui);
            tool(ui, Icon::StartQueue, t::START_QUEUE(), Command::StartQueue, f, s, false, command);
            tool(ui, Icon::StopQueue, t::STOP_QUEUE(), Command::StopQueue, f, s, false, command);
            divider(ui);
            tool(ui, Icon::StopAll, t::STOP_ALL(), Command::StopAll, f, s, false, command);
            divider(ui);
            tool(ui, Icon::Delete, t::DELETE(), Command::DeleteSelected, f, s, false, command);
            divider(ui);
            tool(ui, Icon::Settings, t::SETTINGS(), Command::Settings, f, s, false, command);
            ui.with_layout(EguiLayout::right_to_left(Align::Center), |ui| {
                self.main_menu(ui, f, command);
                let on = self.layout.keep_on_top;
                let pin = icon_button(ui, if on { Icon::PinOn } else { Icon::Pin }, true, on);
                pin.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, t::KEEP_ON_TOP()));
                let hover = if on { t::KEEP_ON_TOP_ON_HOVER() } else { t::KEEP_ON_TOP_HOVER() };
                let key = Command::KeepOnTop.key_text(s);
                if pin.on_hover_text(fill(t::WITH_KEY(), &[("hover", hover), ("key", &key)])).clicked() {
                    *command = Some(Command::KeepOnTop);
                }
                tool(ui, Icon::Search, t::SEARCH(), Command::ToggleSearch, f, s, self.search.is_some(), command);
            });
        });
    }

    fn main_menu(&self, ui: &mut Ui, f: &Facts, command: &mut Option<Command>) {
        let s = self.system;
        let atom = Atom::paint(vec2(18.0, 18.0), |ui, a| icons::paint(ui.painter(), a.rect, 17.0, Icon::Menu, a.fallback_text_color));
        // Pressed while its menu is open, as a Mac toolbar button that shows a menu.
        let open = self.menu_open.get();
        let button = Button::new(atom).min_size(vec2(34.0, 28.0)).selected(open);
        let pressed = theme::of(ui).capsule_on;
        let (menu, inner) = ui.scope(|ui| {
            ui.visuals_mut().selection.bg_fill = pressed;
            ui.visuals_mut().selection.stroke = ui.visuals().widgets.inactive.fg_stroke;
            egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
            let _wrap = WrapHovers::on();
            menu_style(ui);
            ui.set_min_width(240.0);
            let item = |ui: &mut Ui, c: Command, command: &mut Option<Command>| menu_item(ui, c, f, s, None, command);
            submenu(ui, t::FILE(), |ui| {
                for c in [Command::NewDownload, Command::ImportLinks, Command::AddFromClipboard, Command::Batch, Command::ExportLinks] {
                    item(ui, c, command);
                }
                ui.separator();
                item(ui, Command::CloseWindow, command);
            });
            submenu(ui, t::EDIT(), |ui| {
                let undo = if self.typing { None } else { self.undo_hover() };
                menu_item_hover(ui, Command::Undo, f, s, None, undo, command);
                item(ui, Command::Redo, command);
                ui.separator();
                for c in [Command::Cut, Command::Copy, Command::Paste, Command::SelectAll] {
                    item(ui, c, command);
                }
                ui.separator();
                item(ui, Command::Find, command);
            });
            submenu(ui, t::TASKS(), |ui| {
                item(ui, Command::Resume, command);
                item(ui, Command::Pause, command);
                ui.separator();
                item(ui, Command::StartQueue, command);
                item(ui, Command::StopQueue, command);
                ui.separator();
                item(ui, Command::StopAll, command);
                ui.separator();
                item(ui, Command::AddMirror, command);
                item(ui, Command::Properties, command);
                ui.separator();
                item(ui, Command::Rename, command);
                item(ui, Command::MoveTo, command);
                item(ui, Command::Note, command);
                ui.separator();
                submenu(ui, t::DELETE(), |ui| {
                    for c in [Command::DeleteSelected, Command::DeleteFinished, Command::DeleteUnfinished, Command::DeleteMissing, Command::DeleteAll] {
                        item(ui, c, command);
                    }
                })
                .on_hover_text(t::DELETE_MENU_HOVER());
            });
            submenu(ui, t::VIEW(), |ui| {
                let sidebar = if self.layout.sidebar_shown { t::HIDE_SIDEBAR() } else { t::SHOW_SIDEBAR() };
                menu_item(ui, Command::ToggleSidebar, f, s, Some((sidebar, None)), command);
                menu_item(ui, Command::KeepOnTop, f, s, Some((t::KEEP_ON_TOP(), Some(self.layout.keep_on_top))), command);
                submenu(ui, t::COLUMNS(), |ui| self.column_items(ui, f, command)).on_hover_text(t::COLUMNS_HOVER());
                item(ui, Command::DownloadWindow, command);
            });
            submenu(ui, t::WINDOW(), |ui| {
                item(ui, Command::Minimize, command);
                item(ui, Command::Zoom, command);
                ui.separator();
                item(ui, Command::BringAllToFront, command);
            });
            submenu(ui, t::HELP(), |ui| {
                item(ui, Command::Help, command);
                ui.separator();
                item(ui, Command::CheckForUpdates, command);
            });
            ui.separator();
            item(ui, Command::Settings, command);
            item(ui, Command::About, command);
            ui.separator();
            if s.hide().is_some() {
                item(ui, Command::Hide, command);
            }
            item(ui, Command::Quit, command);
        })
        })
        .inner;
        if open != inner.is_some() {
            self.menu_open.set(inner.is_some());
            ui.ctx().request_repaint();
        }
        menu.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t::MAIN_MENU()));
        menu.on_hover_text(t::MAIN_MENU_HOVER());
    }

    /// View ▸ Columns and the column titles' right-click: every column but Name, ticked when shown.
    fn column_items(&self, ui: &mut Ui, f: &Facts, command: &mut Option<Command>) {
        for c in Column::ALL.into_iter().skip(1) {
            menu_item(ui, Command::ToggleColumn(c), f, self.system, Some((c.title(), Some(self.layout.is_shown(c)))), command);
        }
    }

    fn undo_hover(&self) -> Option<String> {
        match self.undo_count {
            0 => None,
            1 => Some(t::UNDO_REMOVED_ONE().to_string()),
            n => Some(fill(t::UNDO_REMOVED_MANY(), &[("n", &n.to_string())])),
        }
    }

    /// The categories as Settings has them (§21), for the sidebar's groups.
    fn categories(&self) -> Categories {
        self.manager.as_ref().map(|m| m.settings().categories).unwrap_or_default()
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let categories = self.categories();
        let groups = categories.ids();
        let save_to = self.manager.as_ref().map(crate::save_folder).unwrap_or_else(crate::downloads_folder);
        // A category chosen and then removed in Settings leaves the filter's whole list showing.
        if self.layout.category.as_ref().is_some_and(|c| !groups.contains(c)) {
            self.layout.category = None;
        }
        let counts = list::counts(&self.rows, &groups);
        let palette = theme::of(ui);
        let mut menu: Option<CategoryMenu> = None;
        ui.spacing_mut().item_spacing.y = 2.0;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (i, filter) in Filter::ALL.into_iter().enumerate() {
                let open = self.layout.open_groups[i];
                let on = self.layout.filter == filter && self.layout.category.is_none();
                let (row, chevron) = sidebar_row(ui, Icon::of_filter(filter), filter_name(filter), counts[i].0, on, 0.0, Some(open), palette);
                let label = fill(t::COUNT_LABEL(), &[("title", filter_name(filter)), ("count", &counts[i].0.to_string())]);
                row.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
                if row.on_hover_text(filter_hover(filter)).clicked() {
                    self.layout.filter = filter;
                    self.layout.category = None;
                }
                if let Some(chevron) = chevron {
                    let groups = fill(t::GROUPS_HOVER(), &[("filter", filter_name(filter))]);
                    chevron.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &groups));
                    if chevron.on_hover_text(&groups).clicked() {
                        self.layout.open_groups[i] = !open;
                    }
                }
                if !open {
                    continue;
                }
                for (k, group) in groups.iter().enumerate() {
                    let on = self.layout.filter == filter && self.layout.category.as_ref() == Some(group);
                    let n = counts[i].1[k];
                    let name = group.name();
                    let (row, _) = sidebar_row(ui, category_icon(group), &name, n, on, 22.0, None, palette);
                    let label = fill(t::COUNT_LABEL(), &[("title", &format!("{} {name}", filter_name(filter))), ("count", &n.to_string())]);
                    row.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
                    let row = row.on_hover_text(category_hover(&categories, group, &save_to));
                    if row.clicked() {
                        self.layout.filter = filter;
                        self.layout.category = Some(group.clone());
                    }
                    // The row whose menu is open, outlined in the accent.
                    if row.context_menu_opened() {
                        ui.painter().rect_stroke(row.rect, 6.0, Stroke::new(1.5, theme::accent(ui.visuals().dark_mode)), egui::StrokeKind::Inside);
                    }
                    row.context_menu(|ui| {
                        menu_style(ui);
                        if let Some(chosen) = category_menu(ui, &categories, group, self.system, &save_to) {
                            menu = Some(chosen);
                            ui.close();
                        }
                    });
                }
            }
        });
        match menu {
            Some(CategoryMenu::Show(folder)) => {
                let _ = std::fs::create_dir_all(&folder);
                let _ = open::that_detached(folder);
            }
            Some(CategoryMenu::Edit(id)) => self.open_categories(Some(id)),
            Some(CategoryMenu::New) => self.open_categories(None),
            None => {}
        }
    }

    /// Settings ▸ Categories, with this category chosen, or with a new one named in place (P13).
    fn open_categories(&mut self, id: Option<Category>) {
        self.open_window(Window::Settings);
        if let Some(open) = self.windows.iter_mut().find(|o| matches!(o.kind, Kind::Settings(_)))
            && let Kind::Settings(w) = &mut open.kind
        {
            match id {
                Some(id) => w.choose_category(&id),
                None => w.new_category(),
            }
            open.focus = true;
        }
    }

    fn find_bar(&mut self, ui: &mut Ui, shown: usize) {
        let palette = theme::of(ui);
        let total = self.rows.len();
        let mut done = false;
        egui::Frame::new().fill(palette.bar).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let (glyph, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                icons::paint(ui.painter(), glyph, 15.0, Icon::Search, palette.secondary);
                let text = self.search.get_or_insert_with(String::new);
                let field = egui::TextEdit::singleline(text).id(search_id()).hint_text(t::FIND_FIELD()).desired_width(320.0);
                let field = crate::widgets::field(ui, field, t::FIND_FIELD());
                let field = field.on_hover_text(t::FIND_FIELD_HOVER());
                if std::mem::take(&mut self.focus_search) {
                    field.request_focus();
                }
                ui.label(RichText::new(fill(t::SHOWN(), &[("shown", &shown.to_string()), ("total", &total.to_string())])).color(palette.secondary));
                ui.with_layout(EguiLayout::right_to_left(Align::Center), |ui| {
                    if ui.button(t::DONE()).on_hover_text(t::DONE_HOVER()).clicked() {
                        done = true;
                    }
                });
            });
        });
        if done {
            self.search = None;
        }
    }

    fn empty(&self, ui: &mut Ui) {
        let palette = theme::of(ui);
        let (title, hint) = if self.rows.is_empty() {
            let key = Command::Paste.key_text(self.system);
            (t::NO_DOWNLOADS(), fill(t::NO_DOWNLOADS_HINT(), &[("key", &key)]))
        } else {
            (t::NO_MATCH(), t::NO_MATCH_HINT().to_string())
        };
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 60.0).max(20.0));
            let (glyph, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
            icons::paint(ui.painter(), glyph, 36.0, Icon::Down, palette.secondary);
            ui.add_space(6.0);
            ui.label(theme::bold(RichText::new(title).size(19.0).color(palette.secondary)));
            ui.add_space(4.0);
            // Wrapped in lines no wider than about 480 points, centred.
            let top = ui.cursor().top();
            let rect = egui::Rect::from_center_size(egui::pos2(ui.max_rect().center().x, top + 24.0), vec2(480.0_f32.min(ui.available_width()), 48.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(EguiLayout::top_down(Align::Center)), |ui| {
                ui.add(egui::Label::new(RichText::new(hint).color(palette.secondary)).wrap().halign(Align::Center));
            });
        });
    }

    fn table(&mut self, ui: &mut Ui, shown: &[Row], ids: &[u64], f: &Facts, command: &mut Option<Command>) {
        let palette = theme::of(ui);
        // First widths fit each column's title and its usual text in this system's font, and no wider; Name takes
        // the rest. If that leaves Name less than its least, the grey columns give up room down to their titles
        // first (Date Added, then Note…), and only then do all of them, in proportion.
        if !std::mem::replace(&mut self.columns_fitted, true) {
            let font = egui::TextStyle::Body.resolve(ui.style());
            let measure = |text: &str| ui.fonts_mut(|f| f.layout_no_wrap(text.into(), font.clone(), Color32::WHITE).size().x);
            let title_of = |c: Column, sort: Column| (measure(c.title()) + COLUMN_PAD + if sort == c { SORT_MARK_ROOM } else { 0.0 }).ceil();
            let sort = self.layout.sort.column;
            for c in Column::ALL.into_iter().filter(|c| !column_samples(*c).is_empty()) {
                let text = column_samples(c).iter().map(|s| measure(s) + COLUMN_PAD).fold(0.0, f32::max);
                self.layout.set_width(c, title_of(c, sort).max(text.ceil()));
            }
            let shown = self.layout.columns();
            let spacing = ui.spacing().item_spacing.x * shown.len() as f32;
            let room = ui.available_width() - spacing - NAME_AT_LEAST;
            let others = |l: &Layout| shown.iter().filter(|c| **c != Column::Name).map(|c| l.width(*c)).sum::<f32>();
            for c in GIVE_FIRST.into_iter().filter(|c| shown.contains(c)) {
                let over = others(&self.layout) - room;
                if over <= 0.0 {
                    break;
                }
                let least = title_of(c, sort);
                let w = self.layout.width(c);
                self.layout.set_width(c, (w - over).max(least.min(w)));
            }
            let fits = room / others(&self.layout).max(1.0);
            if fits < 1.0 {
                for c in Column::ALL.into_iter().filter(|c| *c != Column::Name) {
                    self.layout.set_width(c, (self.layout.width(c) * fits).floor());
                }
            }
        }
        let columns = self.layout.columns();
        let (now, home, system) = ((self.clock)(), self.home.clone(), self.system);
        let label_color = ui.visuals().text_color();
        // The system's accent, before the list's own selection tint is set below.
        let accent = ui.visuals().selection.bg_fill;
        let modifiers = ui.input(|i| i.modifiers);
        let mut clicked: Option<(u64, bool)> = None;
        let mut right_clicked: Option<u64> = None;
        let mut sort = self.layout.sort;
        let mut widths: Vec<f32> = Vec::new();
        // Each title's place, for dragging a column to another (as AppKit's titles drag).
        let mut titles: Vec<(Column, egui::Rect)> = Vec::new();
        let mut dragging = self.column_drag;
        let mut moved: Option<(Column, Option<Column>)> = None;
        let mut row_rects: Vec<(u64, egui::Rect)> = Vec::new();
        let mut name_right = None;
        let scroll_to = self.scroll_to.take();
        let selection = &self.selection;
        let layout = &self.layout;
        let window = &*self;
        ui.scope(|ui| {
            // The selection is a tint under the row's own words, as in Finder; a hovered row, a lighter one.
            let v = ui.visuals_mut();
            v.selection.bg_fill = theme::selected_row(v);
            v.selection.stroke = Stroke::new(1.0, label_color);
            v.widgets.hovered.bg_fill = v.faint_bg_color;
            // No lines down the list: each title gets a short one of its own (as the mockup draws them).
            let separator = v.widgets.noninteractive.bg_stroke;
            v.widgets.noninteractive.bg_stroke = Stroke::NONE;
            ui.style_mut().interaction.selectable_labels = false;
            let shown_key: String = columns.iter().map(|c| c.key()).collect::<Vec<_>>().join(",");
            let mut header_band = egui::Rect::NOTHING;
            let (table_left, spacing) = (ui.cursor().left(), ui.spacing().item_spacing.x);
            let mut table = TableBuilder::new(ui)
                .id_salt(("download list", shown_key))
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(EguiLayout::left_to_right(Align::Center))
                .auto_shrink(false);
            if let Some(at) = scroll_to.and_then(|id| shown.iter().position(|r| r.id == id)) {
                table = table.scroll_to_row(at, Some(Align::Center));
            }
            // Name takes what the others leave, so the shown columns fit the window (an old Linux bug).
            for c in &columns {
                table = table.column(if *c == Column::Name {
                    TableColumn::remainder().at_least(120.0).clip(true).resizable(false)
                } else {
                    TableColumn::initial(layout.width(*c)).at_least(40.0).clip(true)
                });
            }
            table
                .header(26.0, |mut header| {
                    for c in &columns {
                        let mut title_area = None;
                        header.col(|ui| {
                            // The column's own place: the cell's response can reach past it, over the next title.
                            title_area = Some(ui.interact(ui.max_rect(), ui.scope_id().with(("title", c.key())), Sense::click_and_drag()));
                            ui.add_space(4.0);
                            ui.label(RichText::new(c.title()).color(palette.secondary));
                            if sort.column == *c {
                                crate::widgets::sort_mark(ui, sort.ascending, palette.secondary);
                            }
                        });
                        let Some(cell) = title_area else { continue };
                        header_band = header_band.union(cell.rect);
                        titles.push((*c, cell.rect));
                        if cell.drag_started() {
                            dragging = Some(*c);
                        }
                        let cell = cell.on_hover_text(fill(t::SORT_HOVER(), &[("column", c.title())]));
                        cell.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, c.title()));
                        if cell.clicked() {
                            sort = sort.clicked(*c);
                        }
                        cell.context_menu(|ui| window.column_items(ui, f, command));
                    }
                })
                .body(|body| {
                    widths = body.widths().to_vec();
                    body.rows(ROW_HEIGHT, shown.len(), |mut row| {
                        let r = &shown[row.index()];
                        row.set_selected(selection.contains(r.id));
                        let name_at = columns.iter().position(|c| *c == Column::Name);
                        // Asked once a row: a torrent's name, Connections and Status hover differ (§19).
                        let torrent = window.engine.torrent(r.id);
                        for (i, c) in columns.iter().enumerate() {
                            row.col(|ui| {
                                if window.mirror_row == Some(r.id) && name_at.is_some_and(|n| i > n) {
                                    return;
                                }
                                if *c == Column::Name {
                                    let many_files = torrent.as_ref().is_some_and(|t| t.files.len() > 1);
                                    name_cell(ui, r, many_files, self.segments.get(&r.id).map_or(&[][..], |s| s), self.engine.unpack_percent(r.id), palette);
                                    return;
                                }
                                let text = match (*c, &torrent) {
                                    (Column::Connections, Some(_)) => list::torrent_peers(r),
                                    _ => list::cell_text(*c, r, now, home.as_deref()),
                                };
                                let mut rich = RichText::new(&text);
                                if *c == Column::Status && list::status_in_red(r) {
                                    rich = rich.color(theme::row_danger(ui.visuals().dark_mode, selection.contains(r.id)));
                                }
                                if matches!(c, Column::Note | Column::Added | Column::Finished | Column::Location) && !selection.contains(r.id) {
                                    rich = rich.color(palette.secondary);
                                }
                                let peers = *c == Column::Connections && torrent.is_some() && text != r.connections_text;
                                let whole = matches!(c, Column::Status | Column::Location | Column::Note) && !text.is_empty();
                                // A cell with a hover of its own holds the whole text there: egui's own hover for a cut
                                // line would show it a second time under it.
                                let label = ui.add(egui::Label::new(rich).truncate().show_tooltip_when_elided(!(peers || whole)));
                                // A torrent's peers in full: "14 peers (3 sending)".
                                if peers {
                                    label.on_hover_text(&r.connections_text);
                                } else if whole {
                                    // A failed download waiting for its round: its reason and when the round starts (read
                                    // only while the hover text shows).
                                    let failed = *c == Column::Status && matches!(r.status, Status::Failed(_));
                                    label.on_hover_ui(|ui| {
                                        let retry = if failed { window.engine.retry_hover(r.id) } else { None };
                                        // A torrent's status then its transfer line (P18).
                                        let line = torrent.as_ref().filter(|t| *c == Column::Status && !t.line.is_empty());
                                        match (retry, line) {
                                            (Some(retry), _) => ui.label(retry),
                                            (None, Some(t)) => ui.label(fill(t::TORRENT_STATUS_HOVER(), &[("status", &text), ("line", &t.line)])),
                                            // An unpacked archive: where its folder is shown (P20).
                                            (None, None) if *c == Column::Status && r.unpacked.is_some() => {
                                                ui.label(fill(t::UNPACKED_STATUS_HOVER(), &[("status", &text), ("show", window.system.show_in_folder())]))
                                            }
                                            (None, None) => ui.label(&text),
                                        };
                                    });
                                }
                            });
                        }
                        let response = row.response();
                        row_rects.push((r.id, response.rect));
                        if response.clicked() {
                            clicked = Some((r.id, false));
                        }
                        if response.double_clicked() {
                            clicked = Some((r.id, true));
                        }
                        if response.secondary_clicked() {
                            right_clicked = Some(r.id);
                        }
                        response.context_menu(|ui| context_menu(ui, f, system, window.engine.as_ref(), command));
                    });
                });
            // Rows as the list shows them: inside its columns and below its titles.
            // A row cut off at the bottom ends where the list does, not over the footer.
            let list_bottom = ui.clip_rect().bottom();
            for (_, r) in &mut row_rects {
                r.max.x = r.max.x.min(header_band.right());
                r.min.y = r.min.y.max(header_band.bottom());
                r.max.y = r.max.y.min(list_bottom);
            }
            row_rects.retain(|(_, r)| r.height() > 0.0);
            name_right = titles.iter().find(|(c, _)| *c == Column::Name).map(|(_, r)| r.right());
            // A dragged title: an accent line where it would go, and the move when it's let go.
            if let Some(moving) = dragging {
                let pointer = ui.ctx().pointer_interact_pos();
                let target = pointer.map(|p| drop_place(&titles, p.x));
                if let (Some((x, _)), Some(p)) = (target, pointer) {
                    ui.painter().line_segment([egui::pos2(x, header_band.top() + 2.0), egui::pos2(x, header_band.bottom() - 2.0)], Stroke::new(2.0, accent));
                    // The title itself follows the pointer, lifted on a tinted chip.
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    let galley = ui.painter().layout_no_wrap(moving.title().into(), font, label_color);
                    // Beside the pointer, so the line where it will go stays in sight.
                    let size = galley.size() + vec2(16.0, 6.0);
                    let chip = egui::Rect::from_min_size(egui::pos2(p.x + 8.0, header_band.center().y - size.y / 2.0), size);
                    let layer = ui.painter().clone().with_layer_id(egui::LayerId::new(egui::Order::Tooltip, ui.scope_id().with("column drag")));
                    layer.rect(chip, 6.0, palette.capsule_on.gamma_multiply(0.92), Stroke::new(1.0, accent), egui::StrokeKind::Inside);
                    layer.galley(chip.center() - galley.size() / 2.0, galley, label_color);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if !ui.input(|i| i.pointer.any_down()) {
                    if let Some((_, before)) = target {
                        moved = Some((moving, before));
                    }
                    dragging = None;
                }
            }
            // A short line after each title but the last, where the columns meet.
            let mut x = table_left - spacing / 2.0;
            for w in widths.iter().take(widths.len().saturating_sub(1)) {
                x += w + spacing;
                let (top, bottom) = (header_band.top() + 6.0, header_band.bottom() - 6.0);
                ui.painter().line_segment([egui::pos2(x, top), egui::pos2(x, bottom)], separator);
            }
        });
        self.column_drag = dragging;
        self.row_rects = row_rects;
        self.name_right = name_right;
        if let Some((c, before)) = moved {
            self.layout.move_column(c, before);
        }
        // Each column keeps the width it was given; Name fills what's left.
        for (c, w) in columns.iter().zip(&widths).filter(|(c, _)| **c != Column::Name) {
            self.layout.set_width(*c, w.round());
        }
        self.layout.sort = sort;
        if let Some(id) = right_clicked
            && !self.selection.contains(id)
        {
            self.selection.only(id);
        }
        if let Some((id, double)) = clicked {
            if double {
                self.selection.only(id);
                match shown.iter().find(|r| r.id == id) {
                    // Double-click opens a finished file; anything else gets its Download window (§2.2).
                    Some(r) if r.status == Status::Finished && on_disk(r) => open_path(r.path.as_ref().unwrap()),
                    _ => self.open_download(id, windows::download::Tab::Info),
                }
            } else {
                self.selection.click(id, ids, modifiers.shift, modifiers.command);
            }
        }
    }

    fn footer(&mut self, ui: &mut Ui, command: &mut Option<Command>) {
        let text = self.footer_text();
        let palette = theme::of(ui);
        ui.horizontal(|ui| {
            // The notice follows the line after the footer's own " · ", not the space between controls.
            ui.spacing_mut().item_spacing.x = 0.0;
            let line = ui.add(egui::Label::new(RichText::new(&text).color(palette.secondary)).truncate());
            line.on_hover_text(&text);
            if let Some(notice) = &self.notice {
                ui.label(RichText::new(format!("{}{}", t::SEPARATOR(), notice.text)).color(palette.secondary));
                ui.add_space(8.0);
                if notice.undo
                    && self.undo_count > 0
                    && footer_button(ui, t::UNDO_BUTTON())
                        .on_hover_text(fill(t::WITH_KEY(), &[("hover", &self.undo_hover().unwrap_or_default()), ("key", &Command::Undo.key_text(self.system))]))
                        .clicked()
                {
                    *command = Some(Command::Undo);
                }
            }
            // Waiting for a round of retries (§11.2): start it now, or end the rounds.
            if let Some(round) = self.engine.retry_round() {
                ui.add_space(16.0);
                let now_hover = fill(t::RETRY_NOW_HOVER(), &[("n", &round.number.to_string()), ("of", &round.times.to_string())]);
                if footer_button(ui, t::RETRY_NOW()).on_hover_text(now_hover).clicked() {
                    self.engine.retry_now();
                    self.refreshed = None;
                }
                ui.add_space(12.0);
                let stop_hover = match round.to_retry {
                    1 => t::STOP_RETRYING_HOVER_ONE().to_string(),
                    n => fill(t::STOP_RETRYING_HOVER(), &[("n", &n.to_string())]),
                };
                if footer_button(ui, t::STOP_RETRYING()).on_hover_text(stop_hover).clicked() {
                    self.engine.stop_retrying();
                    self.refreshed = None;
                }
            }
            // Later in Software Update leaves the newer version here until the app quits (§18).
            if let Some(version) = self.updater.as_ref().and_then(|u| u.offered()).map(str::to_string) {
                ui.add_space(24.0);
                ui.label(fill(t::UPDATE_AVAILABLE(), &[("version", &version)]));
                ui.add_space(8.0);
                if footer_button(ui, t::UPDATE_BUTTON()).on_hover_text(fill(t::UPDATE_BUTTON_HOVER(), &[("version", &version)])).clicked()
                    && let Some(updater) = self.updater.as_mut()
                {
                    updater.reopen();
                }
            }
        });
    }

    fn dialogs(&mut self, ui: &mut Ui) {
        use crate::widgets::{Style, alert};
        let Some(mut dialog) = self.dialog.clone() else { return };
        let trash = self.system.trash();
        let cancel = (t::CANCEL(), t::CANCEL_HOVER(), Style::Plain);
        let ctx = ui.ctx().clone();
        // The answer: the button pressed; Cancel (or Esc) is button 0 where there is one.
        let answer = match &mut dialog {
            Dialog::Delete { ids, heading, files_gone } => {
                let body = if *files_gone {
                    t::DELETE_GONE_BODY().to_string()
                } else if ids.len() == 1 {
                    fill(t::DELETE_BODY_ONE(), &[("trash", trash)])
                } else {
                    fill(t::DELETE_BODY_MANY(), &[("trash", trash)])
                };
                // The hover texts speak of one file or of several, as the explanation does.
                let one = ids.len() == 1;
                let pick = |single: &'static str, many: &'static str| if one { single } else { many };
                let (too, too_hover, erase_hover) = (
                    fill(t::MOVE_TO_TRASH_TOO(), &[("trash", trash)]),
                    fill(pick(t::MOVE_TO_TRASH_TOO_HOVER_ONE(), t::MOVE_TO_TRASH_TOO_HOVER()), &[("trash", trash)]),
                    fill(pick(t::DELETE_FOR_GOOD_HOVER_ONE(), t::DELETE_FOR_GOOD_HOVER()), &[("trash", trash)]),
                );
                let remove_hover = pick(t::REMOVE_FROM_LIST_HOVER_ONE(), t::REMOVE_FROM_LIST_HOVER());
                let mut buttons = vec![cancel, (t::REMOVE_FROM_LIST(), remove_hover, Style::Default)];
                if !*files_gone {
                    buttons.push((too.as_str(), too_hover.as_str(), Style::Plain));
                    buttons.push((t::DELETE_FOR_GOOD(), erase_hover.as_str(), Style::Danger));
                }
                alert(&ctx, heading, &body, &buttons, 1, Some(0), |_| {})
            }
            Dialog::Restart { heading, .. } => {
                alert(&ctx, heading, t::RESTART_BODY(), &[cancel, (t::RESTART_BUTTON(), t::RESTART_HOVER(), Style::Danger)], 0, Some(0), |_| {})
            }
            Dialog::PauseLost { heading, .. } => {
                alert(&ctx, heading, t::PAUSE_LOST_BODY(), &[cancel, (t::PAUSE_BUTTON(), t::PAUSE_HOVER(), Style::Plain)], 0, Some(0), |_| {})
            }
            Dialog::Quit => alert(&ctx, t::QUIT_ASK(), t::QUIT_BODY(), &[cancel, (t::PAUSE_AND_QUIT(), t::QUIT_HOVER(), Style::Plain)], 0, Some(0), |_| {}),
            // As on the Mac, Esc gives no answer: one of the three must be chosen.
            Dialog::NameInUse { heading, body, more, rest } => {
                let replace_hover = text_with("desktop.add.replace.hover", &[("trash", trash)]);
                let (skip, skip_hover) = (crate::text::text("desktop.add.skip"), crate::text::text("desktop.add.skip.hover"));
                let (replace, keep, keep_hover) =
                    (crate::text::text("desktop.add.replace"), crate::text::text("desktop.add.keepBoth"), crate::text::text("desktop.add.keepBoth.hover"));
                let buttons = [(skip.as_str(), skip_hover.as_str(), Style::Plain), (replace.as_str(), replace_hover.as_str(), Style::Danger), (keep.as_str(), keep_hover.as_str(), Style::Default)];
                let more = *more;
                alert(&ctx, heading, body, &buttons, 2, None, |ui| {
                    if more {
                        ui.add(crate::widgets::Tick::new(rest, text("desktop.add.sameForRest")));
                    }
                })
            }
            Dialog::NotBuilt(w) => alert(&ctx, w.title(), t::NOT_BUILT(), &[(t::OK(), "", Style::Default)], 0, Some(0), |_| {}),
            Dialog::Note { name, text, .. } => {
                let heading = fill(t::NOTE_HEADING(), &[("name", name)]);
                alert(&ctx, &heading, t::NOTE_BODY(), &[cancel, (t::SAVE(), "", Style::Default)], 1, Some(0), |ui| {
                    let edit = egui::TextEdit::singleline(text).hint_text(t::NOTE_HINT()).desired_width(f32::INFINITY);
                    let r = crate::widgets::field(ui, edit, t::NOTE_FIELD()).on_hover_text(t::NOTE_FIELD_HOVER());
                    if !r.has_focus() && !r.lost_focus() {
                        r.request_focus();
                    }
                })
            }
            Dialog::Rename { name, text, fresh, .. } => {
                let heading = fill(t::RENAME_HEADING(), &[("name", name)]);
                let first = std::mem::take(fresh);
                alert(&ctx, &heading, t::RENAME_BODY(), &[cancel, (t::RENAME_BUTTON(), "", Style::Default)], 1, Some(0), |ui| {
                    let edit = egui::TextEdit::singleline(text).desired_width(f32::INFINITY);
                    let r = crate::widgets::field(ui, edit, t::RENAME_FIELD()).on_hover_text(t::RENAME_FIELD_HOVER());
                    if first {
                        // The name before its extension selected, as in Finder.
                        let stem = std::path::Path::new(text.as_str()).file_stem().map(|s| s.to_string_lossy().chars().count()).unwrap_or(0);
                        if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), r.id) {
                            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(stem))));
                            state.store(ui.ctx(), r.id);
                        }
                        r.request_focus();
                    }
                })
            }
            Dialog::AddMirror { text, .. } => alert(&ctx, t::MIRROR_HEADING(), t::MIRROR_BODY(), &[cancel, (t::MIRROR_ADD(), "", Style::Default)], 1, Some(0), |ui| {
                let edit = egui::TextEdit::multiline(text).desired_rows(3).desired_width(f32::INFINITY);
                crate::widgets::field(ui, edit, t::MIRROR_FIELD()).on_hover_text(t::MIRROR_FIELD_HOVER());
            }),
            Dialog::SignIn { host, name, more, user, password, again } => {
                let heading = fill(t::SIGN_IN_HEADING(), &[("host", host)]);
                let body = match (*again, *more) {
                    (true, _) => t::SIGN_IN_AGAIN().to_string(),
                    (false, 0) => fill(t::SIGN_IN_BODY(), &[("name", name)]),
                    (false, n) => fill(t::SIGN_IN_BODY_MORE(), &[("name", name), ("more", &n.to_string())]),
                };
                let first = user.is_empty();
                alert(&ctx, &heading, &body, &[cancel, (t::SIGN_IN(), t::SIGN_IN_HOVER(), Style::Default)], 1, Some(0), |ui| {
                    let edit = egui::TextEdit::singleline(user).hint_text(t::USER_NAME_FIELD()).desired_width(f32::INFINITY);
                    let u = crate::widgets::field(ui, edit, t::USER_NAME_FIELD()).on_hover_text(t::USER_NAME_HOVER());
                    let edit = egui::TextEdit::singleline(password).password(true).hint_text(t::PASSWORD_FIELD()).desired_width(f32::INFINITY);
                    let p = crate::widgets::field(ui, edit, t::PASSWORD_FIELD()).on_hover_text(t::PASSWORD_HOVER());
                    // The first empty field has the keys.
                    if !u.has_focus() && !p.has_focus() && !u.lost_focus() && !p.lost_focus() {
                        if first { u.request_focus() } else { p.request_focus() }
                    }
                })
            }
            Dialog::Password { name, text, wrong, tries_left, .. } => {
                let heading = hd_core::unpack::Failure::NeedsPassword.message(name);
                let skip_hover = fill(t::SKIP_UNPACK_HOVER(), &[("name", name)]);
                let buttons = [(t::SKIP(), skip_hover.as_str(), Style::Plain), (t::UNPACK(), t::UNPACK_BUTTON_HOVER(), Style::Default)];
                let wrong = wrong.then(|| match tries_left {
                    1 => t::PASSWORD_WRONG_ONE().to_string(),
                    n => fill(t::PASSWORD_WRONG(), &[("n", &n.to_string())]),
                });
                alert(&ctx, &heading, t::PASSWORD_BODY(), &buttons, 1, Some(0), |ui| {
                    let edit = egui::TextEdit::singleline(text).password(true).hint_text(t::PASSWORD_FIELD()).desired_width(f32::INFINITY);
                    let r = crate::widgets::field(ui, edit, t::PASSWORD_FIELD()).on_hover_text(t::PASSWORD_FIELD_HOVER());
                    if !r.has_focus() && !r.lost_focus() {
                        r.request_focus();
                    }
                    if let Some(wrong) = &wrong {
                        let danger = theme::of(ui).danger;
                        ui.painter().rect_stroke(r.rect, 6.0, Stroke::new(2.0, danger), egui::StrokeKind::Inside);
                        ui.with_layout(EguiLayout::top_down(Align::Min), |ui| ui.label(RichText::new(wrong).color(danger)));
                    }
                })
            }
            Dialog::Tell { heading, body } => alert(&ctx, heading, body, &[(t::OK(), "", Style::Default)], 0, Some(0), |_| {}),
            Dialog::QueueDone { action, until } => {
                let left = (*until - (self.clock)()).max(0);
                if left == 0 {
                    Some(1)
                } else {
                    ctx.request_repaint_after(Duration::from_millis(250));
                    let body = crate::queue_done::sentence(*action, self.system, left);
                    let now = crate::queue_done::now_button(*action);
                    let buttons = [(t::CANCEL(), t::QUEUE_DONE_CANCEL_HOVER(), Style::Default), (now, crate::queue_done::now_hover(*action), Style::Danger)];
                    // Cancel is the default: Return pressed by chance never shuts the computer down.
                    alert(&ctx, t::QUEUE_DONE(), &body, &buttons, 0, Some(0), |_| {})
                }
            }
            Dialog::Crash { shown, report, .. } => {
                let body = fill(t::CRASHED_BODY(), &[("path", shown)]);
                let show = self.system.show_in_folder();
                let show_hover = fill(t::SHOW_REPORT_HOVER(), &[("show", show)]);
                let buttons = [(show, show_hover.as_str(), Style::Plain), (t::COPY_REPORT(), t::COPY_REPORT_HOVER(), Style::Plain), (t::OK(), t::CRASH_OK_HOVER(), Style::Default)];
                let first: String = report.lines().take(40).collect::<Vec<_>>().join("\n");
                crate::widgets::alert_sized(&ctx, t::CRASHED(), &body, &buttons, 2, Some(2), 560.0, |ui| {
                    let p = theme::of(ui);
                    egui::Frame::new().stroke(Stroke::new(1.0, p.separator)).corner_radius(6).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(150.0).auto_shrink([false, true]).show(ui, |ui| {
                            // A report reads from the left, as code does.
                            ui.set_min_width(ui.available_width());
                            ui.with_layout(EguiLayout::top_down(Align::Min), |ui| ui.add(egui::Label::new(RichText::new(&first).monospace().color(p.secondary)).wrap()))
                                .inner
                                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, t::CRASH_REPORT()));
                        });
                    });
                })
            }
        };
        let Some(answer) = answer else {
            // A tick changed while the question is up.
            self.dialog = Some(dialog);
            return;
        };
        self.dialog = None;
        match (dialog, answer) {
            (Dialog::NameInUse { rest, .. }, i) => {
                let choice = match i {
                    1 => Choice::Replace,
                    2 => Choice::KeepBoth,
                    _ => Choice::Skip,
                };
                if let (Some(manager), Some(session)) = (self.manager.clone(), self.adds.front_mut()) {
                    session.answer(&manager, choice, rest);
                }
            }
            (Dialog::Crash { path, .. }, 0) => reveal(&path),
            (Dialog::Crash { report, .. }, 1) => ui.ctx().copy_text(report),
            (Dialog::Password { id, .. }, 0) => self.engine.answer_password(id, None),
            (Dialog::Password { id, text, .. }, _) => self.engine.answer_password(id, Some(text)),
            (_, 0) => {}
            (Dialog::Delete { ids, .. }, i) => self.delete(&ids, match i {
                2 => Removal::Trash,
                3 => Removal::Erase,
                _ => Removal::ListOnly,
            }),
            (Dialog::Restart { ids, .. }, _) => self.engine.restart(&ids),
            (Dialog::SignIn { host, user, password, .. }, _) => self.engine.sign_in(&host, user.trim(), &password),
            (Dialog::Note { id, text, .. }, _) => self.engine.set_note(id, &text),
            (Dialog::Rename { id, name, text, .. }, _) => {
                if text.trim() != name
                    && let Err(e) = self.engine.rename_file(id, &text)
                {
                    self.dialog = Some(Dialog::Tell { heading: fill(t::CANT_RENAME(), &[("name", &name)]), body: e });
                }
            }
            (Dialog::AddMirror { id, name, text }, _) => {
                let links = hd_core::links::find(&text);
                if links.is_empty() {
                    self.dialog = Some(Dialog::Tell { heading: t::MIRRORS_NONE().into(), body: t::MIRRORS_NONE_BODY().into() });
                } else {
                    self.mirrors_added(id, &name, &links, &fill(t::MIRRORS_ADDED_ONE(), &[("name", &name)]));
                }
            }
            (Dialog::PauseLost { all: true, .. }, _) => self.engine.pause_all(),
            (Dialog::PauseLost { ids, .. }, _) => self.engine.pause(&ids),
            (Dialog::Quit, _) => {
                self.quitting = true;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            (Dialog::QueueDone { action, .. }, 1) => self.when_done(ui.ctx(), action),
            _ => {}
        }
        self.refreshed = None;
    }

    /// The queue is done and the countdown ran out, or Now was pressed.
    fn when_done(&mut self, ctx: &egui::Context, action: WhenDone) {
        if action == WhenDone::Quit {
            self.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            crate::queue_done::perform(action);
        }
    }

    /// Hands the window the feature tests' steps (`--features`).
    pub fn with_features(mut self, bridge: crate::features::Bridge) -> MainWindow {
        self.features = Some(bridge);
        self
    }

    /// A download the browser extension's Downloads asked to show (§13.2): selected alone and brought into view; a
    /// row the sidebar's filter or the search hides first shows the whole list. The window comes forward by its Show.
    fn show_download(&mut self, id: u64) {
        self.rows = self.engine.rows();
        if !self.rows.iter().any(|r| r.id == id) {
            return;
        }
        let search = self.search.clone().unwrap_or_default();
        if !list::shown(&self.rows, self.layout.filter, self.layout.category.as_ref(), &search, self.layout.sort).iter().any(|r| r.id == id) {
            self.layout.filter = Filter::All;
            self.layout.category = None;
            self.search = None;
        }
        self.selection.only(id);
        self.scroll_to = Some(id);
    }

    /// Runs the feature tests' steps waiting for this frame, each as its button, menu or answered alert would.
    fn feature_steps(&mut self, ctx: &egui::Context) {
        let Some(bridge) = &self.features else { return };
        bridge.frames.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let requests: Vec<crate::features::Request> = bridge.requests.try_iter().collect();
        let adding = bridge.adding.clone();
        // An add goes on over frames (asking about names in use): the waiting step goes on once it's done.
        adding.store(self.adding(), std::sync::atomic::Ordering::SeqCst);
        for r in requests {
            // Each step sees every row as it is now, and the downloads it names selected.
            self.rows = self.engine.rows();
            self.refreshed = Some(Instant::now());
            self.selection.set(&r.ids);
            let result = self.feature(ctx, &r.name, &r.ids, &r.args);
            if self.adding() {
                adding.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            let _ = r.reply.send(result);
        }
    }

    fn feature(&mut self, ctx: &egui::Context, name: &str, ids: &[u64], args: &[String]) -> Result<(), String> {
        let selected: Vec<Row> = self.rows.iter().filter(|r| ids.contains(&r.id)).cloned().collect();
        let first = || ids.first().copied().ok_or_else(|| format!("{name} needs a download"));
        match name {
            "add" | "add-as-mirrors" | "add-sound-only" => {
                // New Download and Add Links end in the same add; Add Links' "Treat as mirrors" makes one link with
                // mirrors, and "Audio only, for streamed videos" marks each stream.
                let manager = self.manager.clone().ok_or("no download list")?;
                let [folder, start, links @ ..] = args else { return Err(format!("{name} needs a folder, start or wait, and links")) };
                let pending: Vec<PendingLink> = match name {
                    "add" => links.iter().map(|u| PendingLink { url: u.clone(), ..Default::default() }).collect(),
                    "add-sound-only" => links
                        .iter()
                        .map(|u| PendingLink { url: u.clone(), stream: true, choice: Some(hd_core::addflow::sound_only_choice(&manager)), ..Default::default() })
                        .collect(),
                    _ => vec![PendingLink { url: links.first().cloned().unwrap_or_default(), mirrors: links.iter().skip(1).cloned().collect(), ..Default::default() }],
                };
                self.add(pending, folder.into(), manager.settings().connections, start == "start");
                self.step_adds();
            }
            "resume" if selected.is_empty() => self.engine.start_queue(),
            "resume" => self.engine.resume(&selected.iter().filter(|r| can_resume(r)).map(|r| r.id).collect::<Vec<_>>()),
            "pause" => self.pause(selected.iter().filter(|r| r.status.is_running()).cloned().collect(), false),
            "stop-all" => self.pause(self.rows.iter().filter(|r| r.status.is_running()).cloned().collect(), true),
            // Restart's question, answered Restart.
            "restart" => self.engine.restart(ids),
            "start-queue" => self.engine.start_queue(),
            "stop-queue" => self.engine.stop_queue(),
            // Delete's question answered Remove from List, or Move to Trash Too.
            "delete" | "delete-files" => {
                let _ = self.engine.remove(ids, name == "delete-files");
            }
            // Add Mirror…, Rename…, Note… answered; Move To…'s folder chosen.
            "add-mirror" => {
                self.engine.add_mirrors(first()?, args);
            }
            "rename" => {
                self.engine.rename_file(first()?, args.first().ok_or("rename needs a name")?)?;
            }
            "move" => {
                self.engine.move_file(first()?, std::path::Path::new(args.first().ok_or("move needs a folder")?))?;
            }
            "note" => self.engine.set_note(first()?, &args.join(" ")),
            // The countdown once the queue is done, answered Cancel.
            "cancel-when-done" => {
                let word = args.first().map(String::as_str).unwrap_or("");
                self.cancel_countdown(WhenDone::from_word(word).ok_or("cancel-when-done needs quit, sleep or shut-down")?)?;
            }
            // The Download window's Options tab, its checksum field.
            "set-checksum" => {
                let [algorithm, value, ..] = args else { return Err("set-checksum needs an algorithm and a value".into()) };
                let algorithm = hd_core::checksum::Algorithm::ALL
                    .into_iter()
                    .find(|a| a.extension() == algorithm.to_lowercase() || a.name().eq_ignore_ascii_case(algorithm))
                    .ok_or("no such algorithm")?;
                self.engine.set_checksum(first()?, Some(hd_core::checksum::Checksum::new(algorithm, value)?));
            }
            other => return Err(format!("no command {other}")),
        }
        self.refreshed = None;
        ctx.request_repaint();
        Ok(())
    }

    /// Feature tests: answers the countdown to `action` with Cancel.
    pub fn cancel_countdown(&mut self, action: WhenDone) -> Result<(), String> {
        match &self.dialog {
            Some(Dialog::QueueDone { action: a, .. }) if *a == action => {
                self.dialog = None;
                Ok(())
            }
            _ => Err(format!("the app isn't counting down to {}", action.word())),
        }
    }

    fn delete(&mut self, ids: &[u64], how: Removal) {
        let trash = self.system.trash();
        let n = ids.len().to_string();
        let name_of = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (text, undo) = match how {
            // Erased files leave nothing to undo, and the engine forgets the last removal too.
            Removal::Erase => {
                let kept = self.engine.remove_for_good(ids);
                self.undo_count = 0;
                let text = match kept.as_slice() {
                    [] => fill(t::ERASED(), &[("n", &n)]),
                    [one] => fill(t::ERASE_KEPT_ONE(), &[("name", &name_of(one))]),
                    many => fill(t::ERASE_KEPT_MANY(), &[("n", &many.len().to_string())]),
                };
                (text, false)
            }
            _ => {
                let kept = self.engine.remove(ids, how == Removal::Trash);
                self.undo_count = ids.len();
                let text = match kept.as_slice() {
                    [] => fill(t::REMOVED(), &[("n", &n)]),
                    [one] => fill(t::TRASH_KEPT_ONE(), &[("name", &name_of(one)), ("trash", trash)]),
                    many => fill(t::TRASH_KEPT_MANY(), &[("n", &many.len().to_string()), ("trash", trash)]),
                };
                (text, true)
            }
        };
        self.notice = Some(Notice { text, at: Instant::now(), undo });
    }

    fn ask_delete(&mut self, rows: Vec<Row>, files_gone: bool) {
        if rows.is_empty() {
            return;
        }
        let heading = match rows.as_slice() {
            [one] => fill(t::DELETE_ONE(), &[("name", &one.name)]),
            many => fill(t::DELETE_MANY(), &[("n", &many.len().to_string())]),
        };
        self.dialog = Some(Dialog::Delete { ids: rows.iter().map(|r| r.id).collect(), heading, files_gone });
    }

    /// Pause, asking first when a download would have to start over (§10).
    fn pause(&mut self, rows: Vec<Row>, all: bool) {
        let lost: Vec<&Row> = rows.iter().filter(|r| !r.resumable).collect();
        let ids: Vec<u64> = rows.iter().map(|r| r.id).collect();
        if lost.is_empty() {
            if all { self.engine.pause_all() } else { self.engine.pause(&ids) }
            return;
        }
        let heading = match (lost.as_slice(), rows.len()) {
            ([_], 1) => t::PAUSE_LOST_ONE().to_string(),
            ([one], _) => fill(t::PAUSE_LOST_NAMED(), &[("name", &one.name)]),
            (many, _) => fill(t::PAUSE_LOST_MANY(), &[("n", &many.len().to_string())]),
        };
        self.dialog = Some(Dialog::PauseLost { ids, heading, all });
    }

    /// A download's own window, brought forward when it's open already (§6).
    pub fn open_download(&mut self, id: u64, tab: windows::download::Tab) {
        for open in &mut self.windows {
            if let Kind::Download(w) = &mut open.kind
                && w.id == id
            {
                w.tab = tab;
                open.focus = true;
                return;
            }
        }
        let clock = self.clock.clone();
        let w = windows::download::DownloadWindow::new(self.engine.clone(), self.system, id, tab).with_clock(move || clock());
        if w.exists() {
            self.windows.push(Open::new(Kind::Download(w)));
        }
    }

    fn open_window(&mut self, w: Window) {
        let first = self.selection.rows(&self.rows).first().map(|r| r.id);
        let row = self.selection.rows(&self.rows).first().map(|r| (*r).clone());
        match (w, first) {
            (Window::Download, Some(id)) => return self.open_download(id, windows::download::Tab::Info),
            (Window::Properties, Some(id)) => return self.open_download(id, windows::download::Tab::Info),
            _ => {}
        }
        // Note…, Rename…, Add Mirror… ask over this window; Move To… is the system's folder picker.
        if let Some(r) = row {
            let (id, name) = (r.id, r.name.clone());
            match w {
                Window::Note => return self.dialog = Some(Dialog::Note { id, name, text: r.note.clone() }),
                Window::Rename => return self.dialog = Some(Dialog::Rename { id, text: name.clone(), name, fresh: true }),
                Window::AddMirror => return self.dialog = Some(Dialog::AddMirror { id, name, text: String::new() }),
                Window::OpenWith => {
                    if let Some(path) = r.path.as_ref().filter(|p| p.exists()) {
                        crate::system::choose_app(path);
                    }
                    return;
                }
                Window::MoveTo => {
                    let start = r.path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_else(|| r.folder.clone());
                    if let Some(dir) = crate::widgets::pick_folder(&fill(t::MOVE_TITLE(), &[("name", &name)]), &start)
                        && let Err(e) = self.engine.move_file(id, &dir.join(&name))
                    {
                        self.dialog = Some(Dialog::Tell { heading: fill(t::CANT_MOVE(), &[("name", &name)]), body: e });
                    }
                    self.refreshed = None;
                    return;
                }
                _ => {}
            }
        }
        if w == Window::Hide {
            self.hide = true;
            return;
        }
        let Some(manager) = self.manager.clone() else {
            self.dialog = Some(Dialog::NotBuilt(w));
            return;
        };
        let kind = match w {
            // The clipboard's first link fills the Link field (§5.1 A1).
            Window::NewDownload => Kind::NewDownload(windows::new_download::NewDownload::new(manager, (self.clipboard)().and_then(|t| hd_core::links::find(&t).into_iter().next()))),
            Window::Batch => Kind::Batch(windows::batch::Batch::new()),
            Window::Settings => {
                // One Settings window: opening it again brings it forward.
                if let Some(open) = self.windows.iter_mut().find(|o| matches!(o.kind, Kind::Settings(_))) {
                    open.focus = true;
                    return;
                }
                let data = manager.data_dir().to_path_buf();
                Kind::Settings(windows::settings::SettingsWindow::new(manager, data))
            }
            Window::About => {
                if let Some(open) = self.windows.iter_mut().find(|o| matches!(o.kind, Kind::About)) {
                    open.focus = true;
                    return;
                }
                Kind::About
            }
            other => {
                self.dialog = Some(Dialog::NotBuilt(other));
                return;
            }
        };
        self.windows.push(Open::new(kind));
    }

    /// Opens Add Links with the links, or adds them to the one already open (§5.3).
    pub fn add_links(&mut self, links: Vec<String>) {
        let Some(manager) = self.manager.clone() else { return };
        if links.is_empty() {
            self.note(text("desktop.add.noLinks"));
            return;
        }
        for open in &mut self.windows {
            if let Kind::AddLinks(w) = &mut open.kind {
                w.add(links);
                self.linked = Some((open.id, self.frames));
                return;
            }
        }
        let open = Open::new(Kind::AddLinks(windows::add_links::AddLinks::new(manager, links)));
        self.linked = Some((open.id, self.frames));
        self.windows.push(open);
    }

    /// Brings the main window back for links handed over from outside (a second launch's files, a copy seen by
    /// Monitor the clipboard). The window that took them, in this frame or the one before (the files and the ask
    /// come from another thread, one after the other), is brought in front of it in the next frame.
    fn show_behind_links(&mut self, ctx: &egui::Context) {
        self.desktop.show(ctx);
        if let Some((id, at)) = self.linked
            && self.frames - at <= 1
        {
            self.front = Some(id);
            ctx.request_repaint();
        }
    }

    /// Monitor the clipboard (S16): started and stopped with the setting; a copy with links, made in another app,
    /// brings the window back with Add Links.
    fn watch_clipboard(&mut self, ctx: &egui::Context) {
        let on = self.engine.watch_clipboard();
        if on != self.watch.is_some() {
            self.watch = on.then(|| crate::work::ClipboardWatch::spawn(ctx, self.watch_read.clone(), WATCH_EVERY));
        }
        let copies = self.watch.as_ref().map(|w| w.copies()).unwrap_or_default();
        for text in copies {
            let links = hd_core::links::find(&text);
            if !links.is_empty() {
                self.add_links(links);
                self.show_behind_links(ctx);
            }
        }
    }

    fn note(&mut self, text: String) {
        self.notice = Some(Notice { text, at: Instant::now(), undo: false });
    }

    /// Links in text (the clipboard, ⌘V), or a message saying there are none.
    fn links_from(&mut self, text: Option<String>) {
        let links = hd_core::links::find(&text.unwrap_or_default());
        if links.is_empty() {
            self.dialog = Some(Dialog::Tell { heading: crate::text::text("desktop.add.clipboardNoLinks"), body: crate::text::text("desktop.add.clipboardNoLinks.body") });
        } else {
            self.add_links(links);
        }
    }

    /// Import Links (§5.7): the links in one or more text files.
    fn import(&mut self) {
        let Some(files) = rfd::FileDialog::new().set_title(text("desktop.add.import.title")).add_filter(text("desktop.add.importFiles"), &["*"]).pick_files() else { return };
        let mut text = String::new();
        for f in &files {
            if let Some(t) = hd_core::links::text_of_file(f) {
                text.push('\n');
                text.push_str(&t);
            }
        }
        let links = hd_core::links::find(&text);
        if links.is_empty() {
            let heading = match files.as_slice() {
                [one] => text_with("desktop.add.noLinksIn", &[("name", &one.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())]),
                _ => crate::text::text("desktop.add.noLinksInThese"),
            };
            self.dialog = Some(Dialog::Tell { heading, body: crate::text::text("desktop.add.noLinksIn.body") });
            return;
        }
        self.add_links(links);
    }

    /// Export Links (§5.8): these downloads (all with none) as a text file Import reads back.
    fn export(&mut self, ids: &[u64]) {
        let Some(manager) = self.manager.clone() else { return };
        let date = chrono::Local::now().format("%Y-%m-%d").to_string();
        let Some(path) = rfd::FileDialog::new()
            .set_title(text("desktop.add.export.title"))
            .set_file_name(text_with("desktop.add.exportName", &[("date", &date)]))
            .save_file()
        else {
            return;
        };
        if let Err(e) = std::fs::write(&path, manager.links_tree(ids)) {
            self.dialog = Some(Dialog::Tell { heading: text("desktop.add.notSaved"), body: e.to_string() });
        }
    }

    /// Adds these links, asking about names in use (§5.6), then sums up in the footer.
    pub fn add(&mut self, links: Vec<PendingLink>, folder: PathBuf, connections: u32, start: bool) {
        self.add_kept(links, folder, connections, start, false);
    }

    /// `add`, its files kept in `folder` when `stays` (S31 doesn't move them into their category's folder).
    fn add_kept(&mut self, links: Vec<PendingLink>, folder: PathBuf, connections: u32, start: bool, stays: bool) {
        let Some(manager) = &self.manager else { return };
        let mut session = AddSession::new(manager, links, &folder, connections, start);
        session.stays = stays;
        self.adds.push_back(session);
    }

    /// Whether an add is still under way (the feature tests wait for it).
    pub fn adding(&self) -> bool {
        !self.adds.is_empty()
    }

    /// Moves the adds on until one needs an answer.
    fn step_adds(&mut self) {
        let Some(manager) = self.manager.clone() else { return };
        while self.dialog.is_none() {
            let Some(session) = self.adds.front_mut() else { break };
            match session.step(&manager) {
                Step::Done(summary) => {
                    self.adds.pop_front();
                    if let Some(text) = summary.text() {
                        self.note(text);
                    }
                    self.refreshed = None;
                }
                Step::Ask(q) => {
                    self.dialog = Some(Dialog::NameInUse { heading: q.title(), body: q.body(), more: q.more, rest: false });
                }
            }
        }
    }

    /// How Keep on Top went where it needs GNOME's helper: off again when it can't work here, and an alert when the
    /// user needs to know (log out once; no GNOME; it failed).
    pub fn keep_on_top_went(&mut self, outcome: crate::gnome_keep_on_top::Outcome) {
        if outcome.turns_off() {
            self.layout.keep_on_top = false;
            self.applied_on_top = Some(false);
        }
        let quiet = std::mem::take(&mut self.on_top_quiet) && !outcome.turns_off();
        if let Some((heading, body)) = crate::gnome_keep_on_top::message(&outcome).filter(|_| !quiet) {
            self.dialog = Some(Dialog::Tell { heading, body });
        }
    }

    /// Draws the windows open over this one and does what they ask.
    fn show_windows(&mut self, ctx: &egui::Context) {
        // Quitting closes every window of the app: on Windows one left open (Add Links, New Download) kept the app
        // running after the main window closed. Undrawn, each closes, and the main window is asked again.
        if self.quitting {
            self.windows.clear();
            self.windows_shown = 0;
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
            return;
        }
        let on_top = self.layout.keep_on_top;
        let quit = Command::Quit.key(self.system);
        let mut actions = Vec::new();
        let opened = self.windows.len() > self.windows_shown;
        let drop_words = self.drop_words();
        if let (Some(updater), Some(manager)) = (self.updater.as_mut(), self.manager.as_ref())
            && updater.frame(ctx, manager, on_top) == Some(crate::update::window::UpdateAction::Quit)
        {
            self.queued = Some(Command::Quit);
        }
        // Settings shows a check under way and the newer version found.
        if let Some(updater) = &self.updater {
            use crate::update::window::State;
            let checking = matches!(updater.state, State::Checking);
            let newer = match &updater.state {
                State::Available(r) | State::AskPause(r) => Some(r.version.clone()),
                _ => updater.offered().map(str::to_string),
            };
            for open in &mut self.windows {
                if let Kind::Settings(w) = &mut open.kind {
                    w.checking = checking;
                    w.newer = newer.clone();
                }
            }
        }
        // Its own window's keys are its own: the main window's are taken from them after it is drawn (drawn inside
        // the main window, as in the tests, the main window reads them itself).
        let passed_on = if ctx.embed_viewports() { Vec::new() } else { Command::from_other_windows(self.system) };
        let system = self.system;
        for (i, open) in self.windows.iter_mut().enumerate() {
            if let Some(a) = open.show(ctx, on_top, &drop_words, quit) {
                actions.push((i, a));
            }
            let pressed = ctx.input_mut_for(open.id, |input| {
                passed_on.iter().copied().find(|c| c.key(system).is_some_and(|key| input.consume_shortcut(&key)))
            });
            match pressed {
                Some(Command::CloseWindow) if !actions.iter().any(|(j, _)| *j == i) => actions.push((i, Action::Close)),
                Some(Command::CloseWindow) => {}
                Some(Command::Minimize) => ctx.send_viewport_cmd_to(open.id, egui::ViewportCommand::Minimized(true)),
                Some(c) => {
                    // The main window runs it in its next frame, at once rather than at its next tick.
                    self.queued = Some(c);
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                }
                None => {}
            }
            if let Kind::AddLinks(w) = &mut open.kind
                && std::mem::take(&mut w.beep)
            {
                beep();
            }
        }
        // A window just made follows Keep on Top as the others do (the Mac: over full-screen apps too).
        if opened {
            self.desktop.window_opened(on_top);
        }
        // The last first, so the places of the others stay right.
        for (i, action) in actions.into_iter().rev() {
            if action.closes() {
                self.windows.remove(i);
            }
            match action {
                Action::Close => {}
                Action::Pause(id) => {
                    let rows: Vec<Row> = self.rows.iter().filter(|r| r.id == id).cloned().collect();
                    self.pause(rows, false);
                }
                Action::Resume(id) => self.engine.resume(&[id]),
                Action::AddMirror(id) => {
                    self.selection.only(id);
                    self.open_window(Window::AddMirror);
                }
                Action::Add { links, folder, connections, start } => {
                    // A folder other than Save to's, chosen in New Download or Add Links: its files stay there (§21).
                    let chosen = self.manager.as_ref().is_some_and(|m| !hd_core::names::same_place(&folder, &crate::save_folder(m)));
                    self.add_kept(links, folder, connections, start, chosen)
                }
                Action::AddLinks(links) => self.add_links(links),
                Action::Quit => self.queued = Some(Command::Quit),
                Action::CheckForUpdates => {
                    if let (Some(updater), Some(manager)) = (self.updater.as_mut(), self.manager.as_ref()) {
                        updater.check_now(ctx, manager);
                    }
                }
            }
        }
        self.windows_shown = self.windows.len();
    }

    fn run(&mut self, c: Command, ctx: &egui::Context, selected: &[Row], ids: &[u64]) {
        use Command::*;
        let ids_of = |rows: &[Row]| rows.iter().map(|r| r.id).collect::<Vec<u64>>();
        match c {
            NewDownload => self.open_window(Window::NewDownload),
            ImportLinks => self.import(),
            AddFromClipboard => {
                let text = (self.clipboard)();
                self.links_from(copied_links(text, (self.clipboard_page)()));
            }
            Batch => self.open_window(Window::Batch),
            ExportLinks => self.export(&ids_of(selected)),
            CloseWindow => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Undo if self.typing => self.edit_field(ctx, key_event(Key::Z, Modifiers::COMMAND)),
            Undo => {
                let back = self.engine.undo_remove();
                self.undo_count = 0;
                self.notice = Some(Notice { text: fill(t::PUT_BACK(), &[("n", &back.to_string())]), at: Instant::now(), undo: false });
            }
            Redo => self.edit_field(ctx, key_event(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT)),
            Cut => self.edit_field(ctx, egui::Event::Cut),
            Copy => self.edit_field(ctx, egui::Event::Copy),
            Paste if self.typing => {
                if let Some(text) = (self.clipboard)() {
                    self.edit_field(ctx, egui::Event::Paste(text));
                }
            }
            Paste => {
                let text = self.pasted.take().or_else(|| (self.clipboard)());
                self.links_from(copied_links(text, (self.clipboard_page)()));
            }
            SelectAll if self.typing => {
                if let Some(mut state) = egui::TextEdit::load_state(ctx, search_id()) {
                    let len = self.search.as_deref().map(|s| s.chars().count()).unwrap_or(0);
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(len))));
                    state.store(ctx, search_id());
                }
                ctx.memory_mut(|m| m.request_focus(search_id()));
            }
            SelectAll => self.selection.all(ids),
            Find => {
                self.search.get_or_insert_with(String::new);
                self.focus_search = true;
            }
            ToggleSearch => {
                if self.search.is_some() {
                    self.search = None;
                } else {
                    self.search = Some(String::new());
                    self.focus_search = true;
                }
            }
            // With nothing selected, Resume starts the waiting downloads as Start Queue does (T2).
            Resume if selected.is_empty() => self.engine.start_queue(),
            Resume => self.engine.resume(&ids_of(&selected.iter().filter(|r| can_resume(r)).cloned().collect::<Vec<_>>())),
            Pause => self.pause(selected.iter().filter(|r| r.status.is_running()).cloned().collect(), false),
            StopAll => self.pause(self.rows.iter().filter(|r| r.status.is_running()).cloned().collect(), true),
            StartQueue => self.engine.start_queue(),
            StopQueue => self.engine.stop_queue(),
            AddMirror => self.open_window(Window::AddMirror),
            Properties => self.open_window(Window::Properties),
            DownloadWindow => self.open_window(Window::Download),
            Rename => self.open_window(Window::Rename),
            MoveTo => self.open_window(Window::MoveTo),
            Note => self.open_window(Window::Note),
            Unpack => {
                let can: Vec<u64> = selected.iter().map(|r| r.id).filter(|&id| self.engine.can_unpack(id)).collect();
                self.engine.unpack(&can);
            }
            StopSharing => {
                if let (1, Some(r)) = (selected.len(), selected.first()) {
                    self.engine.stop_sharing(r.id);
                }
            }
            DeleteSelected => self.ask_delete(selected.to_vec(), false),
            DeleteFinished => self.ask_delete(self.rows.iter().filter(|r| r.status == Status::Finished).cloned().collect(), false),
            DeleteUnfinished => self.ask_delete(self.rows.iter().filter(|r| r.status != Status::Finished).cloned().collect(), false),
            DeleteMissing => self.ask_delete(self.rows.iter().filter(|r| r.status == Status::Finished && !on_disk(r)).cloned().collect(), true),
            DeleteAll => self.ask_delete(self.rows.clone(), false),
            ToggleSidebar => self.layout.sidebar_shown = !self.layout.sidebar_shown,
            KeepOnTop => self.layout.keep_on_top = !self.layout.keep_on_top,
            ToggleColumn(column) => {
                let on = self.layout.is_shown(column);
                self.layout.set_shown(column, !on);
            }
            Minimize => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
            Zoom => {
                let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }
            BringAllToFront => ctx.send_viewport_cmd(egui::ViewportCommand::Focus),
            Help => ctx.open_url(egui::OpenUrl::new_tab(t::HELP_URL())),
            CheckForUpdates => {
                if let (Some(updater), Some(manager)) = (self.updater.as_mut(), self.manager.as_ref()) {
                    updater.check_now(ctx, manager);
                }
            }
            Settings => self.open_window(Window::Settings),
            About => self.open_window(Window::About),
            Hide => self.open_window(Window::Hide),
            // The question is the main window's: brought forward, as it may be behind another window or hidden.
            Quit if self.engine.any_running() => {
                self.dialog = Some(Dialog::Quit);
                self.desktop.show(ctx);
            }
            Quit => {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Open => {
                if let Some(path) = selected.first().and_then(|r| r.path.as_ref()) {
                    open_path(path);
                }
            }
            OpenWith => self.open_window(Window::OpenWith),
            OpenWithApp(n) => {
                if let Some(path) = selected.first().and_then(|r| r.path.as_ref()) {
                    crate::open_with::open(n as usize, path);
                }
            }
            ShowInFolder => {
                // An unpacked archive shows its folder (§20).
                if let Some(path) = selected.first().and_then(|r| r.unpacked.as_ref().filter(|p| p.exists()).or(r.path.as_ref())) {
                    reveal(path);
                }
            }
            Restart => {
                let heading = match selected {
                    [one] => fill(t::RESTART_ONE(), &[("name", &one.name)]),
                    many => fill(t::RESTART_MANY(), &[("n", &many.len().to_string())]),
                };
                self.dialog = Some(Dialog::Restart { ids: ids_of(selected), heading });
            }
            AddConnection => {
                for r in selected {
                    self.engine.set_connections(r.id, (r.allowed_connections + 1).min(32));
                }
            }
            RemoveConnection => {
                for r in selected {
                    self.engine.set_connections(r.id, r.allowed_connections.saturating_sub(1).max(1));
                }
            }
            CopyLink => ctx.copy_text(selected.iter().map(|r| r.url.as_str()).collect::<Vec<_>>().join("\n")),
        }
        self.refreshed = None;
    }

    /// An Edit command for the search field: it gets the keys back, then the event in the next frame.
    fn edit_field(&mut self, ctx: &egui::Context, event: egui::Event) {
        ctx.memory_mut(|m| m.request_focus(search_id()));
        self.edit.push(event);
        ctx.request_repaint();
    }
}

fn key_event(key: Key, modifiers: Modifiers) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
}

/// The system's alert sound: nothing was new to add, or nothing is ticked.
fn beep() {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("/usr/bin/osascript").args(["-e", "beep"]).spawn();
    // MB_OK: the "Default Beep" sound of Windows' sound settings.
    #[cfg(windows)]
    let _ = unsafe { ::windows::Win32::System::Diagnostics::Debug::MessageBeep(::windows::Win32::UI::WindowsAndMessaging::MB_OK) };
    #[cfg(all(unix, not(target_os = "macos")))]
    std::thread::spawn(|| {
        if !wayland_bell::ring() {
            // An X11 session: the terminal's bell, if the app was started from one.
            use std::io::Write;
            let _ = std::io::stdout().write_all(b"\x07");
        }
    });
}

/// The desktop's alert sound on Wayland: the system bell protocol (GNOME 47 and later, KDE Plasma 6.3 and later),
/// which plays the sound chosen in the desktop's settings, as GTK's own beep does.
#[cfg(all(unix, not(target_os = "macos")))]
mod wayland_bell {
    use smithay_clipboard::sctk::reexports::client::globals::{GlobalListContents, registry_queue_init};
    use smithay_clipboard::sctk::reexports::client::protocol::wl_registry::WlRegistry;
    use smithay_clipboard::sctk::reexports::client::{Connection, Dispatch, QueueHandle};
    use smithay_clipboard::sctk::reexports::protocols::xdg::system_bell::v1::client::xdg_system_bell_v1::XdgSystemBellV1;

    struct State;

    impl Dispatch<WlRegistry, GlobalListContents> for State {
        fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as smithay_clipboard::sctk::reexports::client::Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
    }

    impl Dispatch<XdgSystemBellV1, ()> for State {
        fn event(_: &mut Self, _: &XdgSystemBellV1, _: <XdgSystemBellV1 as smithay_clipboard::sctk::reexports::client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }

    /// Rings it; false where there is no Wayland or the compositor lacks the protocol.
    pub fn ring() -> bool {
        let Ok(conn) = Connection::connect_to_env() else { return false };
        let Ok((globals, mut queue)) = registry_queue_init::<State>(&conn) else { return false };
        let Ok(bell) = globals.bind::<XdgSystemBellV1, _, _>(&queue.handle(), 1..=1, ()) else { return false };
        bell.ring(None);
        bell.destroy();
        queue.roundtrip(&mut State).is_ok()
    }
}

fn clipboard_text() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

/// A copied part of a web page: each system's own read gives the page's address too; else arboard's HTML alone.
fn clipboard_page() -> Option<crate::drop_target::CopiedPage> {
    crate::drop_target::copied_page().or_else(|| {
        let html = arboard::Clipboard::new().ok()?.get().html().ok().filter(|h| !h.trim().is_empty())?;
        Some(crate::drop_target::CopiedPage { html, from: None })
    })
}

/// What ⇧⌘V and ⌘V read links in: the text and a copied page's HTML, whose relative links (`files/a.zip`) count
/// against the page it was copied from (§5.2).
pub fn copied_links(text: Option<String>, page: Option<crate::drop_target::CopiedPage>) -> Option<String> {
    let html = page.map(|p| match &p.from {
        Some(from) => hd_core::links::absolute_html(&p.html, from),
        None => p.html,
    });
    let parts: Vec<String> = [text, html].into_iter().flatten().filter(|p| !p.trim().is_empty()).collect();
    (!parts.is_empty()).then(|| parts.join("\n"))
}

/// The clipboard's text and, for a copied part of a web page, its HTML, whose links' addresses the text may lack
/// (§5.4); none when it holds neither.
fn clipboard_text_and_html() -> Option<crate::work::Copied> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    let text = clipboard.get_text().ok();
    let html = clipboard.get().html().ok();
    (text.is_some() || html.is_some()).then(|| crate::work::Copied { text: text.unwrap_or_default(), html: html.unwrap_or_default() })
}

/// How often Monitor the clipboard reads it.
const WATCH_EVERY: Duration = Duration::from_millis(500);

/// Opens a file with its app.
pub fn open_path(path: &std::path::Path) {
    let _ = open::that_detached(path);
}

/// Shows a file in Finder, File Explorer or the desktop's file manager.
pub fn reveal(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(path).spawn();
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", path.display())).spawn();
    #[cfg(not(any(target_os = "macos", windows)))]
    if let Some(folder) = path.parent() {
        let _ = open::that_detached(folder);
    }
}

fn filter_hover(f: Filter) -> &'static str {
    match f {
        Filter::All => t::FILTER_ALL_HOVER(),
        Filter::Downloading => t::FILTER_DOWNLOADING_HOVER(),
        Filter::Paused => t::FILTER_PAUSED_HOVER(),
        Filter::Finished => t::FILTER_FINISHED_HOVER(),
        Filter::Unfinished => t::FILTER_UNFINISHED_HOVER(),
    }
}

/// A status filter's name in the sidebar, in the language in use.
fn filter_name(f: Filter) -> &'static str {
    crate::text::interned(f.key())
}

/// A kind of file's name in the sidebar, in the language in use.
fn category_icon(id: &Category) -> Icon {
    match id {
        Category::Builtin(b) => Icon::of_kind(b.kind()),
        Category::Own(_) => Icon::Tag,
        Category::Other => Icon::Other,
    }
}

/// "mp3, flac and wav": a few of a list, the rest as "…".
fn some_of(items: &[String]) -> String {
    const SHOWN: usize = 6;
    match items {
        [] => String::new(),
        [one] => one.clone(),
        _ if items.len() > SHOWN => format!("{}…", items[..SHOWN].join(", ")),
        [rest @ .., last] => fill(t::CATEGORY_AND(), &[("list", &rest.join(", ")), ("last", last)]),
    }
}

/// What a category takes, and where its files go while S31 is on (P12): "Courses: downloads from learn.example.edu
/// and courses.example.org, whatever their type, in ~/Courses".
fn category_hover(categories: &Categories, id: &Category, save_to: &std::path::Path) -> String {
    let Some(c) = categories.get(id) else { return t::CATEGORY_OTHER().to_string() };
    let name = c.name();
    let (sites, types) = (some_of(&c.sites), some_of(&c.types));
    let what = match (sites.is_empty(), types.is_empty()) {
        (false, false) => fill(t::CATEGORY_SITES_AND_TYPES(), &[("name", &name), ("sites", &sites), ("types", &types)]),
        (false, true) => fill(t::CATEGORY_SITES(), &[("name", &name), ("sites", &sites)]),
        (true, false) => fill(t::CATEGORY_TYPES(), &[("name", &name), ("types", &types)]),
        (true, true) => return fill(t::CATEGORY_EMPTY(), &[("name", &name)]),
    };
    if !categories.move_finished {
        return what;
    }
    let folder = list::tilde(&c.folder(save_to), list::home().as_deref());
    fill(t::CATEGORY_IN(), &[("what", &what), ("folder", &folder)])
}

/// What a category's menu asked for.
enum CategoryMenu {
    Show(std::path::PathBuf),
    Edit(Category),
    New,
}

/// A category's right-click menu (P13): Show in Finder (its folder; dimmed while S31 is off), Edit Category…, a
/// separator and New Category….
fn category_menu(ui: &mut Ui, categories: &Categories, id: &Category, system: System, save_to: &std::path::Path) -> Option<CategoryMenu> {
    let mut chosen = None;
    let folder = categories.get(id).map(|c| c.folder(save_to)).unwrap_or_else(|| save_to.to_path_buf());
    let show = if system == System::Mac { t::SHOW_IN_FINDER() } else { t::SHOW_IN_FOLDER() };
    let shown = list::tilde(&folder, list::home().as_deref());
    let on = categories.move_finished || *id == Category::Other;
    let hover = if on { fill(t::CATEGORY_SHOW_HOVER(), &[("show", show), ("folder", &shown)]) } else { fill(t::CATEGORY_SHOW_OFF(), &[("show", show)]) };
    if ui.add_enabled(on, egui::Button::new(show)).on_hover_text(&hover).on_disabled_hover_text(&hover).clicked() {
        chosen = Some(CategoryMenu::Show(folder));
    }
    let editable = *id != Category::Other;
    let name = id.name();
    let hover = if editable { fill(t::CATEGORY_EDIT_HOVER(), &[("name", &name)]) } else { t::CATEGORY_EDIT_OTHER().to_string() };
    if ui.add_enabled(editable, egui::Button::new(t::CATEGORY_EDIT())).on_hover_text(&hover).on_disabled_hover_text(&hover).clicked() {
        chosen = Some(CategoryMenu::Edit(id.clone()));
    }
    ui.separator();
    if ui.button(t::CATEGORY_NEW()).on_hover_text(t::CATEGORY_NEW_HOVER()).clicked() {
        chosen = Some(CategoryMenu::New);
    }
    chosen
}

/// A framed icon button of the header row.
/// A framed icon button of the header row; while `on` (the find bar open, Keep on Top on) its glyph is in the accent
/// colour, as a Mac toolbar shows a toggled item.
fn icon_button(ui: &mut Ui, icon: Icon, enabled: bool, on: bool) -> egui::Response {
    let accent = theme::accent_glyph(ui.visuals().dark_mode);
    let atom = Atom::paint(vec2(18.0, 18.0), move |ui, a| icons::paint(ui.painter(), a.rect, 17.0, icon, if on { accent } else { a.fallback_text_color }));
    ui.add_enabled(enabled, Button::new(atom).min_size(vec2(34.0, 28.0)))
}

/// A menu's look: the item under the pointer (and an open submenu's) in the accent colour with white words, rows a
/// little shorter than buttons (macOS menus).
pub fn menu_style(ui: &mut Ui) {
    let accent = theme::accent(ui.visuals().dark_mode);
    let v = ui.visuals_mut();
    for w in [&mut v.widgets.hovered, &mut v.widgets.open, &mut v.widgets.active] {
        w.weak_bg_fill = accent;
        w.bg_fill = accent;
        w.fg_stroke = Stroke::new(1.0, egui::Color32::WHITE);
    }
    let s = ui.spacing_mut();
    s.button_padding.y = 2.0;
    s.interact_size.y = 22.0;
    s.item_spacing.y = 2.0;
}

/// A header row button for a command, dimmed when it can't act, its hover text then saying why.
#[allow(clippy::too_many_arguments)]
fn tool(ui: &mut Ui, icon: Icon, name: &str, c: Command, f: &Facts, s: System, on: bool, command: &mut Option<Command>) {
    let why = c.why_not(f);
    let response = icon_button(ui, icon, why.is_none(), on);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, why.is_none(), on, name));
    let hover = c.hover_with_key(s);
    let disabled = why.map(|w| fill(t::WITH_WHY(), &[("hover", &hover), ("why", w)])).unwrap_or_else(|| hover.clone());
    if response.on_hover_text(hover).on_disabled_hover_text(disabled).clicked() {
        *command = Some(c);
    }
}

/// A footer button: link-coloured words with no frame, as Undo.
fn footer_button(ui: &mut Ui, words: &str) -> egui::Response {
    ui.add(Button::new(RichText::new(words).color(ui.visuals().hyperlink_color)).frame(false))
}

fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(5.0, 20.0), Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), Stroke::new(1.0, theme::of(ui).separator));
}

fn submenu<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> egui::Response {
    ui.menu_button(title, |ui| {
        menu_style(ui);
        add(ui)
    })
    .response
}

/// A menu item: its name and key; dimmed when it can't act, its hover text then saying why. `custom` gives
/// another name, and a tick (shown or not) for items that are on or off.
fn menu_item(ui: &mut Ui, c: Command, f: &Facts, s: System, custom: Option<(&str, Option<bool>)>, command: &mut Option<Command>) {
    menu_item_hover(ui, c, f, s, custom, None, command);
}

fn menu_item_hover(ui: &mut Ui, c: Command, f: &Facts, s: System, custom: Option<(&str, Option<bool>)>, hover: Option<String>, command: &mut Option<Command>) {
    let (label, tick) = custom.unwrap_or((c.label(s), None));
    let button = match tick {
        Some(on) => {
            let mark = Atom::paint(vec2(12.0, 12.0), move |ui, a| {
                if on {
                    let p = a.rect.center();
                    ui.painter().line(vec![p + vec2(-4.5, 0.0), p + vec2(-1.5, 3.5), p + vec2(4.5, -4.0)], Stroke::new(1.6, a.fallback_text_color));
                }
            });
            Button::new((mark, label))
        }
        None => Button::new(label),
    };
    let why = c.why_not(f);
    // An item without a key gets no shortcut text, or its accessible name would end in a space.
    let key = c.key_text(s);
    let button = if key.is_empty() { button } else { button.shortcut_text(key) };
    let response = ui.add_enabled(why.is_none(), button);
    if let Some(on) = tick {
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, why.is_none(), on, label));
    }
    let hover = hover.unwrap_or_else(|| c.hover_with_key(s));
    let disabled = why.map(|w| fill(t::WITH_WHY(), &[("hover", &hover), ("why", w)])).unwrap_or_else(|| hover.clone());
    // In the ☰ menu its hover text wraps to its menu's width (the items fill it), so it never spreads over the menu
    // beside it. A context menu has none beside it, and wrapped there its hover grows down over the rows below.
    let ctx = ui.ctx().clone();
    let wide = ctx.global_style().spacing.tooltip_width;
    let narrow = WRAP_HOVERS.get() && response.contains_pointer();
    if narrow {
        ctx.global_style_mut(|style| style.spacing.tooltip_width = response.rect.width().clamp(MENU_HOVER_MIN, wide));
    }
    let clicked = hover_beside_menu(ui, response, &hover, &disabled).clicked();
    if narrow {
        ctx.global_style_mut(|style| style.spacing.tooltip_width = wide);
    }
    if clicked {
        *command = Some(c);
    }
}

/// A menu item's hover text beside its menu, level with the item: right of a context menu, left of the ☰ menu's
/// (it's at the window's right edge), the other side where there's no room; never over the menu's own items (main-torrent.png). Read aloud as `on_hover_text`'s is.
fn hover_beside_menu(ui: &Ui, response: egui::Response, hover: &str, disabled: &str) -> egui::Response {
    if response.ctx.has_accesskit_node(response.id) {
        response.ctx.accesskit_node_builder(response.id, |node| {
            if node.description().is_none() {
                node.set_description(hover);
            }
        });
    }
    let (tooltip, text) = if response.enabled() { (egui::Tooltip::for_enabled(&response), hover) } else { (egui::Tooltip::for_disabled(&response), disabled) };
    // The menu's frame, at the item's height.
    let margin = ui.style().spacing.menu_margin;
    let across = ui.max_rect().x_range().expand(f32::from(margin.left.max(margin.right)));
    let anchor = egui::Rect::from_x_y_ranges(across, response.rect.y_range());
    let mut tooltip = tooltip;
    // The ☰ menu sits at the window's right edge and opens its submenus to its left: its hovers go left first.
    let (first, other) = if WRAP_HOVERS.get() { (egui::RectAlign::LEFT_START, &[egui::RectAlign::RIGHT_START]) } else { (egui::RectAlign::RIGHT_START, &[egui::RectAlign::LEFT_START]) };
    tooltip.popup = tooltip.popup.anchor(anchor).align(first).align_alternatives(other);
    tooltip.show(|ui| {
        ui.set_max_width(ui.spacing().tooltip_width);
        ui.add(egui::Label::new(text));
    });
    response
}

thread_local! {
    /// The ☰ menu is being drawn: its items' hover texts wrap to their menu.
    static WRAP_HOVERS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Sets `WRAP_HOVERS` while the ☰ menu draws, and clears it when dropped.
struct WrapHovers;

impl WrapHovers {
    fn on() -> WrapHovers {
        WRAP_HOVERS.set(true);
        WrapHovers
    }
}

impl Drop for WrapHovers {
    fn drop(&mut self) {
        WRAP_HOVERS.set(false);
    }
}

/// The narrowest a menu item's hover text wraps to, so a short menu's still reads in a few lines.
const MENU_HOVER_MIN: f32 = 180.0;

/// Where a dragged title would go for a pointer at `x`: the line's place, and the column it would go before (None:
/// after the last).
fn drop_place(titles: &[(Column, egui::Rect)], x: f32) -> (f32, Option<Column>) {
    for (c, r) in titles {
        if x < r.center().x {
            return (r.left(), Some(*c));
        }
    }
    (titles.last().map_or(x, |(_, r)| r.right()), None)
}

/// The context menu of the selected downloads (§4.1, as the Mac builds it): Rename and Move To only for one finished
/// download, Note for one, Connections only while none is finished; the rest dimmed when they don't apply.
fn context_menu(ui: &mut Ui, f: &Facts, s: System, engine: &dyn Engine, command: &mut Option<Command>) {
    menu_style(ui);
    ui.set_min_width(220.0);
    let rows = f.selected;
    let item = |ui: &mut Ui, c: Command, command: &mut Option<Command>| menu_item(ui, c, f, s, None, command);
    item(ui, Command::Open, command);
    submenu(ui, t::OPEN_WITH(), |ui| {
        let path = rows.first().and_then(|r| r.path.as_ref()).filter(|_| Command::OpenWith.enabled(f));
        let Some(path) = path else {
            ui.add_enabled(false, Button::new(t::NO_FILE_YET()));
            return;
        };
        // The system's apps for the file, the default first and marked; then its own chooser where it has one.
        let apps = crate::open_with::apps(path);
        for (n, app) in apps.iter().enumerate() {
            if ui.button(app.label()).on_hover_text(fill(t::OPEN_WITH_APP_HOVER(), &[("app", &app.name)])).clicked() {
                *command = Some(Command::OpenWithApp(n as u8));
            }
        }
        if crate::open_with::has_chooser(&apps) {
            if !apps.is_empty() {
                ui.separator();
            }
            item(ui, Command::OpenWith, command);
        } else if apps.is_empty() {
            ui.add_enabled(false, Button::new(t::NO_APPS()));
        }
    })
    .on_hover_text(t::OPEN_WITH_HOVER());
    item(ui, Command::ShowInFolder, command);
    // Only for finished archives (§20).
    if rows.iter().any(|r| engine.can_unpack(r.id)) {
        item(ui, Command::Unpack, command);
    }
    // Dimmed, their hover text saying why, when they don't apply (§4.1).
    item(ui, Command::Rename, command);
    item(ui, Command::MoveTo, command);
    item(ui, Command::Note, command);
    ui.separator();
    // One torrent: no mirrors or connections of its own (§19 of Part I). While it shares, Stop Sharing takes the place
    // of Resume and Pause (main-torrent.png), its hover naming the ratio the row will read (P19).
    let torrent = match rows {
        [r] => engine.torrent(r.id),
        _ => None,
    };
    if let Some(ratio) = torrent.as_ref().filter(|t| t.sharing).map(|t| t.ratio) {
        let hover = fill(t::STOP_SHARING_HOVER(), &[("ratio", &format!("{ratio:.1}"))]);
        menu_item_hover(ui, Command::StopSharing, f, s, None, Some(hover), command);
    } else {
        item(ui, Command::Resume, command);
        item(ui, Command::Pause, command);
    }
    item(ui, Command::Restart, command);
    if torrent.is_none() {
        ui.separator();
        item(ui, Command::AddMirror, command);
    }
    if torrent.is_none() && !rows.iter().any(|r| r.status == Status::Finished) {
        submenu(ui, t::CONNECTIONS(), |ui| {
            item(ui, Command::AddConnection, command);
            item(ui, Command::RemoveConnection, command);
            if let [r] = rows {
                ui.separator();
                let in_use = fill(t::CONNECTIONS_IN_USE(), &[("active", &r.active_connections.to_string()), ("allowed", &r.allowed_connections.to_string())]);
                ui.add_enabled(false, Button::new(in_use));
                for line in &r.live {
                    ui.add_enabled(false, Button::new(line.as_str()));
                }
            }
        })
        .on_hover_text(t::CONNECTIONS_HOVER());
    }
    ui.separator();
    item(ui, Command::CopyLink, command);
    item(ui, Command::Properties, command);
    ui.separator();
    menu_item(ui, Command::DeleteSelected, f, s, Some((t::DELETE_ASK(), None)), command);
}

/// One line of the sidebar: a filter (with its disclosure triangle) or a file type under it. Returns the line's
/// response and the triangle's.
#[allow(clippy::too_many_arguments)]
fn sidebar_row(ui: &mut Ui, icon: Icon, title: &str, count: usize, on: bool, indent: f32, open: Option<bool>, palette: theme::Palette) -> (egui::Response, Option<egui::Response>) {
    let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    let painter = ui.painter();
    if on {
        painter.rect_filled(rect, 6.0, theme::selected_row(ui.visuals()));
    } else if row.hovered() {
        painter.rect_filled(rect, 6.0, palette.capsule);
    }
    let (quiet, count_ink) = sidebar_inks(on || row.hovered(), count, ui.visuals().text_color(), palette.secondary);
    let mut x = rect.left() + 4.0 + indent;
    let mut chevron = None;
    if let Some(open) = open {
        let area = egui::Rect::from_center_size(egui::pos2(x + 8.0, rect.center().y), vec2(18.0, 22.0));
        let response = ui.interact(area, row.id.with("groups"), Sense::click());
        icons::paint(ui.painter(), area, 11.0, if open { Icon::ChevronDown } else { Icon::ChevronRight }, palette.secondary);
        chevron = Some(response);
        x += 20.0;
    } else {
        x += 20.0;
    }
    let icon_rect = egui::Rect::from_center_size(egui::pos2(x + 9.0, rect.center().y), vec2(18.0, 18.0));
    icons::paint(ui.painter(), icon_rect, 15.0, icon, quiet);
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.painter().text(egui::pos2(x + 26.0, rect.center().y), egui::Align2::LEFT_CENTER, title, font.clone(), quiet);
    ui.painter().text(egui::pos2(rect.right() - 8.0, rect.center().y), egui::Align2::RIGHT_CENTER, count.to_string(), font, count_ink);
    (row, chevron)
}

/// A sidebar row's colours: its icon and title, then its count. An empty row and every count are grey, but on a
/// selected or hovered row's tint the grey falls under the 4.5:1 small text needs, so there they take the label's.
fn sidebar_inks(lit: bool, count: usize, label: egui::Color32, secondary: egui::Color32) -> (egui::Color32, egui::Color32) {
    if lit { (label, label) } else { (if count == 0 { secondary } else { label }, secondary) }
}

/// L1: the file type's icon, the name, and under it while unfinished a thin bar of how much is in; while an archive
/// unpacks, how much of it was read (P20).
fn name_cell(ui: &mut Ui, r: &Row, many_files: bool, segments: &[hd_core::segments::Segment], unpack: Option<u8>, palette: theme::Palette) {
    let rect = ui.available_rect_before_wrap();
    let (icon_rect, _) = ui.allocate_exact_size(vec2(20.0, 18.0), Sense::hover());
    // A torrent of several files is a folder (P18).
    let icon = if many_files { Icon::Folder } else { Icon::of_kind(r.kind) };
    icons::paint(ui.painter(), icon_rect, 15.0, icon, palette.secondary);
    let name = |ui: &mut Ui| {
        let label = ui.add(egui::Label::new(&r.name).truncate());
        label.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, fill(t::ROW_LABEL(), &[("name", &r.name), ("status", &r.status_text)])));
        label.on_hover_text(&r.url);
    };
    if !list::shows_bar(r) && unpack.is_none() {
        // Centred in the row, as the other columns' words are.
        name(ui);
        return;
    }
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.add_space(4.0);
        name(ui);
        let width = (rect.right() - ui.cursor().left() - 8.0).max(20.0);
        let (track, response) = ui.allocate_exact_size(vec2(width, 4.0), Sense::hover());
        let colors = crate::segments_bar::Colors::of(ui);
        if let Some(percent) = unpack {
            let radius = (track.height() / 2.0).min(4.0);
            ui.painter().rect_filled(track, radius, colors.track);
            let read = egui::Rect::from_x_y_ranges(track.left()..=track.left() + track.width() * f32::from(percent.min(100)) / 100.0, track.y_range());
            ui.painter().rect_filled(read, radius, colors.working);
            response.on_hover_text(&r.status_text);
        } else {
            crate::segments_bar::paint(ui.painter(), track, r, segments, colors);
            response.on_hover_text(list::bar_hover(r));
        }
    });
}

/// The download a drag is over, while a drop there would add mirrors: its row in the accent's tint, outlined, and
/// right of its name (`name_right`) `said` in place of its other cells (layout.md `main-drop`).
fn mirror_highlight(ui: &Ui, rect: egui::Rect, name_right: Option<f32>, said: &str) {
    let accent = theme::accent(ui.visuals().dark_mode);
    let left = name_right.filter(|x| *x > rect.left() && *x < rect.right() - 60.0).unwrap_or(rect.left()) + 4.0;
    let cells = egui::Rect::from_min_max(egui::pos2(left, rect.top() + 2.0), egui::pos2(rect.right() - 2.0, rect.bottom() - 2.0));
    // An area of its own over the list, so the words are a label a screen reader reads.
    egui::Area::new(Id::new("hdm-drop-row"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            // One tone over the whole row: the list leaves the cells right of Name empty in this row, so nothing
            // under the tint differs from the Name cell.
            ui.painter().rect_filled(rect, 4.0, accent.gamma_multiply(0.18));
            ui.painter().rect_stroke(rect.shrink(1.0), 4.0, Stroke::new(2.0, accent), egui::StrokeKind::Inside);
            // The words in the strongest text colour: the accent on its own tint reads at about 2:1 in dark mode.
            let words = ui.visuals().strong_text_color();
            ui.put(cells, egui::Label::new(theme::bold(RichText::new(said)).color(words)).truncate());
        });
}

/// Dims a window and says what a drop does, while links or files are dragged over the app (§5.4). Every window of
/// the app takes drops, so each of its own system windows shows it too.
pub(crate) fn drop_overlay(ui: &Ui, said: &str) {
    let rect = ui.ctx().content_rect();
    let dark = ui.visuals().dark_mode;
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("hdm-drop")));
    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(if dark { 110 } else { 45 }));
    let card = egui::Rect::from_center_size(rect.center(), vec2(330.0, 116.0));
    let accent = theme::accent(dark);
    painter.rect_filled(card, 12.0, ui.visuals().window_fill);
    let edge = card.shrink(1.0);
    let r = 12.0;
    let dashes = |a: egui::Pos2, b: egui::Pos2| painter.extend(egui::Shape::dashed_line(&[a, b], Stroke::new(1.5, accent), 6.0, 4.0));
    dashes(edge.left_top() + vec2(r, 0.0), edge.right_top() - vec2(r, 0.0));
    dashes(edge.left_bottom() + vec2(r, 0.0), edge.right_bottom() - vec2(r, 0.0));
    dashes(edge.left_top() + vec2(0.0, r), edge.left_bottom() - vec2(0.0, r));
    dashes(edge.right_top() + vec2(0.0, r), edge.right_bottom() - vec2(0.0, r));
    for (c, a0) in [(edge.left_top() + vec2(r, r), 180.0_f32), (edge.right_top() + vec2(-r, r), 270.0), (edge.right_bottom() - vec2(r, r), 0.0), (edge.left_bottom() + vec2(r, -r), 90.0)] {
        let arc: Vec<egui::Pos2> = (0..=8).map(|i| {
            let a = (a0 + i as f32 * 90.0 / 8.0).to_radians();
            c + vec2(a.cos(), a.sin()) * r
        }).collect();
        painter.add(egui::Shape::line(arc, Stroke::new(1.5, accent)));
    }
    let arrow = card.center() - vec2(0.0, 22.0);
    painter.line_segment([arrow - vec2(0.0, 8.0), arrow + vec2(0.0, 8.0)], Stroke::new(1.8, accent));
    painter.line(vec![arrow + vec2(-5.0, 3.0), arrow + vec2(0.0, 8.0), arrow + vec2(5.0, 3.0)], Stroke::new(1.8, accent));
    let words = egui::WidgetText::from(theme::bold(RichText::new(said).size(22.0)))
        .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
    painter.galley(card.center() + vec2(-words.size().x / 2.0, 2.0), words, ui.visuals().strong_text_color());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selected_or_hovered_rows_count_and_empty_title_take_the_labels_colour() {
        let (label, grey) = (egui::Color32::WHITE, egui::Color32::GRAY);
        assert_eq!(sidebar_inks(false, 3, label, grey), (label, grey));
        assert_eq!(sidebar_inks(false, 0, label, grey), (grey, grey));
        assert_eq!(sidebar_inks(true, 3, label, grey), (label, label));
        assert_eq!(sidebar_inks(true, 0, label, grey), (label, label));
    }
}
