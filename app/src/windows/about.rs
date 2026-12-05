//! About (design/desktop/about.png, layout.md "About"): its own small window with the icon, the name, the version,
//! what the app is, who made it, the project's address as a link, and OK.

use egui::{RichText, Ui, vec2};

use super::Action;
use crate::text::{fill, main_window as t};
use crate::{theme, widgets};

pub const SIZE: egui::Vec2 = vec2(440.0, 300.0);

thread_local! {
    static VERSIONS: std::cell::RefCell<Option<(String, String)>> = const { std::cell::RefCell::new(None) };
}

/// Pictures show these versions, not the build's, which change with every commit.
pub fn set_versions_for_this_thread(app: &str, core: &str) {
    VERSIONS.with(|v| *v.borrow_mut() = Some((app.to_string(), core.to_string())));
}

fn versions() -> (String, String) {
    VERSIONS.with(|v| v.borrow().clone()).unwrap_or_else(|| (crate::VERSION.to_string(), hd_core::version().to_string()))
}

pub fn ui(ui: &mut Ui) -> Option<Action> {
    let mut action = None;
    ui.vertical_centered(|ui| {
        ui.add_space(8.0);
        if let Some(icon) = widgets::app_icon(ui.ctx()) {
            ui.add(egui::Image::new(&icon).fit_to_exact_size(vec2(64.0, 64.0)));
        }
        ui.add_space(8.0);
        ui.label(theme::bold(RichText::new(t::ABOUT_NAME).size(16.0)));
        let secondary = theme::of(ui).secondary;
        let (app, core) = versions();
        ui.label(RichText::new(fill(t::ABOUT_VERSION, &[("version", &app), ("core", &core)])).color(secondary));
        ui.add_space(6.0);
        ui.add(egui::Label::new(t::ABOUT_WHAT).wrap());
        ui.add_space(6.0);
        ui.label(RichText::new(t::ABOUT_BY).color(secondary));
        ui.hyperlink_to(t::ABOUT_LINK, t::ABOUT_LINK_URL).on_hover_text(t::ABOUT_LINK_HOVER);
        ui.add_space(6.0);
        if widgets::default_button(ui, t::OK).on_hover_text(t::ABOUT_OK_HOVER).clicked() {
            action = Some(Action::Close);
        }
    });
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
        action = Some(Action::Close);
    }
    action
}
