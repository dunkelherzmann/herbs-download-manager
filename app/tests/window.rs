//! The main window as it is drawn and used: pictures of it in light and dark (compared on the Mac only, where they
//! were made: fonts and the GPU differ elsewhere), and what clicks and keys do to it and to the engine.

mod common;

use common::{Fake, noon, sample};
use hd_core::categories::{Category, Id};
use hd_core::manager::Status;
use egui::accesskit::Role;
use egui::{Key, Modifiers, Theme, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotResults};
use hdm_app::commands::{Command, Window};
use hdm_app::main_window::{Dialog, MainWindow};
use hdm_app::system::System;
use hdm_app::text::main_window as t;

/// The system the windows are drawn as: the one the tests run on.
const S: System = System::CURRENT;

/// A menu item's accessible name: its words, then its key as this system writes it, if it has one.
fn item(words: &str, c: Command) -> String {
    match c.key_text(S) {
        key if key.is_empty() => words.to_string(),
        key => format!("{words} {key}"),
    }
}

/// Delete's third answer, naming this system's bin ("Trash", "Recycle Bin").
fn trash_too() -> String {
    t::MOVE_TO_TRASH_TOO().replace("{trash}", S.trash())
}
use hdm_app::text::fill;

/// A download's row, found by its accessible name ("name, status").
macro_rules! row_named {
    ($h:expr, $name:expr) => {
        $h.get_by_label_contains(&format!("{}, ", $name))
    };
}

/// The window as eframe runs it (main.rs), so it fills the picture edge to edge.
struct App(MainWindow);

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.draw(ui);
    }
}

impl std::ops::Deref for App {
    type Target = MainWindow;
    fn deref(&self) -> &MainWindow {
        &self.0
    }
}

fn harness(fake: &Fake, theme: Theme) -> Harness<'static, App> {
    harness_stepping(fake, theme, 0.25)
}

/// `step` seconds a frame: the harness gives each click its own frame, and a double-click needs them within 0.3 s.
fn harness_stepping(fake: &Fake, theme: Theme, step: f32) -> Harness<'static, App> {
    harness_of(fake, theme, step, |w| w)
}

/// The window as `more` finishes it (its updater, its engine), drawn `step` seconds a frame.
fn harness_of(fake: &Fake, theme: Theme, step: f32, more: impl FnOnce(MainWindow) -> MainWindow) -> Harness<'static, App> {
    let window = MainWindow::new(Box::new(fake.clone()), System::CURRENT).with_clipboard(|| None)
        .with_clock(noon)
        .with_home(Some("/Users/test".into()));
    let window = more(window);
    let builder = Harness::builder()
        .with_size(vec2(hdm_app::FIRST_SIZE[0], hdm_app::FIRST_SIZE[1]))
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_os(common::OS)
        .with_step_dt(step)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install);
    let builder = builder.wgpu_setup(common::wgpu_setup());
    let mut h = builder.build_eframe(|_| App(window));
    h.run_steps(3);
    h
}

/// Compares the window with its picture in tests/snapshots; a test's pictures are gathered in one `SnapshotResults`,
/// which fails the test when it is dropped with a difference in it.
fn picture(h: &mut Harness<'_, App>, name: &str, results: &mut SnapshotResults) {
    {
        h.snapshot(name);
        common::check_controls(h, name);
        if !["menu", "hover", "alert", "drop"].iter().any(|w| name.contains(w)) {
            common::assert_no_overlaps(h, name);
        }
        results.extend(h.take_snapshot_results());
    }
}

/// The window set up by `setup`, pictured in light and dark.
fn both(name: &str, setup: impl Fn(&mut Harness<'_, App>)) -> SnapshotResults {
    both_with(name, sample(), setup)
}

fn both_with(name: &str, rows: Vec<hd_core::manager::Row>, setup: impl Fn(&mut Harness<'_, App>)) -> SnapshotResults {
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut h = harness(&Fake::with(rows.clone()), theme);
        setup(&mut h);
        picture(&mut h, &format!("main_window/{name}_{}_{suffix}", common::SYSTEM), &mut results);
    }
    results
}



#[test]
fn the_filled_list_shows_every_download_with_the_footer_summing_up() {
    let _pictures = both("list", |h| {
        row_named!(h, "Big Buck Bunny.mp4").click();
        h.run_steps(3);
    });
    let mut h = harness(&Fake::with(sample()), Theme::Light);
    for name in ["ubuntu-24.04-desktop-amd64.iso", "photos-2026.zip", "podcast-ep12.mp3", "archive-part2.rar"] {
        row_named!(h, name);
    }
    assert_eq!(h.state().footer_text(), "2 active · 18.2 MB/s · Queue stopped, 1 waiting", "a part that would say 0 is left out");
    row_named!(h, "report.pdf").click();
    h.run_steps(2);
    row_named!(h, "README.md").click_modifiers(Modifiers::COMMAND);
    h.run_steps(2);
    assert!(h.state().is_selected(6) && h.state().is_selected(7), "⌘-click adds to the selection");
    assert!(h.state().footer_text().starts_with("2 selected"));
    // Pause is dimmed with only finished downloads selected; Resume, too.
    assert!(h.get_by_role_and_label(Role::Button, t::PAUSE()).accesskit_node().is_disabled());
}

/// Every column shown at first fits the window's first size whole, Name taking what's left (an old Linux bug: the
/// last columns ran off the right edge).
#[test]
fn every_column_shown_at_first_fits_the_first_window_size() {
    let h = harness(&Fake::with(sample()), Theme::Light);
    let right = hdm_app::FIRST_SIZE[0];
    let shown: Vec<_> = hdm_app::list::Column::ALL.into_iter().filter(|c| c.shown_at_first()).collect();
    // A title's own hit area runs past its column, so its edges are read from where each column starts.
    let lefts: Vec<f32> = shown.iter().map(|c| h.get_by_role_and_label(Role::Button, c.title()).rect().left()).collect();
    let last = shown.last().unwrap();
    let layout = &h.state().layout;
    let end = lefts.last().unwrap() + layout.width(*last);
    assert!(end <= right, "{} ends at {end} past the window's {right}", last.title());
    assert!(lefts[1] - lefts[0] >= 150.0, "Name keeps room for a file's name: {}", lefts[1] - lefts[0]);
    // Each column is wide enough for its title and its usual text in this system's font (the Designer's round 2).
    for (c, pair) in shown.iter().zip(lefts.windows(2)) {
        let font = h.ctx.global_style().text_styles[&egui::TextStyle::Body].clone();
        let words = h.ctx.fonts_mut(|f| f.layout_no_wrap(c.title().into(), font, egui::Color32::WHITE).size().x);
        assert!(pair[1] - pair[0] >= words + 8.0, "{}'s title touches the next column ({} wide for {words})", c.title(), pair[1] - pair[0]);
    }
    // Status and Size show their usual longest text whole (the Designer's round 2: cut on the PC fonts).
    for (c, text) in [(hdm_app::list::Column::Status, "Failed (404 Not Found)"), (hdm_app::list::Column::Size, "0 B / Unknown")] {
        let font = h.ctx.global_style().text_styles[&egui::TextStyle::Body].clone();
        let words = h.ctx.fonts_mut(|f| f.layout_no_wrap(text.into(), font, egui::Color32::WHITE).size().x);
        assert!(layout.width(c) >= words, "{} is {} wide for \"{text}\" ({words})", c.title(), layout.width(c));
    }
}

/// A column title drags to another place (as AppKit's do): an accent line shows where it will go, and the order is
/// remembered with the layout.
#[test]
fn a_column_title_drags_to_another_place() {
    use hdm_app::list::Column;
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut h = harness(&Fake::with(sample()), theme);
        let size = h.get_by_role_and_label(Role::Button, Column::Size.title()).rect().center();
        let note = h.get_by_role_and_label(Role::Button, Column::Note.title()).rect();
        h.drag_at(size);
        h.run_steps(1);
        for step in 1..=6 {
            h.hover_at(size + (egui::pos2(note.left() + 6.0, size.y) - size) * (step as f32 / 6.0));
            h.run_steps(1);
        }
        picture(&mut h, &format!("main_window/column_drag_{}_{suffix}", common::SYSTEM), &mut results);
        h.drop_at(egui::pos2(note.left() + 6.0, size.y));
        h.run_steps(3);
        let columns = h.state().layout.columns();
        assert_eq!(&columns[..3], &[Column::Name, Column::Size, Column::Note], "Size goes before Description");
        assert_eq!(h.state().layout.sort, hdm_app::list::Sort::default(), "a drag doesn't sort");
        // The titles follow the new order, and it's remembered.
        let size_now = h.get_by_role_and_label(Role::Button, Column::Size.title()).rect().left();
        let note_now = h.get_by_role_and_label(Role::Button, Column::Note.title()).rect().left();
        assert!(size_now < note_now);
        assert!(h.state().layout_text().find("column size").unwrap() < h.state().layout_text().find("column note").unwrap());
    }
}

