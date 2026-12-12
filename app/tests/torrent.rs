//! The torrent windows (§19): a torrent's Download window over the fake engine (its tabs, choosing its files, Stop
//! Sharing), and New Download for a `.torrent` file and a magnet link over a real engine that never goes online.
//! Each pictured in light and dark, in English and Spanish.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{Fake, noon, row};
use egui::accesskit::{Role, Toggled};
use egui::{Theme, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotResults};
use hd_core::manager::{Manager, Status, TorrentFile, TorrentView};
use hdm_app::system::System;
use hdm_app::text::text;
use hdm_app::windows::download::{DownloadWindow, Tab};
use hdm_app::windows::new_download::NewDownload;
use hdm_app::windows::{Kind, Open};

/// The torrent the mockups show: three folders and three files of its own, 14 files in all, by path and size.
const FILES: [(&str, u64); 14] = [
    ("Sprite Fright/sprite-fright-4k.mp4", 1_800_000_000),
    ("Sprite Fright/sprite-fright.srt", 48_000),
    ("Sprite Fright/poster.jpg", 2_100_000),
    ("Charge/charge-1080p.mp4", 900_000_000),
    ("Charge/charge-4k.mp4", 800_000_000),
    ("Charge/notes.txt", 4_000),
    ("Wing It!/wing-it-1080p.mp4", 640_000_000),
    ("Wing It!/wing-it-720p.mp4", 355_950_000),
    ("Wing It!/wing-it.srt", 40_000),
    ("Wing It!/wing-it-poster.png", 4_000_000),
    ("Wing It!/making-of.txt", 10_000),
    ("credits.txt", 3_000),
    ("README.txt", 2_000),
    ("blender-open-movies.nfo", 1_000),
];
const NAME: &str = "Blender Open Movies";
const LINK: &str = "https://torrents.example.org/blender-open-movies.torrent";

// ---- The Download window of a torrent, over the fake engine ----

/// The torrent at 37% with two files skipped (1), and the same torrent finished and sharing (2), in the folder named
/// after it. Their rows' sizes are their views' chosen files', so the header and the tabs agree.
fn fake() -> Fake {
    let folder = PathBuf::from("/Users/test/Downloads/Blender Open Movies");
    let rows = [(1, Status::Downloading, false), (2, Status::Finished, true)].map(|(id, status, finished)| {
        let v = view(finished);
        let chosen = v.files.iter().filter(|f| f.chosen);
        let (size, have): (u64, u64) = chosen.fold((0, 0), |(s, h), f| (s + f.size, h + f.have));
        let mut r = row(id, NAME, status);
        r.url = LINK.into();
        r.folder = folder.clone();
        r.path = Some(folder.clone());
        r.size = Some(size);
        r.downloaded = have;
        r.fraction = Some(have as f64 / size as f64);
        r.mirrors_text = String::new();
        r
    });
    let fake = Fake::with(rows.to_vec());
    {
        let mut s = fake.0.lock().unwrap();
        s.torrents.insert(1, view(false));
        s.torrents.insert(2, view(true));
    }
    fake
}

