//! Settings (design/desktop/pelican-features, settings-*.png; layout.md "Settings"): one window of eight pages chosen
//! in a segmented row, each change applied at once, no OK. The window is as tall as the page shown.

mod categories;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui::{Align, Layout, RichText, Ui, vec2};
use hd_core::dns::SecureDns;
use hd_core::manager::Manager;
use hd_core::schedule::{RETRY_TIMES, RETRY_WAITS, WhenDone};
use hd_core::settings::{Settings, TakeoverMode, WhenFileExists};
use hd_core::torrent::AfterFinish;
use hd_core::unpack::Then;

use crate::text::{fill, interned, settings as t, text, text_with};
use crate::{theme, widgets};

/// The width the mockups draw, and the tallest page's height (Queue), so the window opened at any page fits it.
pub const SIZE: egui::Vec2 = vec2(680.0, 560.0);
const LABEL: f32 = 170.0;
/// Secure DNS's address field: as wide as the rows' controls reach (to Server limits' Forget), for a long address.
const DNS_FIELD: f32 = 312.0;
/// aria2's Address and Secret token fields: one width, so both Copy buttons line up (gd3-features P23, P24).
const ARIA2_FIELD: f32 = 260.0;
/// The window's least height, under every page's own.
pub const MIN_HEIGHT: f32 = 120.0;
const SUMMARY_COLUMN: f32 = 220.0;
const TICK_COLUMN: f32 = 150.0;
/// The sites list's box: its width and the height of the rows it shows without scrolling.
const SITES_WIDTH: f32 = 340.0;
const SITES_HEIGHT: f32 = 100.0;

/// Every row's label on every page, for the one label column.
fn labels() -> Vec<&'static str> {
    vec![
        t::START(), t::NOTIFICATIONS(), t::CLIPBOARD(), t::SPEED_PLACE(), t::UPDATES(), t::SAVE_TO(), t::WHEN_EXISTS(), t::PER_DOWNLOAD(), t::PER_SERVER(),
        t::SPEED_LIMIT(), t::RETRIES(), t::SERVER_LIMITS(), t::SECURE_DNS(), t::AT_ONCE(), t::ON(), t::WHEN_DONE(), t::RETRY_UP_TO(), t::RETRY_WAIT(),
        t::QUALITY(), t::SOUND(), t::SUBTITLES(), t::TAKE_OVER(), t::FILE_TYPES(), t::FROM_BROWSERS(), t::EXTENSION(), t::AFTER_FINISH(), t::UPLOAD_LIMIT(),
        interned("desktop.language.label"),
        t::ARIA2_PORT(), t::ARIA2_ADDRESS(), t::ARIA2_TOKEN(),
        t::CATEGORIES_FOLDERS(),
    ]
}

fn exists() -> [(&'static str, WhenFileExists); 4] {
    [
        (t::EXISTS_ASK(), WhenFileExists::Ask),
        (t::EXISTS_KEEP_BOTH(), WhenFileExists::KeepBoth),
        (t::EXISTS_SKIP(), WhenFileExists::Skip),
        (t::EXISTS_REPLACE(), WhenFileExists::Replace),
    ]
}

fn done() -> [(&'static str, WhenDone); 4] {
    [(t::DONE_NOTHING(), WhenDone::Nothing), (t::DONE_QUIT(), WhenDone::Quit), (t::DONE_SLEEP(), WhenDone::Sleep), (t::DONE_SHUT_DOWN(), WhenDone::ShutDown)]
}

fn after() -> [(&'static str, &'static str, AfterFinish); 3] {
    [
        (t::AFTER_STOP(), t::AFTER_STOP_HOVER(), AfterFinish::StopAtOnce),
        (t::AFTER_SHARE_RATIO(), t::AFTER_SHARE_RATIO_HOVER(), AfterFinish::ShareToRatio),
        (t::AFTER_UNTIL_STOPPED(), t::AFTER_UNTIL_STOPPED_HOVER(), AfterFinish::ShareUntilStopped),
    ]
}

fn takeover() -> [(&'static str, TakeoverMode); 2] {
    [(t::ALL_EXCEPT(), TakeoverMode::AllExcept), (t::ONLY_THESE(), TakeoverMode::Only)]
}

fn types_mode() -> [(&'static str, TakeoverMode); 2] {
    [(t::ALL_TYPES_EXCEPT(), TakeoverMode::AllExcept), (t::ONLY_THESE_TYPES(), TakeoverMode::Only)]
}

/// A speed limit as its row edits it: ticked or not, the number typed and its unit.
struct LimitEdit {
    on: bool,
    text: String,
    mb: bool,
}

/// The words of a limit row's controls.
struct LimitWords {
    tick_hover: &'static str,
    field: &'static str,
    field_hover: &'static str,
    unit: &'static str,
    unit_hover: &'static str,
}

impl LimitEdit {
    fn new(limit: Option<u64>) -> LimitEdit {
        match limit {
            Some(l) => {
                let mb = l >= 1_000_000 && l % 100_000 == 0;
                let v = l as f64 / if mb { 1_000_000.0 } else { 1_000.0 };
                LimitEdit { on: true, text: format!("{v}"), mb }
            }
            None => LimitEdit { on: false, text: "500".into(), mb: false },
        }
    }

    /// Limit to, the number and KB/s or MB/s; `limit` follows them (bytes a second, None for no limit).
    fn show(&mut self, ui: &mut Ui, id: &str, words: &LimitWords, limit: &mut Option<u64>) {
        let mut changed = ui.add(widgets::Tick::new(&mut self.on, t::LIMIT_TO())).on_hover_text(words.tick_hover).changed();
        ui.add_enabled_ui(self.on, |ui| {
            let edit = egui::TextEdit::singleline(&mut self.text).desired_width(60.0);
            changed |= widgets::field(ui, edit, words.field).on_hover_text(words.field_hover).changed();
            let mut unit = self.mb as usize;
            if combo(ui, id, words.unit, words.unit_hover, &mut unit, &[t::KB().into(), t::MB().into()], 70.0) {
                self.mb = unit == 1;
                changed = true;
            }
        });
        if changed {
            let value: Option<f64> = self.text.trim().replace(',', ".").parse().ok().filter(|v: &f64| *v > 0.0);
            match (self.on, value) {
                (false, _) => *limit = None,
                (true, Some(v)) => *limit = Some((v * if self.mb { 1_000_000.0 } else { 1_000.0 }) as u64),
                (true, None) => {}
            }
        }
    }
}

/// The two lists of Take over downloads: sites (S18) and file types (S22).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Which {
    Sites,
    Types,
}

/// The words and rules of one of the two lists.
struct ListWords {
    salt: &'static str,
    empty_all: &'static str,
    empty_only: &'static str,
    field: &'static str,
    row_hover: &'static str,
    add: &'static str,
    add_hover: &'static str,
    remove: &'static str,
    remove_hover: &'static str,
    help: &'static str,
    bad: &'static str,
}

impl Which {
    fn words(self) -> ListWords {
        match self {
            Which::Sites => ListWords {
                salt: "sites",
                empty_all: t::NO_SITES_ALL(),
                empty_only: t::NO_SITES_ONLY(),
                field: t::SITE_FIELD(),
                row_hover: t::SITE_HOVER(),
                add: t::ADD_SITE(),
                add_hover: t::ADD_SITE_HOVER(),
                remove: t::REMOVE_SITE(),
                remove_hover: t::REMOVE_SITE_HOVER(),
                help: t::SITES_HELP(),
                bad: t::NOT_A_SITE(),
            },
            Which::Types => ListWords {
                salt: "types",
                empty_all: t::NO_TYPES_ALL(),
                empty_only: t::NO_TYPES_ONLY(),
                field: t::TYPE_FIELD(),
                row_hover: t::TYPE_HOVER(),
                add: t::ADD_TYPE(),
                add_hover: t::ADD_TYPE_HOVER(),
                remove: t::REMOVE_TYPE(),
                remove_hover: t::REMOVE_TYPE_HOVER(),
                help: t::TYPES_HELP(),
                bad: t::NOT_A_TYPE(),
            },
        }
    }

    /// Whether typed text can be kept: a site, or one file type or several.
    fn fits(self, text: &str) -> bool {
        match self {
            Which::Sites => is_site(text),
            Which::Types => {
                let types = hd_core::settings::file_types(text);
                !types.is_empty() && types.iter().all(|t| hd_core::settings::is_file_type(t))
            }
        }
    }
}

/// Settings' pages, in the order of their row (P1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Downloads,
    Categories,
    Connections,
    Queue,
    Streams,
    Browser,
    Torrents,
}

impl Page {
    pub const ALL: [Page; 8] =
        [Page::General, Page::Downloads, Page::Categories, Page::Connections, Page::Queue, Page::Streams, Page::Browser, Page::Torrents];

    pub fn title(self) -> &'static str {
        match self {
            Page::General => t::PAGE_GENERAL(),
            Page::Downloads => t::PAGE_DOWNLOADS(),
            Page::Categories => t::PAGE_CATEGORIES(),
            Page::Connections => t::PAGE_CONNECTIONS(),
            Page::Queue => t::PAGE_QUEUE(),
            Page::Streams => t::PAGE_STREAMS(),
            Page::Browser => t::PAGE_BROWSER(),
            Page::Torrents => t::PAGE_TORRENTS(),
        }
    }

    fn hover(self) -> &'static str {
        match self {
            Page::General => t::PAGE_GENERAL_HOVER(),
            Page::Downloads => t::PAGE_DOWNLOADS_HOVER(),
            Page::Categories => t::PAGE_CATEGORIES_HOVER(),
            Page::Connections => t::PAGE_CONNECTIONS_HOVER(),
            Page::Queue => t::PAGE_QUEUE_HOVER(),
            Page::Streams => t::PAGE_STREAMS_HOVER(),
            Page::Browser => t::PAGE_BROWSER_HOVER(),
            Page::Torrents => t::PAGE_TORRENTS_HOVER(),
        }
    }
}

