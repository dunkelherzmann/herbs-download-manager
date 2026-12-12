//! New Download (§5.1, design/desktop/new-download.png): Link, Mirrors, Name, Save to, Connections, Size, Stream, and
//! Cancel · Add · Download. Half a second after the link stops changing its server is asked about it (A6); a
//! resumable file starts downloading at once into the chosen folder, and Add or Download adopts what's in
//! (enhancements.md); Cancel throws it away. A magnet link or a `.torrent` shows the torrent's files to tick instead
//! (§19, `super::torrent::add`), and a zip on a server that sends ranges its files to pick (§22, `super::zip_files`).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Key, Modifiers, Ui, vec2};
use hd_core::addflow::PendingLink;
use hd_core::format;
use hd_core::manager::{Manager, Probe};

use super::Action;
use crate::text::{text, text_with};

/// The link field's example: a link, the same in every language.
const LINK_HINT: &str = "https://example.com/file.zip";
use crate::widgets;
use crate::work::{Job, background};

pub const SIZE: egui::Vec2 = vec2(600.0, 422.0);
/// The room above Cancel · Add · Download, the same in every state: enough that a button's hover text, shown above it,
/// covers none of the form (torrent-add.png and zip-pick.png keep that room).
const ABOVE_BUTTONS: f32 = 38.0;
const LABELS: f32 = 92.0;
/// How long the link must stay the same before its server is asked.
const SETTLE: Duration = Duration::from_millis(500);

pub struct NewDownload {
    manager: Manager,
    pub link: String,
    pub mirrors: String,
    pub name: String,
    /// The user typed a name: the server's no longer replaces it.
    name_typed: bool,
    pub folder: PathBuf,
    pub connections: u32,
    /// What the server said ("5.9 GB, resumable"), or why not.
    pub size_text: String,
    pub sound_only: bool,
    probed: Option<u64>,
    /// The link is a web page: Download lists its files in Add Links.
    page: bool,
    /// The link as last asked about, and when it last changed.
    asked: String,
    changed: Option<Instant>,
    probe: Option<Job<Result<Probe, String>>>,
    /// The early download and the size line it adds to.
    early: Option<(u64, String)>,
    focus: bool,
    /// Add (false) or Download (true) pressed while the link was still being asked about: done once it answers,
    /// so a web page lists its files rather than being downloaded itself.
    waiting: Option<bool>,
    /// The link is a torrent: its details and the files ticked.
    torrent: Option<super::torrent::add::TorrentAdd>,
    /// The link is a zip on a server that sends ranges: its files, to pick (§22).
    zip: Option<super::zip_files::ZipFiles>,
    /// The link is a zip its server sends only whole: it's downloaded whole, on one connection.
    whole_zip: bool,
}

impl NewDownload {
    pub fn new(manager: Manager, link: Option<String>) -> NewDownload {
        let s = manager.settings();
        let mut w = NewDownload {
            folder: crate::save_folder(&manager),
            connections: s.connections.clamp(1, 32),
            manager,
            link: String::new(),
            mirrors: String::new(),
            name: String::new(),
            name_typed: false,
            size_text: String::new(),
            sound_only: false,
            probed: None,
            page: false,
            asked: String::new(),
            changed: None,
            probe: None,
            early: None,
            focus: true,
            waiting: None,
            torrent: None,
            zip: None,
            whole_zip: false,
        };
        if let Some(l) = link {
            w.link = l;
            w.changed = Some(Instant::now() - SETTLE);
        }
        w
    }

    fn is_torrent(&self) -> bool {
        hd_core::manager::is_torrent_link(self.link.trim())
    }

    fn is_stream(&self) -> bool {
        hd_core::media::download::is_stream_link(self.link.trim())
    }

    /// The link changed: forget what was asked and what was fetched for it.
    fn link_changed(&mut self) {
        self.page = false;
        self.waiting = None;
        self.probe = None;
        self.torrent = None;
        self.zip = None;
        self.whole_zip = false;
        self.drop_early();
        self.changed = Some(Instant::now());
        if !self.is_stream() {
            self.sound_only = false;
        }
    }

    fn drop_early(&mut self) {
        if let Some((token, _)) = self.early.take() {
            let manager = self.manager.clone();
            background(move || manager.cancel_early(token));
        }
    }

