//! Sign-ins (design/desktop/sign-ins.png, layout.md "Settings and Sign-ins"): Add… · Edit… · Delete at the left,
//! Lock / Unlock… · Create / Change Administrator Password… at the right; the list (Site, User name, Password hidden,
//! Cookies and referer, Stored); the line on how they're kept. Double-click edits. Ported from SignIns.swift and
//! linux/src/signins.rs: the same alerts, one at a time, each asked inside this window.

use egui::{Align, Button, Layout, RichText, Sense, Ui, vec2};
use egui_extras::{Column, TableBuilder};
use hd_core::manager::Manager;
use hd_core::vault::{Listed, SignIn, State};

use super::Action;
use crate::text::{fill, sign_ins as t};
use crate::widgets::{self, Style};
use crate::theme;

/// Tall enough for the Add and Edit sheets over it, and the status line's two lines under the list.
pub const SIZE: egui::Vec2 = vec2(680.0, 470.0);
/// The width of the form's labels, right-aligned beside their fields.
const FORM_LABEL: f32 = 76.0;

/// What follows once a protection is chosen or the sign-ins are unlocked.
#[derive(Clone, Debug, PartialEq)]
pub enum Then {
    Nothing,
    /// Add (None) or Edit.
    Form(Option<Listed>),
    /// Downloads waiting for a sign-in try again.
    Resume,
}

/// The alert this window is asking, one at a time, as the Mac's sheets.
#[derive(Clone, Debug, PartialEq)]
pub enum Sheet {
    Form { existing: Option<Listed>, site: String, user: String, password: String, cookies: String, referer: String, message: Option<String> },
    Delete(String),
    Setup(Then),
    Plain(Then),
    Password { modifying: bool, current: String, new: String, confirm: String, message: Option<String>, then: Then },
    Remove(Then),
    Unlock { message: Option<String>, field: String, then: Then },
    Tell(String),
}

pub struct SignInsWindow {
    manager: Manager,
    pub rows: Vec<Listed>,
    pub selected: Option<String>,
    pub sheet: Option<Sheet>,
    /// The list's order by site, A to Z unless its title was clicked.
    pub ascending: bool,
}

impl SignInsWindow {
    pub fn new(manager: Manager) -> SignInsWindow {
        let rows = manager.vault().list();
        SignInsWindow { manager, rows, selected: None, sheet: None, ascending: true }
    }

    fn reload(&mut self) {
        self.rows = self.manager.vault().list();
        if let Some(s) = &self.selected
            && !self.rows.iter().any(|r| &r.site == s)
        {
            self.selected = None;
        }
    }

    fn chosen(&self) -> Option<&Listed> {
        self.selected.as_ref().and_then(|s| self.rows.iter().find(|r| &r.site == s))
    }

    /// Add or Edit, once the sign-ins can be saved: asks for a protection first, or to unlock them.
    pub fn form(&mut self, existing: Option<Listed>) {
        let then = Then::Form(existing.clone());
        self.sheet = Some(match self.manager.vault().state() {
            State::NotChosen => Sheet::Setup(then),
            State::Locked => Sheet::Unlock { message: None, field: String::new(), then },
            State::Plain | State::Unlocked => form_sheet(existing, None),
        });
    }

    fn then(&mut self, then: Then) {
        self.reload();
        match then {
            Then::Nothing => self.sheet = None,
            Then::Form(existing) => {
                // An edited row comes back with its password now that it can be read.
                let existing = existing.and_then(|e| self.rows.iter().find(|r| r.site == e.site).cloned());
                self.sheet = Some(form_sheet(existing, None));
            }
            Then::Resume => {
                self.manager.resume(&self.manager.waiting_for_login(""));
                self.sheet = None;
            }
        }
    }

    fn lock_or_unlock(&mut self) {
        let vault = self.manager.vault();
        if vault.state() == State::Unlocked {
            vault.lock();
            self.reload();
        } else {
            self.sheet = Some(Sheet::Unlock { message: None, field: String::new(), then: Then::Resume });
        }
    }