fn view(finished: bool) -> TorrentView {
    let skipped = [4, 12];
    let have = |i: usize, size: u64| match i {
        _ if finished => size,
        0 => size * 6 / 10,
        3 => size * 3 / 10,
        6 => size / 20,
        7..=10 | 4 | 12 => 0,
        _ => size,
    };
    let files = FILES
        .iter()
        .enumerate()
        .map(|(index, (path, size))| TorrentFile { index, path: (*path).into(), size: *size, have: have(index, *size), chosen: !skipped.contains(&index) })
        .collect();
    let peer = |address: &str, client: &str, down: u64, up: u64| hd_core::torrent::Peer { address: address.into(), client: Some(client.into()), down, up };
    TorrentView {
        hash: "9f3c41d2a07be5c0e81f44a9b3d6c2e7a5f01b88".into(),
        files,
        // Only the chosen files' pieces (3.7 of 4.5 GB), even finished.
        pieces_have: if finished { 2_566 } else { 959 },
        pieces: 3_120,
        // 390 runs of 8 pieces, about as many as it has: the first ones, then some here and there (rarest first).
        piece_map: (0..390).map(|i| finished || i < 50 || (i / 5 * 37) % 100 < 22).collect(),
        uploaded: 1_200_000_000,
        ratio: 0.32,
        // Worded by the core, in the picture's language.
        line: hd_core::torrent::status_line(&hd_core::torrent::Status {
            state: hd_core::torrent::State::Running,
            have: 0,
            size: 0,
            finished,
            down: 2_100_000,
            up: 180_000,
            uploaded: 0,
            peers: if finished { 6 } else { 14 },
            sending: if finished { 0 } else { 3 },
            pieces_have: 0,
            pieces: 0,
            piece_map: Vec::new(),
            file_progress: Vec::new(),
        }),
        peers: vec![
            peer("203.0.113.24:51413", "Transmission 4.0", 820_000, 40_000),
            peer("198.51.100.7:6881", "qBittorrent 5.0", 610_000, 0),
            peer("192.0.2.140:42069", "libtorrent 2.0", 540_000, 12_000),
            peer("203.0.113.88:6881", "Deluge 2.1", 0, 96_000),
        ],
        trackers: vec!["udp://tracker.example.org:1337".into(), "https://tracker.example.net/announce".into()],
        sharing: finished,
    }
}

/// The window on its own, as its viewport draws it.
struct Alone(DownloadWindow);

impl eframe::App for Alone {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let fill = hdm_app::theme::of(ui).content;
        egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            let _ = self.0.ui(ui);
        });
    }
}

fn alone(fake: &Fake, id: u64, tab: Tab, theme: Theme) -> Harness<'static, Alone> {
    hdm_app::list::set_home_for_this_thread(Some("/Users/test".into()));
    let engine: std::rc::Rc<dyn hdm_app::engine::Engine> = std::rc::Rc::new(fake.clone());
    let window = DownloadWindow::new(engine, System::CURRENT, id, tab).with_clock(noon);
    let mut h = Harness::builder()
        .with_size(hdm_app::windows::download::SIZE)
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install)
        .wgpu_setup(common::wgpu_setup())
        .build_eframe(|_| Alone(window));
    h.run_steps(3);
    h
}

/// Pictures the window in light and dark, then both again in Spanish (NAME_es).
fn both(name: &str, id: u64, tab: Tab, results: &mut SnapshotResults, setup: impl Fn(&mut Harness<'_, Alone>)) {
    for (language, words) in [(None, ""), (Some("es"), "_es")] {
        hd_core::language::set_for_this_thread(language);
        for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            let mut h = alone(&fake(), id, tab, theme);
            setup(&mut h);
            let name = format!("torrent/{name}{words}_{}_{suffix}", common::SYSTEM);
            h.snapshot(&name);
            common::check_controls(&h, &name);
            // A hover text lies over what's under it on purpose.
            if !name.contains("_hover") {
                common::assert_no_overlaps(&h, &name);
            }
            results.extend(h.take_snapshot_results());
        }
    }
    hd_core::language::set_for_this_thread(None);
}

fn close_folder(h: &mut Harness<'_, Alone>, folder: &str) {
    h.get_by_role_and_label(Role::Button, &hdm_app::text::text_with("torrentWindow.closeFolder", &[("name", folder)])).click();
    h.run_steps(2);
}

/// A torrent's folder under the home folder reads with / between its folders on every system, as "~/Downloads"
/// does (Windows once showed "~/Downloads\\Blender Open Movies").
#[test]
fn a_folder_under_home_reads_with_one_separator() {
    let home = PathBuf::from("/Users/test");
    let folder = home.join("Downloads").join("Blender Open Movies");
    assert_eq!(hdm_app::list::tilde(&folder, Some(&home)), "~/Downloads/Blender Open Movies");
    assert_eq!(hdm_app::list::tilde(&home, Some(&home)), "~");
}