    /// Asks the server once the link has settled, and reads its answer and the early download's progress.
    fn poll(&mut self, ctx: &egui::Context) {
        let url = self.link.trim().to_string();
        if let Some(at) = self.changed
            && at.elapsed() >= SETTLE
        {
            self.changed = None;
            self.asked = url.clone();
            if self.is_torrent() {
                self.size_text.clear();
                self.torrent = Some(super::torrent::add::TorrentAdd::ask(ctx, &self.manager, &url));
            } else if hd_core::links::find(&url).is_empty() {
                self.size_text.clear();
            } else {
                self.size_text = text("desktop.add.checking");
                let manager = self.manager.clone();
                self.probe = Some(Job::spawn(ctx, move || manager.probe(&url)));
            }
        } else if let Some(at) = self.changed {
            ctx.request_repaint_after(SETTLE.saturating_sub(at.elapsed()));
        }
        if let Some(t) = &mut self.torrent {
            t.poll();
        }
        if let Some(answer) = self.probe.as_ref().and_then(Job::take) {
            self.probe = None;
            self.answer(ctx, answer);
        }
        // A zip whose list can't be read: New Download as for any file.
        if self.zip.as_mut().is_some_and(|z| !z.poll()) {
            self.zip = None;
        }
        if let Some((token, base)) = &self.early {
            match self.manager.early_progress(*token) {
                Some((got, total)) if got > 0 => {
                    let whole = total.is_some_and(|t| got >= t);
                    self.size_text = if whole {
                        text_with("desktop.add.allDownloadedAlready", &[("text", base)])
                    } else {
                        text_with("desktop.add.downloadedAlready", &[("text", base), ("got", &format::bytes(got))])
                    };
                }
                _ => {}
            }
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    fn answer(&mut self, ctx: &egui::Context, answer: Result<Probe, String>) {
        match answer {
            Ok(p) if p.page => {
                self.page = true;
                self.size_text = text("desktop.add.aPage");
            }
            Ok(p) => {
                if !self.name_typed {
                    self.name = p.name.clone();
                }
                self.probed = p.size;
                let size = p.size.map(format::bytes);
                let mut text = match (&size, p.resumable) {
                    (Some(s), true) => text_with("desktop.add.resumable", &[("size", s)]),
                    (Some(s), false) => text_with("desktop.add.notResumable", &[("size", s)]),
                    (None, _) => text("desktop.add.sizeUnknown"),
                };
                // Said now rather than when the download fails (free space, FAT32's 4 GB limit).
                if let Some(problem) = p.size.and_then(|s| hd_core::disk::space_problem(&self.folder, s)) {
                    text = text_with("desktop.add.withProblem", &[("text", &text), ("problem", &problem)]);
                } else if p.resumable && !self.sound_only {
                    let token = self.manager.start_early(&self.asked, &[], &self.folder, Some(&p.name));
                    self.early = Some((token, text.clone()));
                }
                self.size_text = text;
                // A zip: its files to pick when its server sends ranges, else it's downloaded whole (§22).
                if super::zip_files::is_zip(&p.name) && !self.is_stream() {
                    match (p.resumable, p.size) {
                        (true, Some(size)) => self.zip = Some(super::zip_files::ZipFiles::ask(ctx, &self.manager, &self.asked, size)),
                        (false, _) => self.whole_zip = true,
                        _ => {}
                    }
                }
            }
            Err(e) => self.size_text = e,
        }
    }

    /// Add (`start` false) or Download.
    fn submit(&mut self, start: bool) -> Option<Action> {
        let url = self.link.trim().to_string();
        if hd_core::links::find(&url).is_empty() {
            self.size_text = text("desktop.add.enterALink");
            self.focus = true;
            return None;
        }
        // Not answered yet: wait for it (the size line says "Checking…").
        if self.changed.is_some() || self.probe.is_some() {
            self.waiting = Some(start);
            return None;
        }
        if self.page {
            return Some(Action::AddLinks(vec![url]));
        }
        let sound_only = self.is_stream() && self.sound_only;
        let early = if sound_only {
            None
        } else {
            self.early.take().map(|(token, _)| token)
        };
        let link = PendingLink {
            url,
            mirrors: hd_core::links::find(&self.mirrors),
            name: Some(self.name.trim().to_string()).filter(|n| !n.is_empty()),
            size: self.probed,
            early,
            stream: sound_only,
            choice: sound_only.then(|| hd_core::addflow::sound_only_choice(&self.manager)),
            dress: None,
            zip: None,
        };
        Some(Action::Add { links: vec![link], folder: self.folder.clone(), connections: self.connections, start })
    }

    /// The torrent's details, while the link is a torrent (the tests look at them).
    pub fn torrent(&self) -> Option<&super::torrent::add::TorrentAdd> {
        self.torrent.as_ref()
    }

    pub fn torrent_mut(&mut self) -> Option<&mut super::torrent::add::TorrentAdd> {
        self.torrent.as_mut()
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Action> {
        self.poll(ui.ctx());
        let mut action = None;
        let width = ui.available_width() - LABELS - ui.spacing().item_spacing.x;
        let gap = 8.0;
        let torrent = self.is_torrent();
        // A torrent's link wraps to show all of it (a magnet link is long); Return still adds rather than starting a
        // new line, and a pasted line break is taken out.
        let link_id = ui.make_persistent_id("link");
        if torrent && ui.memory(|m| m.has_focus(link_id)) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            action = self.submit_torrent(true);
        }
        widgets::form_row(ui, &text("desktop.add.link"), LABELS, |ui| {
            let edit = if torrent {
                egui::TextEdit::multiline(&mut self.link).desired_rows(1)
            } else {
                egui::TextEdit::singleline(&mut self.link)
            };
            let link = widgets::field(ui, edit.id(link_id).hint_text(LINK_HINT).desired_width(width), &text("desktop.add.link"));
            if self.focus {
                link.request_focus();
                self.focus = false;
            }
            if link.on_hover_text(text("desktop.add.link.hover")).changed() {
                if self.link.contains(['\n', '\r']) {
                    self.link = self.link.replace(['\n', '\r'], "");
                }
                self.link_changed();
            }
        });
        ui.add_space(gap);
        if torrent {
            return action.or_else(|| self.torrent_ui(ui, width));
        }
        if self.zip.is_some() {
            return action.or_else(|| self.zip_ui(ui, width));
        }
        widgets::form_row(ui, &text("desktop.add.mirrors"), LABELS, |ui| {
            widgets::field(ui, egui::TextEdit::multiline(&mut self.mirrors).hint_text(text("desktop.add.mirrors.hint")).desired_rows(3).desired_width(width), &text("desktop.add.mirrors"))
                .on_hover_text(text("desktop.add.mirrors.hover"));
        });
        ui.add_space(gap);
        widgets::form_row(ui, &text("desktop.add.name"), LABELS, |ui| {
            let name = widgets::field(ui, egui::TextEdit::singleline(&mut self.name).hint_text(text("desktop.add.name.hint")).desired_width(width), &text("desktop.add.name"));
            if name.on_hover_text(text("desktop.add.name.hover")).changed() {
                self.name_typed = !self.name.is_empty();
            }
        });
        ui.add_space(gap);
        widgets::form_row(ui, &text("desktop.add.saveTo"), LABELS, |ui| {
            ui.allocate_ui(vec2(width, ui.spacing().interact_size.y + 4.0), |ui| {
                widgets::folder_row(ui, &mut self.folder, &text("desktop.add.folderIt.hover"), &text("desktop.add.chooseIt.hover"), &text("desktop.add.choose.title"), &text("desktop.add.choose"));
            });
        });
        ui.add_space(gap);
        let whole_zip = self.whole_zip;
        widgets::form_row(ui, &text("desktop.add.connections"), LABELS, |ui| {
            // A zip sent only whole comes on one connection: dimmed at 1.
            let shown = if whole_zip { 1 } else { self.connections };
            ui.add_enabled_ui(!whole_zip, |ui| {
                egui::ComboBox::from_id_salt("connections").icon(crate::widgets::chevron)
                    .selected_text(shown.to_string())
                    .width(70.0)
                    .show_ui(ui, |ui| {
                        for n in 1..=32 {
                            ui.selectable_value(&mut self.connections, n, n.to_string());
                        }
                    })
                    .response
                    .on_hover_text(text("desktop.add.connections.hover"))
                    .on_disabled_hover_text(text("desktop.zip.oneConnection.hover"));
            });
        });
        ui.add_space(gap);
        widgets::form_row(ui, &text("desktop.add.size"), LABELS, |ui| {
            let line = vec2(width, ui.spacing().interact_size.y + 4.0);
            ui.allocate_ui_with_layout(line, egui::Layout::left_to_right(egui::Align::Center), |ui| widgets::dim(ui, &self.size_text));
        });
        if whole_zip {
            // Under Size's value, wrapped at the form's right edge (a wrapping label in a row would start at its left).
            widgets::form_row(ui, "", LABELS, |ui| {
                ui.allocate_ui_with_layout(vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(text("desktop.zip.wholeOnly")).color(crate::theme::of(ui).secondary)).wrap());
                });
            });
        }
        ui.add_space(gap);
        let stream = self.is_stream();
        let tick_bottom = widgets::form_row(ui, &text("desktop.add.stream"), LABELS, |ui| {
            let line = vec2(width, ui.spacing().interact_size.y + 4.0);
            ui.allocate_ui_with_layout(line, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add_enabled(stream, crate::widgets::Tick::new(&mut self.sound_only, text("desktop.add.soundOnly")))
                    .on_hover_text(text("desktop.add.soundOnly.hover"))
                    .on_disabled_hover_text(text("desktop.add.soundOnly.hover"))
                    .rect
                    .bottom()
            })
            .inner
        });
        // The tick box sits centred in its row: the room under it counts toward the gap, as under a zip's last line.
        let row_bottom = ui.cursor().top() - ui.spacing().item_spacing.y;
        ui.add_space(ABOVE_BUTTONS - (row_bottom - tick_bottom).max(0.0));
        buttons(ui, |ui| {
            if widgets::default_button(ui, &text("desktop.add.download")).on_hover_text(crate::text::keyed(&text("desktop.add.downloadIt.hover"))).clicked() {
                action = self.submit(true);
            }
            if widgets::button(ui, &text("desktop.add.add")).on_hover_text(text("desktop.add.addIt.hover")).clicked() {
                action = self.submit(false);
            }
            if widgets::button(ui, &text("desktop.add.cancel")).on_hover_text(text("desktop.add.cancel.hover")).clicked() {
                action = Some(Action::Close);
            }
        });
        // Return downloads (in Mirrors it starts a new line: that field takes the key first).
        if action.is_none() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            action = self.submit(true);
        }
        // Pressed while the link was being asked about: done now that it has answered.
        if action.is_none() && self.changed.is_none() && self.probe.is_none() && let Some(start) = self.waiting.take() {
            action = self.submit(start);
        }
        action
    }
}

