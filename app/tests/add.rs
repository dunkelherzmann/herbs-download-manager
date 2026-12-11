//! The three ways to add (§5.1, §5.3, §5.5) against the real engine and a local server: New Download, Add Links and
//! Batch Download, opened from the main window and drawn inside it, as the harness can't open windows. Pictures of
//! each window alone, light and dark (compared on the Mac only).

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Theme, vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotResults};
use hd_core::manager::Manager;
use hd_mock::{MockFile, MockServer, pattern};
use hdm_app::main_window::{Dialog, MainWindow};
use hdm_app::system::System;
use hdm_app::text::text;
use hdm_app::windows::{Kind, Open};

/// A local server with a few files, an engine on a scratch folder, and where its downloads go.
struct World {
    _rt: tokio::runtime::Runtime,
    server: MockServer,
    manager: Manager,
    downloads: PathBuf,
    /// Last, so it goes after the engine has stopped: gone when the test ends, passed or failed.
    _root: hd_core::scratch::Scratch,
}

/// A fixed port another run of these tests may hold for a test's length (another worktree's check): wait for it,
/// up to two minutes, rather than fail on "Address already in use".
fn bind_fixed(rt: &tokio::runtime::Runtime, port: u16) -> MockServer {
    let until = Instant::now() + Duration::from_secs(120);
    loop {
        match rt.block_on(MockServer::bind(&format!("127.0.0.1:{port}"))) {
            Ok(server) => return server,
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(e) => panic!("port {port} for the pictures' links stayed taken for two minutes (another run of these tests?): {e}"),
        }
    }
}

fn world(name: &str) -> World {
    let rt = tokio::runtime::Runtime::new().unwrap();
    // The tests that take pictures use a fixed port, so the links in them read the same on every run. Ports below
    // 32768 are outside the range every system hands out on its own (Linux 32768–60999, Mac and Windows 49152 up).
    let port = match name {
        "new" => Some(28311),
        "links" => Some(28312),
        "drop" => Some(28313),
        _ => None,
    };
    let server = match port {
        Some(p) => bind_fixed(&rt, p),
        None => rt.block_on(MockServer::start()).unwrap(),
    };
    server.put("/files/report.pdf", MockFile::new(pattern(1_000_000, 1)));
    server.put("/mirror/report.pdf", MockFile::new(pattern(1_000_000, 1)));
    server.put("/files/notes.txt", MockFile::new(pattern(20_000, 2)));
    let root = hd_core::scratch::Scratch::dir(&format!("hdm-app-add-{name}"));
    let downloads = root.join("Downloads");
    // Paths under the scratch folder read as the user's own: "~/Downloads".
    hdm_app::list::set_home_for_this_thread(Some(root.clone()));
    std::fs::create_dir_all(&downloads).unwrap();
    let manager = Manager::open(&root.join("data")).unwrap();
    manager.use_trash_folder(&root.join("Trash"));
    let mut s = manager.settings();
    s.save_to = Some(downloads.display().to_string());
    // Finished files stay where they were saved: these tests are about adding, not Categories (S31).
    s.categories.move_finished = false;
    manager.set_settings(s);
    World { _rt: rt, server, manager, downloads, _root: root }
}

struct App(MainWindow);

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.draw(ui);
    }
}

fn main_window(w: &World) -> Harness<'static, App> {
    main_window_as(w, System::CURRENT)
}

/// The main window as it is on `system`, whatever system the tests run on.
fn main_window_as(w: &World, system: System) -> Harness<'static, App> {
    harness(MainWindow::new(Box::new(w.manager.clone()), system).with_manager(w.manager.clone()).with_clipboard(|| None))
}

fn main_window_with(w: &World, builder: egui_kittest::HarnessBuilder<App>) -> Harness<'static, App> {
    harness_with(MainWindow::new(Box::new(w.manager.clone()), System::CURRENT).with_manager(w.manager.clone()).with_clipboard(|| None), builder)
}

