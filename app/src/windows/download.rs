//! The Download window (§6, design/desktop/download-*.png): the segments bar, the percent and numbers, Pause or
//! Resume and Close, then the Info, Connections, Mirrors and Options tabs; a torrent's has Info, Files, Peers,
//! Trackers and Options (§19, `super::torrent::tabs`). One window per download; closing it never stops the download.

use std::rc::Rc;
use std::time::{Duration, Instant};

use egui::{Align, Button, Layout, RichText, Sense, Ui, vec2};
use egui_extras::{Column, TableBuilder};
use hd_core::checksum::{Algorithm, Checksum};
use hd_core::format;
use hd_core::http::{DownloadProxy, proxy_address};
use hd_core::manager::{Detail, Status};

use super::Action;
use crate::commands::Command;
use crate::engine::Engine;
use crate::system::System;
use crate::text::{plural, text, text_with};
use crate::{segments_bar, theme, widgets};

pub const SIZE: egui::Vec2 = vec2(680.0, 470.0);
const REFRESH: Duration = Duration::from_millis(500);
/// Between the numbers under the bar, and the speed units: the same in every language.
const SEPARATOR: &str = " · ";
const KB: &str = "KB/s";
const MB: &str = "MB/s";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Info,
    Connections,
    Mirrors,
    Options,
    /// A torrent's (§19).
    Files,
    Peers,
    Trackers,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Info, Tab::Connections, Tab::Mirrors, Tab::Options];
    pub const TORRENT: [Tab; 5] = [Tab::Info, Tab::Files, Tab::Peers, Tab::Trackers, Tab::Options];

    /// The tabs of a download, or of a torrent.
    pub fn of(torrent: bool) -> &'static [Tab] {
        if torrent { &Tab::TORRENT } else { &Tab::ALL }
    }

    pub fn title(self) -> String {
        match self {
            Tab::Info => text("desktop.download.info"),
            Tab::Connections => text("desktop.download.connections"),
            Tab::Mirrors => text("desktop.download.mirrors"),
            Tab::Options => text("desktop.download.options"),
            Tab::Files => text("torrentWindow.filesTab"),
            Tab::Peers => text("torrentWindow.peersTab"),
            Tab::Trackers => text("torrentWindow.trackersTab"),
        }
    }

    fn hover(self) -> String {
        match self {
            Tab::Info => text("desktop.download.info.hover"),
            Tab::Connections => text("desktop.download.connections.hover"),
            Tab::Mirrors => text("desktop.download.mirrors.hover"),
            Tab::Options => text("desktop.download.options.hover"),
            Tab::Files => text("torrentWindow.filesTab.hover"),
            Tab::Peers => text("torrentWindow.peersTab.hover"),
            Tab::Trackers => text("torrentWindow.trackersTab.hover"),
        }
    }
}

pub struct DownloadWindow {
    pub id: u64,
    pub tab: Tab,
    engine: Rc<dyn Engine>,
    system: System,
    detail: Option<Detail>,
    /// A torrent's files, peers and trackers (§19); `None` for other downloads.
    torrent: Option<hd_core::manager::TorrentView>,
    torrent_state: super::torrent::tabs::State,
    read_at: Option<Instant>,
    /// The source picked in the Mirrors tab, by its address.
    pub selected_source: Option<String>,
    limit_on: bool,
    limit_text: String,
    limit_mb: bool,
    algorithm: Option<Algorithm>,
    checksum_text: String,
    checksum_note: String,
    /// The Proxy popup's pick, the Custom address as typed, and whether that isn't an address (§9.2).
    proxy_pick: ProxyPick,
    proxy_text: String,
    proxy_bad: bool,
    /// Picking Custom gives its field the keys on the next frame, once the click that picked it is over.
    proxy_focus: bool,
    now: Box<dyn Fn() -> i64>,
}

impl DownloadWindow {
    pub fn new(engine: Rc<dyn Engine>, system: System, id: u64, tab: Tab) -> DownloadWindow {
        let detail = engine.detail(id);
        let (limit_on, limit_text, limit_mb) = match detail.as_ref().and_then(|d| d.speed_limit) {
            Some(l) => {
                let mb = l >= 1_000_000 && l % 100_000 == 0;
                (true, trim_number(l as f64 / if mb { 1_000_000.0 } else { 1_000.0 }), mb)
            }
            None => (false, "500".into(), false),
        };
        let checksum = detail.as_ref().and_then(|d| d.checksum.clone());
        let proxy = detail.as_ref().map(|d| d.proxy.clone()).unwrap_or_default();
        let torrent = engine.torrent(id);
        // A torrent has no Connections or Mirrors tab, and other downloads no Files, Peers or Trackers.
        let tab = if Tab::of(torrent.is_some()).contains(&tab) { tab } else { Tab::Info };
        DownloadWindow {
            id,
            tab,
            torrent,
            torrent_state: Default::default(),
            engine,
            system,
            read_at: detail.as_ref().map(|_| Instant::now()),
            detail,
            selected_source: None,
            limit_on,
            limit_text,
            limit_mb,
            algorithm: checksum.as_ref().map(|c| c.algorithm),
            checksum_text: checksum.as_ref().map(|c| c.value.clone()).unwrap_or_default(),
            checksum_note: if checksum.is_some() { text("desktop.download.checksumNote") } else { String::new() },
            proxy_pick: ProxyPick::of(&proxy),
            proxy_text: match proxy {
                DownloadProxy::Custom(a) => a,
                _ => String::new(),
            },
            proxy_bad: false,
            proxy_focus: false,
            now: Box::new(|| chrono::Utc::now().timestamp()),
        }
    }

