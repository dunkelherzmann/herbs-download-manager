//! Settings ▸ General's Language group (design/desktop/gd3-features P1–P5): the pop-up, Remove, Export and Import,
//! and the app speaking the language picked. Picking a language changes the whole app's words, so these tests run in a
//! process of their own and one at a time (`LOCK`), each going back to English when it ends.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use egui::accesskit::Role;
use egui::Theme;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotResults};
use hd_core::manager::Manager;
use hd_core::scratch::Scratch;
use hdm_app::text::{self, main_window as mw, settings as t};
use hdm_app::windows::settings::{LanguageAlert, Login, Page, SettingsWindow};

static LOCK: Mutex<()> = Mutex::new(());

/// One test's data folder and engine, English again when it ends.
struct Data {
    manager: Manager,
    dir: PathBuf,
    _root: Scratch,
    _turn: std::sync::MutexGuard<'static, ()>,
}

impl Drop for Data {
    fn drop(&mut self) {
        hd_core::language::set(&self.dir, "en");
    }
}

fn data(name: &str) -> Data {
    let turn = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = Scratch::dir(&format!("hdm-app-language-{name}"));
    let dir = root.join("data");
    let manager = Manager::open(&dir).unwrap();
    hdm_app::list::set_home_for_this_thread(Some("/Users/test".into()));
    let mut s = manager.settings();
    s.save_to = Some("/Users/test/Downloads".into());
    manager.set_settings(s);
    hd_core::language::set(&dir, "en");
    // An English system on every machine (the Windows one is Spanish), so the pictures agree.
    text::pretend_system_languages(Some(&["en-US"]));
    Data { manager, dir, _root: root, _turn: turn }
}

/// A German file made from the exported English one: two texts translated, one whose placeholder was renamed and one
/// key the app doesn't have.
fn german(dir: &Path) -> PathBuf {
    let english: serde_json::Map<String, serde_json::Value> = serde_json::from_str(hd_core::language::ENGLISH_FILE).unwrap();
    assert!(english.contains_key("desktop.main.pause") && english.contains_key("desktop.settings.title"));
    let json = serde_json::json!({
        "language.code": "de",
        "language.name": "Deutsch",
        "desktop.main.pause": "Anhalten",
        "desktop.settings.title": "Einstellungen",
        "desktop.main.withKey": "{hinweis} ({key})",
        "desktop.main.oldExport": "Alt",
    });
    let file = dir.join("Herb's DM - Deutsch.json");
    std::fs::write(&file, serde_json::to_string_pretty(&json).unwrap()).unwrap();
    file
}

struct Alone {
    window: SettingsWindow,
    overflow: f32,
}

impl eframe::App for Alone {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let fill = hdm_app::theme::of(ui).content;
        egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            self.overflow = self.window.ui(ui);
        });
    }
}

fn alone(data: &Data, theme: Theme) -> Harness<'static, Alone> {
    let login = Login { allowed: true, on: false, set: |_| Ok(()) };
    let mut window = SettingsWindow::with_login(data.manager.clone(), data.dir.clone(), login);
    window.page = Page::General;
    let builder = Harness::builder()
        .with_size(hdm_app::windows::settings::SIZE)
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install);
    let builder = builder.wgpu_setup(common::wgpu_setup());
    let mut h = builder.build_eframe(|_| Alone { window, overflow: 0.0 });
    h.run_steps(3);
    fit(&mut h);
    h
}

/// As the app does: the window as tall as the page shown.
fn fit(h: &mut Harness<'_, Alone>) {
    let size = h.state().window.size();
    h.set_size(size);
    h.run_steps(3);
    let overflow = h.state().overflow;
    if overflow > 0.5 {
        h.set_size(size + egui::vec2(0.0, overflow.ceil()));
        h.run_steps(3);
    }
}

