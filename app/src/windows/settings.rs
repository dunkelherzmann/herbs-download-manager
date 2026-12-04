//! Settings (design/desktop/settings.png, layout.md "Settings"): one window, each change applied at once, no OK;
//! groups under small headings. Ported from linux/src/settings.rs.

use std::path::PathBuf;

use egui::{Align, Layout, RichText, Ui, vec2};
use hd_core::manager::Manager;
use hd_core::schedule::WhenDone;
use hd_core::settings::{Settings, WhenFileExists};

use super::Action;
use crate::text::{fill, settings as t};
use crate::{theme, widgets};

/// As the mockup draws it, so every group shows without scrolling.
pub const SIZE: egui::Vec2 = vec2(640.0, 860.0);
const LABEL: f32 = 170.0;
const SUMMARY_COLUMN: f32 = 220.0;
const TICK_COLUMN: f32 = 150.0;

const EXISTS: [(&str, WhenFileExists); 4] = [
    (t::EXISTS_ASK, WhenFileExists::Ask),
    (t::EXISTS_KEEP_BOTH, WhenFileExists::KeepBoth),
    (t::EXISTS_SKIP, WhenFileExists::Skip),
    (t::EXISTS_REPLACE, WhenFileExists::Replace),
];
const DONE: [(&str, WhenDone); 4] =
    [(t::DONE_NOTHING, WhenDone::Nothing), (t::DONE_QUIT, WhenDone::Quit), (t::DONE_SLEEP, WhenDone::Sleep), (t::DONE_SHUT_DOWN, WhenDone::ShutDown)];

pub struct SettingsWindow {
    manager: Manager,
    data_dir: PathBuf,
    pub s: Settings,
    limit_on: bool,
    limit_text: String,
    limit_mb: bool,
    start_text: String,
    stop_text: String,
    /// The last thing that went wrong (the extension folder), shown under its row.
    pub error: Option<String>,
}

impl SettingsWindow {
    pub fn new(manager: Manager, data_dir: PathBuf) -> SettingsWindow {
        let s = manager.settings();
        let (limit_on, limit_text, limit_mb) = match s.speed_limit {
            Some(l) => {
                let mb = l >= 1_000_000 && l % 100_000 == 0;
                let v = l as f64 / if mb { 1_000_000.0 } else { 1_000.0 };
                (true, format!("{v}"), mb)
            }
            None => (false, "500".into(), false),
        };
        let time = |m: Option<u32>, fallback: u32| {
            let m = m.unwrap_or(fallback);
            format!("{:02}:{:02}", m / 60, m % 60)
        };
        SettingsWindow {
            start_text: time(s.schedule.start, 60),
            stop_text: time(s.schedule.stop, 7 * 60),
            manager,
            data_dir,
            limit_on,
            limit_text,
            limit_mb,
            s,
            error: None,
        }
    }

