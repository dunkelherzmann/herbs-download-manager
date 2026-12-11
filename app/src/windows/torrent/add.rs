//! New Download for a torrent (Part I §19, design/desktop/mdm-features/torrent-add.png, torrent-add-magnet.png): what
//! New Download shows under the link when the link is a magnet link or a `.torrent`: the torrent's name and size, its
//! files as a tree to tick, "12 of 14 files · 3.8 GB" and Save to with the folder named after the torrent. A magnet
//! link first waits for a peer to send the details, up to a minute.

use std::path::{Path, PathBuf};

use egui::{Align, Layout, RichText, Ui, vec2};
use hd_core::format;
use hd_core::manager::{Manager, NewTorrent};
use hd_core::torrent::{Details, Node, summary, tree};

use super::tree::{self as files_tree, Folders};
use crate::icons::{self, Icon};
use crate::text::{plural, text, text_with};
use crate::work::Job;
use crate::{theme, widgets};

/// The most lines the tree shows before it scrolls; it's as tall as its lines up to this, ending on a whole line.
const TREE_LINES: usize = 9;
/// The height of the place the details come into while they're asked for (torrent-add-magnet.png).
const WAITING: f32 = 272.0;

pub struct TorrentAdd {
    /// The link its details were asked for.
    pub asked: String,
    job: Option<Job<Result<Details, String>>>,
    pub details: Option<Details>,
    /// Why there are no details: no peer sent them in a minute, a damaged file.
    pub error: Option<String>,
    nodes: Vec<Node>,
    pub chosen: Vec<usize>,
    folders: Folders,
    /// A file of the torrent already in the folder it would go into, for the folder last looked at.
    in_use: Option<(PathBuf, Option<String>)>,
}

impl TorrentAdd {
    /// Starts asking for `link`'s details (a magnet link waits for a peer; a `.torrent` is read).
    pub fn ask(ctx: &egui::Context, manager: &Manager, link: &str) -> TorrentAdd {
        let manager = manager.clone();
        let asked = link.trim().to_string();
        let to_ask = asked.clone();
        TorrentAdd {
            asked,
            job: Some(Job::spawn(ctx, move || manager.torrent_details(&to_ask))),
            details: None,
            error: None,
            nodes: Vec::new(),
            chosen: Vec::new(),
            folders: Folders::default(),
            in_use: None,
        }
    }

    pub fn waiting(&self) -> bool {
        self.job.is_some()
    }

