//! The app's other windows (design/desktop/layout.md, "Several windows"): each is a real system window (an egui
//! viewport) with its own title bar, drawn by the main window in each of its frames. In the tests egui draws them
//! inside the main window instead, where the harness can see them.

pub mod about;
pub mod add_links;
pub mod batch;
pub mod download;
pub mod settings;
pub mod new_download;
pub mod torrent;
pub mod zip_files;

use std::path::PathBuf;

use egui::{Ui, ViewportBuilder, ViewportClass, ViewportCommand, ViewportId, Vec2};
use hd_core::addflow::PendingLink;

use crate::theme;

/// What a window asks of the main window.
#[derive(Debug)]
pub enum Action {
    Close,
    /// Add these links (§5.6 asks about names in use), then close.
    Add { links: Vec<PendingLink>, folder: PathBuf, connections: u32, start: bool },
    /// Close, and list these links in Add Links (a web page's files, a batch).
    AddLinks(Vec<String>),
    /// The Download window's Pause and Resume (Pause asks first when it would start over), and its Add Mirror….
    Pause(u64),
    Resume(u64),
    AddMirror(u64),
    /// Quit's key pressed in this window: the app quits as from the main window (Linux; the Mac's menu has it).
    Quit,
    /// Settings' Check Now: the main window asks GitHub and shows the answer in its Software Update window.
    CheckForUpdates,
}

impl Action {
    /// Whether the window closes once the main window has done it.
    pub fn closes(&self) -> bool {
        !matches!(self, Action::Pause(_) | Action::Resume(_) | Action::AddMirror(_) | Action::Quit | Action::CheckForUpdates)
    }
}

pub enum Kind {
    NewDownload(new_download::NewDownload),
    AddLinks(add_links::AddLinks),
    Batch(batch::Batch),
    Download(download::DownloadWindow),
    Settings(settings::SettingsWindow),
    About,
}

pub struct Open {
    pub id: ViewportId,
    pub kind: Kind,
    shown_title: Option<String>,
    /// Brought forward in its next frame (opened again while open).
    pub focus: bool,
    /// How much taller its content was than the window in the last frame: text measures a little larger on Linux
    /// and Windows than on the Mac the sizes come from.
    overflow: f32,
    /// Grown once to fit its content; after that the window keeps the size its user gives it.
    fitted: bool,
    /// Settings: the size last asked for, so the window takes each page's height once, when it changes.
    sized: Option<Vec2>,
}

impl Open {
    pub fn new(kind: Kind) -> Open {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Open { id: ViewportId::from_hash_of(("hdm window", n)), kind, shown_title: None, focus: false, overflow: 0.0, fitted: false, sized: None }
    }

    pub fn title(&self) -> String {
        match &self.kind {
            Kind::NewDownload(_) => crate::text::text("desktop.add.newDownload"),
            Kind::AddLinks(w) => w.title(),
            Kind::Batch(_) => crate::text::text("desktop.add.batch"),
            Kind::Download(w) => w.title(),
            Kind::Settings(_) => crate::text::settings::TITLE().into(),
            Kind::About => crate::text::main_window::WINDOW_ABOUT().into(),
        }
    }

    fn size(&self) -> Vec2 {
        match &self.kind {
            Kind::NewDownload(_) => new_download::SIZE,
            Kind::AddLinks(_) => add_links::SIZE,
            Kind::Batch(_) => batch::SIZE,
            Kind::Download(_) => download::SIZE,
            Kind::Settings(_) => settings::SIZE,
            Kind::About => about::SIZE,
        }
    }

    fn min_size(&self) -> Vec2 {
        match &self.kind {
            Kind::NewDownload(_) => new_download::SIZE * egui::vec2(0.85, 1.0),
            Kind::AddLinks(_) => egui::vec2(560.0, 320.0),
            Kind::Batch(_) => batch::SIZE * egui::vec2(0.8, 1.0),
            Kind::Download(_) => egui::vec2(560.0, 380.0),
            Kind::Settings(_) => egui::vec2(480.0, settings::MIN_HEIGHT),
            Kind::About => about::SIZE,
        }
    }