fn harness(window: MainWindow) -> Harness<'static, App> {
    harness_with(window, Harness::builder())
}

fn harness_with(window: MainWindow, builder: egui_kittest::HarnessBuilder<App>) -> Harness<'static, App> {
    let builder = builder
        .with_size(vec2(hdm_app::FIRST_SIZE[0], hdm_app::FIRST_SIZE[1]));
    let builder = builder.wgpu_setup(common::wgpu_setup());
    let mut h = builder
        .with_os(common::OS)
        .with_step_dt(0.1)
        .with_context_setup(|ctx| {
            hdm_app::theme::install(ctx);
            // The harness can't open windows: they're drawn inside the main one.
            ctx.set_embed_viewports(true);
        })
        .build_eframe(|_| App(window));
    h.run_steps(2);
    h
}

/// Steps until `done` holds, in real time (the engine and the server run on their own threads).
fn wait(h: &mut Harness<'_, App>, what: &str, done: impl Fn(&MainWindow) -> bool) {
    let start = Instant::now();
    h.run_steps(2);
    while !done(&h.state().0) {
        assert!(start.elapsed() < Duration::from_secs(20), "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(50));
        h.step();
    }
}

fn window_mut<'a>(h: &'a mut Harness<'_, App>) -> &'a mut Kind {
    &mut h.state_mut().0.windows.last_mut().expect("a window is open").kind
}

fn rows_named(m: &Manager) -> Vec<String> {
    m.rows().iter().map(|r| r.name.clone()).collect()
}

/// One window drawn alone, filling the picture.
struct Alone(Open);

impl eframe::App for Alone {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let fill = hdm_app::theme::of(ui).content;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16))).show(ui, |ui| {
            let _ = self.0.ui(ui);
        });
    }
}

/// Also pictures the window with the hover text of the button named by `hover` (a language key) shown, as NAME_hover;
/// then both again in Spanish, as NAME_es and NAME_es_hover, where the longer words must fit and overlap nothing.
fn picture_alone(name: &str, size: egui::Vec2, make: impl Fn() -> Open, settle: impl Fn(&Open) -> bool, hover: &str) -> SnapshotResults {
    let mut results = SnapshotResults::new();
    for (language, suffix) in [(None, ""), (Some("es"), "_es")] {
        hd_core::language::set_for_this_thread(language);
        results.extend(pictures_in(&format!("{name}{suffix}"), size, &make, &settle, hover));
    }
    hd_core::language::set_for_this_thread(None);
    results
}

fn pictures_in(name: &str, size: egui::Vec2, make: &impl Fn() -> Open, settle: &impl Fn(&Open) -> bool, hover: &str) -> SnapshotResults {
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut h = Harness::builder()
            .with_size(size)
            .with_pixels_per_point(2.0)
            .with_theme(theme)
            .with_os(common::OS)
            .with_step_dt(0.1)
            .with_render_cursor(false)
            .with_context_setup(hdm_app::theme::install);
        h = h.wgpu_setup(common::wgpu_setup());
        let mut h = h.build_eframe(|_| Alone(make()));
        let start = Instant::now();
        while !settle(&h.state().0) && start.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(50));
            h.step();
        }
        h.run_steps(3);
        // As the app does: a system whose text runs taller gets a taller window, once.
        let overflow = h.state().0.overflow();
        if overflow > 0.5 {
            h.set_size(size + egui::vec2(0.0, overflow.ceil()));
            h.run_steps(3);
        }
        {
            h.snapshot(&format!("add/{name}_{}_{suffix}", common::SYSTEM));
            common::check_controls(&h, &format!("add/{name}_{}_{suffix}", common::SYSTEM));
            common::assert_no_overlaps(&h, name);
            results.extend(h.take_snapshot_results());
            h.get_by_role_and_label(egui::accesskit::Role::Button, &text(hover)).hover();
            h.run_steps(8);
            h.snapshot(&format!("add/{name}_hover_{}_{suffix}", common::SYSTEM));
            common::check_controls(&h, &format!("add/{name}_hover_{}_{suffix}", common::SYSTEM));
            results.extend(h.take_snapshot_results());
        }
    }
    results
}