/// The page set up by `setup`, pictured in light and dark as settings/language_NAME.
fn both(name: &str, results: &mut SnapshotResults, setup: impl Fn(&Data, &mut Harness<'_, Alone>)) {
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let d = data(&format!("{name}-{suffix}"));
        let mut h = alone(&d, theme);
        setup(&d, &mut h);
        fit(&mut h);
        let name = format!("settings/language_{name}_{}_{suffix}", common::SYSTEM);
        h.snapshot(&name);
        common::check_controls(&h, &name);
        // Menus, hover texts and alerts lie over the page on purpose.
        let over = name.contains("hover") || name.contains("menu") || ["imported", "remove_question", "refused"].iter().any(|a| name.contains(a));
        if !over {
            common::assert_no_overlaps(&h, &name);
        }
        results.extend(h.take_snapshot_results());
        drop(h);
    }
}

/// Follow the System's line in the pop-up: it names the system's language, which differs between the test machines.
fn follow_the_system(d: &Data) -> String {
    let code = text::system_language(&d.dir);
    let name = hd_core::language::list(&d.dir).into_iter().find(|l| l.code == code).map(|l| l.name).unwrap_or(code);
    text::text("desktop.language.follow").replace("{language}", &name)
}

fn import_german(d: &Data, h: &mut Harness<'_, Alone>) {
    let file = german(&d.dir);
    h.state_mut().window.import_language(&file);
    h.run_steps(3);
}

#[test]
fn the_language_group_is_pictured_with_its_menu_alerts_and_hover_texts() {
    let mut results = SnapshotResults::new();
    // The pop-up open, Deutsch imported, Follow the System's hover text beside it.
    both("menu", &mut results, |d, h| {
        hd_core::language::import(&d.dir, &std::fs::read_to_string(german(&d.dir)).unwrap()).unwrap();
        h.run_steps(2);
        h.get_by_role_and_label(Role::ComboBox, "Language").click();
        h.run_steps(2);
        h.get_by_label(&follow_the_system(d)).hover();
        h.run_steps(4);
    });
    both("hover_export", &mut results, |_, h| {
        h.get_by_label("Export English Language File…").hover();
        h.run_steps(8);
    });
    both("hover_remove_dimmed", &mut results, |_, h| {
        h.get_by_label("Remove").hover();
        h.run_steps(8);
    });
    // Imported: its result, then (OK pressed) Deutsch chosen with Remove's hover text.
    both("imported", &mut results, |d, h| import_german(d, h));
    // About 30 texts left out: the box scrolls inside the alert.
    both("imported_many", &mut results, |d, h| {
        let english: serde_json::Map<String, serde_json::Value> = serde_json::from_str(hd_core::language::ENGLISH_FILE).unwrap();
        let mut json = serde_json::Map::new();
        json.insert("language.code".into(), "de".into());
        json.insert("language.name".into(), "Deutsch".into());
        json.insert("desktop.main.pause".into(), "Anhalten".into());
        for (i, key) in english.keys().filter(|k| !k.starts_with("language.")).take(15).enumerate() {
            json.insert(format!("{key}.old{i}"), "Alt".into());
        }
        for key in english.iter().filter(|(_, v)| v.as_str().is_some_and(|t| t.contains('{'))).map(|(k, _)| k).take(15) {
            json.insert(key.clone(), "{falsch}".into());
        }
        let file = d.dir.join("Herb's DM - Deutsch.json");
        std::fs::write(&file, serde_json::to_string_pretty(&json).unwrap()).unwrap();
        h.state_mut().window.import_language(&file);
        h.run_steps(3);
    });
    both("hover_remove", &mut results, |d, h| {
        import_german(d, h);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        h.get_by_label("Remove").hover();
        h.run_steps(8);
    });
    both("remove_question", &mut results, |d, h| {
        import_german(d, h);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        h.get_by_label("Remove").click();
        h.run_steps(3);
    });
    both("refused", &mut results, |d, h| {
        let file = d.dir.join("Herb's DM - Deutsch.json");
        std::fs::write(&file, "{\n  \"language.code\": \"de\"\n  \"desktop.main.pause\": \"Anhalten\"\n}").unwrap();
        h.state_mut().window.import_language(&file);
        h.run_steps(3);
    });
    // Export's hover text and a refused file's alert in Spanish, where the words run longer.
    both("hover_export_es", &mut results, |_, h| {
        h.state_mut().window.pick_language(Some("es"));
        h.run_steps(3);
        h.get_by_label(&text::text("desktop.language.export")).hover();
        h.run_steps(8);
    });
    both("refused_es", &mut results, |d, h| {
        h.state_mut().window.pick_language(Some("es"));
        let file = d.dir.join("Herb's DM - Deutsch.json");
        std::fs::write(&file, "{\n  \"language.code\": \"de\"\n  \"desktop.main.pause\": \"Anhalten\"\n}").unwrap();
        h.state_mut().window.import_language(&file);
        h.run_steps(3);
    });
    // The group in Spanish, the whole page with it.
    both("spanish", &mut results, |d, h| {
        h.state_mut().window.pick_language(Some("es"));
        assert_eq!(text::picked(&d.dir).as_deref(), Some("es"));
        h.run_steps(3);
    });
}

