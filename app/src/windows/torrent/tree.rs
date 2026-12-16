//! A torrent's files as a tree with checkboxes (New Download for a torrent, and its Files tab; Part I §19): folders
//! first, each with the size of what's in it and a box that ticks all of it (a dash while only some of it is ticked),
//! ▸ and ▾ to close and open it, and a monochrome icon on each line (a folder, or the file's kind as in the list's
//! Name column). In the Files tab each line also has its progress (green once it's all there), or "Skipped".

use std::collections::{HashMap, HashSet};

use egui::{Align, Layout, RichText, Sense, Ui, vec2};
use egui_extras::{Column, TableBuilder};
use hd_core::format::{self, FileKind};
use hd_core::torrent::Node;

use crate::icons::{self, Icon};
use crate::text::{plural, text_with};
use crate::{theme, widgets};

/// Each line's height, and how far a level is set in.
const LINE: f32 = 24.0;
const INDENT: f32 = 20.0;
/// The width of a folder's ▸ or ▾.
const DISCLOSURE: f32 = 16.0;

/// What a tree keeps between frames: the folders closed, by their path in the torrent.
#[derive(Default)]
pub struct Folders {
    closed: HashSet<String>,
}

impl Folders {
    pub fn is_open(&self, path: &str) -> bool {
        !self.closed.contains(path)
    }
}

/// One line of the tree as it's drawn.
struct Line<'a> {
    node: &'a Node,
    depth: usize,
    path: String,
}

fn lines<'a>(nodes: &'a [Node], depth: usize, parent: &str, folders: &Folders, out: &mut Vec<Line<'a>>) {
    for node in nodes {
        let path = if parent.is_empty() { node.name.clone() } else { format!("{parent}/{}", node.name) };
        let open = node.file.is_none() && folders.is_open(&path);
        out.push(Line { node, depth, path: path.clone() });
        if open {
            lines(&node.children, depth + 1, &path, folders, out);
        }
    }
}

/// Each file's bytes it has, for the Files tab's progress.
pub type Progress = HashMap<usize, u64>;

/// The tree's height for its lines, `most` at the most, so it ends on a whole line: its titles, its lines and its
/// frame (each line is `LINE` and the table's spacing).
pub fn fitted_height(ui: &Ui, nodes: &[Node], folders: &Folders, most: usize) -> f32 {
    let mut shown = Vec::new();
    lines(nodes, 0, "", folders, &mut shown);
    let spacing = ui.spacing().item_spacing.y;
    (shown.len().clamp(1, most.max(1)) + 1) as f32 * (LINE + spacing) - spacing + 2.0
}

