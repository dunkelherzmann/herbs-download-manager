//! Batch Download (§5.5, design/desktop/batch.png): a link with a range placeholder, the help, the first and last
//! links and the count, then Cancel · Continue…, which lists them in Add Links.

use egui::{Key, Modifiers, RichText, Ui, vec2};

use super::Action;
use crate::text::{plural, text};

/// The batch link field's example: a link, the same in every language.
const BATCH_HINT: &str = "https://example.com/img^(###1-100).jpg";
use crate::{theme, widgets};

/// Ends at its buttons (the mockup's): the help, the field, three preview lines, the count and the buttons.
pub const SIZE: egui::Vec2 = vec2(600.0, 204.0);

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

    /// The preview, as the mockup lists it: the first link, "…" and the last, then the count.
    pub fn preview(&self) -> Result<Vec<String>, String> {
        Ok(match self.links()?.as_slice() {
            [] => Vec::new(),
            [one] => vec![one.clone(), plural("desktop.add.batchLinks", 1, &[])],
            [first, last] => vec![first.clone(), last.clone(), plural("desktop.add.batchLinks", 2, &[])],
            many => vec![many[0].clone(), "…".into(), many[many.len() - 1].clone(), plural("desktop.add.batchLinks", many.len() as u64, &[])],
        })
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        let palette = theme::of(ui);
        ui.add(egui::Label::new(RichText::new(text("desktop.add.batchHelp")).color(palette.secondary)).wrap());
        ui.add_space(4.0);
        let edit = egui::TextEdit::singleline(&mut self.pattern).hint_text(BATCH_HINT).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY);
        let field = widgets::field(ui, edit, &text("desktop.add.batchName"));
        if self.focus {
            field.request_focus();
            self.focus = false;
        }
        field.on_hover_text(text("desktop.add.batch.hover"));
        let links = self.links().unwrap_or_default();
        ui.spacing_mut().item_spacing.y = 2.0;
        match self.preview() {
            Ok(lines) => {
                let n = lines.len();
                for (i, line) in lines.into_iter().enumerate() {
                    // The links in the field's type and grey; the count in ordinary type.
                    let text = if i + 1 < n { RichText::new(line).monospace().color(palette.secondary) } else { RichText::new(line) };
                    ui.add(egui::Label::new(text).truncate());
                }
            }
            // A mistake in the pattern is red, as on the Mac.
            Err(e) => {
                ui.add(egui::Label::new(RichText::new(e).color(palette.danger)).wrap());
            }
        }
        ui.add_space(6.0);
        let ready = !links.is_empty();
        widgets::bottom_row(ui, |ui| {
            let next = ui.add_enabled_ui(ready, |ui| widgets::default_button(ui, &text("desktop.add.continue"))).inner;
            if next.on_hover_text(text("desktop.add.continue.hover")).on_disabled_hover_text(text("desktop.add.continue.hover")).clicked() {
                action = Some(Action::AddLinks(links.clone()));
            }
            if widgets::button(ui, &text("desktop.add.cancel")).on_hover_text(text("desktop.add.cancel.hover")).clicked() {
                action = Some(Action::Close);
            }
        });
        if ready && action.is_none() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            action = Some(Action::AddLinks(links));
        }
        action
    }
}
