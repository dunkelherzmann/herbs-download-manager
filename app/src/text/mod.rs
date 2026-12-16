//! Every word the app shows, kept in one place per window so a language file can replace them later. A text with
//! something that changes in it is a template: `{name}` marks where `fill` puts each value, so a translation can
//! move them.

/// Names a window's texts by their keys in `core/languages/`: `NAME = "desktop.area.key";` makes `NAME()`, the text in
/// the language in use, so the windows call `t::PAUSE()` where they once read a constant.
#[macro_export]
macro_rules! texts {
    ($($(#[$attr:meta])* $name:ident = $key:literal;)*) => {$(
        $(#[$attr])*
        #[allow(non_snake_case)]
        pub fn $name() -> &'static str {
            $crate::text::interned($key)
        }
    )*};
}

pub mod settings;
pub mod main_window;

use std::path::Path;

/// A text in the language in use, kept for the life of the app: egui and the windows take `&str` everywhere, and a
/// text is the same few hundred strings each frame. Each different text is kept once, so switching languages adds at
/// most one copy of each window's words.
pub fn interned(key: &str) -> &'static str {
    use std::collections::HashSet;
    use std::sync::{LazyLock, Mutex};
    static KEPT: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
    let words = text(key);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&same) = kept.get(words.as_str()) {
        return same;
    }
    let words: &'static str = Box::leak(words.into_boxed_str());
    kept.insert(words);
    words
}

/// The file in the data folder that keeps the language Settings picked (its code); none follows the system.
const PICKED: &str = "language";

/// The language Settings ▸ General picked, or None to follow the system's.
pub fn picked(data_dir: &Path) -> Option<String> {
    let code = std::fs::read_to_string(data_dir.join(PICKED)).ok()?;
    let code = code.trim();
    (!code.is_empty()).then(|| code.to_string())
}

/// Keeps `code` as the language picked (None: follow the system) and speaks it at once, every window and the menus.
pub fn pick(data_dir: &Path, code: Option<&str>) -> std::io::Result<()> {
    let file = data_dir.join(PICKED);
    match code {
        Some(code) => std::fs::write(&file, code)?,
        None => match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        },
    }
    follow(data_dir);
    Ok(())
}

