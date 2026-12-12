//! New Download for a zip online (Part I §22) against the real engine and a local server: its files listed from its
//! end and picked, Add carrying only the ticked files' parts, the whole zip with every file ticked, the filter, and a
//! server that sends the zip only whole. Pictured in light and dark, in English and Spanish: the files to pick, the
//! list being read, and a zip sent only whole.

mod common;

use std::io::{Cursor, Write};
use std::time::{Duration, Instant};

use egui::accesskit::{Role, Toggled};
use egui::{Theme, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotResults};
use hd_core::manager::Manager;
use hd_mock::{MockFile, MockServer, pattern};
use hdm_app::text::text;
use hdm_app::windows::new_download::NewDownload;
use hdm_app::windows::{Action, Kind, Open};

/// The zip the mockups show, smaller: three folders of photos, a page and a note, by path and size.
const FILES: [(&str, usize); 10] = [
    ("photos-2026/january/beach.jpg", 240_000),
    ("photos-2026/january/harbour.jpg", 210_000),
    ("photos-2026/january/snow.jpg", 180_000),
    ("photos-2026/february/carnival.jpg", 230_000),
    ("photos-2026/february/parade.jpg", 200_000),
    ("photos-2026/raw/IMG_0141.dng", 400_000),
    ("photos-2026/raw/IMG_0142.dng", 400_000),
    ("photos-2026/raw/IMG_0143.dng", 400_000),
    ("photos-2026/index.html", 12_000),
    ("photos-2026/notes.txt", 2_000),
];
/// The pictures' fixed port, so their links read the same on every run (below 32768, as tests/add.rs explains).
const PORT: u16 = 28321;

/// The zip of `FILES`, stored, each file its own pattern.
fn photos() -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (i, (name, size)) in FILES.iter().enumerate() {
        w.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
        w.write_all(&pattern(*size, i as u8)).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// A local server with the zip three ways (sent in ranges, slowly, and only whole) and an engine on a scratch folder.
struct World {
    _rt: tokio::runtime::Runtime,
    server: MockServer,
    manager: Manager,
    /// Last, so it goes after the engine has stopped.
    _root: hd_core::scratch::Scratch,
}

/// Another run of these tests may hold the fixed port for a test's length: wait for it, up to two minutes.
fn bind_fixed(rt: &tokio::runtime::Runtime, port: u16) -> MockServer {
    let until = Instant::now() + Duration::from_secs(120);
    loop {
        match rt.block_on(MockServer::bind(&format!("127.0.0.1:{port}"))) {
            Ok(server) => return server,
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && Instant::now() < until => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => panic!("port {port} for the pictures' links stayed taken for two minutes: {e}"),
        }
    }
}

fn world(name: &str, fixed: bool) -> World {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = if fixed { bind_fixed(&rt, PORT) } else { rt.block_on(MockServer::start()).unwrap() };
    let zip = photos();
    server.put("/files/photos-2026.zip", MockFile::new(zip.clone()));
    // So slow that its list is still being read when it's pictured.
    let mut slow = MockFile::new(zip.clone());
    slow.rate = Some(1_000);
    server.put("/slow/photos-2026.zip", slow);
    let mut whole = MockFile::new(zip);
    whole.ranges = false;
    server.put("/whole/photos-2026.zip", whole);
    let root = hd_core::scratch::Scratch::dir(&format!("hdm-app-zip-{name}"));
    let downloads = root.join("Downloads");
    hdm_app::list::set_home_for_this_thread(Some(root.clone()));
    std::fs::create_dir_all(&downloads).unwrap();
    let manager = Manager::open(&root.join("data")).unwrap();
    manager.use_trash_folder(&root.join("Trash"));
    let mut s = manager.settings();
    s.save_to = Some(downloads.display().to_string());
    manager.set_settings(s);
    World { _rt: rt, server, manager, _root: root }
}

/// New Download drawn alone, filling the picture, keeping the last thing it asked of the main window.
struct Form(Open, Option<Action>);

impl eframe::App for Form {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let fill = hdm_app::theme::of(ui).content;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16))).show(ui, |ui| {
            if let Some(a) = self.0.ui(ui) {
                self.1 = Some(a);
            }
        });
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
        .build_eframe(|_| Form(open, None));
    h.run_steps(2);
    h
}

/// As the app does: a window whose contents run taller is made taller.
fn grow(h: &mut Harness<'_, Form>) {
    h.run_steps(3);
    let overflow = h.state().0.overflow();
    if overflow > 0.5 {
        // From the size it has: it may have been made taller already.
        let now = h.ctx.content_rect().size();
        h.set_size(now + vec2(0.0, overflow.ceil()));
        h.run_steps(3);
    }
}

