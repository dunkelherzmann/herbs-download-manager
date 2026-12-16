//! What the window tests share: a download list of every kind of download, held by a fake engine that does what
//! the real one does to the list and remembers each call, and a fixed clock.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use hd_core::format::FileKind;
use hd_core::manager::{Row, Status};
use hdm_app::engine::Engine;

/// The system a picture was drawn on, in its file name: pictures differ by fonts and GPU.
/// The system the tests draw the windows as: the one they run on, so each system's pictures show its own keys.
pub const OS: egui::os::OperatingSystem = if cfg!(target_os = "macos") {
    egui::os::OperatingSystem::Mac
} else if cfg!(windows) {
    egui::os::OperatingSystem::Windows
} else {
    egui::os::OperatingSystem::Nix
};

/// The pictures' wgpu setup: egui_kittest's own, without wgpu's DEBUG flag (on by default in a debug build), which turns
/// on Vulkan's debug_utils and names every buffer and layout through the loader. With tests drawing on many threads at
/// once, the GNOME 49 SDK's Vulkan loader (1.4.321) crashed in vkSetDebugUtilsObjectNameEXT (SIGSEGV in settings,
/// add and window, 7 cores, 2026-12-10). The names only help a graphics debugger. Linux only: on DX12 the flag also
/// changes how shaders are compiled, and without it GitHub's Windows runner drew the Add window's batch pictures one
/// pixel off (#389), so the Mac and Windows keep egui_kittest's setup as it is.
pub fn wgpu_setup() -> eframe::egui_wgpu::WgpuSetup {
    let mut setup = egui_kittest::wgpu::default_wgpu_setup();
    if let (true, eframe::egui_wgpu::WgpuSetup::CreateNew(new)) = (cfg!(target_os = "linux"), &mut setup) {
        new.instance_descriptor.flags.remove(eframe::wgpu::InstanceFlags::DEBUG);
    }
    setup
}

pub const SYSTEM: &str = if cfg!(target_os = "macos") { "mac" } else if cfg!(windows) { "windows" } else { "linux" };

/// 4 Dec 2026 at 12:00 in the computer's time zone, so "Today at …" reads the same on every run.
/// The modifiers a real keyboard sets for a shortcut's, as egui-winit reports them (the app's copy, which passes
/// Super on): the Ctrl key sets ctrl and command outside the Mac, ⌘ sets command and mac_cmd on it.
pub fn as_pressed(m: egui::Modifiers) -> egui::Modifiers {
    let mac = cfg!(target_os = "macos");
    let ctrl_key = m.ctrl || (m.command && !mac);
    let cmd_key = m.mac_cmd || (m.command && mac);
    egui::Modifiers { alt: m.alt, shift: m.shift, ctrl: ctrl_key, command: if mac { cmd_key } else { ctrl_key }, mac_cmd: cmd_key }
}

pub fn noon() -> i64 {
    use chrono::{Local, TimeZone};
    Local.with_ymd_and_hms(2026, 12, 4, 12, 0, 0).single().unwrap().timestamp()
}