#[test]
fn new_download_asks_the_server_and_download_adds_and_starts_it() {
    let w = world("new");
    let link = w.server.url("/files/report.pdf");
    let _pictures = picture_alone("new_download", hdm_app::windows::new_download::SIZE, || {
        let mut nd = hdm_app::windows::new_download::NewDownload::new(w.manager.clone(), Some(link.clone()));
        nd.mirrors = w.server.url("/mirror/report.pdf");
        Open::new(Kind::NewDownload(nd))
    }, |o| matches!(&o.kind, Kind::NewDownload(nd) if nd.size_text.ends_with(text("desktop.add.allDownloadedAlready").trim_start_matches("{text}"))),
        "desktop.add.download");

    let mut h = main_window(&w);
    h.get_by_label(hdm_app::text::main_window::NEW_DOWNLOAD()).click();
    h.run_steps(2);
    assert_eq!(h.state().0.window_titles(), vec![text("desktop.add.newDownload")]);
    // The Link field has the keys when it opens.
    h.event(egui::Event::Text(link.clone()));
    wait(&mut h, "the server's answer", |m| matches!(&m.windows[0].kind, Kind::NewDownload(nd) if nd.name == "report.pdf"));
    h.get_by_label(&text("desktop.add.download")).click();
    wait(&mut h, "the add", |m| m.windows.is_empty() && !m.adding());
    assert_eq!(rows_named(&w.manager), vec!["report.pdf"]);
    assert!(w.manager.wait_idle(Duration::from_secs(20)));
    assert_eq!(std::fs::metadata(w.downloads.join("report.pdf")).unwrap().len(), 1_000_000);
}

