//! Controls the windows share: the filled default button, the red one, a form's labels and its folder row, and the
//! row of buttons at the bottom right with Cancel first.

use std::path::{Path, PathBuf};

use egui::{Align, Button, Color32, Layout, Response, RichText, Ui, vec2};

use crate::theme;

pub const BUTTON_SIZE: egui::Vec2 = vec2(84.0, 28.0);

/// The button Return presses: filled with the accent colour.
pub fn default_button(ui: &mut Ui, label: &str) -> Response {
    ui.add(Button::new(RichText::new(label).color(Color32::WHITE)).fill(ui.visuals().selection.bg_fill).min_size(BUTTON_SIZE))
}

pub fn button(ui: &mut Ui, label: &str) -> Response {
    ui.add(Button::new(label).min_size(BUTTON_SIZE))
}

/// A form's label, at the right of its column ("Link:").
pub fn form_label(ui: &mut Ui, text: &str, width: f32) {
    ui.allocate_ui_with_layout(vec2(width, ui.spacing().interact_size.y), Layout::right_to_left(Align::Center), |ui| {
        ui.label(text);
    });
}

/// A form's label in the secondary colour, at the right of its column (the Download window's "Link:").
pub fn form_label_dim(ui: &mut Ui, text: &str, width: f32) {
    let color = theme::of(ui).secondary;
    form_label_in(ui, text, width, color);
}

/// A grid's label in a colour of its own, at the right of its column (the Download window's Options).
pub fn form_label_in(ui: &mut Ui, text: &str, width: f32, color: Color32) {
    ui.allocate_ui_with_layout(vec2(width, 18.0), Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_width(width);
        ui.label(RichText::new(text).color(color));
    });
}

/// Secondary text: hints, a size line, a summary.
pub fn dim(ui: &mut Ui, text: impl Into<String>) -> Response {
    let color = theme::of(ui).secondary;
    ui.add(egui::Label::new(RichText::new(text.into()).color(color)).wrap())
}

/// The folder as ~/… and Choose…, which asks the system's folder picker; true when another folder was chosen.
pub fn folder_row(ui: &mut Ui, folder: &mut PathBuf, hover: &str, choose_hover: &str, title: &str, choose: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(ui, choose).on_hover_text(choose_hover).clicked()
                && let Some(dir) = pick_folder(title, folder)
            {
                *folder = dir;
                changed = true;
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let text = crate::list::tilde(folder, crate::list::home().as_deref());
                ui.add(egui::Label::new(text).truncate()).on_hover_text(hover);
            });
        });
    });
    changed
}

/// The system's folder picker.
pub fn pick_folder(title: &str, start: &Path) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).set_directory(start).pick_folder()
}

/// Laid out from the right, so the first is at the left: Cancel first, the default last.
pub fn bottom_row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), add);
}

/// How an alert's button looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Plain,
    /// Return presses it: filled with the accent.
    Default,
    /// It loses something: red words.
    Danger,
}

