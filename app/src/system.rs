//! What differs per system in the main window: its words and its keys (design/desktop/layout.md, "Words per
//! system"). Everything here takes the system as a value, so the tests check all three on any machine.

use egui::{Key, KeyboardShortcut, Modifiers};

use crate::text::main_window as t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Mac,
    Linux,
    Windows,
}

impl System {
    /// The system this build runs on.
    pub const CURRENT: System = if cfg!(target_os = "macos") {
        System::Mac
    } else if cfg!(windows) {
        System::Windows
    } else {
        System::Linux
    };

    /// The Main Menu's last item: Quit Herb's DM on the Mac, Quit on Linux, Exit on Windows.
    pub fn quit(self) -> &'static str {
        match self {
            System::Mac => t::QUIT_MAC(),
            System::Linux => t::QUIT_LINUX(),
            System::Windows => t::QUIT_WINDOWS(),
        }
    }

    /// Hide Herb's DM: the Mac and Windows have it (Windows hides to the notification area); Linux has none.
    pub fn hide(self) -> Option<&'static str> {
        (self != System::Linux).then_some(t::HIDE())
    }

    /// Show in Finder on the Mac, Show in Folder elsewhere.
    pub fn show_in_folder(self) -> &'static str {
        if self == System::Mac { t::SHOW_IN_FINDER() } else { t::SHOW_IN_FOLDER() }
    }

    pub fn show_in_folder_hover(self) -> &'static str {
        if self == System::Mac { t::SHOW_IN_FINDER_HOVER() } else { t::SHOW_IN_FOLDER_HOVER() }
    }

    /// What the system calls the place deleted files go: the Recycle Bin on Windows, the Trash elsewhere.
    pub fn trash(self) -> &'static str {
        if self == System::Windows { t::RECYCLE_BIN() } else { t::TRASH() }
    }

    /// A shortcut as the system writes it: "⇧⌘R" on the Mac, "Ctrl+Shift+R" elsewhere.
    pub fn key_text(self, shortcut: &KeyboardShortcut) -> String {
        let m = shortcut.modifiers;
        let key = key_name(self, shortcut.logical_key);
        if self == System::Mac {
            let mut out = String::new();
            for (on, symbol) in [(m.ctrl, "⌃"), (m.alt, "⌥"), (m.shift, "⇧"), (m.command || m.mac_cmd, "⌘")] {
                if on {
                    out.push_str(symbol);
                }
            }
            out + key
        } else {
            let mut parts: Vec<&str> = Vec::new();
            for (on, name) in [(m.ctrl || m.command, "Ctrl"), (m.mac_cmd, "Super"), (m.alt, "Alt"), (m.shift, crate::text::interned("desktop.key.shift"))] {
                if on {
                    parts.push(name);
                }
            }
            parts.push(key);
            parts.join("+")
        }
    }
}

fn key_name(system: System, key: Key) -> &'static str {
    match key {
        Key::Backspace if system == System::Mac => "⌫",
        Key::Delete if system == System::Mac => "⌦",
        Key::Backspace => crate::text::interned("desktop.key.backspace"),
        Key::Delete => crate::text::interned("desktop.key.delete"),
        Key::Escape => "Esc",
        Key::Enter if system == System::Mac => crate::text::interned("desktop.key.return"),
        Key::Enter => crate::text::interned("desktop.key.enter"),
        other => other.symbol_or_name(),
    }
}

/// ⌘ on the Mac, Ctrl elsewhere (egui reads it as `command` on every system).
const CMD: Modifiers = Modifiers::COMMAND;
const fn with(a: Modifiers, b: Modifiers) -> Modifiers {
    a.plus(b)
}
const fn key(modifiers: Modifiers, key: Key) -> Option<KeyboardShortcut> {
    Some(KeyboardShortcut::new(modifiers, key))
}

/// The keys of the main window's commands, as layout.md's menu table and "Words per system" give them.
///
/// ⌃⌘S and ⌃⌘T are Ctrl+Super+S and Ctrl+Super+T on Linux (Ctrl, not Command: once Super is in a pattern egui wants
/// its Ctrl exactly, and a real Ctrl key sets both) (Ctrl+Alt+T is Ubuntu's terminal; egui sees Super there
/// through the app's copy of egui-winit, vendor/egui-winit/PATCH.md) and Ctrl+Alt+S and Ctrl+Alt+T on Windows, where
/// Windows keeps the Windows key's combinations for itself.
pub mod keys {
    use super::*;

