//! Every word the app shows, kept in one place per window so a language file can replace them later. A text with
//! something that changes in it is a template: `{name}` marks where `fill` puts each value, so a translation can
//! move them.

pub mod add;
pub mod download;
pub mod settings;
pub mod main_window;

/// A template with its `{name}` places filled in.
/// A text naming the Return key as this system's keyboards do: Return on the Mac, Enter on PC keyboards.
pub fn keyed(text: &str) -> String {
    if crate::system::System::CURRENT == crate::system::System::Mac { text.to_string() } else { text.replace("(Return)", "(Enter)") }
}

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
}