pub fn row(id: u64, name: &str, status: Status) -> Row {
    let finished = status == Status::Finished;
    let running = status.is_running();
    Row {
        id,
        name: name.into(),
        kind: FileKind::of(name),
        category: hd_core::categories::Categories::default().of_type(name),
        status_text: hd_core::format::status_text(&status, (!finished).then_some(0.47)),
        status,
        downloaded: if finished { 2_400_000 } else { 2_800_000_000 },
        size: Some(if finished { 2_400_000 } else { 5_900_000_000 }),
        fraction: Some(if finished { 1.0 } else { 0.47 }),
        speed: if running { 9_100_000 } else { 0 },
        time_left: running.then_some(360),
        active_connections: if running { 4 } else { 0 },
        allowed_connections: 32,
        sources_in_use: 1,
        sources_known: 1,
        connections_text: if running { "4 / 32".into() } else { "4".into() },
        mirrors_text: if running { "1 / 1".into() } else { hd_core::language::text_with("mirrors.usedOfKnown", &[("used", "1"), ("known", "1")]) },
        connections_sort: 4,
        mirrors_sort: 1,
        added: (noon() - 3_600 * id as i64) as u64,
        finished: finished.then(|| (noon() - 1_800) as u64),
        folder: PathBuf::from("/Users/test/Downloads"),
        url: format!("https://example.org/files/{name}"),
        path: Some(PathBuf::from(format!("/Users/test/Downloads/{name}"))),
        live: if running { vec!["example.org — 4 connections".into()] } else { Vec::new() },
        resumable: true,
        needs_login: None,
        unpacked: None,
        unpack_failed: false,
        unpack_percent: None,
        note: String::new(),
    }
}

/// Eight downloads as the mockup `main` draws them, newest first.
pub fn sample() -> Vec<Row> {
    let mut big = row(1, "ubuntu-24.04-desktop-amd64.iso", Status::Downloading);
    big.mirrors_text = "2 / 3".into();
    big.allowed_connections = 8;
    big.connections_text = "4 / 8".into();
    let mut bunny = row(2, "Big Buck Bunny.mp4", Status::Downloading);
    bunny.note = "for the demo".into();
    bunny.fraction = Some(0.12);
    bunny.status_text = hd_core::format::status_text(&Status::Downloading, Some(0.12));
    let mut photos = row(3, "photos-2026.zip", Status::Paused);
    photos.note = "Anna's trip".into();
    photos.fraction = Some(0.63);
    photos.status_text = hd_core::format::status_text(&Status::Paused, Some(0.63));
    let mut setup = row(4, "setup-tools.dmg", Status::Waiting);
    setup.status_text = hd_core::format::status_text(&Status::Waiting, None);
    setup.downloaded = 0;
    setup.fraction = Some(0.0);
    let mut podcast = row(5, "podcast-ep12.mp3", Status::Failed("404 Not Found".into()));
    podcast.downloaded = 0;
    podcast.size = None;
    podcast.fraction = None;
    let mut report = row(6, "report.pdf", Status::Finished);
    report.note = "tax 2026".into();
    let readme = row(7, "README.md", Status::Finished);
    let archive = row(8, "archive-part2.rar", Status::Finished);
    vec![big, bunny, photos, setup, podcast, report, readme, archive]
}

/// Four segments for an unfinished download with something done: the first complete, two being fetched (by no
/// one while it isn't running), the last not begun.
pub fn segments_of(r: &Row) -> Option<Vec<hd_core::segments::Segment>> {
    use hd_core::segments::Segment;
    let size = r.size?;
    let done = (size as f64 * r.fraction?) as u64;
    if r.status == Status::Finished || done == 0 {
        return None;
    }
    let q = size / 4;
    let owner = |n| r.status.is_running().then_some(n);
    let first = done.min(q);
    let rest = (done - first) / 2;
    Some(vec![
        Segment { start: 0, end: q, pos: first, owner: (first < q).then_some(0).and(owner(0)) },
        Segment { start: q, end: 2 * q, pos: q + rest.min(q), owner: owner(1) },
        Segment { start: 2 * q, end: 3 * q, pos: 2 * q + rest.min(q), owner: owner(2) },
        Segment { start: 3 * q, end: size, pos: 3 * q, owner: None },
    ])
}