/// Draws the tree in `height`; returns the files chosen once a box was ticked or unticked.
pub fn show(ui: &mut Ui, id: &str, nodes: &[Node], chosen: &[usize], folders: &mut Folders, progress: Option<&Progress>, height: f32) -> Option<Vec<usize>> {
    let p = theme::of(ui);
    // A set: a torrent may have thousands of files, each asked about on every frame.
    let set: std::collections::HashSet<usize> = chosen.iter().copied().collect();
    let mut shown = Vec::new();
    lines(nodes, 0, "", folders, &mut shown);
    let mut changed: Option<Vec<usize>> = None;
    let mut toggled: Option<String> = None;
    widgets::framed(ui, height, |ui| {
        let width = ui.available_width() - ui.spacing().item_spacing.x * 3.0;
        let left = ui.cursor().left();
        let mut band = egui::Rect::NOTHING;
        let mut drawn = Vec::new();
        // The table only as tall as its whole lines: the frame goes on to the bottom, no line is cut in half.
        let spacing = ui.spacing().item_spacing.y;
        let pitch = LINE + spacing;
        let whole = ((((ui.available_height() + spacing) / pitch + 0.01).floor() - 1.0).max(1.0) + 1.0) * pitch - spacing;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), whole))));
        // The stripes reach the frame's line, never over it (`widgets::framed`'s margin is 4 by 1).
        child.set_clip_rect(ui.max_rect().expand2(vec2(4.0, 1.0)).intersect(ui.clip_rect()));
        // Scrolling (and room for its bar) only when the lines don't all fit, so the stripes run to the frame.
        let scrolls = shown.len() as f32 * pitch - spacing > whole - pitch + 0.5;
        // No fade at the bottom: the last whole line shows in full, as a list's lines do in the system's own lists.
        child.spacing_mut().scroll.fade.strength = 0.0;
        let mut table = TableBuilder::new(&mut child).id_salt(id).striped(true).auto_shrink(false).vscroll(scrolls).cell_layout(Layout::left_to_right(Align::Center));
        let size_width = 84.0;
        let bar_width = if progress.is_some() { 170.0 } else { 0.0 };
        table = table.column(Column::exact((width - size_width - bar_width).max(120.0)));
        // The last column takes what's left, so the stripes run to the frame.
        if progress.is_some() {
            table = table.column(Column::exact(size_width)).column(Column::remainder());
        } else {
            table = table.column(Column::remainder());
        }
        let mut titles = vec![crate::text::text("torrentWindow.name"), crate::text::text("torrentWindow.size")];
        if progress.is_some() {
            titles.push(crate::text::text("torrentWindow.progress"));
        }
        table
            .header(LINE, |mut h| {
                for title in &titles {
                    h.col(|ui| {
                        band = band.union(ui.max_rect());
                        ui.add_space(4.0);
                        ui.label(RichText::new(title).color(p.secondary));
                    });
                }
            })
            .body(|mut body| {
                drawn = body.widths().to_vec();
                for line in &shown {
                    let n = line.node;
                    let all = n.files.iter().all(|i| set.contains(i));
                    let some = n.files.iter().any(|i| set.contains(i));
                    // Nothing of it chosen: its name and size in grey, as the mockups draw a skipped file.
                    let ink = (!some).then_some(p.secondary);
                    body.row(LINE, |mut row| {
                        row.col(|ui| {
                            ui.add_space(4.0 + line.depth as f32 * INDENT);
                            if n.file.is_none() {
                                let open = folders.is_open(&line.path);
                                if disclosure(ui, open, &n.name).clicked() {
                                    toggled = Some(line.path.clone());
                                }
                            } else {
                                // The disclosure's room and the gap after it, so a file's box lines up with a sibling folder's.
                                ui.add_space(DISCLOSURE + ui.spacing().item_spacing.x);
                            }
                            let mut on = all;
                            let (label, hover) = if n.file.is_none() {
                                let count = plural("torrentWindow.fileCount", n.files.len() as u64, &[]);
                                let label = if folders.is_open(&line.path) { n.name.clone() } else { format!("{}  ({count})", n.name) };
                                let hover = text_with("torrentWindow.folder.hover", &[("name", &n.name)]);
                                (label, format!("{hover} ({count}, {})", format::bytes(n.size)))
                            } else if progress.is_some() {
                                (n.name.clone(), text_with("torrentWindow.file.hover", &[("name", &n.name)]))
                            } else {
                                (n.name.clone(), text_with("torrentWindow.addFile.hover", &[("name", &n.name)]))
                            };
                            let tick = ui.add(widgets::Tick::new(&mut on, "").partly(some && !all));
                            let name = n.name.clone();
                            tick.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, all, &name));
                            if tick.on_hover_text(&hover).changed() {
                                let mut next: Vec<usize> = chosen.iter().copied().filter(|i| !n.files.contains(i)).collect();
                                if !all {
                                    next.extend(n.files.iter().copied());
                                }
                                next.sort_unstable();
                                changed = Some(next);
                            }
                            let icon = if n.file.is_none() { Icon::Folder } else { Icon::of_kind(FileKind::of(&n.name)) };
                            let (glyph, _) = ui.allocate_exact_size(vec2(18.0, LINE), Sense::hover());
                            icons::paint(ui.painter(), glyph, 15.0, icon, p.secondary);
                            ui.add(egui::Label::new(inked(&label, ink)).truncate().selectable(false)).on_hover_text(&label);
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(inked(&format::bytes(n.size), ink)).selectable(false));
                        });
                        if let Some(have) = progress {
                            row.col(|ui| progress_cell(ui, n, &set, have));
                        }
                    });
                }
            });
        widgets::title_lines(ui, left, &drawn, band, 1);
    });
    if let Some(path) = toggled
        && !folders.closed.remove(&path)
    {
        folders.closed.insert(path);
    }
    changed
}

/// A line's words, in `ink` when given (a skipped file's grey), else in the text's own colour.
fn inked(words: &str, ink: Option<egui::Color32>) -> RichText {
    let t = RichText::new(words);
    if let Some(c) = ink { t.color(c) } else { t }
}

/// ▸ or ▾ before a folder: closes or opens it.
fn disclosure(ui: &mut Ui, open: bool, name: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(DISCLOSURE, LINE), Sense::click());
    let hover = if open { text_with("torrentWindow.closeFolder", &[("name", name)]) } else { text_with("torrentWindow.openFolder", &[("name", name)]) };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &hover));
    let color = theme::of(ui).secondary;
    let c = rect.center();
    let points = if open {
        vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)]
    } else {
        vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)]
    };
    ui.painter().add(egui::Shape::convex_polygon(points, color, egui::Stroke::NONE));
    response.on_hover_text(hover)
}

/// A line's bar and percentage, or "Skipped" for files not chosen.
fn progress_cell(ui: &mut Ui, n: &Node, chosen: &std::collections::HashSet<usize>, have: &Progress) {
    let p = theme::of(ui);
    let picked: Vec<usize> = n.files.iter().copied().filter(|i| chosen.contains(i)).collect();
    if picked.is_empty() {
        ui.label(RichText::new(crate::text::text("torrentWindow.skipped")).color(p.secondary));
        return;
    }
    let size = size_of(n, &picked);
    let got: u64 = picked.iter().map(|i| have.get(i).copied().unwrap_or(0)).sum();
    let fraction = if size == 0 { 1.0 } else { (got as f64 / size as f64).min(1.0) };
    let percent = format!("{}%", (fraction * 100.0).floor() as u32);
    let (rect, _) = ui.allocate_exact_size(vec2(96.0, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, p.capsule);
    let mut done = rect;
    done.set_width(rect.width() * fraction as f32);
    // Green once all of it is there, as the segments bar shows a finished part.
    let fill = if got >= size { p.success } else { theme::accent(ui.visuals().dark_mode) };
    ui.painter().rect_filled(done, 3.0, fill);
    ui.add_space(6.0);
    ui.add(egui::Label::new(percent).selectable(false));
}

/// The size of the files `picked` under `n`.
fn size_of(n: &Node, picked: &[usize]) -> u64 {
    match n.file {
        Some(i) => if picked.contains(&i) { n.size } else { 0 },
        None => n.children.iter().map(|c| size_of(c, picked)).sum(),
    }
}
