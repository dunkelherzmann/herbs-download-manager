// The built-in languages from `core/languages/`: `<code>.json` is a language's main file and `<area>.<code>.json`
// (`settings.en.json`) adds one area's texts to it, so each piece of work keeps its texts in a file of its own. Shared
// by build.rs, which writes each merged language for `include_str!`, and language.rs's tests.

/// The language a file in `core/languages/` belongs to and, for an area file, its area: `("en", None)` for `en.json`,
/// `("en", Some("settings"))` for `settings.en.json`; `None` for a name that is neither.
#[allow(dead_code)]
fn language_file(name: &str) -> Option<(&str, Option<&str>)> {
    let stem = name.strip_suffix(".json")?;
    let ok = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    match stem.split_once('.') {
        None if ok(stem) => Some((stem, None)),
        Some((area, code)) if ok(area) && ok(code) => Some((code, Some(area))),
        _ => None,
    }
}

/// A language's main file with its area files' texts added at the end, in the order given; still one JSON object,
/// written as the files are (two spaces before each key), so Export saves it as one whole file.
#[allow(dead_code)]
fn merge_language(main: &str, areas: &[&str]) -> Result<String, String> {
    let inner = |json: &str| -> Result<String, String> {
        let body = json.trim().strip_prefix('{').and_then(|b| b.strip_suffix('}')).ok_or("not one JSON object")?;
        Ok(body.trim().to_string())
    };
    let mut out = String::from("{\n  ");
    out.push_str(&inner(main)?);
    for area in areas {
        let texts = inner(area)?;
        if !texts.is_empty() {
            out.push_str(",\n  ");
            out.push_str(&texts);
        }
    }
    out.push_str("\n}\n");
    Ok(out)
}
