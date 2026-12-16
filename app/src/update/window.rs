//! The Software Update window (design/desktop/pelican-features P6, P7; update-*.png) and what drives it: the daily
//! check, Check Now, the offer of a newer version, the download with its steps, and the alerts over it. The main
//! window calls `Updater::frame` in each of its frames and quits when it answers `Quit`; its footer note and menu
//! entry use `offered`, `reopen` and `check_now`.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use egui::{Align, Layout, RichText, Ui, ViewportBuilder, ViewportClass, ViewportCommand, ViewportId, vec2};

use super::replace::{self, Install};
use super::text as t;
use super::{Checked, Failure, Found, Progress, Release, Store};
use crate::text::{fill, keyed};
use crate::widgets::{self, Style};
use crate::work::Job;
use crate::{system::System, theme};

/// The window's size while it offers a version.
pub const SIZE: egui::Vec2 = vec2(540.0, 428.0);
/// Its size while it updates.
pub const PROGRESS_SIZE: egui::Vec2 = vec2(440.0, 260.0);
/// Its size for a check's answer.
pub const ANSWER_SIZE: egui::Vec2 = vec2(420.0, 180.0);
/// One step's row in the progress window.
const STEP_HEIGHT: f32 = 32.0;
/// How far below the window's top its alerts sit: just under the title bar, over the icon.
const ALERT_TOP: f32 = 8.0;

/// What the window asks of the main window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateAction {
    /// Quit now: the new copy opens once this one has.
    Quit,
}

/// What the window shows.
#[derive(Debug)]
pub enum State {
    /// Not open.
    Closed,
    /// Check Now asked and waiting.
    Checking,
    /// Check Now found nothing newer.
    UpToDate,
    /// Check Now got no answer, in words.
    CheckFailed(String),
    /// A newer version, offered (update-available, update-flatpak).
    Available(Release),
    /// Update pressed while downloads run: asked first (update-pause), over the offer.
    AskPause(Release),
    /// Downloading, checking, replacing, restarting (update-progress).
    Updating { release: Release, progress: Arc<Progress> },
    /// The update stopped: the alert over the steps says why.
    Failed { release: Release, progress: Arc<Progress>, heading: String, body: String, page: bool },
    /// Checked and left in Downloads (update-cant-replace).
    HandedOver { release: Release, progress: Arc<Progress>, file: PathBuf },
}

/// How an update ended.
enum Outcome {
    /// Replaced; the new copy opens once this one quits.
    Restart,
    /// Checked and left where the user takes it from.
    HandedOver(PathBuf),
}

pub struct Updater {
    install: Install,
    current: String,
    pub state: State,
    /// A version Later passed over, for the main window's footer until the app quits.
    later: Option<Release>,
    check: Option<(Job<Result<Checked, String>>, bool)>,
    work: Option<Job<Result<Outcome, Failure>>>,
    viewport: ViewportId,
    /// Brought forward in its next frame.
    focus: bool,
    shown_title: bool,
    /// The address GitHub's API answers on (hd-mock's in the tests).
    url: String,
    /// The downloads Pause and Update paused, to go on again if the update stops.
    paused: Vec<u64>,
}

impl Default for Updater {
    fn default() -> Self {
        Updater::new()
    }
}

impl Updater {
    /// This copy's updater; what an earlier update left beside it is removed.
    pub fn new() -> Updater {
        let install = Install::detect();
        replace::clean_up(&install);
        Updater::with(install, crate::VERSION, super::LATEST_URL)
    }

    /// An updater for a given kind of copy and version, asking `url` (the tests' and the pictures').
    pub fn with(install: Install, current: &str, url: &str) -> Updater {
        Updater {
            install,
            current: current.to_string(),
            state: State::Closed,
            later: None,
            check: None,
            work: None,
            viewport: ViewportId::from_hash_of("hdm software update"),
            focus: false,
            shown_title: false,
            url: url.to_string(),
            paused: Vec::new(),
        }
    }

