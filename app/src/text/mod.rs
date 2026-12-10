//! Every word the app shows, kept in one place per window so a language file can replace them later. A text with
//! something that changes in it is a template: `{name}` marks where `fill` puts each value, so a translation can
//! move them.

pub mod settings;
pub mod main_window;

/// Whether the window speaks the language chosen from the system's (or picked in Settings) through `text`: off, in
/// English, until every window takes its words from the language files; the last of them turns it on.
pub const FOLLOW_LANGUAGE: bool = false;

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
    let words = if mac { words.to_string() } else { words.replace("(Return)", "(Enter)") };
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
        let dns = crate::text::settings::DNS_ADDRESS_HOVER;
        assert!(keyed_on(System::Windows, dns).ends_with("(Enter)") && keyed_on(System::Linux, dns).ends_with("(Enter)"), "{dns}");
    }
}