#[test]
fn each_torrent_tab_is_pictured_in_light_and_dark() {
    let mut results = SnapshotResults::new();
    both("info", 1, Tab::Info, &mut results, |_| {});
    // Two folders closed, so every line fits.
    both("files", 1, Tab::Files, &mut results, |h| {
        close_folder(h, "Sprite Fright");
        close_folder(h, "Wing It!");
    });
    both("peers", 1, Tab::Peers, &mut results, |_| {});
    both("trackers", 1, Tab::Trackers, &mut results, |_| {});
    both("options", 1, Tab::Options, &mut results, |_| {});
    both("sharing", 2, Tab::Info, &mut results, |_| {});
}

/// Hovers `node` until its hover text shows.
fn hover(h: &mut Harness<'_, Alone>, role: Role, label: &str) {
    h.get_by_role_and_label(role, label).hover();
    h.run_steps(4);
}

#[test]
fn the_torrent_tabs_hover_texts_are_pictured() {
    let mut results = SnapshotResults::new();
    both("info_copy_hover", 1, Tab::Info, &mut results, |h| {
        hover(h, Role::Button, &text("torrentWindow.copy"));
        h.get_by_label(&text("torrentWindow.copy.hover"));
    });
    both("files_skipped_hover", 1, Tab::Files, &mut results, |h| {
        close_folder(h, "Sprite Fright");
        close_folder(h, "Wing It!");
        hover(h, Role::CheckBox, "charge-4k.mp4");
        h.get_by_label(&hdm_app::text::text_with("torrentWindow.file.hover", &[("name", "charge-4k.mp4")]));
    });
    both("options_limit_hover", 1, Tab::Options, &mut results, |h| {
        hover(h, Role::CheckBox, &text("desktop.download.limitTo"));
        h.get_by_label(&text("torrentWindow.speedLimit.hover"));
    });
}

#[test]
fn the_peers_tab_reads_a_still_peer_as_0_b_per_second() {
    let h = alone(&fake(), 1, Tab::Peers, Theme::Light);
    assert_eq!(h.get_all_by_label("0 B/s").count(), 2, "qBittorrent's ↑ and Deluge's ↓");
    assert!(h.query_by_label_contains("bytes/s").is_none());
}

#[test]
fn the_header_of_a_torrent_breaks_its_line_rather_than_cut_it() {
    // A narrow window: the line goes on a second line, every part of it whole.
    let fake = fake();
    hdm_app::list::set_home_for_this_thread(Some("/Users/test".into()));
    let engine: std::rc::Rc<dyn hdm_app::engine::Engine> = std::rc::Rc::new(fake.clone());
    let window = DownloadWindow::new(engine, System::CURRENT, 1, Tab::Info).with_clock(noon);
    let mut h = Harness::builder().with_size(vec2(560.0, 500.0)).with_theme(Theme::Light).with_os(common::OS).with_context_setup(hdm_app::theme::install).build_eframe(|_| Alone(window));
    h.run_steps(3);
    let node = h.get_by_label_contains("14 peers (3 sending)");
    let line = node.accesskit_node().label().or_else(|| node.accesskit_node().value()).unwrap_or_default();
    assert!(line.contains('\n'), "broken onto two lines: {line:?}");
    assert!(line.starts_with("1.4 GB / 3.7 GB") && !line.contains('…'), "{line:?}");
}

#[test]
fn a_torrent_has_the_info_files_peers_trackers_and_options_tabs() {
    let h = alone(&fake(), 1, Tab::Info, Theme::Light);
    let mut tabs: Vec<_> = h.get_all_by_role(Role::Tab).map(|n| (n.rect().left(), n.accesskit_node().label().unwrap_or_default())).collect();
    tabs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let labels: Vec<String> = tabs.into_iter().map(|t| t.1).collect();
    assert_eq!(labels, ["Info", "Files", "Peers", "Trackers", "Options"]);
    h.get_by_label("9f3c41d2a07be5c0e81f44a9b3d6c2e7a5f01b88");
}