    pub fn install(&self) -> &Install {
        &self.install
    }

    /// Whether the window is open.
    pub fn is_open(&self) -> bool {
        !matches!(self.state, State::Closed)
    }

    /// The version Later passed over ("Version 0.2.40 is available" in the footer), until the app quits.
    pub fn offered(&self) -> Option<&str> {
        self.later.as_ref().map(|r| r.version.as_str())
    }

    /// Later: the window closes and the footer keeps the offer until the app quits.
    pub fn put_off(&mut self, release: Release) {
        self.state = State::Closed;
        self.later = Some(release);
    }

    /// The footer's Update…: the offer again.
    pub fn reopen(&mut self) {
        if let Some(release) = self.later.take() {
            self.state = State::Available(release);
            self.focus = true;
        }
    }

    /// Check Now and ☰ ▸ Help ▸ Check for Updates…: asks at once and shows the answer, whatever it is.
    pub fn check_now(&mut self, ctx: &egui::Context, store: &dyn Store) {
        if matches!(self.state, State::Updating { .. }) {
            self.focus = true;
            return;
        }
        self.state = State::Checking;
        self.focus = true;
        self.ask(ctx, store, true);
    }

    fn ask(&mut self, ctx: &egui::Context, store: &dyn Store, by_hand: bool) {
        let (url, current, updates) = (self.url.clone(), self.current.clone(), store.updates());
        let now = chrono::Utc::now().timestamp();
        self.check = Some((
            Job::spawn(ctx, move || {
                super::block_on(async move { super::check(&hd_core::http::client(), &url, &current, &updates, now, by_hand).await })
            }),
            by_hand,
        ));
    }

    /// Each of the main window's frames: the daily check when it's due, the answers of work under way, and the window
    /// while it's open. `Quit` means the app quits now, its downloads already paused.
    pub fn frame(&mut self, ctx: &egui::Context, store: &dyn Store, on_top: bool) -> Option<UpdateAction> {
        let now = chrono::Utc::now().timestamp();
        if self.check.is_none() && self.work.is_none() && !self.is_open() && super::due(&store.updates(), now, super::is_test_copy()) {
            // Noted as checked now, so a failed check waits a day too and never asks in every frame.
            store.set_updates(hd_core::settings::Updates { last_checked: Some(now), ..store.updates() });
            self.ask(ctx, store, false);
        }
        self.take_answers(store);
        if let Some(job) = &self.work
            && let Some(done) = job.take()
        {
            self.work = None;
            if let Some(quit) = self.finished(done, store) {
                return Some(quit);
            }
        }
        if self.is_open() { self.show(ctx, store, on_top) } else { None }
    }

    fn take_answers(&mut self, store: &dyn Store) {
        let Some((job, by_hand)) = &self.check else { return };
        let by_hand = *by_hand;
        let Some(answer) = job.take() else { return };
        self.check = None;
        match answer {
            Ok(checked) => {
                // Only what the check learnt: Skip or the setting may have changed while it asked.
                let learnt = checked.updates;
                store.set_updates(hd_core::settings::Updates { last_checked: learnt.last_checked, etag: learnt.etag, ..store.updates() });
                self.answered(checked.found, by_hand);
            }
            Err(e) if by_hand => self.state = State::CheckFailed(e),
            Err(_) => {}
        }
    }

    /// What a check's answer opens: a newer version opens the offer (unless skipped, when the check was the daily
    /// one); Check Now also says when there is nothing newer.
    pub fn answered(&mut self, found: Found, by_hand: bool) {
        match found {
            Found::Newer { release, skipped } if by_hand || !skipped => {
                self.state = State::Available(release);
                self.focus = true;
            }
            _ if by_hand => self.state = State::UpToDate,
            _ => {}
        }
    }