#[derive(Default)]
pub struct State {
    pub rows: Vec<Row>,
    pub queue_running: bool,
    pub calls: Vec<String>,
    pub removed: Vec<Row>,
    pub segments: std::collections::HashMap<u64, Vec<hd_core::segments::Segment>>,
    pub speed_limit: std::collections::HashMap<u64, u64>,
    pub checksum: std::collections::HashMap<u64, hd_core::checksum::Checksum>,
    /// What the scheduler would do now that the queue is done, handed over once.
    pub queue_done: Option<hd_core::schedule::WhenDone>,
    /// Settings ▸ Show a notification when a download finishes (S9) turned off.
    pub quiet: bool,
    /// Settings ▸ Show the download speed (S30) off.
    pub no_speed: bool,
    /// The round of retries the queue waits for (§11.2), and each waiting download's status hover.
    pub retry: Option<hd_core::manager::RetryRound>,
    pub retry_hovers: std::collections::HashMap<u64, String>,
    /// Torrents (§19), by id, as their windows show them.
    pub torrents: std::collections::HashMap<u64, hd_core::manager::TorrentView>,
    /// Finished archives Unpack applies to, and the passwords archives wait for (§20).
    pub unpackable: std::collections::HashSet<u64>,
    pub asks: Vec<hd_core::manager::PasswordAsk>,
    pub unpack_percent: std::collections::HashMap<u64, u8>,
    /// Each download's own proxy (§9.2), the ones reconnecting through a new one, and auto speed-up's line (§8).
    pub proxy: std::collections::HashMap<u64, hd_core::http::DownloadProxy>,
    pub reconnecting: std::collections::HashSet<u64>,
    pub speed_up: std::collections::HashMap<u64, String>,
}

/// What the Download window shows of a download: the main link, a mirror and one that served a different file;
/// three connections while it runs.
pub fn detail_of(row: Row, segments: Vec<hd_core::segments::Segment>, speed_limit: Option<u64>, checksum: Option<hd_core::checksum::Checksum>) -> hd_core::manager::Detail {
    use hd_core::transfer::{ConnInfo, SourceInfo, SourceStatus};
    let running = row.status.is_running();
    let mirror = row.url.replace("example.org", "mirror.example.net");
    let old = row.url.replace("example.org", "old.example.com");
    let sources = vec![
        SourceInfo { url: row.url.clone(), status: if running { SourceStatus::Working } else { SourceStatus::Idle }, enabled: true, active: if running { 3 } else { 0 }, speed: if running { 6_900_000 } else { 0 }, bytes: 1_900_000_000 },
        SourceInfo { url: mirror.clone(), status: if running { SourceStatus::Working } else { SourceStatus::Idle }, enabled: true, active: if running { 1 } else { 0 }, speed: if running { 2_200_000 } else { 0 }, bytes: 900_000_000 },
        SourceInfo { url: old, status: SourceStatus::DifferentFile, enabled: false, active: 0, speed: 0, bytes: 0 },
    ];
    let connections = if running {
        segments
            .iter()
            .filter(|s| s.owner.is_some())
            .enumerate()
            .map(|(i, s)| ConnInfo { id: i, source: if i == 1 { mirror.clone() } else { row.url.clone() }, start: s.start, end: s.end, pos: s.pos, bytes: s.pos - s.start, speed: 3_000_000 + 400_000 * i as u64, state: hd_core::language::text("connection.downloading") })
            .collect()
    } else {
        Vec::new()
    };
    // The count above the list is the list's own length.
    let mut row = row;
    row.active_connections = connections.len() as u32;
    hd_core::manager::Detail { row, segments, connections, sources, speed_limit, checksum, verified: None, proxy: Default::default(), reconnecting: false, speed_up: None }
}

/// A fake engine over a shared list; the test keeps a handle to look at it.
#[derive(Clone, Default)]
pub struct Fake(pub Arc<Mutex<State>>);

impl Fake {
    pub fn with(rows: Vec<Row>) -> Fake {
        let segments = rows.iter().filter_map(|r| Some((r.id, segments_of(r)?))).collect();
        Fake(Arc::new(Mutex::new(State { rows, segments, ..Default::default() })))
    }
    pub fn calls(&self) -> Vec<String> {
        self.0.lock().unwrap().calls.clone()
    }
    pub fn ids(&self) -> Vec<u64> {
        self.0.lock().unwrap().rows.iter().map(|r| r.id).collect()
    }
    fn call(&self, what: String) {
        self.0.lock().unwrap().calls.push(what);
    }
}