#[test]
fn a_torrent_opened_on_the_connections_tab_shows_info() {
    let h = alone(&fake(), 1, Tab::Connections, Theme::Light);
    assert_eq!(h.state().0.tab, Tab::Info);
    h.get_by_label("9f3c41d2a07be5c0e81f44a9b3d6c2e7a5f01b88");
    assert!(h.query_by_role_and_label(Role::Tab, &text("desktop.download.connections")).is_none());
}

#[test]
fn unticking_a_file_chooses_the_rest_and_unticking_every_file_is_refused() {
    let fake = fake();
    let mut h = alone(&fake, 1, Tab::Files, Theme::Light);
    h.get_by_role_and_label(Role::CheckBox, "poster.jpg").click();
    h.run_steps(3);
    assert_eq!(fake.calls(), ["choose_torrent_files 1 [0, 1, 3, 5, 6, 7, 8, 9, 10, 11, 13]"]);
    // With the folders closed every line fits. A folder only partly ticked ticks all of it first.
    for folder in ["Charge", "Sprite Fright", "Wing It!"] {
        close_folder(&mut h, folder);
    }
    for tick in ["Sprite Fright", "Sprite Fright", "Charge", "Charge", "Wing It!", "credits.txt"] {
        h.get_by_role_and_label(Role::CheckBox, tick).click();
        h.run_steps(3);
    }
    let calls = fake.calls();
    assert_eq!(calls.len(), 7, "{calls:?}");
    assert_eq!(calls[1], "choose_torrent_files 1 [0, 1, 2, 3, 5, 6, 7, 8, 9, 10, 11, 13]");
    assert_eq!(calls[2], "choose_torrent_files 1 [3, 5, 6, 7, 8, 9, 10, 11, 13]");
    assert_eq!(calls.last().unwrap(), "choose_torrent_files 1 [13]");
    // The last file chosen: unticking it is refused and says why.
    h.get_by_role_and_label(Role::CheckBox, "blender-open-movies.nfo").click();
    h.run_steps(3);
    assert_eq!(fake.calls().len(), 7, "nothing asked of the engine: {:?}", fake.calls());
    h.get_by_label(&text("torrentWindow.noneChosenWhy"));
    assert_eq!(h.get_by_role_and_label(Role::CheckBox, "blender-open-movies.nfo").accesskit_node().toggled(), Some(Toggled::True));
}

#[test]
fn stop_sharing_takes_the_place_of_pause_and_reaches_the_engine() {
    let fake = fake();
    let mut h = alone(&fake, 2, Tab::Info, Theme::Light);
    assert!(h.query_by_role_and_label(Role::Button, &text("desktop.download.pause")).is_none());
    assert!(h.query_by_role_and_label(Role::Button, &text("desktop.download.resume")).is_none());
    h.get_by_role_and_label(Role::Button, &text("torrentWindow.stopSharing")).click();
    h.run_steps(3);
    assert_eq!(fake.calls(), ["stop_sharing 2"]);
    assert!(h.query_by_role_and_label(Role::Button, &text("torrentWindow.stopSharing")).is_none(), "gone once it stopped");
    // A torrent still downloading has Pause.
    let h = alone(&fake, 1, Tab::Info, Theme::Light);
    h.get_by_role_and_label(Role::Button, &text("desktop.download.pause"));
    assert!(h.query_by_role_and_label(Role::Button, &text("torrentWindow.stopSharing")).is_none());
}

// ---- New Download for a torrent, over a real engine kept off the network ----

struct World {
    manager: Manager,
    /// Where the `.torrent` files are written.
    files: PathBuf,
    /// Last, so it goes after the engine has stopped.
    _root: hd_core::scratch::Scratch,
}