    fn finished(&mut self, done: Result<Outcome, Failure>, store: &dyn Store) -> Option<UpdateAction> {
        let State::Updating { release, progress } = std::mem::replace(&mut self.state, State::Closed) else { return None };
        let paused = std::mem::take(&mut self.paused);
        if done.is_err() && !paused.is_empty() {
            store.resume_after_update(&paused);
        }
        match done {
            Ok(Outcome::Restart) => return Some(UpdateAction::Quit),
            Ok(Outcome::HandedOver(file)) => self.state = State::HandedOver { release, progress, file },
            Err(Failure::Cancelled) => self.state = State::Available(release),
            Err(failure) => {
                let (heading, body, page) = failure_words(&failure, &self.install.file_name(&release.version));
                self.state = State::Failed { release, progress, heading, body, page };
            }
        }
        self.focus = true;
        None
    }

    /// Update (or Download): asks first when downloads are running and this copy will restart.
    fn update(&mut self, ctx: &egui::Context, store: &dyn Store, release: Release, asked: bool) {
        if !asked && self.install.replaces_itself() && store.running() > 0 {
            self.state = State::AskPause(release);
            return;
        }
        if asked {
            self.paused = store.pause_for_update();
        }
        let progress = Arc::new(Progress::default());
        let (install, chosen, working) = (self.install.clone(), release.clone(), progress.clone());
        self.work = Some(Job::spawn(ctx, move || run(&install, &chosen, working)));
        self.state = State::Updating { release, progress };
    }

    fn close(&mut self) {
        if let State::Updating { progress, .. } = &self.state {
            progress.cancel.store(true, Ordering::Relaxed);
            return;
        }
        self.state = State::Closed;
    }

