//! Settings ▸ Categories (Part I §21, S31 and S32; design/desktop/gd3-features, settings-categories*.png): S31's
//! checkbox, the categories in the sidebar's order with + and −, and the chosen one's name, folder, file types and
//! websites. Each change is kept at once; a file type another category has, or text that isn't a type or a site,
//! turns its field red and isn't kept until fixed.

use egui::{RichText, Ui, vec2};
use hd_core::categories::{Categories, Category, Id};

use super::{SettingsWindow, heading, row, t};
use crate::icons::{self, Icon};
use crate::text::{fill, text};
use crate::{theme, widgets};

/// The list's box, and the details' label column.
/// Wide enough for "Other: stays in ~/Downloads" on one line in Linux's and Windows' wider fonts.
const LIST_WIDTH: f32 = 200.0;
const LIST_HEIGHT: f32 = 236.0;
const DETAIL_LABEL: f32 = 78.0;
/// The details' fields run to the page's right edge (the mockup's), at least this wide.
const FIELD_WIDTH: f32 = 300.0;

/// How wide the details' fields are: what is left of the page after their labels.
fn field_width(ui: &Ui) -> f32 {
    (ui.available_width() - DETAIL_LABEL - ui.spacing().item_spacing.x).max(FIELD_WIDTH)
}

/// The folder's path, then Choose… at the right end, its edge on the fields' edge however long the path.
fn folder_row(ui: &mut Ui, width: f32, path: impl FnOnce(&mut Ui), choose: impl FnOnce(&mut Ui)) {
    let size = vec2(width, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        choose(ui);
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), path);
    });
}

/// File types or Websites: a box that wraps its words onto more lines rather than cut them, each typed Return a
/// space.
fn words_edit<'a>(words: &'a mut String, width: f32) -> egui::TextEdit<'a> {
    egui::TextEdit::multiline(words).desired_width(width).desired_rows(1)
}

/// One help (or problem) line under a field, as far under each.
fn line_under(ui: &mut Ui, words: &str, color: egui::Color32) {
    // At the row's top: a centred one-line help sat lower under its field than a two-line one.
    ui.horizontal_top(|ui| {
        ui.add_space(DETAIL_LABEL + ui.spacing().item_spacing.x);
        ui.add(egui::Label::new(RichText::new(words).size(11.0).color(color)).wrap());
    });
}

/// What the page keeps while it shows: the category chosen, a new one being named, and the chosen one's fields as
/// typed (kept in the settings once they're right).
#[derive(Default)]
pub struct CategoriesPage {
    pub chosen: Option<Id>,
    /// + pressed: the new one's name being typed in the list, and whether its field was focused yet.
    naming: Option<(String, bool)>,
    fields: Option<Fields>,
}

/// The chosen category's fields as typed.
struct Fields {
    id: Id,
    name: String,
    types: String,
    sites: String,
}

impl Fields {
    fn of(c: &Category) -> Fields {
        Fields { id: c.id(), name: c.name(), types: c.types.join(" "), sites: c.sites.join(" ") }
    }
}

/// Why typed file types can't be kept: one isn't a type, or another category has some ("mp3 and m4a are in Music
/// too: a file type belongs to one category").
fn types_problem(categories: &Categories, index: usize, typed: &str) -> Option<String> {
    let types = hd_core::settings::file_types(typed);
    if types.iter().any(|t| !hd_core::settings::is_file_type(t)) {
        return Some(t::NOT_A_TYPE().to_string());
    }
    let taken = categories.taken(index, &types);
    let (_, other) = taken.first()?;
    let names: Vec<String> = taken.iter().filter(|(_, o)| o == other).map(|(t, _)| t.clone()).collect();
    let list = match names.as_slice() {
        [one] => one.clone(),
        [rest @ .., last] => fill(&text("desktop.main.category.and"), &[("list", &rest.join(", ")), ("last", last)]),
        [] => return None,
    };
    Some(crate::text::plural("desktop.settings.categories.taken", names.len() as u64, &[("types", &list), ("other", other)]))
}

/// Typed websites as kept, or `None` when one isn't a site.
fn sites_of(typed: &str) -> Option<Vec<String>> {
    let words: Vec<&str> = typed.split([' ', ',', ';', '\t', '\n']).filter(|w| !w.trim().is_empty()).collect();
    words.iter().all(|w| super::is_site(w)).then(|| words.iter().map(|w| hd_core::categories::site(w)).collect())
}

