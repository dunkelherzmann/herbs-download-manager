//! The download list's logic, apart from drawing it (SPECIFICATION.md §2.2): its eleven columns and what each cell
//! says, the sort, the sidebar's filters and the search, the selection, and the layout the window remembers.

use std::path::Path;

use hd_core::categories::Id;
use hd_core::format::{self, Filter};
use hd_core::manager::{Row, Status};

use crate::text::{fill, main_window as t, text, text_with};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Column {
    Name,
    Note,
    Status,
    Size,
    Speed,
    TimeLeft,
    Connections,
    Mirrors,
    Added,
    Finished,
    Location,
}

impl Column {
    pub const ALL: [Column; 11] = [
        Column::Name,
        Column::Note,
        Column::Status,
        Column::Size,
        Column::Speed,
        Column::TimeLeft,
        Column::Connections,
        Column::Mirrors,
        Column::Added,
        Column::Finished,
        Column::Location,
    ];

    /// The name a remembered layout gives it (the same as the Linux app's, so its layout carries over).
    pub fn key(self) -> &'static str {
        match self {
            Column::Name => "name",
            Column::Note => "note",
            Column::Status => "status",
            Column::Size => "size",
            Column::Speed => "speed",
            Column::TimeLeft => "time-left",
            Column::Connections => "connections",
            Column::Mirrors => "mirrors",
            Column::Added => "added",
            Column::Finished => "finished",
            Column::Location => "location",
        }
    }

    pub fn from_key(key: &str) -> Option<Column> {
        Column::ALL.into_iter().find(|c| c.key() == key)
    }

    pub fn title(self) -> &'static str {
        match self {
            Column::Name => t::COLUMN_NAME(),
            Column::Note => t::COLUMN_NOTE(),
            Column::Status => t::COLUMN_STATUS(),
            Column::Size => t::COLUMN_SIZE(),
            Column::Speed => t::COLUMN_SPEED(),
            Column::TimeLeft => t::COLUMN_TIME_LEFT(),
            Column::Connections => t::COLUMN_CONNECTIONS(),
            Column::Mirrors => t::COLUMN_MIRRORS(),
            Column::Added => t::COLUMN_ADDED(),
            Column::Finished => t::COLUMN_FINISHED(),
            Column::Location => t::COLUMN_LOCATION(),
        }
    }

    /// Widths that fit the window's first size (`FIRST_SIZE`, as the mockup has them) with every column shown at
    /// first whole; Name takes what's left, so its width here is only remembered, never used.
    pub fn initial_width(self) -> f32 {
        match self {
            Column::Name => 220.0,
            Column::Note => 92.0,
            Column::Status => 196.0,
            Column::Size => 116.0,
            Column::Speed => 68.0,
            Column::TimeLeft => 64.0,
            Column::Connections => 84.0,
            Column::Mirrors => 56.0,
            Column::Added => 128.0,
            Column::Finished => 128.0,
            Column::Location => 180.0,
        }
    }

    /// Date Finished and Location start hidden, as on the Mac; Name can't be hidden.
    pub fn shown_at_first(self) -> bool {
        !matches!(self, Column::Finished | Column::Location)
    }

    fn index(self) -> usize {
        Column::ALL.iter().position(|c| *c == self).unwrap_or(0)
    }
}

/// "Today at 10:48", "Yesterday at 09:02", or "3 Nov 2026 at 17:20", in the computer's time zone; `now` is in
/// seconds since 1970.
pub fn date_text(seconds: Option<u64>, now: i64) -> String {
    use chrono::{Local, TimeZone};
    let Some(s) = seconds else { return String::new() };
    let (Some(when), Some(now)) = (Local.timestamp_opt(s as i64, 0).single(), Local.timestamp_opt(now, 0).single()) else {
        return String::new();
    };
    use chrono::Datelike;
    let time = when.format("%H:%M").to_string();
    let (day, today) = (when.date_naive(), now.date_naive());
    if day == today {
        text_with("desktop.date.todayAt", &[("time", &time)])
    } else if today.pred_opt() == Some(day) {
        text_with("desktop.date.yesterdayAt", &[("time", &time)])
    } else {
        let values = [("day", when.day().to_string()), ("month", month(when.month())), ("year", when.year().to_string()), ("time", time)];
        text_with("desktop.date.dateAt", &values.iter().map(|(k, v)| (*k, v.as_str())).collect::<Vec<_>>())
    }
}