#[test]
fn download_pressed_while_the_link_is_checked_waits_for_the_answer() {
    // A web page whose server answers slowly: Download pressed before the answer used to download the page itself
    // (two TikTok pages saved as files with no extension, bugs.md 2026-12-06); it waits, then lists the page's files.
    let w = world("slow-page");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let link = format!("http://{}/video/1", listener.local_addr().unwrap());
    // The server holds its answer until the test has checked the waiting window, not for a fixed time: a test thread
    // starved under load once took longer than a fixed 1.5 s to reach the check and saw Add Links already open.
    let answer = std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    let gate = answer.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let gate = gate.clone();
            std::thread::spawn(move || {
                use std::io::{Read, Write};
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let (released, cond) = &*gate;
                drop(cond.wait_while(released.lock().unwrap(), |released| !*released).unwrap());
                let body = "<html><body>no files</body></html>";
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    let mut h = main_window(&w);
    h.state_mut().0.windows.push(Open::new(Kind::NewDownload(hdm_app::windows::new_download::NewDownload::new(w.manager.clone(), Some(link.clone())))));
    h.run_steps(2);
    h.get_by_label(&text("desktop.add.download")).click();
    h.run_steps(2);
    assert!(w.manager.rows().is_empty(), "nothing is added before the server answers");
    assert_eq!(h.state().0.window_titles(), vec![text("desktop.add.newDownload")], "the window waits for the answer");
    *answer.0.lock().unwrap() = true;
    answer.1.notify_all();
    wait(&mut h, "the answer, then Add Links for the page", |m| m.window_titles().iter().any(|t| t.starts_with("Add ")));
    assert!(w.manager.rows().is_empty(), "the page itself is never downloaded");
}

/// Presses Ctrl+Q (⌘Q on the Mac) with New Download open and returns every window command sent meanwhile.
fn quit_keys_over_new_download(h: &mut Harness<'static, App>, w: &World) -> Vec<egui::ViewportCommand> {
    h.state_mut().0.windows.push(Open::new(Kind::NewDownload(hdm_app::windows::new_download::NewDownload::new(w.manager.clone(), None))));
    h.run_steps(2);
    // The press and the release one frame each, read after each: the output keeps only the last frame's commands.
    let modifiers = common::as_pressed(egui::Modifiers::COMMAND);
    let mut sent = Vec::new();
    for pressed in [true, false] {
        h.event(egui::Event::Key { key: egui::Key::Q, physical_key: None, pressed, repeat: false, modifiers });
        h.step();
        sent.extend(h.output().viewport_output.values().flat_map(|v| v.commands.clone()));
    }
    h.run_steps(2);
    sent
}

#[test]
fn ctrl_q_in_new_download_does_nothing_on_windows_where_exit_has_no_key() {
    let w = world("ctrlq-windows");
    let mut h = main_window_as(&w, System::Windows);
    let sent = quit_keys_over_new_download(&mut h, &w);
    assert!(!sent.contains(&egui::ViewportCommand::Close), "no window closes or hides: {sent:?}");
    assert!(!h.state().0.quitting());
    assert_eq!(h.state().0.window_titles(), vec![text("desktop.add.newDownload")], "New Download stays open");
}

#[test]
fn ctrl_q_in_new_download_quits_on_linux_and_the_mac() {
    for system in [System::Linux, System::Mac] {
        let w = world(&format!("ctrlq-{system:?}"));
        let mut h = main_window_as(&w, system);
        quit_keys_over_new_download(&mut h, &w);
        assert!(h.state().0.quitting(), "{system:?}: Quit quits from any window");
    }
}

#[test]
fn new_download_cancel_adds_nothing_and_enter_without_a_link_says_so() {
    let w = world("cancel");
    let mut h = main_window(&w);
    h.state_mut().0.windows.push(Open::new(Kind::NewDownload(hdm_app::windows::new_download::NewDownload::new(w.manager.clone(), None))));
    h.run_steps(2);
    h.get_by_label(&text("desktop.add.download")).click();
    h.run_steps(2);
    let Kind::NewDownload(nd) = window_mut(&mut h) else { panic!() };
    assert_eq!(nd.size_text, text("desktop.add.enterALink"), "nothing silently does nothing");
    h.get_by_label(&text("desktop.add.cancel")).click();
    h.run_steps(2);
    assert!(h.state().0.windows.is_empty());
    assert!(w.manager.rows().is_empty());
}

#[test]
fn add_links_checks_each_link_unticks_the_offline_one_and_adds_the_rest() {
    let w = world("links");
    let links = vec![w.server.url("/files/report.pdf"), w.server.url("/files/notes.txt"), w.server.url("/files/gone.zip")];
    let all_known = |o: &Open| matches!(&o.kind, Kind::AddLinks(a) if a.items.iter().all(|i| i.known != hdm_app::windows::add_links::Known::Checking));
    let _pictures = picture_alone("add_links", hdm_app::windows::add_links::SIZE, || {
        let mut a = hdm_app::windows::add_links::AddLinks::new(w.manager.clone(), links.clone());
        // Sorted by name, so the picture shows the title's mark.
        a.sort_by(hd_core::links::LinkColumn::Name);
        Open::new(Kind::AddLinks(a))
    }, all_known, "desktop.add.checkAll");

    let mut h = main_window(&w);
    h.state_mut().0.add_links(links.clone());
    wait(&mut h, "every link checked", |m| all_known(&m.windows[0]));
    assert_eq!(h.state().0.window_titles(), vec!["Add 3 Links"]);
    let Kind::AddLinks(a) = window_mut(&mut h) else { panic!() };
    let gone = a.items.iter().find(|i| i.url.ends_with("gone.zip")).unwrap();
    assert!(!gone.ticked, "an offline link is unticked");
    assert!(gone.size_text.contains("404"), "{}", gone.size_text);
    assert_eq!(a.summary(), "2 of 3 links checked; 1 offline");
    assert!(!a.can_be_mirrors(), "different files aren't mirrors");
    // The same links again: nothing new, a beep instead.
    h.state_mut().0.add_links(links.clone());
    h.run_steps(1);
    h.get_by_label(&text("desktop.add.add")).click();
    wait(&mut h, "the add", |m| m.windows.is_empty() && !m.adding());
    let mut names = rows_named(&w.manager);
    names.sort();
    assert_eq!(names, vec!["notes.txt", "report.pdf"]);
}

#[test]
fn links_dragged_over_add_links_say_drop_links_to_add_them() {
    let w = world("drop");
    let links = vec![w.server.url("/files/report.pdf"), w.server.url("/files/notes.txt")];
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut h = main_window_with(&w, Harness::builder().with_theme(theme).with_pixels_per_point(2.0).with_render_cursor(false));
        h.state_mut().0.add_links(links.clone());
        wait(&mut h, "every link checked", |m| matches!(&m.windows[0].kind, Kind::AddLinks(a) if a.items.iter().all(|i| i.known != hdm_app::windows::add_links::Known::Checking)));
        // A browser's links over the window: each system's drop target says so (`drops::set_hovering`); egui's own
        // hovered files stand in for it here.
        h.input_mut().hovered_files.push(egui::HoveredFile { path: None, mime: "text/uri-list".into() });
        h.run_steps(3);
        let name = format!("add/add_links_drop_{}_{suffix}", common::SYSTEM);
        h.snapshot(&name);
        results.extend(h.take_snapshot_results());
    }
}

#[test]
fn add_links_columns_are_as_wide_whether_its_links_answered_before_it_first_showed_or_after() {
    // The list's first frame is egui's sizing pass, where each column shrinks to what it shows. A server that answers
    // before that frame left no "Checking…" in the Size column, so it came out narrower than when the answers came
    // later (a fast or a slow machine: the drop picture failed at random on GitHub's macOS runner).
    let w = world("columns");
    let links = vec![w.server.url("/files/report.pdf"), w.server.url("/files/notes.txt")];
    let link_x = |answered_first: bool| {
        let mut h = main_window(&w);
        h.state_mut().0.add_links(links.clone());
        if answered_first {
            let Kind::AddLinks(a) = window_mut(&mut h) else { panic!() };
            for item in &mut a.items {
                let size = if item.url.ends_with("report.pdf") { 1_000_000 } else { 20_000 };
                item.size = Some(size);
                item.size_text = hd_core::format::bytes(size);
                item.known = hdm_app::windows::add_links::Known::File;
            }
        }
        wait(&mut h, "every link checked", |m| matches!(&m.windows[0].kind, Kind::AddLinks(a) if a.items.iter().all(|i| i.known == hdm_app::windows::add_links::Known::File)));
        h.run_steps(2);
        h.get_by_label(&links[1]).rect().left()
    };
    assert_eq!(link_x(true), link_x(false), "the Link column starts at the same place");
}

/// The words of every text drawn in `shapes`.
fn words(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

#[test]
fn add_links_in_a_window_of_its_own_says_drop_links_to_add_them_while_links_are_dragged_over_it() {
    // Add Links is its own system window on the Mac and Windows, not drawn inside the main one as the other tests have
    // it: an immediate viewport the system draws through its own pass, as eframe does, with its own input.
    let w = world("drop-window");
    let mut h = main_window(&w);
    h.state_mut().0.add_links(vec![w.server.url("/files/report.pdf")]);
    h.run_steps(2);
    // What each pass of a window of its own drew (show_viewport_immediate calls it with ViewportClass::Immediate).
    let drawn: std::sync::Arc<std::sync::Mutex<Vec<Vec<String>>>> = Default::default();
    for dragged in [false, true] {
        let seen = drawn.clone();
        egui::Context::set_immediate_viewport_renderer(move |ctx, viewport| {
            let mut ui_cb = viewport.viewport_ui_cb;
            let input = egui::RawInput {
                viewport_id: viewport.ids.this,
                viewports: std::iter::once((viewport.ids.this, egui::ViewportInfo { focused: Some(true), ..Default::default() })).collect(),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(700.0, 420.0))),
                hovered_files: if dragged { vec![egui::HoveredFile { path: None, mime: "text/uri-list".into() }] } else { Vec::new() },
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| ui_cb(ui));
            // Nothing is painted: only what was drawn is read.
            out.textures_delta.clear();
            seen.lock().unwrap().push(words(&out.shapes));
        });
        h.ctx.set_embed_viewports(false);
        drawn.lock().unwrap().clear();
        h.run_steps(2);
        let drawn = drawn.lock().unwrap();
        let words = drawn.last().expect("Add Links drew itself as a window of its own");
        assert!(words.iter().any(|w| *w == text("desktop.add.checkAll")), "Add Links drew its own content: {words:?}");
        assert_eq!(words.iter().any(|w| *w == text("desktop.add.dropLinks")), dragged, "the drop overlay only while links are dragged over it: {words:?}");
    }
}