    /// Reads the answer once it's in.
    pub fn poll(&mut self) {
        let Some(answer) = self.job.as_ref().and_then(Job::take) else { return };
        self.job = None;
        match answer {
            Ok(d) => {
                self.nodes = tree(&d.files);
                self.chosen = d.files.iter().map(|f| f.index).collect();
                self.details = Some(d);
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// Why Add and Download are dimmed, or `None` when they can add it.
    pub fn not_ready(&mut self, folder: &Path) -> Option<String> {
        if self.waiting() {
            return Some(text("torrentWindow.waitingWhy"));
        }
        self.details.as_ref()?;
        if self.chosen.is_empty() {
            return Some(text("torrentWindow.noneChosenWhy"));
        }
        self.file_in_use(folder)
    }

    /// The torrent never writes over a file already there (§19): named before it's added, so another folder can be
    /// chosen. Looked at again only when the folder changes.
    fn file_in_use(&mut self, folder: &Path) -> Option<String> {
        let d = self.details.as_ref()?;
        if self.in_use.as_ref().is_none_or(|(f, _)| f != folder) {
            let into = d.folder_in(folder);
            let first = d.in_use(&into).into_iter().next().map(|p| {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let place = p.parent().map(|f| crate::list::tilde(f, crate::list::home().as_deref())).unwrap_or_default();
                hd_core::language::text_with("torrent.inUse", &[("name", &name), ("folder", &place)])
            });
            self.in_use = Some((folder.to_path_buf(), first));
        }
        self.in_use.as_ref().and_then(|(_, w)| w.clone())
    }

    /// Adds it with the files ticked; returns its id.
    pub fn add(&self, manager: &Manager, folder: &Path, start: bool) -> Option<u64> {
        let details = self.details.clone()?;
        let all = self.chosen.len() == details.files.len();
        let chosen = (!all).then(|| self.chosen.clone());
        Some(manager.add_torrent(NewTorrent { details, folder: folder.to_path_buf(), chosen, start, existing: false }))
    }

    /// Torrent:, Files:, the line under them and Save to, under the link. `labels` is the labels' width.
    pub fn ui(&mut self, ui: &mut Ui, labels: f32, width: f32, folder: &mut PathBuf) {
        let gap = 8.0;
        let line = vec2(width, ui.spacing().interact_size.y + 4.0);
        let TorrentAdd { details, nodes, chosen, folders, error, asked, .. } = self;
        if let Some(d) = details.as_ref() {
            let files = plural("torrentWindow.fileCount", d.files.len() as u64, &[]);
            let size = text_with("torrentWindow.sizeFiles", &[("size", &format::bytes(d.size())), ("files", &files)]);
            widgets::form_row(ui, &text("torrentWindow.torrent"), labels, |ui| {
                ui.allocate_ui_with_layout(line, Layout::left_to_right(Align::Center), |ui| {
                    let (glyph, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                    icons::paint(ui.painter(), glyph, 16.0, Icon::Magnet, theme::of(ui).secondary);
                    ui.add(egui::Label::new(theme::bold(RichText::new(&d.name))).truncate()).on_hover_text(&d.name);
                    ui.add_space(10.0);
                    widgets::dim(ui, &size);
                });
            });
            ui.add_space(gap);
            let mut changed = None;
            let height = files_tree::fitted_height(ui, nodes, folders, TREE_LINES);
            widgets::form_row(ui, &text("torrentWindow.files"), labels, |ui| {
                // Top down: in the row's left-to-right layout the table's rows went beside its titles.
                ui.allocate_ui_with_layout(vec2(width, height), Layout::top_down(Align::Min), |ui| {
                    changed = files_tree::show(ui, "torrent add files", nodes, chosen, folders, None, height);
                });
            });
            if let Some(c) = changed {
                *chosen = c;
            }
            ui.add_space(4.0);
            widgets::form_row(ui, "", labels, |ui| {
                ui.allocate_ui_with_layout(line, Layout::left_to_right(Align::Center), |ui| {
                    widgets::dim(ui, summary(&d.files, chosen));
                });
            });
            ui.add_space(gap);
            let base = folder.clone();
            let mut shown = d.folder_in(&base);
            let own = shown != base;
            widgets::form_row(ui, &text("desktop.add.saveTo"), labels, |ui| {
                ui.vertical(|ui| {
                    ui.allocate_ui(line, |ui| {
                        if widgets::folder_row(ui, &mut shown, &text("desktop.add.folderIt.hover"), &text("desktop.add.chooseIt.hover"), &text("desktop.add.choose.title"), &text("desktop.add.choose")) {
                            *folder = shown.clone();
                        }
                    });
                    if own {
                        widgets::dim(ui, text("torrentWindow.ownFolder"));
                    }
                });
            });
            // Free space between the note and the buttons, as torrent-add.png has, so Add's hover text covers none of it.
            ui.add_space(24.0);
            return;
        }
        // Waiting for the details, or none came: a framed panel where the tree goes says so (torrent-add-magnet.png).
        let p = theme::of(ui);
        widgets::form_row(ui, "", labels, |ui| {
            egui::Frame::new().fill(p.bar).stroke(egui::Stroke::new(1.0, p.separator)).corner_radius(8).show(ui, |ui| {
                ui.allocate_ui_with_layout(vec2(width - 2.0, WAITING - 2.0), Layout::top_down(Align::Center), |ui| {
                    ui.set_min_size(vec2(width - 2.0, WAITING - 2.0));
                    ui.add_space(WAITING / 2.0 - 48.0);
                    let magnet = asked.to_ascii_lowercase().starts_with("magnet:");
                    match error {
                        Some(e) => {
                            let (glyph, _) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::hover());
                            icons::paint(ui.painter(), glyph, 26.0, Icon::Magnet, p.secondary);
                            ui.add_space(12.0);
                            ui.add(egui::Label::new(RichText::new(e.as_str()).color(p.danger)).wrap());
                        }
                        None => {
                            ui.add(egui::Spinner::new().size(24.0));
                            ui.add_space(12.0);
                            let words = if magnet { text("torrentUi.gettingDetails") } else { text("torrentUi.reading") };
                            ui.label(words);
                            if magnet {
                                widgets::dim(ui, text("torrentUi.upToAMinute"));
                            }
                        }
                    }
                });
            });
        });
    }
}