    pub fn new_download(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::N)
    }
    pub fn import_links(_: System) -> Option<KeyboardShortcut> {
        key(with(CMD, Modifiers::SHIFT), Key::O)
    }
    pub fn add_from_clipboard(_: System) -> Option<KeyboardShortcut> {
        key(with(CMD, Modifiers::SHIFT), Key::V)
    }
    pub fn batch(_: System) -> Option<KeyboardShortcut> {
        key(with(CMD, Modifiers::SHIFT), Key::N)
    }
    pub fn export_links(_: System) -> Option<KeyboardShortcut> {
        key(with(CMD, Modifiers::SHIFT), Key::E)
    }
    pub fn close_window(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::W)
    }
    pub fn undo(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::Z)
    }
    pub fn redo(system: System) -> Option<KeyboardShortcut> {
        match system {
            System::Windows => key(CMD, Key::Y),
            _ => key(with(CMD, Modifiers::SHIFT), Key::Z),
        }
    }
    pub fn cut(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::X)
    }
    pub fn copy(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::C)
    }
    pub fn paste(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::V)
    }
    pub fn select_all(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::A)
    }
    pub fn find(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::F)
    }
    pub fn resume(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::R)
    }
    pub fn pause(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::Period)
    }
    pub fn start_queue(_: System) -> Option<KeyboardShortcut> {
        key(with(CMD, Modifiers::SHIFT), Key::R)
    }
    pub fn stop_all(_: System) -> Option<KeyboardShortcut> {
        key(with(CMD, Modifiers::ALT), Key::Period)
    }
    pub fn add_mirror(_: System) -> Option<KeyboardShortcut> {
        key(with(CMD, Modifiers::ALT), Key::M)
    }
    pub fn properties(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::I)
    }
    /// Rename… has no key on the Mac (Finder's Return isn't a menu key); F2 elsewhere.
    pub fn rename(system: System) -> Option<KeyboardShortcut> {
        match system {
            System::Mac => None,
            _ => key(Modifiers::NONE, Key::F2),
        }
    }
    /// Delete ▸ Selected: ⌘⌫ on the Mac, the Delete key elsewhere.
    pub fn delete(system: System) -> Option<KeyboardShortcut> {
        match system {
            System::Mac => key(CMD, Key::Backspace),
            _ => key(Modifiers::NONE, Key::Delete),
        }
    }
    pub fn sidebar(system: System) -> Option<KeyboardShortcut> {
        match system {
            System::Mac => key(with(Modifiers::MAC_CMD, Modifiers::CTRL), Key::S),
            System::Linux => key(with(Modifiers::CTRL, Modifiers::MAC_CMD), Key::S),
            System::Windows => key(with(CMD, Modifiers::ALT), Key::S),
        }
    }
    pub fn keep_on_top(system: System) -> Option<KeyboardShortcut> {
        match system {
            System::Mac => key(with(Modifiers::MAC_CMD, Modifiers::CTRL), Key::T),
            System::Linux => key(with(Modifiers::CTRL, Modifiers::MAC_CMD), Key::T),
            System::Windows => key(with(CMD, Modifiers::ALT), Key::T),
        }
    }
    pub fn download_window(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::O)
    }
    pub fn minimize(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::M)
    }
    /// ⌘? on the Mac, F1 elsewhere.
    pub fn help(system: System) -> Option<KeyboardShortcut> {
        match system {
            System::Mac => key(CMD, Key::Questionmark),
            _ => key(Modifiers::NONE, Key::F1),
        }
    }
    pub fn settings(_: System) -> Option<KeyboardShortcut> {
        key(CMD, Key::Comma)
    }
    pub fn hide(system: System) -> Option<KeyboardShortcut> {
        match system {
            System::Linux => None,
            _ => key(CMD, Key::H),
        }
    }
    /// ⌘Q on the Mac, Ctrl+Q on Linux; Windows' Exit has none (Alt+F4 closes the window).
    pub fn quit(system: System) -> Option<KeyboardShortcut> {
        match system {
            System::Windows => None,
            _ => key(CMD, Key::Q),
        }
    }
}

/// Open With ▸ Choose an App…: the system's own way to pick the app that opens `path`.
pub fn choose_app(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    {
        // The Mac has no app chooser to call: pick one in Applications, then `open -a`.
        if let Some(app) = rfd::FileDialog::new().set_title(crate::text::main_window::CHOOSE_APP().trim_end_matches('…')).set_directory("/Applications").add_filter("App", &["app"]).pick_file() {
            let _ = std::process::Command::new("/usr/bin/open").arg("-a").arg(app).arg(path).spawn();
        }
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("rundll32.exe").arg("shell32.dll,OpenAs_RunDLL").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // The desktop portal's chooser (works inside the Flatpak too).
        let uri = format!("file://{}", path.display());
        let _ = std::process::Command::new("gdbus")
            .args(["call", "--session", "--dest", "org.freedesktop.portal.Desktop", "--object-path", "/org/freedesktop/portal/desktop", "--method", "org.freedesktop.portal.OpenURI.OpenURI", "", &uri, "{'ask': <true>}"])
            .spawn();
    }
}
