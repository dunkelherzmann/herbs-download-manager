//! New Download for a zip on a server that sends ranges (Part I §22, design/desktop/gd3-features/zip-pick.png,
//! zip-states.png): the zip's name, its size unpacked and its count, Filter by name, its files as a tree to tick (the
//! torrent's), "4 of 1,204 files · 100 MB to download" and Save to with the folder named after the zip. While the
//! zip's list is read, a spinner says so and Add and Download take the whole zip.

use std::path::PathBuf;

use egui::{Align, Layout, RichText, Ui, vec2};
use hd_core::format;
use hd_core::manager::Manager;
use hd_core::torrent::{File, Node, tree};
use hd_core::unpack::remote::{Listing, Pick, Unlisted};

use super::torrent::tree::{self as files_tree, Folders};
use crate::icons::{self, Icon};
use crate::text::{plural, text, text_with};
use crate::work::Job;
use crate::{theme, widgets};

/// The most lines the tree shows before it scrolls, as the torrent's.
const TREE_LINES: usize = 9;
/// The height of the place the list comes into while it's read (zip-states.png): it fills the window as the list
/// would, so the buttons sit where they will.
const READING: f32 = 272.0;

pub struct ZipFiles {
    job: Option<Job<Result<Listing, Unlisted>>>,
    pub listing: Option<Listing>,
    /// The files as the tree takes them, and the tree of those the filter shows.
    files: Vec<File>,
    nodes: Vec<Node>,
    pub chosen: Vec<usize>,
    folders: Folders,
    pub filter: String,
    /// The filter the tree was made for.
    shown_for: String,
}

/// Whether a file of this name is a zip, by its ending.
pub fn is_zip(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".zip")
}

impl ZipFiles {
    /// Starts reading the list of files of the zip at `url`, `size` bytes long.
    pub fn ask(ctx: &egui::Context, manager: &Manager, url: &str, size: u64) -> ZipFiles {
        let (manager, url) = (manager.clone(), url.to_string());
        ZipFiles {
            job: Some(Job::spawn(ctx, move || manager.list_zip(&url, size))),
            listing: None,
            files: Vec::new(),
            nodes: Vec::new(),
            chosen: Vec::new(),
            folders: Folders::default(),
            filter: String::new(),
            shown_for: String::new(),
        }
    }

    pub fn reading(&self) -> bool {
        self.job.is_some()
    }

    /// Reads the answer once it's in: `false` when the zip's files can't be listed, so New Download shows as for any
    /// file.
    pub fn poll(&mut self) -> bool {
        let Some(answer) = self.job.as_ref().and_then(Job::take) else { return true };
        self.job = None;
        match answer {
            Ok(l) => {
                self.files = l.tree_files();
                self.chosen = l.files.iter().map(|f| f.index).collect();
                self.nodes = tree(&self.files);
                self.listing = Some(l);
                true
            }
            Err(_) => false,
        }
    }

    /// What is downloaded for the files ticked; `None` while the list is read or with every file ticked, when the
    /// whole zip is downloaded and kept.
    pub fn pick(&self) -> Option<Pick> {
        let l = self.listing.as_ref()?;
        (self.chosen.len() < l.files.len()).then(|| l.pick(&self.chosen))
    }

    /// Why Add and Download are dimmed, or `None` when they can add it.
    pub fn not_ready(&self) -> Option<String> {
        (self.listing.is_some() && self.chosen.is_empty()).then(|| text("torrentWindow.noneChosenWhy"))
    }

    /// The tree of the files whose path holds the filter's text, ignoring case; ticks stay as they are.
    fn refilter(&mut self) {
        if self.shown_for == self.filter {
            return;
        }
        self.shown_for = self.filter.clone();
        let needle = self.filter.trim().to_lowercase();
        let shown: Vec<File> = self.files.iter().filter(|f| needle.is_empty() || f.path.join("/").to_lowercase().contains(&needle)).cloned().collect();
        self.nodes = tree(&shown);
    }

