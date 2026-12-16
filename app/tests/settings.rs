//! Settings (§ Settings, design/desktop/settings.png): pictured in light and dark, and each change saved in the
//! engine's settings at once, with no OK.

mod common;

use egui::accesskit::Role;
use egui::Theme;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotResults};
use hd_core::manager::Manager;
use hd_core::scratch::Scratch;
use hd_core::torrent::AfterFinish;
use hd_core::settings::{TakeoverMode, WhenFileExists};
use hdm_app::text::settings as t;
use hdm_app::windows::settings::{Login, Page, SettingsWindow};
use hdm_app::system::System;
use hdm_app::text::fill;
use hdm_app::text::text;
use hd_core::categories::{Category, Id};

/// Settings ▸ Categories' labels (§21), as the page names them.
const MOVE: &str = "Move finished files into their category's folder";
const TYPES: &str = "File types";
const SITES: &str = "Websites";
const ADD_CATEGORY: &str = "Add a category";
const REMOVE_CATEGORY: &str = "Remove the category";
const NEW_NAME: &str = "New category's name";

/// The window on its own, as its viewport draws it.
struct Alone {
    window: SettingsWindow,
    /// How much taller its content was than the window (the app grows the window by it once).
    overflow: f32,
}

impl eframe::App for Alone {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let fill = hdm_app::theme::of(ui).content;
        egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            self.overflow = self.window.ui(ui);
        });
    }
}

/// An engine on a scratch folder of its own, gone when the test ends; the engine stops first (fields drop in order).
struct Engine {
    manager: Manager,
    _root: Scratch,
}

impl std::ops::Deref for Engine {
    type Target = Manager;
    fn deref(&self) -> &Manager {
        &self.manager
    }
}

/// An engine on a scratch folder, its downloads going to a fixed folder so the picture reads the same everywhere.
fn manager(name: &str) -> Engine {
    let root = Scratch::dir(&format!("hdm-app-settings-{name}"));
    let manager = Manager::open(&root.join("data")).unwrap();
    hdm_app::list::set_home_for_this_thread(Some("/Users/test".into()));
    let mut s = manager.settings();
    s.save_to = Some("/Users/test/Downloads".into());
    manager.set_settings(s);
    Engine { manager, _root: root }
}

/// Open at login as a test sees it: allowed or not, and a switch that only records what it was asked.
static LOGIN_ASKED: std::sync::Mutex<Vec<bool>> = std::sync::Mutex::new(Vec::new());
fn login(allowed: bool) -> Login {
    Login { allowed, on: false, set: |on| {
        LOGIN_ASKED.lock().unwrap().push(on);
        Ok(())
    } }
}

fn alone(manager: &Manager, theme: Theme) -> Harness<'static, Alone> {
    alone_with(manager, theme, true, Page::General)
}

fn alone_with(manager: &Manager, theme: Theme, allowed: bool, page: Page) -> Harness<'static, Alone> {
    // The system speaks the language the window is pictured in, on every machine (the Windows one is Spanish), so
    // Follow the System names the same language everywhere and never contradicts the window.
    let system = if hd_core::language::current_code() == "es" { "es-ES" } else { "en-US" };
    hdm_app::text::pretend_system_languages(Some(&[system]));
    let mut window = SettingsWindow::with_login(manager.clone(), std::env::temp_dir().join("hdm-app-settings-ext"), login(allowed));
    window.page = page;
    let builder = Harness::builder()
        .with_size(hdm_app::windows::settings::SIZE)
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install);
    let builder = builder.wgpu_setup(common::wgpu_setup());
    let mut h = builder.build_eframe(|_| Alone { window, overflow: 0.0 });
    h.run_steps(3);
    fit(&mut h);
    h
}

/// As the app does: the window as tall as the page shown.
fn fit(h: &mut Harness<'_, Alone>) {
    let size = h.state().window.size();
    h.set_size(size);
    h.run_steps(3);
    let overflow = h.state().overflow;
    if overflow > 0.5 {
        h.set_size(size + egui::vec2(0.0, overflow.ceil()));
        h.run_steps(3);
    }
}

fn both(name: &str, results: &mut SnapshotResults, page: Page, allowed: bool, setup: impl Fn(&mut Harness<'_, Alone>)) {
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let m = manager(&format!("{name}-{suffix}"));
        let mut h = alone_with(&m, theme, allowed, page);
        setup(&mut h);
        fit(&mut h);
        {
            let name = format!("settings/{name}_{}_{suffix}", common::SYSTEM);
            h.snapshot(&name);
            common::check_controls(&h, &name);
            if !name.contains("hover") {
                common::assert_no_overlaps(&h, &name);
            }
            results.extend(h.take_snapshot_results());
        }
    }
}

/// Clicks a field, selects what it holds and types `words` over it.
fn retype(h: &mut Harness<'_, Alone>, label: &str, words: &str) {
    h.get_by_label(label).click();
    h.run_steps(2);
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run_steps(1);
    h.get_by_label(label).type_text(words);
    h.run_steps(2);
}

fn click(h: &mut Harness<'_, Alone>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(2);
}