/// The app's icon, as a texture made once.
pub fn app_icon(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique("hdm app icon");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let icon = eframe::icon_data::from_png_bytes(crate::ICON_PNG).ok()?;
    let image = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    let texture = ctx.load_texture("hdm-icon", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}

/// An alert near the top of its window (design/desktop/dialogs.png): the app's icon, the bold question, its
/// explanation, `extra` (a field, a tick), then the buttons side by side and centred, the first at the left. Return
/// presses `default`; Esc answers `cancel` when there is one. The arrow keys move the keys along the row, starting
/// from `default`, and Return or Space presses the button that has them. Returns the button pressed.
#[allow(clippy::too_many_arguments)]
pub fn alert(
    ctx: &egui::Context,
    heading: &str,
    body: &str,
    buttons: &[(&str, &str, Style)],
    default: usize,
    cancel: Option<usize>,
    extra: impl FnOnce(&mut Ui),
) -> Option<usize> {
    alert_sized(ctx, heading, body, buttons, default, cancel, 360.0, extra)
}

/// As `alert`, at least `min_width` wide (the crash notice's report reads best unwrapped).
#[allow(clippy::too_many_arguments)]
pub fn alert_sized(
    ctx: &egui::Context,
    heading: &str,
    body: &str,
    buttons: &[(&str, &str, Style)],
    default: usize,
    cancel: Option<usize>,
    min_width: f32,
    extra: impl FnOnce(&mut Ui),
) -> Option<usize> {
    alert_placed(ctx, heading, body, buttons, default, cancel, min_width, 40.0, extra)
}

/// As `alert`, `top` points below the window's top: a small window with no header (Software Update) has its alert
/// just under the title bar, covering the icon behind it.
pub fn alert_at(ctx: &egui::Context, top: f32, heading: &str, body: &str, buttons: &[(&str, &str, Style)], default: usize, cancel: Option<usize>) -> Option<usize> {
    alert_placed(ctx, heading, body, buttons, default, cancel, 360.0, top, |_| {})
}

#[allow(clippy::too_many_arguments)]
fn alert_placed(
    ctx: &egui::Context,
    heading: &str,
    body: &str,
    buttons: &[(&str, &str, Style)],
    default: usize,
    cancel: Option<usize>,
    min_width: f32,
    top: f32,
    extra: impl FnOnce(&mut Ui),
) -> Option<usize> {
    let id = egui::Id::unique("hdm-alert");
    let mut answer = None;
    let modal = egui::Modal::new(id)
        .area(egui::Modal::default_area(id).anchor(egui::Align2::CENTER_TOP, vec2(0.0, top)))
        .frame(egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::symmetric(20, 18)))
        .show(ctx, |ui| {
            // As wide as its buttons need, at least `min_width`, before anything is centred on it.
            let spacing = ui.spacing().item_spacing.x;
            let widths: Vec<f32> = buttons
                .iter()
                .map(|(label, _, _)| {
                    let galley = ui.painter().layout_no_wrap(label.to_string(), egui::TextStyle::Button.resolve(ui.style()), Color32::WHITE);
                    (galley.size().x + 2.0 * ui.spacing().button_padding.x).max(BUTTON_SIZE.x)
                })
                .collect();
            let total: f32 = widths.iter().sum::<f32>() + spacing * (buttons.len().saturating_sub(1)) as f32;
            ui.set_width(total.max(min_width));
            let mut default_id = None;
            ui.vertical_centered(|ui| {
                if let Some(icon) = app_icon(ui.ctx()) {
                    ui.add(egui::Image::new(&icon).fit_to_exact_size(vec2(48.0, 48.0)));
                    ui.add_space(6.0);
                }
                ui.add(egui::Label::new(theme::bold(RichText::new(heading).size(14.5))).wrap());
                if !body.is_empty() {
                    ui.add_space(2.0);
                    let color = theme::of(ui).secondary;
                    ui.add(egui::Label::new(RichText::new(body).color(color)).wrap());
                }
                ui.add_space(8.0);
                extra(ui);
                ui.add_space(8.0);
                // Centred: measured above, then laid out from the middle.
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                    for (i, (label, hover, style)) in buttons.iter().enumerate() {
                        let r = match style {
                            Style::Default => default_button(ui, label),
                            Style::Danger => {
                                let red = theme::of(ui).danger;
                                ui.scope(|ui| {
                                    theme::red_words_button(ui.visuals_mut(), red);
                                    ui.add(Button::new(RichText::new(*label).color(red)).min_size(BUTTON_SIZE))
                                })
                                .inner
                            }
                            Style::Plain => button(ui, label),
                        };
                        let r = if hover.is_empty() { r } else { r.on_hover_text(crate::text::keyed(hover)) };
                        if i == default {
                            default_id = Some(r.id);
                        }
                        if r.clicked() {
                            answer = Some(i);
                        }
                    }
                });
            });
            // An arrow while nothing in the alert has the keys puts them on its default button, and egui then moves
            // them from there along the row, the same arrow first (nothing had them when it opened, so the arrows did
            // nothing: 2026-12-06). A field of its own that has them (a note's) keeps its arrows.
            let arrows = [egui::Key::ArrowLeft, egui::Key::ArrowRight, egui::Key::ArrowUp, egui::Key::ArrowDown];
            if let Some(id) = default_id
                && ui.input(|i| i.modifiers.is_none() && arrows.iter().any(|k| i.key_pressed(*k)))
            {
                let layer = ui.layer_id();
                let ctx = ui.ctx();
                let inside = ctx.memory(|m| m.focused()).and_then(|f| ctx.read_response(f)).is_some_and(|r| r.layer_id == layer);
                if !inside {
                    ctx.memory_mut(|m| m.request_focus(id));
                }
            }
            if answer.is_none() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                answer = Some(default);
            }
        });
    if answer.is_none() && modal.should_close() {
        answer = cancel;
    }
    answer
}