#[test]
fn two_links_to_one_file_can_be_added_as_one_download_with_a_mirror() {
    let w = world("mirrors");
    let mut h = main_window(&w);
    h.state_mut().0.add_links(vec![w.server.url("/files/report.pdf"), w.server.url("/mirror/report.pdf")]);
    wait(&mut h, "both checked", |m| matches!(&m.windows[0].kind, Kind::AddLinks(a) if a.can_be_mirrors() && a.items.iter().all(|i| i.size.is_some())));
    h.get_by_label(&text("desktop.add.asMirrors")).click();
    h.run_steps(1);
    let Kind::AddLinks(a) = window_mut(&mut h) else { panic!() };
    assert_eq!(a.summary(), "1 download from 2 sources");
    h.get_by_label(&text("desktop.add.add")).click();
    wait(&mut h, "the add", |m| m.windows.is_empty() && !m.adding());
    let rows = w.manager.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].sources_known, 2);
}

#[test]
fn batch_previews_its_links_and_continue_lists_them_in_add_links() {
    let w = world("batch");
    let _pictures = picture_alone("batch", hdm_app::windows::batch::SIZE, || {
        let mut b = hdm_app::windows::batch::Batch::new();
        b.pattern = "https://example.com/img^(###1-100).jpg".into();
        Open::new(Kind::Batch(b))
    }, |_| true, "desktop.add.continue");
    let mut b = hdm_app::windows::batch::Batch::new();
    b.pattern = "https://example.com/img^(###1-100).jpg".into();
    assert_eq!(b.preview().unwrap(), ["https://example.com/img001.jpg", "…", "https://example.com/img100.jpg", "100 links"]);
    b.pattern = "https://example.com/^(3-1".into();
    assert!(b.preview().is_err(), "a mistake in the pattern is said");

    let mut h = main_window(&w);
    h.state_mut().0.windows.push(Open::new(Kind::Batch(hdm_app::windows::batch::Batch::new())));
    h.run_steps(2);
    h.event(egui::Event::Text(w.server.url("/files/^(a-c).bin")));
    h.run_steps(2);
    h.get_by_label(&text("desktop.add.continue")).click();
    h.run_steps(2);
    assert_eq!(h.state().0.window_titles(), vec!["Add 3 Links"]);
}