/// Steps in real time until `done` holds for New Download.
fn wait(h: &mut Harness<'_, Form>, what: &str, done: impl Fn(&mut NewDownload) -> bool) {
    let start = Instant::now();
    while !done(nd_mut(h)) {
        assert!(start.elapsed() < Duration::from_secs(20), "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(20));
        h.step();
    }
    h.run_steps(3);
}

/// Waits for the zip's list, then closes two folders so every line of the tree fits (it scrolls past nine).
fn wait_list(h: &mut Harness<'_, Form>) {
    wait(h, "the zip's list of files", |nd| nd.zip_files().is_some_and(|z| z.listing.is_some()));
    for folder in ["january", "raw"] {
        h.get_by_role_and_label(Role::Button, &hdm_app::text::text_with("torrentWindow.closeFolder", &[("name", folder)])).click();
        h.run_steps(2);
    }
    grow(h);
}

fn tick(h: &mut Harness<'_, Form>, name: &str) {
    h.get_by_role_and_label(Role::CheckBox, name).click();
    h.run_steps(2);
}

fn added(h: &mut Harness<'_, Form>) -> Vec<hd_core::addflow::PendingLink> {
    match h.state_mut().1.take() {
        Some(Action::Add { links, .. }) => links,
        other => panic!("Add asked for {other:?}"),
    }
}

#[test]
fn a_zip_lists_its_files_and_add_carries_only_the_ticked_ones() {
    let w = world("pick", false);
    let link = w.server.url("/files/photos-2026.zip");
    let mut h = form(&w, &link, Theme::Light);
    wait_list(&mut h);
    grow(&mut h);
    assert_eq!(nd_mut(&mut h).zip_files().unwrap().chosen.len(), 10, "every file ticked at first");
    h.get_by_label_contains("photos-2026.zip");
    h.get_by_label_contains("10 of 10 files");
    h.get_by_label(&text("desktop.zip.ownFolder"));
    // Unticking a folder unticks its files.
    tick(&mut h, "raw");
    assert_eq!(h.get_by_role_and_label(Role::CheckBox, "raw").accesskit_node().toggled(), Some(Toggled::False));
    assert_eq!(nd_mut(&mut h).zip_files().unwrap().chosen, [0, 1, 2, 3, 4, 8, 9]);
    tick(&mut h, "notes.txt");
    assert_eq!(nd_mut(&mut h).zip_files().unwrap().chosen, [0, 1, 2, 3, 4, 8]);
    h.get_by_label_contains("6 of 10 files");
    h.get_by_role_and_label(Role::Button, &text("desktop.add.add")).click();
    h.run_steps(2);
    let links = added(&mut h);
    let pick = links[0].zip.as_ref().expect("Add carries the files picked");
    assert_eq!(pick.files, 6);
    let zip_len = photos().len() as u64;
    assert_eq!(pick.size, zip_len);
    let fetched: u64 = pick.ranges.iter().map(|(a, b)| b - a).sum();
    assert!(fetched < zip_len * 3 / 4, "only the picked files' parts: {fetched} of {zip_len}");
}

#[test]
fn with_every_file_ticked_add_takes_the_whole_zip() {
    let w = world("whole-pick", false);
    let link = w.server.url("/files/photos-2026.zip");
    let mut h = form(&w, &link, Theme::Light);
    wait_list(&mut h);
    // Unticked and ticked again: every file, so the zip itself is saved.
    tick(&mut h, "notes.txt");
    tick(&mut h, "notes.txt");
    h.get_by_role_and_label(Role::Button, &text("desktop.add.add")).click();
    h.run_steps(2);
    let links = added(&mut h);
    assert!(links[0].zip.is_none(), "the whole zip");
    assert_eq!(links[0].url, link);
}

#[test]
fn unticking_every_file_dims_add_and_download_and_says_why() {
    let w = world("none", false);
    let mut h = form(&w, &w.server.url("/files/photos-2026.zip"), Theme::Light);
    wait_list(&mut h);
    tick(&mut h, "photos-2026");
    assert!(nd_mut(&mut h).zip_files().unwrap().chosen.is_empty());
    h.get_by_label(&text("torrentWindow.noneChosenWhy"));
    h.get_by_role_and_label(Role::Button, &text("desktop.add.download")).click();
    h.run_steps(2);
    assert!(h.state().1.is_none(), "a dimmed Download adds nothing");
}

#[test]
fn the_filter_shows_only_matching_files_and_keeps_the_ticks() {
    let w = world("filter", false);
    let mut h = form(&w, &w.server.url("/files/photos-2026.zip"), Theme::Light);
    wait_list(&mut h);
    tick(&mut h, "parade.jpg");
    h.get_by_role_and_label(Role::TextInput, &text("desktop.zip.filter")).click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, &text("desktop.zip.filter")).type_text("CARNI");
    h.run_steps(3);
    h.get_by_role_and_label(Role::CheckBox, "carnival.jpg");
    assert!(h.query_by_role_and_label(Role::CheckBox, "parade.jpg").is_none(), "a file the filter leaves out is hidden");
    assert_eq!(nd_mut(&mut h).zip_files().unwrap().chosen.len(), 9, "the filter keeps the ticks as they are");
    h.get_by_label_contains("9 of 10 files");
}