#[test]
fn an_empty_list_says_how_to_add_a_download() {
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut h = harness(&Fake::with(Vec::new()), theme);
        h.get_by_label(t::NO_DOWNLOADS());
        assert!(h.get_by_role_and_label(Role::Button, t::DELETE()).accesskit_node().is_disabled());
        picture(&mut h, &format!("main_window/empty_{}_{suffix}", common::SYSTEM), &mut results);
    }
}

#[test]
fn the_find_bar_narrows_the_list_as_you_type_and_esc_closes_it() {
    let _pictures = both("find_bar", |h| {
        h.key_press_modifiers(Modifiers::COMMAND, Key::F);
        h.run_steps(3);
        h.get_by_label(t::FIND_FIELD()).type_text("bunny");
        h.run_steps(3);
    });
    let mut h = harness(&Fake::with(sample()), Theme::Light);
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(3);
    assert!(h.get_by_label(t::FIND_FIELD()).is_focused(), "⌘F puts the keys in the field");
    h.get_by_label(t::FIND_FIELD()).type_text("anna");
    h.run_steps(3);
    h.get_by_label("1 of 8 shown");
    assert!(h.query_by_label_contains("ubuntu-24.04").is_none());
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert_eq!(h.state().search_text(), None);
    assert!(h.query_by_label(t::FIND_FIELD()).is_none());
    row_named!(h, "ubuntu-24.04-desktop-amd64.iso");
}

#[test]
fn done_closes_the_find_bar_and_esc_in_an_open_menu_closes_only_the_menu() {
    let mut h = harness(&Fake::with(sample()), Theme::Light);
    h.get_by_role_and_label(Role::Button, t::SEARCH()).click();
    h.run_steps(3);
    assert_eq!(h.state().search_text(), Some(""));
    h.get_by_role_and_label(Role::Button, t::MAIN_MENU()).click();
    h.run_steps(3);
    h.get_by_label(t::TASKS());
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.query_by_label(t::TASKS()).is_none(), "the menu closed");
    assert_eq!(h.state().search_text(), Some(""), "the find bar stayed");
    h.get_by_label(t::DONE()).click();
    h.run_steps(3);
    assert_eq!(h.state().search_text(), None);
}

/// The list, the ☰ menu and a row's menu in Spanish (NAME_es), where the longer words must fit and overlap nothing.
#[test]
fn the_list_and_its_menus_are_pictured_in_spanish() {
    hd_core::language::set_for_this_thread(Some("es"));
    let mut pictures = both("list_es", |h| {
        row_named!(h, "Big Buck Bunny.mp4").click();
        h.run_steps(3);
    });
    pictures.extend(both("main_menu_es", |h| {
        h.get_by_role_and_label(Role::Button, t::MAIN_MENU()).click();
        h.run_steps(3);
        h.get_by_label(t::TASKS()).hover();
        h.run_steps(4);
    }));
    pictures.extend(both("context_menu_es", |h| {
        row_named!(h, "photos-2026.zip").click_secondary();
        h.run_steps(3);
    }));
    hd_core::language::set_for_this_thread(None);
}

#[test]
fn the_main_menu_opens_with_its_submenus() {
    let _pictures = both("main_menu", |h| {
        row_named!(h, "photos-2026.zip").click();
        h.run_steps(2);
        h.get_by_role_and_label(Role::Button, t::MAIN_MENU()).click();
        h.run_steps(3);
        h.get_by_label(t::TASKS()).hover();
        h.run_steps(4);
        h.get_all_by_label(t::DELETE()).last().unwrap().hover();
        h.run_steps(4);
        delete_opens_beside_tasks(h);
    });
    // The smallest window still fits ☰ with Tasks ▸ Delete ▸ open (layout.md), Quit uncovered.
    let mut h = harness(&Fake::with(sample()), Theme::Light);
    h.set_size(vec2(760.0, 420.0));
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, t::MAIN_MENU()).click();
    h.run_steps(3);
    h.get_by_label(t::TASKS()).hover();
    h.run_steps(4);
    h.get_all_by_label(t::DELETE()).last().unwrap().hover();
    h.run_steps(4);
    delete_opens_beside_tasks(&h);
    for item in [t::DELETE_SELECTED(), t::DELETE_ALL()] {
        let r = h.get_by_label_contains(item).rect();
        assert!(r.left() >= 0.0 && r.right() <= 760.0 && r.bottom() <= 420.0, "{item} at {r:?} leaves the 760×420 window");
    }
}

/// Delete ▸ opens on the side Tasks ▸ opened on (the left, at the window's right edge), so it covers neither Tasks nor
/// the ☰ menu's Quit.
fn delete_opens_beside_tasks(h: &Harness<'_, App>) {
    let entire = h.get_by_label(t::DELETE_ALL()).rect();
    // Tasks ▸'s own Delete ▸ item (the toolbar's Delete is higher up).
    let tasks = h.get_all_by_label(t::DELETE()).map(|n| n.rect()).max_by(|a, b| a.top().total_cmp(&b.top())).unwrap();
    assert!(entire.right() <= tasks.left(), "Delete ▸ ({entire:?}) opens over Tasks ▸ ({tasks:?})");
    // Its accessible name ends with its key.
    let quit = h.get_by_label_contains(System::CURRENT.quit()).rect();
    assert!(!entire.intersects(quit), "Delete ▸ covers Quit");
}

#[test]
fn every_submenu_of_the_main_menu_is_pictured() {
    let mut pictures = SnapshotResults::new();
    for menu in [t::FILE(), t::EDIT(), t::VIEW(), t::WINDOW(), t::HELP()] {
        pictures.extend(both(&format!("main_menu_{}", menu.to_lowercase()), |h| {
            row_named!(h, "report.pdf").click();
            h.run_steps(2);
            h.get_by_role_and_label(Role::Button, t::MAIN_MENU()).click();
            h.run_steps(3);
            h.get_by_label(menu).hover();
            h.run_steps(4);
        }));
    }
}

#[test]
fn open_with_in_the_context_menu_is_pictured() {
    // A file that is there, so Open With offers its choice.
    let mut rows = sample();
    rows.iter_mut().find(|r| r.name == "report.pdf").unwrap().path = Some(std::path::PathBuf::from(env!("CARGO_MANIFEST_PATH")));
    // Each system's usual apps for a PDF, the same on every computer.
    let seeded: &[(&str, bool)] = match System::CURRENT {
        System::Mac => &[("Preview", true), ("Safari", false), ("Microsoft Edge", false)],
        System::Linux => &[("Papers", true), ("Firefox", false), ("LibreOffice Draw", false)],
        System::Windows => &[("Microsoft Edge", true), ("Adobe Acrobat", false), ("Word", false)],
    };
    hdm_app::open_with::seed_for_this_thread(Some(seeded.iter().map(|(n, d)| (n.to_string(), *d)).collect()));
    let _pictures = both_with("context_menu_open_with", rows, |h| {
        row_named!(h, "report.pdf").click_secondary();
        h.run_steps(4);
        h.get_by_label(t::OPEN_WITH()).hover();
        h.run_steps(4);
        // The default first and marked; Windows ends with its own chooser, the others with the apps alone.
        let default = format!("{} (default)", seeded[0].0);
        assert!(h.query_by_label(&default).is_some(), "no {default}");
        assert_eq!(h.query_by_label(t::CHOOSE_ANOTHER_APP()).is_some(), System::CURRENT == System::Windows);
        assert!(h.query_by_label(t::CHOOSE_APP()).is_none());
    });
    hdm_app::open_with::seed_for_this_thread(None);
}

#[test]
fn a_right_click_selects_the_row_and_opens_its_menu() {
    let _pictures = both("context_menu", |h| {
        row_named!(h, "ubuntu-24.04-desktop-amd64.iso").click_secondary();
        h.run_steps(4);
    });
    let mut h = harness(&Fake::with(sample()), Theme::Light);
    row_named!(h, "report.pdf").click_secondary();
    h.run_steps(4);
    assert!(h.state().is_selected(6));
    // A finished download can be renamed and moved; it has no Connections submenu.
    h.get_by_label(&item("Rename…", Command::Rename));
    h.get_by_label("Open");
    assert!(h.get_by_label(&item(t::RESUME(), Command::Resume)).accesskit_node().is_disabled(), "a finished download can't be resumed");
    assert_eq!(h.get_all_by_label(t::CONNECTIONS()).count(), 2, "only the column's title and its words");
    h.get_by_label(&item(t::DELETE_ASK(), Command::DeleteSelected)).click();
    h.run_steps(3);
    assert!(matches!(h.state().dialog(), Some(Dialog::Delete { ids, .. }) if ids == &vec![6]));
}

/// The Delete alert's own Delete, the lowest of the buttons so named (the toolbar's is higher up).
fn alert_delete<'a>(h: &'a Harness<'_, App>) -> egui_kittest::Node<'a> {
    h.get_all_by_role_and_label(Role::Button, t::DELETE_FOR_GOOD()).max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap()
}