/// A month's short name in the language in use ("Nov", "nov").
fn month(m: u32) -> String {
    match m {
        1 => text("desktop.date.jan"),
        2 => text("desktop.date.feb"),
        3 => text("desktop.date.mar"),
        4 => text("desktop.date.apr"),
        5 => text("desktop.date.may"),
        6 => text("desktop.date.jun"),
        7 => text("desktop.date.jul"),
        8 => text("desktop.date.aug"),
        9 => text("desktop.date.sep"),
        10 => text("desktop.date.oct"),
        11 => text("desktop.date.nov"),
        _ => text("desktop.date.dec"),
    }
}

/// A folder as the Mac shows it: the home folder as ~, and / between the folders under it on every system (never
/// "~/Downloads\\Movies" on Windows).
pub fn tilde(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.iter().map(|c| c.to_string_lossy()).collect::<Vec<_>>().join("/")),
        None => path.display().to_string(),
    }
}

pub fn home() -> Option<std::path::PathBuf> {
    if let Some(home) = HOME_HERE.with(|h| h.borrow().clone()) {
        return Some(home);
    }
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(Into::into)
}

thread_local! {
    static HOME_HERE: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// The tests' home folder, for this thread only, so a picture reads "~/Downloads" on every computer.
#[doc(hidden)]
pub fn set_home_for_this_thread(home: Option<std::path::PathBuf>) {
    HOME_HERE.with(|h| *h.borrow_mut() = home);
}

/// A column's text for a row (L1–L10).
pub fn cell_text(column: Column, r: &Row, now: i64, home: Option<&Path>) -> String {
    match column {
        Column::Name => r.name.clone(),
        Column::Note => r.note.clone(),
        Column::Status => r.status_text.clone(),
        Column::Size => format::size_text(r.downloaded, r.size, r.status == Status::Finished),
        Column::Speed => format::speed_text(r.speed),
        Column::TimeLeft => format::time_left_text(r.time_left),
        Column::Connections => r.connections_text.clone(),
        Column::Mirrors => r.mirrors_text.clone(),
        Column::Added => date_text(Some(r.added), now),
        Column::Finished => date_text(r.finished, now),
        Column::Location => tilde(&r.folder, home),
    }
}

/// A torrent's Connections cell: "14 peers", with "14 peers (3 sending)" left to its hover text (main-torrent.png).
pub fn torrent_peers(r: &Row) -> String {
    if r.connections_text.is_empty() || r.connections_sort == 0 {
        return r.connections_text.clone();
    }
    crate::text::plural("torrentWindow.peerCount", u64::from(r.connections_sort), &[])
}

/// Whether a row's status is in red: a failed download, or a finished one whose unpack failed (not one waiting for
/// its password), as on Android.
pub fn status_in_red(r: &Row) -> bool {
    matches!(r.status, Status::Failed(_)) || r.unpack_failed
}

/// The bar under a name: shown while a download is unfinished and has something to show.
pub fn shows_bar(r: &Row) -> bool {
    // A failed download too: its bar starts red (the mockup's main window).
    r.status != Status::Finished && (r.fraction.is_some() || r.status.is_running() || r.downloaded > 0 || matches!(r.status, Status::Failed(_)))
}

/// The bar's hover text: "47%: 2.8 GB of 5.9 GB".
pub fn bar_hover(r: &Row) -> String {
    let done = format::bytes(r.downloaded);
    match (r.fraction, r.size) {
        (Some(f), Some(size)) => {
            let percent = fill(t::PERCENT(), &[("n", &((f * 100.0).floor() as u32).to_string())]);
            fill(t::BAR_HOVER(), &[("percent", &percent), ("done", &done), ("size", &format::bytes(size))])
        }
        _ => fill(t::BAR_UNKNOWN_HOVER(), &[("done", &done)]),
    }
}

/// How the list is sorted: by a column, one way or the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub column: Column,
    pub ascending: bool,
}