fn page(h: &mut Harness<'_, Alone>, page: Page) {
    h.get_by_role_and_label(Role::Tab, page.title()).click();
    h.run_steps(3);
}

#[test]
fn every_page_is_pictured_in_light_and_dark() {
    let mut results = SnapshotResults::new();
    for (name, p) in [
        ("general", Page::General),
        ("downloads", Page::Downloads),
        ("categories", Page::Categories),
        ("connections", Page::Connections),
        ("queue", Page::Queue),
        ("streams", Page::Streams),
        ("browser_empty", Page::Browser),
        ("torrents", Page::Torrents),
    ] {
        both(name, &mut results, p, true, |_| {});
    }
    // The After a torrent finishes menu open, with an item's hover text beside it.
    both("hover_torrents_menu", &mut results, Page::Torrents, true, |h| {
        h.get_by_role_and_label(Role::ComboBox, "After a torrent finishes").click();
        h.run_steps(2);
        h.get_by_label(t::AFTER_UNTIL_STOPPED()).hover();
        h.run_steps(4);
    });
    both("hover_unpack_archives", &mut results, Page::Downloads, true, |h| {
        h.get_by_label(t::UNPACK_ARCHIVES()).hover();
        h.run_steps(8);
    });
    // S28's hover text while S27 is off says why it is dimmed.
    both("hover_archive_dimmed", &mut results, Page::Downloads, true, |h| {
        h.get_by_role_and_label(Role::ComboBox, "Then the archive").hover();
        h.run_steps(8);
    });
    // S27 on and the Then the archive menu open (S28), the Trash's hover text beside it; off, it is dimmed (downloads).
    both("hover_archive_menu", &mut results, Page::Downloads, true, |h| {
        click(h, t::UNPACK_ARCHIVES());
        h.get_by_role_and_label(Role::ComboBox, "Then the archive").click();
        h.run_steps(2);
        h.get_by_label(&fill(t::ARCHIVE_TRASH(), &[("trash", System::CURRENT.trash())])).hover();
        h.run_steps(4);
    });
    both("general_test_copy", &mut results, Page::General, false, |_| {});
    both("general_checking", &mut results, Page::General, true, |h| {
        h.state_mut().window.checking = true;
        // The spinner's arc grows with the clock's sine: start it where the arc is long, not a dot.
        h.input_mut().time = Some(1.0);
        h.run_steps(2);
    });
    both("queue_retry_on", &mut results, Page::Queue, true, |h| click(h, t::RETRY_FAILED()));
    // Secure DNS's menu with Off's hover text, and Custom… with an address that can't be reached (§9.3).
    both("hover_dns_menu_off", &mut results, Page::Connections, true, |h| {
        h.get_by_role_and_label(Role::ComboBox, "Secure DNS").click();
        h.run_steps(2);
        h.get_by_label(t::DNS_OFF()).hover();
        h.run_steps(4);
    });
    both("connections_dns_custom_failed", &mut results, Page::Connections, true, |h| {
        // A long address, as a provider's with a profile id is: the field slides it, and the message stays under it.
        custom_dns(h, "https://dns.example.com/dns-query/0f3a9c1e7b5d42a8b6c0e19f7d3a5b2c");
    });
    // A provider's hover, beside the open menu.
    both("hover_dns_menu_cloudflare", &mut results, Page::Connections, true, |h| {
        h.get_by_role_and_label(Role::ComboBox, "Secure DNS").click();
        h.run_steps(2);
        h.get_by_label(t::DNS_CLOUDFLARE()).hover();
        h.run_steps(4);
    });
    // Custom…'s field and its hover, then its check under way.
    both("hover_dns_address", &mut results, Page::Connections, true, |h| {
        h.get_by_role_and_label(Role::ComboBox, "Secure DNS").click();
        h.run_steps(2);
        h.get_by_label(t::DNS_CUSTOM()).click();
        h.run_steps(2);
        h.get_by_label(t::DNS_ADDRESS()).hover();
        h.run_steps(4);
    });
    both("connections_dns_checking", &mut results, Page::Connections, true, |h| {
        let w = &mut h.state_mut().window;
        w.dns_custom = true;
        w.dns_busy = true;
        w.dns_text = "https://dns.example.com/dns-query/0f3a9c1e7b5d42a8b6c0e19f7d3a5b2c".into();
        // The spinner's arc grows with the clock's sine: start it where the arc is long, not a dot.
        h.input_mut().time = Some(1.0);
        h.run_steps(2);
    });
    both("browser", &mut results, Page::Browser, true, |h| {
        let w = &mut h.state_mut().window;
        w.s.takeover.sites = vec!["example.com".into(), "files.example.org".into(), "video.example.net".into()];
        w.s.takeover.types = vec!["pdf".into(), "txt".into(), "ics".into()];
        h.run_steps(2);
        seen(h, &[("Chrome", true), ("Edge", true), ("Firefox", false)]);
        h.get_by_label("example.com").click();
        h.run_steps(2);
    });
    both("browser_add", &mut results, Page::Browser, true, |h| {
        h.get_by_role_and_label(Role::ComboBox, "From sites").click();
        h.run_steps(2);
        h.get_by_label(t::ONLY_THESE()).click();
        h.run_steps(2);
        h.get_by_label(t::ADD_SITE()).click();
        h.run_steps(2);
        h.get_by_label(t::SITE_FIELD()).type_text("not a site");
        h.run_steps(2);
    });
    both("browser_typing", &mut results, Page::Browser, true, |h| {
        let w = &mut h.state_mut().window;
        w.s.takeover.sites = vec!["example.com".into(), "video.example.net".into()];
        h.run_steps(2);
        h.get_by_label(t::ADD_SITE()).click();
        h.run_steps(2);
        h.get_by_label(t::SITE_FIELD()).type_text("files.exam");
        h.run_steps(2);
    });
    both("browser_types_typing", &mut results, Page::Browser, true, |h| {
        h.get_by_role_and_label(Role::ComboBox, "File types").click();
        h.run_steps(2);
        h.get_by_label(t::ONLY_THESE_TYPES()).click();
        h.run_steps(2);
        h.get_by_label(t::ADD_TYPE()).click();
        h.run_steps(2);
        h.get_by_label(t::TYPE_FIELD()).type_text("zip rar 7z");
        h.run_steps(2);
    });
    both("browser_types_empty", &mut results, Page::Browser, true, |h| {
        h.get_by_role_and_label(Role::ComboBox, "File types").click();
        h.run_steps(2);
        h.get_by_label(t::ONLY_THESE_TYPES()).click();
        h.run_steps(2);
    });
    both("browser_types_added", &mut results, Page::Browser, true, |h| {
        h.get_by_role_and_label(Role::ComboBox, "File types").click();
        h.run_steps(2);
        h.get_by_label(t::ONLY_THESE_TYPES()).click();
        h.run_steps(2);
        h.get_by_label(t::ADD_TYPE()).click();
        h.run_steps(2);
        h.get_by_label(t::TYPE_FIELD()).type_text("zip rar 7z");
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
    });
    // Settings ▸ Categories (§21): one's own category of websites chosen, a type another category has typed (red), a
    // new one being named in the list, and S31 off with Choose… dimmed.
    both("categories_own", &mut results, Page::Categories, true, |h| {
        let w = &mut h.state_mut().window;
        w.s.categories.list.push(Category { sites: vec!["learn.example.edu".into(), "courses.example.org".into()], ..Category::own("Courses") });
        w.choose_category(&Id::Own("Courses".into()));
        h.run_steps(2);
    });
    both("categories_taken", &mut results, Page::Categories, true, |h| {
        h.get_by_label("Videos").click();
        h.run_steps(2);
        retype(h, TYPES, "mp4 mkv mov mp3 m4a");
    });
    both("categories_naming", &mut results, Page::Categories, true, |h| {
        click(h, ADD_CATEGORY);
        h.get_by_label(NEW_NAME).type_text("Podcasts");
        h.run_steps(2);
    });
    both("categories_off", &mut results, Page::Categories, true, |h| click(h, MOVE));
    // Each control's hover text: S31, + (where a new one's folder goes), − on one's own, and Websites.
    both("hover_categories_move", &mut results, Page::Categories, true, |h| {
        h.get_by_label(MOVE).hover();
        h.run_steps(4);
    });
    both("hover_categories_add", &mut results, Page::Categories, true, |h| {
        h.get_by_label(ADD_CATEGORY).hover();
        h.run_steps(4);
    });
    let courses = |h: &mut Harness<'_, Alone>| {
        let w = &mut h.state_mut().window;
        w.s.categories.list.push(Category { sites: vec!["learn.example.edu".into()], ..Category::own("Courses") });
        w.choose_category(&Id::Own("Courses".into()));
        h.run_steps(2);
    };
    both("hover_categories_remove", &mut results, Page::Categories, true, |h| {
        courses(h);
        h.get_by_label(REMOVE_CATEGORY).hover();
        h.run_steps(4);
    });
    both("hover_categories_remove_off", &mut results, Page::Categories, true, |h| {
        h.get_by_label(REMOVE_CATEGORY).hover();
        h.run_steps(4);
    });
    both("hover_categories_sites", &mut results, Page::Categories, true, |h| {
        courses(h);
        h.get_by_label(SITES).hover();
        h.run_steps(4);
    });
    // The longest built-in list of types (Documents) wraps inside its box; Choose…'s hover, on and dimmed with S31
    // off; File types' hover; a field dimmed while a new one is named.
    both("categories_documents", &mut results, Page::Categories, true, |h| {
        h.get_by_label("Documents").click();
        h.run_steps(2);
    });
    both("hover_categories_choose", &mut results, Page::Categories, true, |h| {
        h.get_by_label(t::CHOOSE()).hover();
        h.run_steps(4);
    });
    both("hover_categories_choose_off", &mut results, Page::Categories, true, |h| {
        click(h, MOVE);
        h.get_by_label(t::CHOOSE()).hover();
        h.run_steps(4);
    });
    both("hover_categories_types", &mut results, Page::Categories, true, |h| {
        h.get_by_label(TYPES).hover();
        h.run_steps(4);
    });
    both("hover_categories_naming", &mut results, Page::Categories, true, |h| {
        click(h, ADD_CATEGORY);
        h.get_by_label(NEW_NAME).type_text("Podcasts");
        h.run_steps(2);
        h.get_by_label(SITES).hover();
        h.run_steps(4);
    });
    both("hover_clipboard", &mut results, Page::General, true, |h| {
        h.get_by_label(t::WATCH_CLIPBOARD()).hover();
        h.run_steps(4);
    });
    // S30: its row is named after each system's place (Dock, Status area, Notification area), as its hover text is.
    both("hover_show_speed", &mut results, Page::General, true, |h| {
        h.get_by_label(t::SHOW_SPEED()).hover();
        h.run_steps(4);
    });
}