    /// Zip:, Files: with the filter and the tree, the line under them and Save to, under the link; or the spinner
    /// while the list is read. `name` is the zip's, `labels` the labels' width.
    pub fn ui(&mut self, ui: &mut Ui, labels: f32, width: f32, folder: &mut PathBuf, name: &str) {
        let gap = 8.0;
        let line = vec2(width, ui.spacing().interact_size.y + 4.0);
        let p = theme::of(ui);
        if self.listing.is_none() {
            widgets::form_row(ui, "", labels, |ui| {
                egui::Frame::new().fill(p.bar).stroke(egui::Stroke::new(1.0, p.separator)).corner_radius(8).show(ui, |ui| {
                    ui.allocate_ui_with_layout(vec2(width - 2.0, READING - 2.0), Layout::top_down(Align::Center), |ui| {
                        ui.set_min_size(vec2(width - 2.0, READING - 2.0));
                        ui.add_space(READING / 2.0 - 40.0);
                        ui.add(egui::Spinner::new().size(24.0));
                        ui.add_space(12.0);
                        ui.label(text("desktop.zip.reading"));
                        widgets::dim(ui, text("desktop.zip.readingEnd"));
                    });
                });
            });
            ui.add_space(24.0);
            return;
        }
        self.refilter();
        let ZipFiles { listing, nodes, chosen, folders, filter, .. } = self;
        let Some(l) = listing.as_ref() else { return };
        let count = plural("torrentWindow.fileCount", l.files.len() as u64, &[]);
        let about = text_with("desktop.zip.about", &[("size", &format::bytes(l.unpacked())), ("files", &count)]);
        widgets::form_row(ui, &text("desktop.zip.zip"), labels, |ui| {
            ui.allocate_ui_with_layout(line, Layout::left_to_right(Align::Center), |ui| {
                let (glyph, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                icons::paint(ui.painter(), glyph, 16.0, Icon::Compressed, p.secondary);
                ui.add(egui::Label::new(theme::bold(RichText::new(name))).truncate()).on_hover_text(name);
                ui.add_space(10.0);
                widgets::dim(ui, &about);
            });
        });
        ui.add_space(gap);
        let mut changed = None;
        let height = files_tree::fitted_height(ui, nodes, folders, TREE_LINES);
        widgets::form_row(ui, &text("torrentWindow.files"), labels, |ui| {
            ui.allocate_ui_with_layout(vec2(width, height + line.y + gap), Layout::top_down(Align::Min), |ui| {
                // Half the tree's width, as Finder's and the mockup's search field.
                widgets::search_field(ui, egui::TextEdit::singleline(filter).hint_text(text("desktop.zip.filter")).desired_width(width / 2.0), &text("desktop.zip.filter"))
                    .on_hover_text(text("desktop.zip.filter.hover"));
                ui.add_space(gap);
                changed = files_tree::show(ui, "zip files", nodes, chosen, folders, None, height);
            });
        });
        if let Some(c) = changed {
            *chosen = c;
        }
        ui.add_space(4.0);
        let picked = plural("desktop.zip.picked", l.files.len() as u64, &[("chosen", &chosen.len().to_string()), ("size", &format::bytes(l.to_download(chosen)))]);
        widgets::form_row(ui, "", labels, |ui| {
            ui.allocate_ui_with_layout(line, Layout::left_to_right(Align::Center), |ui| {
                widgets::dim(ui, picked);
            });
        });
        ui.add_space(gap);
        let base = folder.clone();
        let stem = name.strip_suffix(".zip").or_else(|| name.get(..name.len().saturating_sub(4))).unwrap_or(name);
        let mut shown = base.join(stem);
        widgets::form_row(ui, &text("desktop.add.saveTo"), labels, |ui| {
            ui.vertical(|ui| {
                ui.allocate_ui(line, |ui| {
                    if widgets::folder_row(ui, &mut shown, &text("desktop.add.folderIt.hover"), &text("desktop.add.chooseIt.hover"), &text("desktop.add.choose.title"), &text("desktop.add.choose")) {
                        *folder = shown.clone();
                    }
                });
                ui.add(egui::Label::new(RichText::new(text("desktop.zip.ownFolder")).color(p.secondary)).wrap());
            });
        });
        ui.add_space(24.0);
    }
}