impl Default for Sort {
    /// Date Added, newest first (L8's default).
    fn default() -> Self {
        Sort { column: Column::Added, ascending: false }
    }
}

impl Sort {
    /// A click on a column's title: the same column turns the order around; another sorts by it, A to Z.
    pub fn clicked(self, column: Column) -> Sort {
        if column == self.column { Sort { column, ascending: !self.ascending } } else { Sort { column, ascending: true } }
    }
}

fn compare(column: Column, a: &Row, b: &Row) -> std::cmp::Ordering {
    let by = match column {
        Column::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        Column::Note => a.note.to_lowercase().cmp(&b.note.to_lowercase()),
        Column::Status => a.status_text.cmp(&b.status_text),
        Column::Size => a.size.cmp(&b.size).then(a.downloaded.cmp(&b.downloaded)),
        Column::Speed => a.speed.cmp(&b.speed),
        Column::TimeLeft => a.time_left.cmp(&b.time_left),
        Column::Connections => a.connections_sort.cmp(&b.connections_sort),
        Column::Mirrors => a.mirrors_sort.cmp(&b.mirrors_sort),
        Column::Added => a.added.cmp(&b.added),
        Column::Finished => a.finished.cmp(&b.finished),
        Column::Location => a.folder.cmp(&b.folder),
    };
    by.then(a.added.cmp(&b.added)).then(a.id.cmp(&b.id))
}

/// The rows the list shows: those in the sidebar's filter and category whose name, link or note holds the search, in
/// the sort's order.
pub fn shown(rows: &[Row], filter: Filter, category: Option<&Id>, search: &str, sort: Sort) -> Vec<Row> {
    let mut shown: Vec<Row> = rows
        .iter()
        .filter(|r| filter.matches(&r.status) && category.is_none_or(|c| r.category == *c) && r.matches(search))
        .cloned()
        .collect();
    shown.sort_by(|a, b| if sort.ascending { compare(sort.column, a, b) } else { compare(sort.column, b, a) });
    shown
}

/// The sidebar's counts: each filter's, and each category's of `groups` under it.
pub fn counts(rows: &[Row], groups: &[Id]) -> Vec<(usize, Vec<usize>)> {
    Filter::ALL
        .iter()
        .map(|f| {
            let groups = groups.iter().map(|g| rows.iter().filter(|r| f.matches(&r.status) && r.category == *g).count()).collect();
            (rows.iter().filter(|r| f.matches(&r.status)).count(), groups)
        })
        .collect()
}

/// The selected downloads, by id, in the order they were picked; `anchor` is where Shift-click ranges start and
/// `cursor` the row clicked or moved to last.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    picked: Vec<u64>,
    anchor: Option<u64>,
    cursor: Option<u64>,
}

impl Selection {
    pub fn contains(&self, id: u64) -> bool {
        self.picked.contains(&id)
    }

    pub fn len(&self) -> usize {
        self.picked.len()
    }

    pub fn is_empty(&self) -> bool {
        self.picked.is_empty()
    }