    /// The window as its own system window.
    fn show(&mut self, ctx: &egui::Context, store: &dyn Store, on_top: bool) -> Option<UpdateAction> {
        let level = if on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
        let size = self.size();
        let builder = ViewportBuilder::default()
            .with_title(t::TITLE())
            .with_inner_size(size)
            .with_min_inner_size(size)
            .with_resizable(false)
            .with_app_id(crate::app_id())
            .with_window_level(level);
        ctx.show_viewport_immediate(self.viewport, builder, |ui, class| {
            if ui.input(|i| i.viewport().close_requested()) {
                self.close();
            }
            let fill = theme::of(ui).content;
            let frame = egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16));
            if class == ViewportClass::EmbeddedWindow {
                frame.show(ui, |ui| self.ui(ui, store));
            } else {
                egui::CentralPanel::default().frame(frame).show(ui, |ui| self.ui(ui, store));
            }
            if std::mem::take(&mut self.focus) {
                ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
            }
            if !self.shown_title {
                self.shown_title = true;
                ui.ctx().send_viewport_cmd(ViewportCommand::Title(t::TITLE().into()));
            }
            ui.ctx().send_viewport_cmd(ViewportCommand::InnerSize(size));
        });
        None
    }

    /// The window's size for what it shows.
    pub fn size(&self) -> egui::Vec2 {
        match self.state {
            State::Available(_) | State::AskPause(_) => SIZE,
            // A download-only copy has two steps, not four; its alerts need the full height.
            State::Updating { .. } if !self.install.replaces_itself() => PROGRESS_SIZE - vec2(0.0, 2.0 * STEP_HEIGHT),
            State::Updating { .. } | State::Failed { .. } | State::HandedOver { .. } => PROGRESS_SIZE,
            _ => ANSWER_SIZE,
        }
    }

    /// The window's content, as the tests draw it on its own.
    pub fn ui(&mut self, ui: &mut Ui, store: &dyn Store) {
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let ctx = ui.ctx().clone();
        match std::mem::replace(&mut self.state, State::Closed) {
            State::Closed => {}
            State::Checking => {
                self.state = State::Checking;
                if answer(ui, t::CHECKING(), "", true) || esc {
                    self.check = None;
                    self.state = State::Closed;
                }
            }
            State::UpToDate => {
                let heading = fill(t::NEWEST(), &[("version", &self.current)]);
                if !answer(ui, &heading, t::CHECKED_NOW(), false) && !esc {
                    self.state = State::UpToDate;
                }
            }
            State::CheckFailed(e) => {
                if !answer(ui, t::CANT_CHECK(), &e, false) && !esc {
                    self.state = State::CheckFailed(e);
                }
            }
            State::Available(release) => match offer(ui, &release, &self.current, &self.install, false) {
                Some(Choice::Skip) => store.set_updates(hd_core::settings::Updates { skipped: Some(release.version.clone()), ..store.updates() }),
                Some(Choice::Later) => self.put_off(release),
                Some(Choice::Update) => self.update(&ctx, store, release, false),
                None if esc => self.put_off(release),
                None => self.state = State::Available(release),
            },
            State::AskPause(release) => {
                offer(ui, &release, &self.current, &self.install, true);
                let running = store.running();
                let downloads = if running == 1 { t::ONE_RUNNING().to_string() } else { fill(t::SOME_RUNNING(), &[("count", &running.to_string())]) };
                let pause_hover = fill(t::PAUSE_AND_UPDATE_HOVER(), &[("downloads", &downloads)]);
                let buttons = [(t::CANCEL(), t::PAUSE_CANCEL_HOVER(), Style::Default), (t::PAUSE_AND_UPDATE(), pause_hover.as_str(), Style::Plain)];
                match widgets::alert_at(&ctx, ALERT_TOP, t::PAUSE_ASK(), t::PAUSE_BODY(), &buttons, 0, Some(0)) {
                    Some(1) => self.update(&ctx, store, release, true),
                    Some(_) => self.state = State::Available(release),
                    None => self.state = State::AskPause(release),
                }
            }
            State::Updating { release, progress } => {
                if steps(ui, &release, &progress, &self.install, true) || esc {
                    progress.cancel.store(true, Ordering::Relaxed);
                }
                self.state = State::Updating { release, progress };
            }
            State::Failed { release, progress, heading, body, page } => {
                steps(ui, &release, &progress, &self.install, false);
                let show_hover = fill(t::SHOW_PAGE_HOVER(), &[("version", &release.version)]);
                let mut buttons = vec![(t::OK(), t::ALERT_OK_HOVER(), Style::Default)];
                if page {
                    buttons.insert(0, (t::SHOW_PAGE(), show_hover.as_str(), Style::Plain));
                }
                let ok = buttons.len() - 1;
                match widgets::alert_at(&ctx, ALERT_TOP, &heading, &body, &buttons, ok, Some(ok)) {
                    Some(i) if i == ok => {}
                    Some(_) => {
                        let _ = open::that_detached(&release.page);
                    }
                    None => self.state = State::Failed { release, progress, heading, body, page },
                }
            }
            State::HandedOver { release, progress, file } => {
                steps(ui, &release, &progress, &self.install, false);
                let heading = fill(t::DOWNLOADED(), &[("version", &release.version)]);
                let body = self.install.what_to_do(&release.version);
                let show = System::CURRENT.show_in_folder();
                let show_hover = fill(t::SHOW_HOVER(), &[("button", show), ("version", &release.version)]);
                let buttons = [(t::OK(), t::DONE_OK_HOVER(), Style::Plain), (show, show_hover.as_str(), Style::Default)];
                match widgets::alert_at(&ctx, ALERT_TOP, &heading, &body, &buttons, 1, Some(0)) {
                    Some(1) => crate::main_window::reveal(&file),
                    Some(_) => {}
                    None => self.state = State::HandedOver { release, progress, file },
                }
            }
        }
    }
}

