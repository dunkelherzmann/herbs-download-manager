//! Settings ▸ Connections' aria2 compatibility group (Part I §23; design/desktop/gd3-features,
//! settings-connections-aria2*.png): pictured in light and dark, and each change saved at once.

mod common;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotResults};
use hd_core::manager::Manager;
use hd_core::scratch::Scratch;
use hdm_app::text::settings as t;
use hdm_app::windows::settings::{Login, Page, SettingsWindow};

/// The token the pictures show (a real one is random).
const TOKEN: &str = "q7Xf2LmP9sR4tVw8";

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

/// An engine on a scratch folder of its own; the engine stops first (fields drop in order).
struct Engine {
    manager: Manager,
    _root: Scratch,
}

impl std::ops::Deref for Engine {
    type Target = Manager;
    fn deref(&self) -> &Manager {
        &self.manager
    }
}

fn manager(name: &str, on: bool, port: u16) -> Engine {
    let root = Scratch::dir(&format!("hdm-app-aria2-{name}"));
    let manager = Manager::open(&root.join("data")).unwrap();
    hdm_app::list::set_home_for_this_thread(Some("/Users/test".into()));
    let mut s = manager.settings();
    s.save_to = Some("/Users/test/Downloads".into());
    s.aria2 = hd_core::settings::Aria2 { on, port, token: if on { TOKEN.into() } else { String::new() } };
    manager.set_settings(s);
    Engine { manager, _root: root }
}

fn alone(manager: &Manager, theme: Theme) -> Harness<'static, Alone> {
    let system = if hd_core::language::current_code() == "es" { "es-ES" } else { "en-US" };
    hdm_app::text::pretend_system_languages(Some(&[system]));
    let login = Login { allowed: true, on: false, set: |_| Ok(()) };
    let mut window = SettingsWindow::with_login(manager.clone(), std::env::temp_dir().join("hdm-app-aria2-ext"), login);
    window.page = Page::Connections;
    let builder = Harness::builder()
        .with_size(hdm_app::windows::settings::SIZE)
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install);
    let mut h = builder.wgpu_setup(common::wgpu_setup()).build_eframe(|_| Alone { window, overflow: 0.0 });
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

fn both(name: &str, results: &mut SnapshotResults, on: bool, port: u16, setup: impl Fn(&mut Harness<'_, Alone>)) {
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let m = manager(&format!("{name}-{suffix}"), on, port);
        let mut h = alone(&m, theme);
        setup(&mut h);
        fit(&mut h);
        let name = format!("settings/{name}_{}_{suffix}", common::SYSTEM);
        h.snapshot(&name);
        common::check_controls(&h, &name);
        if !name.contains("hover") && !name.contains("question") {
            common::assert_no_overlaps(&h, &name);
        }
        results.extend(h.take_snapshot_results());
    }
}

fn hover(h: &mut Harness<'_, Alone>, role: Role, label: &str) {
    h.get_by_role_and_label(role, label).hover();
    h.run_steps(4);
}

#[test]
fn the_aria2_group_is_pictured_on_off_and_with_its_hovers_and_question() {
    let mut results = SnapshotResults::new();
    both("connections_aria2", &mut results, true, 6800, |_| {});
    // Off (as it starts): the rows dimmed, and the switch's hover text.
    both("hover_aria2_accept", &mut results, false, 6800, |h| hover(h, Role::CheckBox, t::ARIA2_ACCEPT()));
    both("hover_aria2_new_token", &mut results, true, 6800, |h| hover(h, Role::Button, t::ARIA2_NEW_TOKEN()));
    both("hover_aria2_port", &mut results, true, 6800, |h| hover(h, Role::TextInput, "Port"));
    both("connections_aria2_new_token_question", &mut results, true, 6800, |h| {
        h.get_by_role_and_label(Role::Button, t::ARIA2_NEW_TOKEN()).click();
        h.run_steps(4);
    });
    // A port that isn't one.
    both("connections_aria2_port_range", &mut results, true, 6800, |h| {
        h.state_mut().window.aria2_port = "80".into();
        h.run_steps(2);
    });
}