#[test]
fn an_import_names_what_it_left_out_and_the_whole_app_speaks_it() {
    let d = data("import");
    let mut h = alone(&d, Theme::Light);
    assert_eq!(mw::PAUSE(), "Pause");
    import_german(&d, &mut h);
    let Some(LanguageAlert::Imported(report)) = h.state().window.language_alert.clone() else { panic!("no import result") };
    assert_eq!((report.code.as_str(), report.name.as_str(), report.translated), ("de", "Deutsch", 2));
    assert_eq!(report.wrong_places, ["desktop.main.withKey"], "a renamed placeholder is left out");
    assert_eq!(report.unknown, ["desktop.main.oldExport"], "a key the app doesn't have is skipped");
    h.get_by_label("Deutsch imported");
    h.get_by_label("desktop.main.withKey");
    // Picked at once: the main window's and Settings' words change, and English shows where it has none.
    assert_eq!(text::picked(&d.dir).as_deref(), Some("de"));
    assert_eq!((mw::PAUSE(), t::TITLE(), mw::RESUME()), ("Anhalten", "Einstellungen", "Resume"));
    assert_eq!(mw::WITH_KEY(), "{hover} ({key})", "the text left out shows in English");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().window.language_alert, None, "OK closes it");
    h.get_by_role_and_label(Role::ComboBox, "Language");
    h.get_by_label(&format!("Imported · 2 of {} texts translated, the rest in English", hdm_app::windows::download::grouped(report.total as u64)));
}

#[test]
fn a_file_that_isnt_a_language_file_is_refused_with_why_and_nothing_changes() {
    let d = data("refused");
    let mut h = alone(&d, Theme::Light);
    let file = d.dir.join("notes.json");
    std::fs::write(&file, "[1, 2]").unwrap();
    h.state_mut().window.import_language(&file);
    h.run_steps(3);
    let Some(LanguageAlert::Refused { file, why }) = h.state().window.language_alert.clone() else { panic!("not refused") };
    assert_eq!(file, "notes.json");
    assert!(why.starts_with("This isn't a language file"), "{why}");
    h.get_by_label("“notes.json” wasn't imported");
    assert_eq!(text::picked(&d.dir), None);
    assert!(hd_core::language::list(&d.dir).iter().all(|l| !l.imported));
    let missing = d.dir.join("gone.json");
    h.state_mut().window.import_language(&missing);
    let Some(LanguageAlert::Refused { why, .. }) = h.state().window.language_alert.clone() else { panic!("not refused") };
    assert!(why.starts_with("It couldn't be read"), "{why}");
}

#[test]
fn remove_asks_first_then_goes_back_to_follow_the_system() {
    let d = data("remove");
    let mut h = alone(&d, Theme::Light);
    assert!(h.get_by_label("Remove").accesskit_node().is_disabled(), "dimmed while a built-in language is in use");
    import_german(&d, &mut h);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    h.get_by_label("Remove").click();
    h.run_steps(3);
    assert_eq!(h.state().window.language_alert, Some(LanguageAlert::Remove("de".into(), "Deutsch".into())));
    h.get_by_label("Remove Deutsch?");
    // Esc is Cancel: Deutsch stays.
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!((h.state().window.language_alert.clone(), text::picked(&d.dir)), (None, Some("de".into())));
    h.get_by_label("Remove").click();
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(text::picked(&d.dir), None, "back to Follow the System");
    assert!(!d.dir.join("languages/de.json").exists());
    assert_eq!(hd_core::language::current_code(), text::system_language(&d.dir), "the system's language, as Follow the System gives it");
    // Now in the system's language, whichever the machine has: the pop-up is found by its label in that language.
    let label = text::text("desktop.language.label").trim_end_matches(':').to_string();
    assert_eq!(h.get_by_role_and_label(Role::ComboBox, &label).accesskit_node().value().as_deref(), Some(follow_the_system(&d).as_str()));
}