fn ask_to_delete(h: &mut Harness<'_, App>, name: &str) {
    row_named!(h, name).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, t::DELETE()).click();
    h.run_steps(3);
}

#[test]
fn delete_asks_with_cancel_first_and_four_answers() {
    let _pictures = both("delete_alert", |h| ask_to_delete(h, "report.pdf"));
    let fake = Fake::with(sample());
    let mut h = harness(&fake, Theme::Light);
    ask_to_delete(&mut h, "report.pdf");
    h.get_by_label("Delete “report.pdf”?");
    h.get_by_label_contains("can't be undone");
    let buttons: Vec<f32> = [t::CANCEL(), t::REMOVE_FROM_LIST(), &trash_too()]
        .into_iter()
        .map(|label| h.get_by_role_and_label(Role::Button, label).rect().left())
        .chain([alert_delete(&h).rect().left()])
        .collect();
    assert!(buttons.windows(2).all(|w| w[0] < w[1]), "Cancel, Remove, Trash, Delete: {buttons:?}");
    // His request (2026-12-06): one word each, the hover text saying what each does.
    assert_eq!([t::REMOVE_FROM_LIST(), t::DELETE_FOR_GOOD()], ["Remove", "Delete"]);
    assert_eq!(trash_too(), S.trash());
    h.get_by_label(t::CANCEL()).click();
    h.run_steps(3);
    assert!(h.state().dialog().is_none());
    assert!(fake.calls().is_empty(), "Cancel changes nothing");
}

#[test]
fn remove_from_list_can_be_undone_from_the_footer() {
    let fake = Fake::with(sample());
    let mut h = harness(&fake, Theme::Light);
    ask_to_delete(&mut h, "report.pdf");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(fake.calls(), ["remove [6] files false"], "Return answers Remove from List");
    assert!(h.query_by_label_contains("report.pdf, ").is_none());
    assert_eq!(h.state().notice_text(), Some("1 removed from the list"));
    h.get_by_label(t::UNDO_BUTTON()).click();
    h.run_steps(3);
    assert_eq!(fake.calls().last().unwrap(), "undo_remove");
    row_named!(h, "report.pdf");
    assert_eq!(h.state().notice_text(), Some("1 put back in the list"));
}

#[test]
fn delete_answers_follow_the_arrow_keys_and_return() {
    let fake = Fake::with(sample());
    let mut h = harness(&fake, Theme::Light);
    ask_to_delete(&mut h, "report.pdf");
    // Any button so named: the toolbar may have a Delete of its own, which never has the keys here.
    let focused = |h: &Harness<'_, App>, label: &str| h.get_all_by_role_and_label(Role::Button, label).any(|n| n.accesskit_node().is_focused());
    // The arrows start from Remove, the default answer, and move along the row.
    h.key_press(Key::ArrowRight);
    h.run_steps(2);
    assert!(focused(&h, &trash_too()), "Right from the default: Trash");
    h.key_press(Key::ArrowRight);
    h.run_steps(2);
    assert!(focused(&h, t::DELETE_FOR_GOOD()), "Right: Delete");
    for _ in 0..3 {
        h.key_press(Key::ArrowLeft);
        h.run_steps(2);
    }
    assert!(focused(&h, t::CANCEL()), "Left three times: Cancel");
    h.key_press(Key::ArrowRight);
    h.run_steps(2);
    h.key_press(Key::ArrowRight);
    h.run_steps(2);
    assert!(focused(&h, &trash_too()));
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(fake.calls(), ["remove [6] files true"], "Return presses the button that has the keys, not the default");
    // Space presses it too.
    ask_to_delete(&mut h, "README.md");
    h.key_press(Key::ArrowLeft);
    h.run_steps(2);
    assert!(focused(&h, t::CANCEL()), "Left from the default: Cancel");
    h.key_press(Key::Space);
    h.run_steps(3);
    assert!(h.state().dialog().is_none(), "Space on Cancel closes it");
    assert_eq!(fake.calls().len(), 1, "and changes nothing");
}

#[test]
fn move_to_trash_too_moves_the_files_to_the_systems_bin() {
    let fake = Fake::with(sample());
    let mut h = harness(&fake, Theme::Light);
    ask_to_delete(&mut h, "README.md");
    h.get_by_label(&trash_too()).click();
    h.run_steps(3);
    assert_eq!(fake.calls(), ["remove [7] files true"]);
    h.get_by_label(t::UNDO_BUTTON());
}

#[test]
fn delete_files_for_good_leaves_nothing_to_undo() {
    let fake = Fake::with(sample());
    let mut h = harness(&fake, Theme::Light);
    // An earlier removal could be undone; erasing forgets it, as the engine does.
    ask_to_delete(&mut h, "README.md");
    h.get_by_label(t::REMOVE_FROM_LIST()).click();
    h.run_steps(3);
    ask_to_delete(&mut h, "report.pdf");
    alert_delete(&h).click();
    h.run_steps(3);
    assert_eq!(fake.calls().last().unwrap(), "remove_for_good [6]");
    assert_eq!(h.state().notice_text(), Some("1 deleted for good"));
    assert!(h.query_by_label(t::UNDO_BUTTON()).is_none());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert!(!fake.calls().contains(&"undo_remove".to_string()), "⌘Z has nothing to put back");
}

#[test]
fn windows_not_built_yet_say_so() {
    let mut h = harness(&Fake::with(sample()), Theme::Light);
    h.get_by_role_and_label(Role::Button, t::SETTINGS()).click();
    h.run_steps(3);
    assert_eq!(h.state().dialog(), Some(&Dialog::NotBuilt(Window::Settings)));
    h.get_by_label(t::NOT_BUILT());
    h.get_by_label(t::OK()).click();
    h.run_steps(3);
    assert!(h.state().dialog().is_none());
}

#[test]
fn the_sidebar_filters_the_list_and_can_be_hidden() {
    let mut h = harness(&Fake::with(sample()), Theme::Light);
    h.get_by_label("Finished, 3").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("ubuntu-24.04").is_none());
    row_named!(h, "report.pdf");
    let key = hdm_app::system::keys::sidebar(S).unwrap();
    h.key_press_modifiers(common::as_pressed(key.modifiers), key.logical_key);
    h.run_steps(3);
    assert!(!h.state().layout.sidebar_shown);
    // Keep on Top's keys too, as a real keyboard sends them (Ctrl+Super+T on Linux matched nothing, 2026-12-04).
    let key = hdm_app::system::keys::keep_on_top(S).unwrap();
    h.key_press_modifiers(common::as_pressed(key.modifiers), key.logical_key);
    h.run_steps(3);
    assert!(h.state().layout.keep_on_top);
    assert!(h.query_by_label("Finished, 3").is_none());
    assert!(h.state().layout_text().contains("filter"), "the layout is remembered");
}

/// A right-click near the bottom of a sidebar row: its menu opens at the pointer, as the systems' own do, so the row
/// stays whole above it, as the mockup draws it (main-categories.png).
fn right_click_low(h: &mut Harness<'_, App>, label: &str) {
    let r = h.get_by_label(label).rect();
    let pos = egui::pos2(r.center().x, r.bottom() - 2.0);
    h.hover_at(pos);
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() });
    }
}

/// The categories under All (§2.1, Part I §21): the six built in, then Other, each with its count; one chosen narrows
/// the list, and its right-click menu offers Show in Finder (Show in Folder), Edit Category… and New Category….
#[test]
fn the_sidebar_groups_are_the_categories_with_their_menu() {
    let mut results = both("sidebar_category", |h| {
        h.get_by_label("All Videos, 1").click();
        h.run_steps(3);
    });
    // A selected empty row and one under the pointer: their grey count and title take the label's colour on the tint.
    results.extend(both("sidebar_empty_selected_and_hovered", |h| {
        h.get_by_label("All Pictures, 0").click();
        h.run_steps(3);
        h.get_by_label("All Other, 0").hover();
        h.run_steps(3);
    }));
    results.extend(both("menu_category", |h| {
        right_click_low(h, "All Documents, 2");
        h.run_steps(3);
    }));
    let mut h = harness(&Fake::with(sample()), Theme::Light);
    for group in ["All Music, 1", "All Videos, 1", "All Pictures, 0", "All Documents, 2", "All Programs, 2", "All Archives, 2", "All Other, 0"] {
        h.get_by_label(group);
    }
    h.get_by_label("All Archives, 2").click();
    h.run_steps(3);
    row_named!(h, "photos-2026.zip");
    assert!(h.query_by_label_contains("report.pdf").is_none(), "Archives shows only its own");
    assert!(h.state().layout_text().contains("archives"), "the category chosen is remembered");
    h.get_by_label("All Other, 0").click_secondary();
    h.run_steps(3);
    assert!(h.get_by_label(t::CATEGORY_EDIT()).accesskit_node().is_disabled(), "Other has nothing to edit");
    h.get_by_label(t::CATEGORY_NEW());
}

