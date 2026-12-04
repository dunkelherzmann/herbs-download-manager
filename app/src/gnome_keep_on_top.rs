//! Keep on Top on GNOME (§3 T11, View ▸ Keep on Top, Ctrl+Super+T). GNOME on Wayland lets no app keep its own windows
//! above others, so the app installs a small GNOME Shell extension of its own (`linux/gnome-extension/`) and asks it
//! over the session bus, as the GTK app did (linux/src/keepontop.rs). GNOME loads a newly installed or changed
//! extension only at the next login: until then Keep on Top stays on as chosen and says to log out and back in once.
//! The helper finds the app's windows by their Wayland app id (`crate::app_id()`: a test copy has its own, so it never
//! lifts the user's own copy).

use crate::text::main_window as t;

/// What turning it on or off came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Done,
    /// The helper is installed (or updated) but GNOME loads it only at the next login.
    NeedsLogin,
    /// No GNOME Shell on this desktop.
    NotGnome,
    Failed(String),
}

impl Outcome {
    /// Whether Keep on Top goes back off (it can't work here).
    pub fn turns_off(&self) -> bool {
        matches!(self, Outcome::NotGnome | Outcome::Failed(_))
    }
}

/// The alert for an outcome the user needs to know about (heading, body); None when it just worked.
pub fn message(outcome: &Outcome) -> Option<(String, String)> {
    match outcome {
        Outcome::Done => None,
        Outcome::NeedsLogin => Some((t::KEEP_ON_TOP_LOGIN.into(), t::KEEP_ON_TOP_LOGIN_BODY.into())),
        Outcome::NotGnome => Some((t::KEEP_ON_TOP_NOT_GNOME.into(), t::KEEP_ON_TOP_NOT_GNOME_BODY.into())),
        Outcome::Failed(why) => Some((t::KEEP_ON_TOP_FAILED.into(), why.clone())),
    }
}

pub const UUID: &str = "keep-on-top@herbsdownloadmanager.org";
/// The helper's version that knows windows by their Wayland app id (egui's windows have no GTK id).
pub const NEEDS_VERSION: u32 = 2;

#[cfg(all(unix, not(target_os = "macos")))]
pub use gnome::apply;

#[cfg(all(unix, not(target_os = "macos")))]
mod gnome {
    use super::{NEEDS_VERSION, Outcome, UUID};
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::time::Duration;
    use zbus::blocking::Connection;
    use zbus::zvariant::OwnedValue;

    const BUS_NAME: &str = "org.herbsdownloadmanager.KeepOnTop";
    const OBJECT_PATH: &str = "/org/herbsdownloadmanager/KeepOnTop";
    const SHELL: &str = "org.gnome.Shell.Extensions";
    const SHELL_PATH: &str = "/org/gnome/Shell/Extensions";
    pub const FILES: [(&str, &str); 2] = [
        ("metadata.json", include_str!("../../linux/gnome-extension/keep-on-top@herbsdownloadmanager.org/metadata.json")),
        ("extension.js", include_str!("../../linux/gnome-extension/keep-on-top@herbsdownloadmanager.org/extension.js")),
    ];