    /// The clock the dates are read against (the tests fix it).
    pub fn with_clock(mut self, now: impl Fn() -> i64 + 'static) -> DownloadWindow {
        self.now = Box::new(now);
        self
    }

    /// The window's title: the file's name.
    pub fn title(&self) -> String {
        self.detail.as_ref().map(|d| d.row.name.clone()).unwrap_or_default()
    }

    /// Whether the download is still in the list; its window closes when it's gone.
    pub fn exists(&self) -> bool {
        self.detail.is_some()
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        if self.read_at.is_none_or(|at| at.elapsed() >= REFRESH) {
            self.detail = self.engine.detail(self.id);
            self.torrent = self.engine.torrent(self.id);
            self.read_at = Some(Instant::now());
        }
        ctx.request_repaint_after(REFRESH);
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Action> {
        self.refresh(ui.ctx());
        let Some(d) = self.detail.clone() else { return Some(Action::Close) };
        let mut action = None;
        let r = &d.row;
        let finished = r.status == Status::Finished;
        // The bar.
        let (rect, bar) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
        // A torrent's bar shows the parts of it there, piece by piece (§19), while it's in the engine.
        match self.torrent.as_ref().filter(|t| !t.piece_map.is_empty() && !finished) {
            Some(t) => segments_bar::paint_map(ui.painter(), rect, &t.piece_map, segments_bar::Colors::of(ui)),
            None => segments_bar::paint(ui.painter(), rect, r, &d.segments, segments_bar::Colors::of(ui)),
        }
        bar.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &text("desktop.download.bar")));
        bar.on_hover_text(&text("desktop.download.bar.hover"));
        ui.add_space(8.0);
        // The percent, the numbers, Pause or Resume and Close.
        ui.horizontal(|ui| {
            let percent = match r.fraction {
                Some(f) => format!("{}%", (f * 100.0).floor() as u32),
                None if finished => "100%".into(),
                None => String::new(),
            };
            ui.label(theme::bold(RichText::new(percent).size(24.0)));
            let left = format::time_left_text(r.time_left);
            // A torrent's line has both speeds and its peers ("↓ 2.1 MB/s · ↑ 180 KB/s · 14 peers (3 sending)").
            let speeds = match &self.torrent {
                Some(t) => t.line.clone(),
                None => format::speed_text(r.speed),
            };
            // Reconnecting through a new proxy: the size, then what it's doing, after a spinner (P20).
            let numbers: Vec<String> = if d.reconnecting {
                vec![format::size_text(r.downloaded, r.size, finished), r.status_text.clone()]
            } else {
                vec![
                    format::size_text(r.downloaded, r.size, finished),
                    speeds,
                    if left.is_empty() || self.torrent.is_some() { String::new() } else { text_with("desktop.download.left", &[("time", &left)]) },
                ]
            }
            .iter()
            .flat_map(|s| s.split(SEPARATOR).map(String::from).collect::<Vec<_>>())
            .filter(|s| !s.is_empty())
            .collect();
            // A torrent's peers always on a line of their own, so the tabs sit at one height on every system.
            let peers_line = self.torrent.as_ref().is_some_and(|t| !t.line.is_empty());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::button(ui, &text("desktop.download.close")).on_hover_text(&text("desktop.download.close.hover")).clicked() {
                    action = Some(Action::Close);
                }
                let running = r.status.is_running();
                // A finished torrent that shares: Stop Sharing where Pause is.
                if let Some(t) = self.torrent.as_ref().filter(|t| t.sharing) {
                    if super::torrent::tabs::stop_button(ui, t) {
                        self.engine.stop_sharing(self.id);
                        self.read_at = None;
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| numbers_label(ui, &numbers, peers_line));
                    return;
                }
                let (label, hover) = if running {
                    (&text("desktop.download.pause"), text_with("desktop.download.pause.hover", &[("key", &Command::Pause.key_text(self.system))]))
                } else {
                    (&text("desktop.download.resume"), text_with("desktop.download.resume.hover", &[("key", &Command::Resume.key_text(self.system))]))
                };
                let can = running || matches!(r.status, Status::Waiting | Status::Paused | Status::Failed(_));
                let toggle = ui.add_enabled(can, Button::new(label).min_size(widgets::BUTTON_SIZE));
                let why = text_with("desktop.download.dimmed", &[("hover", &hover), ("why", &text("desktop.download.finishedWhy"))]);
                if toggle.on_hover_text(hover).on_disabled_hover_text(why).clicked() {
                    action = Some(if running { Action::Pause(self.id) } else { Action::Resume(self.id) });
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if d.reconnecting {
                        ui.add(egui::Spinner::new().size(14.0).color(theme::of(ui).secondary));
                    }
                    numbers_label(ui, &numbers, peers_line)
                });
            });
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            // Centred: four segments of 88 with 2 between, in a frame of 2.
            let tabs = Tab::of(self.torrent.is_some());
            ui.add_space(((ui.available_width() - segmented_width(ui, tabs)) / 2.0).max(0.0));
            segmented(ui, &mut self.tab, tabs);
        });
        ui.add_space(10.0);
        let p = theme::of(ui);
        egui::Frame::new()
            .fill(p.bar)
            .stroke(egui::Stroke::new(1.0, p.separator))
            .corner_radius(8)
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let torrent = self.torrent.clone();
                match (self.tab, &torrent) {
                    (Tab::Info, Some(t)) => super::torrent::tabs::info(ui, &d, t, (self.now)()),
                    (Tab::Files, Some(t)) => {
                        if let Some(chosen) = super::torrent::tabs::files(ui, t, &mut self.torrent_state) {
                            self.torrent_state.choose_error = self.engine.choose_torrent_files(self.id, &chosen).err();
                            self.read_at = None;
                        }
                    }
                    (Tab::Peers, Some(t)) => super::torrent::tabs::peers(ui, t, d.row.status.is_running()),
                    (Tab::Trackers, Some(t)) => super::torrent::tabs::trackers(ui, t),
                    (Tab::Files | Tab::Peers | Tab::Trackers, None) => {}
                    (Tab::Info, None) => self.info(ui, &d),
                    (Tab::Connections, _) => self.connections(ui, &d),
                    (Tab::Mirrors, _) => {
                        if let Some(a) = self.mirrors(ui, &d) {
                            action = Some(a);
                        }
                    }
                    (Tab::Options, _) => self.options(ui, &d),
                }
            });
        action
    }

    fn info(&mut self, ui: &mut Ui, d: &Detail) {
        let r = &d.row;
        let finished = r.status == Status::Finished;
        let size = match r.size {
            Some(s) => text_with("desktop.download.sizeBytes", &[("size", &format::bytes(s)), ("bytes", &grouped(s))]),
            None => text("desktop.download.unknown"),
        };
        let checksum = d.verified.clone().unwrap_or_else(|| match &d.checksum {
            Some(c) => text_with("desktop.download.checksumSet", &[("kind", c.algorithm.name())]),
            None => text("desktop.download.noChecksum"),
        });
        let now = (self.now)();
        let added = crate::list::date_text(Some(r.added), now);
        let rows: [(&str, String, bool); 7] = [
            (&text("desktop.download.link"), r.url.clone(), false),
            (&text("desktop.download.folder"), crate::list::tilde(&r.folder, crate::list::home().as_deref()), false),
            (&text("desktop.download.size"), size, false),
            (&text("desktop.download.resumable"), if r.resumable { text("desktop.download.yes") } else { text("desktop.download.noResume") }, false),
            (&text("desktop.download.added"), added, false),
            (&text("desktop.download.finished"), if finished { crate::list::date_text(r.finished, now) } else { text("desktop.download.notYet") }, !finished),
            (&text("desktop.download.checksum"), checksum, d.checksum.is_none() && d.verified.is_none()),
        ];
        let secondary = theme::of(ui).secondary;
        egui::Grid::new("info").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
            for (label, value, dim) in rows {
                widgets::form_label_dim(ui, label, 110.0);
                let text = if dim { RichText::new(&value).color(secondary) } else { RichText::new(&value) };
                ui.add(egui::Label::new(text).truncate().selectable(true)).on_hover_text(&value);
                ui.end_row();
            }
        });
    }

    fn connections(&mut self, ui: &mut Ui, d: &Detail) {
        let r = &d.row;
        let finished = r.status == Status::Finished;
        let rows: Vec<[String; 5]> = d
            .connections
            .iter()
            .map(|c| {
                let range = if c.end == 0 { String::new() } else { format!("{}–{}", format::bytes(c.start), format::bytes(c.end)) };
                let bytes = if c.bytes > 0 { format::bytes(c.bytes) } else { String::new() };
                [host(&c.source), range, bytes, format::speed_text(c.speed), c.state.clone()]
            })
            .collect();
        let height = ui.available_height() - 40.0;
        widgets::framed(ui, height, |ui| {
            text_table(ui, "connections", &[&text("desktop.download.source"), &text("desktop.download.range"), &text("desktop.download.downloaded"), &text("desktop.download.speed"), &text("desktop.download.state")], &[0.24, 0.24, 0.15, 0.13, 0.0], &rows);
            if rows.is_empty() {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    widgets::dim(ui, &text("desktop.download.noConnections"));
                });
            }
        });
        ui.add_space(8.0);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let n = r.allowed_connections;
            // With auto speed-up its line says how far it got, and + or − sets the number from then on (P21).
            let (add, remove) = if d.speed_up.is_some() {
                (text("connections.add.hover"), text("connections.remove.hover"))
            } else {
                (text("desktop.download.addConnection"), text("desktop.download.removeConnection"))
            };
            let plus = ui.add_enabled(!finished && n < 32, Button::new(RichText::new("+").size(17.0)).min_size(vec2(28.0, 24.0)));
            plus.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !finished && n < 32, &text("desktop.download.addConnection")));
            let plus_why = if finished { &text("desktop.download.finishedWhy") } else { &text("desktop.download.atMost") };
            if plus.on_hover_text(&add).on_disabled_hover_text(text_with("desktop.download.dimmed", &[("hover", &add), ("why", plus_why)])).clicked() {
                self.engine.set_connections(self.id, (n + 1).min(32));
                self.read_at = None;
            }
            let minus = ui.add_enabled(!finished && n > 1, Button::new(RichText::new("−").size(17.0)).min_size(vec2(28.0, 24.0)));
            minus.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !finished && n > 1, &text("desktop.download.removeConnection")));
            let minus_why = if finished { &text("desktop.download.finishedWhy") } else { &text("desktop.download.atLeast") };
            if minus.on_hover_text(&remove).on_disabled_hover_text(text_with("desktop.download.dimmed", &[("hover", &remove), ("why", minus_why)])).clicked() {
                self.engine.set_connections(self.id, n.saturating_sub(1).max(1));
                self.read_at = None;
            }
            ui.add_space(6.0);
            match &d.speed_up {
                Some(line) => widgets::dim(ui, line),
                None => widgets::dim(ui, plural("desktop.download.inUse", n as u64, &[("active", &r.active_connections.to_string())])),
            }
        });
    }

    fn mirrors(&mut self, ui: &mut Ui, d: &Detail) -> Option<Action> {
        let mut action = None;
        let main = d.row.url.clone();
        let height = ui.available_height() - 40.0;
        let p = theme::of(ui);
        let mut clicked: Option<String> = None;
        let mut menu: Option<(&'static str, String)> = None;
        let mut band = egui::Rect::NOTHING;
        let mut drawn = Vec::new();
        widgets::framed(ui, height, |ui| {
            // The selection is a tint under the row's words, as in the list, so a ticked box keeps its look.
            let v = ui.visuals_mut();
            v.selection.bg_fill = v.selection.bg_fill.gamma_multiply(if v.dark_mode { 0.45 } else { 0.22 });
            v.selection.stroke = egui::Stroke::new(1.0, v.text_color());
            let width = ui.available_width() - ui.spacing().item_spacing.x * 6.0;
            let left = ui.cursor().left();
            let scrolls = widgets::list_room(ui, d.sources.len());
            TableBuilder::new(ui)
                .id_salt("mirrors")
                .striped(true)
                .auto_shrink(false)
                .vscroll(scrolls)
                .sense(Sense::click())
                .column(Column::exact(26.0))
                .column(Column::exact(width * 0.31))
                .column(Column::exact(width * 0.21))
                .column(Column::exact(width * 0.15))
                .column(Column::exact(width * 0.12))
                .column(Column::remainder())
                .header(24.0, |mut h| {
                    for title in ["", &text("desktop.download.address"), &text("desktop.download.state"), &text("desktop.download.connections"), &text("desktop.download.speed"), &text("desktop.download.served")] {
                        h.col(|ui| {
                            band = band.union(ui.max_rect());
                            ui.add_space(4.0);
                            ui.label(RichText::new(title).color(p.secondary));
                        });
                    }
                })
                .body(|mut body| {
                    drawn = body.widths().to_vec();
                    for s in &d.sources {
                        let selected = self.selected_source.as_deref() == Some(&s.url);
                        body.row(24.0, |mut row| {
                            row.set_selected(selected);
                            row.col(|ui| {
                                let mut on = s.enabled;
                                let hover = if s.enabled { &text("desktop.download.sourceOn.hover") } else { &text("desktop.download.sourceOff.hover") };
                                let tick = ui.add(widgets::Tick::new(&mut on, ""));
                                tick.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, text_with("desktop.download.use", &[("url", &s.url)])));
                                if tick.on_hover_text(hover).changed() {
                                    self.engine.set_source_enabled(self.id, &s.url, on);
                                    self.read_at = None;
                                }
                            });
                            row.col(|ui| {
                                let text = if s.url == main { text_with("desktop.download.mainLink", &[("url", &s.url)]) } else { s.url.clone() };
                                ui.add(egui::Label::new(&text).truncate().selectable(false)).on_hover_text(&s.url);
                            });
                            row.col(|ui| {
                                let state = s.status.text();
                                let text = if s.status.is_dead() && !matches!(s.status, hd_core::transfer::SourceStatus::NoResumeSupport) {
                                    RichText::new(&state).color(p.danger)
                                } else {
                                    RichText::new(&state)
                                };
                                ui.add(egui::Label::new(text).truncate().selectable(false)).on_hover_text(&state);
                            });
                            for text in [s.active.to_string(), format::speed_text(s.speed), format::bytes(s.bytes)] {
                                row.col(|ui| {
                                    ui.add(egui::Label::new(text).selectable(false));
                                });
                            }
                            let response = row.response();
                            if response.clicked() || response.secondary_clicked() {
                                clicked = Some(s.url.clone());
                            }
                            response.context_menu(|ui| {
                                crate::main_window::menu_style(ui);
                                let mirror = s.url != main;
                                if ui.button(&text("desktop.download.copyLink")).clicked() {
                                    menu = Some(("copy", s.url.clone()));
                                }
                                if ui.add_enabled(mirror, Button::new(&text("desktop.download.makeMain"))).clicked() {
                                    menu = Some(("main", s.url.clone()));
                                }
                                if ui.add_enabled(mirror, Button::new(&text("desktop.download.remove"))).clicked() {
                                    menu = Some(("remove", s.url.clone()));
                                }
                            });
                        });
                    }
                });
            widgets::title_lines(ui, left, &drawn, band, 2);
        });
        ui.add_space(8.0);
        if let Some(url) = clicked {
            self.selected_source = Some(url);
        }
        let selected = self.selected_source.clone().filter(|u| d.sources.iter().any(|s| &s.url == u));
        let mirror = selected.as_ref().is_some_and(|u| u != &main);
        let why = if selected.is_none() { &text("desktop.download.noneSelected") } else { &text("desktop.download.isMain") };
        ui.horizontal(|ui| {
            let key = Command::AddMirror.key_text(self.system);
            if widgets::button(ui, &text("desktop.download.addMirror")).on_hover_text(text_with("desktop.download.addMirror.hover", &[("key", &key)])).clicked() {
                action = Some(Action::AddMirror(self.id));
            }
            let copy_hover = text_with("desktop.download.copyLink.hover", &[("key", &Command::Copy.key_text(self.system))]);
            let copy = ui.add_enabled(selected.is_some(), Button::new(&text("desktop.download.copyLink")).min_size(widgets::BUTTON_SIZE));
            if copy.on_hover_text(&copy_hover).on_disabled_hover_text(text_with("desktop.download.dimmed", &[("hover", &copy_hover), ("why", &text("desktop.download.noneSelected"))])).clicked() {
                menu = selected.clone().map(|u| ("copy", u));
            }
            let make = ui.add_enabled(mirror, Button::new(&text("desktop.download.makeMain")).min_size(widgets::BUTTON_SIZE));
            if make.on_hover_text(&text("desktop.download.makeMain.hover")).on_disabled_hover_text(text_with("desktop.download.dimmed", &[("hover", &text("desktop.download.makeMain.hover")), ("why", why)])).clicked() {
                menu = selected.clone().map(|u| ("main", u));
            }
            let remove = ui.add_enabled(mirror, Button::new(&text("desktop.download.remove")).min_size(widgets::BUTTON_SIZE));
            if remove.on_hover_text(&text("desktop.download.remove.hover")).on_disabled_hover_text(text_with("desktop.download.dimmed", &[("hover", &text("desktop.download.remove.hover")), ("why", why)])).clicked() {
                menu = selected.clone().map(|u| ("remove", u));
            }
        });
        // ⌘C copies the selected source while no field has the keys.
        if selected.is_some() && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy))) && !ui.ctx().egui_wants_keyboard_input() {
            menu = selected.clone().map(|u| ("copy", u));
        }
        match menu {
            Some(("copy", url)) => ui.ctx().copy_text(url),
            Some(("main", url)) if url != main => {
                self.engine.make_main(self.id, &url);
                self.read_at = None;
            }
            Some(("remove", url)) if url != main => {
                self.engine.remove_source(self.id, &url);
                self.selected_source = None;
                self.read_at = None;
            }
            _ => {}
        }
        action
    }

    fn options(&mut self, ui: &mut Ui, d: &Detail) {
        let finished = d.row.status == Status::Finished;
        let label_color = ui.visuals().text_color();
        let torrent = self.torrent.is_some();
        egui::Grid::new("options").num_columns(2).spacing(vec2(10.0, 10.0)).show(ui, |ui| {
            if torrent {
                self.speed_limit_row(ui, finished, label_color, &text("torrentWindow.speedLimit.hover"));
                ui.end_row();
                // The note well under the row (86 below it in torrent-options.png), clear of the limit's hover text.
                ui.label("");
                ui.allocate_space(vec2(0.0, 50.0));
                ui.end_row();
                ui.label("");
                super::torrent::tabs::no_checksum(ui);
                ui.end_row();
                return;
            }
            widgets::form_label_in(ui, &text("desktop.download.connectionsLabel"), 110.0, label_color);
            let before = d.row.allowed_connections.clamp(1, 32);
            let mut n = before;
            ui.add_enabled_ui(!finished, |ui| {
                egui::ComboBox::from_id_salt("connections").icon(crate::widgets::chevron).selected_text(n.to_string()).width(70.0).show_ui(ui, |ui| {
                    for each in 1..=32u32 {
                        ui.selectable_value(&mut n, each, each.to_string());
                    }
                })
                .response
                .on_hover_text(&text("desktop.download.connectionsField.hover"))
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, !finished, &text("desktop.download.connections")));
            });
            if n != before {
                self.engine.set_connections(self.id, n);
                self.read_at = None;
            }
            ui.end_row();

            self.speed_limit_row(ui, finished, label_color, &text("desktop.download.limitTo.hover"));
            ui.end_row();

            widgets::form_label_in(ui, &text("desktop.download.checksum"), 110.0, label_color);
            self.checksum_row(ui);
            ui.end_row();
            // Its note only when there is one, so Proxy keeps the rows' even step.
            if !self.checksum_note.is_empty() {
                ui.label("");
                widgets::dim(ui, &self.checksum_note);
                ui.end_row();
            }

            // FTP has no proxy of its own (its engine goes straight to the server), and a torrent none (§19).
            if hd_core::ftp::is_ftp(&d.row.url) {
                return;
            }
            widgets::form_label_in(ui, &text("connections.proxy"), 110.0, label_color);
            self.proxy_row(ui, d, finished);
            ui.end_row();
            ui.label("");
            if self.proxy_bad {
                ui.add(egui::Label::new(RichText::new(text("connections.proxy.notAddress")).color(theme::of(ui).danger)).wrap());
            } else {
                widgets::dim(ui, &text("connections.proxy.note"));
            }
            ui.end_row();
        });
    }

    /// Proxy: System proxy, No proxy or Custom with its address (Part II §9.2). A wrong address turns the field red
    /// and the download keeps its proxy.
    fn proxy_row(&mut self, ui: &mut Ui, d: &Detail, finished: bool) {
        ui.add_enabled_ui(!finished, |ui| {
            ui.horizontal(|ui| {
                let before = self.proxy_pick;
                egui::ComboBox::from_id_salt("proxy").icon(crate::widgets::chevron).selected_text(self.proxy_pick.name()).width(130.0).show_ui(ui, |ui| {
                    for pick in [ProxyPick::System, ProxyPick::None] {
                        ui.selectable_value(&mut self.proxy_pick, pick, pick.name()).on_hover_text(pick.hover());
                    }
                    ui.separator();
                    ui.selectable_value(&mut self.proxy_pick, ProxyPick::Custom, ProxyPick::Custom.name()).on_hover_text(ProxyPick::Custom.hover());
                })
                .response
                .on_hover_text(&text("connections.proxy.hover"))
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, !finished, &text("connections.proxy")));
                let commit = before != self.proxy_pick;
                let mut left = false;
                let focus_now = std::mem::take(&mut self.proxy_focus);
                if commit && self.proxy_pick == ProxyPick::Custom {
                    self.proxy_focus = true;
                    ui.ctx().request_repaint();
                }
                if self.proxy_pick == ProxyPick::Custom {
                    let p = theme::of(ui);
                    let mut edit = egui::TextEdit::singleline(&mut self.proxy_text).hint_text(&text("connections.proxy.address.hint")).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY);
                    if self.proxy_bad {
                        edit = edit.text_color(p.danger);
                    }
                    let field = widgets::field(ui, edit, &text("connections.proxy.address")).on_hover_text(&text("connections.proxy.address.hover"));
                    if self.proxy_bad {
                        ui.painter().rect_stroke(field.rect, 6.0, egui::Stroke::new(2.0, p.danger), egui::StrokeKind::Inside);
                    }
                    if focus_now {
                        field.request_focus();
                    }
                    // Lost focus covers Enter too.
                    left = field.lost_focus();
                }
                if commit || left {
                    self.apply_proxy(&d.proxy, left);
                }
            });
        });
    }

    /// The proxy as picked and typed, when it's a change: Custom only with an address. Custom left with nothing typed
    /// goes back to the download's proxy, so the popup never shows one it doesn't use.
    fn apply_proxy(&mut self, current: &DownloadProxy, left: bool) {
        let proxy = match self.proxy_pick {
            ProxyPick::System => DownloadProxy::System,
            ProxyPick::None => DownloadProxy::None,
            ProxyPick::Custom => {
                let typed = self.proxy_text.trim();
                match proxy_address(typed) {
                    Some(address) => {
                        self.proxy_text = address.clone();
                        DownloadProxy::Custom(address)
                    }
                    None => {
                        self.proxy_bad = !typed.is_empty();
                        if left && typed.is_empty() {
                            self.proxy_pick = ProxyPick::of(current);
                        }
                        return;
                    }
                }
            }
        };
        self.proxy_bad = false;
        if &proxy != current {
            self.engine.set_proxy(self.id, proxy);
            self.read_at = None;
        }
    }

    /// Speed limit: Limit to, the number and KB/s or MB/s.
    fn speed_limit_row(&mut self, ui: &mut Ui, finished: bool, label_color: egui::Color32, hover: &str) {
            widgets::form_label_in(ui, &text("desktop.download.speedLimit"), 110.0, label_color);
            ui.add_enabled_ui(!finished, |ui| {
                ui.horizontal(|ui| {
                    let mut changed = ui.add(widgets::Tick::new(&mut self.limit_on, &text("desktop.download.limitTo"))).on_hover_text(hover).changed();
                    ui.add_enabled_ui(self.limit_on, |ui| {
                        let edit = egui::TextEdit::singleline(&mut self.limit_text).desired_width(70.0);
                        changed |= widgets::field(ui, edit, &text("desktop.download.limitField")).on_hover_text(&text("desktop.download.limitField.hover")).changed();
                        let unit = if self.limit_mb { MB } else { KB };
                        let before = self.limit_mb;
                        egui::ComboBox::from_id_salt("unit").icon(crate::widgets::chevron).selected_text(unit).width(70.0).show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.limit_mb, false, KB);
                            ui.selectable_value(&mut self.limit_mb, true, MB);
                        })
                        .response
                        .on_hover_text(&text("desktop.download.limitUnit.hover"))
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &text("desktop.download.limitUnit")));
                        changed |= before != self.limit_mb;
                    });
                    if changed {
                        self.apply_limit();
                    }
                });
            });
    }

    /// Checksum: its kind and value.
    fn checksum_row(&mut self, ui: &mut Ui) {
            ui.horizontal(|ui| {
                let before = self.algorithm;
                let shown = self.algorithm.map(|a| a.name().to_string()).unwrap_or_else(|| text("desktop.download.noChecksum"));
                egui::ComboBox::from_id_salt("algorithm").icon(crate::widgets::chevron).selected_text(shown).width(90.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.algorithm, None, &text("desktop.download.noChecksum"));
                    for a in Algorithm::ALL {
                        ui.selectable_value(&mut self.algorithm, Some(a), a.name());
                    }
                })
                .response
                .on_hover_text(&text("desktop.download.checksumKind.hover"))
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &text("desktop.download.checksumKind")));
                // A long value ends in "…" while the field doesn't have the keys, not cut through a letter.
                let id = ui.make_persistent_id("checksum value");
                let focused = ui.memory(|m| m.has_focus(id));
                let (font, color) = (egui::TextStyle::Body.resolve(ui.style()), ui.visuals().text_color());
                let mut layouter = move |ui: &egui::Ui, text: &dyn egui::TextBuffer, width: f32| {
                    let mut job = egui::text::LayoutJob::simple_singleline(text.as_str().to_string(), font.clone(), color);
                    if !focused {
                        job.wrap = egui::text::TextWrapping::truncate_at_width(width);
                    }
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                let edit = egui::TextEdit::singleline(&mut self.checksum_text)
                    .id(id)
                    .hint_text(&text("desktop.download.checksumValue.hint"))
                    .desired_width(f32::INFINITY)
                    .layouter(&mut layouter);
                let value = widgets::field(ui, edit, &text("desktop.download.checksumValue")).on_hover_text(&text("desktop.download.checksumValue.hover"));
                if value.changed() {
                    self.apply_checksum(true);
                } else if before != self.algorithm {
                    self.apply_checksum(false);
                }
            });
    }

    fn apply_limit(&mut self) {
        let value: Option<f64> = self.limit_text.trim().replace(',', ".").parse().ok().filter(|v: &f64| *v > 0.0);
        let bytes = if self.limit_on { value.map(|v| (v * if self.limit_mb { 1_000_000.0 } else { 1_000.0 }) as u64) } else { None };
        if self.limit_on && bytes.is_none() {
            return;
        }
        self.engine.set_speed_limit(self.id, bytes);
        self.read_at = None;
    }

    /// The checksum as typed: a pasted value picks its kind by its length (§6).
    fn apply_checksum(&mut self, guess: bool) {
        let typed = self.checksum_text.trim().to_string();
        if guess && let Some(a) = Algorithm::of_value(&typed) {
            self.algorithm = Some(a);
        }
        match self.algorithm.filter(|_| !typed.is_empty()) {
            None => {
                self.engine.set_checksum(self.id, None);
                self.checksum_note.clear();
            }
            Some(a) => match Checksum::new(a, &typed) {
                Ok(c) => {
                    self.engine.set_checksum(self.id, Some(c));
                    self.checksum_note = text("desktop.download.checksumNote");
                }
                Err(e) => self.checksum_note = e,
            },
        }
        self.read_at = None;
    }
}

