//! The Download window (§6): opened from the list, its four tabs pictured in light and dark, and what its buttons
//! and fields do to the engine.

mod common;

use common::{Fake, noon, sample};
use egui::accesskit::Role;
use egui::{Theme, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotResults};
use hdm_app::main_window::MainWindow;
use hdm_app::system::System;
use hdm_app::text::{text, text_with};
use hdm_app::windows::download::{DownloadWindow, Tab};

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
    let builder = Harness::builder()
        .with_size(hdm_app::windows::download::SIZE)
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install);
    let builder = builder.wgpu_setup(common::wgpu_setup());
    let mut h = builder.build_eframe(|_| Alone(window));
    h.run_steps(3);
    h
}

/// Pictures the window in light and dark, then both again in Spanish (NAME_es), where the longer words must fit and
/// overlap nothing.
fn both(name: &str, tab: Tab, results: &mut SnapshotResults, setup: impl Fn(&mut Harness<'_, Alone>)) {
    both_from(name, tab, results, |_| {}, setup);
}

/// `both`, with the engine's state set first (in the language being pictured).
fn both_from(name: &str, tab: Tab, results: &mut SnapshotResults, prepare: impl Fn(&Fake), setup: impl Fn(&mut Harness<'_, Alone>)) {
    for (language, words) in [(None, ""), (Some("es"), "_es")] {
        hd_core::language::set_for_this_thread(language);
        both_in(&format!("{name}{words}"), tab, results, &prepare, &setup);
    }
    hd_core::language::set_for_this_thread(None);
}

fn both_in(name: &str, tab: Tab, results: &mut SnapshotResults, prepare: &impl Fn(&Fake), setup: &impl Fn(&mut Harness<'_, Alone>)) {
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let fake = Fake::with(sample());
        prepare(&fake);
        let mut h = alone(&fake, 1, tab, theme);
        setup(&mut h);
        {
            let name = format!("download/{name}_{}_{suffix}", common::SYSTEM);
            h.snapshot(&name);
            common::check_controls(&h, &name);
            if !name.contains("hover") && !name.contains("menu") {
                common::assert_no_overlaps(&h, &name);
            }
            results.extend(h.take_snapshot_results());
        }
    }
}

#[test]
fn each_tab_is_pictured_in_light_and_dark() {
    let mut results = SnapshotResults::new();
    both("info", Tab::Info, &mut results, |_| {});
    both("connections", Tab::Connections, &mut results, |_| {});
    both("mirrors", Tab::Mirrors, &mut results, |h| {
        h.get_by_label("https://mirror.example.net/files/ubuntu-24.04-desktop-amd64.iso").click();
        h.run_steps(2);
    });
    both("options_set", Tab::Options, &mut results, |h| {
        h.get_by_label(&text("desktop.download.limitTo")).click();
        h.run_steps(2);
        h.get_by_label(&text("desktop.download.checksumValue")).click();
        h.run_steps(1);
        h.get_by_label(&text("desktop.download.checksumValue")).type_text(&"ab".repeat(32));
        h.run_steps(2);
        h.get_by_label(&text("desktop.download.limitTo")).focus();
        h.run_steps(2);
    });
    both("mirrors_hover", Tab::Mirrors, &mut results, |h| {
        h.get_by_label(&text_with("desktop.download.mainLink", &[("url", "https://example.org/files/ubuntu-24.04-desktop-amd64.iso")])).click();
        h.run_steps(2);
        h.get_by_role_and_label(Role::Button, &text("desktop.download.makeMain")).hover();
        h.run_steps(4);
    });
    both("options", Tab::Options, &mut results, |_| {});
    both_from("options_proxy", Tab::Options, &mut results, custom_proxy, |_| {});
    both("options_proxy_bad", Tab::Options, &mut results, |h| {
        pick_proxy(h, "connections.proxy.custom");
        h.get_by_label(&text("connections.proxy.address")).type_text("127.0.0.1:1080");
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
    });
    both("options_proxy_menu", Tab::Options, &mut results, |h| {
        h.get_by_role_and_label(Role::ComboBox, &text("connections.proxy")).click();
        h.run_steps(2);
        h.get_by_label(&text("desktop.download.checksum")).hover();
        h.run_steps(4);
    });
    both("options_proxy_menu_custom_hover", Tab::Options, &mut results, |h| {
        h.get_by_role_and_label(Role::ComboBox, &text("connections.proxy")).click();
        h.run_steps(2);
        h.get_by_label(&text("connections.proxy.custom")).hover();
        h.run_steps(4);
    });
    both_from("options_proxy_hover", Tab::Options, &mut results, custom_proxy, |h| {
        h.get_by_role_and_label(Role::ComboBox, &text("connections.proxy")).hover();
        h.run_steps(4);
    });
    both_from("options_proxy_address_hover", Tab::Options, &mut results, custom_proxy, |h| {
        h.get_by_label(&text("connections.proxy.address")).hover();
        h.run_steps(4);
    });
    both("options_proxy_menu_hover", Tab::Options, &mut results, |h| {
        h.get_by_role_and_label(Role::ComboBox, &text("connections.proxy")).click();
        h.run_steps(2);
        h.get_by_label(&text("connections.proxy.none")).hover();
        h.run_steps(4);
    });
    both_from(
        "reconnecting",
        Tab::Info,
        &mut results,
        |fake| {
            custom_proxy(fake);
            fake.0.lock().unwrap().reconnecting.insert(1);
        },
        |_| {},
    );
    // The longest headers: a long proxy host, and the system's proxy (longer in Spanish).
    both_from(
        "reconnecting_long",
        Tab::Info,
        &mut results,
        |fake| {
            fake.0.lock().unwrap().proxy.insert(1, hd_core::http::DownloadProxy::Custom("http://proxy.corp.example.com:3128".into()));
            fake.0.lock().unwrap().reconnecting.insert(1);
        },
        |_| {},
    );
    both_from("reconnecting_system", Tab::Info, &mut results, |fake| _ = fake.0.lock().unwrap().reconnecting.insert(1), |_| {});
    both_from(
        "connections_auto",
        Tab::Connections,
        &mut results,
        |fake| {
            // The sample's two connections: a third made it no faster.
            let next = hd_core::language::text_with("connections.ordinal.rd", &[("n", "3")]);
            let line = hd_core::language::text_with("connections.speedUp.stopped.other", &[("using", "2"), ("ceiling", "8"), ("next", &next)]);
            fake.0.lock().unwrap().speed_up.insert(1, line);
        },
        |h| {
            h.get_by_role_and_label(Role::Button, &text("desktop.download.addConnection")).hover();
            h.run_steps(4);
        },
    );
    both("hover_bar", Tab::Info, &mut results, |h| {
        h.get_by_label(&text("desktop.download.bar")).hover();
        h.run_steps(4);
    });
}

#[test]
fn info_shows_the_size_in_bytes_and_not_yet_finished() {
    let h = alone(&Fake::with(sample()), 1, Tab::Info, Theme::Light);
    h.get_by_label("5.9 GB (5,900,000,000 bytes)");
    h.get_by_label(&text("desktop.download.notYet"));
    h.get_by_label("https://example.org/files/ubuntu-24.04-desktop-amd64.iso");
    h.get_by_label("47%");
}

#[test]
fn pause_resume_and_the_connection_buttons_reach_the_engine() {
    let fake = Fake::with(sample());
    let mut h = alone(&fake, 1, Tab::Connections, Theme::Light);
    h.get_by_label("2 of 8 connections in use");
    h.get_by_role_and_label(Role::Button, &text("desktop.download.addConnection")).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, &text("desktop.download.removeConnection")).click();
    h.run_steps(2);
    assert_eq!(fake.calls(), ["set_connections 1 9", "set_connections 1 7"]);
    // The paused download: Resume.
    let mut h = alone(&fake, 3, Tab::Info, Theme::Light);
    h.get_by_role_and_label(Role::Button, &text("desktop.download.resume"));
    assert!(h.query_by_label(&text("desktop.download.pause")).is_none());
    h.get_by_role_and_label(Role::Button, &text("desktop.download.close")).click();
    h.run_steps(2);
}

#[test]
fn make_main_link_and_remove_are_dimmed_for_the_main_link_and_act_on_a_mirror() {
    let fake = Fake::with(sample());
    let mut h = alone(&fake, 1, Tab::Mirrors, Theme::Light);
    assert!(h.get_by_role_and_label(Role::Button, &text("desktop.download.makeMain")).accesskit_node().is_disabled(), "nothing selected");
    h.get_by_label(&text_with("desktop.download.mainLink", &[("url", "https://example.org/files/ubuntu-24.04-desktop-amd64.iso")])).click();
    h.run_steps(2);
    assert!(h.get_by_role_and_label(Role::Button, &text("desktop.download.makeMain")).accesskit_node().is_disabled(), "the main link");
    assert!(h.get_by_role_and_label(Role::Button, &text("desktop.download.remove")).accesskit_node().is_disabled());
    h.get_by_label("https://mirror.example.net/files/ubuntu-24.04-desktop-amd64.iso").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, &text("desktop.download.makeMain")).click();
    h.run_steps(2);
    h.get_by_label("Use https://old.example.com/files/ubuntu-24.04-desktop-amd64.iso").click();
    h.run_steps(2);
    assert_eq!(
        fake.calls(),
        [
            "make_main 1 https://mirror.example.net/files/ubuntu-24.04-desktop-amd64.iso",
            "set_source_enabled 1 https://old.example.com/files/ubuntu-24.04-desktop-amd64.iso true"
        ]
    );
}