fn world(name: &str) -> World {
    let root = hd_core::scratch::Scratch::dir(&format!("hdm-app-torrent-{name}"));
    let downloads = root.join("Downloads");
    hdm_app::list::set_home_for_this_thread(Some(root.clone()));
    std::fs::create_dir_all(&downloads).unwrap();
    let files = root.join("files");
    std::fs::create_dir_all(&files).unwrap();
    let manager = Manager::open(&root.join("data")).unwrap();
    manager.use_trash_folder(&root.join("Trash"));
    manager.torrents_local_only();
    let mut s = manager.settings();
    s.save_to = Some(downloads.display().to_string());
    manager.set_settings(s);
    World { manager, files, _root: root }
}

/// The torrent of `FILES`, bencoded by hand: 4 MiB pieces, a 20-byte hash for each (never checked here).
fn blender_torrent() -> Vec<u8> {
    let s = |t: &str| format!("{}:{t}", t.len());
    let piece = 4u64 << 20;
    let total: u64 = FILES.iter().map(|f| f.1).sum();
    let pieces = total.div_ceil(piece) as usize;
    let files: String = FILES
        .iter()
        .map(|(path, size)| format!("d6:lengthi{size}e4:pathl{}ee", path.split('/').map(s).collect::<String>()))
        .collect();
    let mut out = format!("d8:announce{}4:infod5:filesl{files}e4:name{}12:piece lengthi{piece}e6:pieces{}:", s("udp://tracker.example.org:1337"), s(NAME), pieces * 20).into_bytes();
    out.extend(vec![0u8; pieces * 20]);
    out.extend(b"ee");
    out
}

fn write_torrent(w: &World, name: &str, bytes: &[u8]) -> String {
    let path = w.files.join(name);
    std::fs::write(&path, bytes).unwrap();
    path.display().to_string()
}

/// New Download drawn alone, filling the picture.
struct Form(Open);

impl eframe::App for Form {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let fill = hdm_app::theme::of(ui).content;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16))).show(ui, |ui| {
            let _ = self.0.ui(ui);
        });
    }
}

fn nd<'a>(h: &'a Harness<'_, Form>) -> &'a NewDownload {
    match &h.state().0.kind {
        Kind::NewDownload(nd) => nd,
        _ => unreachable!(),
    }
}

fn nd_mut<'a>(h: &'a mut Harness<'_, Form>) -> &'a mut NewDownload {
    match &mut h.state_mut().0.kind {
        Kind::NewDownload(nd) => nd,
        _ => unreachable!(),
    }
}

fn form(w: &World, link: &str, theme: Theme) -> Harness<'static, Form> {
    let open = Open::new(Kind::NewDownload(NewDownload::new(w.manager.clone(), Some(link.to_string()))));
    let mut h = Harness::builder()
        .with_size(hdm_app::windows::new_download::SIZE)
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_os(common::OS)
        .with_step_dt(0.1)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install)
        .wgpu_setup(common::wgpu_setup())
        .build_eframe(|_| Form(open));
    h.run_steps(2);
    h
}

/// As the app does: a window whose contents run taller is made taller, once.
fn grow(h: &mut Harness<'_, Form>) {
    h.run_steps(3);
    let overflow = h.state().0.overflow();
    if overflow > 0.5 {
        h.set_size(hdm_app::windows::new_download::SIZE + vec2(0.0, overflow.ceil()));
        h.run_steps(3);
    }
}

/// Steps until the torrent's details are in, or it says why not.
fn wait_details(h: &mut Harness<'_, Form>) {
    let start = Instant::now();
    while nd(h).torrent().is_none_or(|t| t.waiting()) {
        assert!(start.elapsed() < Duration::from_secs(20), "waited too long for the torrent's details");
        std::thread::sleep(Duration::from_millis(20));
        h.step();
    }
    h.run_steps(3);
}