/// The browsers whose extension answered (S23), as the app keeps them, each ticked or not.
/// Every page in Spanish (NAME_es), where the longer words must fit and overlap nothing.
#[test]
fn every_page_is_pictured_in_spanish() {
    hd_core::language::set_for_this_thread(Some("es"));
    let mut results = SnapshotResults::new();
    for (name, p) in [
        ("general", Page::General),
        ("downloads", Page::Downloads),
        ("connections", Page::Connections),
        ("queue", Page::Queue),
        ("streams", Page::Streams),
        ("browser_empty", Page::Browser),
        ("torrents", Page::Torrents),
    ] {
        both(&format!("{name}_es"), &mut results, p, true, |_| {});
    }
    hd_core::language::set_for_this_thread(None);
}

fn seen(h: &mut Harness<'_, Alone>, browsers: &[(&str, bool)]) {
    let w = &h.state().window;
    let mut s = w.manager().settings();
    for (name, on) in browsers {
        s.takeover.browsers.insert(name.to_string(), hd_core::settings::SeenBrowser { on: *on, seen: 1 });
    }
    w.manager().set_settings(s);
    h.run_steps(2);
}

/// Points at a control and waits for its hover text.
fn hover(h: &mut Harness<'_, Alone>, role: Option<Role>, label: &str) {
    match role {
        Some(role) => h.get_by_role_and_label(role, label).hover(),
        None => h.get_by_label(label).hover(),
    }
    h.run_steps(4);
}