/// Open at login as Settings sees it: whether this copy may (not a test copy), what the system has, and how to change
/// it. The tests give their own, so no test ever writes a real login entry.
pub struct Login {
    pub allowed: bool,
    pub on: bool,
    pub set: fn(bool) -> Result<(), String>,
}

impl Login {
    /// This copy's, read from the system each time Settings opens (an entry turned off in the system's settings shows off).
    pub fn system() -> Login {
        use crate::desktop_native::login;
        Login { allowed: login::allowed(), on: login::opens_at_login(), set: login::set_open_at_login }
    }
}

/// A site or file type being typed in its list: its row (one past the last for a new one) and its text.
struct Editing {
    which: Which,
    row: usize,
    text: String,
    /// Focused once, when it starts.
    focused: bool,
}

pub struct SettingsWindow {
    manager: Manager,
    data_dir: PathBuf,
    pub s: Settings,
    pub page: Page,
    limit: LimitEdit,
    upload: LimitEdit,
    start_text: String,
    stop_text: String,
    login: Login,
    /// Open at login's answer, from the thread that changes it (the Flatpak's portal may ask first).
    login_answer: Arc<Mutex<Option<Result<bool, String>>>>,
    login_busy: bool,
    /// The selected row of the sites or file types list, and the row being typed.
    selected: Option<(Which, usize)>,
    editing: Option<Editing>,
    /// Check Now was pressed: the main window takes it (`take_check_now`) and asks GitHub.
    check_now: bool,
    /// Set by the main window each frame: a check is under way, and the newer version found (None: none newer).
    pub checking: bool,
    pub newer: Option<String>,
    /// The last thing that went wrong (the extension folder, open at login), shown under its row.
    pub error: Option<String>,
    /// The page's content height in the last frame, for the window's height.
    content: f32,
    /// How wide the page shown and the page row are, for a language whose words run longer than English's.
    wide: f32,
    /// Secure DNS (S24): Custom… chosen, the address typed, its check's answer from its thread, and why it failed.
    pub dns_custom: bool,
    pub dns_text: String,
    dns_answer: Arc<Mutex<Option<Result<SecureDns, String>>>>,
    pub dns_busy: bool,
    dns_error: Option<String>,
    /// The Language group's alert: Remove's question, or what an import or export did.
    pub language_alert: Option<LanguageAlert>,
    /// Settings ▸ Categories: the category chosen, and its fields as typed.
    categories: categories::CategoriesPage,
    /// aria2's Port as typed (used once Return is pressed or the field is left), and New Token's question.
    pub aria2_port: String,
    pub aria2_asking: bool,
}

/// What the Language group asks or tells, in an alert near the top of Settings.
#[derive(Clone, Debug, PartialEq)]
pub enum LanguageAlert {
    /// Remove pressed for this imported language (code, name).
    Remove(String, String),
    /// A file that wasn't imported, and why.
    Refused { file: String, why: String },
    /// A language imported, with what it left out.
    Imported(hd_core::language::ImportReport),
    /// Something that couldn't be done: the heading and the system's reason.
    Failed { heading: String, why: String },
}

impl SettingsWindow {
    pub fn new(manager: Manager, data_dir: PathBuf) -> SettingsWindow {
        SettingsWindow::with_login(manager, data_dir, Login::system())
    }

    pub fn with_login(manager: Manager, data_dir: PathBuf, login: Login) -> SettingsWindow {
        let mut s = manager.settings();
        s.open_at_login = login.on;
        let time = |m: Option<u32>, fallback: u32| {
            let m = m.unwrap_or(fallback);
            format!("{:02}:{:02}", m / 60, m % 60)
        };
        let dns_custom = matches!(s.dns, SecureDns::Custom(_));
        let aria2_port = s.aria2.port.to_string();
        let dns_text = match &s.dns {
            SecureDns::Custom(address) => address.clone(),
            _ => String::new(),
        };
        SettingsWindow {
            start_text: time(s.schedule.start, 60),
            stop_text: time(s.schedule.stop, 7 * 60),
            manager,
            data_dir,
            page: Page::General,
            limit: LimitEdit::new(s.speed_limit),
            upload: LimitEdit::new(s.torrents.upload_limit),
            s,
            login,
            login_answer: Arc::default(),
            login_busy: false,
            selected: None,
            editing: None,
            check_now: false,
            checking: false,
            newer: None,
            error: None,
            content: 0.0,
            wide: 0.0,
            dns_custom,
            dns_text,
            dns_answer: Arc::default(),
            dns_busy: false,
            dns_error: None,
            language_alert: None,
            categories: categories::CategoriesPage::default(),
            aria2_port,
            aria2_asking: false,
        }
    }

    fn save(&mut self) {
        self.manager.set_settings(self.s.clone());
    }

    /// The list this window changes the settings of.
    pub fn manager(&self) -> &Manager {
        &self.manager
    }

    /// Whether Check Now was pressed since the last call: the main window asks GitHub (its Software Update window).
    pub fn take_check_now(&mut self) -> bool {
        std::mem::take(&mut self.check_now)
    }

    /// The window's size for the page shown: as tall as its content, never shorter than a page's least, and wider than
    /// usual only when a language's words need it.
    pub fn size(&self) -> egui::Vec2 {
        let margins = vec2(40.0, 32.0);
        vec2((self.wide + margins.x).max(SIZE.x).ceil(), (self.content + margins.y).max(MIN_HEIGHT).ceil())
    }

