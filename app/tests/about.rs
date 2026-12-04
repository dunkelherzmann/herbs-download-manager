//! About (design/desktop/about.png): its own small window, pictured in light and dark.

mod common;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotResults};
use hdm_app::text::main_window as t;

struct Alone(Option<hdm_app::windows::Action>);

impl eframe::App for Alone {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let fill = hdm_app::theme::of(ui).content;
        egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            if let Some(a) = hdm_app::windows::about::ui(ui) {
                self.0 = Some(a);
            }
        });
    }
}

fn alone(theme: Theme) -> Harness<'static, Alone> {
    let builder = Harness::builder()
        .with_size(hdm_app::windows::about::SIZE)
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_os(egui::os::OperatingSystem::Mac)
        .with_step_dt(0.25)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install);
    #[cfg(target_os = "macos")]
    let builder = builder.wgpu();
    let mut h = builder.build_eframe(|_| Alone(None));
    h.run_steps(3);
    h
}

#[test]
fn about_is_pictured_in_light_and_dark_and_ok_closes_it() {
    let mut results = SnapshotResults::new();
    let real = alone(Theme::Light);
    real.get_by_label_contains(hdm_app::VERSION);
    hdm_app::windows::about::set_versions_for_this_thread("0.1.42", "0.1.42");
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut h = alone(theme);
        #[cfg(target_os = "macos")]
        {
            let name = format!("about/about_{}_{suffix}", common::SYSTEM);
            h.snapshot(&name);
            common::write_controls(&h, &name);
            common::assert_no_overlaps(&h, &name);
            results.extend(h.take_snapshot_results());
        }
        h.get_by_label(t::ABOUT_NAME);
        h.get_by_label(t::ABOUT_LINK);
        h.get_by_label_contains("0.1.42");
        h.get_by_role_and_label(Role::Button, t::OK).click();
        h.run_steps(2);
        assert!(matches!(h.state().0, Some(hdm_app::windows::Action::Close)));
        let _ = suffix;
    }
}
