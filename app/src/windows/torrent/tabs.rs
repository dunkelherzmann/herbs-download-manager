//! A torrent's Download window (Part I §19, design/desktop/mdm-features/torrent-info.png and the other torrent-*
//! pictures): Info with the hash, pieces and what it shared; Files, ticked or unticked while it runs; Peers; Trackers.
//! Options is the window's own, without Checksum.

use egui::{Button, RichText, Ui, vec2};
use egui_extras::{Column, TableBuilder};
use hd_core::format;
use hd_core::manager::{Detail, Status, TorrentView};
use hd_core::torrent::{File, tree};

use super::tree::{self as files_tree, Folders, Progress};
use crate::text::{plural, text, text_with};
use crate::{theme, widgets};

/// What the tabs keep between frames.
#[derive(Default)]
pub struct State {
    pub folders: Folders,
    /// Why the files chosen last couldn't be, shown under the tree.
    pub choose_error: Option<String>,
}

/// The torrent's files, as the core's tree takes them.
pub fn files_of(view: &TorrentView) -> Vec<File> {
    view.files.iter().map(|f| File { index: f.index, path: f.path.split('/').map(String::from).collect(), size: f.size }).collect()
}

pub fn chosen_of(view: &TorrentView) -> Vec<usize> {
    view.files.iter().filter(|f| f.chosen).map(|f| f.index).collect()
}

/// "1,204" with the language's thousands mark.
fn grouped(n: u64) -> String {
    crate::windows::download::grouped(n)
}

/// Info: the link, folder, the size of the files chosen, the hash to copy, pieces, what it shared, the dates.
pub fn info(ui: &mut Ui, d: &Detail, view: &TorrentView, now: i64) {
    let r = &d.row;
    let finished = r.status == Status::Finished;
    let files = files_of(view);
    let chosen = chosen_of(view);
    let total: u64 = files.iter().map(|f| f.size).sum();
    let picked: u64 = files.iter().filter(|f| chosen.contains(&f.index)).map(|f| f.size).sum();
    let count = plural("torrentWindow.chosenOf", files.len() as u64, &[("chosen", &chosen.len().to_string())]);
    let size = text_with("torrentWindow.sizeChosen", &[("size", &format::bytes(picked)), ("total", &format::bytes(total)), ("count", &count)]);
    let pieces = text_with("torrentWindow.piecesOf", &[("have", &grouped(view.pieces_have as u64)), ("total", &grouped(view.pieces as u64))]);
    let shared = text_with("torrentWindow.sharedRatio", &[("bytes", &format::bytes(view.uploaded)), ("ratio", &decimal(format!("{:.2}", view.ratio)))]);
    let secondary = theme::of(ui).secondary;
    egui::Grid::new("torrent info").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
        let plain = |ui: &mut Ui, label: &str, value: &str, dim: bool| {
            widgets::form_label_dim(ui, label, 110.0);
            let words = if dim { RichText::new(value).color(secondary) } else { RichText::new(value) };
            ui.add(egui::Label::new(words).truncate().selectable(true)).on_hover_text(value);
            ui.end_row();
        };
        plain(ui, &text("desktop.download.link"), &r.url, false);
        plain(ui, &text("desktop.download.folder"), &crate::list::tilde(&r.folder, crate::list::home().as_deref()), false);
        plain(ui, &text("desktop.download.size"), &size, false);
        widgets::form_label_dim(ui, &text("torrentWindow.hash"), 110.0);
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(RichText::new(&view.hash).monospace()).selectable(true));
            ui.add_space(8.0);
            if widgets::button(ui, &text("torrentWindow.copy")).on_hover_text(text("torrentWindow.copy.hover")).clicked() {
                ui.ctx().copy_text(view.hash.clone());
            }
        });
        ui.end_row();
        plain(ui, &text("torrentWindow.pieces"), &pieces, false);
        plain(ui, &text("torrentWindow.shared"), &shared, false);
        plain(ui, &text("desktop.download.added"), &crate::list::date_text(Some(r.added), now), false);
        let done = if finished { crate::list::date_text(r.finished, now) } else { text("desktop.download.notYet") };
        plain(ui, &text("desktop.download.finished"), &done, !finished);
    });
}

/// Stop Sharing's hover text, with what the row will read.
pub fn stop_hover(view: &TorrentView) -> String {
    text_with("torrentWindow.stopSharing.hover", &[("ratio", &decimal(format!("{:.1}", view.ratio)))])
}

/// Files: the tree with each line's progress; ticking or unticking applies at once. Returns the files chosen when
/// a box changed.
pub fn files(ui: &mut Ui, view: &TorrentView, state: &mut State) -> Option<Vec<usize>> {
    let files = files_of(view);
    let nodes = tree(&files);
    let chosen = chosen_of(view);
    let have: Progress = view.files.iter().map(|f| (f.index, f.have)).collect();
    let height = ui.available_height() - if state.choose_error.is_some() { 30.0 } else { 0.0 };
    let changed = files_tree::show(ui, "torrent files", &nodes, &chosen, &mut state.folders, Some(&have), height);
    if let Some(e) = &state.choose_error {
        ui.add_space(8.0);
        ui.label(RichText::new(e).color(theme::of(ui).danger));
    }
    match changed {
        Some(c) if c.is_empty() => {
            state.choose_error = Some(text("torrentWindow.noneChosenWhy"));
            None
        }
        other => other,
    }
}