    /// A click on a row of `shown` (the list's ids in order): alone it selects that row; with Shift, the rows from
    /// the anchor to it; with ⌘ (Ctrl), it adds or takes away that one.
    pub fn click(&mut self, id: u64, shown: &[u64], shift: bool, toggle: bool) {
        self.cursor = Some(id);
        let at = |x: u64| shown.iter().position(|s| *s == x);
        if shift && let (Some(from), Some(to)) = (self.anchor.and_then(at), at(id)) {
            if !toggle {
                self.picked.clear();
            }
            for x in &shown[from.min(to)..=from.max(to)] {
                if !self.picked.contains(x) {
                    self.picked.push(*x);
                }
            }
            return;
        }
        if toggle {
            match self.picked.iter().position(|x| *x == id) {
                Some(i) => {
                    self.picked.remove(i);
                }
                None => self.picked.push(id),
            }
        } else {
            self.picked = vec![id];
        }
        self.anchor = Some(id);
    }

    /// Just this one (a right-click on a row outside the selection).
    /// Exactly these downloads (the feature tests' steps name theirs).
    pub fn set(&mut self, ids: &[u64]) {
        self.picked = ids.to_vec();
        self.anchor = ids.first().copied();
        self.cursor = ids.last().copied();
    }

    pub fn only(&mut self, id: u64) {
        self.picked = vec![id];
        self.anchor = Some(id);
        self.cursor = Some(id);
    }

    pub fn all(&mut self, shown: &[u64]) {
        self.picked = shown.to_vec();
    }

    /// Drops the rows the list no longer shows (filtered out, searched away or deleted).
    pub fn keep(&mut self, shown: &[u64]) {
        self.picked.retain(|id| shown.contains(id));
        for end in [&mut self.anchor, &mut self.cursor] {
            if end.is_some_and(|a| !shown.contains(&a)) {
                *end = None;
            }
        }
    }

    /// ↑ or ↓: the row above or below the one moved to last; with Shift the range from the anchor reaches it.
    pub fn step(&mut self, shown: &[u64], down: bool, shift: bool) {
        let here = self.cursor.and_then(|c| shown.iter().position(|x| *x == c));
        let last = shown.len().saturating_sub(1);
        let next = match (here, down) {
            (None, true) => 0,
            (None, false) => last,
            (Some(i), true) => (i + 1).min(last),
            (Some(i), false) => i.saturating_sub(1),
        };
        let Some(&id) = shown.get(next) else { return };
        if shift && self.anchor.is_some() {
            self.click(id, shown, true, false);
        } else {
            self.only(id);
        }
    }

    /// The selected rows, in the list's order.
    pub fn rows<'a>(&self, shown: &'a [Row]) -> Vec<&'a Row> {
        shown.iter().filter(|r| self.contains(r.id)).collect()
    }
}

/// What the window remembers between starts (layout.md, "Closing, remembering"): the sidebar's width, whether it
/// shows and which groups are open, the filter, the columns shown and their widths, the sort, and Keep on Top. The
/// window's size and place are eframe's.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub sidebar_width: f32,
    pub sidebar_shown: bool,
    pub open_groups: [bool; 5],
    pub filter: Filter,
    /// The category chosen under the filter, if one is.
    pub category: Option<Id>,
    pub shown: [bool; 11],
    pub widths: [f32; 11],
    /// The columns in the order the list shows them (their titles can be dragged).
    pub order: [Column; 11],
    pub sort: Sort,
    pub keep_on_top: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            sidebar_width: 200.0,
            sidebar_shown: true,
            open_groups: [true, false, false, false, false],
            filter: Filter::All,
            category: None,
            shown: Column::ALL.map(Column::shown_at_first),
            widths: Column::ALL.map(Column::initial_width),
            order: Column::ALL,
            sort: Sort::default(),
            keep_on_top: false,
        }
    }
}

pub const SIDEBAR_WIDTHS: std::ops::RangeInclusive<f32> = 190.0..=360.0;

impl Layout {
    pub fn is_shown(&self, c: Column) -> bool {
        c == Column::Name || self.shown[c.index()]
    }

    pub fn set_shown(&mut self, c: Column, on: bool) {
        if c != Column::Name {
            self.shown[c.index()] = on;
        }
    }