impl Engine for Fake {
    fn rows(&self) -> Vec<Row> {
        self.0.lock().unwrap().rows.clone()
    }
    fn queue_running(&self) -> bool {
        self.0.lock().unwrap().queue_running
    }
    fn notify_when_finished(&self) -> bool {
        !self.0.lock().unwrap().quiet
    }
    fn show_speed(&self) -> bool {
        !self.0.lock().unwrap().no_speed
    }
    fn take_queue_done(&self) -> Option<hd_core::schedule::WhenDone> {
        self.0.lock().unwrap().queue_done.take()
    }
    fn queue_text(&self) -> Option<String> {
        let s = self.0.lock().unwrap();
        if let Some(r) = &s.retry {
            let values = [("failed", r.failed.to_string()), ("toRetry", r.to_retry.to_string()), ("n", r.number.to_string()), ("of", r.times.to_string()), ("time", r.wait.clone())];
            return Some(hd_core::language::text_with("retry.queueDone", &values.iter().map(|(k, v)| (*k, v.as_str())).collect::<Vec<_>>()));
        }
        let waiting = s.rows.iter().filter(|r| r.status == Status::Waiting).count();
        // As the engine words it (Manager::queue_text).
        match (s.queue_running, waiting) {
            (true, 0) => Some(hd_core::language::text("queue.running")),
            (true, n) => Some(hd_core::language::text_with("queue.runningWaiting", &[("n", &n.to_string())])),
            (false, 0) => None,
            (false, n) => Some(hd_core::language::text_with("queue.stoppedWaiting", &[("n", &n.to_string())])),
        }
    }
    fn any_running(&self) -> bool {
        self.0.lock().unwrap().rows.iter().any(|r| r.status.is_running())
    }
    fn retry_round(&self) -> Option<hd_core::manager::RetryRound> {
        self.0.lock().unwrap().retry.clone()
    }
    fn retry_hover(&self, id: u64) -> Option<String> {
        self.0.lock().unwrap().retry_hovers.get(&id).cloned()
    }
    fn retry_now(&self) {
        self.call("retry_now".into());
    }
    fn stop_retrying(&self) {
        self.call("stop_retrying".into());
        let mut s = self.0.lock().unwrap();
        s.retry = None;
        s.retry_hovers.clear();
    }
    fn sign_in(&self, host: &str, user: &str, password: &str) {
        self.call(format!("sign_in {host} {user} {password}"));
    }
    fn resume(&self, ids: &[u64]) {
        self.call(format!("resume {ids:?}"));
    }
    fn pause(&self, ids: &[u64]) {
        self.call(format!("pause {ids:?}"));
    }
    fn pause_all(&self) {
        self.call("pause_all".into());
    }
    fn restart(&self, ids: &[u64]) {
        self.call(format!("restart {ids:?}"));
    }
    fn start_queue(&self) {
        self.call("start_queue".into());
        self.0.lock().unwrap().queue_running = true;
    }
    fn stop_queue(&self) {
        self.call("stop_queue".into());
        self.0.lock().unwrap().queue_running = false;
    }
    fn remove(&self, ids: &[u64], delete_files: bool) -> Vec<PathBuf> {
        self.call(format!("remove {ids:?} files {delete_files}"));
        let mut s = self.0.lock().unwrap();
        let (gone, kept): (Vec<Row>, Vec<Row>) = s.rows.drain(..).partition(|r| ids.contains(&r.id));
        s.rows = kept;
        s.removed = gone;
        Vec::new()
    }
    fn remove_for_good(&self, ids: &[u64]) -> Vec<PathBuf> {
        self.call(format!("remove_for_good {ids:?}"));
        let mut s = self.0.lock().unwrap();
        s.rows.retain(|r| !ids.contains(&r.id));
        s.removed.clear();
        Vec::new()
    }
    fn undo_remove(&self) -> usize {
        self.call("undo_remove".into());
        let mut s = self.0.lock().unwrap();
        let back = std::mem::take(&mut s.removed);
        let n = back.len();
        s.rows.extend(back);
        s.rows.sort_by_key(|r| r.id);
        n
    }
    fn set_connections(&self, id: u64, n: u32) {
        self.call(format!("set_connections {id} {n}"));
    }
    fn set_note(&self, id: u64, note: &str) {
        self.call(format!("set_note {id} {note}"));
        let mut s = self.0.lock().unwrap();
        if let Some(r) = s.rows.iter_mut().find(|r| r.id == id) {
            r.note = note.split_whitespace().collect::<Vec<_>>().join(" ");
        }
    }
    fn rename_file(&self, id: u64, name: &str) -> Result<PathBuf, String> {
        self.call(format!("rename_file {id} {name}"));
        if name.contains('/') {
            return Err("That isn't a file name".into());
        }
        let mut s = self.0.lock().unwrap();
        let r = s.rows.iter_mut().find(|r| r.id == id).ok_or("gone")?;
        r.name = name.into();
        Ok(r.folder.join(name))
    }