#[test]
fn a_zip_its_server_sends_only_whole_is_downloaded_whole_on_one_connection() {
    let w = world("whole", false);
    let link = w.server.url("/whole/photos-2026.zip");
    let mut h = form(&w, &link, Theme::Light);
    wait(&mut h, "the server's answer", |nd| nd.whole_zip());
    assert!(nd_mut(&mut h).zip_files().is_none());
    h.get_by_label(&text("desktop.zip.wholeOnly"));
    // Its note runs the form taller than New Download opens: the window grows, as in the app.
    grow(&mut h);
    h.get_by_role_and_label(Role::Button, &text("desktop.add.add")).click();
    h.run_steps(2);
    let links = added(&mut h);
    assert!(links[0].zip.is_none(), "the whole zip");
}

/// Pictures New Download in light and dark, in English and Spanish, once `setup` has run.
fn pictures(results: &mut SnapshotResults, name: &str, w: &World, link: &str, setup: impl Fn(&mut Harness<'_, Form>)) {
    for (language, words) in [(None, ""), (Some("es"), "_es")] {
        hd_core::language::set_for_this_thread(language);
        for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            let mut h = form(w, link, theme);
            setup(&mut h);
            grow(&mut h);
            let name = format!("zip/{name}{words}_{}_{suffix}", common::SYSTEM);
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

#[test]
fn new_download_for_a_zip_is_pictured_picking_reading_and_whole() {
    let w = world("pictures", true);
    let mut results = SnapshotResults::new();
    // The files to pick: january and raw closed, raw unticked, the note unticked.
    pictures(&mut results, "pick", &w, &w.server.url("/files/photos-2026.zip"), |h| {
        wait_list(h);
        tick(h, "raw");
        tick(h, "notes.txt");
    });
    pictures(&mut results, "reading", &w, &w.server.url("/slow/photos-2026.zip"), |h| {
        wait(h, "the list to be asked for", |nd| nd.zip_files().is_some_and(|z| z.reading()));
    });
    pictures(&mut results, "whole", &w, &w.server.url("/whole/photos-2026.zip"), |h| {
        wait(h, "the server's answer", |nd| nd.whole_zip());
    });
}

/// Hovers `node` and waits for its hover text, `words`.
fn hover_shows(h: &mut Harness<'_, Form>, role: Role, label: &str, words: &str) {
    h.get_by_role_and_label(role, label).hover();
    h.run_steps(8);
    h.get_by_label_contains(words);
}

/// A hover text up to the key it names, "({return})", which the app fills in.
fn before_key(words: &str) -> String {
    words.split(" (").next().unwrap().to_string()
}

/// As the files-to-pick picture: january and raw closed, raw and the note unticked.
fn as_pick(h: &mut Harness<'_, Form>) {
    wait_list(h);
    tick(h, "raw");
    tick(h, "notes.txt");
}

#[test]
fn new_download_for_a_zip_is_pictured_with_no_file_ticked() {
    let w = world("pictures-none", true);
    let mut results = SnapshotResults::new();
    pictures(&mut results, "none", &w, &w.server.url("/files/photos-2026.zip"), |h| {
        wait_list(h);
        tick(h, "photos-2026");
        h.get_by_label(&text("torrentWindow.noneChosenWhy"));
    });
}

#[test]
fn new_download_for_a_zip_is_pictured_with_its_hover_texts() {
    let w = world("pictures-hover", true);
    let mut results = SnapshotResults::new();
    let link = w.server.url("/files/photos-2026.zip");
    let slow = w.server.url("/slow/photos-2026.zip");
    pictures(&mut results, "pick_download_hover", &w, &link, |h| {
        as_pick(h);
        hover_shows(h, Role::Button, &text("desktop.add.download"), &before_key(&text("desktop.zip.download.hover")));
    });
    pictures(&mut results, "pick_filter_hover", &w, &link, |h| {
        as_pick(h);
        let words = text("desktop.zip.filter.hover");
        hover_shows(h, Role::TextInput, &text("desktop.zip.filter"), words.split(':').next_back().unwrap().trim());
    });
    pictures(&mut results, "pick_folder_hover", &w, &link, |h| {
        as_pick(h);
        // The folder's name, then how many files it holds and their size, as the mockup's hover text.
        let words = hdm_app::text::text_with("torrentWindow.folder.hover", &[("name", "february")]);
        hover_shows(h, Role::CheckBox, "february", &format!("{words} ("));
        let start = format!("{words} (");
        let node = h.get_by_label_contains(&start);
        let access = node.accesskit_node();
        let hover = access.label().or_else(|| access.value()).unwrap_or_default().to_string();
        assert!(hover[start.len()..].contains(", "), "the folder's hover text gives its file count and size: {hover:?}");
    });
    pictures(&mut results, "none_download_hover", &w, &link, |h| {
        wait_list(h);
        tick(h, "photos-2026");
        hover_shows(h, Role::Button, &text("desktop.add.download"), &before_key(&text("desktop.zip.download.hover")));
    });
    pictures(&mut results, "reading_download_hover", &w, &slow, |h| {
        wait(h, "the list to be asked for", |nd| nd.zip_files().is_some_and(|z| z.reading()));
        hover_shows(h, Role::Button, &text("desktop.add.download"), &before_key(&text("desktop.zip.downloadWhole.hover")));
    });
    pictures(&mut results, "reading_add_hover", &w, &slow, |h| {
        wait(h, "the list to be asked for", |nd| nd.zip_files().is_some_and(|z| z.reading()));
        hover_shows(h, Role::Button, &text("desktop.add.add"), &text("desktop.zip.addWhole.hover"));
    });
    pictures(&mut results, "whole_connections_hover", &w, &w.server.url("/whole/photos-2026.zip"), |h| {
        wait(h, "the server's answer", |nd| nd.whole_zip());
        h.get_by_role(Role::ComboBox).hover();
        h.run_steps(8);
        h.get_by_label(&text("desktop.zip.oneConnection.hover"));
    });
}

/// How far Cancel · Add · Download sit below the lowest thing above them, in points.
fn room_above_buttons(h: &Harness<'_, Form>) -> f64 {
    let scale = f64::from(h.ctx.pixels_per_point());
    let cancel = h.get_by_role_and_label(Role::Button, &text("desktop.add.cancel")).accesskit_node().bounding_box().unwrap().y0;
    let mut lowest = 0.0_f64;
    let mut waiting: Vec<_> = h.root().children().collect();
    while let Some(node) = waiting.pop() {
        waiting.extend(node.children());
        if let Some(r) = node.accesskit_node().bounding_box()
            && r.y1 <= cancel + 0.5
            && r.height() > 0.0
        {
            lowest = lowest.max(r.y1);
        }
    }
    (cancel - lowest) / scale
}

/// One gap above the buttons whatever the form shows: files to pick, none ticked (with its red line), a zip sent only
/// whole, or the usual form (bugs.md, 2026-12-11: 44, 30 and 24 pt).
#[test]
fn the_buttons_keep_one_gap_in_every_state() {
    let w = world("gaps", false);
    let mut gaps = Vec::new();
    let mut h = form(&w, &w.server.url("/files/photos-2026.zip"), Theme::Light);
    as_pick(&mut h);
    grow(&mut h);
    gaps.push(("pick", room_above_buttons(&h)));
    let mut h = form(&w, &w.server.url("/files/photos-2026.zip"), Theme::Light);
    wait_list(&mut h);
    tick(&mut h, "photos-2026");
    h.get_by_label(&text("torrentWindow.noneChosenWhy"));
    grow(&mut h);
    gaps.push(("none", room_above_buttons(&h)));
    let mut h = form(&w, &w.server.url("/whole/photos-2026.zip"), Theme::Light);
    wait(&mut h, "the server's answer", |nd| nd.whole_zip());
    grow(&mut h);
    gaps.push(("whole", room_above_buttons(&h)));
    // The usual form, in a window with room to spare.
    let mut h = form(&w, &w.server.url("/files/notes.txt"), Theme::Light);
    grow(&mut h);
    gaps.push(("plain", room_above_buttons(&h)));
    let (least, most) = gaps.iter().fold((f64::MAX, 0.0_f64), |(a, b), (_, g)| (a.min(*g), b.max(*g)));
    assert!(most - least <= 4.0, "one gap above the buttons: {gaps:?}");
}