/// Downloads, checks and puts in place: the work behind Update, on a thread of its own.
fn run(install: &Install, release: &Release, progress: Arc<Progress>) -> Result<Outcome, Failure> {
    let name = install.file_name(&release.version);
    let folder = install.download_folder(&release.version);
    let client = hd_core::http::client();
    let file = super::block_on(super::download(&client, release, &name, &folder, &super::signature::Keys::ours(), progress.clone()))?;
    if !install.replaces_itself() {
        progress.step.store(super::STEP_REPLACING, Ordering::Relaxed); // both steps done
        return replace::hand_over(&file, &release.version).map(Outcome::HandedOver).map_err(Failure::Other);
    }
    if progress.cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_dir_all(&folder);
        return Err(Failure::Cancelled);
    }
    progress.step.store(super::STEP_REPLACING, Ordering::Relaxed);
    let ready = replace::prepare(install, &file).map_err(Failure::Replace)?;
    replace::swap(&ready).map_err(Failure::Replace)?;
    progress.step.store(super::STEP_RESTARTING, Ordering::Relaxed);
    replace::restart_after_quit(&ready, std::process::id()).map_err(Failure::NotRestarted)?;
    Ok(Outcome::Restart)
}

/// The alert's words for a failure, and whether it offers the release page.
fn failure_words(failure: &Failure, file: &str) -> (String, String, bool) {
    match failure {
        Failure::Mismatch => (t::NOT_CHECKED().into(), t::MISMATCH().into(), true),
        Failure::Disagree => (t::NOT_CHECKED().into(), fill(t::DISAGREE(), &[("file", file)]), true),
        Failure::NoChecksum => (t::NOT_CHECKED().into(), fill(t::NO_CHECKSUM(), &[("file", file)]), true),
        Failure::NoSignature => (t::NOT_CHECKED().into(), fill(t::NO_SIGNATURE(), &[("file", file)]), true),
        Failure::UnknownSigner => (t::NOT_CHECKED().into(), fill(t::UNKNOWN_SIGNER(), &[("file", file)]), true),
        Failure::BadSignature => (t::NOT_CHECKED().into(), t::WRONG_SIGNATURE().into(), true),
        Failure::NoFile(name) => (t::NOT_DOWNLOADED().into(), fill(t::NO_FILE(), &[("file", name)]), true),
        Failure::Replace(e) => (t::NOT_REPLACED().into(), unchanged(e), true),
        Failure::Other(e) => (t::NOT_DOWNLOADED().into(), unchanged(e), false),
        // Already in place: only opening it again failed.
        Failure::NotRestarted(e) => (t::NOT_RESTARTED().into(), fill(t::OPEN_AGAIN(), &[("error", e.trim_end_matches('.'))]), false),
        Failure::Cancelled => (String::new(), String::new(), false),
    }
}

fn unchanged(error: &str) -> String {
    if error.ends_with("unchanged.") { error.to_string() } else { fill(t::UNCHANGED(), &[("error", error.trim_end_matches('.'))]) }
}

enum Choice {
    Skip,
    Later,
    Update,
}