    fn segments(&self, id: u64) -> Vec<hd_core::segments::Segment> {
        self.0.lock().unwrap().segments.get(&id).cloned().unwrap_or_default()
    }
    fn detail(&self, id: u64) -> Option<hd_core::manager::Detail> {
        let s = self.0.lock().unwrap();
        let row = s.rows.iter().find(|r| r.id == id)?.clone();
        let mut d = detail_of(row, s.segments.get(&id).cloned().unwrap_or_default(), s.speed_limit.get(&id).copied(), s.checksum.get(&id).cloned());
        d.proxy = s.proxy.get(&id).cloned().unwrap_or_default();
        d.reconnecting = s.reconnecting.contains(&id);
        d.speed_up = s.speed_up.get(&id).cloned();
        if d.reconnecting {
            d.row.status_text = d.proxy.reconnecting_text();
        }
        Some(d)
    }
    fn torrent(&self, id: u64) -> Option<hd_core::manager::TorrentView> {
        self.0.lock().unwrap().torrents.get(&id).cloned()
    }
    fn choose_torrent_files(&self, id: u64, chosen: &[usize]) -> Result<(), String> {
        self.call(format!("choose_torrent_files {id} {chosen:?}"));
        if let Some(t) = self.0.lock().unwrap().torrents.get_mut(&id) {
            for f in &mut t.files {
                f.chosen = chosen.contains(&f.index);
            }
        }
        Ok(())
    }
    fn can_unpack(&self, id: u64) -> bool {
        self.0.lock().unwrap().unpackable.contains(&id)
    }
    fn unpack(&self, ids: &[u64]) {
        self.call(format!("unpack {ids:?}"));
    }
    fn unpack_percent(&self, id: u64) -> Option<u8> {
        self.0.lock().unwrap().unpack_percent.get(&id).copied()
    }
    fn password_asks(&self) -> Vec<hd_core::manager::PasswordAsk> {
        self.0.lock().unwrap().asks.clone()
    }
    fn answer_password(&self, id: u64, password: Option<String>) {
        self.call(format!("answer_password {id} {password:?}"));
        self.0.lock().unwrap().asks.retain(|a| a.id != id);
    }
    fn stop_sharing(&self, id: u64) {
        self.call(format!("stop_sharing {id}"));
        if let Some(t) = self.0.lock().unwrap().torrents.get_mut(&id) {
            t.sharing = false;
        }
    }
    fn set_proxy(&self, id: u64, proxy: hd_core::http::DownloadProxy) {
        self.call(format!("set_proxy {id} {proxy:?}"));
        self.0.lock().unwrap().proxy.insert(id, proxy);
    }
    fn set_speed_limit(&self, id: u64, limit: Option<u64>) {
        self.call(format!("set_speed_limit {id} {limit:?}"));
        let mut s = self.0.lock().unwrap();
        match limit {
            Some(l) => s.speed_limit.insert(id, l),
            None => s.speed_limit.remove(&id),
        };
    }
    fn set_checksum(&self, id: u64, checksum: Option<hd_core::checksum::Checksum>) {
        self.call(format!("set_checksum {id} {:?}", checksum.as_ref().map(|c| c.algorithm.name())));
        let mut s = self.0.lock().unwrap();
        match checksum {
            Some(c) => s.checksum.insert(id, c),
            None => s.checksum.remove(&id),
        };
    }
    fn add_mirrors(&self, id: u64, urls: &[String]) -> usize {
        self.call(format!("add_mirrors {id} {urls:?}"));
        urls.len()
    }
    fn make_main(&self, id: u64, url: &str) -> bool {
        self.call(format!("make_main {id} {url}"));
        true
    }
    fn remove_source(&self, id: u64, url: &str) {
        self.call(format!("remove_source {id} {url}"));
    }
    fn set_source_enabled(&self, id: u64, url: &str, on: bool) {
        self.call(format!("set_source_enabled {id} {url} {on}"));
    }
}