    fn save(&mut self) {
        self.manager.set_settings(self.s.clone());
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        let before = self.s.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            self.downloads(ui);
            self.connections(ui);
            self.scheduler(ui);
            self.streams(ui);
            if let Some(a) = self.signins(ui) {
                action = Some(a);
            }
        });
        if self.s != before {
            self.save();
        }
        action
    }

    fn downloads(&mut self, ui: &mut Ui) {
        heading(ui, t::DOWNLOADS);
        row(ui, t::SAVE_TO, |ui| {
            let folder = self.s.save_to.clone().map(PathBuf::from).unwrap_or_else(crate::downloads_folder);
            let text = crate::list::tilde(&folder, crate::list::home().as_deref());
            // The buttons first, at the right; the folder takes what's left and is cut short, never drawn under them.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::button(ui, t::USE_DOWNLOADS).on_hover_text(t::USE_DOWNLOADS_HOVER).clicked() {
                    self.s.save_to = None;
                }
                if widgets::button(ui, t::CHOOSE).on_hover_text(t::CHOOSE_HOVER).clicked()
                    && let Some(dir) = widgets::pick_folder(t::SAVE_TO.trim_end_matches(':'), &folder)
                {
                    self.s.save_to = Some(dir.display().to_string());
                }
                ui.add_space(8.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(text).truncate()).on_hover_text(t::SAVE_TO_HOVER);
                });
            });
        });
        row(ui, t::WHEN_EXISTS, |ui| {
            let mut i = EXISTS.iter().position(|(_, w)| *w == self.s.when_file_exists).unwrap_or(0);
            if combo(ui, "exists", t::WHEN_EXISTS, t::WHEN_EXISTS_HOVER, &mut i, &EXISTS.map(|e| e.0.to_string()), 220.0) {
                self.s.when_file_exists = EXISTS[i].1;
            }
        });
        for (on, label, hover) in [
            (&mut self.s.notify_when_finished, t::NOTIFY, t::NOTIFY_HOVER),
            (&mut self.s.keep_server_date, t::SERVER_DATE, t::SERVER_DATE_HOVER),
            (&mut self.s.look_for_checksum_files, t::CHECKSUM_FILES, t::CHECKSUM_FILES_HOVER),
            (&mut self.s.watch_clipboard, t::WATCH_CLIPBOARD, t::WATCH_CLIPBOARD_HOVER),
        ] {
            row(ui, "", |ui| {
                ui.add(widgets::Tick::new(on, label)).on_hover_text(hover);
            });
        }
    }

    fn connections(&mut self, ui: &mut Ui) {
        heading(ui, t::CONNECTIONS);
        let numbers = |ui: &mut Ui, id: &str, label: &str, hover: &str, value: &mut u32, low: u32, high: u32| {
            row(ui, label, |ui| {
                let names: Vec<String> = (low..=high).map(|n| n.to_string()).collect();
                let mut i = (*value).clamp(low, high).saturating_sub(low) as usize;
                if combo(ui, id, label, hover, &mut i, &names, 60.0) {
                    *value = low + i as u32;
                }
            });
        };
        numbers(ui, "per-download", t::PER_DOWNLOAD, t::PER_DOWNLOAD_HOVER, &mut self.s.connections, 1, 32);
        numbers(ui, "per-server", t::PER_SERVER, t::PER_SERVER_HOVER, &mut self.s.connections_per_server, 1, 32);
        numbers(ui, "at-once", t::AT_ONCE, t::AT_ONCE_HOVER, &mut self.s.downloads_at_once, 1, 10);
        row(ui, t::SPEED_LIMIT, |ui| {
            let mut changed = ui.add(widgets::Tick::new(&mut self.limit_on, t::LIMIT_TO)).on_hover_text(t::LIMIT_TO_HOVER).changed();
            ui.add_enabled_ui(self.limit_on, |ui| {
                let edit = egui::TextEdit::singleline(&mut self.limit_text).desired_width(60.0);
                changed |= widgets::field(ui, edit, t::LIMIT_FIELD).on_hover_text(t::LIMIT_FIELD_HOVER).changed();
                let mut unit = self.limit_mb as usize;
                if combo(ui, "unit", t::LIMIT_UNIT, t::LIMIT_UNIT_HOVER, &mut unit, &[t::KB.into(), t::MB.into()], 70.0) {
                    self.limit_mb = unit == 1;
                    changed = true;
                }
            });
            if changed {
                let value: Option<f64> = self.limit_text.trim().replace(',', ".").parse().ok().filter(|v: &f64| *v > 0.0);
                match (self.limit_on, value) {
                    (false, _) => self.s.speed_limit = None,
                    (true, Some(v)) => self.s.speed_limit = Some((v * if self.limit_mb { 1_000_000.0 } else { 1_000.0 }) as u64),
                    (true, None) => {}
                }
            }
        });
        numbers(ui, "retries", t::RETRIES, t::RETRIES_HOVER, &mut self.s.retries, 0, 20);
        let limits = self.manager.host_limits();
        let (summary, detail) = hd_core::hosts::describe(&limits);
        row(ui, t::SERVER_LIMITS, |ui| {
            summary_cell(ui, &summary).on_hover_text(&detail);
            let forget = ui.add_enabled(!limits.is_empty(), egui::Button::new(t::FORGET).min_size(widgets::BUTTON_SIZE));
            if forget.on_hover_text(t::FORGET_HOVER).on_disabled_hover_text(format!("{}. {}", t::FORGET_HOVER, t::FORGET_WHY)).clicked() {
                self.manager.forget_host_limits();
            }
        });
    }

    fn scheduler(&mut self, ui: &mut Ui) {
        heading(ui, t::SCHEDULER);
        for start in [true, false] {
            let (label, hover, name) = if start { (t::START_AT, t::START_HOVER, t::START_TIME) } else { (t::STOP_AT, t::STOP_HOVER, t::STOP_TIME) };
            row(ui, "", |ui| {
                let value = if start { self.s.schedule.start } else { self.s.schedule.stop };
                let mut on = value.is_some();
                // Both ticks take the same width, so the two time fields line up.
                let ticked = ui
                    .allocate_ui_with_layout(vec2(TICK_COLUMN, ui.spacing().interact_size.y), Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(TICK_COLUMN);
                        ui.add(widgets::Tick::new(&mut on, label)).on_hover_text(hover).changed()
                    })
                    .inner;
                let text = if start { &mut self.start_text } else { &mut self.stop_text };
                let edited = ui
                    .add_enabled_ui(on, |ui| widgets::field(ui, egui::TextEdit::singleline(text).desired_width(52.0), name).on_hover_text(t::TIME_HOVER).changed())
                    .inner;
                if ticked || edited {
                    let minutes = parse_time(text);
                    let slot = if start { &mut self.s.schedule.start } else { &mut self.s.schedule.stop };
                    match (on, minutes) {
                        (false, _) => *slot = None,
                        (true, Some(m)) => *slot = Some(m),
                        (true, None) => {}
                    }
                }
            });
        }
        row(ui, t::ON, |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (i, day) in t::DAYS.iter().enumerate() {
                let hover = fill(t::DAY_HOVER, &[("day", t::DAYS_FULL[i])]);
                ui.add(widgets::Tick::new(&mut self.s.schedule.days[i], *day)).on_hover_text(hover);
            }
        });
        row(ui, t::WHEN_DONE, |ui| {
            let mut i = DONE.iter().position(|(_, w)| *w == self.s.schedule.when_done).unwrap_or(0);
            if combo(ui, "done", t::WHEN_DONE, t::WHEN_DONE_HOVER, &mut i, &DONE.map(|d| d.0.to_string()), 160.0) {
                self.s.schedule.when_done = DONE[i].1;
            }
        });
    }

    fn streams(&mut self, ui: &mut Ui) {
        heading(ui, t::STREAMS);
        let qualities: Vec<Option<u32>> = std::iter::once(None).chain(hd_core::media::QUALITIES.iter().copied().map(Some)).collect();
        row(ui, t::QUALITY, |ui| {
            let names: Vec<String> = qualities.iter().map(|q| q.map(|q| format!("{q}p")).unwrap_or_else(|| t::HIGHEST.into())).collect();
            let mut i = qualities.iter().position(|q| *q == self.s.stream_quality).unwrap_or(0);
            if combo(ui, "quality", t::QUALITY, t::QUALITY_HOVER, &mut i, &names, 120.0) {
                self.s.stream_quality = qualities[i];
            }
        });
        // A language not offered here (a hand-edited settings file) is shown as its code.
        let mut languages: Vec<(String, String)> = hd_core::media::LANGUAGES.iter().map(|(c, n)| (c.to_string(), n.to_string())).collect();
        for first in [self.s.sound_languages.first(), self.s.subtitle_languages.first().filter(|f| *f != "*")].into_iter().flatten() {
            if !languages.iter().any(|(c, _)| c == first) {
                languages.push((first.clone(), first.clone()));
            }
        }
        row(ui, t::SOUND, |ui| {
            let names: Vec<String> = std::iter::once(t::STREAMS_OWN.to_string()).chain(languages.iter().map(|(_, n)| n.clone())).collect();
            let mut i = self.s.sound_languages.first().and_then(|f| languages.iter().position(|(c, _)| c == f)).map(|i| i + 1).unwrap_or(0);
            if combo(ui, "sound", t::SOUND, t::SOUND_HOVER, &mut i, &names, 160.0) {
                self.s.sound_languages = if i == 0 { Vec::new() } else { vec![languages[i - 1].0.clone()] };
            }
        });
        row(ui, t::SUBTITLES, |ui| {
            let names: Vec<String> = [t::SUBTITLES_NONE, t::SUBTITLES_ALL].into_iter().map(String::from).chain(languages.iter().map(|(_, n)| n.clone())).collect();
            let mut i = match self.s.subtitle_languages.first().map(String::as_str) {
                None => 0,
                Some("*") => 1,
                Some(code) => languages.iter().position(|(c, _)| c == code).map(|i| i + 2).unwrap_or(0),
            };
            if combo(ui, "subtitles", t::SUBTITLES, t::SUBTITLES_HOVER, &mut i, &names, 120.0) {
                self.s.subtitle_languages = match i {
                    0 => Vec::new(),
                    1 => vec!["*".into()],
                    i => vec![languages[i - 2].0.clone()],
                };
            }
        });
    }

    fn signins(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        heading(ui, t::SIGNINS_BROWSER);
        let vault = self.manager.vault();
        let n = vault.list().len();
        let summary = if n == 0 {
            t::SIGNINS_NONE.to_string()
        } else {
            let how = if matches!(vault.state(), hd_core::vault::State::Plain) { t::SIGNINS_PLAIN } else { t::SIGNINS_ENCRYPTED };
            fill(t::SIGNINS_SAVED, &[("n", &n.to_string()), ("how", how)])
        };
        row(ui, t::SIGNINS, |ui| {
            summary_cell(ui, &summary);
            if widgets::button(ui, t::MANAGE).on_hover_text(t::MANAGE_HOVER).clicked() {
                action = Some(Action::SignIns);
            }
        });
        row(ui, t::EXTENSION, |ui| {
            ui.vertical(|ui| {
                if ui.add(egui::Button::new(t::SHOW_EXTENSION).min_size(widgets::BUTTON_SIZE)).on_hover_text(t::SHOW_EXTENSION_HOVER).clicked() {
                    match hd_core::browser::extension_folder(&self.data_dir) {
                        Ok(folder) => {
                            let _ = open::that_detached(folder);
                        }
                        Err(e) => self.error = Some(format!("{}: {e}", t::EXTENSION_FAILED)),
                    }
                }
                let color = theme::of(ui).secondary;
                ui.label(RichText::new(t::EXTENSION_HELP).color(color));
                if let Some(e) = &self.error {
                    ui.label(RichText::new(e).color(theme::of(ui).danger));
                }
            });
        });
        action
    }
}