/// Cancel · Add · Download, right to left, in a row only a button tall: in a window with height to spare they stay
/// `ABOVE_BUTTONS` under the form rather than centred in what's left.
fn buttons(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), widgets::BUTTON_SIZE.y), egui::Layout::right_to_left(egui::Align::Center), add);
}

/// Why Add and Download are dimmed, in red under the form's fields: only as tall as its words, so the gap above the
/// buttons is the same as in every other state.
fn why_line(ui: &mut Ui, why: &str) {
    let indent = LABELS + ui.spacing().item_spacing.x;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 0.0), egui::Layout::left_to_right(egui::Align::Min), |ui| {
        ui.add_space(indent);
        ui.label(egui::RichText::new(why).color(crate::theme::of(ui).danger));
    });
}

impl NewDownload {
    /// The torrent's part of the window: its files, Save to, and Cancel · Add · Download.
    fn torrent_ui(&mut self, ui: &mut Ui, width: f32) -> Option<Action> {
        let mut action = None;
        let failed = match &mut self.torrent {
            Some(t) => {
                t.ui(ui, LABELS, width, &mut self.folder);
                t.error.is_some()
            }
            // Not asked yet: the link is still settling.
            None => false,
        };
        let why = match &mut self.torrent {
            Some(t) => t.not_ready(&self.folder),
            None => Some(text("torrentWindow.waitingWhy")),
        };
        if let (Some(w), false) = (&why, failed)
            && self.torrent.as_ref().is_some_and(|t| t.details.is_some())
        {
            ui.add_space(4.0);
            why_line(ui, w);
        }
        ui.add_space(ABOVE_BUTTONS);
        buttons(ui, |ui| {
            // No details came: only Cancel (torrent-add-magnet, 2).
            if !failed {
                let ready = why.is_none();
                let dimmed = |hover: String| text_with("desktop.download.dimmed", &[("hover", &hover), ("why", why.as_deref().unwrap_or(""))]);
                let download_hover = crate::text::keyed(&text("desktop.add.downloadIt.hover"));
                let download = if ready { widgets::default_button(ui, &text("desktop.add.download")) } else { ui.add_enabled(false, egui::Button::new(text("desktop.add.download")).min_size(widgets::BUTTON_SIZE)) };
                if download.on_hover_text(&download_hover).on_disabled_hover_text(dimmed(download_hover.clone())).clicked() {
                    action = self.submit_torrent(true);
                }
                let add_hover = text("desktop.add.addIt.hover");
                let add = ui.add_enabled(ready, egui::Button::new(text("desktop.add.add")).min_size(widgets::BUTTON_SIZE));
                if add.on_hover_text(&add_hover).on_disabled_hover_text(dimmed(add_hover.clone())).clicked() {
                    action = self.submit_torrent(false);
                }
            }
            // With nothing else to do, Cancel is the default (Return presses it).
            let cancel = if failed { widgets::default_button(ui, &text("desktop.add.cancel")) } else { widgets::button(ui, &text("desktop.add.cancel")) };
            if cancel.on_hover_text(text("desktop.add.cancel.hover")).clicked() {
                action = Some(Action::Close);
            }
        });
        if action.is_none() && !ui.ctx().egui_wants_keyboard_input() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            action = if failed { Some(Action::Close) } else { self.submit_torrent(true) };
        }
        action
    }

    /// Adds the torrent with the files ticked, and closes; nothing while it can't be added yet.
    fn submit_torrent(&mut self, start: bool) -> Option<Action> {
        let folder = self.folder.clone();
        let t = self.torrent.as_mut()?;
        if t.not_ready(&folder).is_some() {
            return None;
        }
        t.add(&self.manager, &folder, start)?;
        Some(Action::Close)
    }
}