/// While a new category is named in the list: what it will be (its name, its folder named after it), its fields
/// dimmed until the name is kept.
fn naming_details(ui: &mut Ui, typed: &str, save_to: &std::path::Path) {
    let p = theme::of(ui);
    let name = if typed.is_empty() { text("desktop.settings.categories.newName") } else { typed.to_string() };
    let wait = fill(&text("desktop.settings.categories.nameFirst"), &[("name", &name)]);
    let width = field_width(ui);
    let help = |ui: &mut Ui, words: &str| line_under(ui, words, p.secondary);
    let field = |ui: &mut Ui, key: &str, shown: &str, hint: Option<String>| {
        ui.horizontal(|ui| {
            widgets::form_label_dim(ui, &text(key), DETAIL_LABEL);
            let mut shown = shown.to_string();
            let mut edit = if key == "desktop.settings.categories.name" {
                egui::TextEdit::singleline(&mut shown).desired_width(width)
            } else {
                words_edit(&mut shown, width)
            };
            if let Some(hint) = hint {
                edit = edit.hint_text(hint);
            }
            ui.add_enabled_ui(false, |ui| widgets::field(ui, edit, &text(key))).inner.on_disabled_hover_text(&wait);
        });
    };
    field(ui, "desktop.settings.categories.name", typed, None);
    ui.horizontal(|ui| {
        widgets::form_label_dim(ui, &text("desktop.settings.categories.folder"), DETAIL_LABEL);
        let folder = if typed.is_empty() { save_to.to_path_buf() } else { Category::own(typed).folder(save_to) };
        let folder = crate::list::tilde(&folder, crate::list::home().as_deref());
        folder_row(
            ui,
            width,
            |ui| {
                ui.add(egui::Label::new(RichText::new(folder).color(p.secondary)).truncate());
            },
            |ui| {
                ui.add_enabled(false, egui::Button::new(t::CHOOSE()).min_size(widgets::BUTTON_SIZE)).on_disabled_hover_text(&wait);
            },
        );
    });
    field(ui, "desktop.settings.categories.types", "", Some(text("desktop.settings.categories.types.none")));
    help(ui, &text("desktop.settings.categories.types.help"));
    field(ui, "desktop.settings.categories.sites", "", None);
    help(ui, &text("desktop.settings.categories.sites.help"));
}

impl SettingsWindow {
    /// Edit Category… in the sidebar's menu: this page with the category chosen.
    pub fn choose_category(&mut self, id: &Id) {
        self.page = super::Page::Categories;
        self.categories.chosen = Some(id.clone());
        self.categories.naming = None;
    }

    /// New Category… in the sidebar's menu: this page with a new one being named in the list.
    pub fn new_category(&mut self) {
        self.page = super::Page::Categories;
        self.categories.naming = Some((String::new(), false));
    }