/// One's own category in the sidebar (its tag icon) with its hover text; its menu with Edit Category…'s hover text;
/// and with S31 off, Show in Finder dimmed, its hover text saying why.
#[test]
fn ones_own_category_and_the_category_menus_explain_themselves() {
    let rows = || {
        let mut rows = sample();
        let report = rows.iter_mut().find(|r| r.name == "report.pdf").unwrap();
        report.category = Id::Own("Courses".into());
        rows
    };
    let mut results = SnapshotResults::new();
    let mut shot = |name: &str, move_finished: bool, setup: &dyn Fn(&mut Harness<'_, App>)| {
        for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            let root = hd_core::scratch::Scratch::dir(&format!("hdm-app-window-{name}-{suffix}"));
            let manager = hd_core::manager::Manager::open(&root.join("data")).unwrap();
            let mut s = manager.settings();
            s.save_to = Some("/Users/test/Downloads".into());
            s.categories.move_finished = move_finished;
            s.categories.list.push(Category { sites: vec!["learn.example.edu".into()], ..Category::own("Courses") });
            manager.set_settings(s);
            hdm_app::list::set_home_for_this_thread(Some("/Users/test".into()));
            let mut h = harness_of(&Fake::with(rows()), theme, 0.25, |w| w.with_manager(manager));
            setup(&mut h);
            picture(&mut h, &format!("main_window/{name}_{}_{suffix}", common::SYSTEM), &mut results);
        }
    };
    shot("hover_category_own", true, &|h| {
        h.get_by_label("All Courses, 1").click();
        h.run_steps(3);
        h.get_by_label("All Courses, 1").hover();
        h.run_steps(4);
    });
    shot("hover_category_edit", true, &|h| {
        right_click_low(h, "All Courses, 1");
        h.run_steps(3);
        h.get_by_label(t::CATEGORY_EDIT()).hover();
        h.run_steps(4);
    });
    let show = if S == System::Mac { t::SHOW_IN_FINDER() } else { t::SHOW_IN_FOLDER() };
    shot("menu_category_off", false, &|h| {
        right_click_low(h, "All Documents, 1");
        h.run_steps(3);
        h.get_by_label(show).hover();
        h.run_steps(4);
    });
    drop(shot);
    let mut h = harness(&Fake::with(sample()), Theme::Light);
    h.get_by_label("All Documents, 2").click_secondary();
    h.run_steps(3);
    assert!(!h.get_by_label(show).accesskit_node().is_disabled(), "with S31 on, Show in Finder acts");
    drop(results);
}

#[test]
fn every_control_explains_itself_on_hover() {
    let mut results = both("hover_keep_on_top", |h| {
        h.get_by_role_and_label(Role::Button, t::KEEP_ON_TOP()).hover();
        h.run_steps(4);
    });
    // Nothing selected: Pause is dimmed and its hover text says why.
    results.extend(both("hover_dimmed", |h| {
        h.get_by_role_and_label(Role::Button, t::PAUSE()).hover();
        h.run_steps(4);
    }));
    results.extend(both("hover_context_pause", |h| {
        row_named!(h, "ubuntu-24.04-desktop-amd64.iso").click_secondary();
        h.run_steps(3);
        h.get_by_label_contains(&format!("{} ", t::PAUSE())).hover();
        h.run_steps(4);
    }));
    results.extend(both("hover_done", |h| {
        h.key_press_modifiers(Modifiers::COMMAND, Key::F);
        h.run_steps(3);
        h.get_by_label(t::DONE()).hover();
        h.run_steps(4);
    }));
    // The Delete alert's answers, each with its bubble (his request, 2026-12-06).
    for (name, label) in [("hover_alert_cancel", t::CANCEL()), ("hover_alert_remove", t::REMOVE_FROM_LIST()), ("hover_alert_trash", "")] {
        results.extend(both(name, |h| {
            ask_to_delete(h, "report.pdf");
            let label = if label.is_empty() { trash_too() } else { label.to_string() };
            h.get_by_role_and_label(Role::Button, &label).hover();
            h.run_steps(4);
        }));
    }
    results.extend(both("hover_alert_delete", |h| {
        ask_to_delete(h, "report.pdf");
        alert_delete(h).hover();
        h.run_steps(4);
    }));
    // Pressed and held: a red-word button still shows it's pressed, its fill a step from its red.
    results.extend(both("pressed_alert_delete", |h| {
        ask_to_delete(h, "report.pdf");
        let pos = alert_delete(h).rect().center();
        h.hover_at(pos);
        h.run_steps(1);
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
        h.run_steps(2);
    }));
    results.extend(both("hover_undo", |h| {
        ask_to_delete(h, "report.pdf");
        h.key_press(Key::Enter);
        h.run_steps(3);
        h.get_by_label(t::UNDO_BUTTON()).hover();
        h.run_steps(4);
    }));
}

#[test]
fn keep_on_top_on_shows_the_pin_filled() {
    let _pictures = both("keep_on_top_on", |h| {
        h.get_by_role_and_label(Role::Button, t::KEEP_ON_TOP()).click();
        h.run_steps(3);
    });
    let mut h = harness(&Fake::with(sample()), Theme::Light);
    h.get_by_role_and_label(Role::Button, t::KEEP_ON_TOP()).click();
    h.run_steps(3);
    assert!(h.state().layout.keep_on_top);
    assert_eq!(h.get_by_role_and_label(Role::Button, t::KEEP_ON_TOP()).accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
}

#[test]
fn removing_shows_the_undo_notice_in_the_footer() {
    let _pictures = both("undo_notice", |h| {
        ask_to_delete(h, "report.pdf");
        h.key_press(Key::Enter);
        h.run_steps(3);
    });
}

#[test]
fn files_dragged_over_an_unfinished_download_highlight_only_its_row() {
    let _pictures = both("drop_row", |h| {
        row_named!(h, "photos-2026.zip").hover();
        h.input_mut().hovered_files.push(egui::HoveredFile { path: Some("/tmp/links.txt".into()), mime: "text/plain".into() });
        h.run_steps(2);
        h.get_by_label(t::DROP_AS_MIRRORS());
    });
}

#[test]
fn files_dragged_over_the_footer_below_a_cut_off_row_open_add_links_not_mirrors() {
    let rows: Vec<_> = (1..=60).map(|i| common::row(i, &format!("TEST part {i}.zip"), hd_core::manager::Status::Downloading)).collect();
    let mut h = harness(&Fake::with(rows), Theme::Light);
    h.run_steps(2);
    let bottom = h.ctx.content_rect().bottom();
    h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(300.0, bottom - 6.0)));
    h.input_mut().hovered_files.push(egui::HoveredFile { path: Some("/tmp/links.txt".into()), mime: "text/plain".into() });
    h.run_steps(2);
    assert!(h.query_by_label(t::DROP_AS_MIRRORS()).is_none(), "a drag over the footer highlighted a row cut off above it");
}

#[test]
fn files_dragged_over_the_window_dim_it_and_say_drop_links_here() {
    let hover = |h: &mut Harness<'_, App>| {
        h.input_mut().hovered_files.push(egui::HoveredFile { path: Some("/tmp/links.txt".into()), mime: "text/plain".into() });
        h.run_steps(2);
    };
    let _pictures = both("drop_overlay", hover);
    let mut h = harness(&Fake::with(sample()), Theme::Light);
    hover(&mut h);
    h.input_mut().hovered_files.clear();
    // A dropped file without links says so.
    let dir = hd_core::scratch::Scratch::dir("hdm-drop");
    let file = dir.join("nothing.txt");
    std::fs::write(&file, "no addresses in here").unwrap();
    #[derive(Debug)]
    struct Dropped(std::path::PathBuf);
    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &std::path::Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            std::fs::read(&self.0).map_err(|e| e.to_string())
        }
    }
    h.input_mut().dropped_files.push(std::sync::Arc::new(Dropped(file)));
    h.run_steps(3);
    assert!(matches!(h.state().dialog(), Some(Dialog::Tell { heading, .. }) if *heading == hdm_app::text::text("desktop.add.dropNoLinks")));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn text_without_links_dropped_from_a_browser_says_so() {
    let _pictures = both("drop_text_no_links_alert", |h| {
        h.state_mut().0.drop_text("just some words from a page");
        h.run_steps(3);
        assert!(matches!(h.state().dialog(), Some(Dialog::Tell { body, .. }) if *body == hdm_app::text::text("desktop.add.dropTextNoLinks.body")));
    });
}

/// Opens a row's context menu and picks `item` (its words, keys aside).
fn from_menu(h: &mut Harness<'_, App>, row: &str, item: &str) {
    row_named!(h, row).click_secondary();
    h.run_steps(4);
    h.get_all_by_label_contains(item).find(|n| n.accesskit_node().role() == Role::Button).expect(item).click();
    h.run_steps(3);
}

fn type_in(h: &mut Harness<'_, App>, field: &str, text: &str) {
    h.get_by_role_and_label(Role::TextInput, field).focus();
    h.run_steps(1);
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, field).type_text(text);
    h.run_steps(2);
}