    fn administrator_password(&mut self) {
        let state = self.manager.vault().state();
        self.sheet = Some(if state == State::NotChosen {
            Sheet::Setup(Then::Nothing)
        } else {
            let modifying = matches!(state, State::Locked | State::Unlocked);
            Sheet::Password { modifying, current: String::new(), new: String::new(), confirm: String::new(), message: None, then: Then::Nothing }
        });
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Action> {
        let state = self.manager.vault().state();
        let chosen = self.chosen().cloned();
        ui.horizontal(|ui| {
            if widgets::button(ui, t::ADD).on_hover_text(t::ADD_HOVER).clicked() {
                self.form(None);
            }
            let can_edit = chosen.is_some();
            let edit = ui.add_enabled(can_edit, Button::new(t::EDIT).min_size(widgets::BUTTON_SIZE));
            if edit.on_hover_text(t::EDIT_HOVER).on_disabled_hover_text(fill(t::DIMMED, &[("hover", t::EDIT_HOVER), ("why", t::NONE_SELECTED)])).clicked() {
                self.form(chosen.clone());
            }
            let delete = ui.add_enabled(chosen.is_some(), Button::new(t::DELETE).min_size(widgets::BUTTON_SIZE));
            if delete.on_hover_text(t::DELETE_HOVER).on_disabled_hover_text(fill(t::DIMMED, &[("hover", t::DELETE_HOVER), ("why", t::NONE_SELECTED)])).clicked()
                && let Some(c) = &chosen
            {
                self.sheet = Some(Sheet::Delete(c.site.clone()));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let protected = matches!(state, State::Locked | State::Unlocked);
                let admin = if protected { t::CHANGE_PASSWORD } else { t::CREATE_PASSWORD };
                // As wide as the longer label, so Lock/Unlock… stays put whichever label shows.
                let font = egui::TextStyle::Button.resolve(ui.style());
                let longest = [t::CHANGE_PASSWORD, t::CREATE_PASSWORD]
                    .map(|l| ui.fonts_mut(|f| f.layout_no_wrap(l.into(), font.clone(), egui::Color32::WHITE).size().x))
                    .into_iter()
                    .fold(0.0, f32::max);
                let width = longest + 2.0 * ui.spacing().button_padding.x;
                let size = egui::vec2(width.max(widgets::BUTTON_SIZE.x), widgets::BUTTON_SIZE.y);
                if ui.add(Button::new(admin).min_size(size)).on_hover_text(if protected { t::PASSWORD_HOVER } else { t::CREATE_HOVER }).clicked() {
                    self.administrator_password();
                }
                let lock = ui.add_enabled(protected, Button::new(if state == State::Unlocked { t::LOCK } else { t::UNLOCK }).min_size(widgets::BUTTON_SIZE));
                let hover = if state == State::Unlocked { t::LOCK_HOVER } else { t::UNLOCK_HOVER };
                if lock.on_hover_text(hover).on_disabled_hover_text(fill(t::DIMMED, &[("hover", hover), ("why", t::NO_PASSWORD_WHY)])).clicked() {
                    self.lock_or_unlock();
                }
            });
        });
        ui.add_space(10.0);
        let p = theme::of(ui);
        let height = ui.available_height() - 56.0;
        let mut clicked: Option<(String, bool)> = None;
        let mut sort_clicked = false;
        widgets::framed(ui, height, |ui| {
            let v = ui.visuals_mut();
            v.selection.bg_fill = v.selection.bg_fill.gamma_multiply(if v.dark_mode { 0.45 } else { 0.22 });
            v.selection.stroke = egui::Stroke::new(1.0, v.text_color());
            ui.style_mut().interaction.selectable_labels = false;
            let left = ui.cursor().left();
            let mut band = egui::Rect::NOTHING;
            let mut drawn = Vec::new();
            TableBuilder::new(ui)
                .id_salt("sign-ins")
                .striped(false)
                .auto_shrink(false)
                .sense(Sense::click())
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::initial(160.0).at_least(80.0).clip(true))
                .column(Column::initial(130.0).at_least(60.0).clip(true))
                .column(Column::initial(80.0).at_least(60.0).clip(true))
                .column(Column::initial(140.0).at_least(80.0).clip(true))
                .column(Column::remainder().at_least(70.0).clip(true))
                .header(26.0, |mut h| {
                    for title in [t::SITE, t::USER, t::PASSWORD, t::EXTRA, t::STORED] {
                        h.col(|ui| {
                            band = band.union(ui.max_rect());
                            ui.add_space(4.0);
                            if title == t::SITE {
                                // The list is in the sites' order; clicking the title turns it round.
                                let r = ui.label(RichText::new(title).color(p.secondary));
                                widgets::sort_mark(ui, self.ascending, p.secondary);
                                let whole = ui.interact(ui.max_rect(), ui.scope_id().with("sort-by-site"), Sense::click());
                                if r.union(whole).on_hover_text(t::SORT_HOVER).clicked() {
                                    sort_clicked = true;
                                }
                            } else {
                                ui.label(RichText::new(title).color(p.secondary));
                            }
                        });
                    }
                })
                .body(|body| {
                    drawn = body.widths().to_vec();
                    let count = self.rows.len();
                    body.rows(26.0, count, |mut row| {
                        let i = if self.ascending { row.index() } else { count - 1 - row.index() };
                        let r = &self.rows[i];
                        row.set_selected(self.selected.as_deref() == Some(r.site.as_str()));
                        // The row as read aloud spans its cells exactly: egui_extras' own row response grows past
                        // them in a left-to-right cell (each cell's minimum width is counted from after its text).
                        let mut span = egui::Rect::NOTHING;
                        let last = cells(r).len() - 1;
                        for (c, text) in cells(r).into_iter().enumerate() {
                            row.col(|ui| {
                                span = span.union(ui.max_rect());
                                ui.add_space(4.0);
                                ui.add(egui::Label::new(text).truncate());
                                if c == last {
                                    let node = ui.interact(span, ui.scope_id().with(("row", &r.site)), Sense::hover());
                                    node.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Row, true, &r.site));
                                }
                            });
                        }
                        let response = row.response();
                        if response.clicked() {
                            clicked = Some((r.site.clone(), false));
                        }
                        if response.double_clicked() {
                            clicked = Some((r.site.clone(), true));
                        }
                        response.on_hover_text(t::ROW_HOVER);
                    });
                });
            widgets::title_lines(ui, left, &drawn, band, 1);
        });
        if sort_clicked {
            self.ascending = !self.ascending;
        }
        if let Some((site, double)) = clicked {
            self.selected = Some(site.clone());
            if double {
                let existing = self.rows.iter().find(|r| r.site == site).cloned();
                self.form(existing);
            }
        }
        ui.add_space(8.0);
        let status = match state {
            State::NotChosen => t::STATUS_NOT_CHOSEN,
            State::Plain => t::STATUS_PLAIN,
            State::Locked => t::STATUS_LOCKED,
            State::Unlocked => t::STATUS_UNLOCKED,
        };
        widgets::dim(ui, status);
        self.sheets(ui.ctx());
        None
    }

    /// The alert being asked, if any, and what its answer does.
    fn sheets(&mut self, ctx: &egui::Context) {
        let Some(sheet) = self.sheet.take() else { return };
        let vault = self.manager.vault();
        let mut next = Some(sheet.clone());
        match sheet {
            Sheet::Form { existing, mut site, mut user, mut password, mut cookies, mut referer, message } => {
                let heading = match &existing {
                    None => t::ADD_HEADING.to_string(),
                    Some(e) => fill(t::EDIT_HEADING, &[("site", &e.site)]),
                };
                let body = message.clone().unwrap_or_else(|| t::FORM_BODY.into());
                let answer = widgets::alert(ctx, &heading, &body, &[(t::CANCEL, "", Style::Plain), (t::SAVE, "", Style::Default)], 1, Some(0), |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    // Each field keeps a label beside it: a placeholder alone is gone once the field has text.
                    let color = ui.visuals().text_color();
                    for (value, label, name, hover, secret) in [
                        (&mut site, t::LABEL_SITE, t::FIELD_SITE, t::FIELD_SITE_HOVER, false),
                        (&mut user, t::LABEL_USER, t::FIELD_USER, t::FIELD_USER_HOVER, false),
                        (&mut password, t::LABEL_PASSWORD, t::FIELD_PASSWORD, t::FIELD_PASSWORD_HOVER, true),
                        (&mut cookies, t::LABEL_COOKIES, t::FIELD_COOKIES, t::FIELD_COOKIES_HOVER, false),
                        (&mut referer, t::LABEL_REFERER, t::FIELD_REFERER, t::FIELD_REFERER_HOVER, false),
                    ] {
                        ui.horizontal(|ui| {
                            widgets::form_label_in(ui, label, FORM_LABEL, color);
                            let edit = egui::TextEdit::singleline(value).hint_text(name).password(secret).desired_width(f32::INFINITY);
                            widgets::field(ui, edit, name).on_hover_text(hover);
                        });
                    }
                });
                next = Some(Sheet::Form { existing: existing.clone(), site: site.clone(), user: user.clone(), password: password.clone(), cookies: cookies.clone(), referer: referer.clone(), message });
                match answer {
                    Some(0) => next = None,
                    Some(_) => {
                        let new_site = hd_core::vault::site_of(&site);
                        if let Some(old) = &existing
                            && old.site != new_site
                        {
                            let _ = vault.delete(&old.site);
                        }
                        match vault.save_sign_in(SignIn { site, user, password, cookies, referer }) {
                            Ok(()) => {
                                self.manager.resume(&self.manager.waiting_for_login(&new_site));
                                self.selected = Some(new_site);
                                next = None;
                            }
                            Err(m) => {
                                if let Some(Sheet::Form { message, .. }) = &mut next {
                                    *message = Some(m);
                                }
                            }
                        }
                    }
                    None => {}
                }
            }
            Sheet::Delete(site) => {
                let heading = fill(t::DELETE_HEADING, &[("site", &site)]);
                match widgets::alert(ctx, &heading, t::DELETE_BODY, &[(t::CANCEL, "", Style::Default), (t::DELETE, "", Style::Danger)], 0, Some(0), |_| {}) {
                    Some(1) => {
                        next = match vault.delete(&site) {
                            Ok(()) => None,
                            Err(e) => Some(Sheet::Tell(e)),
                        }
                    }
                    Some(_) => next = None,
                    None => {}
                }
            }
            Sheet::Setup(then) => {
                let buttons = [(t::NOT_NOW, "", Style::Plain), (t::STORE_PLAIN, "", Style::Plain), (t::CREATE_PASSWORD, "", Style::Default)];
                match widgets::alert(ctx, t::SETUP_HEADING, t::SETUP_BODY, &buttons, 2, Some(0), |_| {}) {
                    Some(0) => next = None,
                    // The risky choice is never one click away.
                    Some(1) => next = Some(Sheet::Plain(then)),
                    Some(_) => next = Some(Sheet::Password { modifying: false, current: String::new(), new: String::new(), confirm: String::new(), message: None, then }),
                    None => {}
                }
            }
            Sheet::Plain(then) => match widgets::alert(ctx, t::PLAIN_HEADING, t::PLAIN_BODY, &[(t::CANCEL, "", Style::Default), (t::STORE_PLAIN, "", Style::Danger)], 0, Some(0), |_| {}) {
                Some(1) if vault.use_plain_text().is_ok() => {
                    self.then(then);
                    return;
                }
                Some(_) => next = None,
                None => {}
            },
            Sheet::Password { modifying, mut current, mut new, mut confirm, message, then } => {
                let (heading, info, button) =
                    if modifying { (t::CHANGE_HEADING, t::CHANGE_BODY, t::CHANGE_BUTTON) } else { (t::CREATE_HEADING, t::CREATE_BODY, t::CREATE_BUTTON) };
                let body = match &message {
                    Some(m) => format!("{m}\n\n{info}"),
                    None => info.to_string(),
                };
                let answer = widgets::alert(ctx, heading, &body, &[(t::CANCEL, "", Style::Plain), (button, "", Style::Default)], 1, Some(0), |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    if modifying {
                        password_field(ui, &mut current, t::CURRENT, t::CURRENT_HOVER);
                    }
                    password_field(ui, &mut new, if modifying { t::NEW_BLANK } else { t::NEW_LONG }, t::NEW_HOVER);
                    password_field(ui, &mut confirm, t::CONFIRM, t::CONFIRM_HOVER);
                });
                let again = |m: &str| Sheet::Password { modifying, current: String::new(), new: String::new(), confirm: String::new(), message: Some(m.to_string()), then: then.clone() };
                next = Some(Sheet::Password { modifying, current: current.clone(), new: new.clone(), confirm: confirm.clone(), message: message.clone(), then: then.clone() });
                match answer {
                    Some(0) => next = None,
                    Some(_) if new != confirm => next = Some(again(t::NO_MATCH)),
                    Some(_) if modifying && !vault.unlock(&current) => next = Some(again(t::WRONG_CURRENT)),
                    Some(_) if modifying && new.is_empty() => next = Some(Sheet::Remove(then.clone())),
                    Some(_) => {
                        let result = if modifying { vault.change_password(&new) } else { vault.create_password(&new) };
                        match result {
                            Ok(()) => {
                                self.then(then);
                                return;
                            }
                            Err(e) => next = Some(again(&e)),
                        }
                    }
                    None => {}
                }
            }
            Sheet::Remove(then) => match widgets::alert(ctx, t::REMOVE_HEADING, t::REMOVE_BODY, &[(t::CANCEL, "", Style::Default), (t::REMOVE_BUTTON, "", Style::Danger)], 0, Some(0), |_| {}) {
                Some(1) => match vault.change_password("") {
                    Ok(()) => {
                        self.then(then);
                        return;
                    }
                    Err(e) => next = Some(Sheet::Password { modifying: true, current: String::new(), new: String::new(), confirm: String::new(), message: Some(e), then }),
                },
                Some(_) => {
                    next = Some(Sheet::Password { modifying: true, current: String::new(), new: String::new(), confirm: String::new(), message: None, then });
                }
                None => {}
            },
            Sheet::Unlock { message, mut field, then } => {
                if vault.state() != State::Locked {
                    self.then(then);
                    return;
                }
                let body = message.clone().unwrap_or_else(|| t::UNLOCK_BODY.into());
                let answer = widgets::alert(ctx, t::UNLOCK_HEADING, &body, &[(t::CANCEL, "", Style::Plain), (t::UNLOCK_BUTTON, "", Style::Default)], 1, Some(0), |ui| {
                    password_field(ui, &mut field, t::ADMIN_FIELD, t::ADMIN_FIELD_HOVER);
                });
                next = Some(Sheet::Unlock { message: message.clone(), field: field.clone(), then: then.clone() });
                match answer {
                    Some(0) => next = None,
                    Some(_) if vault.unlock(&field) => {
                        self.then(then);
                        return;
                    }
                    Some(_) => next = Some(Sheet::Unlock { message: Some(t::NOT_THE_PASSWORD.into()), field: String::new(), then }),
                    None => {}
                }
            }
            Sheet::Tell(text) => {
                if widgets::alert(ctx, &text, "", &[(t::OK, "", Style::Default)], 0, Some(0), |_| {}).is_some() {
                    next = None;
                }
            }
        }
        self.sheet = next;
        if self.sheet.is_none() {
            self.reload();
        }
    }
}

