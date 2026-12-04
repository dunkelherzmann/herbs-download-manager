//! Settings (§ Settings, design/desktop/settings.png): pictured in light and dark, and each change saved in the
//! engine's settings at once, with no OK.

mod common;

use egui::accesskit::Role;
use egui::Theme;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotResults};
use hd_core::manager::Manager;
use hd_core::settings::WhenFileExists;
use hdm_app::text::settings as t;
use hdm_app::windows::Action;
use hdm_app::windows::settings::SettingsWindow;

/// The window on its own, as its viewport draws it, keeping what it last asked of the main window.
struct Alone {
    window: SettingsWindow,
    asked: Option<Action>,
}

impl eframe::App for Alone {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let fill = hdm_app::theme::of(ui).content;
        egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            if let Some(a) = self.window.ui(ui) {
                self.asked = Some(a);
            }
        });
    }
}

/// An engine on a scratch folder, its downloads going to a fixed folder so the picture reads the same everywhere.
fn manager(name: &str) -> Manager {
    let root = std::env::temp_dir().join(format!("hdm-app-settings-{name}"));
    let _ = std::fs::remove_dir_all(&root);
    let manager = Manager::open(&root.join("data")).unwrap();
    hdm_app::list::set_home_for_this_thread(Some("/Users/test".into()));
    let mut s = manager.settings();
    s.save_to = Some("/Users/test/Downloads".into());
    manager.set_settings(s);
    manager
}

fn alone(manager: &Manager, theme: Theme) -> Harness<'static, Alone> {
    let window = SettingsWindow::new(manager.clone(), std::env::temp_dir().join("hdm-app-settings-ext"));
    let builder = Harness::builder()
        .with_size(hdm_app::windows::settings::SIZE)
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_os(egui::os::OperatingSystem::Mac)
        .with_step_dt(0.25)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install);
    #[cfg(target_os = "macos")]
    let builder = builder.wgpu();
    let mut h = builder.build_eframe(|_| Alone { window, asked: None });
    h.run_steps(3);
    h
}

fn both(name: &str, results: &mut SnapshotResults, setup: impl Fn(&mut Harness<'_, Alone>)) {
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let m = manager(&format!("{name}-{suffix}"));
        let mut h = alone(&m, theme);
        setup(&mut h);
        #[cfg(target_os = "macos")]
        {
            let name = format!("settings/{name}_{}_{suffix}", common::SYSTEM);
            h.snapshot(&name);
            common::write_controls(&h, &name);
            if !name.contains("hover") {
                common::assert_no_overlaps(&h, &name);
            }
            results.extend(h.take_snapshot_results());
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (&mut h, suffix, &results);
    }
}

#[test]
fn settings_are_pictured_in_light_and_dark() {
    let mut results = SnapshotResults::new();
    both("settings", &mut results, |_| {});
    both("hover_clipboard", &mut results, |h| {
        h.get_by_label(t::WATCH_CLIPBOARD).hover();
        h.run_steps(4);
    });
}

#[test]
fn every_group_and_row_is_there_with_its_hover_text() {
    let m = manager("rows");
    let h = alone(&m, Theme::Light);
    for heading in [t::DOWNLOADS, t::CONNECTIONS, t::SCHEDULER, t::STREAMS, t::SIGNINS_BROWSER] {
        h.get_by_label(heading);
    }
    for label in [t::SAVE_TO, t::WHEN_EXISTS, t::PER_DOWNLOAD, t::PER_SERVER, t::AT_ONCE, t::SPEED_LIMIT, t::RETRIES, t::SERVER_LIMITS, t::ON, t::WHEN_DONE, t::QUALITY, t::SOUND, t::SUBTITLES, t::SIGNINS, t::EXTENSION] {
        h.get_by_label(label);
    }
    h.get_by_label("~/Downloads");
    h.get_by_label(t::SIGNINS_NONE);
    for day in t::DAYS {
        h.get_by_label(day);
    }
}

#[test]
fn a_tick_is_saved_at_once() {
    let m = manager("tick");
    let before = m.settings().notify_when_finished;
    let mut h = alone(&m, Theme::Light);
    h.get_by_label(t::NOTIFY).click();
    h.run_steps(2);
    assert_eq!(m.settings().notify_when_finished, !before);
    h.get_by_label(t::WATCH_CLIPBOARD).click();
    h.run_steps(2);
    assert!(m.settings().watch_clipboard);
}

#[test]
fn keep_both_is_chosen_from_its_menu() {
    let m = manager("exists");
    let mut h = alone(&m, Theme::Light);
    h.get_by_role_and_label(Role::ComboBox, "When a file exists").click();
    h.run_steps(2);
    h.get_by_label(t::EXISTS_KEEP_BOTH).click();
    h.run_steps(2);
    assert_eq!(m.settings().when_file_exists, WhenFileExists::KeepBoth);
}

#[test]
fn limit_to_saves_500_kb_a_second_and_untick_takes_it_away() {
    let m = manager("limit");
    let mut h = alone(&m, Theme::Light);
    assert!(h.get_by_label(t::LIMIT_FIELD).accesskit_node().is_disabled(), "dimmed until ticked");
    h.get_by_label(t::LIMIT_TO).click();
    h.run_steps(2);
    assert_eq!(m.settings().speed_limit, Some(500_000));
    h.get_by_label(t::LIMIT_TO).click();
    h.run_steps(2);
    assert_eq!(m.settings().speed_limit, None);
}

#[test]
fn a_start_time_is_saved_once_ticked_and_typed() {
    let m = manager("start");
    let mut h = alone(&m, Theme::Light);
    h.get_by_label(t::START_AT).click();
    h.run_steps(2);
    assert_eq!(m.settings().schedule.start, Some(60), "the 01:00 shown");
    let field = h.get_by_label(t::START_TIME);
    field.click();
    h.run_steps(1);
    // Select all, then type over it.
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run_steps(1);
    h.get_by_label(t::START_TIME).type_text("02:30");
    h.run_steps(2);
    assert_eq!(m.settings().schedule.start, Some(150));
}

#[test]
fn forget_is_dimmed_with_no_server_limits() {
    let m = manager("forget");
    let h = alone(&m, Theme::Light);
    assert!(h.get_by_role_and_label(Role::Button, t::FORGET).accesskit_node().is_disabled());
    h.get_by_label("No server has limited connections");
}

#[test]
fn manage_asks_for_the_sign_ins_window() {
    let m = manager("manage");
    let mut h = alone(&m, Theme::Light);
    h.get_by_role_and_label(Role::Button, t::MANAGE).click();
    h.run_steps(2);
    assert!(matches!(h.state().asked, Some(Action::SignIns)));
}
