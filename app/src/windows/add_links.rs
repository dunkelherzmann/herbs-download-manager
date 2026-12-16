//! Add Links (§5.3, design/desktop/add-links.png): the links, each ticked, with its name, size, folder and link, as
//! its server or page says; a filter, Check All and Uncheck All; "Treat as mirrors of one file", "Audio only, for
//! streamed videos", Save to; the summary and Cancel · Add · Download. Links dropped on it or added later join the
//! list.

use std::collections::HashSet;
use std::path::PathBuf;

use egui::{Align, Layout, RichText, Sense, Ui, vec2};
use egui_extras::{Column, TableBuilder};
use hd_core::addflow::PendingLink;
use hd_core::format;
use hd_core::links::{LinkColumn, LinkRow};
use hd_core::manager::{Manager, Probe};
use hd_core::media::played;
use hd_core::media::scan::{Kind as Found, Scan};

use super::Action;
use crate::text::{plural, text, text_with};
use crate::work::Job;
use crate::{theme, widgets};

pub const SIZE: egui::Vec2 = vec2(880.0, 420.0);
/// How many links are asked about at once.
const AT_ONCE: usize = 4;

/// What is known of a link's file.
#[derive(Clone, Debug, PartialEq)]
pub enum Known {
    Checking,
    Scanning,
    File,
    /// Offline, behind a sign-in, or unreadable: said so, and unticked.
    Problem(String),
    /// Its server answered, but with nothing to save (no files on the page, or only protected streams): said so,
    /// unticked, and not counted as offline.
    Nothing(String),
}

#[derive(Clone, Debug)]
pub struct Item {
    pub url: String,
    pub name: String,
    pub size: Option<u64>,
    /// The Size column's words ("1.9 GB", "Checking…", "stream, 1080p").
    pub size_text: String,
    /// How wide `size_text` is, once measured; none again when it changes. Measuring thousands of statuses in every
    /// frame was wasted work.
    size_width: Option<f32>,
    pub ticked: bool,
    pub known: Known,
    /// A stream a page scan found: added as one (§15).
    pub stream: bool,
}

enum Answer {
    Probe(Result<Probe, String>),
    Scan(Result<Scan, String>),
    /// What a YouTube link's page said about its video (the bridge's line), if it played it.
    Video(Option<String>),
}

pub struct AddLinks {
    manager: Manager,
    pub items: Vec<Item>,
    pub filter: String,
    pub as_mirrors: bool,
    pub sound_only: bool,
    pub folder: PathBuf,
    /// The column sorted by and whether A to Z; none until a title is clicked.
    pub sort: Option<(LinkColumn, bool)>,
    /// Links still to ask about, and the questions out.
    queue: Vec<String>,
    asking: Vec<(String, Job<Answer>)>,
    /// The pages whose player was run out of sight already: their second scan's answer is final.
    played: HashSet<String>,
    /// A beep is due (nothing new was added, or nothing is ticked): the main window plays it.
    pub beep: bool,
    /// The height of everything below the list's top but the list itself (its frame, the ticks, Save to and the
    /// buttons), as last drawn: the list takes the rest, so the window's content ends at its bottom edge.
    around_list: Option<f32>,
    /// The Size column's least width as last drawn: when a longer status arrives, the columns are laid out afresh so
    /// Name gives way and the table still fits the window (a table keeps the widths of its first frame).
    size_least: f32,
    /// The text size and the screen's scale the statuses were measured at: at another, all are measured again.
    measured_at: Option<(f32, f32)>,
    /// Each column's width as last drawn, and whether the user dragged it: a dragged one is kept when Size grows.
    widths: Vec<f32>,
    dragged: [bool; 5],
    /// A column was being dragged in the last frame.
    dragging: bool,
}

/// The columns' least widths: the tick, Name, Size (its longest status), Folder, Link.
const LEAST: [f32; 5] = [28.0, 140.0, 60.0, 60.0, 80.0];