#[test]
fn export_saves_the_whole_english_file_and_a_failure_says_why() {
    let d = data("export");
    let mut h = alone(&d, Theme::Light);
    let file = d.dir.join("Herb's DM - English.json");
    h.state_mut().window.export_english(&file);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), hd_core::language::ENGLISH_FILE);
    let english: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    for key in ["desktop.main.pause", "desktop.settings.title", "desktop.update.title", "desktop.language.export", "desktop.add.downloadIt.hover"] {
        assert!(english.contains_key(key), "{key} isn't in the exported file");
    }
    assert_eq!(h.state().window.language_alert, None);
    h.state_mut().window.export_english(&d.dir.join("no such folder/English.json"));
    let Some(LanguageAlert::Failed { heading, .. }) = h.state().window.language_alert.clone() else { panic!("no failure") };
    assert_eq!(heading, "The English language file couldn't be saved");
}

#[test]
fn the_language_picked_is_kept_for_the_next_start_and_one_gone_falls_back() {
    let d = data("kept");
    text::pick(&d.dir, Some("es")).unwrap();
    assert_eq!((hd_core::language::current_code(), mw::PAUSE()), ("es".to_string(), "Pausar"));
    // The next start: English until the app reads what was picked.
    hd_core::language::set(&d.dir, "en");
    text::follow(&d.dir);
    assert_eq!(hd_core::language::current_code(), "es");
    // A language picked whose file is gone: the system's, as Follow the System gives it.
    std::fs::write(d.dir.join("language"), "de").unwrap();
    text::follow(&d.dir);
    assert_eq!(hd_core::language::current_code(), text::system_language(&d.dir));
    text::pick(&d.dir, None).unwrap();
    assert!(!d.dir.join("language").exists());
    assert_eq!(text::picked(&d.dir), None);
}

#[test]
fn each_language_change_is_counted_for_the_menu_bar() {
    let d = data("changes");
    let before = text::changes();
    text::pick(&d.dir, Some("es")).unwrap();
    text::pick(&d.dir, None).unwrap();
    assert_eq!(text::changes(), before + 2);
}

#[test]
fn follow_the_system_takes_a_new_system_language_while_the_app_runs() {
    let d = data("live");
    text::follow(&d.dir);
    let mut watch = text::SystemWatch::new();
    assert!(!watch.look(&d.dir), "the system's languages haven't changed");
    let before = text::changes();
    text::pretend_system_languages(Some(&["es-ES", "en-US"]));
    assert!(watch.look(&d.dir), "the system now speaks Spanish first");
    assert_eq!((hd_core::language::current_code(), mw::PAUSE()), ("es".to_string(), "Pausar"));
    assert_eq!(text::changes(), before + 1, "the menus hear of it once");
    assert!(!watch.look(&d.dir), "a change is taken once");
    // Another Spanish: the same language, nothing to redraw.
    text::pretend_system_languages(Some(&["es-MX"]));
    assert!(!watch.look(&d.dir));
    assert_eq!(text::changes(), before + 1);
}

#[test]
fn a_language_picked_stays_when_the_system_s_changes() {
    let d = data("live-picked");
    text::pick(&d.dir, Some("en")).unwrap();
    let mut watch = text::SystemWatch::new();
    let before = text::changes();
    text::pretend_system_languages(Some(&["es-ES"]));
    assert!(!watch.look(&d.dir), "English was picked, not Follow the System");
    assert_eq!((hd_core::language::current_code(), mw::PAUSE(), text::changes()), ("en".to_string(), "Pause", before));
    // Follow the System chosen afterwards speaks the system's language at once.
    text::pick(&d.dir, None).unwrap();
    assert_eq!(hd_core::language::current_code(), "es");
}