#[test]
fn every_new_control_explains_itself_in_its_hover() {
    let mut results = SnapshotResults::new();
    let general: [(&str, Option<Role>, &str); 4] = [
        ("hover_open_at_login", None, t::OPEN_AT_LOGIN()),
        ("hover_check_updates", None, t::CHECK_UPDATES()),
        ("hover_check_now", Some(Role::Button), t::CHECK_NOW()),
        ("hover_page_general", Some(Role::Tab), "General"),
    ];
    for (name, role, label) in general {
        both(name, &mut results, Page::General, true, |h| hover(h, role, label));
    }
    for page in [Page::Downloads, Page::Connections, Page::Queue, Page::Streams, Page::Browser, Page::Torrents] {
        let name = format!("hover_page_{}", page.title().to_lowercase().replace(' ', "_"));
        both(&name, &mut results, Page::General, true, |h| hover(h, Some(Role::Tab), page.title()));
    }
    both("hover_open_at_login_test_copy", &mut results, Page::General, false, |h| hover(h, None, t::OPEN_AT_LOGIN()));
    both("hover_secure_dns", &mut results, Page::Connections, true, |h| hover(h, Some(Role::ComboBox), "Secure DNS"));
    let queue: [(&str, Option<Role>, &str); 3] = [
        ("hover_retry", None, t::RETRY_FAILED()),
        ("hover_retry_up_to_dimmed", Some(Role::ComboBox), t::RETRY_UP_TO().trim_end_matches(':')),
        ("hover_wait_dimmed", Some(Role::ComboBox), t::RETRY_WAIT().trim_end_matches(':')),
    ];
    for (name, role, label) in queue {
        both(name, &mut results, Page::Queue, true, |h| hover(h, role, label));
    }
    let browser: [(&str, Option<Role>, &str); 7] = [
        ("hover_add_site", Some(Role::Button), t::ADD_SITE()),
        ("hover_remove_type_dimmed", Some(Role::Button), t::REMOVE_TYPE()),
        ("hover_remove_site_dimmed", Some(Role::Button), t::REMOVE_SITE()),
        ("hover_take_over", Some(Role::ComboBox), t::TAKE_OVER().trim_end_matches(':')),
        ("hover_add_type", Some(Role::Button), t::ADD_TYPE()),
        ("hover_file_types", Some(Role::ComboBox), t::FILE_TYPES().trim_end_matches(':')),
        ("hover_browser", Some(Role::CheckBox), "Edge"),
    ];
    for (name, role, label) in browser {
        both(name, &mut results, Page::Browser, true, |h| {
            seen(h, &[("Edge", true)]);
            hover(h, role, label)
        });
    }
}