/// A text field with its border, and the accent ring while it has the keys (egui draws none in light mode).
pub fn field(ui: &mut Ui, edit: egui::TextEdit<'_>, name: &str) -> Response {
    field_in(ui, edit.margin(vec2(6.0, 5.0)), name)
}

/// A search field: `field` with a magnifier at its right end, its text kept clear of it.
pub fn search_field(ui: &mut Ui, edit: egui::TextEdit<'_>, name: &str) -> Response {
    let r = field_in(ui, edit.margin(egui::Margin { left: 6, right: 26, top: 5, bottom: 5 }), name);
    let glyph = egui::Rect::from_center_size(egui::pos2(r.rect.right() - 14.0, r.rect.center().y), vec2(16.0, 16.0));
    crate::icons::paint(ui.painter(), glyph, 14.0, crate::icons::Icon::Search, theme::of(ui).secondary);
    r
}

fn field_in(ui: &mut Ui, edit: egui::TextEdit<'_>, name: &str) -> Response {
    let r = ui.add(edit);
    // Its accessible name, read out by VoiceOver, Orca and Narrator.
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, name.trim_end_matches(':')));
    let (color, width) = if r.has_focus() { (focus_ring(ui.visuals()), 2.0) } else { (theme::of(ui).separator, 1.0) };
    ui.painter().rect_stroke(r.rect, 6.0, egui::Stroke::new(width, color), egui::StrokeKind::Inside);
    r
}

/// A focused field's 2 pt ring: the accent in light mode; in dark mode the system's lighter accent (its link colour:
/// Windows #99ebff, GNOME #78aeed, Mac #419cff), as the accent itself is under 3:1 on a dark field (Windows' #005fb8
/// on #2d2d2d is 2.6:1). A field under the pointer stays as it is.
fn focus_ring(v: &egui::Visuals) -> Color32 {
    if v.dark_mode { v.hyperlink_color } else { v.selection.bg_fill }
}

/// One row of a form: its label at the right of a column `width` wide, then what `add` draws.
pub fn form_row<R>(ui: &mut Ui, label: &str, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(width, ui.spacing().interact_size.y + 4.0), Layout::right_to_left(Align::Center), |ui| {
            ui.label(label);
        });
        add(ui)
    })
    .inner
}

/// A tick box as the Mac draws one: filled with the accent and a white tick when on, an outlined box when off.
pub struct Tick<'a> {
    on: &'a mut bool,
    label: String,
    /// Some of what it stands for is ticked (a folder of a torrent's files): drawn with a dash.
    partly: bool,
}

impl<'a> Tick<'a> {
    pub fn new(on: &'a mut bool, label: impl Into<String>) -> Tick<'a> {
        Tick { on, label: label.into(), partly: false }
    }

    /// A box that stands for several (a folder of files): with a dash while only some of them are ticked.
    pub fn partly(mut self, partly: bool) -> Tick<'a> {
        self.partly = partly;
        self
    }
}

