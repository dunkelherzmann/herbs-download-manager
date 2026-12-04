//! Sign-ins (§ Sign-ins, design/desktop/sign-ins.png): pictured in light and dark with three saved sign-ins, and
//! its alerts in the order the Mac app asks them: a protection first, then the form; Delete asks; Lock and Unlock.

mod common;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotResults};
use hd_core::manager::Manager;
use hd_core::vault::{SignIn, State};
use hdm_app::text::sign_ins as t;
use hdm_app::windows::sign_ins::{Sheet, SignInsWindow};

struct Alone(SignInsWindow);

impl eframe::App for Alone {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let fill = hdm_app::theme::of(ui).content;
        egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            let _ = self.0.ui(ui);
        });
    }
}

fn manager(name: &str) -> Manager {
    let root = std::env::temp_dir().join(format!("hdm-app-sign-ins-{name}"));
    let _ = std::fs::remove_dir_all(&root);
    Manager::open(&root.join("data")).unwrap()
}

/// Three sign-ins, encrypted and unlocked, as the mockup shows them.
fn three(m: &Manager) {
    let vault = m.vault();
    vault.create_password("correct horse").unwrap();
    for (site, user, password, cookies, referer) in [
        ("example.com", "herb", "secret1", "session=abc", "https://example.com/"),
        ("files.example.org", "h.c", "secret2", "", ""),
        ("video.example.net", "", "", "id=9", ""),
    ] {
        vault.save_sign_in(SignIn { site: site.into(), user: user.into(), password: password.into(), cookies: cookies.into(), referer: referer.into() }).unwrap();
    }
}

fn alone(m: &Manager, theme: Theme, size: egui::Vec2) -> Harness<'static, Alone> {
    let window = SignInsWindow::new(m.clone());
    let builder = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_os(egui::os::OperatingSystem::Mac)
        .with_step_dt(0.25)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install);
    #[cfg(target_os = "macos")]
    let builder = builder.wgpu();
    let mut h = builder.build_eframe(|_| Alone(window));
    h.run_steps(3);
    h
}

/// Gives the field the keys, then types.
fn type_into(h: &mut Harness<'_, Alone>, name: &str, text: &str) {
    h.get_by_role_and_label(Role::TextInput, name).click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, name).type_text(text);
    h.run_steps(1);
}

fn sheet(h: &Harness<'_, Alone>) -> Option<Sheet> {
    h.state().0.sheet.clone()
}

fn both(name: &str, size: egui::Vec2, results: &mut SnapshotResults, setup: impl Fn(&mut Harness<'_, Alone>)) {
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let m = manager(&format!("{name}-{suffix}"));
        three(&m);
        let mut h = alone(&m, theme, size);
        setup(&mut h);
        #[cfg(target_os = "macos")]
        {
            let name = format!("sign_ins/{name}_{}_{suffix}", common::SYSTEM);
            h.snapshot(&name);
            common::write_controls(&h, &name);
            if !name.contains("hover") && !name.contains("alert") {
                common::assert_no_overlaps(&h, &name);
            }
            results.extend(h.take_snapshot_results());
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (&mut h, suffix, &results);
    }
}

#[test]
fn sign_ins_are_pictured_in_light_and_dark() {
    let mut results = SnapshotResults::new();
    both("sign_ins", hdm_app::windows::sign_ins::SIZE, &mut results, |h| {
        h.get_by_role_and_label(Role::Row, "example.com").click();
        h.run_steps(2);
    });
    both("edit_alert", hdm_app::windows::sign_ins::SIZE, &mut results, |h| {
        h.get_by_role_and_label(Role::Row, "example.com").click();
        h.run_steps(1);
        h.get_by_role_and_label(Role::Button, t::EDIT).click();
        h.run_steps(3);
    });
    both("add_alert", hdm_app::windows::sign_ins::SIZE, &mut results, |h| {
        h.get_by_role_and_label(Role::Button, t::ADD).click();
        h.run_steps(3);
    });
}

#[test]
fn the_list_hides_passwords_and_says_how_each_is_kept() {
    let m = manager("list");
    three(&m);
    let h = alone(&m, Theme::Light, hdm_app::windows::sign_ins::SIZE);
    for site in ["example.com", "files.example.org", "video.example.net"] {
        h.get_by_role_and_label(Role::Row, site);
    }
    for text in ["herb", "cookies, referer", "cookies", t::STATUS_UNLOCKED] {
        h.get_by_label(text);
    }
    assert_eq!(h.get_all_by_label(t::HIDDEN).count(), 2, "a blank password shows nothing");
    assert_eq!(h.get_all_by_label(t::ENCRYPTED).count(), 3);
    assert!(h.query_by_label("secret1").is_none());
    assert!(h.get_by_role_and_label(Role::Button, t::EDIT).accesskit_node().is_disabled(), "nothing selected");
    h.get_by_role_and_label(Role::Button, t::LOCK);
    h.get_by_role_and_label(Role::Button, t::CHANGE_PASSWORD);
}

#[test]
fn the_first_add_asks_for_a_protection_then_saves_the_sign_in_encrypted() {
    let m = manager("first");
    let mut h = alone(&m, Theme::Light, egui::vec2(680.0, 600.0));
    h.get_by_role_and_label(Role::Button, t::CREATE_PASSWORD);
    assert!(h.get_by_role_and_label(Role::Button, t::UNLOCK).accesskit_node().is_disabled(), "nothing to lock");
    h.get_by_role_and_label(Role::Button, t::ADD).click();
    h.run_steps(2);
    assert!(matches!(sheet(&h), Some(Sheet::Setup(_))));
    h.get_by_label(t::SETUP_HEADING);
    // Create Administrator Password… is the alert's last button (the list's own one is behind it).
    h.get_all_by_role_and_label(Role::Button, t::CREATE_PASSWORD).last().unwrap().click();
    h.run_steps(2);
    type_into(&mut h, t::NEW_LONG, "correct horse");
    type_into(&mut h, t::CONFIRM, "correct horses");
    h.run_steps(1);
    h.get_by_role_and_label(Role::Button, t::CREATE_BUTTON).click();
    h.run_steps(2);
    h.get_by_label_contains(t::NO_MATCH);
    type_into(&mut h, t::NEW_LONG, "correct horse");
    type_into(&mut h, t::CONFIRM, "correct horse");
    h.run_steps(1);
    h.get_by_role_and_label(Role::Button, t::CREATE_BUTTON).click();
    h.run_steps(2);
    assert_eq!(m.vault().state(), State::Unlocked);
    h.get_by_label(t::ADD_HEADING);
    type_into(&mut h, t::FIELD_SITE, "https://www.example.com/login");
    type_into(&mut h, t::FIELD_USER, "herb");
    type_into(&mut h, t::FIELD_PASSWORD, "secret");
    h.run_steps(1);
    h.get_by_role_and_label(Role::Button, t::SAVE).click();
    h.run_steps(2);
    assert_eq!(sheet(&h), None);
    let rows = m.vault().list();
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].site.as_str(), rows[0].user.as_str(), rows[0].password.as_deref(), rows[0].encrypted), ("example.com", "herb", Some("secret"), true));
    h.get_by_role_and_label(Role::Row, "example.com");
}