    /// The window's content, as the tests draw it on its own.
    pub fn ui(&mut self, ui: &mut Ui) -> Option<Action> {
        let room = ui.available_rect_before_wrap();
        let mut inner = 0.0;
        let action = match &mut self.kind {
            Kind::NewDownload(w) => w.ui(ui),
            Kind::AddLinks(w) => w.ui(ui),
            Kind::Batch(w) => w.ui(ui),
            Kind::Download(w) => w.ui(ui),
            Kind::Settings(w) => {
                inner = w.ui(ui);
                w.take_check_now().then_some(Action::CheckForUpdates)
            }
            Kind::About => about::ui(ui),
        };
        self.overflow = (ui.min_rect().bottom() - room.bottom()).max(inner).max(0.0);
        action
    }

    /// How much taller the window must be to show all of its content (0 when it fits).
    pub fn overflow(&self) -> f32 {
        self.overflow
    }

    /// Its own window: above other apps' windows while Keep on Top is on, and back to the normal level when it's
    /// turned off (egui applies a changed level to a window already open).
    pub fn builder(&self, on_top: bool) -> ViewportBuilder {
        let level = if on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
        ViewportBuilder::default()
            .with_title(self.title())
            .with_inner_size(self.size())
            .with_min_inner_size(self.min_size())
            .with_app_id(crate::app_id())
            .with_window_level(level)
    }

    /// Draws it as its own window, above other apps' windows too while Keep on Top is on. While links are dragged
    /// over the app it dims and says `drop_words`, as the main window does (§5.4). `quit` is Quit's key on this system
    /// (none on Windows): the keys pressed here are this window's, so it answers Quit's itself.
    pub fn show(&mut self, ctx: &egui::Context, on_top: bool, drop_words: &str, quit: Option<egui::KeyboardShortcut>) -> Option<Action> {
        let builder = self.builder(on_top);
        let id = self.id;
        ctx.show_viewport_immediate(id, builder, |ui, class| {
            let mut action = None;
            if ui.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
                action = Some(Action::Close);
            }
            if quit.is_some_and(|key| ui.input_mut(|i| i.consume_shortcut(&key))) {
                action = Some(Action::Quit);
            }
            let fill = theme::of(ui).content;
            let frame = egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16));
            let drawn = if class == ViewportClass::EmbeddedWindow {
                frame.show(ui, |ui| self.ui(ui)).inner
            } else {
                egui::CentralPanel::default().frame(frame).show(ui, |ui| self.ui(ui)).inner
            };
            if let Some(a) = drawn {
                action = Some(a);
            }
            // Drawn inside the main window (the tests), the main window's own overlay covers it.
            let dragged = ui.input(|i| !i.raw.hovered_files.is_empty()) || crate::drops::hovering();
            if dragged && class != ViewportClass::EmbeddedWindow {
                crate::main_window::drop_overlay(ui, drop_words);
            }
            crate::work::note_own_copies(ui.ctx());
            // Its content ends lower than the window on this system: grow once, so nothing is cut or scrolls. (Drawn
            // inside the main window, as in the tests, the command would resize the main window instead.)
            // Settings is as tall as the page shown, and takes the next page's height when the page changes.
            if let Kind::Settings(w) = &self.kind
                && class != ViewportClass::EmbeddedWindow
            {
                let size = w.size();
                if self.sized != Some(size) {
                    self.sized = Some(size);
                    ui.ctx().send_viewport_cmd(ViewportCommand::InnerSize(size));
                }
            } else if self.overflow > 0.5 && !self.fitted && class != ViewportClass::EmbeddedWindow {
                self.fitted = true;
                let size = ui.ctx().input(|i| i.viewport().inner_rect).map(|r| r.size()).unwrap_or(self.size());
                let grown = size + egui::vec2(0.0, self.overflow.ceil());
                ui.ctx().send_viewport_cmd(ViewportCommand::InnerSize(grown));
                ui.ctx().send_viewport_cmd(ViewportCommand::MinInnerSize(self.min_size().max(egui::vec2(0.0, grown.y))));
            }
            // The title follows what it shows ("Add 6 Links"), sent only when it changes.
            if std::mem::take(&mut self.focus) {
                ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
            }
            let title = self.title();
            if self.shown_title.as_deref() != Some(title.as_str()) {
                ui.ctx().send_viewport_cmd(ViewportCommand::Title(title.clone()));
                self.shown_title = Some(title);
            }
            action
        })
    }
}
