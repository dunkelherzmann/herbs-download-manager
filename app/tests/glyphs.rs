//! Off the Mac the window draws with Inter, which travels inside the app, and egui's own fonts after it (theme.rs).
//! A character none of them has is taken from whatever font the system has, or drawn as a box, and the window tests
//! stop on it (egui_kittest panics on a missing glyph). The Mac's SF has more characters, so its tests pass on text
//! that fails on Linux and Windows. This test checks the window's words against Inter on every machine, the Mac too.

use std::path::Path;

use egui::epaint::text::{Fonts, TextOptions};
use egui::FontFamily;

fn inter() -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/Inter-Variable.ttf")).unwrap()
}

/// Every string in a language file, with its key.
fn strings(value: &serde_json::Value, key: &str, out: &mut Vec<(String, String)>) {
    match value {
        serde_json::Value::String(s) => out.push((key.to_owned(), s.clone())),
        serde_json::Value::Object(map) => map.iter().for_each(|(k, v)| strings(v, k, out)),
        serde_json::Value::Array(items) => items.iter().for_each(|v| strings(v, key, out)),
        _ => {}
    }
}

#[test]
fn every_character_of_the_desktop_language_files_is_in_the_fonts_the_app_brings() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/languages");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.file_name().unwrap().to_str().unwrap().starts_with("desktop-"))
        .collect();
    files.sort();
    assert!(files.len() >= 2, "no desktop language files in {}", dir.display());

    let mut fonts = Fonts::new(TextOptions::default(), hdm_app::theme::fonts(inter()));
    let mut missing = Vec::new();
    for file in &files {
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let mut found = Vec::new();
        strings(&json, "", &mut found);
        for (key, text) in found {
            for c in text.chars().filter(|c| !c.is_control()) {
                if !fonts.has_glyph(&egui::FontId::new(13.5, FontFamily::Proportional), c) {
                    let name = file.file_name().unwrap().to_string_lossy();
                    missing.push(format!("{name} {key}: {c:?} (U+{:04X})", c as u32));
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "these characters are in no font the app brings, so Linux and Windows draw them from a system font or as a \
         box and their window tests stop on them: use another character or none\n{}",
        missing.join("\n")
    );
}

/// The check itself: a character Inter and egui's fonts lack is caught, one they have is not.
#[test]
fn the_check_catches_a_character_the_fonts_lack() {
    let mut fonts = Fonts::new(TextOptions::default(), hdm_app::theme::fonts(inter()));
    let font = egui::FontId::new(13.5, FontFamily::Proportional);
    assert!(fonts.has_glyph(&font, '…'));
    assert!(!fonts.has_glyph(&font, '▸'), "▸ is no longer missing: pick another character Inter lacks");
}