#[test]
fn a_name_in_use_is_asked_about_and_keep_both_adds_it_under_a_new_name() {
    let w = world("clash");
    std::fs::write(w.downloads.join("notes.txt"), b"a different file").unwrap();
    let mut h = main_window(&w);
    let link = hd_core::addflow::PendingLink { url: w.server.url("/files/notes.txt"), ..Default::default() };
    h.state_mut().0.add(vec![link], w.downloads.clone(), 4, true);
    wait(&mut h, "the question", |m| matches!(m.dialog(), Some(Dialog::NameInUse { .. })));
    let Some(Dialog::NameInUse { heading, .. }) = h.state().0.dialog().cloned() else { panic!() };
    assert_eq!(heading, "A different “notes.txt” is already in Downloads.");
    // Esc gives no answer: one of the three must be chosen.
    h.key_press(egui::Key::Escape);
    h.run_steps(1);
    assert!(h.state().0.dialog().is_some());
    h.get_by_label(&text("desktop.add.keepBoth")).click();
    wait(&mut h, "the add", |m| !m.adding());
    assert!(w.manager.wait_idle(Duration::from_secs(20)));
    assert_eq!(rows_named(&w.manager), vec!["notes 2.txt"]);
    assert_eq!(std::fs::read(w.downloads.join("notes.txt")).unwrap(), b"a different file");
}