#[test]
fn the_eight_pages_are_in_their_row_and_each_shows_its_rows() {
    let m = manager("rows");
    let mut h = alone(&m, Theme::Light);
    let pages: Vec<(Page, Vec<&str>)> = vec![
        (Page::General, vec![t::START(), t::NOTIFICATIONS(), t::CLIPBOARD(), t::UPDATES(), t::NOT_CHECKED()]),
        (Page::Downloads, vec![t::SAVE_TO(), t::WHEN_EXISTS(), t::SERVER_DATE(), t::CHECKSUM_FILES(), "~/Downloads"]),
        (Page::Categories, vec![t::CATEGORIES_FOLDERS(), MOVE, "Music", "Archives", TYPES, SITES]),
        (Page::Connections, vec![t::PER_DOWNLOAD(), t::PER_SERVER(), t::SPEED_LIMIT(), t::RETRIES(), t::SERVER_LIMITS(), t::SECURE_DNS()]),
        (Page::Queue, vec![t::AT_ONCE(), t::SCHEDULER(), t::ON(), t::WHEN_DONE(), t::FAILED(), t::RETRY_FAILED(), t::RETRY_UP_TO(), t::RETRY_WAIT()]),
        (Page::Streams, vec![t::QUALITY(), t::SOUND(), t::SUBTITLES()]),
        (Page::Browser, vec![t::TAKE_OVER_HEADING(), t::TAKE_OVER(), t::NO_SITES_ALL(), t::SITES_HELP(), t::FILE_TYPES(), t::NO_TYPES_ALL(), t::TYPES_HELP(), t::FROM_BROWSERS(), t::NO_BROWSERS(), t::EXTENSION()]),
        (Page::Torrents, vec![t::AFTER_FINISH(), t::UPLOAD_LIMIT(), t::UPLOAD_LIMIT_HELP()]),
    ];
    for (p, labels) in pages {
        page(&mut h, p);
        for label in labels {
            h.get_by_label(label);
        }
        assert!(h.query_by_label(t::AT_ONCE()).is_some() == (p == Page::Queue), "Simultaneous downloads only on Queue");
        assert!(h.query_by_label(t::NOTIFY()).is_some() == (p == Page::General), "the notification row only on General");
    }
    for day in t::DAYS() {
        page(&mut h, Page::Queue);
        h.get_by_label(day);
    }
}

#[test]
fn the_window_is_as_tall_as_the_page_shown() {
    let m = manager("heights");
    let mut h = alone(&m, Theme::Light);
    let mut heights = Vec::new();
    for p in Page::ALL {
        page(&mut h, p);
        heights.push((p, h.state().window.size().y));
    }
    let of = |p: Page| heights.iter().find(|(q, _)| *q == p).unwrap().1;
    assert!(of(Page::Streams) < of(Page::Queue) - 100.0, "{heights:?}");
    assert!(of(Page::Queue) <= hdm_app::windows::settings::SIZE.y + 40.0, "the tallest page fits SIZE: {heights:?}");
}

#[test]
fn a_tick_is_saved_at_once() {
    let m = manager("tick");
    let before = m.settings().notify_when_finished;
    let mut h = alone(&m, Theme::Light);
    click(&mut h, t::NOTIFY());
    assert_eq!(m.settings().notify_when_finished, !before);
    click(&mut h, t::WATCH_CLIPBOARD());
    assert!(m.settings().watch_clipboard);
    click(&mut h, t::CHECK_UPDATES());
    assert!(!m.settings().updates.check, "on by default, off once clicked");
}

#[test]
fn a_category_is_named_in_place_kept_at_once_and_removed_with_minus() {
    let m = manager("categories");
    let mut h = alone_with(&m, Theme::Light, true, Page::Categories);
    assert!(h.get_by_label(REMOVE_CATEGORY).accesskit_node().is_disabled(), "Music is built in");
    click(&mut h, ADD_CATEGORY);
    h.get_by_label(NEW_NAME).type_text("Courses");
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert!(m.settings().categories.list.iter().any(|c| c.name == "Courses"), "kept once named");
    // A type Music has is refused and turns the field red; one of its own is kept as it's typed.
    retype(&mut h, TYPES, "mp3");
    h.get_by_label(&fill(&text("desktop.settings.categories.taken.one"), &[("types", "mp3"), ("other", "Music")]));
    let courses = |m: &Manager| m.settings().categories.list.into_iter().find(|c| c.name == "Courses").unwrap();
    assert!(courses(&m).types.is_empty(), "a taken type isn't kept");
    retype(&mut h, TYPES, "stl gcode");
    assert_eq!(courses(&m).types, ["stl", "gcode"]);
    retype(&mut h, SITES, "www.learn.example.edu");
    assert_eq!(courses(&m).sites, ["learn.example.edu"], "kept as its site");
    assert!(!h.get_by_label(REMOVE_CATEGORY).accesskit_node().is_disabled(), "one's own can go");
    click(&mut h, REMOVE_CATEGORY);
    assert!(!m.settings().categories.list.iter().any(|c| c.name == "Courses"));
    click(&mut h, MOVE);
    assert!(!m.settings().categories.move_finished, "S31 is kept at once");
}

