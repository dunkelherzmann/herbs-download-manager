# egui 0.37.0, one change

A copy of egui 0.37.0 (MIT OR Apache-2.0, https://github.com/emilk/egui; its `tests/` left out) used through
`[patch.crates-io]` in the workspace's Cargo.toml. One change, in `src/containers/menu.rs`, `SubMenu::show`: a submenu
opens on the side its parent menu opened on (each submenu records `hdm_opened_left` in the context's temporary data;
the popup's first choice is that side, the other side its alternative). Upstream always tries the right first, so
☰ ▸ Tasks, which opens to the left at the window's right edge, opened Delete ▸ back to the right, over the ☰ menu and
its Quit (design/desktop/layout.md, "No native menus"). When egui is updated, copy the new egui here and make the same
change again, or drop this copy if upstream cascades on its own.

Also `use core::f32;` is taken out of `src/containers/scene.rs`: as a path dependency its warnings show, and today's
Rust deprecates the module's `f32::EPSILON` it named (the primitive's own constant is the same value).