    /// Returns how much taller its content is than the window (0 when it fits).
    pub fn ui(&mut self, ui: &mut Ui) -> f32 {
        self.login_answered();
        self.language_alert(ui.ctx());
        // Software Update notes its checks (when, the ETag, a skipped version) while this window is open: take them,
        // so the line shows the last check and a change here never writes an older record back. Only Check for
        // updates is this window's.
        let live = self.manager.settings().updates;
        self.s.updates = hd_core::settings::Updates { check: self.s.updates.check, ..live };
        // The browsers' extensions answer and flip their Take over downloads switch while this window is open (S23):
        // the list shows them as they are, and a tick here is saved over them at once.
        self.s.takeover.browsers = self.manager.settings().takeover.browsers;
        let before = self.s.clone();
        // One label column for every page, as wide as the widest label on this system, so the controls never move
        // sideways when the page changes.
        let font = egui::TextStyle::Body.resolve(ui.style());
        let widest = ui.fonts_mut(|f| labels().iter().map(|l| f.layout_no_wrap(l.to_string(), font.clone(), egui::Color32::WHITE).size().x).fold(LABEL, f32::max));
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("settings label column"), widest.ceil()));
        let top = ui.cursor().top();
        ui.horizontal(|ui| {
            ui.add_space(((ui.available_width() - page_row_width(ui)) / 2.0).max(0.0));
            page_row(ui, &mut self.page);
        });
        ui.add_space(6.0);
        ui.separator();
        let out = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_space(6.0);
            match self.page {
                Page::General => self.general(ui),
                Page::Downloads => self.downloads(ui),
                Page::Categories => self.categories_page(ui),
                Page::Connections => self.connections(ui),
                Page::Queue => self.queue(ui),
                Page::Streams => self.streams(ui),
                Page::Browser => self.browser(ui),
                Page::Torrents => self.torrents(ui),
            }
        });
        if self.s != before {
            self.save();
        }
        self.content = out.inner_rect.top() - top + out.content_size.y;
        self.wide = page_row_width(ui).max(out.content_size.x);
        (out.content_size.y - out.inner_rect.height()).max(0.0)
    }

    fn general(&mut self, ui: &mut Ui) {
        row(ui, t::START(), |ui| {
            let hover = if self.login.allowed { t::OPEN_AT_LOGIN_HOVER() } else { t::OPEN_AT_LOGIN_TEST_COPY() };
            let mut on = self.s.open_at_login;
            let tick = ui.add_enabled(self.login.allowed && !self.login_busy, widgets::Tick::new(&mut on, t::OPEN_AT_LOGIN()));
            if tick.on_hover_text(hover).on_disabled_hover_text(hover).changed() {
                self.set_login(ui.ctx(), on);
            }
        });
        row(ui, t::NOTIFICATIONS(), |ui| {
            ui.add(widgets::Tick::new(&mut self.s.notify_when_finished, t::NOTIFY())).on_hover_text(t::NOTIFY_HOVER());
        });
        row(ui, t::CLIPBOARD(), |ui| {
            ui.add(widgets::Tick::new(&mut self.s.watch_clipboard, t::WATCH_CLIPBOARD())).on_hover_text(t::WATCH_CLIPBOARD_HOVER());
        });
        row(ui, t::SPEED_PLACE(), |ui| {
            ui.add(widgets::Tick::new(&mut self.s.show_speed, t::SHOW_SPEED())).on_hover_text(t::SHOW_SPEED_HOVER());
        });
        ui.add_space(4.0);
        row(ui, t::UPDATES(), |ui| {
            ui.add(widgets::Tick::new(&mut self.s.updates.check, t::CHECK_UPDATES())).on_hover_text(t::CHECK_UPDATES_HOVER());
            ui.add_space(4.0);
            let button = ui.add_enabled(!self.checking, egui::Button::new(t::CHECK_NOW()).min_size(widgets::BUTTON_SIZE));
            if button.on_hover_text(t::CHECK_NOW_HOVER()).on_disabled_hover_text(t::CHECK_NOW_HOVER()).clicked() {
                self.check_now = true;
            }
            if self.checking {
                ui.add(egui::Spinner::new().size(ui.text_style_height(&egui::TextStyle::Body)));
                widgets::dim(ui, t::CHECKING());
            }
        });
        let line = last_checked(self.s.updates.last_checked, chrono::Local::now(), crate::VERSION, self.newer.as_deref());
        row(ui, "", |ui| {
            ui.label(RichText::new(line).size(11.0).color(theme::of(ui).secondary));
        });
        if let Some(e) = &self.error {
            row(ui, "", |ui| {
                ui.label(RichText::new(e).color(theme::of(ui).danger));
            });
        }
        ui.add_space(4.0);
        self.language(ui);
    }

    /// Language (design/desktop/gd3-features P1–P3): the pop-up with Remove beside it, what the choice gives, how to
    /// translate, then Export and Import.
    fn language(&mut self, ui: &mut Ui) {
        let all = hd_core::language::list(&self.data_dir);
        let find = |code: &str| all.iter().find(|l| l.code.eq_ignore_ascii_case(code));
        let chosen = crate::text::picked(&self.data_dir).and_then(|code| find(&code).cloned());
        let system = crate::text::system_language(&self.data_dir);
        let follow = text_with("desktop.language.follow", &[("language", &find(&system).map(|l| l.name.clone()).unwrap_or(system))]);
        let mut pick: Option<Option<String>> = None;
        row(ui, interned("desktop.language.label"), |ui| {
            let shown = chosen.as_ref().map(|l| l.name.clone()).unwrap_or_else(|| follow.clone());
            let secondary = theme::of(ui).secondary;
            // The pop-up as tall as Remove beside it.
            ui.spacing_mut().interact_size.y = widgets::BUTTON_SIZE.y;
            egui::ComboBox::from_id_salt("language")
                .icon(widgets::chevron)
                .selected_text(shown)
                .width(260.0)
                .show_ui(ui, |ui| {
                    if ui.add(egui::Button::selectable(chosen.is_none(), follow.as_str())).on_hover_text(text("desktop.language.follow.hover")).clicked() {
                        pick = Some(None);
                    }
                    for l in &all {
                        let on = chosen.as_ref().is_some_and(|c| c.code == l.code);
                        let mut item = egui::Button::selectable(on, l.name.as_str());
                        if l.imported {
                            item = item.right_text(RichText::new(text("desktop.language.imported")).color(secondary));
                        }
                        if ui.add(item).clicked() {
                            pick = Some(Some(l.code.clone()));
                        }
                    }
                })
                .response
                .on_hover_text(text("desktop.language.hover"))
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, interned("desktop.language.label").trim_end_matches(':')));
            let imported = chosen.as_ref().filter(|l| l.imported);
            let hover = match imported {
                Some(l) => text_with("desktop.language.remove.hover", &[("language", &l.name)]),
                None => text("desktop.language.remove.dimmed"),
            };
            let remove = ui.add_enabled(imported.is_some(), egui::Button::new(text("desktop.language.remove")).min_size(widgets::BUTTON_SIZE));
            if remove.on_hover_text(&hover).on_disabled_hover_text(&hover).clicked()
                && let Some(l) = imported
            {
                self.language_alert = Some(LanguageAlert::Remove(l.code.clone(), l.name.clone()));
            }
        });
        let line = match &chosen {
            None => text("desktop.language.follow.line"),
            Some(l) if !l.imported => text("languages.builtIn"),
            Some(l) if l.translated >= l.total => text("languages.imported.all"),
            Some(l) => text_with("languages.imported.some", &[("count", &grouped(l.translated as u64)), ("total", &grouped(l.total as u64))]),
        };
        row(ui, "", |ui| {
            ui.label(RichText::new(line).size(11.0).color(theme::of(ui).secondary));
        });
        row(ui, "", |ui| {
            ui.add(egui::Label::new(RichText::new(text("desktop.language.howTo")).size(11.0).color(theme::of(ui).secondary)).wrap());
        });
        // The same gap above the buttons as between the lines above.
        ui.add_space(6.0);
        row(ui, "", |ui| {
            let file = text("desktop.language.export.file");
            let export = ui.add(egui::Button::new(text("desktop.language.export")).min_size(widgets::BUTTON_SIZE));
            if export.on_hover_text(text_with("desktop.language.export.hover", &[("file", &file)])).clicked()
                && let Some(path) = rfd::FileDialog::new().set_title(text("desktop.language.export.title")).set_file_name(&file).save_file()
            {
                self.export_english(&path);
            }
            let import = ui.add(egui::Button::new(text("desktop.language.import")).min_size(widgets::BUTTON_SIZE));
            if import.on_hover_text(text("desktop.language.import.hover")).clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_title(text("desktop.language.import.title"))
                    .add_filter(text("desktop.language.import.filter"), &["json"])
                    .pick_file()
            {
                self.import_language(&path);
            }
        });
        if let Some(code) = pick {
            self.pick_language(code.as_deref());
        }
    }

    /// Speaks `code` (None: follows the system), kept for the next start.
    pub fn pick_language(&mut self, code: Option<&str>) {
        if let Err(e) = crate::text::pick(&self.data_dir, code) {
            let language = code.unwrap_or_default().to_string();
            self.language_alert = Some(LanguageAlert::Failed { heading: text_with("desktop.language.pickFailed", &[("language", &language)]), why: e.to_string() });
        }
    }

    /// Export English Language File: the whole English file, as the app has it, to `path`.
    pub fn export_english(&mut self, path: &std::path::Path) {
        if let Err(e) = std::fs::write(path, hd_core::language::ENGLISH_FILE) {
            self.language_alert = Some(LanguageAlert::Failed { heading: text("desktop.language.export.failed"), why: e.to_string() });
        }
    }

    /// Import Language File: checks `path` and adds its language, then speaks it; the alert says what it left out.
    pub fn import_language(&mut self, path: &std::path::Path) {
        let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let json = match std::fs::read_to_string(path) {
            Ok(json) => json,
            Err(e) => {
                let why = text_with("desktop.language.import.unreadable", &[("error", &e.to_string())]);
                self.language_alert = Some(LanguageAlert::Refused { file, why });
                return;
            }
        };
        match hd_core::language::import(&self.data_dir, &json) {
            Ok(report) => {
                self.pick_language(Some(&report.code));
                self.language_alert = Some(LanguageAlert::Imported(report));
            }
            Err(why) => self.language_alert = Some(LanguageAlert::Refused { file, why }),
        }
    }

    /// The Language group's alert, while there is one.
    fn language_alert(&mut self, ctx: &egui::Context) {
        let Some(alert) = self.language_alert.clone() else { return };
        let ok = text("desktop.language.ok");
        let ok_hover = text("desktop.language.ok.hover");
        let answered = match &alert {
            LanguageAlert::Remove(code, name) => {
                let system = crate::text::system_language(&self.data_dir);
                let system = hd_core::language::list(&self.data_dir).into_iter().find(|l| l.code == system).map(|l| l.name).unwrap_or(system);
                let heading = text_with("desktop.language.remove.title", &[("language", name)]);
                let body = text_with("desktop.language.remove.body", &[("system", &system)]);
                let (cancel, remove) = (text("desktop.language.cancel"), text("desktop.language.remove"));
                let cancel_hover = text_with("desktop.language.cancel.hover", &[("language", name)]);
                let remove_hover = text_with("desktop.language.remove.button.hover", &[("language", name)]);
                let buttons = [(cancel.as_str(), cancel_hover.as_str(), widgets::Style::Plain), (remove.as_str(), remove_hover.as_str(), widgets::Style::Default)];
                let answer = widgets::alert(ctx, &heading, &body, &buttons, 1, Some(0), |_| {});
                if answer == Some(1) {
                    self.language_alert = None;
                    match hd_core::language::remove(&self.data_dir, code) {
                        Ok(()) => self.pick_language(None),
                        Err(why) => {
                            let heading = text_with("desktop.language.removeFailed", &[("language", name)]);
                            self.language_alert = Some(LanguageAlert::Failed { heading, why });
                        }
                    }
                    return;
                }
                answer.is_some()
            }
            LanguageAlert::Refused { file, why } => {
                let heading = text_with("desktop.language.import.refused", &[("file", file)]);
                widgets::alert(ctx, &heading, why, &[(ok.as_str(), ok_hover.as_str(), widgets::Style::Default)], 0, Some(0), |_| {}).is_some()
            }
            LanguageAlert::Failed { heading, why } => {
                widgets::alert(ctx, heading, why, &[(ok.as_str(), ok_hover.as_str(), widgets::Style::Default)], 0, Some(0), |_| {}).is_some()
            }
            LanguageAlert::Imported(report) => {
                let heading = text_with("desktop.language.imported.title", &[("language", &report.name)]);
                let (count, total) = (grouped(report.translated as u64), grouped(report.total as u64));
                let body = if report.translated >= report.total {
                    text_with("desktop.language.imported.all", &[("total", &total)])
                } else {
                    text_with("desktop.language.imported.some", &[("count", &count), ("total", &total)])
                };
                let left_out = !report.wrong_places.is_empty() || !report.unknown.is_empty();
                let buttons = [(ok.as_str(), ok_hover.as_str(), widgets::Style::Default)];
                widgets::alert_sized(ctx, &heading, &body, &buttons, 0, Some(0), 420.0, |ui| {
                    if left_out {
                        imported_left_out(ui, report);
                    }
                })
                .is_some()
            }
        };
        if answered {
            self.language_alert = None;
        }
    }

    /// Changes open at login off the window's thread (the Flatpak's portal may ask the user first).
    fn set_login(&mut self, ctx: &egui::Context, on: bool) {
        self.login_busy = true;
        self.s.open_at_login = on;
        let (answer, set, ctx) = (self.login_answer.clone(), self.login.set, ctx.clone());
        std::thread::spawn(move || {
            let result = set(on).map(|()| on);
            *answer.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
            ctx.request_repaint();
        });
    }

    /// Open at login's answer: kept as set, or put back with why under it.
    fn login_answered(&mut self) {
        let Some(answer) = self.login_answer.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        self.login_busy = false;
        match answer {
            Ok(on) => {
                self.s.open_at_login = on;
                self.error = None;
            }
            Err(e) => {
                self.s.open_at_login = !self.s.open_at_login;
                self.error = Some(format!("{}: {e}", t::OPEN_AT_LOGIN_FAILED()));
            }
        }
    }

    fn downloads(&mut self, ui: &mut Ui) {
        row(ui, t::SAVE_TO(), |ui| {
            let folder = self.s.save_to.clone().map(PathBuf::from).unwrap_or_else(crate::downloads_folder);
            let text = crate::list::tilde(&folder, crate::list::home().as_deref());
            // The folder, then its buttons right after it; a long folder is cut short so the buttons always show.
            let font = egui::TextStyle::Body.resolve(ui.style());
            let button = |ui: &Ui, s: &str| {
                let w = ui.painter().layout_no_wrap(s.to_string(), font.clone(), egui::Color32::WHITE).size().x + 2.0 * ui.spacing().button_padding.x;
                w.max(widgets::BUTTON_SIZE.x)
            };
            let buttons = button(ui, t::CHOOSE()) + button(ui, t::USE_DOWNLOADS()) + 2.0 * ui.spacing().item_spacing.x + 8.0;
            let wanted = ui.painter().layout_no_wrap(text.clone(), font.clone(), egui::Color32::WHITE).size().x.ceil();
            let width = wanted.min((ui.available_width() - buttons).max(40.0));
            ui.allocate_ui_with_layout(vec2(width, ui.spacing().interact_size.y), Layout::left_to_right(Align::Center), |ui| {
                ui.set_width(width);
                ui.add(egui::Label::new(text).truncate()).on_hover_text(t::SAVE_TO_HOVER());
            });
            ui.add_space(8.0);
            if widgets::button(ui, t::CHOOSE()).on_hover_text(t::CHOOSE_HOVER()).clicked()
                && let Some(dir) = widgets::pick_folder(t::SAVE_TO().trim_end_matches(':'), &folder)
            {
                self.s.save_to = Some(dir.display().to_string());
            }
            if widgets::button(ui, t::USE_DOWNLOADS()).on_hover_text(t::USE_DOWNLOADS_HOVER()).clicked() {
                self.s.save_to = None;
            }
        });
        row(ui, t::WHEN_EXISTS(), |ui| {
            let mut i = exists().iter().position(|(_, w)| *w == self.s.when_file_exists).unwrap_or(0);
            if combo(ui, "exists", t::WHEN_EXISTS(), t::WHEN_EXISTS_HOVER(), &mut i, &exists().map(|e| e.0.to_string()), 220.0) {
                self.s.when_file_exists = exists()[i].1;
            }
        });
        for (on, label, hover) in [
            (&mut self.s.keep_server_date, t::SERVER_DATE(), t::SERVER_DATE_HOVER()),
            (&mut self.s.look_for_checksum_files, t::CHECKSUM_FILES(), t::CHECKSUM_FILES_HOVER()),
        ] {
            row(ui, "", |ui| {
                ui.add(widgets::Tick::new(on, label)).on_hover_text(hover);
            });
        }
        self.archives(ui);
    }

    /// S27 and S28 (§20 of Part I): unpacking finished archives, and the archive once unpacked; S28 dimmed while S27
    /// is off (settings-downloads-unpack.png).
    fn archives(&mut self, ui: &mut Ui) {
        row(ui, t::ARCHIVES(), |ui| {
            ui.add(widgets::Tick::new(&mut self.s.unpack.on, t::UNPACK_ARCHIVES())).on_hover_text(t::UNPACK_ARCHIVES_HOVER());
        });
        let trash = crate::system::System::CURRENT.trash();
        let off = !self.s.unpack.on;
        let names = [t::ARCHIVE_STAYS().to_string(), fill(t::ARCHIVE_TRASH(), &[("trash", trash)])];
        let hovers = [t::ARCHIVE_STAYS_HOVER().to_string(), fill(t::ARCHIVE_TRASH_HOVER(), &[("trash", trash)])];
        let hover = fill(t::THEN_ARCHIVE_HOVER(), &[("trash", trash)]);
        let dimmed = fill(t::THEN_ARCHIVE_DIMMED(), &[("trash", trash)]);
        row_dim(ui, t::THEN_ARCHIVE(), off, |ui| {
            let mut index = usize::from(self.s.unpack.then == Then::Trash);
            let before = index;
            ui.add_enabled_ui(!off, |ui| {
                egui::ComboBox::from_id_salt("then-archive")
                    .icon(crate::widgets::chevron)
                    .selected_text(&names[index])
                    .width(190.0)
                    .show_ui(ui, |ui| {
                        for (i, name) in names.iter().enumerate() {
                            widgets::hover_beside(ui.selectable_value(&mut index, i, name), &hovers[i]);
                        }
                    })
                    .response
                    .on_hover_text(&hover)
                    .on_disabled_hover_text(&dimmed)
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, !off, t::THEN_ARCHIVE().trim_end_matches(':')));
            });
            if index != before {
                self.s.unpack.then = if index == 1 { Then::Trash } else { Then::Stays };
            }
        });
    }

    fn connections(&mut self, ui: &mut Ui) {
        numbers(ui, "per-download", t::PER_DOWNLOAD(), t::PER_DOWNLOAD_HOVER(), &mut self.s.connections, 1, 32);
        numbers(ui, "per-server", t::PER_SERVER(), t::PER_SERVER_HOVER(), &mut self.s.connections_per_server, 1, 32);
        row(ui, t::SPEED_LIMIT(), |ui| {
            let words = LimitWords { tick_hover: t::LIMIT_TO_HOVER(), field: t::LIMIT_FIELD(), field_hover: t::LIMIT_FIELD_HOVER(), unit: t::LIMIT_UNIT(), unit_hover: t::LIMIT_UNIT_HOVER() };
            self.limit.show(ui, "unit", &words, &mut self.s.speed_limit);
        });
        numbers(ui, "retries", t::RETRIES(), t::RETRIES_HOVER(), &mut self.s.retries, 0, 20);
        let limits = self.manager.host_limits();
        let (summary, detail) = hd_core::hosts::describe(&limits);
        row(ui, t::SERVER_LIMITS(), |ui| {
            summary_cell(ui, &summary).on_hover_text(&detail);
            let forget = ui.add_enabled(!limits.is_empty(), egui::Button::new(t::FORGET()).min_size(widgets::BUTTON_SIZE));
            if forget.on_hover_text(t::FORGET_HOVER()).on_disabled_hover_text(format!("{}. {}", t::FORGET_HOVER(), t::FORGET_WHY())).clicked() {
                self.manager.forget_host_limits();
            }
        });
        self.secure_dns(ui);
        self.aria2(ui);
    }

    /// S33 to S35 (Part I §23): the switch, Port, the Address and Secret token with their Copy buttons, New Token,
    /// and the local-only line; the rows under the switch dimmed while it is off.
    fn aria2(&mut self, ui: &mut Ui) {
        self.new_token_question(ui.ctx());
        heading(ui, t::ARIA2_HEADING());
        row(ui, "", |ui| {
            let mut on = self.s.aria2.on;
            if ui.add(widgets::Tick::new(&mut on, t::ARIA2_ACCEPT())).on_hover_text(t::ARIA2_ACCEPT_HOVER()).changed() {
                self.s.aria2.on = on;
                // The token is made the first time it is turned on.
                if on && self.s.aria2.token.is_empty() {
                    self.s.aria2.token = hd_core::aria2::new_token();
                }
            }
        });
        let on = self.s.aria2.on;
        let dimmed = |hover: &str| format!("{hover}. {}", t::ARIA2_DIMMED());
        // The address watches Settings a few times a second: look again soon for what it found at the port.
        if on && self.page == Page::Connections {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(400));
        }
        let typed: Option<u16> = self.aria2_port.trim().parse().ok().filter(|p| hd_core::aria2::PORTS.contains(p));
        let problem = match (on, typed, hd_core::aria2::state()) {
            (false, _, _) => None,
            (true, None, _) => Some(t::ARIA2_PORT_RANGE().to_string()),
            (true, Some(p), hd_core::aria2::State::PortInUse(q)) if p == q && p == self.s.aria2.port => {
                let next = if p < u16::MAX { p + 1 } else { p - 1 };
                Some(text_with("desktop.settings.aria2.portInUse", &[("port", &p.to_string()), ("next", &next.to_string())]))
            }
            (true, Some(p), hd_core::aria2::State::Failed(q, why)) if p == q && p == self.s.aria2.port => {
                Some(text_with("desktop.settings.aria2.portFailed", &[("port", &p.to_string()), ("error", &why)]))
            }
            _ => None,
        };
        let mut field_left = 0.0;
        row_dim(ui, t::ARIA2_PORT(), !on, |ui| {
            ui.add_enabled_ui(on, |ui| {
                let hover = crate::text::keyed(t::ARIA2_PORT_HOVER());
                let edit = egui::TextEdit::singleline(&mut self.aria2_port).desired_width(70.0).char_limit(5);
                let field = widgets::field(ui, edit, t::ARIA2_PORT().trim_end_matches(':'));
                field_left = field.rect.left();
                if problem.is_some() {
                    ui.painter().rect_stroke(field.rect, 6.0, egui::Stroke::new(2.0, theme::of(ui).danger), egui::StrokeKind::Inside);
                }
                if self.aria2_port.contains(|c: char| !c.is_ascii_digit()) {
                    self.aria2_port.retain(|c| c.is_ascii_digit());
                }
                if (field.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) && field.has_focus())
                    && let Some(p) = typed
                {
                    self.s.aria2.port = p;
                }
                field.on_hover_text(&hover).on_disabled_hover_text(dimmed(&hover));
            });
        });
        if let Some(why) = &problem {
            ui.add_space(-ui.spacing().item_spacing.y - 2.0);
            ui.horizontal(|ui| {
                ui.add_space((field_left - ui.cursor().left()).max(0.0));
                ui.label(RichText::new(why).size(11.0).color(theme::of(ui).danger));
            });
        }
        let address = hd_core::aria2::address(self.s.aria2.port);
        let token = self.s.aria2.token.clone();
        for (label, hover, shown, copy_hover) in [
            (t::ARIA2_ADDRESS(), t::ARIA2_ADDRESS_HOVER(), address, t::ARIA2_COPY_ADDRESS_HOVER()),
            (t::ARIA2_TOKEN(), t::ARIA2_TOKEN_HOVER(), token, t::ARIA2_COPY_TOKEN_HOVER()),
        ] {
            let is_token = label == t::ARIA2_TOKEN();
            row_dim(ui, label, !on, |ui| {
                ui.add_enabled_ui(on, |ui| {
                    // Read-only, but its text can be selected: what is typed into the copy is dropped.
                    let mut copy = shown.clone();
                    let edit = egui::TextEdit::singleline(&mut copy).font(egui::TextStyle::Monospace).desired_width(ARIA2_FIELD);
                    widgets::field(ui, edit, label.trim_end_matches(':')).on_hover_text(hover).on_disabled_hover_text(dimmed(hover));
                    let copy_button = ui.add_enabled(!shown.is_empty(), egui::Button::new(t::ARIA2_COPY()).min_size(vec2(60.0, widgets::BUTTON_SIZE.y)));
                    if copy_button.on_hover_text(copy_hover).on_disabled_hover_text(dimmed(copy_hover)).clicked() {
                        ui.ctx().copy_text(shown.clone());
                    }
                    if is_token {
                        let new = ui.add(egui::Button::new(t::ARIA2_NEW_TOKEN()).min_size(vec2(100.0, widgets::BUTTON_SIZE.y)));
                        if new.on_hover_text(t::ARIA2_NEW_TOKEN_HOVER()).on_disabled_hover_text(dimmed(t::ARIA2_NEW_TOKEN_HOVER())).clicked() {
                            self.aria2_asking = true;
                        }
                    }
                });
            });
        }
        row(ui, "", |ui| {
            let color = theme::of(ui).secondary;
            ui.add(egui::Label::new(RichText::new(t::ARIA2_NOTE()).size(11.5).color(color)).wrap());
        });
    }

    /// New Token's question: Cancel (the default, Esc) keeps the token.
    fn new_token_question(&mut self, ctx: &egui::Context) {
        if !self.aria2_asking {
            return;
        }
        let buttons = [
            (t::ARIA2_CANCEL(), t::ARIA2_CANCEL_HOVER(), widgets::Style::Default),
            (t::ARIA2_NEW_TOKEN(), t::ARIA2_NEW_TOKEN_HOVER(), widgets::Style::Plain),
        ];
        match widgets::alert(ctx, t::ARIA2_NEW_TOKEN_TITLE(), t::ARIA2_NEW_TOKEN_BODY(), &buttons, 0, Some(0), |_| {}) {
            Some(1) => {
                self.s.aria2.token = hd_core::aria2::new_token();
                self.aria2_asking = false;
            }
            Some(_) => self.aria2_asking = false,
            None => {}
        }
    }

    /// S24: Off, a provider, or Custom… with its address, checked with one lookup before it is used (§9.3).
    fn secure_dns(&mut self, ui: &mut Ui) {
        if let Some(answer) = self.dns_answer.lock().unwrap_or_else(|e| e.into_inner()).take() {
            self.dns_busy = false;
            match answer {
                Ok(dns) => {
                    self.s.dns = dns;
                    self.dns_error = None;
                }
                Err(why) => {
                    self.s.dns = SecureDns::Off;
                    self.dns_error = Some(why);
                }
            }
        }
        let choices = [
            (t::DNS_OFF(), t::DNS_OFF_HOVER()),
            (t::DNS_CLOUDFLARE(), t::DNS_PROVIDER_HOVER()),
            (t::DNS_GOOGLE(), t::DNS_PROVIDER_HOVER()),
            (t::DNS_QUAD9(), t::DNS_PROVIDER_HOVER()),
            (t::DNS_CUSTOM(), t::DNS_CUSTOM_HOVER()),
        ];
        let mut index = if self.dns_custom { 4 } else { dns_index(&self.s.dns) };
        let before = index;
        row(ui, t::SECURE_DNS(), |ui| {
            egui::ComboBox::from_id_salt("secure-dns")
                .icon(crate::widgets::chevron)
                .selected_text(choices[index].0)
                .width(190.0)
                .show_ui(ui, |ui| {
                    for (i, (name, hover)) in choices.iter().enumerate() {
                        // Off, the providers and Custom… in three groups, as the mockup has them.
                        if i == 1 || i == choices.len() - 1 {
                            ui.separator();
                        }
                        widgets::hover_beside(ui.selectable_value(&mut index, i, *name), hover);
                    }
                })
                .response
                .on_hover_text(t::SECURE_DNS_HOVER())
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, t::SECURE_DNS().trim_end_matches(':')));
        });
        if index != before {
            self.dns_error = None;
            self.dns_custom = index == 4;
            self.s.dns = match index {
                1 => SecureDns::Cloudflare,
                2 => SecureDns::Google,
                3 => SecureDns::Quad9,
                // Custom… stays Off until its address answers.
                _ => SecureDns::Off,
            };
            if self.dns_custom && !self.dns_text.trim().is_empty() {
                self.check_dns(ui.ctx());
            }
        }
        if !self.dns_custom {
            return;
        }
        let bad = self.dns_error.is_some();
        let mut submit = false;
        let mut field_left = 0.0;
        row(ui, "", |ui| {
            let p = theme::of(ui);
            // It wraps, so a long address shows whole; Return checks it rather than starting a new line.
            let id = ui.make_persistent_id("dns-address");
            if ui.memory(|m| m.has_focus(id)) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                submit = true;
                ui.memory_mut(|m| m.surrender_focus(id));
            }
            let edit = egui::TextEdit::multiline(&mut self.dns_text).id(id).desired_rows(1).hint_text(t::DNS_ADDRESS_HINT()).desired_width(DNS_FIELD);
            let hover = crate::text::keyed(t::DNS_ADDRESS_HOVER());
            let field = ui.add_enabled_ui(!self.dns_busy, |ui| widgets::hover_below(widgets::field(ui, edit, t::DNS_ADDRESS()), &hover)).inner;
            if self.dns_text.contains(['\n', '\r']) {
                // A pasted line break.
                self.dns_text.retain(|c| c != '\n' && c != '\r');
            }
            field_left = field.rect.left();
            if bad {
                ui.painter().rect_stroke(field.rect, 6.0, egui::Stroke::new(2.0, p.danger), egui::StrokeKind::Inside);
            }
            if field.changed() {
                self.dns_error = None;
            }
            if self.dns_busy {
                ui.spinner();
                ui.label(RichText::new(t::DNS_CHECKING()).color(theme::of(ui).secondary));
            }
        });
        if let Some(why) = &self.dns_error {
            // Right under the field, as a field's own message.
            ui.add_space(-ui.spacing().item_spacing.y - 2.0);
            ui.horizontal(|ui| {
                // Its first letter under the field's frame.
                ui.add_space((field_left - ui.cursor().left()).max(0.0));
                ui.label(RichText::new(why).size(11.0).color(theme::of(ui).danger));
            });
        }
        if submit {
            self.check_dns(ui.ctx());
        }
    }

    /// Checks the typed address off the window's thread; its answer is taken in the next frame.
    fn check_dns(&mut self, ctx: &egui::Context) {
        self.dns_busy = true;
        self.dns_error = None;
        let (answer, address, ctx) = (self.dns_answer.clone(), self.dns_text.trim().to_string(), ctx.clone());
        std::thread::spawn(move || {
            let result = hd_core::dns::check_now(&address);
            *answer.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
            ctx.request_repaint();
        });
    }

    fn queue(&mut self, ui: &mut Ui) {
        numbers(ui, "at-once", t::AT_ONCE(), t::AT_ONCE_HOVER(), &mut self.s.downloads_at_once, 1, 10);
        heading(ui, t::SCHEDULER());
        for start in [true, false] {
            let (label, hover, name) = if start { (t::START_AT(), t::START_HOVER(), t::START_TIME()) } else { (t::STOP_AT(), t::STOP_HOVER(), t::STOP_TIME()) };
            row(ui, "", |ui| {
                let value = if start { self.s.schedule.start } else { self.s.schedule.stop };
                let mut on = value.is_some();
                // Both ticks take the same width, so the two time fields line up.
                let ticked = ui
                    .allocate_ui_with_layout(vec2(TICK_COLUMN, ui.spacing().interact_size.y), Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(TICK_COLUMN);
                        ui.add(widgets::Tick::new(&mut on, label)).on_hover_text(hover).changed()
                    })
                    .inner;
                let text = if start { &mut self.start_text } else { &mut self.stop_text };
                let edited = ui
                    .add_enabled_ui(on, |ui| widgets::field(ui, egui::TextEdit::singleline(text).desired_width(52.0), name).on_hover_text(t::TIME_HOVER()).changed())
                    .inner;
                if ticked || edited {
                    let minutes = parse_time(text);
                    let slot = if start { &mut self.s.schedule.start } else { &mut self.s.schedule.stop };
                    match (on, minutes) {
                        (false, _) => *slot = None,
                        (true, Some(m)) => *slot = Some(m),
                        (true, None) => {}
                    }
                }
            });
        }
        row(ui, t::ON(), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (i, day) in t::DAYS().iter().enumerate() {
                let hover = fill(t::DAY_HOVER(), &[("day", t::DAYS_FULL()[i])]);
                ui.add(widgets::Tick::new(&mut self.s.schedule.days[i], *day)).on_hover_text(hover);
            }
        });
        row(ui, t::WHEN_DONE(), |ui| {
            let mut i = done().iter().position(|(_, w)| *w == self.s.schedule.when_done).unwrap_or(0);
            if combo(ui, "done", t::WHEN_DONE(), t::WHEN_DONE_HOVER(), &mut i, &done().map(|d| d.0.to_string()), 160.0) {
                self.s.schedule.when_done = done()[i].1;
            }
        });
        heading(ui, t::FAILED());
        let retry = &mut self.s.schedule.retry;
        row(ui, "", |ui| {
            ui.add(widgets::Tick::new(&mut retry.on, t::RETRY_FAILED())).on_hover_text(t::RETRY_FAILED_HOVER());
        });
        let on = retry.on;
        let dimmed = |hover: &str| if on { hover.to_string() } else { format!("{hover}. {}", t::RETRY_DIMMED()) };
        row_dim(ui, t::RETRY_UP_TO(), !on, |ui| {
            ui.add_enabled_ui(on, |ui| {
                let names: Vec<String> = RETRY_TIMES.map(|n| n.to_string()).collect();
                let mut i = retry.times.clamp(*RETRY_TIMES.start(), *RETRY_TIMES.end()).saturating_sub(*RETRY_TIMES.start()) as usize;
                if combo(ui, "retry-times", t::RETRY_UP_TO(), &dimmed(t::RETRY_UP_TO_HOVER()), &mut i, &names, 60.0) {
                    retry.times = RETRY_TIMES.start() + i as u32;
                }
                ui.label(t::TIMES());
            });
        });
        row_dim(ui, t::RETRY_WAIT(), !on, |ui| {
            ui.add_enabled_ui(on, |ui| {
                let names: Vec<String> = RETRY_WAITS.iter().map(|m| minutes(*m)).collect();
                let mut i = RETRY_WAITS.iter().position(|m| *m == retry.wait_minutes).unwrap_or(2);
                if combo(ui, "retry-wait", t::RETRY_WAIT(), &dimmed(t::RETRY_WAIT_HOVER()), &mut i, &names, 110.0) {
                    retry.wait_minutes = RETRY_WAITS[i];
                }
            });
        });
    }

    fn streams(&mut self, ui: &mut Ui) {
        let qualities: Vec<Option<u32>> = std::iter::once(None).chain(hd_core::media::QUALITIES.iter().copied().map(Some)).collect();
        row(ui, t::QUALITY(), |ui| {
            let names: Vec<String> = qualities.iter().map(|q| q.map(|q| format!("{q}p")).unwrap_or_else(|| t::HIGHEST().into())).collect();
            let mut i = qualities.iter().position(|q| *q == self.s.stream_quality).unwrap_or(0);
            if combo(ui, "quality", t::QUALITY(), t::QUALITY_HOVER(), &mut i, &names, 120.0) {
                self.s.stream_quality = qualities[i];
            }
        });
        // A language not offered here (a hand-edited settings file) is shown as its code.
        let mut languages: Vec<(String, String)> = hd_core::media::LANGUAGES.iter().map(|(c, n)| (c.to_string(), n.to_string())).collect();
        for first in [self.s.sound_languages.first(), self.s.subtitle_languages.first().filter(|f| *f != "*")].into_iter().flatten() {
            if !languages.iter().any(|(c, _)| c == first) {
                languages.push((first.clone(), first.clone()));
            }
        }
        row(ui, t::SOUND(), |ui| {
            let names: Vec<String> = std::iter::once(t::STREAMS_OWN().to_string()).chain(languages.iter().map(|(_, n)| n.clone())).collect();
            let mut i = self.s.sound_languages.first().and_then(|f| languages.iter().position(|(c, _)| c == f)).map(|i| i + 1).unwrap_or(0);
            if combo(ui, "sound", t::SOUND(), t::SOUND_HOVER(), &mut i, &names, 160.0) {
                self.s.sound_languages = if i == 0 { Vec::new() } else { vec![languages[i - 1].0.clone()] };
            }
        });
        row(ui, t::SUBTITLES(), |ui| {
            let names: Vec<String> = [t::SUBTITLES_NONE(), t::SUBTITLES_ALL()].into_iter().map(String::from).chain(languages.iter().map(|(_, n)| n.clone())).collect();
            let mut i = match self.s.subtitle_languages.first().map(String::as_str) {
                None => 0,
                Some("*") => 1,
                Some(code) => languages.iter().position(|(c, _)| c == code).map(|i| i + 2).unwrap_or(0),
            };
            if combo(ui, "subtitles", t::SUBTITLES(), t::SUBTITLES_HOVER(), &mut i, &names, 120.0) {
                self.s.subtitle_languages = match i {
                    0 => Vec::new(),
                    1 => vec!["*".into()],
                    i => vec![languages[i - 2].0.clone()],
                };
            }
        });
    }

    /// S25 and S26: what a finished torrent does, and the most torrents send.
    fn torrents(&mut self, ui: &mut Ui) {
        let mut menu_top = ui.cursor().top();
        row(ui, t::AFTER_FINISH(), |ui| {
            menu_top = ui.cursor().top();
            let mut index = after().iter().position(|a| a.2 == self.s.torrents.after_finish).unwrap_or(1);
            let before = index;
            egui::ComboBox::from_id_salt("after-finish")
                .icon(crate::widgets::chevron)
                .selected_text(after()[index].0)
                .width(190.0)
                .show_ui(ui, |ui| {
                    for (i, (name, hover, _)) in after().iter().enumerate() {
                        widgets::hover_beside(ui.selectable_value(&mut index, i, *name), hover);
                    }
                })
                .response
                .on_hover_text(t::AFTER_FINISH_HOVER())
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, t::AFTER_FINISH().trim_end_matches(':')));
            if index != before {
                self.s.torrents.after_finish = after()[index].2;
            }
        });
        row(ui, t::UPLOAD_LIMIT(), |ui| {
            let words = LimitWords {
                tick_hover: t::UPLOAD_LIMIT_HOVER(),
                field: t::UPLOAD_LIMIT_FIELD(),
                field_hover: t::UPLOAD_LIMIT_HOVER(),
                unit: t::UPLOAD_LIMIT_UNIT(),
                unit_hover: t::LIMIT_UNIT_HOVER(),
            };
            self.upload.show(ui, "upload-unit", &words, &mut self.s.torrents.upload_limit);
        });
        row(ui, "", |ui| {
            let color = theme::of(ui).secondary;
            ui.label(RichText::new(t::UPLOAD_LIMIT_HELP()).size(11.0).color(color));
        });
        // The page is short, and the window as tall as its page: room under the field for its open menu and a choice's
        // hover text, so the menu opens below the field and the hover covers none of it (as the mockup draws them).
        let room = menu_top + ui.spacing().interact_size.y + after().len() as f32 * 24.0 + 90.0;
        if ui.cursor().top() < room {
            ui.add_space(room - ui.cursor().top());
        }
    }

    fn browser(&mut self, ui: &mut Ui) {
        heading(ui, t::TAKE_OVER_HEADING());
        row(ui, t::TAKE_OVER(), |ui| {
            let mut i = takeover().iter().position(|(_, m)| *m == self.s.takeover.mode).unwrap_or(0);
            if combo(ui, "takeover", t::TAKE_OVER(), t::TAKE_OVER_HOVER(), &mut i, &takeover().map(|m| m.0.to_string()), 200.0) {
                self.s.takeover.mode = takeover()[i].1;
            }
        });
        row(ui, "", |ui| {
            ui.vertical(|ui| self.list(ui, Which::Sites));
        });
        row(ui, t::FILE_TYPES(), |ui| {
            let mut i = types_mode().iter().position(|(_, m)| *m == self.s.takeover.types_mode).unwrap_or(0);
            if combo(ui, "types", t::FILE_TYPES(), t::FILE_TYPES_HOVER(), &mut i, &types_mode().map(|m| m.0.to_string()), 200.0) {
                self.s.takeover.types_mode = types_mode()[i].1;
            }
        });
        row(ui, "", |ui| {
            ui.vertical(|ui| self.list(ui, Which::Types));
        });
        row(ui, t::FROM_BROWSERS(), |ui| {
            let color = theme::of(ui).secondary;
            if self.s.takeover.browsers.is_empty() {
                // On the row itself, so it lines up with its label; the help only means something beside boxes.
                ui.label(RichText::new(t::NO_BROWSERS()).color(color));
                return;
            }
            ui.vertical(|ui| {
                ui.set_max_width(SITES_WIDTH + 60.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                // In the extension's own order of browsers, not the alphabet's.
                for name in hd_core::settings::BROWSERS {
                    let Some(b) = self.s.takeover.browsers.get_mut(name) else { continue };
                    ui.add(widgets::Tick::new(&mut b.on, name)).on_hover_text(fill(t::BROWSER_HOVER(), &[("browser", name)]));
                }
                ui.label(RichText::new(t::BROWSERS_HELP()).size(11.0).color(color));
            });
        });
        ui.add_space(6.0);
        row(ui, t::EXTENSION(), |ui| {
            ui.vertical(|ui| {
                if ui.add(egui::Button::new(t::SHOW_EXTENSION()).min_size(widgets::BUTTON_SIZE)).on_hover_text(t::SHOW_EXTENSION_HOVER()).clicked() {
                    match hd_core::browser::extension_folder(&self.data_dir) {
                        Ok(folder) => {
                            let _ = open::that_detached(folder);
                        }
                        Err(e) => self.error = Some(format!("{}: {e}", t::EXTENSION_FAILED())),
                    }
                }
                let color = theme::of(ui).secondary;
                ui.label(RichText::new(t::EXTENSION_HELP()).size(11.0).color(color));
                if let Some(e) = &self.error {
                    ui.label(RichText::new(e).color(theme::of(ui).danger));
                }
            });
        });
    }

    fn items(&mut self, which: Which) -> &mut Vec<String> {
        match which {
            Which::Sites => &mut self.s.takeover.sites,
            Which::Types => &mut self.s.takeover.types,
        }
    }

    /// The sites list (P5) or the file types list (P2): a box of rows, one selected, a double-clicked or new one typed
    /// in place; + and − under it.
    fn list(&mut self, ui: &mut Ui, which: Which) {
        let w = which.words();
        let only = match which {
            Which::Sites => self.s.takeover.mode,
            Which::Types => self.s.takeover.types_mode,
        } == TakeoverMode::Only;
        let p = theme::of(ui);
        let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
        let mut finish = false;
        let count = self.items(which).len();
        let selected = self.selected.filter(|(l, _)| *l == which).map(|(_, i)| i);
        egui::Frame::new().stroke(stroke).fill(p.content).corner_radius(4).inner_margin(egui::Margin::same(3)).show(ui, |ui| {
            ui.set_width(SITES_WIDTH);
            ui.set_height(SITES_HEIGHT);
            egui::ScrollArea::vertical().id_salt(w.salt).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let rows = count + usize::from(self.editing.as_ref().is_some_and(|e| e.which == which && e.row >= count));
                if rows == 0 {
                    let empty = if only { w.empty_only } else { w.empty_all };
                    let area = ui.available_rect_before_wrap();
                    let width = (area.width() - 40.0).min(240.0);
                    let text = RichText::new(empty).color(p.secondary);
                    let height = egui::WidgetText::from(text.clone())
                        .into_galley(ui, Some(egui::TextWrapMode::Wrap), width, egui::TextStyle::Body)
                        .size()
                        .y;
                    // Centred lines in the middle of the list, not justified: a justified first line stretches its word gaps.
                    let rect = egui::Rect::from_center_size(area.center(), vec2(width, height));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Center)), |ui| {
                        ui.add(egui::Label::new(text).wrap());
                    });
                }
                for i in 0..rows {
                    if let Some(editing) = self.editing.as_mut().filter(|e| e.which == which && e.row == i) {
                        let bad = !editing.text.trim().is_empty() && !which.fits(&editing.text);
                        let mut edit = egui::TextEdit::singleline(&mut editing.text).desired_width(f32::INFINITY);
                        if bad {
                            edit = edit.text_color(p.danger);
                        }
                        let field = widgets::field(ui, edit, w.field);
                        if !editing.focused {
                            field.request_focus();
                            editing.focused = true;
                        }
                        finish = field.lost_focus();
                        if bad {
                            // One red frame, drawn exactly over the field's blue focus ring.
                            ui.painter().rect_stroke(field.rect, 6.0, egui::Stroke::new(2.0, p.danger), egui::StrokeKind::Inside);
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.add_space(6.0);
                                ui.label(RichText::new(w.bad).size(11.0).color(p.danger));
                            });
                            ui.add_space(2.0);
                        }
                        continue;
                    }
                    let item = self.items(which)[i].clone();
                    let on = selected == Some(i);
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), egui::Sense::click());
                    if on {
                        ui.painter().rect_filled(rect, 3.0, ui.visuals().selection.bg_fill);
                    }
                    let color = if on { ui.visuals().selection.stroke.color } else { ui.visuals().text_color() };
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    ui.painter().text(rect.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, &item, font, color);
                    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, on, &item));
                    let response = response.on_hover_text(w.row_hover);
                    if response.double_clicked() {
                        self.editing = Some(Editing { which, row: i, text: item, focused: false });
                    } else if response.clicked() {
                        self.selected = Some((which, i));
                    }
                }
            });
        });
        if finish {
            self.finish_typing();
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let small = vec2(26.0, 22.0);
            let add = ui.add(egui::Button::new("+").min_size(small));
            add.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, w.add));
            if add.on_hover_text(w.add_hover).clicked() && self.editing.is_none() {
                self.editing = Some(Editing { which, row: count, text: String::new(), focused: false });
                self.selected = None;
            }
            let can_remove = selected.is_some_and(|i| i < count) && self.editing.is_none();
            let remove = ui.add_enabled(can_remove, egui::Button::new("−").min_size(small));
            remove.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can_remove, w.remove));
            if remove.on_hover_text(w.remove_hover).on_disabled_hover_text(w.remove_hover).clicked()
                && let Some(i) = selected
            {
                self.selected = None;
                self.items(which).remove(i);
            }
            ui.add_space(8.0);
            ui.label(RichText::new(w.help).size(11.0).color(p.secondary));
        });
    }

    /// A typed site or file type ends (Return, or clicked away): kept as a site (or one row per file type), dropped
    /// when empty, left red to fix when it isn't one.
    fn finish_typing(&mut self) {
        let Some(editing) = self.editing.take() else { return };
        let which = editing.which;
        let text = editing.text.trim().to_string();
        if text.is_empty() {
            let items = self.items(which);
            if editing.row < items.len() {
                items.remove(editing.row);
            }
            self.selected = None;
            return;
        }
        if !which.fits(&text) {
            self.editing = Some(Editing { focused: false, ..editing });
            return;
        }
        let typed = match which {
            Which::Sites => vec![site_name(&text)],
            Which::Types => hd_core::settings::file_types(&text),
        };
        let items = self.items(which);
        let mut at = editing.row;
        if at < items.len() {
            items.remove(at);
        }
        let mut last = None;
        for item in typed {
            match items.iter().position(|s| *s == item) {
                Some(i) => last = Some(i),
                None => {
                    at = at.min(items.len());
                    items.insert(at, item);
                    last = Some(at);
                    at += 1;
                }
            }
        }
        self.selected = last.map(|i| (which, i));
    }
}