/// `widths` with Size at least `size_least` wide. What doesn't fit in `room` is taken from the columns the user left
/// alone (Name, then Link, then Folder) until the table fits, and only then from the dragged ones, which never give
/// more than Size took.
fn with_size_grown(widths: &[f32], dragged: [bool; 5], size_least: f32, room: f32) -> Vec<f32> {
    let mut out = widths.to_vec();
    let grown = (size_least - out[2]).max(0.0);
    out[2] += grown;
    let mut over = (out.iter().sum::<f32>() - room).max(0.0);
    for theirs in [false, true] {
        if theirs {
            over = over.min(grown);
        }
        for i in [1, 4, 3].into_iter().filter(|i| dragged[*i] == theirs) {
            let given = (out[i] - LEAST[i]).clamp(0.0, over);
            out[i] -= given;
            over -= given;
        }
    }
    out
}

impl AddLinks {
    pub fn new(manager: Manager, links: Vec<String>) -> AddLinks {
        let mut w = AddLinks {
            folder: crate::save_folder(&manager),
            manager,
            items: Vec::new(),
            filter: String::new(),
            as_mirrors: false,
            sound_only: false,
            sort: None,
            queue: Vec::new(),
            asking: Vec::new(),
            played: HashSet::new(),
            beep: false,
            around_list: None,
            size_least: 0.0,
            measured_at: None,
            widths: Vec::new(),
            dragged: [false; 5],
            dragging: false,
        };
        w.add(links);
        w
    }

    pub fn title(&self) -> String {
        plural("desktop.add.addLinks", self.items.len() as u64, &[])
    }

    /// Adds rows for links not listed yet; each is asked about in turn. Nothing new: a beep, as on the Mac.
    pub fn add(&mut self, links: Vec<String>) {
        let mut fresh: Vec<String> = Vec::new();
        for url in links {
            if !self.items.iter().any(|i| i.url == url) && !fresh.contains(&url) {
                fresh.push(url);
            }
        }
        if fresh.is_empty() {
            self.beep = true;
            return;
        }
        for url in &fresh {
            let stream = hd_core::media::download::is_stream_link(url);
            self.items.push(Item {
                url: url.clone(),
                name: name_of(url),
                size: None,
                size_text: text("desktop.add.checking"),
                size_width: None,
                ticked: true,
                known: Known::Checking,
                stream,
            });
        }
        self.queue.extend(fresh);
        self.resort();
    }