/// Checks `tests/snapshots/NAME.controls.json` beside the picture: every control of the window in reading order,
/// its role, label, place and size in points, from the accessibility tree. The Designer judges spacing from it.
/// Compared like the picture, never rewritten on a plain run: rewriting it each run left a machine whose committed
/// list was stale with a changed tracked file and no failure (Linux's Keep on Top alert, 2026-12-05). A list that
/// differs fails, with the new one beside it as `NAME.controls.new.json`; `UPDATE_SNAPSHOTS=1` writes it, as it does
/// the pictures, and a missing one is written.
pub fn check_controls<S>(h: &egui_kittest::Harness<'_, S>, name: &str) {
    use egui_kittest::kittest::NodeT;
    let quoted = |t: &str| {
        let mut out = String::from("\"");
        for c in t.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    };
    let scale = f64::from(h.ctx.pixels_per_point());
    let mut rows: Vec<(i32, i32, String)> = Vec::new();
    let mut waiting: Vec<_> = h.root().children().collect();
    while let Some(node) = waiting.pop() {
        waiting.extend(node.children());
        let access = node.accesskit_node();
        let Some(rect) = access.bounding_box() else { continue };
        let label = access.label().or_else(|| access.value()).unwrap_or_default();
        let (x, y, w, hh) = (rect.x0 / scale, rect.y0 / scale, rect.width() / scale, rect.height() / scale);
        if label.is_empty() || ![x, y, w, hh].iter().all(|n| n.is_finite()) || w <= 0.0 {
            continue;
        }
        let row = format!(
            "{{\"role\": {}, \"label\": {}, \"x\": {x:.1}, \"y\": {y:.1}, \"w\": {w:.1}, \"h\": {hh:.1}}}",
            quoted(&format!("{:?}", access.role())),
            quoted(&label)
        );
        rows.push((y.round() as i32, x.round() as i32, row));
    }
    rows.sort();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots").join(format!("{name}.controls.json"));
    let list = format!("[\n{}\n]\n", rows.into_iter().map(|r| r.2).collect::<Vec<_>>().join(",\n"));
    let new = path.with_file_name(format!("{}.controls.new.json", std::path::Path::new(name).file_name().unwrap().to_string_lossy()));
    let _ = std::fs::remove_file(&new);
    let update = std::env::var("UPDATE_SNAPSHOTS").is_ok_and(|v| !matches!(v.as_str(), "" | "0" | "false" | "no" | "off"));
    match std::fs::read_to_string(&path) {
        Ok(old) if old == list => {}
        Ok(_) if !update => {
            std::fs::write(&new, list).unwrap();
            panic!("{name}: the controls differ from {} (the new list is {}); run with UPDATE_SNAPSHOTS=1 to take it", path.display(), new.display());
        }
        _ => {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, list).unwrap();
        }
    }
}