#[test]
fn open_at_login_asks_the_system_and_is_dimmed_in_a_test_copy() {
    let m = manager("login");
    let mut h = alone(&m, Theme::Light);
    click(&mut h, t::OPEN_AT_LOGIN());
    // The switch runs on a thread of its own (the Flatpak's portal may ask first): wait for its answer, not a frame count.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !(LOGIN_ASKED.lock().unwrap().last() == Some(&true) && !h.get_by_label(t::OPEN_AT_LOGIN()).accesskit_node().is_disabled()) {
        assert!(std::time::Instant::now() < deadline, "open at login was not answered: asked {:?}", LOGIN_ASKED.lock().unwrap());
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_steps(1);
    }
    assert!(m.settings().open_at_login);
    let test_copy = alone_with(&m, Theme::Light, false, Page::General);
    assert!(test_copy.get_by_label(t::OPEN_AT_LOGIN()).accesskit_node().is_disabled());
}

#[test]
fn check_now_is_handed_to_the_main_window_and_dimmed_while_it_checks() {
    let m = manager("check");
    let mut h = alone(&m, Theme::Light);
    h.get_by_role_and_label(Role::Button, t::CHECK_NOW()).click();
    h.run_steps(2);
    assert!(h.state_mut().window.take_check_now());
    assert!(!h.state_mut().window.take_check_now(), "taken once");
    h.state_mut().window.checking = true;
    h.run_steps(2);
    assert!(h.get_by_role_and_label(Role::Button, t::CHECK_NOW()).accesskit_node().is_disabled());
    h.get_by_label(t::CHECKING());
}

#[test]
fn a_check_answered_while_settings_is_open_shows_and_is_kept_by_its_next_change() {
    let m = manager("answered");
    let mut h = alone(&m, Theme::Light);
    h.get_by_label(t::NOT_CHECKED());
    // The Software Update window notes its answer in the engine's settings while Settings is open.
    let now = chrono::Utc::now().timestamp();
    let updates = hd_core::settings::Updates { last_checked: Some(now), etag: Some("\"abc\"".into()), skipped: Some("0.2.40".into()), ..m.settings().updates };
    m.set_settings(hd_core::settings::Settings { updates, ..m.settings() });
    h.run_steps(2);
    assert!(h.query_by_label(t::NOT_CHECKED()).is_none(), "the line says when it was checked");
    click(&mut h, t::NOTIFY());
    let kept = m.settings().updates;
    assert_eq!((kept.last_checked, kept.etag.as_deref(), kept.skipped.as_deref()), (Some(now), Some("\"abc\""), Some("0.2.40")));
}

/// The window as the main window holds it: Check Now asks the main window to check, and Settings stays open.
struct Held {
    open: hdm_app::windows::Open,
    actions: Vec<hdm_app::windows::Action>,
}

impl eframe::App for Held {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if let Some(a) = self.open.ui(ui) {
            self.actions.push(a);
        }
    }
}

#[test]
fn check_now_asks_the_main_window_to_check_and_settings_stays_open() {
    let m = manager("check-held");
    let window = SettingsWindow::with_login(m.manager.clone(), std::env::temp_dir().join("hdm-app-settings-ext"), login(true));
    let open = hdm_app::windows::Open::new(hdm_app::windows::Kind::Settings(window));
    let mut h = Harness::builder().with_size(hdm_app::windows::settings::SIZE).build_eframe(|_| Held { open, actions: Vec::new() });
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, t::CHECK_NOW()).click();
    h.run_steps(2);
    let actions = &h.state().actions;
    assert!(matches!(actions.as_slice(), [hdm_app::windows::Action::CheckForUpdates]), "{actions:?}");
    assert!(!actions[0].closes(), "Settings stays open while the main window checks");
}

#[test]
fn retry_failed_downloads_saves_and_dims_its_pickers_while_off() {
    let m = manager("retry");
    let mut h = alone_with(&m, Theme::Light, true, Page::Queue);
    assert!(h.get_by_role_and_label(Role::ComboBox, "Retry up to").accesskit_node().is_disabled(), "off by default");
    click(&mut h, t::RETRY_FAILED());
    assert!(m.settings().schedule.retry.on);
    h.get_by_role_and_label(Role::ComboBox, "Wait between retries").click();
    h.run_steps(2);
    h.get_by_label("15 minutes").click();
    h.run_steps(2);
    assert_eq!(m.settings().schedule.retry.wait_minutes, 15);
}

#[test]
fn a_site_is_typed_in_place_kept_as_its_site_and_removed_with_minus() {
    let m = manager("sites");
    let mut h = alone_with(&m, Theme::Light, true, Page::Browser);
    assert!(h.get_by_label(t::REMOVE_SITE()).accesskit_node().is_disabled(), "nothing selected");
    click(&mut h, t::ADD_SITE());
    h.get_by_label(t::SITE_FIELD()).type_text("nope");
    h.run_steps(2);
    h.get_by_label(t::NOT_A_SITE());
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert!(m.settings().takeover.sites.is_empty(), "not a site: not kept");
    h.get_by_label(t::SITE_FIELD()).type_text(".example.com/a/b");
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(m.settings().takeover.sites, ["nope.example.com"]);
    assert!(!h.get_by_label(t::REMOVE_SITE()).accesskit_node().is_disabled(), "the new site is selected");
    click(&mut h, t::REMOVE_SITE());
    assert!(m.settings().takeover.sites.is_empty());
}