/// The offer: the icon, "Herb's DM 0.2.40 is available", what this copy is, the release's notes, and Skip This
/// Version · Later · Update (Download on the Flatpak). `under_alert` while an alert lies over it, which takes Return;
/// the alert's own backdrop dims it (disabling it as well kept the alert from showing while the pointer rested on
/// Update).
fn offer(ui: &mut Ui, release: &Release, current: &str, install: &Install, under_alert: bool) -> Option<Choice> {
    let mut choice = None;
    let p = theme::of(ui);
    ui.scope(|ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            if let Some(icon) = widgets::app_icon(ui.ctx()) {
                ui.add(egui::Image::new(&icon).fit_to_exact_size(vec2(64.0, 64.0)));
            }
            ui.add_space(8.0);
            ui.label(theme::bold(RichText::new(fill(t::AVAILABLE(), &[("version", &release.version)])).size(16.0)));
            let have = if *install == Install::Flatpak { t::YOU_HAVE_FLATPAK() } else { t::YOU_HAVE() };
            ui.label(RichText::new(fill(have, &[("version", current)])).color(p.secondary));
        });
        ui.add_space(12.0);
        ui.label(theme::bold(RichText::new(t::WHATS_NEW()).small().color(p.secondary)));
        ui.add_space(4.0);
        let button_room = widgets::BUTTON_SIZE.y + 16.0;
        let height = (ui.available_height() - button_room).max(60.0);
        let notes = release.note_lines();
        egui::Frame::new().stroke(egui::Stroke::new(1.0, p.separator)).corner_radius(6).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            egui::ScrollArea::vertical().max_height(height - 16.0).min_scrolled_height(height - 16.0).auto_shrink([false, false]).show(ui, |ui| {
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    if notes.is_empty() {
                        ui.label(RichText::new(t::NO_NOTES()).color(p.secondary));
                    }
                    for line in &notes {
                        ui.add(egui::Label::new(line.as_str()).wrap());
                    }
                });
            });
        });
        ui.add_space(12.0);
        let v = [("version", release.version.as_str())];
        ui.horizontal(|ui| {
            if widgets::button(ui, t::SKIP()).on_hover_text(fill(t::SKIP_HOVER(), &v)).clicked() {
                choice = Some(Choice::Skip);
            }
            widgets::bottom_row(ui, |ui| {
                let (label, hover) = if *install == Install::Flatpak { (t::DOWNLOAD(), t::DOWNLOAD_HOVER()) } else { (t::UPDATE(), t::UPDATE_HOVER()) };
                if widgets::default_button(ui, label).on_hover_text(keyed(&fill(hover, &v))).clicked() {
                    choice = Some(Choice::Update);
                }
                if widgets::button(ui, t::LATER()).on_hover_text(fill(t::LATER_HOVER(), &v)).clicked() {
                    choice = Some(Choice::Later);
                }
            });
        });
    });
    if !under_alert && choice.is_none() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
        choice = Some(Choice::Update);
    }
    choice
}

/// The update under way: the icon beside "Updating Herb's DM to 0.2.40", the size so far, the bar, the four steps
/// (Downloading, Checking SHA-256, Replacing, Restarting; a download-only copy has the first two) and Cancel. True
/// when Cancel is pressed.
fn steps(ui: &mut Ui, release: &Release, progress: &Progress, install: &Install, cancel_button: bool) -> bool {
    let mut cancel = false;
    let p = theme::of(ui);
    let (done, total) = (progress.done.load(Ordering::Relaxed), progress.total.load(Ordering::Relaxed));
    let step = progress.step.load(Ordering::Relaxed);
    ui.scope(|ui| {
        ui.horizontal_top(|ui| {
            if let Some(icon) = widgets::app_icon(ui.ctx()) {
                ui.add(egui::Image::new(&icon).fit_to_exact_size(vec2(48.0, 48.0)));
            }
            ui.add_space(8.0);
            ui.vertical(|ui| {
                let v = [("version", release.version.as_str())];
                let heading = if install.replaces_itself() { fill(t::UPDATING(), &v) } else { fill(t::DOWNLOADING_TO(), &v) };
                ui.label(theme::bold(RichText::new(heading).size(14.5)));
                let total = if total > 0 { total } else { release.asset(&install.file_name(&release.version)).map_or(0, |a| a.size) };
                ui.label(RichText::new(size_of(done, total)).color(p.secondary));
                let fraction = if total > 0 { done as f32 / total as f32 } else { 0.0 };
                let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), egui::Sense::hover());
                ui.painter().rect_filled(bar, 3.0, p.separator);
                let filled = egui::Rect::from_min_size(bar.min, vec2(bar.width() * fraction.clamp(0.0, 1.0), bar.height()));
                ui.painter().rect_filled(filled, 3.0, theme::accent(ui.visuals().dark_mode));
                ui.add_space(8.0);
                let mut names = vec![t::STEP_DOWNLOADING(), t::STEP_CHECKING()];
                if install.replaces_itself() {
                    names.extend([t::STEP_REPLACING(), t::STEP_RESTARTING()]);
                }
                for (i, name) in names.iter().enumerate() {
                    step_row(ui, name, (i as u8).cmp(&step));
                }
            });
        });
        // Under an alert there's nothing left to cancel: the alert's buttons answer.
        if cancel_button {
            widgets::bottom_row(ui, |ui| {
                if widgets::button(ui, t::CANCEL()).on_hover_text(t::CANCEL_HOVER()).clicked() {
                    cancel = true;
                }
            });
        }
    });
    cancel
}