/// The Proxy popup's three choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProxyPick {
    System,
    None,
    Custom,
}

impl ProxyPick {
    fn of(proxy: &DownloadProxy) -> ProxyPick {
        match proxy {
            DownloadProxy::System => ProxyPick::System,
            DownloadProxy::None => ProxyPick::None,
            DownloadProxy::Custom(_) => ProxyPick::Custom,
        }
    }

    fn name(self) -> String {
        match self {
            ProxyPick::System => text("connections.proxy.system"),
            ProxyPick::None => text("connections.proxy.none"),
            ProxyPick::Custom => text("connections.proxy.custom"),
        }
    }

    fn hover(self) -> String {
        match self {
            ProxyPick::System => text("connections.proxy.system.hover"),
            ProxyPick::None => text("connections.proxy.none.hover"),
            ProxyPick::Custom => text("connections.proxy.custom.hover"),
        }
    }
}

/// The tab row's width, to centre it.
fn segmented_width(ui: &Ui, tabs: &[Tab]) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let widest = tabs.iter().map(|t| ui.painter().layout_no_wrap(t.title().to_string(), font.clone(), egui::Color32::WHITE).size().x * 1.08).fold(0.0, f32::max);
    let width = (widest + 2.0 * ui.spacing().button_padding.x).max(88.0);
    let n = tabs.len() as f32;
    n * width + (n - 1.0) * 2.0 + 4.0
}