/// The port in use, as the app's address finds it: another app holds it, and nothing listens until it changes.
#[test]
fn a_port_in_use_turns_the_field_red_with_another_to_try() {
    let taken = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    let m = manager("in-use", true, port);
    hd_core::aria2::start(&m, std::env::temp_dir());
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while hd_core::aria2::state() != hd_core::aria2::State::PortInUse(port) {
        assert!(std::time::Instant::now() < until, "{:?}", hd_core::aria2::state());
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let mut h = alone(&m, Theme::Light);
    h.run_steps(2);
    let words = hdm_app::text::text_with("desktop.settings.aria2.portInUse", &[("port", &port.to_string()), ("next", &(port + 1).to_string())]);
    h.get_by_label(&words);
    // Off: the address lets the port go, and the message goes with it.
    let mut s = m.settings();
    s.aria2.on = false;
    m.set_settings(s);
    while hd_core::aria2::state() != hd_core::aria2::State::Off {
        assert!(std::time::Instant::now() < until, "{:?}", hd_core::aria2::state());
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    drop(taken);
}

#[test]
fn turning_it_on_makes_a_token_and_new_token_asks_first() {
    let m = manager("switch", false, 6800);
    let mut h = alone(&m, Theme::Light);
    assert!(h.get_by_role_and_label(Role::Button, t::ARIA2_NEW_TOKEN()).accesskit_node().is_disabled(), "dimmed while off");
    h.get_by_role_and_label(Role::CheckBox, t::ARIA2_ACCEPT()).click();
    h.run_steps(2);
    let first = m.settings().aria2;
    assert!(first.on);
    assert_eq!(first.token.len(), 16, "made the first time it's on");
    assert_eq!(first.port, 6800);

    // Off and on again keeps the token.
    h.get_by_role_and_label(Role::CheckBox, t::ARIA2_ACCEPT()).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::CheckBox, t::ARIA2_ACCEPT()).click();
    h.run_steps(2);
    assert_eq!(m.settings().aria2.token, first.token);

    // New Token asks; Cancel keeps the token, New Token makes another.
    h.get_by_role_and_label(Role::Button, t::ARIA2_NEW_TOKEN()).click();
    h.run_steps(3);
    h.get_by_label(t::ARIA2_NEW_TOKEN_TITLE());
    h.get_by_role_and_label(Role::Button, t::ARIA2_CANCEL()).click();
    h.run_steps(3);
    assert!(h.query_by_label(t::ARIA2_NEW_TOKEN_TITLE()).is_none());
    assert_eq!(m.settings().aria2.token, first.token);
    h.get_by_role_and_label(Role::Button, t::ARIA2_NEW_TOKEN()).click();
    h.run_steps(3);
    let buttons: Vec<_> = h.query_all_by_role_and_label(Role::Button, t::ARIA2_NEW_TOKEN()).collect();
    buttons.last().unwrap().click();
    h.run_steps(3);
    let second = m.settings().aria2.token;
    assert!(second.len() == 16 && second != first.token, "a new one");

    // A port is used once Return is pressed; one that isn't a port is never saved.
    h.get_by_role_and_label(Role::TextInput, "Port").click();
    h.run_steps(2);
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.get_by_role_and_label(Role::TextInput, "Port").type_text("6801");
    h.run_steps(2);
    assert_eq!(m.settings().aria2.port, 6800, "not while typing");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(m.settings().aria2.port, 6801);
    h.get_by_role_and_label(Role::TextInput, "Port").click();
    h.run_steps(2);
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.get_by_role_and_label(Role::TextInput, "Port").type_text("80");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(m.settings().aria2.port, 6801, "80 isn't taken");
    h.get_by_label(t::ARIA2_PORT_RANGE());
}