/// "07:30" → minutes after midnight.
pub fn parse_time(text: &str) -> Option<u32> {
    let (h, m) = text.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    let color = theme::of(ui).secondary;
    ui.label(theme::bold(RichText::new(text).size(11.0).color(color)));
}

/// A summary in the secondary colour, in a column of its own so the buttons after it line up (Forget, Manage…).
fn summary_cell(ui: &mut Ui, text: &str) -> egui::Response {
    let color = theme::of(ui).secondary;
    ui.allocate_ui_with_layout(vec2(SUMMARY_COLUMN, ui.spacing().interact_size.y), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(SUMMARY_COLUMN);
        ui.add(egui::Label::new(RichText::new(text).color(color)).truncate())
    })
    .inner
}

/// A setting's row: its label at the right of the label column, the control after it; every row as tall as a
/// control, so the gaps are even.
fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(ui.spacing().interact_size.y);
        widgets::form_label(ui, label, LABEL);
        add(ui);
    });
}

/// A pop-up menu of `names`; true when another was chosen.
fn combo(ui: &mut Ui, id: &str, name: &str, hover: &str, index: &mut usize, names: &[String], width: f32) -> bool {
    let before = *index;
    let shown = names.get(*index).cloned().unwrap_or_default();
    egui::ComboBox::from_id_salt(id).icon(crate::widgets::chevron)
        .selected_text(shown)
        .width(width)
        .show_ui(ui, |ui| {
            for (i, n) in names.iter().enumerate() {
                ui.selectable_value(index, i, n);
            }
        })
        .response
        .on_hover_text(hover)
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name.trim_end_matches(':')));
    *index != before
}

#[cfg(test)]
mod tests {
    #[test]
    fn times_are_read_as_hours_and_minutes() {
        assert_eq!(super::parse_time("07:30"), Some(450));
        assert_eq!(super::parse_time(" 1:05 "), Some(65));
        assert_eq!(super::parse_time("24:00"), None);
        assert_eq!(super::parse_time("7"), None);
    }
}
