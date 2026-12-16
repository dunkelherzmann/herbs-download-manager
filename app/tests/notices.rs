//! THIRD-PARTY-NOTICES.md goes with every package, so it names every font egui builds into the app and carries each
//! one's licence.

use std::path::Path;

fn read(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path)).unwrap()
}

#[test]
fn every_font_egui_builds_in_is_in_the_notices_with_its_licence() {
    let notices = read("THIRD-PARTY-NOTICES.md");
    let fonts = egui::FontDefinitions::default().font_data;
    assert!(!fonts.is_empty());
    for name in fonts.keys() {
        // A line of the font's licence, as its own file in the epaint_default_fonts crate has it.
        let licence: &[&str] = match name.as_str() {
            "Hack" => &["Copyright (c) 2018 Source Foundry Authors", "BITSTREAM VERA LICENSE", "DejaVu project was committed to the public domain"],
            "Ubuntu-Light" => &["Copyright 2011 Canonical Ltd.", "UBUNTU FONT LICENCE Version 1.0", "The Original Version must retain its name"],
            "egui-icons" => &["emoji-icon-font", "Copyright (c) 2014 John Slegers"],
            other => panic!("egui builds in a font the notices don't cover: {other}"),
        };
        assert!(notices.contains(&format!("`{name}`")), "the notices don't name {name}");
        for line in licence {
            assert!(notices.contains(line), "the notices lack {name}'s licence: {line:?}");
        }
    }
}
