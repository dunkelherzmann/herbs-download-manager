//! New Download (§5.1, design/desktop/new-download.png): Link, Mirrors, Name, Save to, Connections, Size, Stream, and
//! Cancel · Add · Download. Half a second after the link stops changing its server is asked about it (A6); a
//! resumable file starts downloading at once into the chosen folder, and Add or Download adopts what's in
//! (enhancements.md); Cancel throws it away.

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

pub const SIZE: egui::Vec2 = vec2(600.0, 420.0);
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
        };
        if let Some(l) = link {
            w.link = l;
            w.changed = Some(Instant::now() - SETTLE);
        }
        w
    }

    fn is_stream(&self) -> bool {
        hd_core::media::download::is_stream_link(self.link.trim())
    }

    /// The link changed: forget what was asked and what was fetched for it.
    fn link_changed(&mut self) {
        self.page = false;
        self.waiting = None;
        self.probe = None;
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
            if hd_core::links::find(&url).is_empty() {
                self.size_text.clear();
            } else {
                self.size_text = text("desktop.add.checking");
                let manager = self.manager.clone();
                self.probe = Some(Job::spawn(ctx, move || manager.probe(&url)));
            }
        } else if let Some(at) = self.changed {
            ctx.request_repaint_after(SETTLE.saturating_sub(at.elapsed()));
        }
        if let Some(answer) = self.probe.as_ref().and_then(Job::take) {
            self.probe = None;
            self.answer(answer);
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

    fn answer(&mut self, answer: Result<Probe, String>) {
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
        };
        Some(Action::Add { links: vec![link], folder: self.folder.clone(), connections: self.connections, start })
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Action> {
        self.poll(ui.ctx());
        let mut action = None;
        let width = ui.available_width() - LABELS - ui.spacing().item_spacing.x;
        let gap = 8.0;
        widgets::form_row(ui, &text("desktop.add.link"), LABELS, |ui| {
            let link = widgets::field(ui, egui::TextEdit::singleline(&mut self.link).hint_text(LINK_HINT).desired_width(width), &text("desktop.add.link"));
            if self.focus {
                link.request_focus();
                self.focus = false;
            }
            if link.on_hover_text(text("desktop.add.link.hover")).changed() {
                self.link_changed();
            }
        });
        ui.add_space(gap);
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
        widgets::form_row(ui, &text("desktop.add.connections"), LABELS, |ui| {
            egui::ComboBox::from_id_salt("connections").icon(crate::widgets::chevron)
                .selected_text(self.connections.to_string())
                .width(70.0)
                .show_ui(ui, |ui| {
                    for n in 1..=32 {
                        ui.selectable_value(&mut self.connections, n, n.to_string());
                    }
                })
                .response
                .on_hover_text(text("desktop.add.connections.hover"));
        });
        ui.add_space(gap);
        widgets::form_row(ui, &text("desktop.add.size"), LABELS, |ui| {
            let line = vec2(width, ui.spacing().interact_size.y + 4.0);
            ui.allocate_ui_with_layout(line, egui::Layout::left_to_right(egui::Align::Center), |ui| widgets::dim(ui, &self.size_text));
        });
        ui.add_space(gap);
        let stream = self.is_stream();
        widgets::form_row(ui, &text("desktop.add.stream"), LABELS, |ui| {
            let line = vec2(width, ui.spacing().interact_size.y + 4.0);
            ui.allocate_ui_with_layout(line, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add_enabled(stream, crate::widgets::Tick::new(&mut self.sound_only, text("desktop.add.soundOnly")))
                    .on_hover_text(text("desktop.add.soundOnly.hover"))
                    .on_disabled_hover_text(text("desktop.add.soundOnly.hover"));
            });
        });
        ui.add_space(14.0);
        widgets::bottom_row(ui, |ui| {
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

impl Drop for NewDownload {
    /// Closed without adding: what was fetched is thrown away.
    fn drop(&mut self) {
        self.drop_early();
    }
}
