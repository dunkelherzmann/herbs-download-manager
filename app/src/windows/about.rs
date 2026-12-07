//! About (design/desktop/about.png, layout.md "About"): its own small window with the icon, the name, the version,
//! what the app is, who made it, the project's address as a link, the short "as is" notice with a Licence link, and
//! OK. Licence shows, in the same window, the full notice in the app's language and then `LICENSE` word for word in
//! English, as Android's About does (enhancements.md, "An 'as is' notice"); its OK goes back to About.

use egui::{RichText, Ui, vec2};
use hd_core::language::text;

use super::Action;
use crate::text::{fill, main_window as t};
use crate::{theme, widgets};

pub const SIZE: egui::Vec2 = vec2(440.0, 364.0);

const LICENCE_HOVER: &str = "Show the full notice and the MIT licence";
const BACK_HOVER: &str = "Go back to About";
/// The repository's `LICENSE`, shown word for word.
const LICENSE: &str = include_str!("../../../LICENSE");

/// `LICENSE`'s paragraphs are wrapped at 80 columns for a terminal: joined again, so the window wraps them to its width.
pub fn licence_paragraphs() -> Vec<String> {
    LICENSE
        .trim()
        .split("\n\n")
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|p| !p.is_empty())
        .collect()
}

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
    // Each opening of About is a new viewport, so it opens at About again.
    let showing = egui::Id::unique(("about licence", ui.ctx().viewport_id()));
    if ui.data(|d| d.get_temp::<bool>(showing).unwrap_or(false)) {
        if licence(ui) {
            ui.data_mut(|d| d.insert_temp(showing, false));
        }
        return None;
    }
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
        ui.add(egui::Label::new(RichText::new(text("about.notice")).small().color(secondary)).wrap());
        if ui.link(text("about.licence")).on_hover_text(LICENCE_HOVER).clicked() {
            ui.data_mut(|d| d.insert_temp(showing, true));
        }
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

/// The Licence view; true when it goes back to About (OK or Return). Esc closes the window, as everywhere.
fn licence(ui: &mut Ui) -> bool {
    let mut back = false;
    ui.label(theme::bold(RichText::new(text("about.licence")).size(16.0)));
    ui.add_space(6.0);
    // OK sits 20 pt above the bottom, as far as from the sides.
    let button_room = widgets::BUTTON_SIZE.y + 20.0;
    let secondary = theme::of(ui).secondary;
    let mut pieces = vec![
        (RichText::new(text("about.licence.notice")), 10.0),
        (theme::bold(RichText::new(text("about.licence.mit"))), 4.0),
    ];
    pieces.extend(licence_paragraphs().into_iter().map(|p| (RichText::new(p).small().color(secondary), 4.0)));
    let whole = pieces.iter().map(|(t, _)| t.text()).collect::<Vec<_>>().join("\n\n");
    // Painted, not one label each: a label scrolled out of sight keeps its whole place, which lies under OK.
    let out = egui::ScrollArea::vertical().max_height((ui.available_height() - button_room).max(60.0)).auto_shrink([false, true]).show(ui, |ui| {
        let width = ui.available_width();
        for (piece, gap) in pieces {
            let galley = egui::WidgetText::from(piece).into_galley(ui, Some(egui::TextWrapMode::Wrap), width, egui::TextStyle::Body);
            let (rect, _) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
            ui.painter().galley(rect.min, galley, ui.visuals().text_color());
            ui.add_space(gap);
        }
    });
    // One label for screen readers and the tests: the whole text, where it is seen.
    ui.interact(out.inner_rect, egui::Id::unique(("about licence text", ui.ctx().viewport_id())), egui::Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &whole));
    ui.add_space(8.0);
    widgets::bottom_row(ui, |ui| {
        if widgets::default_button(ui, t::OK).on_hover_text(BACK_HOVER).clicked() {
            back = true;
        }
    });
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
        back = true;
    }
    back
}