impl egui::Widget for Tick<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let side = 15.0;
        let galley = (!self.label.is_empty()).then(|| {
            egui::WidgetText::from(self.label.as_str()).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button)
        });
        let text_size = galley.as_ref().map_or(egui::Vec2::ZERO, |g| g.size() + vec2(6.0, 0.0));
        let size = vec2(side + text_size.x, ui.spacing().interact_size.y.min(22.0).max(text_size.y));
        let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
        if response.clicked() {
            *self.on = !*self.on;
            response.mark_changed();
        }
        let on = *self.on;
        let label = self.label.clone();
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), on, label.clone()));
        if ui.is_rect_visible(rect) {
            let dark = ui.visuals().dark_mode;
            let p = theme::of(ui);
            let tick_box = egui::Rect::from_center_size(egui::pos2(rect.left() + side / 2.0, rect.center().y), vec2(side, side));
            let painter = ui.painter();
            if self.partly && !on {
                painter.rect_filled(tick_box, 4.0, theme::accent(dark));
                let c = tick_box.center();
                painter.line_segment([c + vec2(-3.5, 0.0), c + vec2(3.5, 0.0)], egui::Stroke::new(1.8, Color32::WHITE));
            } else if on {
                painter.rect_filled(tick_box, 4.0, theme::accent(dark));
                let c = tick_box.center();
                painter.line(vec![c + vec2(-4.0, 0.2), c + vec2(-1.2, 3.2), c + vec2(4.0, -3.4)], egui::Stroke::new(1.8, Color32::WHITE));
            } else {
                let fill = ui.visuals().text_edit_bg_color.unwrap_or(p.content);
                painter.rect_filled(tick_box, 4.0, fill);
                let edge = if dark { Color32::from_gray(0x6a) } else { Color32::from_gray(0xb4) };
                painter.rect_stroke(tick_box, 4.0, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
            }
            if response.hovered() && ui.is_enabled() {
                painter.rect_filled(tick_box, 4.0, if dark { Color32::from_white_alpha(18) } else { Color32::from_black_alpha(10) });
            }
            if let Some(g) = galley {
                let color = ui.style().interact(&response).text_color();
                let color = if ui.is_enabled() { ui.visuals().text_color() } else { color };
                painter.galley(egui::pos2(tick_box.right() + 6.0, rect.center().y - g.size().y / 2.0), g, color);
            }
        }
        response
    }
}

/// A pop-up menu's mark: the Mac's small chevron, not egui's filled triangle (design/desktop/settings.png).
pub fn chevron(ui: &Ui, rect: egui::Rect, visuals: &egui::style::WidgetVisuals, _open: bool) {
    crate::icons::paint(ui.painter(), rect, 12.0, crate::icons::Icon::ChevronDown, visuals.fg_stroke.color);
}