    pub(super) fn categories_page(&mut self, ui: &mut Ui) {
        let p = theme::of(ui);
        let save_to = crate::save_folder(self.manager());
        let home = crate::list::home();
        let tilde = |path: &std::path::Path| crate::list::tilde(path, home.as_deref());
        // S31.
        row(ui, t::CATEGORIES_FOLDERS(), |ui| {
            ui.vertical(|ui| {
                let music = self.s.categories.list.first().map(|c| tilde(&c.folder(&save_to))).unwrap_or_default();
                let hover = fill(&text("desktop.settings.categories.move.hover"), &[("music", &music)]);
                ui.add(widgets::Tick::new(&mut self.s.categories.move_finished, &text("desktop.settings.categories.move"))).on_hover_text(hover);
                let help = fill(&text("desktop.settings.categories.move.help"), &[("folder", &tilde(&save_to))]);
                ui.label(RichText::new(help).size(11.0).color(p.secondary));
            });
        });
        heading(ui, &text("desktop.settings.categories.heading"));
        let chosen = self.settle_chosen().0;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| self.category_list(ui, &chosen, &save_to));
            ui.add_space(14.0);
            // Again after the list: its + and − change the list and the choice in this frame.
            let index = self.settle_chosen().1;
            match self.categories.naming.as_ref().map(|(typed, _)| typed.trim().to_string()) {
                Some(typed) => ui.vertical(|ui| naming_details(ui, &typed, &save_to)),
                None => ui.vertical(|ui| self.category_details(ui, index, &save_to)),
            };
        });
        ui.add_space(6.0);
        ui.add(egui::Label::new(RichText::new(text("desktop.settings.categories.order")).size(11.0).color(p.secondary)).wrap());
    }

    /// The chosen one, what was chosen if it's still there, else the first, with its place in the list; its fields
    /// as typed start from it when it changed.
    fn settle_chosen(&mut self) -> (Id, usize) {
        let ids = self.s.categories.ids();
        let chosen = self.categories.chosen.clone().filter(|c| ids.contains(c) && *c != Id::Other).unwrap_or_else(|| ids[0].clone());
        self.categories.chosen = Some(chosen.clone());
        let index = self.s.categories.list.iter().position(|c| c.id() == chosen).unwrap_or(0);
        if self.categories.fields.as_ref().is_none_or(|f| f.id != chosen) {
            self.categories.fields = Some(Fields::of(&self.s.categories.list[index]));
        }
        (chosen, index)
    }

    /// The list in the sidebar's order, a new one named in place, "Other: stays in ~/Downloads" at its foot; + and −
    /// under it (P9).
    fn category_list(&mut self, ui: &mut Ui, chosen: &Id, save_to: &std::path::Path) {
        let p = theme::of(ui);
        let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
        let list = self.s.categories.list.clone();
        let mut pick: Option<Id> = None;
        let mut named: Option<Option<String>> = None;
        egui::Frame::new().stroke(stroke).fill(p.content).corner_radius(4).inner_margin(egui::Margin::same(3)).show(ui, |ui| {
            ui.set_width(LIST_WIDTH);
            ui.set_height(LIST_HEIGHT);
            egui::ScrollArea::vertical().id_salt("categories").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for c in &list {
                    let id = c.id();
                    let on = *chosen == id && self.categories.naming.is_none();
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), egui::Sense::click());
                    if on {
                        ui.painter().rect_filled(rect, 3.0, ui.visuals().selection.bg_fill);
                    }
                    let color = if on { ui.visuals().selection.stroke.color } else { ui.visuals().text_color() };
                    let icon = if c.builtin.is_some() { Icon::of_kind(c.builtin.map(|b| b.kind()).unwrap_or(hd_core::format::FileKind::Other)) } else { Icon::Tag };
                    let glyph = egui::Rect::from_min_size(rect.left_top() + vec2(4.0, 3.0), vec2(16.0, 16.0));
                    icons::paint(ui.painter(), glyph, 14.0, icon, if on { color } else { p.secondary });
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    let name = c.name();
                    ui.painter().text(rect.left_center() + vec2(26.0, 0.0), egui::Align2::LEFT_CENTER, &name, font, color);
                    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, on, &name));
                    if response.clicked() {
                        pick = Some(id);
                    }
                }
                if let Some((typed, focused)) = self.categories.naming.as_mut() {
                    let taken = list.iter().any(|c| c.name().to_lowercase() == typed.trim().to_lowercase());
                    let mut edit = egui::TextEdit::singleline(typed).desired_width(f32::INFINITY);
                    if taken {
                        edit = edit.text_color(p.danger);
                    }
                    let field = widgets::field(ui, edit, &text("desktop.settings.categories.newName"));
                    if !*focused {
                        field.request_focus();
                        *focused = true;
                    }
                    if taken {
                        ui.painter().rect_stroke(field.rect, 6.0, egui::Stroke::new(2.0, p.danger), egui::StrokeKind::Inside);
                        let why = fill(&text("desktop.settings.categories.nameTaken"), &[("name", typed.trim())]);
                        ui.add(egui::Label::new(RichText::new(why).size(11.0).color(p.danger)).wrap());
                    }
                    if field.lost_focus() {
                        let name = typed.trim().to_string();
                        // Escape, or clicked away from an empty one, drops it; a name in use waits to be fixed.
                        if name.is_empty() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            named = Some(None);
                        } else if !taken {
                            named = Some(Some(name));
                        } else {
                            *focused = false;
                        }
                    }
                }
                let other = fill(&text("desktop.settings.categories.otherFoot"), &[("folder", &crate::list::tilde(save_to, crate::list::home().as_deref()))]);
                ui.add_space(4.0);
                // Wrapped, not cut: Linux's and Windows' fonts are wider than the Mac's.
                egui::Frame::new().inner_margin(egui::Margin { left: 4, ..Default::default() }).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(other).color(p.secondary)).wrap());
                });
            });
        });
        if let Some(id) = pick {
            self.categories.chosen = Some(id);
            self.categories.naming = None;
        }
        if let Some(name) = named {
            self.categories.naming = None;
            if let Some(name) = name {
                self.s.categories.list.push(Category::own(&name));
                self.s.categories = std::mem::take(&mut self.s.categories).tidied();
                self.categories.chosen = Some(Id::Own(name));
            }
        }
        let folder = crate::list::tilde(save_to, crate::list::home().as_deref());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let small = vec2(26.0, 22.0);
            let add = ui.add_enabled(self.categories.naming.is_none(), egui::Button::new("+").min_size(small));
            add.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text("desktop.settings.categories.add")));
            if add.on_hover_text(fill(&text("desktop.settings.categories.add.hover"), &[("folder", &folder)])).clicked() {
                self.new_category();
            }
            let own = matches!(chosen, Id::Own(_)) && self.categories.naming.is_none();
            let hover = if own {
                fill(&text("desktop.settings.categories.remove.hover"), &[("name", &chosen.name())])
            } else {
                text("desktop.settings.categories.remove.builtIn")
            };
            let remove = ui.add_enabled(own, egui::Button::new("−").min_size(small));
            remove.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, own, text("desktop.settings.categories.remove")));
            // Removed without a question: no file moves (P9).
            if remove.on_hover_text(&hover).on_disabled_hover_text(&hover).clicked() {
                self.s.categories.list.retain(|c| c.id() != *chosen);
                self.categories.chosen = None;
                self.categories.fields = None;
            }
        });
    }

    /// The chosen category's Name, Folder, File types and Websites, each with its help line (P10, P11).
    fn category_details(&mut self, ui: &mut Ui, index: usize, save_to: &std::path::Path) {
        let p = theme::of(ui);
        let width = field_width(ui);
        let help = |ui: &mut Ui, words: &str| line_under(ui, words, p.secondary);
        let label = |ui: &mut Ui, words: &str, dim: bool| {
            if dim {
                widgets::form_label_dim(ui, words, DETAIL_LABEL);
            } else {
                widgets::form_label(ui, words, DETAIL_LABEL);
            }
        };
        let categories = self.s.categories.clone();
        let c = categories.list[index].clone();
        let name = c.name();
        let Some(fields) = self.categories.fields.as_mut() else { return };
        // Name: a built-in one's follows the language.
        let mut renamed: Option<String> = None;
        ui.horizontal(|ui| {
            label(ui, &text("desktop.settings.categories.name"), false);
            let builtin = c.builtin.is_some();
            let taken = !builtin
                && fields.name.trim().to_lowercase() != c.name.to_lowercase()
                && categories.list.iter().any(|o| o.name().to_lowercase() == fields.name.trim().to_lowercase());
            let red = taken || fields.name.trim().is_empty();
            let mut edit = egui::TextEdit::singleline(&mut fields.name).desired_width(width);
            if red {
                edit = edit.text_color(p.danger);
            }
            let hover = text(if builtin { "desktop.settings.categories.name.builtIn" } else { "desktop.settings.categories.name.hover" });
            let field = ui
                .add_enabled_ui(!builtin, |ui| widgets::field(ui, edit, &text("desktop.settings.categories.name")))
                .inner
                .on_hover_text(&hover)
                .on_disabled_hover_text(&hover);
            if field.lost_focus() && !taken && !fields.name.trim().is_empty() && fields.name.trim() != c.name {
                renamed = Some(fields.name.trim().to_string());
            }
            if taken {
                ui.label(RichText::new(fill(&text("desktop.settings.categories.nameTaken"), &[("name", fields.name.trim())])).size(11.0).color(p.danger));
            }
        });
        // Folder, dimmed while S31 is off.
        let off = !categories.move_finished;
        let mut folder_chosen: Option<std::path::PathBuf> = None;
        ui.horizontal(|ui| {
            label(ui, &text("desktop.settings.categories.folder"), off);
            let folder = c.folder(save_to);
            let shown = crate::list::tilde(&folder, crate::list::home().as_deref());
            let color = if off { p.secondary } else { ui.visuals().text_color() };
            let hover = if off { text("desktop.settings.categories.choose.off") } else { fill(&text("desktop.settings.categories.choose.hover"), &[("name", &name)]) };
            folder_row(
                ui,
                width,
                |ui| {
                    ui.add(egui::Label::new(RichText::new(&shown).color(color)).truncate())
                        .on_hover_text(fill(&text("desktop.settings.categories.folder.hover"), &[("name", &name), ("folder", &shown)]));
                },
                |ui| {
                    let choose = ui.add_enabled(!off, egui::Button::new(t::CHOOSE()).min_size(widgets::BUTTON_SIZE));
                    if choose.on_hover_text(&hover).on_disabled_hover_text(&hover).clicked()
                        && let Some(dir) = widgets::pick_folder(&fill(&text("desktop.settings.categories.choose.title"), &[("name", &name)]), &folder)
                    {
                        folder_chosen = Some(dir);
                    }
                },
            );
        });
        // File types: one category each.
        let problem = types_problem(&categories, index, &fields.types);
        let mut types: Option<Vec<String>> = None;
        ui.horizontal(|ui| {
            label(ui, &text("desktop.settings.categories.types"), false);
            let mut edit = words_edit(&mut fields.types, width).hint_text(text("desktop.settings.categories.types.none"));
            if problem.is_some() {
                edit = edit.text_color(p.danger);
            }
            let field = widgets::field(ui, edit, &text("desktop.settings.categories.types"))
                .on_hover_text(fill(&text("desktop.settings.categories.types.hover"), &[("name", &name)]));
            if problem.is_some() {
                ui.painter().rect_stroke(field.rect, 6.0, egui::Stroke::new(2.0, p.danger), egui::StrokeKind::Inside);
            }
            if field.changed() {
                fields.types = fields.types.replace('\n', " ");
            }
            // Judged as typed now: the keystroke that fixes a red field is kept too.
            if field.changed() && types_problem(&categories, index, &fields.types).is_none() {
                types = Some(hd_core::settings::file_types(&fields.types));
            }
        });
        match &problem {
            Some(why) => line_under(ui, why, p.danger),
            None => help(ui, &text("desktop.settings.categories.types.help")),
        }
        // Websites.
        let sites = sites_of(&fields.sites);
        let mut kept_sites: Option<Vec<String>> = None;
        ui.horizontal(|ui| {
            label(ui, &text("desktop.settings.categories.sites"), false);
            let mut edit = words_edit(&mut fields.sites, width);
            if sites.is_none() {
                edit = edit.text_color(p.danger);
            }
            let hover = if c.sites.is_empty() {
                fill(&text("desktop.settings.categories.sites.hoverNone"), &[("name", &name)])
            } else {
                fill(&text("desktop.settings.categories.sites.hover"), &[("name", &name), ("sites", &c.sites.join(" "))])
            };
            let field = widgets::field(ui, edit, &text("desktop.settings.categories.sites")).on_hover_text(hover);
            if sites.is_none() {
                ui.painter().rect_stroke(field.rect, 6.0, egui::Stroke::new(2.0, p.danger), egui::StrokeKind::Inside);
            }
            if field.changed() {
                fields.sites = fields.sites.replace('\n', " ");
                kept_sites = sites_of(&fields.sites);
            }
        });
        match sites {
            None => line_under(ui, t::NOT_A_SITE(), p.danger),
            Some(_) => help(ui, &text("desktop.settings.categories.sites.help")),
        }
        let list = &mut self.s.categories.list;
        if let Some(t) = types {
            list[index].types = t;
        }
        if let Some(s) = kept_sites {
            list[index].sites = s;
        }
        if let Some(dir) = folder_chosen {
            list[index].folder = Some(dir.display().to_string());
        }
        if let Some(new) = renamed {
            list[index].name = new.clone();
            self.s.categories = std::mem::take(&mut self.s.categories).tidied();
            self.categories.chosen = Some(Id::Own(new));
            self.categories.fields = None;
        }
    }
}