/// Monitor the clipboard (S16), in the window: off, copies are left alone; on, what was copied before is left alone,
/// a copied link opens Add Links with it, and text without links opens nothing; off again, copies are left alone.
#[test]
fn monitor_the_clipboard_opens_add_links_for_links_copied_while_it_is_on() {
    use std::sync::{Arc, Mutex};
    let w = world("watch");
    let clip: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(Some(w.server.url("/files/notes.txt"))));
    let read = { let c = clip.clone(); move || c.lock().unwrap().clone().map(|text| hdm_app::work::Copied { text, html: String::new() }) };
    let window = MainWindow::new(Box::new(w.manager.clone()), System::CURRENT).with_manager(w.manager.clone()).with_clipboard(|| None).with_clipboard_watch(read);
    let mut h = harness(window);
    let set_watch = |on: bool| {
        let mut s = w.manager.settings();
        s.watch_clipboard = on;
        w.manager.set_settings(s);
    };
    let steps_for = |h: &mut Harness<'_, App>, ms: u64| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(ms) {
            std::thread::sleep(Duration::from_millis(50));
            h.step();
        }
    };

    *clip.lock().unwrap() = Some(w.server.url("/files/report.pdf"));
    steps_for(&mut h, 1500);
    assert!(h.state().0.window_titles().is_empty(), "off: nothing is read");

    set_watch(true);
    steps_for(&mut h, 1500);
    assert!(h.state().0.window_titles().is_empty(), "what was copied before it was on is left alone");
    *clip.lock().unwrap() = Some("TEST words without a link".into());
    steps_for(&mut h, 1500);
    assert!(h.state().0.window_titles().is_empty(), "a copy without links opens nothing");
    *clip.lock().unwrap() = Some(format!("TEST see {}", w.server.url("/files/notes.txt")));
    wait(&mut h, "Add Links", |m| !m.windows.is_empty());
    let Kind::AddLinks(a) = window_mut(&mut h) else { panic!("Add Links") };
    assert_eq!(a.items.iter().map(|i| i.url.clone()).collect::<Vec<_>>(), vec![w.server.url("/files/notes.txt")]);

    set_watch(false);
    h.state_mut().0.windows.clear();
    steps_for(&mut h, 1500);
    *clip.lock().unwrap() = Some(w.server.url("/files/report.pdf"));
    steps_for(&mut h, 1500);
    assert!(h.state().0.window_titles().is_empty(), "off again: copies are left alone");
}

#[test]
fn add_links_keeps_its_height_frame_after_frame() {
    // Its list once took 8 points more than the window had left: the content ended below the window, which grew by
    // that much in every frame (drawn inside the main window, until it reached the main window's bottom).
    let w = world("steady");
    let mut h = main_window(&w);
    h.state_mut().0.add_links(vec![w.server.url("/files/report.pdf"), w.server.url("/files/notes.txt")]);
    wait(&mut h, "every link checked", |m| matches!(&m.windows[0].kind, Kind::AddLinks(a) if a.items.iter().all(|i| i.known != hdm_app::windows::add_links::Known::Checking)));
    let download_top = |h: &Harness<'_, App>| h.query_all_by_label(&text("desktop.add.download")).map(|n| n.rect().top() as f64).fold(f64::MIN, f64::max);
    let first = download_top(&h);
    h.run_steps(20);
    assert_eq!(download_top(&h), first, "Add Links grew as frames went by");
    assert_eq!(h.state().0.windows[0].overflow(), 0.0, "its content ends inside the window");
}