#[test]
fn note_shows_the_old_note_and_save_sets_the_new_one() {
    let _pictures = both("note_alert", |h| from_menu(h, "photos-2026.zip", t::NOTE()));
    let fake = Fake::with(sample());
    let mut h = harness(&fake, Theme::Light);
    from_menu(&mut h, "photos-2026.zip", t::NOTE());
    assert!(matches!(h.state().dialog(), Some(Dialog::Note { text, .. }) if text == "Anna's trip"));
    type_in(&mut h, t::NOTE_FIELD(), "Anna's trip, part 2");
    h.get_by_role_and_label(Role::Button, t::SAVE()).click();
    h.run_steps(3);
    assert!(h.state().dialog().is_none());
    assert_eq!(fake.calls(), ["set_note 3 Anna's trip, part 2"]);
}

/// The sample list with report.pdf on disk, so Rename… and Move To… are offered; its folder goes with the guard.
fn with_report_on_disk() -> (hd_core::scratch::Scratch, Vec<hd_core::manager::Row>) {
    let folder = hd_core::scratch::Scratch::dir("hdm-app-window-rename");
    std::fs::write(folder.join("report.pdf"), b"%PDF").unwrap();
    let mut rows = sample();
    let r = rows.iter_mut().find(|r| r.name == "report.pdf").unwrap();
    r.folder = folder.clone();
    r.path = Some(folder.join("report.pdf"));
    (folder, rows)
}

#[test]
fn rename_selects_the_name_and_says_why_a_bad_one_fails() {
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let (_folder, rows) = with_report_on_disk();
        let mut h = harness(&Fake::with(rows), theme);
        from_menu(&mut h, "report.pdf", t::RENAME());
        picture(&mut h, &format!("main_window/rename_alert_{}_{suffix}", common::SYSTEM), &mut results);
    }
    let (_folder, rows) = with_report_on_disk();
    let fake = Fake::with(rows);
    let mut h = harness(&fake, Theme::Light);
    from_menu(&mut h, "report.pdf", t::RENAME());
    h.get_by_label(&hdm_app::text::fill(t::RENAME_HEADING(), &[("name", "report.pdf")]));
    type_in(&mut h, t::RENAME_FIELD(), "tax/2026.pdf");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(matches!(h.state().dialog(), Some(Dialog::Tell { body, .. }) if body == "That isn't a file name"), "nothing silently does nothing");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    from_menu(&mut h, "report.pdf", t::RENAME());
    type_in(&mut h, t::RENAME_FIELD(), "tax-2026.pdf");
    h.get_by_role_and_label(Role::Button, t::RENAME_BUTTON()).click();
    h.run_steps(3);
    assert_eq!(fake.calls(), ["rename_file 6 tax/2026.pdf", "rename_file 6 tax-2026.pdf"]);
    row_named!(h, "tax-2026.pdf");
}

#[test]
fn add_mirror_takes_one_address_a_line_and_says_how_many_were_added() {
    let _pictures = both("add_mirror_alert", |h| {
        from_menu(h, "ubuntu-24.04-desktop-amd64.iso", t::ADD_MIRROR());
        h.get_by_role_and_label(Role::TextInput, t::MIRROR_FIELD()).focus();
        h.run_steps(1);
        h.get_by_role_and_label(Role::TextInput, t::MIRROR_FIELD()).type_text("https://mirror.example.net/ubuntu-24.04-desktop-amd64.iso");
        h.run_steps(2);
    });
    let fake = Fake::with(sample());
    let mut h = harness(&fake, Theme::Light);
    from_menu(&mut h, "ubuntu-24.04-desktop-amd64.iso", t::ADD_MIRROR());
    h.get_by_role_and_label(Role::TextInput, t::MIRROR_FIELD()).focus();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, t::MIRROR_FIELD()).type_text("https://a.example/u.iso\nhttps://b.example/u.iso");
    h.run_steps(1);
    h.get_by_role_and_label(Role::Button, t::MIRROR_ADD()).click();
    h.run_steps(3);
    assert_eq!(fake.calls(), [r#"add_mirrors 1 ["https://a.example/u.iso", "https://b.example/u.iso"]"#]);
    assert_eq!(h.state().notice_text(), Some("Added 2 mirrors to “ubuntu-24.04-desktop-amd64.iso”"));
}

/// A crash report as the panic hook writes it, shown in the window; its folder goes once it's read.
fn show_crash(h: &mut Harness<'_, App>) {
    let dir = hd_core::scratch::Scratch::dir("hdm-app-window-crash");
    let path = dir.join("2026-12-03 09-41-07.txt");
    // As crash.rs writes it on each system (fixed numbers, so the pictures stay put).
    let system = match common::SYSTEM {
        "mac" => "macOS 27.2, arm64",
        "windows" => "Windows 10.0.26200, x86_64",
        _ => "Linux 6.17.0-8-generic, x86_64",
    };
    std::fs::write(&path, format!("Herb's Download Manager 0.1.30 (core 0.1.30), {system}\n2026-12-03 09:41:07 +01:00\npanicked at core/src/segments.rs:412:9:\nrange 0..4096 out of bounds for length 2048\n0: hd_core::segments::Pool::take\n1: hd_core::download::Download::next_range\n2: tokio::runtime::task::harness::poll\n")).unwrap();
    h.state_mut().0.crashed(path);
}

#[test]
fn after_a_crash_the_notice_says_where_the_report_is_and_copies_it() {
    let mut pictures = both("crash_alert", |h| {
        show_crash(h);
        h.run_steps(3);
    });
    for (name, button) in [("hover_crash_show", S.show_in_folder()), ("hover_crash_copy", t::COPY_REPORT()), ("hover_crash_ok", t::OK())] {
        pictures.extend(both(name, |h| {
            show_crash(h);
            h.run_steps(3);
            h.get_by_role_and_label(Role::Button, button).hover();
            h.run_steps(4);
        }));
    }
    let mut h = harness(&Fake::with(sample()), Theme::Light);
    show_crash(&mut h);
    h.run_steps(3);
    h.get_by_label(t::CRASHED());
    h.get_by_label_contains("crashes/2026-12-03 09-41-07.txt");
    h.get_by_label(t::CRASH_REPORT());
    h.get_by_role_and_label(Role::Button, t::COPY_REPORT()).click();
    h.step();
    let copied = h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::CopyText(t) if t.contains("Pool::take")));
    assert!(copied, "Copy Report puts the whole report on the clipboard");
    h.run_steps(1);
    assert!(h.state().dialog().is_none());
    show_crash(&mut h);
    h.run_steps(2);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().dialog().is_none(), "Esc is OK");
}

/// The main window with the queue just done and a clock the test moves on.
fn queue_done(action: hd_core::schedule::WhenDone, theme: Theme) -> (Harness<'static, App>, Fake, std::sync::Arc<std::sync::atomic::AtomicI64>) {
    use std::sync::atomic::{AtomicI64, Ordering};
    let fake = Fake::with(sample());
    fake.0.lock().unwrap().queue_done = Some(action);
    let now = std::sync::Arc::new(AtomicI64::new(noon()));
    let clock = now.clone();
    let window = MainWindow::new(Box::new(fake.clone()), System::CURRENT).with_clipboard(|| None).with_clock(move || clock.load(Ordering::SeqCst)).with_home(Some("/Users/test".into()));
    let builder = Harness::builder()
        .with_size(vec2(hdm_app::FIRST_SIZE[0], hdm_app::FIRST_SIZE[1]))
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install);
    let builder = builder.wgpu_setup(common::wgpu_setup());
    let mut h = builder.build_eframe(|_| App(window));
    h.run_steps(3);
    (h, fake, now)
}

#[test]
fn when_the_queue_is_done_a_minute_counts_down_with_cancel_first() {
    use hd_core::schedule::WhenDone;
    use std::sync::atomic::Ordering;
    let mut pictures = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let (mut h, _, _) = queue_done(WhenDone::Sleep, theme);
        picture(&mut h, &format!("main_window/queue_done_alert_{}_{suffix}", common::SYSTEM), &mut pictures);
    }
    let (mut h, fake, now) = queue_done(WhenDone::Quit, Theme::Light);
    h.get_by_label(t::QUEUE_DONE());
    h.get_by_label("Herb's Download Manager will quit in 60 seconds.");
    now.fetch_add(18, Ordering::SeqCst);
    h.run_steps(2);
    h.get_by_label("Herb's Download Manager will quit in 42 seconds.");
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert!(h.state().dialog().is_none() && !h.state().quitting(), "Return is Cancel");
    assert!(fake.0.lock().unwrap().queue_done.is_none(), "asked once");

    let (mut h, _, _) = queue_done(WhenDone::Quit, Theme::Light);
    h.get_by_role_and_label(Role::Button, t::QUIT_NOW()).click();
    h.run_steps(2);
    assert!(h.state().quitting(), "Quit Now quits");

    let (mut h, _, now) = queue_done(WhenDone::Quit, Theme::Light);
    now.fetch_add(60, Ordering::SeqCst);
    h.run_steps(2);
    assert!(h.state().quitting(), "at 0 the app quits");

    let (mut h, _, _) = queue_done(WhenDone::ShutDown, Theme::Light);
    h.get_by_label(&hdm_app::queue_done::sentence(WhenDone::ShutDown, S, 60));
    h.get_by_role_and_label(Role::Button, t::SHUT_DOWN_NOW());
    assert!(h.state_mut().0.cancel_countdown(WhenDone::Sleep).is_err(), "it counts down to shutting down");
    h.state_mut().0.cancel_countdown(WhenDone::ShutDown).unwrap();
    h.run_steps(2);
    assert!(h.state().dialog().is_none());
}

