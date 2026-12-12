//! About (design/desktop/about.png): its own small window, pictured in light and dark.

mod common;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotResults};
use hd_core::language::text;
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
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install);
    let builder = builder.wgpu_setup(common::wgpu_setup());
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
        {
            let name = format!("about/about_{}_{suffix}", common::SYSTEM);
            h.snapshot(&name);
            common::check_controls(&h, &name);
            common::assert_no_overlaps(&h, &name);
            results.extend(h.take_snapshot_results());
        }
        h.get_by_label(t::ABOUT_NAME());
        h.get_by_label(t::ABOUT_LINK());
        h.get_by_label_contains("0.1.42");
        h.get_by_label(&text("about.notice"));

        // Licence: the full notice, then LICENSE word for word; its OK goes back to About, not closed.
        h.get_by_label(&text("about.licence")).click();
        h.run_steps(3);
        {
            let name = format!("about/about_{}_licence_{suffix}", common::SYSTEM);
            h.snapshot(&name);
            common::check_controls(&h, &name);
            common::assert_no_overlaps(&h, &name);
            results.extend(h.take_snapshot_results());
        }
        h.get_by_label_contains(&text("about.licence.notice"));
        h.get_by_label_contains(&text("about.licence.mit"));
        h.get_by_label_contains("Copyright (c) 2026 Herbert Cisneros");
        assert!(h.query_by_label(t::ABOUT_NAME()).is_none(), "Licence replaces About's content");
        h.get_by_role_and_label(Role::Button, t::OK()).click();
        h.run_steps(2);
        assert!(h.state().0.is_none(), "Licence's OK goes back to About");
        h.get_by_label(t::ABOUT_NAME());

        h.get_by_role_and_label(Role::Button, t::OK()).click();
        h.run_steps(2);
        assert!(matches!(h.state().0, Some(hdm_app::windows::Action::Close)));
    }
}

/// About in Spanish (about_es), where the longer words must fit and overlap nothing.
#[test]
fn about_is_pictured_in_spanish() {
    hd_core::language::set_for_this_thread(Some("es"));
    hdm_app::windows::about::set_versions_for_this_thread("0.1.42", "0.1.42");
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut h = alone(theme);
        let name = format!("about/about_es_{}_{suffix}", common::SYSTEM);
        h.snapshot(&name);
        common::check_controls(&h, &name);
        common::assert_no_overlaps(&h, &name);
        results.extend(h.take_snapshot_results());
        h.get_by_label(t::ABOUT_NAME());
    }
    hd_core::language::set_for_this_thread(None);
}

#[test]
fn the_licence_is_license_word_for_word_with_its_paragraphs_rejoined() {
    let paragraphs = hdm_app::windows::about::licence_paragraphs();
    assert_eq!(paragraphs.len(), 5, "{paragraphs:?}");
    assert_eq!(paragraphs[0], "MIT License");
    let words = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let license = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../LICENSE")).unwrap();
    assert_eq!(paragraphs.join(" "), words(&license));
    assert!(paragraphs[4].starts_with("THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND,"));
}

#[test]
fn return_on_the_licence_link_opens_licence_and_the_keys_scroll_it() {
    let mut h = alone(Theme::Light);
    // Tab to the Licence link, as a keyboard user does, and press Return: Licence shows and the window stays open.
    h.get_by_label(&text("about.licence")).focus();
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().0.is_none(), "Return on the Licence link closed About");
    h.get_by_label_contains(&text("about.licence.notice"));

    let at = |h: &Harness<'static, Alone>| hdm_app::windows::about::licence_scrolled(&h.ctx);
    assert_eq!(at(&h), 0.0);
    h.key_press(egui::Key::PageDown);
    h.run_steps(3);
    let page = at(&h);
    assert!(page > 100.0, "Page Down scrolled {page} pt");
    h.key_press(egui::Key::ArrowUp);
    h.run_steps(3);
    let up = at(&h);
    assert!(up < page, "Up didn't scroll back");
    h.key_press(egui::Key::End);
    h.run_steps(3);
    let end = at(&h);
    assert!(end > up && end >= page, "End stopped at {end}");
    h.key_press(egui::Key::Home);
    h.run_steps(3);
    assert_eq!(at(&h), 0.0);
    h.key_press(egui::Key::Space);
    h.run_steps(3);
    let space = at(&h);
    assert!(space > 100.0, "Space scrolled {space} pt");
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Space);
    h.run_steps(3);
    assert!(at(&h) < space, "Shift+Space didn't scroll back");

    // Return goes back to About.
    h.key_press(egui::Key::End);
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().0.is_none(), "Return in Licence closed About");
    h.get_by_label(t::ABOUT_NAME());

    // Licence opens at the top again, not where it was left.
    h.get_by_label(&text("about.licence")).click();
    h.run_steps(3);
    assert_eq!(at(&h), 0.0, "Licence reopened part-way down");
}

#[test]
fn a_held_return_on_the_licence_link_stays_on_licence() {
    let mut h = alone(Theme::Light);
    h.get_by_label(&text("about.licence")).focus();
    h.run_steps(1);
    // Held down: the first press opens Licence, and the key's repeats (egui marks them) don't go back to About.
    h.key_down(egui::Key::Enter);
    h.run_steps(2);
    h.key_down(egui::Key::Enter);
    h.run_steps(2);
    h.key_down(egui::Key::Enter);
    h.run_steps(2);
    h.key_up(egui::Key::Enter);
    h.run_steps(2);
    assert!(h.state().0.is_none());
    h.get_by_label_contains(&text("about.licence.notice"));
}

