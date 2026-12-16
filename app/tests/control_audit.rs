//! The control audit (enhancements.md, "Every control explains itself, checked by a test"): each window is drawn
//! on its own, in English, and its AccessKit tree is walked for four faults:
//!
//! - `no_label`: a control (button, field, box, tab, link…) with no accessible name;
//! - `no_hover`: an enabled control with no hover text (egui gives `on_hover_text` to AccessKit as the description;
//!   a disabled control's own hover text isn't, so disabled ones aren't counted);
//! - `small`: a control narrower or shorter than `MIN_TARGET` points;
//! - `banned`: a text anywhere in the window using a word from `BANNED`.
//!
//! `tests/control-audit-baseline.json` holds today's count of each, per window: a count above it fails, so nothing
//! new slips in; a count below it is printed with how to lower the baseline. It holds the highest count of the
//! three systems, so a fix lowers it once each system has run.

mod common;

use std::collections::BTreeMap;

use common::{Fake, noon, sample};
use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use hd_core::manager::Manager;
use hd_core::scratch::Scratch;
use hdm_app::main_window::MainWindow;
use hdm_app::system::System;
use hdm_app::windows::download::{DownloadWindow, Tab};
use hdm_app::windows::settings::{Login, Page, SettingsWindow};
use hdm_app::windows::{Kind, Open};

/// The smallest target, in points, either way: WCAG 2.2's Target Size (Minimum), 2.5.8 (24 × 24 CSS px).
/// design.md names no desktop minimum; the egui theme's row is 26 points tall (theme.rs `interact_size`).
const MIN_TARGET: f64 = 24.0;

/// Words UI text never uses: marketing and filler (the LibreGet study's "banned marketing words", and the
/// humanizer's list of overused words).
const BANNED: &[&str] = &[
    "seamless", "seamlessly", "effortless", "effortlessly", "blazing", "lightning-fast", "supercharge", "unleash",
    "empower", "revolutionary", "magical", "cutting-edge", "robust", "leverage", "utilize", "delve", "crucial",
    "pivotal", "vibrant", "showcase", "tapestry", "testament", "elevate", "streamline", "oops", "whoops",
];

const FAULTS: [&str; 4] = ["no_label", "no_hover", "small", "banned"];

fn control(r: Role) -> bool {
    matches!(
        r,
        Role::Button
            | Role::DefaultButton
            | Role::CheckBox
            | Role::RadioButton
            | Role::ComboBox
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::SpinButton
            | Role::Slider
            | Role::Switch
            | Role::Tab
            | Role::Link
            | Role::MenuItem
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
    )
}

/// A label's text run repeats the label's words: counted once, on the label.
fn role_is_run(r: Role) -> bool {
    r == Role::TextRun
}

fn banned_in(text: &str) -> usize {
    let lower = text.to_lowercase();
    lower
        .split(|c: char| !(c.is_alphanumeric() || c == '-'))
        .filter(|w| BANNED.contains(&w.trim_matches('-')) || BANNED.contains(w))
        .count()
}

/// The window's faults, each with the controls that have it (for the message).
fn audit<S>(h: &Harness<'_, S>) -> BTreeMap<&'static str, Vec<String>> {
    let scale = f64::from(h.ctx.pixels_per_point());
    let mut found: BTreeMap<&'static str, Vec<String>> = FAULTS.iter().map(|f| (*f, Vec::new())).collect();
    let mut waiting: Vec<_> = h.root().children().collect();
    while let Some(node) = waiting.pop() {
        waiting.extend(node.children());
        let a = node.accesskit_node();
        if a.is_hidden() || role_is_run(a.role()) {
            continue;
        }
        let label = a.label().unwrap_or_default();
        let value = a.value().unwrap_or_default();
        let hover = a.description().unwrap_or_default();
        let role = a.role();
        let what = format!("{role:?} {:?}", if label.is_empty() { &value } else { &label });
        let words = banned_in(&label) + banned_in(&value) + banned_in(&hover);
        for _ in 0..words {
            found.get_mut("banned").unwrap().push(what.clone());
        }
        if !control(role) {
            continue;
        }
        let Some(rect) = a.bounding_box() else { continue };
        let (w, hh) = (rect.width() / scale, rect.height() / scale);
        if !(w.is_finite() && hh.is_finite()) || w <= 0.5 || hh <= 0.5 {
            continue; // not on screen: scrolled away or folded
        }
        if label.trim().is_empty() && a.labelled_by().next().is_none() {
            found.get_mut("no_label").unwrap().push(what.clone());
        }
        if hover.trim().is_empty() && !a.is_disabled() {
            found.get_mut("no_hover").unwrap().push(what.clone());
        }
        if w < MIN_TARGET || hh < MIN_TARGET {
            found.get_mut("small").unwrap().push(format!("{what} {w:.0}×{hh:.0}"));
        }
    }
    found
}

fn builder<S>(size: egui::Vec2) -> egui_kittest::HarnessBuilder<S> {
    Harness::builder()
        .with_size(size)
        .with_pixels_per_point(2.0)
        .with_theme(Theme::Light)
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install)
}