#[test]
fn not_now_leaves_nothing_saved() {
    let m = manager("not-now");
    let mut h = alone(&m, Theme::Light, egui::vec2(680.0, 600.0));
    h.get_by_role_and_label(Role::Button, t::ADD).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, t::NOT_NOW).click();
    h.run_steps(2);
    assert_eq!(sheet(&h), None);
    assert_eq!(m.vault().state(), State::NotChosen);
}

#[test]
fn delete_asks_and_cancel_is_first() {
    let m = manager("delete");
    three(&m);
    let mut h = alone(&m, Theme::Light, egui::vec2(680.0, 500.0));
    assert!(h.get_by_role_and_label(Role::Button, t::DELETE).accesskit_node().is_disabled());
    h.get_by_role_and_label(Role::Row, "files.example.org").click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::Button, t::DELETE).click();
    h.run_steps(2);
    h.get_by_label("Delete the sign-in for files.example.org?");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(m.vault().list().len(), 3, "Return presses Cancel");
    h.get_by_role_and_label(Role::Button, t::DELETE).click();
    h.run_steps(2);
    h.get_all_by_role_and_label(Role::Button, t::DELETE).last().unwrap().click();
    h.run_steps(2);
    let sites: Vec<String> = m.vault().list().into_iter().map(|s| s.site).collect();
    assert_eq!(sites, ["example.com", "video.example.net"]);
}

#[test]
fn lock_then_unlock_needs_the_administrator_password() {
    let m = manager("lock");
    three(&m);
    let mut h = alone(&m, Theme::Light, egui::vec2(680.0, 500.0));
    h.get_by_role_and_label(Role::Button, t::LOCK).click();
    h.run_steps(2);
    assert_eq!(m.vault().state(), State::Locked);
    h.get_by_label(t::STATUS_LOCKED);
    assert_eq!(h.get_all_by_label(t::LOCKED).count(), 3, "passwords can't be read while locked");
    h.get_by_role_and_label(Role::Button, t::UNLOCK).click();
    h.run_steps(2);
    type_into(&mut h, t::ADMIN_FIELD, "wrong");
    h.run_steps(1);
    h.get_by_role_and_label(Role::Button, t::UNLOCK_BUTTON).click();
    h.run_steps(2);
    h.get_by_label(t::NOT_THE_PASSWORD);
    type_into(&mut h, t::ADMIN_FIELD, "correct horse");
    h.run_steps(1);
    h.get_by_role_and_label(Role::Button, t::UNLOCK_BUTTON).click();
    h.run_steps(2);
    assert_eq!(m.vault().state(), State::Unlocked);
    assert_eq!(sheet(&h), None);
}