#[test]
fn the_countdown_names_the_computer_as_each_system_does() {
    use hd_core::schedule::WhenDone;
    use hdm_app::queue_done::sentence;
    assert_eq!(sentence(WhenDone::Sleep, System::Mac, 5), "Your Mac will go to sleep in 5 seconds.");
    assert_eq!(sentence(WhenDone::Sleep, System::Linux, 5), "The computer will go to sleep in 5 seconds.");
    assert_eq!(sentence(WhenDone::ShutDown, System::Windows, 9), "The PC will shut down in 9 seconds.");
    assert_eq!(sentence(WhenDone::Sleep, System::Windows, 9), "The PC will go to sleep in 9 seconds.");
    assert_eq!(sentence(WhenDone::ShutDown, System::Linux, 9), "The computer will shut down in 9 seconds.");
}

#[test]
fn resume_with_nothing_selected_starts_the_waiting_downloads_as_start_queue_does() {
    let fake = Fake::with(sample());
    let mut h = harness(&fake, Theme::Light);
    assert!(!h.get_by_role_and_label(Role::Button, t::RESUME()).accesskit_node().is_disabled(), "one download waits");
    h.get_by_role_and_label(Role::Button, t::RESUME()).click();
    h.run_steps(2);
    assert_eq!(fake.calls(), ["start_queue"]);
}

/// The sample list with podcast-ep12.mp3 failed on a server that asks for a user name and password.
fn with_login_wanted() -> Vec<hd_core::manager::Row> {
    let mut rows = sample();
    let podcast = rows.iter_mut().find(|r| r.name == "podcast-ep12.mp3").unwrap();
    podcast.status = Status::Failed("The server asks for a user name and password".into());
    podcast.status_text = "The server asks for a user name and password".into();
    podcast.needs_login = Some("files.example.org".into());
    rows
}

#[test]
fn a_server_that_wants_a_login_is_asked_for_one_kept_until_the_app_quits() {
    let mut pictures = both_with("sign_in_alert", with_login_wanted(), |h| h.run_steps(3));
    pictures.extend(both_with("hover_sign_in", with_login_wanted(), |h| {
        h.run_steps(3);
        h.get_by_role_and_label(Role::Button, t::SIGN_IN()).hover();
        h.run_steps(8);
    }));
    pictures.extend(both_with("hover_sign_in_password", with_login_wanted(), |h| {
        h.run_steps(3);
        h.get_by_role_and_label(Role::TextInput, t::PASSWORD_FIELD()).hover();
        h.run_steps(8);
    }));
    let fake = Fake::with(with_login_wanted());
    let mut h = harness(&fake, Theme::Light);
    h.run_steps(3);
    assert!(matches!(h.state().dialog(), Some(Dialog::SignIn { host, .. }) if host == "files.example.org"));
    h.get_by_label(&fill(t::SIGN_IN_HEADING(), &[("host", "files.example.org")]));
    h.get_by_label(&fill(t::SIGN_IN_BODY(), &[("name", "podcast-ep12.mp3")]));
    let buttons: Vec<f32> = [t::CANCEL(), t::SIGN_IN()].iter().map(|l| h.get_by_role_and_label(Role::Button, l).rect().left()).collect();
    assert!(buttons[0] < buttons[1], "Cancel first: {buttons:?}");
    type_in(&mut h, t::USER_NAME_FIELD(), "herb");
    type_in(&mut h, t::PASSWORD_FIELD(), "secret");
    h.get_by_role_and_label(Role::Button, t::SIGN_IN()).click();
    h.run_steps(3);
    assert!(h.state().dialog().is_none());
    assert_eq!(fake.calls(), ["sign_in files.example.org herb secret"]);
    // Asked once per failure: the same download isn't asked about again while it waits.
    h.run_steps(3);
    assert!(h.state().dialog().is_none());
}

#[test]
fn cancelling_the_login_leaves_the_download_failed_and_asks_no_more() {
    let fake = Fake::with(with_login_wanted());
    let mut h = harness(&fake, Theme::Light);
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, t::CANCEL()).click();
    h.run_steps(5);
    assert!(h.state().dialog().is_none());
    assert!(fake.calls().is_empty(), "Cancel changes nothing");
}

/// Keep on Top reaches the windows open over the main one: they open above other apps' windows while it's on, and go
/// back to the normal level when it's turned off (egui applies a changed level to an open window).
#[test]
fn keep_on_top_reaches_the_windows_open_over_the_main_one() {
    use hdm_app::windows::{Kind, Open};
    let about = Open::new(Kind::About);
    assert_eq!(about.builder(true).window_level, Some(egui::WindowLevel::AlwaysOnTop));
    assert_eq!(about.builder(false).window_level, Some(egui::WindowLevel::Normal));
    assert_eq!(about.builder(true).app_id.as_deref(), Some(hdm_app::app_id().as_str()), "the GNOME helper finds it by its app id");
}

/// Keep on Top on GNOME needs the app's helper: its three alerts (log out once; no GNOME; it failed), drawn as Linux
/// draws them. Turned on at launch it says nothing unless it can't work; one that can't goes back off.
#[test]
fn keep_on_top_on_gnome_says_what_it_needs() {
    use hdm_app::gnome_keep_on_top::Outcome;
    let outcomes = [
        ("keep_on_top_login_alert", Outcome::NeedsLogin, t::KEEP_ON_TOP_LOGIN()),
        ("keep_on_top_not_gnome_alert", Outcome::NotGnome, t::KEEP_ON_TOP_NOT_GNOME()),
        ("keep_on_top_failed_alert", Outcome::Failed("GNOME couldn't start the Keep on Top helper, so Keep on Top stays off.\n\nGNOME's reason: TypeError: window.get_wm_class is not a function.".into()), t::KEEP_ON_TOP_FAILED()),
    ];
    let mut pictures = SnapshotResults::new();
    if System::CURRENT == System::Linux {
        for (name, outcome, _) in &outcomes {
            let outcome = outcome.clone();
            pictures.extend(both(name, move |h| {
                h.state_mut().0.run_command(Command::KeepOnTop);
                h.run_steps(2);
                h.state_mut().0.keep_on_top_went(outcome.clone());
                h.run_steps(3);
            }));
        }
    }
    for (_, outcome, heading) in outcomes {
        let mut h = harness(&Fake::with(sample()), Theme::Light);
        h.state_mut().0.run_command(Command::KeepOnTop);
        h.run_steps(2);
        let off = outcome.turns_off();
        h.state_mut().0.keep_on_top_went(outcome);
        h.run_steps(3);
        h.get_by_label(heading);
        assert_eq!(h.state().layout.keep_on_top, !off, "{heading}: Keep on Top {}", if off { "goes back off" } else { "stays on" });
        h.get_by_role_and_label(Role::Button, t::OK()).click();
        h.run_steps(2);
        assert!(h.state().dialog().is_none());
    }
}

/// The list as the mockup main-retry draws it: two downloads failed for a reason that may pass, waiting for retry 2
/// of 3, and a missing file (404) that stays failed.
fn waiting_for_retries() -> Fake {
    let mut rows = sample();
    for r in rows.iter_mut() {
        match r.id {
            1 | 3 => *r = common::row(r.id, &r.name.clone(), Status::Finished),
            2 | 4 => {
                r.status = Status::Failed("connection reset".into());
                r.status_text = "Failed · retry 2 of 3 in 4:12".into();
                r.speed = 0;
                r.time_left = None;
                r.connections_text = String::new();
                r.mirrors_text = "1 of 1".into();
            }
            _ => {}
        }
    }
    let fake = Fake::with(rows);
    {
        let mut s = fake.0.lock().unwrap();
        s.queue_running = true;
        s.retry = Some(hd_core::manager::RetryRound { number: 2, times: 3, failed: 3, to_retry: 2, wait: "4:12".into() });
        for id in [2, 4] {
            s.retry_hovers.insert(id, "Failed (connection reset). Retry 2 of 3 starts in 4:12, when the queue's failed downloads go back in it".into());
        }
    }
    fake
}