/// A typed site as the list keeps it: lower case, no `www.`, a whole link's site only (the rule of spec §13.1).
pub fn site_name(text: &str) -> String {
    let text = text.trim().to_lowercase();
    let host = text.split_once("://").map_or(text.as_str(), |(_, rest)| rest);
    let host = host.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    let host = host.split(':').next().unwrap_or_default();
    host.trim_start_matches("www.").trim_end_matches('.').to_string()
}

/// Whether a typed name is a site: two labels or more of letters, digits and hyphens (example.com, files.example.org).
pub fn is_site(text: &str) -> bool {
    let site = site_name(text);
    let labels: Vec<&str> = site.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|l| !l.is_empty() && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_alphanumeric() || c == '-'))
        && labels.last().is_some_and(|tld| !tld.chars().all(|c| c.is_ascii_digit()) || labels.len() == 4)
}

/// "5 minutes", "1 minute".
/// Where a setting stands in Secure DNS's menu (Custom… is 4).
fn dns_index(dns: &SecureDns) -> usize {
    match dns {
        SecureDns::Off => 0,
        SecureDns::Cloudflare => 1,
        SecureDns::Google => 2,
        SecureDns::Quad9 => 3,
        SecureDns::Custom(_) => 4,
    }
}

fn minutes(n: u32) -> String {
    if n == 1 { t::MINUTE().to_string() } else { fill(t::MINUTES(), &[("n", &n.to_string())]) }
}