impl NewDownload {
    /// The zip's part of the window: its files to pick, Save to, and Cancel · Add · Download (§22).
    fn zip_ui(&mut self, ui: &mut Ui, width: f32) -> Option<Action> {
        let mut action = None;
        let name = self.name.trim().to_string();
        let Some(z) = self.zip.as_mut() else { return None };
        z.ui(ui, LABELS, width, &mut self.folder, &name);
        let why = z.not_ready();
        // While its list is read, and with every file ticked, Add and Download take the whole zip.
        let picking = z.pick().is_some();
        let reading = z.reading();
        if let Some(w) = &why {
            ui.add_space(4.0);
            why_line(ui, w);
        }
        ui.add_space(ABOVE_BUTTONS);
        buttons(ui, |ui| {
            let ready = why.is_none();
            let dimmed = |hover: String| text_with("desktop.download.dimmed", &[("hover", &hover), ("why", why.as_deref().unwrap_or(""))]);
            let download_hover = crate::text::keyed(&text(if reading {
                "desktop.zip.downloadWhole.hover"
            } else if picking {
                "desktop.zip.download.hover"
            } else {
                "desktop.add.downloadIt.hover"
            }));
            let download = if ready { widgets::default_button(ui, &text("desktop.add.download")) } else { ui.add_enabled(false, egui::Button::new(text("desktop.add.download")).min_size(widgets::BUTTON_SIZE)) };
            if download.on_hover_text(&download_hover).on_disabled_hover_text(dimmed(download_hover.clone())).clicked() {
                action = self.submit_zip(true);
            }
            let add_hover = text(if reading { "desktop.zip.addWhole.hover" } else { "desktop.add.addIt.hover" });
            let add = ui.add_enabled(ready, egui::Button::new(text("desktop.add.add")).min_size(widgets::BUTTON_SIZE));
            if add.on_hover_text(&add_hover).on_disabled_hover_text(dimmed(add_hover.clone())).clicked() {
                action = self.submit_zip(false);
            }
            if widgets::button(ui, &text("desktop.add.cancel")).on_hover_text(text("desktop.add.cancel.hover")).clicked() {
                action = Some(Action::Close);
            }
        });
        if action.is_none() && !ui.ctx().egui_wants_keyboard_input() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            action = self.submit_zip(true);
        }
        action
    }

    /// Adds the zip's ticked files; with every file ticked, or before its list is in, the whole zip as any file.
    fn submit_zip(&mut self, start: bool) -> Option<Action> {
        let z = self.zip.as_ref()?;
        if z.not_ready().is_some() {
            return None;
        }
        let Some(pick) = z.pick() else { return self.submit(start) };
        let link = PendingLink {
            url: self.link.trim().to_string(),
            name: Some(self.name.trim().to_string()).filter(|n| !n.is_empty()),
            size: self.probed,
            early: self.early.take().map(|(token, _)| token),
            zip: Some(pick),
            ..Default::default()
        };
        Some(Action::Add { links: vec![link], folder: self.folder.clone(), connections: self.connections, start })
    }

    /// The zip's files, while the link is a zip whose server sends ranges (the tests look at them).
    pub fn zip_files(&mut self) -> Option<&mut super::zip_files::ZipFiles> {
        self.zip.as_mut()
    }

    /// The link is a zip its server sends only whole.
    pub fn whole_zip(&self) -> bool {
        self.whole_zip
    }
}

impl Drop for NewDownload {
    /// Closed without adding: what was fetched is thrown away.
    fn drop(&mut self) {
        self.drop_early();
    }
}