/// Peers: address, client and speeds; the peers that take only encrypted connections can't be reached yet.
pub fn peers(ui: &mut Ui, view: &TorrentView, running: bool) {
    let rows: Vec<[String; 4]> = view
        .peers
        .iter()
        .map(|p| [p.address.clone(), p.client.clone().unwrap_or_default(), speed(p.down), speed(p.up)])
        .collect();
    let height = ui.available_height() - 30.0;
    widgets::framed(ui, height, |ui| {
        table(ui, "torrent peers", &[&text("torrentWindow.address"), &text("torrentWindow.client"), &text("torrentWindow.down"), &text("torrentWindow.up")], &[0.34, 0.3, 0.18], &rows);
        if rows.is_empty() {
            empty(ui, &if running { text("torrentWindow.noPeersYet") } else { text("torrentWindow.noPeersNow") });
        }
    });
    ui.add_space(8.0);
    widgets::dim(ui, text("torrentWindow.encrypted"));
}

/// A peer's speed: "820 KB/s", and "0 B/s" rather than the core's "0 bytes/s", which reads long in a column of
/// speeds (`format::bytes` names bytes in full for sizes everywhere else).
fn speed(bytes_per_second: u64) -> String {
    if bytes_per_second < 1_000 { format!("{bytes_per_second} B/s") } else { format!("{}/s", format::bytes(bytes_per_second)) }
}

/// Trackers: by address (librqbit tells nothing of each tracker's state, §19). Peers also come from the DHT and
/// from other peers.
pub fn trackers(ui: &mut Ui, view: &TorrentView) {
    let rows: Vec<[String; 1]> = view.trackers.iter().map(|t| [t.clone()]).collect();
    let height = ui.available_height() - 30.0;
    widgets::framed(ui, height, |ui| {
        table(ui, "torrent trackers", &[&text("torrentWindow.address")], &[0.0], &rows);
        if rows.is_empty() {
            empty(ui, &text("torrentWindow.noTrackers"));
        }
    });
    ui.add_space(8.0);
    widgets::dim(ui, text("torrentWindow.alsoFrom"));
}

fn empty(ui: &mut Ui, words: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        widgets::dim(ui, words);
    });
}

/// The Options tab's line where Checksum would be.
pub fn no_checksum(ui: &mut Ui) {
    widgets::dim(ui, text("torrentWindow.noChecksum"));
}

/// A table of text cells under their titles, each cut short with the whole in its hover text.
fn table<const N: usize>(ui: &mut Ui, id: &str, titles: &[&str; N], widths: &[f32], rows: &[[String; N]]) {
    let p = theme::of(ui);
    let width = ui.available_width() - ui.spacing().item_spacing.x * N as f32;
    let left = ui.cursor().left();
    let mut band = egui::Rect::NOTHING;
    let mut drawn = Vec::new();
    // The stripes reach the frame's line, never over it (`widgets::framed`'s margin is 4 by 1), and the table
    // scrolls (with room for its bar) only when its rows don't all fit, so the stripes run to the frame.
    let spacing = ui.spacing().item_spacing.y;
    let scrolls = (rows.len() + 1) as f32 * (24.0 + spacing) - spacing > ui.available_height() + 0.5;
    ui.set_clip_rect(ui.max_rect().expand2(egui::vec2(4.0, 1.0)).intersect(ui.clip_rect()));
    ui.spacing_mut().scroll.fade.strength = 0.0;
    let mut t = TableBuilder::new(ui).id_salt(id).striped(true).auto_shrink(false).vscroll(scrolls);
    for i in 0..N {
        t = t.column(if i + 1 == N { Column::remainder() } else { Column::exact(width * widths[i]) });
    }
    t.header(24.0, |mut h| {
        for title in titles {
            h.col(|ui| {
                band = band.union(ui.max_rect());
                ui.add_space(4.0);
                ui.label(RichText::new(*title).color(p.secondary));
            });
        }
    })
    .body(|mut body| {
        drawn = body.widths().to_vec();
        for cells in rows {
            body.row(24.0, |mut row| {
                for cell in cells {
                    row.col(|ui| {
                        let label = ui.add(egui::Label::new(cell).truncate().selectable(false));
                        if !cell.is_empty() {
                            label.on_hover_text(cell);
                        }
                    });
                }
            });
        }
    });
    widgets::title_lines(ui, left, &drawn, band, 1);
}

/// A number with the language's decimal mark ("0,32" in Spanish), as sizes have it.
fn decimal(n: String) -> String {
    n.replace('.', &text("number.decimal"))
}

/// Stop Sharing in place of Pause while a finished torrent shares.
pub fn stop_button(ui: &mut Ui, view: &TorrentView) -> bool {
    ui.add(Button::new(text("torrentWindow.stopSharing")).min_size(widgets::BUTTON_SIZE)).on_hover_text(stop_hover(view)).clicked()
}
