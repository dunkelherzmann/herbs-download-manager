//! The app's words in any language (enhancements.md, "Translate the app with a language file"). `languages/en.json`
//! holds every text the apps show, one `"key": "text"` each; `es.json` is the same file in Spanish. Both are built in.
//! A person or an AI agent makes another language by exporting the English file, changing its texts 1:1 and importing
//! it: the file is copied to the data folder's `languages/` and kept across updates. A text missing from a language
//! shows in English.
//!
//! Each piece of work may keep its texts in area files, `languages/<area>.<code>.json`: the build adds them to their
//! language's main file (build.rs, language_merge.rs), so the built-in languages and Export are still one whole file
//! each. A key may be in only one file of a language.
//!
//! A text with something that changes in it is a template: `{name}` marks where `fill` puts each value, so a
//! translation can move them. A text that depends on a number has `.one` and `.other` keys (`plural`).

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
#[cfg(not(test))]
use std::sync::RwLock;

/// The English file, complete for this version (en.json with its area files): the one Export saves.
pub const ENGLISH_FILE: &str = include_str!(concat!(env!("OUT_DIR"), "/en.json"));
const BUILT_IN: [&str; 2] = [ENGLISH_FILE, include_str!(concat!(env!("OUT_DIR"), "/es.json"))];

/// One language's texts.
#[derive(Debug, Clone, PartialEq)]
pub struct Language {
    pub code: String,
    pub name: String,
    texts: HashMap<String, String>,
}

/// A language the user can pick: built in, or imported (an imported one with a built-in code takes its place).
#[derive(Debug, Clone, PartialEq)]
pub struct LanguageInfo {
    pub code: String,
    pub name: String,
    pub imported: bool,
    /// How many of English's texts it has.
    pub translated: u32,
    pub total: u32,
}

/// What an import found, for its message.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportReport {
    pub code: String,
    pub name: String,
    pub translated: u32,
    pub total: u32,
    /// Keys English doesn't have: left out.
    pub unknown: Vec<String>,
    /// Texts whose `{…}` places differ from English's: left out, so English shows there.
    pub wrong_places: Vec<String>,
}

static ENGLISH: LazyLock<Language> = LazyLock::new(|| parse(ENGLISH_FILE).expect("en.json reads"));
#[cfg(not(test))]
static CURRENT: LazyLock<RwLock<Arc<Language>>> = LazyLock::new(|| RwLock::new(Arc::new(ENGLISH.clone())));
// Each test runs on a thread of its own: a test that picks Spanish doesn't change another's texts.
#[cfg(test)]
thread_local! {
    static CURRENT: std::cell::RefCell<Arc<Language>> = std::cell::RefCell::new(Arc::new(ENGLISH.clone()));
}

// A built-in language one thread speaks in place of the app's (`set_for_this_thread`).
#[cfg(not(test))]
thread_local! {
    static THIS_THREAD: std::cell::RefCell<Option<Arc<Language>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(not(test))]
fn current() -> Arc<Language> {
    THIS_THREAD.with(|t| t.borrow().clone()).unwrap_or_else(|| CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone())
}

/// For the desktop app's window tests, which run side by side in one process: this thread's texts in a built-in
/// language (`None`: the app's again), leaving every other thread's as they are.
#[cfg(not(test))]
pub fn set_for_this_thread(code: Option<&str>) {
    let lang = code.map(|code| Arc::new(built_in().find(|l| l.code.eq_ignore_ascii_case(code)).unwrap_or_else(|| ENGLISH.clone())));
    THIS_THREAD.with(|t| *t.borrow_mut() = lang);
}

#[cfg(not(test))]
fn put(lang: Language) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(lang);
}

#[cfg(test)]
fn current() -> Arc<Language> {
    CURRENT.with(|c| c.borrow().clone())
}

#[cfg(test)]
fn put(lang: Language) {
    CURRENT.with(|c| *c.borrow_mut() = Arc::new(lang));
}

/// Why a file doesn't read as JSON, in plain words and where: "line 3, column 3: a comma or a closing } is missing",
/// not the parser's own wording.
fn not_json(e: &serde_json::Error) -> String {
    let said = e.to_string();
    let what = if e.is_eof() {
        "language.error.json.end"
    } else if said.contains("trailing comma") {
        "language.error.json.extraComma"
    } else if said.contains("expected `,` or `}`") || said.contains("expected `,` or `]`") {
        "language.error.json.comma"
    } else if said.contains("expected `:`") {
        "language.error.json.colon"
    } else if said.contains("key must be a string") {
        "language.error.json.key"
    } else if said.contains("control character") || said.contains("escape") {
        "language.error.json.character"
    } else {
        "language.error.json.unknown"
    };
    text_with("language.error.jsonAt", &[("line", &e.line().to_string()), ("column", &e.column().to_string()), ("what", &text(what))])
}