/// Speaks the language picked if the app still has it, else the system's first one it has, else English.
pub fn follow(data_dir: &Path) {
    hd_core::language::set(data_dir, &hd_core::language::choose(data_dir, picked(data_dir).as_deref(), &system_languages()));
    CHANGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// The language Follow the System gives: the system's first one the app has, else English.
pub fn system_language(data_dir: &Path) -> String {
    hd_core::language::choose(data_dir, None, &system_languages())
}

fn system_languages() -> Vec<String> {
    if let Some(pretended) = PRETENDED.with(|p| p.borrow().clone()) {
        return pretended;
    }
    sys_locale::get_locales().collect()
}

thread_local! {
    static PRETENDED: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
}

/// For the tests: the system's languages as this thread sees them (None: the real ones), so a picture shows the same
/// Follow the System on every machine whatever its own language.
#[doc(hidden)]
pub fn pretend_system_languages(languages: Option<&[&str]>) {
    PRETENDED.with(|p| *p.borrow_mut() = languages.map(|l| l.iter().map(|s| s.to_string()).collect()));
}

/// Follow the System while the app runs (the system's settings are followed live): the system's languages at the last
/// look, so a change is taken once.
pub struct SystemWatch {
    seen: Vec<String>,
}

impl SystemWatch {
    pub fn new() -> SystemWatch {
        SystemWatch { seen: system_languages() }
    }

    /// Reads the system's languages again. When they changed, nothing is picked and Follow the System now gives
    /// another language, the app speaks it at once, every window and the menus; true then.
    pub fn look(&mut self, data_dir: &Path) -> bool {
        let now = system_languages();
        if now == self.seen {
            return false;
        }
        self.seen = now;
        if picked(data_dir).is_some() || system_language(data_dir) == hd_core::language::current_code() {
            return false;
        }
        follow(data_dir);
        true
    }
}

impl Default for SystemWatch {
    fn default() -> SystemWatch {
        SystemWatch::new()
    }
}

/// How often the app reads the system's languages again: a few system calls on a thread of its own, never per frame.
const LOOK_EVERY: std::time::Duration = std::time::Duration::from_secs(3);

/// Follows the system's language while the app runs, from a thread of its own, and wakes the window to redraw in it.
pub fn follow_system_live(data_dir: std::path::PathBuf) {
    std::thread::spawn(move || {
        let mut watch = SystemWatch::new();
        loop {
            std::thread::sleep(LOOK_EVERY);
            if watch.look(&data_dir) {
                crate::desktop::wake_window();
            }
        }
    });
}

static CHANGES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Goes up each time the language changes, for what keeps words outside the windows (the Mac's menu bar, Linux's
/// status-area menu).
pub fn changes() -> u64 {
    CHANGES.load(std::sync::atomic::Ordering::Relaxed)
}

/// A text in the language in use, by its key in `core/languages/` (English where that language lacks it).
pub fn text(key: &str) -> String {
    hd_core::language::text(key)
}

/// A text with its `{name}` places filled in, in the language in use.
pub fn text_with(key: &str, values: &[(&str, &str)]) -> String {
    hd_core::language::text_with(key, values)
}

/// A text naming the Return key as this system's keyboards do: Return on the Mac, Enter on PC keyboards. A text from
/// the language files has a `{return}` place for it; the English texts still kept here say "(Return)".
pub fn keyed(words: &str) -> String {
    keyed_on(crate::system::System::CURRENT, words)
}

/// `keyed` as `system` writes it.
pub fn keyed_on(system: crate::system::System, words: &str) -> String {
    let mac = system == crate::system::System::Mac;
    let key = if mac { text("desktop.key.return") } else { text("desktop.key.enter") };
    // The texts name the key "(Return)", as the Mac's English does: each system and language names it its own way.
    let words = words.replace("(Return)", &format!("({key})"));
    fill(&words, &[("return", &key)])
}

/// A text that depends on a number (its `.one` and `.other` keys), with `{n}` and the other places filled in.
pub fn plural(key: &str, n: u64, values: &[(&str, &str)]) -> String {
    hd_core::language::plural(key, n, values)
}

/// A template with its `{name}` places filled in.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let value = after.find('}').and_then(|end| values.iter().find(|(name, _)| *name == &after[..end]).map(|(_, v)| (end, v)));
        match value {
            Some((end, v)) => {
                out.push_str(v);
                rest = &after[end + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_gets_each_value_in_its_place() {
        assert_eq!(fill("{n} of {total} shown", &[("n", "2"), ("total", "8")]), "2 of 8 shown");
        assert_eq!(fill("Delete “{name}”?", &[("name", "a {n}.zip"), ("n", "3")]), "Delete “a {n}.zip”?",
                   "a value is never filled in again");
    }

    #[test]
    fn the_return_key_is_named_as_each_system_names_it() {
        use crate::system::System;
        assert_eq!(keyed_on(System::Mac, &text("desktop.add.downloadIt.hover")), "Download: start it now (Return)");
        assert_eq!(keyed_on(System::Windows, &text("desktop.add.downloadIt.hover")), "Download: start it now (Enter)");
        assert_eq!(keyed_on(System::Linux, "Sign in (Return)"), "Sign in (Enter)", "the English texts kept in the app");
        assert_eq!(keyed_on(System::Mac, "Sign in (Return)"), "Sign in (Return)");
        let dns = crate::text::settings::DNS_ADDRESS_HOVER();
        assert!(keyed_on(System::Windows, dns).ends_with("(Enter)") && keyed_on(System::Linux, dns).ends_with("(Enter)"), "{dns}");
    }
}