/// The dim line under Updates (P3): when GitHub last answered, and what it said.
pub fn last_checked(when: Option<i64>, now: chrono::DateTime<chrono::Local>, version: &str, newer: Option<&str>) -> String {
    use chrono::TimeZone;
    let Some(at) = when.and_then(|w| chrono::Local.timestamp_opt(w, 0).single()) else { return t::NOT_CHECKED().to_string() };
    let time = at.format("%H:%M").to_string();
    let day = at.date_naive();
    let checked = if day == now.date_naive() {
        fill(t::CHECKED_TODAY(), &[("time", &time)])
    } else if Some(day) == now.date_naive().pred_opt() {
        fill(t::CHECKED_YESTERDAY(), &[("time", &time)])
    } else {
        fill(t::CHECKED_ON(), &[("date", &at.format("%-d %b").to_string()), ("time", &time)])
    };
    let state = match newer {
        Some(v) => fill(t::NEWER_AVAILABLE(), &[("version", v)]),
        None => fill(t::UP_TO_DATE(), &[("version", version)]),
    };
    format!("{checked} · {state}")
}

/// A page's button: as wide as its name in bold, so the row keeps its width whichever is chosen.
fn page_width(ui: &Ui, page: Page) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let plain = ui.painter().layout_no_wrap(page.title().to_string(), font, egui::Color32::WHITE).size().x;
    let bold = egui::WidgetText::from(theme::bold(RichText::new(page.title())))
        .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button)
        .size()
        .x;
    (plain * 1.08).max(bold) + 20.0
}