fn parse(json: &str) -> Result<Language, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| not_json(&e))?;
    let Some(object) = value.as_object() else { return Err(text("language.error.notObject")) };
    let mut texts = HashMap::new();
    for (key, value) in object {
        let Some(s) = value.as_str() else {
            return Err(text_with("language.error.notText", &[("key", key)]));
        };
        texts.insert(key.clone(), s.to_string());
    }
    let code = texts.remove("language.code").unwrap_or_default().trim().to_lowercase();
    let name = texts.remove("language.name").unwrap_or_default().trim().to_string();
    if !valid_code(&code) {
        return Err(text("language.error.code"));
    }
    let name = if name.is_empty() { code.clone() } else { name };
    Ok(Language { code, name, texts })
}

/// A language code a file may carry: letters, digits, `-` and `_`, at most 20 (so it is also a safe file name).
fn valid_code(code: &str) -> bool {
    !code.is_empty() && code.len() <= 20 && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The `{name}` places in a text.
fn places(text: &str) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) if after[..end].chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && end > 0 => {
                out.insert(&after[..end]);
                rest = &after[end + 1..];
            }
            _ => rest = after,
        }
    }
    out
}

/// Keeps only the texts English has, with the same places; says what was left out.
fn clean(mut lang: Language) -> (Language, Vec<String>, Vec<String>) {
    let mut unknown = Vec::new();
    let mut wrong = Vec::new();
    lang.texts.retain(|key, text| match ENGLISH.texts.get(key) {
        None => {
            unknown.push(key.clone());
            false
        }
        Some(en) if places(en) != places(text) => {
            wrong.push(key.clone());
            false
        }
        Some(_) => true,
    });
    unknown.sort();
    wrong.sort();
    (lang, unknown, wrong)
}

fn folder(data_dir: &Path) -> PathBuf {
    data_dir.join("languages")
}

fn imported(data_dir: &Path) -> Vec<Language> {
    let Ok(entries) = std::fs::read_dir(folder(data_dir)) else { return Vec::new() };
    let mut out: Vec<Language> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|json| parse(&json).ok())
        .map(|lang| clean(lang).0)
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn built_in() -> impl Iterator<Item = Language> {
    BUILT_IN.iter().map(|json| clean(parse(json).expect("a built-in language reads")).0)
}

fn info(lang: &Language, imported: bool) -> LanguageInfo {
    LanguageInfo {
        code: lang.code.clone(),
        name: lang.name.clone(),
        imported,
        translated: lang.texts.len() as u32,
        total: ENGLISH.texts.len() as u32,
    }
}

/// Every language to pick from: the built-in ones, then the imported ones by name.
pub fn list(data_dir: &Path) -> Vec<LanguageInfo> {
    let imported = imported(data_dir);
    let mut out: Vec<LanguageInfo> = built_in()
        .map(|b| match imported.iter().find(|i| i.code == b.code) {
            Some(i) => info(i, true),
            None => info(&b, false),
        })
        .collect();
    let built: Vec<String> = out.iter().map(|o| o.code.clone()).collect();
    out.extend(imported.iter().filter(|i| !built.contains(&i.code)).map(|i| info(i, true)));
    out
}

/// The language to use: the one picked in Settings if it is still there, else the first of the system's languages
/// (`es-MX`, `es`) the app has, else English.
pub fn choose(data_dir: &Path, picked: Option<&str>, system: &[String]) -> String {
    let have = list(data_dir);
    let has = |code: &str| have.iter().any(|l| l.code.eq_ignore_ascii_case(code)).then(|| code.to_string());
    if let Some(code) = picked.and_then(has) {
        return code;
    }
    for wanted in system {
        let wanted = wanted.replace('_', "-");
        let exact = have.iter().find(|l| l.code.eq_ignore_ascii_case(&wanted));
        let base = wanted.split('-').next().unwrap_or_default();
        let general = have.iter().find(|l| l.code.eq_ignore_ascii_case(base));
        if let Some(l) = exact.or(general) {
            return l.code.clone();
        }
    }
    "en".into()
}