    /// Where GNOME looks for a user's extensions (the Flatpak sees the real home folder).
    pub fn helper_folder() -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share/gnome-shell/extensions").join(UUID)
    }

    /// Writes the helper's files where they differ from this build's; true when something changed.
    fn install_helper() -> std::io::Result<bool> {
        let dir = helper_folder();
        std::fs::create_dir_all(&dir)?;
        let mut changed = false;
        for (name, text) in FILES {
            let path = dir.join(name);
            if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
                std::fs::write(&path, text)?;
                changed = true;
            }
        }
        Ok(changed)
    }

    fn set_above(bus: &Connection, on: bool) -> zbus::Result<()> {
        bus.call_method(Some(BUS_NAME), OBJECT_PATH, Some(BUS_NAME), "SetAbove", &(crate::app_id(), on)).map(|_| ())
    }

    /// The running helper's version (1 knew GTK windows only).
    fn running_version(bus: &Connection) -> Option<u32> {
        let reply = bus.call_method(Some(BUS_NAME), OBJECT_PATH, Some("org.freedesktop.DBus.Properties"), "Get", &(BUS_NAME, "Version")).ok()?;
        let value: OwnedValue = reply.body().deserialize().ok()?;
        u32::try_from(value).ok()
    }

    /// Keeps this copy's windows above others (or stops), installing and turning on the helper when needed. Blocks
    /// for up to three seconds: call it off the window's thread.
    pub fn apply(on: bool) -> Outcome {
        let bus = match Connection::session() {
            Ok(bus) => bus,
            Err(e) => return Outcome::Failed(e.to_string()),
        };
        if let Some(version) = running_version(&bus) {
            let _ = set_above(&bus, on);
            // Keep the helper's files current; a newer one runs from the next login.
            let _ = install_helper();
            return if on && version < NEEDS_VERSION { Outcome::NeedsLogin } else { Outcome::Done };
        }
        if !on {
            return Outcome::Done;
        }
        let info = match bus.call_method(Some(SHELL), SHELL_PATH, Some(SHELL), "GetExtensionInfo", &(UUID,)) {
            Ok(reply) => reply.body().deserialize::<HashMap<String, OwnedValue>>().unwrap_or_default(),
            Err(_) => return Outcome::NotGnome,
        };
        if let Err(e) = install_helper() {
            return Outcome::Failed(format!("The GNOME helper couldn't be installed: {e}."));
        }
        // GNOME only knows extensions it found at login (an empty answer): this one loads at the next.
        let Some(state) = info.get("state").and_then(|v| f64::try_from(v.try_clone().ok()?).ok()) else { return Outcome::NeedsLogin };
        // ExtensionState: 3 error, 4 out of date for this GNOME.
        if state == 3.0 || state == 4.0 {
            let why = info.get("error").and_then(|v| String::try_from(v.try_clone().ok()?).ok()).filter(|e| !e.is_empty());
            return Outcome::Failed(match why {
                Some(e) => format!("GNOME couldn't start the Keep on Top helper, so Keep on Top stays off.\n\nGNOME's reason: {e}"),
                None if state == 4.0 => "GNOME says the Keep on Top helper isn't made for this GNOME version.".into(),
                None => "GNOME couldn't start the Keep on Top helper, so Keep on Top stays off.".into(),
            });
        }
        let _ = bus.call_method(Some(SHELL), SHELL_PATH, Some(SHELL), "EnableExtension", &(UUID,));
        // The helper takes its name on the bus just after it's turned on: ask again for up to 3 seconds.
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(150));
            if let Some(version) = running_version(&bus) {
                let _ = set_above(&bus, true);
                return if version < NEEDS_VERSION { Outcome::NeedsLogin } else { Outcome::Done };
            }
        }
        Outcome::Failed("The GNOME helper for Keep on Top didn't answer.".into())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_helper_s_files_name_this_uuid_and_version_and_go_where_gnome_looks() {
            assert!(FILES[0].1.contains(&format!("\"uuid\": \"{UUID}\"")));
            assert!(FILES[0].1.contains(&format!("\"version\": {NEEDS_VERSION}")));
            assert!(FILES[1].1.contains(BUS_NAME) && FILES[1].1.contains(OBJECT_PATH));
            assert!(FILES[1].1.contains(&format!("return {NEEDS_VERSION};")), "the helper says its version");
            assert!(FILES[1].1.contains("get_wm_class"), "the helper knows Wayland app ids");
            assert!(helper_folder().ends_with(format!(".local/share/gnome-shell/extensions/{UUID}")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_success_says_nothing() {
        assert_eq!(message(&Outcome::Done), None);
        assert!(message(&Outcome::NeedsLogin).unwrap().0.contains("Log out"));
        assert_eq!(message(&Outcome::Failed("x".into())).unwrap().1, "x");
        assert!(Outcome::NotGnome.turns_off() && !Outcome::NeedsLogin.turns_off());
    }
}