fn form_sheet(existing: Option<Listed>, message: Option<String>) -> Sheet {
    let e = existing.clone();
    Sheet::Form {
        site: e.as_ref().map(|x| x.site.clone()).unwrap_or_default(),
        user: e.as_ref().map(|x| x.user.clone()).unwrap_or_default(),
        password: e.as_ref().and_then(|x| x.password.clone()).unwrap_or_default(),
        cookies: e.as_ref().and_then(|x| x.cookies.clone()).unwrap_or_default(),
        referer: e.as_ref().map(|x| x.referer.clone()).unwrap_or_default(),
        existing,
        message,
    }
}

fn password_field(ui: &mut Ui, value: &mut String, name: &str, hover: &str) {
    let edit = egui::TextEdit::singleline(value).hint_text(name).password(true).desired_width(f32::INFINITY);
    widgets::field(ui, edit, name).on_hover_text(hover);
}

/// A row's five cells: the password hidden, "Locked" while it can't be read.
pub fn cells(r: &Listed) -> [String; 5] {
    let password = match &r.password {
        None => t::LOCKED.to_string(),
        Some(p) if p.is_empty() => String::new(),
        Some(_) => t::HIDDEN.to_string(),
    };
    let extra = [r.cookies.as_deref().is_some_and(|c| !c.is_empty()).then_some(t::COOKIES), (!r.referer.is_empty()).then_some(t::REFERER)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");
    [r.site.clone(), r.user.clone(), password, extra, if r.encrypted { t::ENCRYPTED.into() } else { t::PLAIN.into() }]
}