/// Makes `code` the language every text answers in (English for one the app doesn't have).
pub fn set(data_dir: &Path, code: &str) {
    let lang = imported(data_dir)
        .into_iter()
        .chain(built_in())
        .find(|l| l.code.eq_ignore_ascii_case(code))
        .unwrap_or_else(|| ENGLISH.clone());
    put(lang);
}

/// The code of the language in use.
pub fn current_code() -> String {
    current().code.clone()
}

/// Checks a language file and copies it to the data folder, replacing an imported one with the same code.
pub fn import(data_dir: &Path, json: &str) -> Result<ImportReport, String> {
    let lang = parse(json)?;
    if lang.code.eq_ignore_ascii_case("en") {
        return Err(text("language.error.english"));
    }
    let (clean_lang, unknown, wrong_places) = clean(lang);
    if clean_lang.texts.is_empty() {
        return Err(text("language.error.empty"));
    }
    let dir = folder(data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("{}.json", clean_lang.code.to_lowercase()));
    let temp = dir.join(format!(".{}.json.part", clean_lang.code.to_lowercase()));
    std::fs::write(&temp, json).and_then(|_| std::fs::rename(&temp, &file)).map_err(|e| e.to_string())?;
    if current_code().eq_ignore_ascii_case(&clean_lang.code) {
        set(data_dir, &clean_lang.code);
    }
    Ok(ImportReport {
        code: clean_lang.code.clone(),
        name: clean_lang.name.clone(),
        translated: clean_lang.texts.len() as u32,
        total: ENGLISH.texts.len() as u32,
        unknown,
        wrong_places,
    })
}

/// What an import's message says: how many texts it has, and what it left out.
pub fn import_message(r: &ImportReport) -> String {
    let n = |v: u32| v.to_string();
    let mut parts = vec![if r.translated == r.total {
        text_with("language.imported.all", &[("name", &r.name), ("total", &n(r.total))])
    } else {
        text_with("language.imported.some", &[("name", &r.name), ("count", &n(r.translated)), ("total", &n(r.total))])
    }];
    if !r.wrong_places.is_empty() {
        let list = r.wrong_places.join(", ");
        parts.push(plural("language.imported.wrongPlaces", r.wrong_places.len() as u64, &[("keys", &list)]));
    }
    if !r.unknown.is_empty() {
        let list = r.unknown.join(", ");
        parts.push(plural("language.imported.unknown", r.unknown.len() as u64, &[("keys", &list)]));
    }
    parts.join(" ")
}

/// Takes an imported language away; a built-in one with the same code comes back.
pub fn remove(data_dir: &Path, code: &str) -> Result<(), String> {
    if !valid_code(code) {
        return Err(text("language.error.code"));
    }
    let file = folder(data_dir).join(format!("{}.json", code.to_lowercase()));
    std::fs::remove_file(&file).map_err(|e| e.to_string())?;
    if current_code().eq_ignore_ascii_case(code) {
        set(data_dir, code);
    }
    Ok(())
}

/// Every key and its text in the language in use, English where it has none: for hosts that keep the table.
pub fn table() -> Vec<(String, String)> {
    let current = current();
    ENGLISH
        .texts
        .iter()
        .map(|(key, en)| (key.clone(), current.texts.get(key).unwrap_or(en).clone()))
        .collect()
}

/// A text in the language in use, English where it has none, the key itself for an unknown key.
pub fn text(key: &str) -> String {
    let current = current();
    current.texts.get(key).or_else(|| ENGLISH.texts.get(key)).cloned().unwrap_or_else(|| key.to_string())
}

/// A text with its `{name}` places filled in.
pub fn text_with(key: &str, values: &[(&str, &str)]) -> String {
    fill(&text(key), values)
}

/// `key.one` for 1, `key.other` for any other number, with `{n}` and the other places filled in.
pub fn plural(key: &str, n: u64, values: &[(&str, &str)]) -> String {
    let count = n.to_string();
    let mut all = vec![("n", count.as_str())];
    all.extend_from_slice(values);
    text_with(&format!("{key}.{}", if n == 1 { "one" } else { "other" }), &all)
}