#[test]
fn options_set_the_speed_limit_and_a_pasted_checksum_picks_its_kind() {
    let fake = Fake::with(sample());
    let mut h = alone(&fake, 1, Tab::Options, Theme::Light);
    h.get_by_label(&text("desktop.download.limitTo")).click();
    h.run_steps(2);
    h.get_by_label(&text("desktop.download.checksumValue")).click();
    h.run_steps(1);
    h.get_by_label(&text("desktop.download.checksumValue")).type_text(&"ab".repeat(32));
    h.run_steps(2);
    assert_eq!(fake.calls(), ["set_speed_limit 1 Some(500000)", "set_checksum 1 Some(\"SHA-256\")"]);
    h.get_by_label(&text("desktop.download.checksumNote"));
}

#[test]
fn a_double_click_on_an_unfinished_download_opens_its_window_once() {
    let fake = Fake::with(sample());
    let window = MainWindow::new(Box::new(fake.clone()), System::CURRENT).with_clipboard(|| None).with_clock(noon).with_home(Some("/Users/test".into()));
    let mut h = Harness::builder().with_size(vec2(1200.0, 700.0)).with_step_dt(0.05).with_context_setup(hdm_app::theme::install).build_ui_state(|ui, w: &mut MainWindow| w.draw(ui), window);
    h.run_steps(2);
    for _ in 0..2 {
        let row = h.get_by_label_contains("photos-2026.zip, ").rect().center();
        h.event(egui::Event::PointerMoved(row));
        for pressed in [true, false, true, false] {
            h.event(egui::Event::PointerButton { pos: row, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.run_steps(3);
    }
    assert_eq!(h.state().window_titles(), ["photos-2026.zip"]);
}

fn custom_proxy(fake: &Fake) {
    fake.0.lock().unwrap().proxy.insert(1, hd_core::http::DownloadProxy::Custom("socks5://127.0.0.1:1080".into()));
}

/// Opens the Proxy popup and picks one of its choices.
fn pick_proxy(h: &mut Harness<'_, Alone>, key: &str) {
    h.get_by_role_and_label(Role::ComboBox, &text("connections.proxy")).click();
    h.run_steps(2);
    h.get_by_label(&text(key)).click();
    h.run_steps(2);
}

#[test]
fn the_proxy_reaches_the_engine_only_as_an_address() {
    let fake = Fake::with(sample());
    let mut h = alone(&fake, 1, Tab::Options, Theme::Light);
    h.get_by_label(&text("connections.proxy.note"));
    pick_proxy(&mut h, "connections.proxy.none");
    assert_eq!(fake.calls(), ["set_proxy 1 None"]);
    // Custom with no address yet changes nothing; a wrong one turns red and keeps No proxy.
    pick_proxy(&mut h, "connections.proxy.custom");
    h.get_by_label(&text("connections.proxy.address")).type_text("proxy.example:8080");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    h.get_by_label(&text("connections.proxy.notAddress"));
    assert_eq!(fake.calls(), ["set_proxy 1 None"]);
    // Put right, Enter sets it and the note comes back.
    h.get_by_label(&text("connections.proxy.address")).focus();
    h.run_steps(1);
    for _ in 0.."proxy.example:8080".len() {
        h.key_press(egui::Key::Backspace);
    }
    h.get_by_label(&text("connections.proxy.address")).type_text("http://proxy.example:8080");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(fake.calls(), ["set_proxy 1 None", "set_proxy 1 Custom(\"http://proxy.example:8080\")"]);
    h.get_by_label(&text("connections.proxy.note"));
    assert!(h.query_by_label(&text("connections.proxy.notAddress")).is_none());
}

#[test]
fn a_download_reconnecting_through_its_proxy_says_so_in_its_header() {
    let fake = Fake::with(sample());
    custom_proxy(&fake);
    fake.0.lock().unwrap().reconnecting.insert(1);
    let h = alone(&fake, 1, Tab::Info, Theme::Light);
    h.get_by_label_contains(&hd_core::language::text_with("connections.reconnectThrough", &[("address", "127.0.0.1:1080")]));
}

#[test]
fn custom_left_empty_goes_back_to_the_downloads_proxy() {
    let fake = Fake::with(sample());
    let mut h = alone(&fake, 1, Tab::Options, Theme::Light);
    pick_proxy(&mut h, "connections.proxy.custom");
    // The field has the keys; clicking elsewhere with nothing typed leaves the download as it was, and says so.
    h.get_by_label(&text("desktop.download.checksumValue")).click();
    h.run_steps(3);
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
    assert!(h.query_by_label(&text("connections.proxy.address")).is_none(), "the field went with Custom");
    assert_eq!(h.get_by_role_and_label(Role::ComboBox, &text("connections.proxy")).accesskit_node().value().as_deref(), Some(text("connections.proxy.system").as_str()));
}

/// The Mirrors tab's State column shows "Different file" whole in each language, on each system's font: Linux's and
/// Windows' cut the Spanish "Archivo distinto" short (bugs.md, 2026-12-11).
#[test]
fn a_mirror_state_shows_whole_in_each_language() {
    for language in [None, Some("es")] {
        hd_core::language::set_for_this_thread(language);
        let fake = Fake::with(sample());
        let h = alone(&fake, 1, Tab::Mirrors, Theme::Light);
        let state = hd_core::transfer::SourceStatus::DifferentFile.text();
        let font = egui::TextStyle::Body.resolve(&h.ctx.global_style());
        let whole = h.ctx.fonts_mut(|f| f.layout_no_wrap(state.clone(), font, egui::Color32::WHITE).size().x);
        let node = h.get_by_label(&state);
        let rect = node.accesskit_node().bounding_box().expect("the state has a place");
        let shown = (rect.width() / f64::from(h.ctx.pixels_per_point())) as f32;
        assert!(shown >= whole - 0.5, "{state:?} is cut short: {shown:.1} pt of {whole:.1}");
    }
    hd_core::language::set_for_this_thread(None);
}