    pub fn width(&self, c: Column) -> f32 {
        self.widths[c.index()]
    }

    pub fn set_width(&mut self, c: Column, width: f32) {
        self.widths[c.index()] = width;
    }

    /// The columns the list shows, in order.
    pub fn columns(&self) -> Vec<Column> {
        self.order.into_iter().filter(|c| self.is_shown(*c)).collect()
    }

    /// Moves a column to just before another (None: to the end), as dragging its title does.
    pub fn move_column(&mut self, c: Column, before: Option<Column>) {
        if before == Some(c) {
            return;
        }
        let mut order: Vec<Column> = self.order.into_iter().filter(|o| *o != c).collect();
        let at = before.and_then(|b| order.iter().position(|o| *o == b)).unwrap_or(order.len());
        order.insert(at, c);
        self.order.copy_from_slice(&order);
    }

    /// One line per thing remembered; the Linux app's `column` and `sort` lines read the same.
    pub fn to_text(&self) -> String {
        let mut out = format!("sidebar {} {}\n", self.sidebar_width.round(), self.sidebar_shown as u8);
        // In the columns' order, as the Linux app writes them.
        for c in self.order {
            out.push_str(&format!("column {} {} {}\n", c.key(), self.width(c).round(), self.is_shown(c) as u8));
        }
        out.push_str(&format!("sort {} {}\n", self.sort.column.key(), self.sort.ascending as u8));
        out.push_str(&format!("groups {}\n", self.open_groups.map(|g| if g { '1' } else { '0' }).iter().collect::<String>()));
        // A category of one's own may have spaces in its name: it is the rest of the line.
        let category = self.category.as_ref().map(Id::key).unwrap_or_else(|| "-".into());
        out.push_str(&format!("filter {} {category}\n", self.filter.title()));
        out.push_str(&format!("keep-on-top {}\n", self.keep_on_top as u8));
        out
    }

    /// Reads what `to_text` wrote; anything it doesn't know, or out of range, keeps its default.
    pub fn from_text(text: &str) -> Layout {
        let mut l = Layout::default();
        let mut order: Vec<Column> = Vec::new();
        for line in text.lines() {
            let parts: Vec<&str> = line.split(' ').collect();
            match parts.as_slice() {
                ["sidebar", width, shown] => {
                    if let Ok(w) = width.parse::<f32>() {
                        l.sidebar_width = w.clamp(*SIDEBAR_WIDTHS.start(), *SIDEBAR_WIDTHS.end());
                    }
                    l.sidebar_shown = *shown != "0";
                }
                ["column", key, width, shown] => {
                    if let Some(c) = Column::from_key(key) {
                        if !order.contains(&c) {
                            order.push(c);
                        }
                        if let Ok(w) = width.parse::<f32>()
                            && (30.0..=2000.0).contains(&w)
                        {
                            l.set_width(c, w);
                        }
                        l.set_shown(c, *shown == "1");
                    }
                }
                ["sort", key, ascending] => {
                    if let Some(c) = Column::from_key(key) {
                        l.sort = Sort { column: c, ascending: *ascending == "1" };
                    }
                }
                ["groups", bits] if bits.len() == 5 => {
                    for (open, bit) in l.open_groups.iter_mut().zip(bits.chars()) {
                        *open = bit == '1';
                    }
                }
                ["filter", filter, category @ ..] if !category.is_empty() => {
                    if let Some(f) = Filter::ALL.into_iter().find(|f| f.title() == *filter) {
                        l.filter = f;
                        l.category = Id::from_key(&category.join(" "));
                    }
                }
                ["keep-on-top", on] => l.keep_on_top = *on == "1",
                _ => {}
            }
        }
        // Columns the text didn't name keep their place after the ones it did.
        let rest: Vec<Column> = Column::ALL.into_iter().filter(|c| !order.contains(c)).collect();
        order.extend(rest);
        l.order.copy_from_slice(&order);
        l
    }
}