#[test]
fn file_types_typed_together_become_a_row_each_and_a_bad_one_stays_red() {
    let m = manager("types");
    let mut h = alone_with(&m, Theme::Light, true, Page::Browser);
    assert!(h.get_by_label(t::REMOVE_TYPE()).accesskit_node().is_disabled(), "nothing selected");
    click(&mut h, t::ADD_TYPE());
    h.get_by_label(t::TYPE_FIELD()).type_text("a/b");
    h.run_steps(2);
    h.get_by_label(t::NOT_A_TYPE());
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert!(m.settings().takeover.types.is_empty(), "not a type: not kept");
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run_steps(1);
    h.get_by_label(t::TYPE_FIELD()).type_text("ZIP, .rar 7z");
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(m.settings().takeover.types, ["zip", "rar", "7z"]);
    assert!(m.settings().takeover.sites.is_empty(), "the sites list is apart");
    click(&mut h, t::REMOVE_TYPE());
    assert_eq!(m.settings().takeover.types, ["zip", "rar"], "the last one typed was selected");
    h.get_by_role_and_label(Role::ComboBox, "File types").click();
    h.run_steps(2);
    click(&mut h, t::ONLY_THESE_TYPES());
    assert_eq!(m.settings().takeover.types_mode, TakeoverMode::Only);
}

#[test]
fn a_browser_is_unticked_and_a_switch_flipped_in_the_browser_shows_at_once() {
    let m = manager("browsers");
    let mut h = alone_with(&m, Theme::Light, true, Page::Browser);
    h.get_by_label(t::NO_BROWSERS());
    seen(&mut h, &[("Firefox", true), ("Chrome", true)]);
    assert!(h.query_by_label(t::NO_BROWSERS()).is_none());
    click(&mut h, "Firefox");
    assert!(!m.settings().takeover.browser_on("Firefox") && m.settings().takeover.browser_on("Chrome"));
    // Chrome's own switch, while this window is open.
    let mut s = m.settings();
    s.takeover.browsers.get_mut("Chrome").unwrap().on = false;
    m.set_settings(s);
    h.run_steps(2);
    assert_eq!(h.get_by_label("Chrome").accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
    assert!(!m.settings().takeover.browser_on("Firefox"), "not written back over");
}

#[test]
fn only_these_sites_is_chosen_from_its_menu() {
    let m = manager("only");
    let mut h = alone_with(&m, Theme::Light, true, Page::Browser);
    h.get_by_role_and_label(Role::ComboBox, "From sites").click();
    h.run_steps(2);
    click(&mut h, t::ONLY_THESE());
    assert_eq!(m.settings().takeover.mode, TakeoverMode::Only);
    h.get_by_label(t::NO_SITES_ONLY());
}

#[test]
fn keep_both_is_chosen_from_its_menu() {
    let m = manager("exists");
    let mut h = alone_with(&m, Theme::Light, true, Page::Downloads);
    h.get_by_role_and_label(Role::ComboBox, "When a file exists").click();
    h.run_steps(2);
    h.get_by_label(t::EXISTS_KEEP_BOTH()).click();
    h.run_steps(2);
    assert_eq!(m.settings().when_file_exists, WhenFileExists::KeepBoth);
}

#[test]
fn limit_to_saves_500_kb_a_second_and_untick_takes_it_away() {
    let m = manager("limit");
    let mut h = alone_with(&m, Theme::Light, true, Page::Connections);
    assert!(h.get_by_label(t::LIMIT_FIELD()).accesskit_node().is_disabled(), "dimmed until ticked");
    h.get_by_label(t::LIMIT_TO()).click();
    h.run_steps(2);
    assert_eq!(m.settings().speed_limit, Some(500_000));
    h.get_by_label(t::LIMIT_TO()).click();
    h.run_steps(2);
    assert_eq!(m.settings().speed_limit, None);
}

#[test]
fn share_until_stopped_is_chosen_from_its_menu() {
    let m = manager("after-finish");
    let mut h = alone_with(&m, Theme::Light, true, Page::Torrents);
    assert_eq!(m.settings().torrents.after_finish, AfterFinish::ShareToRatio, "the default");
    h.get_by_role_and_label(Role::ComboBox, "After a torrent finishes").click();
    h.run_steps(2);
    h.get_by_label(t::AFTER_UNTIL_STOPPED()).click();
    h.run_steps(2);
    assert_eq!(m.settings().torrents.after_finish, AfterFinish::ShareUntilStopped);
}

#[test]
fn the_upload_limit_saves_500_kb_a_second_and_untick_takes_it_away() {
    let m = manager("upload-limit");
    let port = m.settings().torrents.port;
    let mut h = alone_with(&m, Theme::Light, true, Page::Torrents);
    assert!(h.get_by_label(t::UPLOAD_LIMIT_FIELD()).accesskit_node().is_disabled(), "dimmed until ticked");
    h.get_by_label(t::LIMIT_TO()).click();
    h.run_steps(2);
    assert_eq!(m.settings().torrents.upload_limit, Some(500_000));
    h.get_by_label(t::LIMIT_TO()).click();
    h.run_steps(2);
    assert_eq!(m.settings().torrents.upload_limit, None);
    assert_eq!(m.settings().speed_limit, None, "downloading's limit is Connections'");
    assert_eq!(m.settings().torrents.port, port, "the port is left alone");
}

#[test]
fn a_start_time_is_saved_once_ticked_and_typed() {
    let m = manager("start");
    let mut h = alone_with(&m, Theme::Light, true, Page::Queue);
    h.get_by_label(t::START_AT()).click();
    h.run_steps(2);
    assert_eq!(m.settings().schedule.start, Some(60), "the 01:00 shown");
    let field = h.get_by_label(t::START_TIME());
    field.click();
    h.run_steps(1);
    // Select all, then type over it.
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run_steps(1);
    h.get_by_label(t::START_TIME()).type_text("02:30");
    h.run_steps(2);
    assert_eq!(m.settings().schedule.start, Some(150));
}

#[test]
fn forget_is_dimmed_with_no_server_limits() {
    let m = manager("forget");
    let h = alone_with(&m, Theme::Light, true, Page::Connections);
    assert!(h.get_by_role_and_label(Role::Button, t::FORGET()).accesskit_node().is_disabled());
    h.get_by_label("No server has limited connections");
}

/// Chooses Custom… in Secure DNS's menu, types `address` with Return, and waits for its check.
fn custom_dns(h: &mut Harness<'_, Alone>, address: &str) {
    h.get_by_role_and_label(Role::ComboBox, "Secure DNS").click();
    h.run_steps(2);
    h.get_by_label(t::DNS_CUSTOM()).click();
    h.run_steps(2);
    h.get_by_label(t::DNS_ADDRESS()).focus();
    h.run_steps(1);
    h.get_by_label(t::DNS_ADDRESS()).type_text(address);
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    for _ in 0..200 {
        h.run_steps(1);
        if h.query_by_label(t::DNS_CHECKING()).is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    h.run_steps(3);
}

/// A stand-in DoH provider that answers every question with no addresses: enough to be reached.
fn provider() -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut socket in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let mut buf = vec![0u8; 8192];
                while let Ok(n) = socket.read(&mut buf) {
                    if n == 0 {
                        return;
                    }
                    // A response with no questions and no answers.
                    let msg = [0u8, 0, 0x81, 0x80, 0, 0, 0, 0, 0, 0, 0, 0];
                    let mut reply = format!("HTTP/1.1 200 OK\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\n\r\n", msg.len()).into_bytes();
                    reply.extend_from_slice(&msg);
                    if socket.write_all(&reply).is_err() {
                        return;
                    }
                }
            });
        }
    });
    format!("http://127.0.0.1:{port}/dns-query")
}