#[test]
fn add_links_fits_a_window_the_desktop_keeps_short() {
    // GNOME may answer the window's grow with its first size, the title bar taken from it (880 by 385 points of
    // content): the buttons must still show, above the bottom edge.
    let w = world("gnome-short");
    let links = vec![w.server.url("/files/report.pdf"), w.server.url("/files/notes.txt"), w.server.url("/files/a.zip")];
    let short = 385.0;
    let mut h = Harness::builder()
        .with_size(vec2(hdm_app::windows::add_links::SIZE.x, short))
        .with_os(common::OS)
        .with_step_dt(0.1)
        .with_context_setup(hdm_app::theme::install)
        .build_eframe(|_| Alone(Open::new(Kind::AddLinks(hdm_app::windows::add_links::AddLinks::new(w.manager.clone(), links.clone())))));
    h.run_steps(10);
    let bottom = h.query_all_by_label(&text("desktop.add.download")).map(|n| n.rect().bottom() as f32).fold(f32::MIN, f32::max);
    assert!(bottom <= short - 16.0, "the buttons end inside the window: {bottom}");
}

#[test]
fn add_links_fills_a_window_made_taller_at_once() {
    // Its own window, too small for the list's least height, then roomy: the buttons reach the new bottom edge in the
    // next frames, not bit by bit.
    let w = world("taller");
    let links = vec![w.server.url("/files/report.pdf")];
    let mut h = Harness::builder()
        .with_size(vec2(hdm_app::windows::add_links::SIZE.x, 300.0))
        .with_os(common::OS)
        .with_step_dt(0.1)
        .with_context_setup(hdm_app::theme::install)
        .build_eframe(|_| Alone(Open::new(Kind::AddLinks(hdm_app::windows::add_links::AddLinks::new(w.manager.clone(), links.clone())))));
    h.run_steps(5);
    let tall = 700.0;
    h.set_size(vec2(hdm_app::windows::add_links::SIZE.x, tall));
    h.run_steps(2);
    let bottom = h.query_all_by_label(&text("desktop.add.download")).map(|n| n.rect().bottom() as f32).fold(f32::MIN, f32::max);
    // The panel's margin is 16 below the buttons.
    assert_eq!(bottom, tall - 16.0, "the buttons sit at the bottom edge two frames after the window grew");
}

#[test]
fn a_folder_chosen_in_new_download_keeps_its_file_and_save_tos_is_sorted() {
    // §21: S31 moves a finished file into its category's folder, unless its folder was chosen when it was added.
    let w = world("chosen-folder");
    let mut s = w.manager.settings();
    s.categories.move_finished = true;
    w.manager.set_settings(s);
    let elsewhere = w.downloads.parent().unwrap().join("Elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let mut h = main_window(&w);
    for (link, folder) in [(w.server.url("/files/report.pdf"), Some(&elsewhere)), (w.server.url("/files/notes.txt"), None)] {
        let mut nd = hdm_app::windows::new_download::NewDownload::new(w.manager.clone(), Some(link));
        if let Some(f) = folder {
            nd.folder = f.clone();
        }
        h.state_mut().0.windows.push(Open::new(Kind::NewDownload(nd)));
        wait(&mut h, "the server's answer", |m| matches!(&m.windows[0].kind, Kind::NewDownload(nd) if !nd.name.is_empty()));
        h.get_by_label(&text("desktop.add.download")).click();
        wait(&mut h, "the add", |m| m.windows.is_empty() && !m.adding());
    }
    let (kept, sorted) = (elsewhere.join("report.pdf"), w.downloads.join("Documents/notes.txt"));
    wait(&mut h, "both finished, notes.txt sorted", |_| kept.exists() && sorted.exists());
    assert!(w.manager.wait_idle(Duration::from_secs(20)));
    assert!(kept.exists() && !elsewhere.join("Documents").exists(), "the chosen folder's file stays there");
    assert!(!w.downloads.join("notes.txt").exists(), "Save to's file moves into Documents");
}