    /// Starts questions while fewer than four are out, and reads the answers in.
    fn poll(&mut self, ctx: &egui::Context) {
        while self.asking.len() < AT_ONCE && !self.queue.is_empty() {
            let url = self.queue.remove(0);
            let manager = self.manager.clone();
            let u = url.clone();
            // A YouTube link isn't read as a page: its video's page is opened out of sight (§15).
            if hd_core::media::youtube::video_id(&url).is_some() {
                self.set_size_text(&url, &text("desktop.add.lookingVideo"), Known::Scanning);
                let answer = crate::webview::describe(&u);
                self.asking.push((url, Job::spawn(ctx, move || Answer::Video(answer.recv().ok().flatten()))));
                continue;
            }
            self.asking.push((url, Job::spawn(ctx, move || Answer::Probe(manager.probe(&u)))));
        }
        for (url, answer) in crate::work::answers(&mut self.asking) {
            match answer {
                // A web page: what's on it takes its place (§15).
                Answer::Probe(Ok(p)) if p.page => {
                    self.set_size_text(&url, &text("desktop.add.scanning"), Known::Scanning);
                    let manager = self.manager.clone();
                    let u = url.clone();
                    self.asking.push((url, Job::spawn(ctx, move || Answer::Scan(manager.scan_page(&u)))));
                }
                Answer::Probe(result) => {
                    for item in self.items.iter_mut().filter(|i| i.url == url) {
                        match &result {
                            Ok(p) => {
                                item.name = p.name.clone();
                                item.size = p.size;
                                item.size_text = p.size.map(format::bytes).unwrap_or_else(|| text("desktop.add.unknownSize"));
                                item.known = Known::File;
                            }
                            Err(e) => {
                                item.size_text = format::offline_text(e);
                                item.known = Known::Problem(item.size_text.clone());
                                item.ticked = false;
                            }
                        }
                        item.size_width = None;
                    }
                    self.resort();
                }
                // No video, audio or stream in its text (its pictures don't count): its player may build the address
                // only while it runs, so the page is run out of sight and what it played is checked.
                Answer::Scan(Ok(scan)) if scan.needs_player() && !self.played.contains(&url) => {
                    self.played.insert(url.clone());
                    self.set_size_text(&url, &text("desktop.add.lookingPlayer"), Known::Scanning);
                    let manager = self.manager.clone();
                    let (u, seen) = (url.clone(), crate::webview::played(&url));
                    self.asking.push((
                        url,
                        Job::spawn(ctx, move || {
                            let seen: Vec<_> = seen.recv().unwrap_or_default().iter().filter_map(|j| played::parse(j)).collect();
                            if seen.is_empty() {
                                return Answer::Scan(Ok(scan));
                            }
                            Answer::Scan(manager.scan_page_given(&u, hd_core::media::scan::Given { played: played::picked(&seen), ..Default::default() }))
                        }),
                    ));
                }
                // Nothing found: a page whose only streams were protected (DRM) says so (§15).
                Answer::Scan(scanned) => {
                    let nothing = text(if scanned.as_ref().is_ok_and(|s| s.protected) { "media.drm" } else { "desktop.add.nothingOnPage" });
                    self.replace_page(&url, scanned, nothing)
                }
                Answer::Video(line) => {
                    let quality = self.manager.settings().stream_choice().quality;
                    let found = line.as_deref().and_then(|l| hd_core::media::youtube::found(l, quality));
                    let scan = Scan { found: found.into_iter().collect(), ..Default::default() };
                    self.replace_page(&url, Ok(scan), hd_core::media::youtube::why_not(line.as_deref()));
                }
            }
        }
        if !self.asking.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    /// Says `text` in the Size column of `url`'s row.
    pub fn set_size_text(&mut self, url: &str, text: &str, known: Known) {
        for item in self.items.iter_mut().filter(|i| i.url == url) {
            item.size_text = text.into();
            item.size_width = None;
            item.known = known.clone();
        }
    }

    /// A page's row gives way to what was found on it, each ticked; with nothing found, or unread, it stays unticked
    /// and says so.
    fn replace_page(&mut self, url: &str, scanned: Result<Scan, String>, nothing: String) {
        match scanned {
            Ok(scan) if !scan.found.is_empty() => {
                let Some(at) = self.items.iter().position(|i| i.url == url) else { return };
                self.items.remove(at);
                let mut rows = Vec::new();
                for f in scan.found {
                    if self.items.iter().any(|i| i.url == f.url) || rows.iter().any(|i: &Item| i.url == f.url) {
                        continue;
                    }
                    let word = if f.url.starts_with("hdm-feed:") { text("desktop.add.youtubeVideo") } else { f.kind.word().to_string() };
                    let size_text = match f.size {
                        Some(n) => text_with("desktop.add.foundSize", &[("size", &format::bytes(n)), ("kind", &word)]),
                        None => word,
                    };
                    rows.push(Item {
                        url: f.url,
                        name: f.name,
                        size: f.size,
                        size_text,
                        size_width: None,
                        ticked: true,
                        known: Known::File,
                        stream: f.kind == Found::Stream,
                    });
                }
                for (n, row) in rows.into_iter().enumerate() {
                    self.items.insert(at + n, row);
                }
                self.resort();
            }
            result => {
                let known = match result {
                    Ok(_) => Known::Nothing(nothing),
                    Err(e) => Known::Problem(text_with("desktop.add.pageError", &[("error", &e)])),
                };
                let (Known::Nothing(text) | Known::Problem(text)) = known.clone() else { unreachable!() };
                self.set_size_text(url, &text, known);
                self.items.iter_mut().filter(|i| i.url == url).for_each(|i| i.ticked = false);
            }
        }
    }

    /// A title was clicked: sort by its column, or reverse the order when it's the one sorted by already.
    pub fn sort_by(&mut self, column: LinkColumn) {
        let ascending = !matches!(self.sort, Some((c, true)) if c == column);
        self.sort = Some((column, ascending));
        self.resort();
    }

    fn resort(&mut self) {
        let Some((column, ascending)) = self.sort else { return };
        let folder = crate::list::tilde(&self.folder, crate::list::home().as_deref());
        let rows: Vec<LinkRow> = self.items.iter().map(|i| LinkRow { name: &i.name, size: i.size, folder: &folder, url: &i.url }).collect();
        let order = hd_core::links::sort_order(&rows, column, ascending);
        let mut slots: Vec<Option<Item>> = self.items.drain(..).map(Some).collect();
        self.items = order.into_iter().filter_map(|i| slots[i].take()).collect();
    }

    fn shown(&self, item: &Item) -> bool {
        let needle = self.filter.to_lowercase();
        needle.is_empty() || item.name.to_lowercase().contains(&needle) || item.url.to_lowercase().contains(&needle)
    }

    pub fn checked(&self) -> Vec<PendingLink> {
        self.items
            .iter()
            .filter(|i| i.ticked)
            .map(|i| PendingLink {
                url: i.url.clone(),
                name: Some(i.name.clone()),
                size: i.size,
                stream: i.stream,
                choice: (i.stream && self.sound_only).then(|| hd_core::addflow::sound_only_choice(&self.manager)),
                ..Default::default()
            })
            .collect()
    }

    /// "Treat as mirrors" is offered when the ticked links share a name, or all have the same known size.
    pub fn can_be_mirrors(&self) -> bool {
        let checked = self.checked();
        let names: HashSet<&String> = checked.iter().filter_map(|l| l.name.as_ref()).collect();
        let sizes: HashSet<u64> = checked.iter().filter_map(|l| l.size).collect();
        checked.len() > 1 && (names.len() == 1 || (sizes.len() == 1 && checked.iter().all(|l| l.size.is_some())))
    }

    /// The line under the list: how the ticked links will be added, out of how many, how many are offline and how
    /// many answered with nothing to save ("5 of 6 links checked: 3 downloads with mirrors; 1 offline").
    pub fn summary(&self) -> String {
        let checked = self.checked();
        let (n, m) = (checked.len(), self.items.len());
        if self.as_mirrors {
            return text_with("desktop.add.oneFromSources", &[("n", &n.to_string())]);
        }
        let files: HashSet<String> = checked.iter().map(|l| format!("{}\u{0}{:?}", l.name.clone().unwrap_or_default(), l.size)).collect();
        let mut line = if n == 0 {
            text("desktop.add.noneChecked")
        } else if n < m {
            text_with("desktop.add.checkedOf", &[("n", &n.to_string()), ("m", &m.to_string())])
        } else {
            plural("desktop.add.checked", n as u64, &[])
        };
        if files.len() < n {
            line += ": ";
            line += &plural("desktop.add.withMirrors", files.len() as u64, &[]);
        }
        let offline = self.items.iter().filter(|i| matches!(i.known, Known::Problem(_))).count();
        if offline > 0 {
            line += &text_with("desktop.add.offline", &[("k", &offline.to_string())]);
        }
        let empty = self.items.iter().filter(|i| matches!(i.known, Known::Nothing(_))).count();
        if empty > 0 {
            line += &text_with("desktop.add.nothingToSave", &[("k", &empty.to_string())]);
        }
        line
    }

    fn submit(&mut self, start: bool) -> Option<Action> {
        let mut links = self.checked();
        if links.is_empty() {
            self.beep = true;
            return None;
        }
        if self.as_mirrors {
            let first = links.remove(0);
            links = vec![PendingLink {
                mirrors: links.iter().map(|l| l.url.clone()).collect(),
                size: first.size.or(links.iter().find_map(|l| l.size)),
                ..first
            }];
        }
        let connections = self.manager.settings().connections;
        Some(Action::Add { links, folder: self.folder.clone(), connections, start })
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Action> {
        self.poll(ui.ctx());
        let mut action = None;
        let palette = theme::of(ui);
        ui.horizontal(|ui| {
            widgets::field(ui, egui::TextEdit::singleline(&mut self.filter).hint_text(text("desktop.add.filter.hint")).desired_width(280.0), &text("desktop.add.filter.hint")).on_hover_text(text("desktop.add.filter.hover"));
            if widgets::button(ui, &text("desktop.add.checkAll")).on_hover_text(text("desktop.add.checkAll.hover")).clicked() {
                let shown: Vec<bool> = self.items.iter().map(|i| self.shown(i)).collect();
                self.items.iter_mut().zip(shown).filter(|(_, s)| *s).for_each(|(i, _)| i.ticked = true);
            }
            if widgets::button(ui, &text("desktop.add.uncheckAll")).on_hover_text(text("desktop.add.uncheckAll.hover")).clicked() {
                let shown: Vec<bool> = self.items.iter().map(|i| self.shown(i)).collect();
                self.items.iter_mut().zip(shown).filter(|(_, s)| *s).for_each(|(i, _)| i.ticked = false);
            }
        });
        ui.add_space(6.0);
        // The list takes what's left of the window. What goes around it is measured as drawn (a guess the first time):
        // a guess that fell short made the content end below the window, which then grew by that much in every frame.
        let list_top = ui.cursor().top();
        let around = self.around_list.unwrap_or(3.0 * ui.spacing().interact_size.y + 40.0);
        let list_height = (ui.available_height() - around).max(80.0);
        let shown: Vec<usize> = (0..self.items.len()).filter(|i| self.shown(&self.items[*i])).collect();
        let folder = crate::list::tilde(&self.folder, crate::list::home().as_deref());
        let mut clicked = None;
        let mut widths = Vec::new();
        let mut header_band = egui::Rect::NOTHING;
        // A margin inside the frame keeps the rows' stripes within its border.
        // The list as drawn, which a small window can leave taller than asked (the table keeps a least height).
        let drawn_list = egui::Frame::new().stroke(egui::Stroke::new(1.0, palette.separator)).corner_radius(6).inner_margin(egui::Margin::symmetric(4, 1)).show(ui, |ui| {
            ui.set_height(list_height);
            ui.style_mut().interaction.selectable_labels = false;
            // No lines down the list: each title gets a short one of its own, and one line runs under the titles.
            let separator = ui.visuals().widgets.noninteractive.bg_stroke;
            ui.visuals_mut().widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
            let (table_left, spacing) = (ui.cursor().left(), ui.spacing().item_spacing.x);
            let full = ui.max_rect();
            // The list's first frame (egui's sizing pass) shrinks each column to what it shows then. Every row starts at
            // "Checking…", so the Size column never goes below it: it is as wide whether the links' answers came before
            // that frame or after (a fast or a slow machine), and "Checking…" is never cut. It grows to the longest
            // status shown ("Web page: no files found", "Offline (404 Not Found)"), up to 260 so Name keeps its room.
            let font = egui::TextStyle::Body.resolve(ui.style());
            let width = |t: String| ui.fonts_mut(|f| f.layout_no_wrap(t, font.clone(), egui::Color32::WHITE).size().x);
            let measured_at = Some((font.size, ui.pixels_per_point()));
            if self.measured_at != measured_at {
                self.measured_at = measured_at;
                self.items.iter_mut().for_each(|i| i.size_width = None);
            }
            let longest = self.items.iter_mut().map(|i| *i.size_width.get_or_insert_with(|| width(i.size_text.clone()))).fold(0.0, f32::max);
            let mut size_least = width(text("desktop.add.checking")).max(longest.min(260.0)).max(LEAST[2]);
            // While a line between two columns is dragged, and until its last move is in `widths`, Size waits to grow.
            let lines = ui.scope_id().with(egui::IdSalt::new("add links")).with("resize_column");
            let mut dragging = false;
            for (i, dragged) in self.dragged.iter_mut().enumerate() {
                if ui.ctx().read_response(lines.with(i)).is_some_and(|r| r.dragged()) {
                    (*dragged, dragging) = (true, true);
                }
            }
            if (dragging || self.dragging) && size_least > self.size_least {
                size_least = self.size_least;
                ui.ctx().request_repaint();
            }
            self.dragging = dragging;
            // Folder and Link give way to a wide Size column, so the whole table fits the window (Name keeps 140).
            let spare = full.width() - LEAST[0] - LEAST[1] - size_least - 4.0 * ui.spacing().item_spacing.x;
            let link_width = (spare - 120.0).clamp(LEAST[4], 260.0);
            let folder_width = (spare - link_width).clamp(LEAST[3], 120.0);
            // Once a column was dragged, only a status wider than Size as it is moves anything.
            let kept = self.dragged.contains(&true).then_some(&self.widths).filter(|w| w.len() == LEAST.len());
            let grew = size_least > kept.map_or(self.size_least + 0.5, |w| w[2]);
            self.size_least = size_least;
            let mut first = [Column::exact(LEAST[0]), Column::remainder(), Column::initial(size_least.max(150.0)), Column::initial(folder_width), Column::initial(link_width)];
            if grew && let Some(widths) = kept {
                let room = full.width() - 4.0 * spacing - ui.spacing().scroll.allocated_width();
                let kept = with_size_grown(widths, self.dragged, size_least, room);
                (1..first.len()).for_each(|i| first[i] = Column::initial(kept[i]));
            }
            let [tick, name, size, folder_column, link] = first;
            let table = TableBuilder::new(ui)
                .id_salt("add links")
                .striped(true)
                .resizable(true)
                .auto_shrink(false)
                // Exactly the room left: the table's own least height (200) would push the buttons out of a short window.
                .min_scrolled_height(0.0)
                .max_scroll_height(list_height - 30.0)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(tick)
                .column(name.at_least(LEAST[1]).clip(true))
                .column(size.at_least(size_least).clip(true))
                .column(folder_column.at_least(LEAST[3]).clip(true))
                .column(link.at_least(LEAST[4]).clip(true));
            if grew {
                table.reset();
            }
            table
                .header(26.0, |mut header| {
                    header.col(|_| {});
                    for (column, title) in [(LinkColumn::Name, text("desktop.add.columnName")), (LinkColumn::Size, text("desktop.add.columnSize")), (LinkColumn::Folder, text("desktop.add.columnFolder")), (LinkColumn::Link, text("desktop.add.columnLink"))] {
                        let mut title_area = None;
                        header.col(|ui| {
                            // The title row only: the column's own response reaches down over the list.
                            title_area = Some(ui.interact(ui.max_rect(), ui.scope_id().with(&title), Sense::click()));
                            ui.add_space(4.0);
                            ui.label(RichText::new(&title).color(palette.secondary));
                            if let Some((c, ascending)) = self.sort
                                && c == column
                            {
                                widgets::sort_mark(ui, ascending, palette.secondary);
                            }
                        });
                        let Some(cell) = title_area else { continue };
                        header_band = header_band.union(cell.rect);
                        let cell = cell.on_hover_text(text_with("desktop.add.sort.hover", &[("column", &title.to_lowercase())]));
                        cell.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &title));
                        if cell.clicked() {
                            clicked = Some(column);
                        }
                    }
                })
                .body(|body| {
                    widths = body.widths().to_vec();
                    body.rows(26.0, shown.len(), |mut row| {
                        let item = &mut self.items[shown[row.index()]];
                        let offline = matches!(item.known, Known::Problem(_) | Known::Nothing(_));
                        row.col(|ui| {
                            let name = text_with("desktop.add.tickName", &[("name", &item.name)]);
                            let tick = ui.add(crate::widgets::Tick::new(&mut item.ticked, "")).on_hover_text(text("desktop.add.tick.hover"));
                            tick.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, item.ticked, &name));
                        });
                        let dim = |text: &str| RichText::new(text).color(palette.secondary);
                        row.col(|ui| {
                            let text = if offline && !item.ticked { dim(&item.name) } else { RichText::new(&item.name) };
                            ui.add(egui::Label::new(text).truncate()).on_hover_text(&item.name);
                        });
                        row.col(|ui| {
                            let text = if offline { RichText::new(&item.size_text).color(palette.danger) } else { dim(&item.size_text) };
                            let r = ui.add(egui::Label::new(text).truncate());
                            if !item.size_text.is_empty() {
                                r.on_hover_text(&item.size_text);
                            }
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(dim(&folder)).truncate()).on_hover_text(&folder);
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(dim(&item.url)).truncate()).on_hover_text(&item.url);
                        });
                    });
                });
            let mut x = table_left - spacing / 2.0;
            for w in widths.iter().take(widths.len().saturating_sub(1)) {
                x += w + spacing;
                if x - table_left > LEAST[0] + spacing {
                    ui.painter().line_segment([egui::pos2(x, header_band.top() + 6.0), egui::pos2(x, header_band.bottom() - 6.0)], separator);
                }
            }
            self.widths = widths;
            if header_band.is_positive() {
                let y = header_band.bottom();
                ui.painter().line_segment([egui::pos2(full.left() - 4.0, y), egui::pos2(full.right() + 4.0, y)], separator);
            }
            ui.min_rect().height()
        }).inner;
        if let Some(column) = clicked {
            self.sort_by(column);
        }
        ui.add_space(8.0);
        let can_mirror = self.can_be_mirrors();
        if !can_mirror {
            self.as_mirrors = false;
        }
        let streams = self.checked().iter().any(|l| l.stream);
        if !streams {
            self.sound_only = false;
        }
        ui.horizontal(|ui| {
            ui.add_enabled(can_mirror, crate::widgets::Tick::new(&mut self.as_mirrors, text("desktop.add.asMirrors")))
                .on_hover_text(text("desktop.add.asMirrors.hover"))
                .on_disabled_hover_text(text("desktop.add.asMirrors.hover"));
            ui.add_space(30.0);
            ui.add_enabled(streams, crate::widgets::Tick::new(&mut self.sound_only, text("desktop.add.soundOfStreams")))
                .on_hover_text(text("desktop.add.soundOfStreams.hover"))
                .on_disabled_hover_text(text("desktop.add.soundOfStreams.hover"));
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(text("desktop.add.saveTo"));
            ui.allocate_ui(vec2(360.0, ui.spacing().interact_size.y), |ui| {
                widgets::folder_row(ui, &mut self.folder, &text("desktop.add.folderThem.hover"), &text("desktop.add.chooseThem.hover"), &text("desktop.add.choose.title"), &text("desktop.add.choose"));
            });
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            widgets::bottom_row(ui, |ui| {
                if widgets::default_button(ui, &text("desktop.add.download")).on_hover_text(crate::text::keyed(&text("desktop.add.downloadThem.hover"))).clicked() {
                    action = self.submit(true);
                }
                if widgets::button(ui, &text("desktop.add.add")).on_hover_text(text("desktop.add.addThem.hover")).clicked() {
                    action = self.submit(false);
                }
                if widgets::button(ui, &text("desktop.add.cancel")).on_hover_text(text("desktop.add.cancel.hover")).clicked() {
                    action = Some(Action::Close);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    widgets::dim(ui, self.summary()).on_hover_text(text("desktop.add.summary.hover"));
                });
            });
        });
        self.around_list = Some(ui.min_rect().bottom() - list_top - drawn_list);
        if action.is_none() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            action = self.submit(true);
        }
        action
    }
}