/// A template with its `{name}` places filled in; a value is never filled in again.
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

    /// An empty folder of the calling test's own, in the system's temp folder, gone when the test ends.
    fn temp() -> crate::scratch::Scratch {
        crate::scratch::Scratch::dir("hdm-lang")
    }

    #[test]
    fn a_template_gets_each_value_in_its_place() {
        assert_eq!(fill("{n} of {total} shown", &[("n", "2"), ("total", "8")]), "2 of 8 shown");
        assert_eq!(fill("Delete “{name}”?", &[("name", "a {n}.zip"), ("n", "3")]), "Delete “a {n}.zip”?");
        assert_eq!(fill("{missing} stays", &[]), "{missing} stays");
    }

    #[test]
    fn the_browser_extension_is_told_its_texts_in_the_language_in_use() {
        let dir = temp();
        set(&dir, "es");
        let words = crate::control::extension_words().words.unwrap();
        assert_eq!(words["extension.ask.cancel"], "Cancelar");
        assert_eq!(words["extension.ask.hide"], "Ocultar");
        assert!(words.keys().all(|k| k.starts_with("extension.")), "only the extension's own texts");
        set(&dir, "en");
        assert_eq!(crate::control::extension_words().words.unwrap()["extension.ask.hide"], "Hide");
    }

    #[test]
    fn spanish_has_every_english_text_with_the_same_places() {
        let es = parse(BUILT_IN[1]).unwrap();
        assert_eq!(es.code, "es");
        let missing: Vec<_> = ENGLISH.texts.keys().filter(|k| !es.texts.contains_key(*k)).collect();
        assert!(missing.is_empty(), "es.json lacks {missing:?}");
        let extra: Vec<_> = es.texts.keys().filter(|k| !ENGLISH.texts.contains_key(*k)).collect();
        assert!(extra.is_empty(), "es.json has keys English hasn't: {extra:?}");
        let wrong: Vec<_> = ENGLISH.texts.iter().filter(|(k, en)| places(en) != places(&es.texts[*k])).map(|(k, _)| k).collect();
        assert!(wrong.is_empty(), "these Spanish texts' {{places}} differ from English's: {wrong:?}");
    }

    #[test]
    fn every_plural_has_both_forms() {
        for key in ENGLISH.texts.keys() {
            if let Some(stem) = key.strip_suffix(".one") {
                assert!(ENGLISH.texts.contains_key(&format!("{stem}.other")), "{key} has no .other");
            }
            if let Some(stem) = key.strip_suffix(".other") {
                assert!(ENGLISH.texts.contains_key(&format!("{stem}.one")), "{key} has no .one");
            }
        }
    }

    /// Every key the Android app, the desktop app, the core and the browser extension (its `extension.*` texts) use is in
    /// en.json, and every key in en.json is used.
    #[test]
    fn every_key_is_known_and_used() {
        let root = crate::test_crate_dir().join("..");
        let dirs = [root.join("core/src"), root.join("ffi/src"), root.join("android/app/src"), root.join("extension"), root.join("app/src")];
        if !dirs.iter().all(|d| d.is_dir()) {
            return; // the tests' copy on a phone has no sources
        }
        let mut sources = String::new();
        fn walk(dir: &Path, out: &mut String) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "kt" || x == "rs" || x == "js" || x == "html") {
                    out.push_str(&std::fs::read_to_string(&p).unwrap());
                    out.push('\n');
                }
            }
        }
        for d in &dirs {
            walk(d, &mut sources);
        }
        // Keys used: t("…"), tn("…", …), text("…"), text_with("…"), plural("…") with a literal key.
        let mut used = BTreeSet::new();
        for call in ["t(\"", "tn(\"", "text(\"", "text_with(\"", "plural(\""] {
            let mut rest = sources.as_str();
            while let Some(at) = rest.find(call) {
                let before = rest[..at].chars().last();
                rest = &rest[at + call.len()..];
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let key = &rest[..rest.find('"').unwrap()];
                let shaped = key.contains('.') && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_');
                if !shaped || key.starts_with("no.such") {
                    continue;
                }
                used.insert(key.to_string());
            }
        }
        let known = |k: &str| ENGLISH.texts.contains_key(k) || ENGLISH.texts.contains_key(&format!("{k}.one"));
        let unknown: Vec<_> = used.iter().filter(|k| !known(k)).collect();
        assert!(unknown.is_empty(), "keys used but not in en.json: {unknown:?}");
        let unused: Vec<_> = ENGLISH
            .texts
            .keys()
            .filter(|k| {
                let stem = k.strip_suffix(".one").or(k.strip_suffix(".other")).unwrap_or(k);
                !sources.contains(&format!("\"{k}\"")) && !sources.contains(&format!("\"{stem}\""))
            })
            .collect();
        assert!(unused.is_empty(), "keys in en.json no code uses: {unused:?}");
    }

    #[test]
    fn an_import_keeps_good_texts_and_names_what_it_left_out() {
        let dir = temp();
        let json = r#"{"language.code": "de", "language.name": "Deutsch",
            "status.waiting": "Wartet",
            "time.minutes": "{min} Min.",
            "status.failed": "Fehlgeschlagen ({grund})",
            "no.such.key": "x"}"#;
        let r = import(&dir, json).unwrap();
        assert_eq!((r.code.as_str(), r.name.as_str(), r.translated), ("de", "Deutsch", 2));
        assert_eq!(r.unknown, ["no.such.key"]);
        assert_eq!(r.wrong_places, ["status.failed"]);
        assert!(dir.join("languages/de.json").is_file());
        let msg = import_message(&r);
        assert!(msg.contains(&format!("2 of {}", r.total)), "{msg}");
        assert!(msg.contains("status.failed") && msg.contains("no.such.key"), "{msg}");
        let de = list(&dir).into_iter().find(|l| l.code == "de").unwrap();
        assert!(de.imported);
        set(&dir, "de");
        assert_eq!(text("status.waiting"), "Wartet");
        assert_eq!(text("status.connecting"), ENGLISH.texts["status.connecting"], "a missing text shows in English");
        assert_eq!(text_with("status.failed", &[("reason", "404")]), "Failed (404)", "a text with wrong places shows in English");
        remove(&dir, "de").unwrap();
        assert_eq!(current_code(), "en");
        assert!(!list(&dir).iter().any(|l| l.code == "de"));
        std::fs::write(dir.join("x.json"), "{}").unwrap();
        assert!(remove(&dir.join("languages"), "../x").is_err(), "a code that isn't one is refused");
        assert!(dir.join("x.json").exists());
        set(&dir, "en");
    }

    #[test]
    fn an_import_refuses_what_isnt_a_language_file() {
        let dir = temp();
        assert!(import(&dir, "not json").unwrap_err().contains("JSON"));
        // Where and what, in plain words: never the parser's own text with its backticks.
        let said = |json: &str| import(&dir, json).unwrap_err();
        assert_eq!(said("{\n  \"language.code\": \"de\"\n  \"x\": \"y\"\n}"),
                   "This isn't a language file: it doesn't read as JSON (line 3, column 3: a comma or a closing } is missing).");
        assert!(said("{\"language.code\": \"de\",}").ends_with("there's a comma too many)."), "{}", said("{\"language.code\": \"de\",}"));
        assert!(said("{\"language.code\" \"de\"}").ends_with("a colon is missing after a key)."));
        assert!(said("{language: 1}").ends_with("a key isn't in quotes)."));
        assert!(said("{\"language.code\": \"de\"").ends_with("the file ends too soon)."));
        assert!(!said("{\"a\": \"b\" \"c\"}").contains('`'));
        assert!(said("{\"a\": [\"b\" \"c\"]}").ends_with("a comma or a closing } is missing)."), "a list missing its comma");
        // A raw tab in a text and a wrong escape are both named as a character to write with \ (mutants: || → &&).
        assert!(said("{\"a\": \"b\tc\"}").ends_with("must be written with \\ before it)."), "{}", said("{\"a\": \"b\tc\"}"));
        assert!(said("{\"a\": \"b\\qc\"}").ends_with("must be written with \\ before it)."), "{}", said("{\"a\": \"b\\qc\"}"));
        assert!(import(&dir, "[1, 2]").is_err());
        assert_eq!(import(&dir, r#"{"status.waiting": "x"}"#).unwrap_err(), text("language.error.code"));
        assert_eq!(import(&dir, r#"{"language.code": "en", "status.waiting": "x"}"#).unwrap_err(), text("language.error.english"));
        assert_eq!(import(&dir, r#"{"language.code": "xx", "other": "x"}"#).unwrap_err(), text("language.error.empty"));
        assert_eq!(import(&dir, r#"{"language.code": "xx", "status.waiting": 3}"#).unwrap_err(),
                   text_with("language.error.notText", &[("key", "status.waiting")]));
        assert!(!dir.join("languages").exists() || std::fs::read_dir(dir.join("languages")).unwrap().next().is_none());
    }

    #[test]
    fn an_imported_spanish_takes_the_built_in_ones_place_until_removed() {
        let dir = temp();
        import(&dir, r#"{"language.code": "es", "language.name": "Español (mío)", "status.waiting": "Esperando ya"}"#).unwrap();
        import(&dir, r#"{"language.code": "ES", "language.name": "Español (mío)", "status.waiting": "Esperando ya"}"#).unwrap();
        let es: Vec<_> = list(&dir).into_iter().filter(|l| l.code.eq_ignore_ascii_case("es")).collect();
        assert_eq!(es.len(), 1);
        assert!(es[0].imported && es[0].name == "Español (mío)");
        remove(&dir, "es").unwrap();
        let es = list(&dir).into_iter().find(|l| l.code == "es").unwrap();
        assert!(!es.imported && es.translated == es.total);
    }

    #[test]
    fn the_system_language_or_the_picked_one_is_chosen() {
        let dir = temp();
        let sys = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(choose(&dir, None, &sys(&["es-MX", "en-US"])), "es");
        assert_eq!(choose(&dir, None, &sys(&["fr-FR", "es_ES"])), "es");
        assert_eq!(choose(&dir, None, &sys(&["fr-FR"])), "en");
        assert_eq!(choose(&dir, Some("en"), &sys(&["es-ES"])), "en");
        assert_eq!(choose(&dir, Some("de"), &sys(&["es-ES"])), "es", "a picked language that's gone follows the system");
    }

    #[test]
    fn spanish_answers_and_english_comes_back() {
        let dir = temp();
        set(&dir, "es");
        assert_eq!(current_code(), "es");
        assert_ne!(text("status.waiting"), ENGLISH.texts["status.waiting"]);
        assert_eq!(plural("language.imported.unknown", 1, &[("keys", "a")]).contains('a'), true);
        set(&dir, "en");
        assert_eq!(text("status.waiting"), "Waiting");
        assert_eq!(text("no.such.key"), "no.such.key");
    }

    include!("language_merge.rs");

    #[test]
    fn a_language_file_is_named_by_its_language_and_area() {
        assert_eq!(language_file("en.json"), Some(("en", None)));
        assert_eq!(language_file("settings.es.json"), Some(("es", Some("settings"))));
        assert_eq!(language_file("pt-BR.json"), Some(("pt-BR", None)));
        for bad in ["en.txt", ".json", "a..json", "a.b.c.json", "se ttings.en.json"] {
            assert_eq!(language_file(bad), None, "{bad}");
        }
    }

    #[test]
    fn area_files_join_their_language_as_one_object() {
        let main = "{\n  \"language.code\": \"en\",\n  \"a.b\": \"A\"\n}\n";
        let merged = merge_language(main, &["{\n  \"c.d\": \"C\"\n}", "{}", "{ \"e.f\": \"E\" }"]).unwrap();
        assert_eq!(merged, "{\n  \"language.code\": \"en\",\n  \"a.b\": \"A\",\n  \"c.d\": \"C\",\n  \"e.f\": \"E\"\n}\n");
        assert_eq!(merge_language("{}", &["{\"c.d\": \"C\"}"]).unwrap(), "{\n  \"c.d\": \"C\"\n}\n");
        assert!(merge_language("[1]", &[]).is_err());
        assert!(merge_language(main, &["\"x\""]).is_err());
    }

    /// Each file of a language is parsed on its own (serde keeps only the last of two equal keys, so the merged file
    /// can't show it): a key in two files of one language fails, and only a main file names its language.
    #[test]
    fn a_key_is_in_one_file_of_its_language() {
        let dir = crate::test_crate_dir().join("languages");
        if !dir.is_dir() {
            return; // the tests' copy on a phone has no sources
        }
        let mut seen: HashMap<(String, String), String> = HashMap::new();
        let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
        names.sort();
        for name in names.iter().filter(|n| n.ends_with(".json")) {
            let (code, area) = language_file(name).unwrap_or_else(|| panic!("languages/{name}: name it <code>.json or <area>.<code>.json"));
            let value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join(name)).unwrap()).unwrap();
            for key in value.as_object().unwrap_or_else(|| panic!("languages/{name} is not one object")).keys() {
                if area.is_some() {
                    assert!(key != "language.code" && key != "language.name", "languages/{name}: {key} belongs in {code}.json");
                }
                if let Some(other) = seen.insert((code.to_string(), key.clone()), name.clone()) {
                    panic!("{key} is in both languages/{other} and languages/{name}");
                }
            }
        }
    }

    #[test]
    fn the_english_file_exports_whole() {
        let en = parse(ENGLISH_FILE).unwrap();
        assert_eq!((en.code.as_str(), en.name.as_str()), ("en", "English"));
        assert!(ENGLISH_FILE.starts_with("{\n  \"language.code\": \"en\",\n  \"language.name\": \"English\","));
    }
}