/// The tabs as one row of joined buttons (layout.md: no native tab view).
fn segmented(ui: &mut Ui, tab: &mut Tab, tabs: &[Tab]) {
    let p = theme::of(ui);
    egui::Frame::new().fill(p.capsule).corner_radius(7).inner_margin(egui::Margin::same(2)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            // Every tab as wide as the widest in bold, so the row keeps its width whichever is chosen.
            let font = egui::TextStyle::Button.resolve(ui.style());
            let widest = tabs
                .iter()
                .map(|t| ui.painter().layout_no_wrap(t.title().to_string(), font.clone(), egui::Color32::WHITE).size().x * 1.08)
                .fold(0.0, f32::max);
            let width = (widest + 2.0 * ui.spacing().button_padding.x).max(88.0);
            for &each in tabs {
                let on = *tab == each;
                let text = if on { theme::bold(RichText::new(each.title())) } else { RichText::new(each.title()) };
                let chosen = if ui.visuals().dark_mode { p.capsule_on } else { p.content };
                let button = Button::new(text).min_size(vec2(width, 22.0)).corner_radius(5).fill(if on { chosen } else { egui::Color32::TRANSPARENT });
                let response = ui.add(button);
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, each.title()));
                if response.on_hover_text(each.hover()).clicked() {
                    *tab = each;
                }
            }
        });
    });
}

