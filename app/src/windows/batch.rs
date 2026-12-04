//! Batch Download (§5.5, design/desktop/batch.png): a link with a range placeholder, the help, the first and last
//! links and the count, then Cancel · Continue…, which lists them in Add Links. Ported from linux/src/add.rs `batch`.

use egui::{Key, Modifiers, RichText, Ui, vec2};

use super::Action;
use crate::text::{add as t, fill};
use crate::{theme, widgets};

pub const SIZE: egui::Vec2 = vec2(600.0, 250.0);

#[derive(Default)]
pub struct Batch {
    pub pattern: String,
    focus: bool,
}

impl Batch {
    pub fn new() -> Batch {
        Batch { pattern: String::new(), focus: true }
    }

    /// The links the pattern stands for, or what's wrong with it.
    pub fn links(&self) -> Result<Vec<String>, String> {
        let text = self.pattern.trim();
        if text.is_empty() {
            return Ok(Vec::new());
        }
        hd_core::links::expand_batch(text)
    }

    /// The preview: "1 link: …", or the count with the first and last.
    pub fn preview(&self) -> Result<String, String> {
        Ok(match self.links()?.as_slice() {
            [] => String::new(),
            [one] => fill(t::BATCH_ONE, &[("link", one)]),
            many => fill(t::BATCH_MANY, &[("n", &many.len().to_string()), ("first", &many[0]), ("last", &many[many.len() - 1])]),
        })
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        let field = widgets::field(ui, egui::TextEdit::singleline(&mut self.pattern).hint_text(t::BATCH_HINT).desired_width(f32::INFINITY), t::BATCH_NAME);
        if self.focus {
            field.request_focus();
            self.focus = false;
        }
        field.on_hover_text(t::BATCH_HOVER);
        ui.add_space(6.0);
        let palette = theme::of(ui);
        ui.add(egui::Label::new(RichText::new(t::BATCH_HELP).small().color(palette.secondary)).wrap());
        ui.add_space(6.0);
        let links = self.links().unwrap_or_default();
        match self.preview() {
            Ok(text) => ui.add(egui::Label::new(RichText::new(text).monospace().color(palette.secondary)).wrap()),
            // A mistake in the pattern is red, as on the Mac.
            Err(e) => ui.add(egui::Label::new(RichText::new(e).color(palette.danger)).wrap()),
        };
        ui.add_space(12.0);
        let ready = !links.is_empty();
        widgets::bottom_row(ui, |ui| {
            let next = ui.add_enabled_ui(ready, |ui| widgets::default_button(ui, t::CONTINUE)).inner;
            if next.on_hover_text(t::CONTINUE_HOVER).on_disabled_hover_text(t::CONTINUE_HOVER).clicked() {
                action = Some(Action::AddLinks(links.clone()));
            }
            if widgets::button(ui, t::CANCEL).on_hover_text(t::CANCEL_HOVER).clicked() {
                action = Some(Action::Close);
            }
        });
        if ready && action.is_none() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            action = Some(Action::AddLinks(links));
        }
        action
    }
}