/// §11.2 and design/desktop/pelican-features main-retry: the footer offers Retry Now and Stop Retrying while the
/// queue waits for a round, a waiting row's hover says when its round starts, and Stop Retrying ends the rounds.
#[test]
fn a_queue_waiting_for_a_retry_offers_retry_now_and_stop_retrying() {
    let mut pictures = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut h = harness(&waiting_for_retries(), theme);
        row_named!(h, "Big Buck Bunny.mp4").click();
        h.run_steps(3);
        picture(&mut h, &format!("main_window/retry_{}_{suffix}", common::SYSTEM), &mut pictures);
        for (name, words) in [("stop", t::STOP_RETRYING()), ("now", t::RETRY_NOW())] {
            h.get_by_label(words).hover();
            h.run_steps(4);
            picture(&mut h, &format!("main_window/retry_hover_{name}_{}_{suffix}", common::SYSTEM), &mut pictures);
        }
        h.get_all_by_label("Failed · retry 2 of 3 in 4:12").next().unwrap().hover();
        h.run_steps(4);
        picture(&mut h, &format!("main_window/retry_hover_status_{}_{suffix}", common::SYSTEM), &mut pictures);
    }
    let fake = waiting_for_retries();
    let mut h = harness(&fake, Theme::Light);
    assert_eq!(h.state().footer_text(), "0 active · Queue done · 3 failed, 2 to retry · retry 2 of 3 in 4:12");
    h.get_by_label(t::STOP_RETRYING()).hover();
    h.run_steps(4);
    h.get_by_label("Stop Retrying: no more retries; the 2 downloads stay failed");
    h.get_by_label(t::RETRY_NOW()).click();
    h.run_steps(2);
    assert_eq!(fake.calls(), ["retry_now"]);
    h.get_by_label(t::STOP_RETRYING()).click();
    h.run_steps(3);
    assert_eq!(fake.calls(), ["retry_now", "stop_retrying"]);
    assert!(h.query_by_label(t::STOP_RETRYING()).is_none() && h.query_by_label(t::RETRY_NOW()).is_none(), "no round left: no buttons");
}

/// A copy that can't be one the tests replace, offering 0.2.40 to 0.2.31; its address answers nothing.
fn updater() -> hdm_app::update::window::Updater {
    let install = hdm_app::update::replace::Install::Portable { exe: "/nonexistent/hdm-test/herbs-download-manager".into() };
    hdm_app::update::window::Updater::with(install, "0.2.31", "http://127.0.0.1:9/releases/latest")
}

fn release() -> hdm_app::update::Release {
    hdm_app::update::parse_release(
        r#"{"tag_name": "v0.2.40", "html_url": "https://github.com/dunkelherzmann/herbs-download-manager/releases/tag/v0.2.40", "body": "Faster starts.", "assets": []}"#,
    )
    .unwrap()
}

/// §18 and design/desktop/pelican-features main-update: Later leaves "Version 0.2.40 is available" with Update… in
/// the footer, and Update… opens the offer again.
#[test]
fn later_leaves_the_newer_version_in_the_footer_and_update_opens_it_again() {
    let put_off = |w: MainWindow| {
        let mut u = updater();
        u.put_off(release());
        w.with_updater(u)
    };
    let mut pictures = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut h = harness_of(&Fake::with(sample()), theme, 0.25, put_off);
        row_named!(h, "ubuntu-24.04-desktop-amd64.iso").click();
        h.run_steps(3);
        picture(&mut h, &format!("main_window/update_{}_{suffix}", common::SYSTEM), &mut pictures);
        h.get_by_label(t::UPDATE_BUTTON()).hover();
        h.run_steps(4);
        picture(&mut h, &format!("main_window/update_hover_{}_{suffix}", common::SYSTEM), &mut pictures);
    }
    let mut h = harness_of(&Fake::with(sample()), Theme::Light, 0.25, put_off);
    h.get_by_label("Version 0.2.40 is available");
    h.get_by_label(t::UPDATE_BUTTON()).hover();
    h.run_steps(4);
    h.get_by_label("Update: show what's new in 0.2.40 and update");
    assert!(!h.state().update_window_open());
    h.get_by_label(t::UPDATE_BUTTON()).click();
    h.run_steps(2);
    assert!(h.state().update_window_open(), "Update… shows the offer again");
    assert!(h.query_by_label(t::UPDATE_BUTTON()).is_none(), "the footer gives the offer back to the window");
}

/// ☰ ▸ Help ▸ Check for Updates… asks at once and shows the answer (here: none, as nothing answers).
#[test]
fn check_for_updates_in_help_asks_at_once() {
    let root = hd_core::scratch::Scratch::dir("hdm-app-window-check");
    let manager = hd_core::manager::Manager::open(&root.join("data")).unwrap();
    let mut pictures = SnapshotResults::new();
    pictures.extend(both("main_menu_help_check", |h| {
        h.get_by_role_and_label(Role::Button, t::MAIN_MENU()).click();
        h.run_steps(3);
        h.get_by_label(t::HELP()).hover();
        h.run_steps(4);
        h.get_by_label(t::CHECK_FOR_UPDATES()).hover();
        h.run_steps(4);
    }));
    let mut h = harness_of(&Fake::with(sample()), Theme::Light, 0.25, |w| w.with_manager(manager).with_updater(updater()));
    assert!(!h.state().update_window_open());
    h.get_by_role_and_label(Role::Button, t::MAIN_MENU()).click();
    h.run_steps(3);
    h.get_by_label(t::HELP()).hover();
    h.run_steps(4);
    h.get_by_label(t::CHECK_FOR_UPDATES()).click();
    h.run_steps(3);
    assert!(h.state().update_window_open(), "the check shows its window");
}

/// A downloading torrent of three files (id 20) and a sharing one of one file (id 21) beside the sample's rows.
fn torrent_fake() -> (Fake, hd_core::scratch::Scratch) {
    use hd_core::manager::{TorrentFile, TorrentView};
    let view = |names: &[&str], sharing: bool, ratio: f64, line: &str| TorrentView {
        hash: "0123456789abcdef0123456789abcdef01234567".into(),
        files: names.iter().enumerate().map(|(i, n)| TorrentFile { index: i, path: n.to_string(), size: 1_000_000_000, have: 0, chosen: true }).collect(),
        pieces_have: 0,
        pieces: 100,
        piece_map: Vec::new(),
        uploaded: 0,
        ratio,
        line: line.into(),
        peers: Vec::new(),
        trackers: Vec::new(),
        sharing,
    };
    // The sizes and line of the Download window's pictures of it (tests/torrent.rs).
    let mut blender = common::row(20, "Blender Open Movies", Status::Downloading);
    blender.status_text = "Downloading 37%".into();
    blender.downloaded = 1_384_156_000;
    blender.size = Some(3_702_156_000);
    blender.fraction = Some(0.374);
    blender.speed = 2_100_000;
    blender.time_left = Some((3_702_156_000 - 1_384_156_000) / 2_100_000);
    blender.connections_text = "14 peers (3 sending)".into();
    blender.connections_sort = 14;
    blender.mirrors_text = String::new();
    let mut sintel = common::row(21, "Sintel.mkv", Status::Finished);
    sintel.status_text = "Sharing · ↑ 180 KB/s".into();
    (sintel.downloaded, sintel.size) = (1_000_000_000, Some(1_000_000_000));
    // On the disk, so Open, Show in Finder, Rename and Move To apply to it as to any finished file.
    let folder = hd_core::scratch::Scratch::dir("hdm-app-window-sintel");
    let file = folder.join("Sintel.mkv");
    std::fs::write(&file, b"TEST").unwrap();
    sintel.path = Some(file);
    sintel.connections_text = "6 peers (0 sending)".into();
    sintel.connections_sort = 6;
    sintel.mirrors_text = String::new();
    let mut rows = sample();
    rows.extend([blender, sintel]);
    let fake = Fake::with(rows);
    {
        let mut s = fake.0.lock().unwrap();
        s.torrents.insert(20, view(&["a.mkv", "b.mkv", "c.mkv"], false, 0.0, "↓ 2.1 MB/s · ↑ 180 KB/s · 14 peers (3 sending)"));
        s.torrents.insert(21, view(&["Sintel.mkv"], true, 0.44, "↑ 180 KB/s · 6 peers (0 sending)"));
    }
    (fake, folder)
}

#[test]
fn stop_sharing_is_in_the_menu_of_a_sharing_torrent_only_and_stops_it() {
    let (fake, _sintel) = torrent_fake();
    let mut h = harness(&fake, Theme::Light);
    for plain in ["report.pdf", "Blender Open Movies"] {
        row_named!(h, plain).click_secondary();
        h.run_steps(4);
        assert!(h.query_by_label_contains(t::STOP_SHARING()).is_none(), "{plain} isn't sharing");
        h.key_press(Key::Escape);
        h.run_steps(3);
    }
    row_named!(h, "Sintel.mkv").click_secondary();
    h.run_steps(4);
    h.get_by_label(t::STOP_SHARING()).hover();
    h.run_steps(4);
    h.get_by_label(&t::STOP_SHARING_HOVER().replace("{ratio}", "0.4"));
    h.get_by_label(t::STOP_SHARING()).click();
    h.run_steps(3);
    assert!(fake.calls().contains(&"stop_sharing 21".to_string()), "{:?}", fake.calls());
}