/// Pictures New Download in light and dark, in English and Spanish, once `setup` has run; grown once, as the app
/// grows a window whose contents run taller.
fn pictures(name: &str, w: &World, link: &str, setup: impl Fn(&mut Harness<'_, Form>)) -> SnapshotResults {
    let mut results = SnapshotResults::new();
    for (language, words) in [(None, ""), (Some("es"), "_es")] {
        hd_core::language::set_for_this_thread(language);
        for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            let mut h = form(w, link, theme);
            setup(&mut h);
            grow(&mut h);
            let name = format!("torrent/{name}{words}_{}_{suffix}", common::SYSTEM);
            h.snapshot(&name);
            common::check_controls(&h, &name);
            // A hover text lies over what's under it on purpose.
            if !name.contains("_hover") {
                common::assert_no_overlaps(&h, &name);
            }
            results.extend(h.take_snapshot_results());
        }
    }
    hd_core::language::set_for_this_thread(None);
    results
}

#[test]
fn a_torrent_file_shows_its_tree_and_add_puts_it_in_the_list() {
    let w = world("file");
    let link = write_torrent(&w, "blender-open-movies.torrent", &blender_torrent());
    let mut h = form(&w, &link, Theme::Light);
    wait_details(&mut h);
    grow(&mut h);
    let t = nd(&h).torrent().unwrap();
    assert_eq!(t.error, None);
    assert_eq!(t.details.as_ref().unwrap().name, NAME);
    assert_eq!(t.chosen, (0..14).collect::<Vec<_>>());
    h.get_by_label(NAME);
    h.get_by_role_and_label(Role::CheckBox, "sprite-fright-4k.mp4");
    h.get_by_label_contains("14 of 14");
    // Unticking a folder unticks its files.
    h.get_by_role_and_label(Role::CheckBox, "Charge").click();
    h.run_steps(3);
    assert_eq!(nd(&h).torrent().unwrap().chosen, [0, 1, 2, 6, 7, 8, 9, 10, 11, 12, 13]);
    for file in ["Charge", "charge-1080p.mp4", "charge-4k.mp4", "notes.txt"] {
        assert_eq!(h.get_by_role_and_label(Role::CheckBox, file).accesskit_node().toggled(), Some(Toggled::False), "{file}");
    }
    assert_eq!(h.get_by_role_and_label(Role::CheckBox, "poster.jpg").accesskit_node().toggled(), Some(Toggled::True));
    h.get_by_label_contains("11 of 14");
    h.get_by_role_and_label(Role::Button, &text("desktop.add.add")).click();
    h.run_steps(3);
    let rows = w.manager.rows();
    assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), [NAME]);
    assert!(!rows[0].status.is_running(), "Add only queues it: {:?}", rows[0].status);
}

#[test]
fn a_torrent_file_is_pictured_with_two_files_unticked() {
    let w = world("file-pictures");
    let link = write_torrent(&w, "blender-open-movies.torrent", &blender_torrent());
    let _results = pictures("add", &w, &link, |h| {
        // Not grown yet: `pictures` grows the window once the folders are closed, to the tree as pictured.
        wait_details(h);
        // The link as the mockup has it, not the scratch folder's: the details already read stay.
        nd_mut(h).link = LINK.into();
        // Two folders closed, so every line fits.
        for folder in ["Sprite Fright", "Wing It!"] {
            h.get_by_role_and_label(Role::Button, &hdm_app::text::text_with("torrentWindow.closeFolder", &[("name", folder)])).click();
            h.run_steps(2);
        }
        for file in ["charge-4k.mp4", "README.txt"] {
            h.get_by_role_and_label(Role::CheckBox, file).click();
            h.run_steps(2);
        }
    });
}