/// Fails when two texts or controls of the window are drawn over each other (Herb's Cash Flow's rule: nothing is cut
/// off or drawn over another; the room is made instead). Menus, hover texts and alerts lie over the window on
/// purpose, so pictures of them aren't checked.
pub fn assert_no_overlaps<S>(h: &egui_kittest::Harness<'_, S>, name: &str) {
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT;
    let leaf = |r: Role| {
        matches!(r, Role::Label | Role::Button | Role::CheckBox | Role::ComboBox | Role::TextInput | Role::SpinButton | Role::Tab | Role::Link | Role::RadioButton)
    };
    let mut items: Vec<(String, egui::accesskit::Rect, String)> = Vec::new();
    let mut waiting: Vec<_> = h.root().children().collect();
    while let Some(node) = waiting.pop() {
        waiting.extend(node.children());
        let a = node.accesskit_node();
        if !leaf(a.role()) {
            continue;
        }
        let Some(rect) = a.bounding_box() else { continue };
        let label = a.label().or_else(|| a.value()).unwrap_or_default();
        if rect.width() <= 0.5 || rect.height() <= 0.5 || label.trim().is_empty() {
            continue;
        }
        items.push((format!("{:?} “{label}”", a.role()), rect, label));
    }
    let scale = f64::from(h.ctx.pixels_per_point());
    let mut clashes = Vec::new();
    let inside = |a: &egui::accesskit::Rect, b: &egui::accesskit::Rect| a.x0 >= b.x0 - 0.5 && a.x1 <= b.x1 + 0.5 && a.y0 >= b.y0 - 0.5 && a.y1 <= b.y1 + 0.5;
    for (i, (a, ra, la)) in items.iter().enumerate() {
        for (b, rb, lb) in &items[i + 1..] {
            // A control's own caption inside it (a column title's click area and its words) is one thing.
            if la == lb && (inside(ra, rb) || inside(rb, ra)) {
                continue;
            }
            // A button set wholly inside another (a sidebar row's ▸) is nested on purpose, as in Finder.
            if a.starts_with("Button") && b.starts_with("Button") && (inside(ra, rb) || inside(rb, ra)) {
                continue;
            }
            let w = (ra.x1.min(rb.x1) - ra.x0.max(rb.x0)) / scale;
            let hh = (ra.y1.min(rb.y1) - ra.y0.max(rb.y0)) / scale;
            if w > 1.0 && hh > 1.0 {
                clashes.push(format!("{a} and {b} ({w:.0}×{hh:.0} pt)"));
            }
        }
    }
    assert!(clashes.is_empty(), "{name}: drawn over each other:\n{}", clashes.join("\n"));
    // Nothing runs past the window's edge either: text measures a little larger on some systems than on others.
    let window = h.ctx.content_rect();
    let cut: Vec<String> = items
        .iter()
        .filter(|(_, r, _)| r.x0 / scale < f64::from(window.left()) - 0.5 || r.y0 / scale < f64::from(window.top()) - 0.5 || r.x1 / scale > f64::from(window.right()) + 0.5 || r.y1 / scale > f64::from(window.bottom()) + 0.5)
        .map(|(what, r, _)| format!("{what} at {:.0},{:.0}–{:.0},{:.0}", r.x0 / scale, r.y0 / scale, r.x1 / scale, r.y1 / scale))
        .collect();
    assert!(cut.is_empty(), "{name}: cut at the window's edge ({window:?}):\n{}", cut.join("\n"));
}