struct Main(MainWindow);

impl eframe::App for Main {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.draw(ui);
    }
}

/// One of the other windows on its own, as its viewport draws it.
struct Alone(Open);

impl eframe::App for Alone {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let fill = hdm_app::theme::of(ui).content;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16))).show(ui, |ui| {
            let _ = self.0.ui(ui);
        });
    }
}

fn alone(kind: Kind, size: egui::Vec2) -> BTreeMap<&'static str, Vec<String>> {
    let mut h = builder(size).build_eframe(|_| Alone(Open::new(kind)));
    h.run_steps(3);
    audit(&h)
}

fn compare(counted: &BTreeMap<String, BTreeMap<&'static str, Vec<String>>>) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/control-audit-baseline.json");
    let counts: BTreeMap<&str, BTreeMap<&str, usize>> =
        counted.iter().map(|(w, f)| (w.as_str(), f.iter().map(|(k, v)| (*k, v.len())).collect())).collect();
    let mut table = String::new();
    for (w, f) in &counts {
        table.push_str(&format!("  {w}: {}\n", FAULTS.map(|k| format!("{k} {}", f[k])).join(", ")));
    }
    eprintln!("control audit ({}):\n{table}", common::SYSTEM);
    if std::env::var("CONTROL_AUDIT_LIST").is_ok_and(|v| v == "1") {
        eprintln!("{counted:#?}");
    }
    if std::env::var("CONTROL_AUDIT_WRITE").is_ok_and(|v| v == "1") {
        std::fs::write(&path, serde_json::to_string_pretty(&counts).unwrap() + "\n").unwrap();
        return;
    }
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let baseline: BTreeMap<String, BTreeMap<String, usize>> = serde_json::from_str(&text).unwrap();
    let mut above = Vec::new();
    for (w, f) in &counts {
        let Some(base) = baseline.get(*w) else {
            above.push(format!("{w}: a window the baseline doesn't list; add it with its counts"));
            continue;
        };
        for k in FAULTS {
            let (now, was) = (f[k], base.get(k).copied().unwrap_or(0));
            if now > was {
                above.push(format!("{w} {k}: {now}, above the baseline's {was}: {:#?}", counted[*w][k]));
            } else if now < was {
                eprintln!("{w} {k}: {now}, below the baseline's {was}: lower it in {} once every system counts {now} or fewer", path.display());
            }
        }
    }
    assert!(above.is_empty(), "the control audit found more faults than {} allows:\n{}", path.display(), above.join("\n"));
}