/// The last part of a link's path, until its server says the real name.
/// Whether a page's scan found no video, audio or stream (its pictures and documents don't count).
fn name_of(url: &str) -> String {
    url.trim_end_matches('/').rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or(url).to_string()
}

#[cfg(test)]
mod tests {
    use super::with_size_grown;

    const WIDTHS: [f32; 5] = [28.0, 300.0, 150.0, 100.0, 200.0];
    const FOLDER: [bool; 5] = [false, false, false, true, false];

    #[test]
    fn size_grows_into_free_room_first() {
        assert_eq!(with_size_grown(&WIDTHS, FOLDER, 200.0, 828.0), [28.0, 300.0, 200.0, 100.0, 200.0]);
        assert_eq!(with_size_grown(&WIDTHS, FOLDER, 200.0, 800.0), [28.0, 272.0, 200.0, 100.0, 200.0]);
        assert_eq!(with_size_grown(&WIDTHS, FOLDER, 120.0, 778.0), WIDTHS, "wide enough already");
    }

    #[test]
    fn a_dragged_column_gives_way_last_and_none_goes_under_its_least() {
        let name = [false, true, false, false, false];
        assert_eq!(with_size_grown(&WIDTHS, name, 250.0, 778.0), [28.0, 300.0, 250.0, 100.0, 100.0]);
        assert_eq!(with_size_grown(&WIDTHS, name, 330.0, 778.0), [28.0, 280.0, 330.0, 60.0, 80.0]);
        assert_eq!(with_size_grown(&[28.0, 140.0, 150.0, 60.0, 80.0], name, 200.0, 458.0), [28.0, 140.0, 200.0, 60.0, 80.0]);
    }

    #[test]
    fn a_table_dragged_wider_than_the_window_fits_again_if_columns_left_alone_can_give_way() {
        assert_eq!(with_size_grown(&WIDTHS, FOLDER, 200.0, 600.0), [28.0, 140.0, 200.0, 100.0, 132.0]);
        assert_eq!(with_size_grown(&WIDTHS, [true; 5], 200.0, 600.0), [28.0, 250.0, 200.0, 100.0, 200.0], "dragged ones give only what Size took");
    }
}