/// The page row's width, to centre it: the buttons, the 2 between them and the frame's 2 each side.
fn page_row_width(ui: &Ui) -> f32 {
    Page::ALL.iter().map(|p| page_width(ui, *p)).sum::<f32>() + 2.0 * (Page::ALL.len() as f32 - 1.0) + 4.0
}

/// The pages as one row of joined buttons, as the Download window's tabs (layout.md: no native tab view).
fn page_row(ui: &mut Ui, page: &mut Page) {
    let p = theme::of(ui);
    egui::Frame::new().fill(p.capsule).corner_radius(7).inner_margin(egui::Margin::same(2)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for each in Page::ALL {
                let width = page_width(ui, each);
                let on = *page == each;
                let text = if on { theme::bold(RichText::new(each.title())) } else { RichText::new(each.title()) };
                let chosen = if ui.visuals().dark_mode { p.capsule_on } else { p.content };
                let button = egui::Button::new(text).min_size(vec2(width, 22.0)).corner_radius(5).fill(if on { chosen } else { egui::Color32::TRANSPARENT });
                let response = ui.add(button);
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, each.title()));
                if response.on_hover_text(each.hover()).clicked() {
                    *page = each;
                }
            }
        });
    });
}

/// A row of numbers to pick from, `low` to `high`.
fn numbers(ui: &mut Ui, id: &str, label: &str, hover: &str, value: &mut u32, low: u32, high: u32) {
    row(ui, label, |ui| {
        let names: Vec<String> = (low..=high).map(|n| n.to_string()).collect();
        let mut i = (*value).clamp(low, high).saturating_sub(low) as usize;
        if combo(ui, id, label, hover, &mut i, &names, 60.0) {
            *value = low + i as u32;
        }
    });
}