#[test]
fn space_on_licences_focused_ok_goes_back_and_scrolls_nothing() {
    let mut h = alone(Theme::Light);
    h.get_by_label(&text("about.licence")).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, t::OK()).focus();
    h.run_steps(1);
    h.key_press(egui::Key::Space);
    h.run_steps(3);
    assert!(h.state().0.is_none());
    h.get_by_label(t::ABOUT_NAME());
    assert_eq!(hdm_app::windows::about::licence_scrolled(&h.ctx), 0.0);
}

#[test]
fn a_held_space_on_the_licence_link_opens_licence_at_the_top_and_a_new_press_pages_it() {
    let mut h = alone(Theme::Light);
    h.get_by_label(&text("about.licence")).focus();
    h.run_steps(1);
    // Held down: the first press opens Licence, and the key's repeats don't page it.
    for _ in 0..4 {
        h.key_down(egui::Key::Space);
        h.run_steps(2);
    }
    h.key_up(egui::Key::Space);
    h.run_steps(2);
    h.get_by_label_contains(&text("about.licence.notice"));
    assert_eq!(hdm_app::windows::about::licence_scrolled(&h.ctx), 0.0, "the held Space paged Licence");
    // Let go and pressed again, Space pages it as before.
    h.key_press(egui::Key::Space);
    h.run_steps(3);
    assert!(hdm_app::windows::about::licence_scrolled(&h.ctx) > 100.0, "a new Space didn't page Licence");
}

#[test]
fn the_arrows_on_licences_focused_ok_scroll_the_text_and_keep_ok_focused() {
    // OK is Licence's only control that takes the keyboard, so egui has nowhere to move it to: this keeps it so.
    let mut h = alone(Theme::Light);
    h.get_by_label(&text("about.licence")).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, t::OK()).focus();
    h.run_steps(2);
    for _ in 0..3 {
        h.key_press(egui::Key::ArrowDown);
        h.run_steps(2);
    }
    assert!(hdm_app::windows::about::licence_scrolled(&h.ctx) > 0.0, "Down didn't scroll");
    h.key_press(egui::Key::ArrowUp);
    h.run_steps(2);
    assert!(h.get_by_role_and_label(Role::Button, t::OK()).is_focused(), "the arrows moved the keyboard off OK");
}

#[test]
fn with_a_screen_reader_on_the_keys_still_scroll_licence_from_a_focused_paragraph() {
    // egui's screen reader option lets the paragraphs take focus: Space must still page, and the arrows scroll
    // rather than move the focus from paragraph to paragraph.
    let mut h = alone(Theme::Light);
    h.ctx.options_mut(|o| o.screen_reader = true);
    h.get_by_label(&text("about.licence")).click();
    h.run_steps(3);
    let at = |h: &Harness<'static, Alone>| hdm_app::windows::about::licence_scrolled(&h.ctx);
    h.get_by_label("MIT License").focus();
    h.run_steps(2);
    assert!(h.get_by_label("MIT License").is_focused(), "the paragraph didn't take focus");
    h.key_press(egui::Key::Space);
    h.run_steps(3);
    let space = at(&h);
    assert!(space > 100.0, "Space on a focused paragraph scrolled {space} pt");
    h.key_press(egui::Key::Home);
    h.run_steps(3);
    assert_eq!(at(&h), 0.0);
    for _ in 0..3 {
        h.key_press(egui::Key::ArrowDown);
        h.run_steps(2);
    }
    assert!(at(&h) > 0.0, "Down didn't scroll");
    assert!(h.get_by_label("MIT License").is_focused(), "the arrows moved the focus off the paragraph");
}

#[test]
fn licences_text_is_a_label_a_paragraph_and_can_be_selected_and_copied() {
    let mut h = alone(Theme::Light);
    h.get_by_label(&text("about.licence")).click();
    h.run_steps(3);
    // A screen reader reads it paragraph by paragraph, not as one long label.
    h.get_by_label(&text("about.licence.notice"));
    h.get_by_label(&text("about.licence.mit"));
    let paragraphs = hdm_app::windows::about::licence_paragraphs();
    h.get_by_label(&paragraphs[0]);
    // Drag across the notice selects it, and Copy takes it.
    let rect = h.get_by_label(&text("about.licence.notice")).rect();
    let (from, to) = (rect.left_top() + egui::vec2(1.0, 2.0), rect.right_bottom() - egui::vec2(1.0, 2.0));
    h.event(egui::Event::PointerMoved(from));
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.run_steps(1);
    h.event(egui::Event::PointerMoved(to));
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.run_steps(1);
    h.event(egui::Event::Copy);
    h.run_steps(1);
    let copied = h.output().platform_output.commands.iter().find_map(|c| match c {
        egui::OutputCommand::CopyText(s) => Some(s.clone()),
        _ => None,
    });
    let copied = copied.expect("Copy copied nothing");
    assert!(copied.len() > 20 && text("about.licence.notice").starts_with(&copied[..20]), "copied {copied:?}");
}