#[test]
fn new_download_for_a_torrent_is_pictured_with_adds_hover_text() {
    let w = world("add-hover");
    let link = write_torrent(&w, "blender-open-movies.torrent", &blender_torrent());
    let _results = pictures("add_add_hover", &w, &link, |h| {
        wait_details(h);
        nd_mut(h).link = LINK.into();
        // As the form's own picture: two folders closed, two files unticked, then grown to the tree as pictured.
        for folder in ["Sprite Fright", "Wing It!"] {
            h.get_by_role_and_label(Role::Button, &hdm_app::text::text_with("torrentWindow.closeFolder", &[("name", folder)])).click();
            h.run_steps(2);
        }
        for file in ["charge-4k.mp4", "README.txt"] {
            h.get_by_role_and_label(Role::CheckBox, file).click();
            h.run_steps(2);
        }
        grow(h);
        h.get_by_role_and_label(Role::Button, &text("desktop.add.add")).hover();
        h.run_steps(8);
        h.get_by_label(&text("desktop.add.addIt.hover"));
    });
}

#[test]
fn a_damaged_torrent_file_says_so_and_offers_only_cancel() {
    let w = world("damaged");
    let link = write_torrent(&w, "damaged.torrent", b"d4:infod4:name");
    let mut h = form(&w, &link, Theme::Light);
    wait_details(&mut h);
    assert_eq!(nd(&h).torrent().unwrap().error.as_deref(), Some(text("torrent.damaged").as_str()));
    h.get_by_label(&text("torrent.damaged"));
    assert!(h.query_by_role_and_label(Role::Button, &text("desktop.add.add")).is_none());
    assert!(h.query_by_role_and_label(Role::Button, &text("desktop.add.download")).is_none());
    h.get_by_role_and_label(Role::Button, &text("desktop.add.cancel"));
    assert!(w.manager.rows().is_empty());
}

/// A magnet link with no trackers: with no DHT either, no peer can send its details.
const MAGNET: &str = "magnet:?xt=urn:btih:9f3c41d2a07be5c0e81f44a9b3d6c2e7a5f01b88&dn=Blender+Open+Movies";

#[test]
fn a_magnet_link_waiting_for_its_details_is_pictured() {
    let w = world("magnet-waiting");
    // A tracker that takes the connection and never answers keeps it waiting.
    let tracker = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let asked = format!("{MAGNET}&tr=http%3A%2F%2F{}%2Fannounce", tracker.local_addr().unwrap());
    let _results = pictures("magnet_waiting", &w, &asked, |h| {
        h.run_steps(3);
        assert!(nd(h).torrent().is_some_and(|t| t.waiting()), "{:?}", nd(h).torrent().map(|t| &t.error));
        // The link as the mockup has it, not the tracker's port.
        nd_mut(h).link = MAGNET.into();
        h.get_by_label(&text("torrentUi.gettingDetails"));
        h.get_by_label(&text("torrentUi.upToAMinute"));
        assert!(h.get_by_role_and_label(Role::Button, &text("desktop.add.add")).accesskit_node().is_disabled());
        assert!(h.get_by_role_and_label(Role::Button, &text("desktop.add.download")).accesskit_node().is_disabled());
    });
}

#[test]
fn a_magnet_link_no_peer_answers_for_says_so_and_offers_only_cancel() {
    let w = world("magnet-none");
    let _results = pictures("magnet_none", &w, MAGNET, |h| {
        wait_details(h);
        // Worded on the engine's thread, in the app's language: the pictures' language is this thread's alone.
        let t = nd_mut(h).torrent_mut().unwrap();
        assert!(t.details.is_none() && t.error.is_some(), "{:?}", t.error);
        t.error = Some(text("torrent.noDetails"));
        h.run_steps(2);
        h.get_by_label(&text("torrent.noDetails"));
        assert!(h.query_by_role_and_label(Role::Button, &text("desktop.add.add")).is_none());
        assert!(h.query_by_role_and_label(Role::Button, &text("desktop.add.download")).is_none());
        h.get_by_role_and_label(Role::Button, &text("desktop.add.cancel"));
    });
    assert!(w.manager.rows().is_empty());
}