/// "12.4 of 38.0 MB": the unit once when both sizes share it.
fn size_of(done: u64, total: u64) -> String {
    let (done, total) = (hd_core::format::bytes(done), hd_core::format::bytes(total));
    let unit = |s: &str| s.rsplit_once(' ').map(|(_, u)| u.to_string());
    let done = match (done.rsplit_once(' '), unit(&total)) {
        (Some((number, u)), Some(tu)) if u == tu => number.to_string(),
        _ => done,
    };
    fill(t::SIZE_OF(), &[("done", &done), ("total", &total)])
}

/// One step: ✓ once done, the accent's dot and bold while under way, a ring before.
fn step_row(ui: &mut Ui, name: &str, when: std::cmp::Ordering) {
    let p = theme::of(ui);
    let accent = theme::accent(ui.visuals().dark_mode);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
        let c = rect.center();
        match when {
            std::cmp::Ordering::Less => {
                let green = egui::Color32::from_rgb(52, 168, 83);
                ui.painter().line(vec![c + vec2(-4.0, 0.0), c + vec2(-1.0, 3.0), c + vec2(4.5, -3.5)], egui::Stroke::new(1.6, green));
            }
            std::cmp::Ordering::Equal => {
                ui.painter().circle_filled(c, 4.5, accent);
            }
            std::cmp::Ordering::Greater => {
                ui.painter().circle_stroke(c, 4.0, egui::Stroke::new(1.0, p.secondary));
            }
        }
        let text = RichText::new(name);
        ui.label(if when == std::cmp::Ordering::Equal { theme::bold(text) } else if when == std::cmp::Ordering::Greater { text.color(p.secondary) } else { text });
    });
}