/// A table of text cells with its titles, each cut short with the whole in its hover text; the last column takes
/// what the others leave.
fn text_table<const N: usize>(ui: &mut Ui, id: &str, titles: &[&str; N], widths: &[f32; N], rows: &[[String; N]]) {
    let p = theme::of(ui);
    let width = ui.available_width() - ui.spacing().item_spacing.x * N as f32;
    let left = ui.cursor().left();
    let mut band = egui::Rect::NOTHING;
    let mut drawn = Vec::new();
    let scrolls = widgets::list_room(ui, rows.len());
    let mut table = TableBuilder::new(ui).id_salt(id).striped(true).auto_shrink(false).vscroll(scrolls);
    for (i, w) in widths.iter().enumerate() {
        table = table.column(if i + 1 == N { Column::remainder() } else { Column::exact(width * w) });
    }
    table
        .header(24.0, |mut h| {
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
                    for text in cells {
                        row.col(|ui| {
                            let label = ui.add(egui::Label::new(text).truncate().selectable(false));
                            if !text.is_empty() {
                                label.on_hover_text(text);
                            }
                        });
                    }
                });
            }
        });
    widgets::title_lines(ui, left, &drawn, band, 1);
}

/// The numbers beside the percent: on one line when they fit, else broken after the last " · " that fits onto a
/// second line, so they're never cut short (Linux's and Windows' fonts are wider, Spanish longer). With `peers_line`
/// (a torrent's) the last part, its peers, always goes on the second line.
fn numbers_label(ui: &mut Ui, parts: &[String], peers_line: bool) {
    let color = theme::of(ui).secondary;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = ui.available_width();
    let fits = |s: &str| ui.painter().layout_no_wrap(s.to_string(), font.clone(), color).size().x <= width;
    let whole = parts.join(SEPARATOR);
    let words = if peers_line && parts.len() >= 2 {
        let last = parts.len() - 1;
        format!("{}\n{}", parts[..last].join(SEPARATOR), parts[last])
    } else if parts.len() < 2 || fits(&whole) {
        whole
    } else {
        let mut first = 1;
        while first + 1 < parts.len() && fits(&parts[..first + 1].join(SEPARATOR)) {
            first += 1;
        }
        format!("{}\n{}", parts[..first].join(SEPARATOR), parts[first..].join(SEPARATOR))
    };
    // Wrapped, not cut, should even a part alone be wider than the room.
    ui.add(egui::Label::new(RichText::new(words).color(color)).wrap());
}

fn host(url: &str) -> String {
    url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(url).to_string()
}

/// 6114656256 → "6,114,656,256", with the language's thousands mark.
pub fn grouped(n: u64) -> String {
    let mark = text("desktop.download.thousands");
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push_str(&mark);
        }
        out.push(c);
    }
    out
}

fn trim_number(v: f64) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").unwrap_or(&s).to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn big_numbers_are_grouped_in_threes() {
        assert_eq!(super::grouped(6_114_656_256), "6,114,656,256");
        assert_eq!(super::grouped(999), "999");
        assert_eq!(super::grouped(1_000), "1,000");
    }
}
