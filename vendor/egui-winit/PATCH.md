# egui-winit 0.37.0, one line changed

A copy of egui-winit 0.37.0 (MIT OR Apache-2.0, https://github.com/emilk/egui) used through `[patch.crates-io]` in
the workspace's Cargo.toml. One line differs, in `src/lib.rs` at `WindowEvent::ModifiersChanged`:

    - self.modifiers.mac_cmd = is_mac && super_;
    + self.modifiers.mac_cmd = super_;

Upstream drops the Super (Windows) key everywhere but the Mac, so no app can have a Ctrl+Super shortcut. The app's
keys on Linux need it: Show Sidebar Ctrl+Super+S and Keep on Top Ctrl+Super+T (design/desktop/layout.md, "Words per
system"; Ctrl+Alt+T is Ubuntu's terminal). `command` is unchanged (Ctrl outside the Mac), so every other shortcut
reads as before. When egui is updated, copy the new egui-winit here and change the same line again.