#[test]
fn secure_dns_is_saved_at_once_and_custom_only_once_its_address_answers() {
    use hd_core::dns::SecureDns;
    let m = manager("dns");
    let mut h = alone_with(&m, Theme::Light, true, Page::Connections);
    assert_eq!(m.settings().dns, SecureDns::Off, "Off by default");
    h.get_by_role_and_label(Role::ComboBox, "Secure DNS").click();
    h.run_steps(2);
    h.get_by_label(t::DNS_QUAD9()).click();
    h.run_steps(2);
    assert_eq!(m.settings().dns, SecureDns::Quad9);
    // Custom… stays Off until its address answers; one that can't be reached says so and leaves it Off.
    custom_dns(&mut h, "http://127.0.0.1:1/dns-query");
    h.get_by_label("Couldn't reach 127.0.0.1: it stays Off");
    assert_eq!(m.settings().dns, SecureDns::Off);
    // An address that answers is kept.
    let address = provider();
    h.get_by_label(t::DNS_ADDRESS()).focus();
    h.run_steps(1);
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run_steps(1);
    h.get_by_label(t::DNS_ADDRESS()).type_text(&address);
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    for _ in 0..100 {
        h.run_steps(1);
        if m.settings().dns != SecureDns::Off {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(m.settings().dns, SecureDns::Custom(address.clone()));
    assert!(h.query_by_label("Couldn't reach 127.0.0.1: it stays Off").is_none(), "the old message goes");
    // Opened again, the window shows the custom address.
    drop(h);
    let h = alone_with(&m, Theme::Light, true, Page::Connections);
    h.get_by_label(t::DNS_ADDRESS());
    assert_eq!(h.get_by_role_and_label(Role::ComboBox, "Secure DNS").accesskit_node().value().as_deref(), Some(t::DNS_CUSTOM()));
}

#[test]
fn unpack_archives_saves_and_dims_then_the_archive_while_off() {
    let m = manager("unpack");
    let mut h = alone_with(&m, Theme::Light, true, Page::Downloads);
    assert!(h.get_by_role_and_label(Role::ComboBox, "Then the archive").accesskit_node().is_disabled(), "off by default");
    click(&mut h, t::UNPACK_ARCHIVES());
    assert!(m.settings().unpack.on);
    h.get_by_role_and_label(Role::ComboBox, "Then the archive").click();
    h.run_steps(2);
    h.get_by_label(&fill(t::ARCHIVE_TRASH(), &[("trash", System::CURRENT.trash())])).click();
    h.run_steps(2);
    assert_eq!(m.settings().unpack.then, hd_core::unpack::Then::Trash);
}
