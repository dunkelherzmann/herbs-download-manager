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
    let mut on_link = false;
    ui.vertical_centered(|ui| {
        ui.add_space(8.0);
        if let Some(icon) = widgets::app_icon(ui.ctx()) {
            ui.add(egui::Image::new(&icon).fit_to_exact_size(vec2(64.0, 64.0)));
        }
        ui.add_space(8.0);
        ui.label(theme::bold(RichText::new(t::ABOUT_NAME()).size(16.0)));
        let secondary = theme::of(ui).secondary;
        let (app, core) = versions();
        ui.label(RichText::new(fill(t::ABOUT_VERSION(), &[("version", &app), ("core", &core)])).color(secondary));
        ui.add_space(6.0);
        ui.add(egui::Label::new(t::ABOUT_WHAT()).wrap());
        ui.add_space(6.0);
        ui.label(RichText::new(t::ABOUT_BY()).color(secondary));
        let home = ui.hyperlink_to(t::ABOUT_LINK(), t::ABOUT_LINK_URL()).on_hover_text(t::ABOUT_LINK_HOVER());
        ui.add_space(6.0);
        ui.add(egui::Label::new(RichText::new(text("about.notice")).small().color(secondary)).wrap());
        let licence = ui.link(text("about.licence")).on_hover_text(LICENCE_HOVER);
        if licence.clicked() {
            let (top, held) = (top_id(ui.ctx()), held_id(ui.ctx()));
            // Space that opened Licence may still be held: its repeats mustn't then page the text.
            let space_down = ui.input(|i| i.key_down(egui::Key::Space));
            ui.data_mut(|d| {
                d.insert_temp(showing, true);
                d.insert_temp(top, true);
                d.insert_temp(held, space_down);
            });
        }
        on_link = home.has_focus() || licence.has_focus();
        ui.add_space(6.0);
        if widgets::default_button(ui, t::OK()).on_hover_text(t::ABOUT_OK_HOVER()).clicked() {
            action = Some(Action::Close);
        }
    });
    // Return is OK's, unless a link has the keyboard: then it opens that link, and only that.
    if !on_link && pressed_return(ui) {
        action = Some(Action::Close);
    }
    action
}

fn top_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique(("about licence top", ctx.viewport_id()))
}

/// Where Licence keeps its OK button's id, to tell OK's focus from a paragraph's.
fn ok_key(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique(("about licence ok", ctx.viewport_id()))
}

fn held_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique(("about licence space held", ctx.viewport_id()))
}

fn scrolled_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique(("about licence scrolled", ctx.viewport_id()))
}

/// How far down Licence's text is scrolled, in points (for the tests).
pub fn licence_scrolled(ctx: &egui::Context) -> f32 {
    let id = scrolled_id(ctx);
    ctx.data(|d| d.get_temp::<f32>(id).unwrap_or(0.0))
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
    let height = (ui.available_height() - button_room).max(60.0);
    // The keyboard scrolls it too: the arrows by a line, Page Up and Down by a screen, Home and End to the ends.
    let step = ui.text_style_height(&egui::TextStyle::Body) * 2.0;
    // Space pages down and Shift+Space up, as in a browser (Shift+Space first: Space alone would take it too).
    let page = height - step;
    let (none, shift) = (egui::Modifiers::NONE, egui::Modifiers::SHIFT);
    let keys = [
        (shift, egui::Key::Space, page),
        (none, egui::Key::Space, -page),
        (none, egui::Key::ArrowDown, -step),
        (none, egui::Key::ArrowUp, step),
        (none, egui::Key::PageDown, -page),
        (none, egui::Key::PageUp, page),
        (none, egui::Key::End, -1e6),
        (none, egui::Key::Home, 1e6),
    ];
    // Space is OK's own when it has the keyboard (Tab on OK): then it presses that, and scrolls nothing. Nor does the
    // Space held down from the press that opened Licence, until it is let go. A paragraph a screen reader focused
    // (egui's screen reader option) doesn't count: Space pages from there too.
    let ok_key = ok_key(ui.ctx());
    let ok_id = ui.data(|d| d.get_temp::<egui::Id>(ok_key));
    let focused = ok_id.is_some() && ui.memory(|m| m.focused()) == ok_id;
    let held = held_id(ui.ctx());
    let space_held = ui.data(|d| d.get_temp::<bool>(held).unwrap_or(false)) && ui.input(|i| i.key_down(egui::Key::Space));
    ui.data_mut(|d| d.insert_temp(held, space_held));
    if space_held {
        ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Space, .. })));
    }
    let delta: f32 = keys
        .iter()
        .filter(|(_, key, _)| !(focused && *key == egui::Key::Space))
        .filter(|(m, key, _)| ui.input_mut(|i| i.consume_key(*m, *key)))
        .map(|(_, _, d)| d)
        .sum();
    // Licence opens at the top each time, not where it was left.
    let top = top_id(ui.ctx());
    let mut area = egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]);
    if ui.data_mut(|d| d.remove_temp::<bool>(top)).unwrap_or(false) {
        area = area.vertical_scroll_offset(0.0);
    }
    let out = area.show(ui, |ui| {
        if delta != 0.0 {
            ui.scroll_with_delta_animation(vec2(0.0, delta), egui::style::ScrollAnimation::none());
        }
        // A label each, so the text can be selected and copied and a screen reader reads it paragraph by paragraph.
        let seen = ui.clip_rect();
        for (piece, gap) in pieces {
            let label = ui.add(egui::Label::new(piece).wrap().selectable(true));
            // The arrows scroll the text, not move the screen reader's focus from paragraph to paragraph.
            if label.has_focus() {
                let arrows = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
                ui.memory_mut(|m| m.set_focus_lock_filter(label.id, arrows));
            }
            // Its place for screen readers is the part in sight: one scrolled away doesn't lie under OK.
            let shown = label.rect.intersect(seen);
            let shown = if shown.is_positive() { shown } else { egui::Rect::from_min_size(seen.min, egui::Vec2::ZERO) };
            ui.ctx().accesskit_node_builder(label.id, |n| {
                n.set_bounds(egui::accesskit::Rect {
                    x0: shown.min.x.into(),
                    y0: shown.min.y.into(),
                    x1: shown.max.x.into(),
                    y1: shown.max.y.into(),
                });
            });
            ui.add_space(gap);
        }
    });
    let scrolled = scrolled_id(ui.ctx());
    ui.data_mut(|d| d.insert_temp(scrolled, out.state.clamped_offset().y));
    ui.add_space(8.0);
    widgets::bottom_row(ui, |ui| {
        let ok = widgets::default_button(ui, t::OK()).on_hover_text(BACK_HOVER);
        ui.data_mut(|d| d.insert_temp(ok_key, ok.id));
        if ok.clicked() {
            back = true;
        }
    });
    if pressed_return(ui) {
        back = true;
    }
    back
}

/// Return pressed this frame, not repeated: a held Return that opened Licence doesn't go straight back.
fn pressed_return(ui: &Ui) -> bool {
    ui.input_mut(|i| {
        let fresh = i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, repeat: false, .. }));
        i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) && fresh
    })
}