/// A column title's sort mark, as Finder's: A to Z points up, Z to A down.
pub fn sort_mark(ui: &mut Ui, ascending: bool, color: Color32) {
    let (mark, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
    // The same chevron either way, turned round: up for A to Z, down for newest or Z to A.
    let icon = if ascending { crate::icons::Icon::ChevronUp } else { crate::icons::Icon::ChevronDown };
    crate::icons::paint(ui.painter(), mark, 10.0, icon, color);
}

/// A list's frame, filling `height`, with no lines down the list inside it (each title gets its own, `title_lines`).
pub fn framed(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) {
    let p = theme::of(ui);
    // On the list colour, as the main list is, so the rows' stripes show against it on every system.
    egui::Frame::new().fill(p.content).stroke(egui::Stroke::new(1.0, p.separator)).corner_radius(6).inner_margin(egui::Margin::symmetric(4, 1)).show(ui, |ui| {
        ui.set_min_size(vec2(ui.available_width(), height - 2.0));
        ui.set_max_height(height - 2.0);
        ui.visuals_mut().widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
        add(ui);
    });
}

/// Readies a `framed` list of `rows` rows of 24 under a title row: its stripes reach the frame's line, never over it
/// (the frame's margin is 4 by 1), with no fade at the bottom. Returns whether it must scroll (and keep room for the
/// bar): only when its rows don't all fit, so otherwise the stripes run to the frame.
pub fn list_room(ui: &mut Ui, rows: usize) -> bool {
    ui.set_clip_rect(ui.max_rect().expand2(vec2(4.0, 1.0)).intersect(ui.clip_rect()));
    ui.spacing_mut().scroll.fade.strength = 0.0;
    let spacing = ui.spacing().item_spacing.y;
    (rows + 1) as f32 * (24.0 + spacing) - spacing > ui.available_height() + 0.5
}

/// A short line between titles where the columns meet, and one under the title row across the list.
pub fn title_lines(ui: &Ui, left: f32, widths: &[f32], band: egui::Rect, from: usize) {
    let stroke = egui::Stroke::new(1.0, theme::of(ui).separator);
    let spacing = ui.spacing().item_spacing.x;
    let mut x = left - spacing / 2.0;
    for (i, w) in widths.iter().take(widths.len().saturating_sub(1)).enumerate() {
        x += w + spacing;
        if i + 1 >= from {
            ui.painter().line_segment([egui::pos2(x, band.top() + 5.0), egui::pos2(x, band.bottom() - 5.0)], stroke);
        }
    }
    if band.is_positive() {
        let full = ui.max_rect();
        ui.painter().line_segment([egui::pos2(full.left() - 4.0, band.bottom()), egui::pos2(full.right() + 4.0, band.bottom())], stroke);
    }
}


/// A menu item's hover text beside the menu (to its right, or its left where there's no room), so it never covers the
/// menu's other choices; also the item's accessible description, as `on_hover_text` makes it.
pub fn hover_beside(response: Response, text: &str) -> Response {
    hover_at(response, text, egui::RectAlign::RIGHT_START, &[egui::RectAlign::LEFT_START], 180.0)
}

/// A field's hover text under the field, or beside it where the window ends below it (a settings page's last row), so it
/// never covers the controls above it; over it only when there's room for neither. Also its accessible description.
pub fn hover_below(response: Response, text: &str) -> Response {
    let screen = response.ctx.content_rect();
    if screen.bottom() - response.rect.bottom() >= 60.0 {
        hover_at(response, text, egui::RectAlign::BOTTOM_START, &[egui::RectAlign::TOP_START], 180.0)
    } else if screen.right() - response.rect.right() >= 140.0 {
        hover_at(response, text, egui::RectAlign::RIGHT_START, &[], 100.0)
    } else {
        hover_at(response, text, egui::RectAlign::TOP_START, &[], 180.0)
    }
}

fn hover_at(response: Response, text: &str, align: egui::RectAlign, otherwise: &'static [egui::RectAlign], narrowest: f32) -> Response {
    if response.ctx.has_accesskit_node(response.id) {
        response.ctx.accesskit_node_builder(response.id, |node| {
            if node.description().is_none() {
                node.set_description(text);
            }
        });
    }
    // Beside: as wide as the room on the right allows (past the menu's frame, the gap and the tooltip's own margins),
    // down to the narrowest that still reads well; with less room it goes on the left. Below: as wide as the room from
    // the field's left edge.
    let screen = response.ctx.content_rect();
    let wide = response.ctx.global_style().spacing.tooltip_width;
    let beside = align == egui::RectAlign::RIGHT_START;
    let room = if beside {
        let right = screen.right() - response.rect.right() - 32.0;
        if otherwise.is_empty() { right } else { right.max(response.rect.left() - screen.left() - 32.0) }
    } else {
        screen.right() - response.rect.left() - 20.0
    };
    let width = room.clamp(narrowest, wide);
    let mut tip = egui::Tooltip::for_enabled(&response).width(width);
    tip.popup = tip.popup.align(align).align_alternatives(otherwise).gap(if beside && !otherwise.is_empty() { 12.0 } else { 4.0 });
    tip.show(|ui| {
        ui.set_max_width(width);
        ui.add(egui::Label::new(text));
    });
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG's contrast ratio of two opaque colours.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let luminance = |c: Color32| {
            let channel = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
        };
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// The focused field's ring stands out 3:1 (WCAG 1.4.11) from the field it rings and from what is around it, in
    /// both modes, with this system's colours; in dark mode it is the lighter accent, not the selection's.
    #[test]
    fn focus_ring_keeps_three_to_one() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
            let v = ctx.style_of(theme).visuals.clone();
            let ring = focus_ring(&v);
            assert_eq!(ring, if dark { v.hyperlink_color } else { v.selection.bg_fill });
            let field = v.text_edit_bg_color.expect("fields have their own fill");
            for (what, behind) in [("field", field), ("window", v.panel_fill), ("sheet", v.window_fill)] {
                let c = contrast(ring, behind);
                assert!(c >= 3.0, "focus ring on the {what} ({theme:?}): {c:.2}:1");
            }
        }
    }
}