/// "07:30" → minutes after midnight.
pub fn parse_time(text: &str) -> Option<u32> {
    let (h, m) = text.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    let color = theme::of(ui).secondary;
    ui.label(theme::bold(RichText::new(text).size(11.0).color(color)));
}

/// A summary in the secondary colour, in a column of its own so the buttons after it line up (Forget, Manage…).
fn summary_cell(ui: &mut Ui, text: &str) -> egui::Response {
    let color = theme::of(ui).secondary;
    ui.allocate_ui_with_layout(vec2(SUMMARY_COLUMN, ui.spacing().interact_size.y), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(SUMMARY_COLUMN);
        ui.add(egui::Label::new(RichText::new(text).color(color)).truncate())
    })
    .inner
}

/// What an import left out, in a box that scrolls (the keys can be many): the texts whose placeholders differ from
/// English's, the keys the app doesn't have, and what to do about them.
/// 2183 → "2,183", with the language's thousands mark.
fn grouped(n: u64) -> String {
    crate::windows::download::grouped(n)
}

fn imported_left_out(ui: &mut Ui, report: &hd_core::language::ImportReport) {
    let secondary = theme::of(ui).secondary;
    let frame = egui::Frame::new().stroke(egui::Stroke::new(1.0, theme::of(ui).separator)).corner_radius(6.0).inner_margin(8.0);
    frame.show(ui, |ui| {
        egui::ScrollArea::vertical().max_height(160.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                for (heading, keys) in [("desktop.language.imported.wrongPlaces", &report.wrong_places), ("desktop.language.imported.unknown", &report.unknown)] {
                    if keys.is_empty() {
                        continue;
                    }
                    ui.add(egui::Label::new(text(heading)).wrap());
                    // The keys as one tight list, a line each.
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(RichText::new(keys.join("\n")).monospace().color(secondary));
                    });
                    ui.add_space(4.0);
                }
            });
        });
    });
    ui.add_space(4.0);
    ui.add(egui::Label::new(RichText::new(text("desktop.language.imported.fix")).color(secondary)).wrap());
}