/// A check's answer: the icon, the words and OK (Cancel while it asks). True when the window closes.
fn answer(ui: &mut Ui, heading: &str, body: &str, asking: bool) -> bool {
    let mut close = false;
    let p = theme::of(ui);
    ui.vertical_centered(|ui| {
        if let Some(icon) = widgets::app_icon(ui.ctx()) {
            ui.add(egui::Image::new(&icon).fit_to_exact_size(vec2(48.0, 48.0)));
        }
        ui.add_space(6.0);
        ui.add(egui::Label::new(theme::bold(RichText::new(heading).size(14.5))).wrap());
        if asking {
            ui.add(egui::Spinner::new());
        } else if !body.is_empty() {
            ui.add(egui::Label::new(RichText::new(body).color(p.secondary)).wrap());
        }
        ui.add_space(8.0);
        let pressed = if asking {
            widgets::button(ui, t::CANCEL()).on_hover_text(t::CANCEL_HOVER()).clicked()
        } else {
            widgets::default_button(ui, t::OK()).on_hover_text(keyed(t::OK_HOVER())).clicked()
        };
        close = pressed;
    });
    if !asking && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
        close = true;
    }
    close
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake {
        updates: Mutex<hd_core::settings::Updates>,
        resumed: Mutex<Vec<u64>>,
    }

    impl Store for Fake {
        fn updates(&self) -> hd_core::settings::Updates {
            self.updates.lock().unwrap().clone()
        }
        fn set_updates(&self, u: hd_core::settings::Updates) {
            *self.updates.lock().unwrap() = u;
        }
        fn running(&self) -> usize {
            2
        }
        fn pause_for_update(&self) -> Vec<u64> {
            vec![7, 8]
        }
        fn resume_after_update(&self, ids: &[u64]) {
            self.resumed.lock().unwrap().extend_from_slice(ids);
        }
    }

    fn release() -> Release {
        super::super::parse_release(r#"{"tag_name": "v0.2.40", "html_url": "https://example.invalid", "body": "", "assets": []}"#).unwrap()
    }

    #[test]
    fn an_update_that_stops_lets_the_paused_downloads_go_on_and_one_that_restarts_doesnt() {
        for (done, resumed) in [(Err(Failure::Cancelled), vec![7, 8]), (Err(Failure::Mismatch), vec![7, 8]), (Ok(Outcome::Restart), vec![])] {
            let store = Fake::default();
            let mut u = Updater::with(Install::Flatpak, "0.2.31", "http://unused");
            u.paused = store.pause_for_update();
            u.state = State::Updating { release: release(), progress: Arc::default() };
            u.finished(done, &store);
            assert_eq!(*store.resumed.lock().unwrap(), resumed);
            assert!(u.paused.is_empty());
        }
    }

    #[test]
    fn a_checks_answer_keeps_a_skip_made_while_it_asked() {
        let store = Fake::default();
        let mut u = Updater::with(Install::Flatpak, "0.2.31", "http://unused");
        let learnt = hd_core::settings::Updates { last_checked: Some(5), etag: Some("e".into()), ..Default::default() };
        let answer = Checked { found: Found::UpToDate, updates: learnt };
        u.check = Some((Job::spawn(&egui::Context::default(), move || Ok(answer)), false));
        store.set_updates(hd_core::settings::Updates { skipped: Some("0.2.40".into()), check: false, ..Default::default() });
        while u.check.is_some() {
            u.take_answers(&store);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let now = store.updates();
        assert_eq!((now.skipped.as_deref(), now.check, now.last_checked, now.etag.as_deref()), (Some("0.2.40"), false, Some(5), Some("e")));
    }

    #[test]
    fn published_values_that_disagree_say_nothing_was_downloaded() {
        let (heading, body, page) = failure_words(&Failure::Disagree, "x.zip");
        assert_eq!(heading, t::NOT_CHECKED());
        assert!(body.contains("x.zip") && body.contains("nothing was downloaded") && page);
        assert!(!failure_words(&Failure::Mismatch, "x.zip").1.contains("nothing was downloaded"));
    }

    #[test]
    fn a_signature_that_is_missing_unknown_or_wrong_says_so_and_offers_the_page() {
        let (heading, body, page) = failure_words(&Failure::NoSignature, "x.zip");
        assert_eq!(heading, t::NOT_CHECKED());
        assert_eq!(body, "The release has no signature for x.zip, so nothing was downloaded and this copy is unchanged.");
        assert!(page);
        let (heading, body, page) = failure_words(&Failure::UnknownSigner, "x.zip");
        assert_eq!(heading, t::NOT_CHECKED());
        assert_eq!(body, "The signature on x.zip isn\u{2019}t from a key this copy knows, so nothing was downloaded and this copy is unchanged.");
        assert!(page);
        let (heading, body, page) = failure_words(&Failure::BadSignature, "x.zip");
        assert_eq!(heading, t::NOT_CHECKED());
        assert_eq!(body, "The downloaded file isn\u{2019}t the one Herb\u{2019}s DM\u{2019}s key signed, so it was thrown away and this copy is unchanged.");
        assert!(page);
    }

    #[test]
    fn a_failed_reopening_says_the_update_is_in_place() {
        let (heading, body, page) = failure_words(&Failure::NotRestarted("No such file".into()), "x.zip");
        assert_eq!(heading, t::NOT_RESTARTED());
        assert_eq!(body, "No such file. Quit Herb\u{2019}s DM and open it to use the new version.");
        assert!(!body.contains("unchanged") && !page);
    }
}