#[test]
fn every_window_has_no_more_unexplained_controls_than_its_baseline() {
    hd_core::language::set_for_this_thread(Some("en"));
    hdm_app::text::pretend_system_languages(Some(&["en-US"]));
    hdm_app::list::set_home_for_this_thread(Some("/Users/test".into()));
    let root = Scratch::dir("hdm-app-control-audit");
    let manager = Manager::open(&root.join("data")).unwrap();
    let mut s = manager.settings();
    s.save_to = Some("/Users/test/Downloads".into());
    manager.set_settings(s);

    let mut counted: BTreeMap<String, BTreeMap<&'static str, Vec<String>>> = BTreeMap::new();

    let fake = Fake::with(sample());
    let window = MainWindow::new(Box::new(fake.clone()), System::CURRENT).with_clipboard(|| None).with_clock(noon).with_home(Some("/Users/test".into()));
    let mut h = builder(egui::vec2(hdm_app::FIRST_SIZE[0], hdm_app::FIRST_SIZE[1])).build_eframe(|_| Main(window));
    h.run_steps(3);
    counted.insert("main".into(), audit(&h));
    drop(h);

    use hdm_app::windows::{about, add_links, batch, download, new_download, settings};
    counted.insert("about".into(), alone(Kind::About, about::SIZE));
    counted.insert("batch".into(), alone(Kind::Batch(batch::Batch::new()), batch::SIZE));
    counted.insert(
        "new_download".into(),
        alone(Kind::NewDownload(new_download::NewDownload::new(manager.clone(), Some("https://example.com/TEST.zip".into()))), new_download::SIZE),
    );
    counted.insert(
        "add_links".into(),
        alone(
            Kind::AddLinks(add_links::AddLinks::new(manager.clone(), vec!["https://example.com/TEST-1.zip".into(), "https://example.com/TEST-2.mp4".into()])),
            add_links::SIZE,
        ),
    );
    let id = sample()[0].id;
    for tab in Tab::ALL {
        let engine: std::rc::Rc<dyn hdm_app::engine::Engine> = std::rc::Rc::new(fake.clone());
        let w = DownloadWindow::new(engine, System::CURRENT, id, tab).with_clock(noon);
        counted.insert(format!("download/{}", format!("{tab:?}").to_lowercase()), alone(Kind::Download(w), download::SIZE));
    }
    for page in Page::ALL {
        let login = Login { allowed: true, on: false, set: |_| Ok(()) };
        let mut w = SettingsWindow::with_login(manager.clone(), root.join("settings-ext"), login);
        w.page = page;
        let size = egui::vec2(settings::SIZE.x, settings::SIZE.y.max(900.0));
        counted.insert(format!("settings/{}", format!("{page:?}").to_lowercase()), alone(Kind::Settings(w), size));
    }

    hd_core::language::set_for_this_thread(None);
    hdm_app::text::pretend_system_languages(None);
    compare(&counted);
}

/// The audit itself: a window made with one of each fault is counted as having it, and a good control isn't.
#[test]
fn the_audit_finds_each_fault() {
    struct Bad;
    impl eframe::App for Bad {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            egui::CentralPanel::default().show(ui, |ui| {
                // Good: named, explained, 120 × 30.
                ui.add_sized([120.0, 30.0], egui::Button::new("TEST good")).on_hover_text("TEST explains itself");
                // No hover text.
                ui.add_sized([120.0, 30.0], egui::Button::new("TEST unexplained"));
                // Too small.
                ui.add(egui::Button::new("x").small()).on_hover_text("TEST tiny");
                // No name: a field with nothing to say what it is.
                let mut s = String::new();
                ui.add_sized([120.0, 30.0], egui::TextEdit::singleline(&mut s)).on_hover_text("");
                // A banned word.
                ui.label("TEST a seamless label");
                ui.add_sized([120.0, 30.0], egui::Button::new("TEST hover")).on_hover_text("TEST a robust hover text");
            });
        }
    }
    // kittest refuses a control with no name itself; off here, so the audit is shown to count one.
    let mut h = builder(egui::vec2(400.0, 300.0)).with_accessibility_check(false).build_eframe(|_| Bad);
    h.run_steps(3);
    let found = audit(&h);
    let n = |k: &str| found[k].len();
    assert_eq!(n("banned"), 2, "{found:#?}");
    assert_eq!(n("small"), 1, "{found:#?}");
    assert!(found["small"][0].contains("\"x\""), "{found:#?}");
    assert_eq!(n("no_label"), 1, "{found:#?}");
    assert!(found["no_hover"].iter().any(|c| c.contains("TEST unexplained")), "{found:#?}");
    assert!(!found["no_hover"].iter().any(|c| c.contains("TEST good")), "{found:#?}");
}