/// A setting's row: its label at the right of the label column, the control after it; every row as tall as a
/// control, so the gaps are even.
fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    // The label column is as wide as the widest label on this system (measured in the last frame), so every row's
    // control starts at the same place whatever the system's font.
    let id = egui::Id::unique("settings label column");
    let width = ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(LABEL).max(LABEL);
    let wanted = ui.fonts_mut(|f| f.layout_no_wrap(label.to_string(), egui::TextStyle::Body.resolve(ui.style()), egui::Color32::WHITE).size().x).ceil();
    if wanted > width {
        ui.ctx().data_mut(|d| d.insert_temp(id, wanted));
        ui.ctx().request_discard("the label column widened");
    }
    ui.horizontal(|ui| {
        ui.set_min_height(ui.spacing().interact_size.y);
        widgets::form_label(ui, label, width);
        add(ui);
    });
}

/// A row whose label is dimmed with its control.
fn row_dim(ui: &mut Ui, label: &str, dim: bool, add: impl FnOnce(&mut Ui)) {
    if !dim {
        return row(ui, label, add);
    }
    let id = egui::Id::unique("settings label column");
    let width = ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(LABEL).max(LABEL);
    ui.horizontal(|ui| {
        ui.set_min_height(ui.spacing().interact_size.y);
        widgets::form_label_dim(ui, label, width);
        add(ui);
    });
}

/// A pop-up menu of `names`; true when another was chosen.
fn combo(ui: &mut Ui, id: &str, name: &str, hover: &str, index: &mut usize, names: &[String], width: f32) -> bool {
    let before = *index;
    let shown = names.get(*index).cloned().unwrap_or_default();
    egui::ComboBox::from_id_salt(id).icon(crate::widgets::chevron)
        .selected_text(shown)
        .width(width)
        .show_ui(ui, |ui| {
            for (i, n) in names.iter().enumerate() {
                ui.selectable_value(index, i, n);
            }
        })
        .response
        .on_hover_text(hover)
        .on_disabled_hover_text(hover)
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name.trim_end_matches(':')));
    *index != before
}

#[cfg(test)]
mod tests {
    #[test]
    fn times_are_read_as_hours_and_minutes() {
        assert_eq!(super::parse_time("07:30"), Some(450));
        assert_eq!(super::parse_time(" 1:05 "), Some(65));
        assert_eq!(super::parse_time("24:00"), None);
        assert_eq!(super::parse_time("7"), None);
    }

    #[test]
    fn a_typed_site_is_kept_as_its_site() {
        use super::{is_site, site_name};
        assert_eq!(site_name(" HTTPS://www.Example.com:8080/a?b "), "example.com");
        assert_eq!(site_name("user@files.example.org/x"), "files.example.org");
        for good in ["example.com", "files.example.org", "bücher.de", "www.example.com", "https://a-b.example.net/x"] {
            assert!(is_site(good), "{good}");
        }
        for bad in ["", "nope", "not a site", "-a.com", "a..com", "example.123", "exa_mple.com"] {
            assert!(!is_site(bad), "{bad}");
        }
    }

    #[test]
    fn the_last_check_says_when_and_what_it_found() {
        use chrono::TimeZone;
        let now = chrono::Local.with_ymd_and_hms(2026, 12, 7, 15, 0, 0).unwrap();
        let at = |h: u32, d: u32| chrono::Local.with_ymd_and_hms(2026, 12, d, h, 14, 0).unwrap().timestamp();
        assert_eq!(super::last_checked(None, now, "0.2.31", None), "Not checked yet");
        assert_eq!(super::last_checked(Some(at(9, 7)), now, "0.2.31", None), "Last checked today at 09:14 · up to date (0.2.31)");
        assert_eq!(super::last_checked(Some(at(9, 6)), now, "0.2.31", Some("0.2.40")), "Last checked yesterday at 09:14 · 0.2.40 is available");
        assert_eq!(super::last_checked(Some(at(9, 1)), now, "0.2.31", None), "Last checked on 1 Dec at 09:14 · up to date (0.2.31)");
    }
}
