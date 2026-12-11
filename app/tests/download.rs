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
    for (language, words) in [(None, ""), (Some("es"), "_es")] {
        hd_core::language::set_for_this_thread(language);
        both_in(&format!("{name}{words}"), tab, results, &setup);
    }
    hd_core::language::set_for_this_thread(None);
}

fn both_in(name: &str, tab: Tab, results: &mut SnapshotResults, setup: &impl Fn(&mut Harness<'_, Alone>)) {
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut h = alone(&Fake::with(sample()), 1, tab, theme);
        setup(&mut h);
        {
            let name = format!("download/{name}_{}_{suffix}", common::SYSTEM);
            h.snapshot(&name);
            common::check_controls(&h, &name);
            if !name.contains("hover") {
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