#[test]
fn a_torrents_status_hover_joins_its_status_and_its_line() {
    let (fake, _sintel) = torrent_fake();
    let mut h = harness(&fake, Theme::Light);
    h.get_by_label("Downloading 37%").hover();
    h.run_steps(4);
    h.get_by_label("Downloading 37%: ↓ 2.1 MB/s · ↑ 180 KB/s · 14 peers (3 sending)");
}

#[test]
fn a_torrents_connections_cell_reads_its_peers_with_who_sends_in_its_hover() {
    let (fake, _sintel) = torrent_fake();
    let mut h = harness(&fake, Theme::Light);
    assert!(h.query_by_label("14 peers (3 sending)").is_none(), "the short form in the cell");
    h.get_by_label("14 peers").hover();
    h.run_steps(4);
    h.get_by_label("14 peers (3 sending)");
    h.get_by_label("6 peers");
}

#[test]
fn torrent_rows_are_pictured_with_stop_sharing_in_the_menu() {
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let (fake, _sintel) = torrent_fake();
        let mut h = harness(&fake, theme);
        // Tall enough for the whole menu under the row, as main-torrent.png draws it (a short window pushes it up over
        // the row, as any system's menu does).
        h.set_size(vec2(hdm_app::FIRST_SIZE[0], hdm_app::FIRST_SIZE[1] + 160.0));
        h.run_steps(3);
        row_named!(h, "Sintel.mkv").click_secondary();
        h.run_steps(4);
        h.get_by_label(t::STOP_SHARING()).hover();
        h.run_steps(4);
        picture(&mut h, &format!("main_window/torrent_rows_menu_{}_{suffix}", common::SYSTEM), &mut results);
    }
}

/// The first width fits a narrow screen with a 40 margin, and is the mockup's on a wide one.
#[test]
fn the_first_width_keeps_a_margin_on_a_narrow_screen() {
    assert_eq!(hdm_app::first_width(1280.0), 1240.0);
    assert_eq!(hdm_app::first_width(1351.0), 1311.0);
    assert_eq!(hdm_app::first_width(1352.0), hdm_app::FIRST_SIZE[0]);
    assert_eq!(hdm_app::first_width(2560.0), hdm_app::FIRST_SIZE[0]);
    assert_eq!(hdm_app::first_width(700.0), 760.0, "never under the window's least width");
}

// ---- Unpacking archives (§20 of Part I) ----

/// The sample list with four archives: one finished and not unpacked, one unpacking, a split set waiting for its
/// parts, and one unpacked into its folder. `ask` puts "album.zip" waiting for a password, `wrong` after a wrong one.
fn unpack_fake(ask: bool, wrong: bool) -> Fake {
    use std::path::PathBuf;
    let folder = PathBuf::from("/Users/test/Downloads");
    let mut rows = sample();
    let mut add = |id: u64, name: &str, status: &str| {
        let mut r = common::row(id, name, Status::Finished);
        r.status_text = status.into();
        r.path = Some(folder.join(name));
        rows.push(r.clone());
        r
    };
    add(30, "album.zip", "Finished");
    add(31, "backup.7z", "Unpacking 45%");
    add(32, "holiday.7z.001", "Waiting for parts 2 and 3");
    add(33, "Photos.zip", "Finished · unpacked into Photos");
    rows.last_mut().unwrap().unpacked = Some(folder.join("Photos"));
    let fake = Fake::with(rows);
    {
        let mut s = fake.0.lock().unwrap();
        s.unpackable.extend([30, 33]);
        s.unpack_percent.insert(31, 45);
        if ask {
            s.asks.push(hd_core::manager::PasswordAsk { id: 30, name: "album.zip".into(), wrong, tries_left: if wrong { 2 } else { 3 } });
        }
    }
    fake
}

fn both_unpack(name: &str, ask: bool, wrong: bool, setup: impl Fn(&mut Harness<'_, App>)) -> SnapshotResults {
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut h = harness(&unpack_fake(ask, wrong), theme);
        setup(&mut h);
        picture(&mut h, &format!("main_window/{name}_{}_{suffix}", common::SYSTEM), &mut results);
    }
    results
}

#[test]
fn archives_show_unpacking_waiting_and_unpacked_and_unpack_is_in_their_menu_only() {
    let mut pictures = both_unpack("unpack_rows", false, false, |h| h.run_steps(3));
    pictures.extend(both_unpack("unpack_menu", false, false, |h| {
        h.run_steps(3);
        row_named!(h, "album.zip").click_secondary();
        h.run_steps(4);
        h.get_by_label(t::UNPACK()).hover();
        h.run_steps(8);
    }));
    let fake = unpack_fake(false, false);
    let mut h = harness(&fake, Theme::Light);
    h.run_steps(3);
    for plain in ["report.pdf", "backup.7z"] {
        row_named!(h, plain).click_secondary();
        h.run_steps(4);
        assert!(h.query_by_label(t::UNPACK()).is_none(), "{plain} can't be unpacked");
        h.key_press(Key::Escape);
        h.run_steps(3);
    }
    row_named!(h, "album.zip").click_secondary();
    h.run_steps(4);
    h.get_by_label(t::UNPACK()).click();
    h.run_steps(3);
    assert_eq!(fake.calls(), ["unpack [30]"]);
}

#[test]
fn a_failed_unpack_shows_its_cause_in_the_status_cell_and_whole_in_its_hover() {
    // The cell is one cut line; its hover holds the whole text, the cause and the next step (§20), as a failed
    // checksum's does.
    let text = hd_core::unpack::Failure::Damaged.message("broken.zip");
    let mut pictures = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut rows = sample();
        let mut r = common::row(34, "broken.zip", Status::Finished);
        r.status_text = text.clone();
        r.unpack_failed = true;
        rows.push(r);
        let mut h = harness(&Fake::with(rows), theme);
        h.run_steps(3);
        let before = h.query_all_by_label(&text).count();
        h.query_all_by_label(&text).next().unwrap().hover();
        h.run_steps(8);
        assert_eq!(h.query_all_by_label(&text).count(), before + 1, "its hover holds the whole text, once");
        picture(&mut h, &format!("main_window/hover_unpack_failed_{}_{suffix}", common::SYSTEM), &mut pictures);
    }
}

#[test]
fn an_unpacked_archive_says_where_its_folder_shows() {
    let fake = unpack_fake(false, false);
    let mut h = harness(&fake, Theme::Light);
    h.run_steps(3);
    let status = "Finished · unpacked into Photos";
    h.get_by_label(status).hover();
    h.run_steps(8);
    let show = System::CURRENT.show_in_folder();
    h.get_by_label(&fill(t::UNPACKED_STATUS_HOVER(), &[("status", status), ("show", show)]));
}

#[test]
fn an_archive_that_needs_a_password_asks_for_it_and_skip_leaves_it_packed() {
    let mut pictures = both_unpack("password_alert", true, false, |h| h.run_steps(3));
    pictures.extend(both_unpack("password_alert_wrong", true, true, |h| h.run_steps(3)));
    pictures.extend(both_unpack("hover_unpack_password", true, false, |h| {
        h.run_steps(3);
        h.get_by_role_and_label(Role::Button, t::UNPACK()).hover();
        h.run_steps(8);
    }));
    pictures.extend(both_unpack("hover_skip_unpack", true, false, |h| {
        h.run_steps(3);
        h.get_by_role_and_label(Role::Button, t::SKIP()).hover();
        h.run_steps(8);
    }));
    // Unpack gives the password typed.
    let fake = unpack_fake(true, false);
    let mut h = harness(&fake, Theme::Light);
    h.run_steps(3);
    assert!(matches!(h.state().dialog(), Some(Dialog::Password { id: 30, .. })));
    h.get_by_label(&hd_core::unpack::Failure::NeedsPassword.message("album.zip"));
    let buttons: Vec<f32> = [t::SKIP(), t::UNPACK()].iter().map(|l| h.get_by_role_and_label(Role::Button, l).rect().left()).collect();
    assert!(buttons[0] < buttons[1], "Skip first: {buttons:?}");
    assert!(h.query_by_label_contains("Wrong password").is_none());
    type_in(&mut h, t::PASSWORD_FIELD(), "secret");
    h.get_by_role_and_label(Role::Button, t::UNPACK()).click();
    h.run_steps(3);
    assert!(h.state().dialog().is_none());
    assert_eq!(fake.calls(), ["answer_password 30 Some(\"secret\")"]);
    // After a wrong one it says how many tries are left; Skip answers none.
    let fake = unpack_fake(true, true);
    let mut h = harness(&fake, Theme::Light);
    h.run_steps(3);
    h.get_by_label(&fill(t::PASSWORD_WRONG(), &[("n", "2")]));
    h.get_by_role_and_label(Role::Button, t::SKIP()).click();
    h.run_steps(3);
    assert!(h.state().dialog().is_none());
    assert_eq!(fake.calls(), ["answer_password 30 None"]);
}
