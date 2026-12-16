//! The app's colours for light and dark: macOS 27's Finder on the Mac, GNOME Files on Linux and File Explorer
//! on Windows (sampled on the machines for Gallery Syncher). Only the colours: the layout and the shapes are
//! the app's own, the same on every system.
//!
//! The dark values keep the steps between the parts of a Finder window as captured on macOS 27
//! (sidebar a little darker than the content, bars a little lighter, controls lighter still), on
//! the system's window colour. The light values are the system's colours for the light
//! appearance; no light Finder window was looked at.

use egui::{Color32, CornerRadius, Stroke};

/// The colours the window is drawn with that egui's own style has no place for.
#[derive(Clone, Copy)]
pub struct Palette {
    /// The list and the contact's panel.
    pub content: Color32,
    /// The panel of address books.
    pub sidebar: Color32,
    /// The toolbar and the status bar.
    pub bar: Color32,
    /// A button, and one under the pointer or pressed.
    pub capsule: Color32,
    pub capsule_on: Color32,
    /// Hints, dimmed labels and explanations: at least 4.5:1 on the surfaces they rest on (content, sidebar, bars,
    /// an alert's sheet), as small text needs (`tests::small_text_reads`). The light systems' own greys (#808080, #767676) reach it only on white.
    pub secondary: Color32,
    pub separator: Color32,
    /// Red words (a wrong entry, a button that deletes): 4.5:1 too, on a button's fill as well. The Mac's light one is
    /// its accessible red; its dark one is the system's #ff4245 made lighter in the same hue (that reached only 4.2:1
    /// on an alert's sheet and 3.4:1 on a button), and GNOME's dark #ff938c likewise (4.1:1 on an alert's button).
    pub danger: Color32,
    /// A finished part of a download (the segments bar's green).
    pub success: Color32,
}

const fn grey(value: u8) -> Color32 {
    Color32::from_gray(value)
}

pub fn palette(dark: bool) -> Palette {
    #[cfg(target_os = "linux")]
    return gnome(dark);
    #[cfg(windows)]
    return explorer(dark);
    #[allow(unreachable_code)]
    if dark {
        Palette { content: grey(0x1e), sidebar: grey(0x1b), bar: grey(0x26), capsule: grey(0x38), capsule_on: grey(0x4c), secondary: grey(0x9a), separator: grey(0x39), danger: Color32::from_rgb(0xff, 0x75, 0x77), success: Color32::from_rgb(0x30, 0xd1, 0x58) }
    } else {
        Palette { content: grey(0xff), sidebar: grey(0xf3), bar: grey(0xf9), capsule: grey(0xec), capsule_on: grey(0xdc), secondary: grey(0x6e), separator: grey(0xe6), danger: Color32::from_rgb(0xd7, 0x00, 0x15), success: Color32::from_rgb(0x34, 0xc7, 0x59) }
    }
}

#[cfg(target_os = "linux")]
fn gnome(dark: bool) -> Palette {
    let rgb = Color32::from_rgb;
    if dark {
        Palette { content: rgb(0x1d, 0x1d, 0x20), sidebar: rgb(0x2e, 0x2e, 0x32), bar: rgb(0x26, 0x26, 0x29), capsule: rgb(0x33, 0x33, 0x36), capsule_on: rgb(0x4c, 0x4c, 0x52), secondary: rgb(0x9f, 0x9f, 0xa1), separator: rgb(0x48, 0x48, 0x4c), danger: rgb(0xff, 0xa0, 0x9a), success: rgb(0x26, 0xa2, 0x69) }
    } else {
        Palette { content: grey(0xff), sidebar: rgb(0xeb, 0xeb, 0xed), bar: grey(0xf7), capsule: grey(0xec), capsule_on: grey(0xdf), secondary: rgb(0x6a, 0x6a, 0x6e), separator: rgb(0xdb, 0xdb, 0xdc), danger: rgb(0xc0, 0x1c, 0x28), success: rgb(0x26, 0xa2, 0x69) }
    }
}

#[cfg(windows)]
fn explorer(dark: bool) -> Palette {
    if dark {
        Palette { content: grey(0x19), sidebar: grey(0x19), bar: grey(0x1c), capsule: grey(0x2d), capsule_on: grey(0x38), secondary: grey(0x9d), separator: grey(0x2b), danger: Color32::from_rgb(0xff, 0x99, 0xa4), success: Color32::from_rgb(0x6c, 0xcb, 0x5f) }
    } else {
        Palette { content: grey(0xff), sidebar: grey(0xf9), bar: grey(0xf7), capsule: grey(0xf0), capsule_on: grey(0xe5), secondary: grey(0x70), separator: grey(0xe5), danger: Color32::from_rgb(0xc4, 0x2b, 0x1c), success: Color32::from_rgb(0x0f, 0x7b, 0x0f) }
    }
}

/// The colours of egui's own parts for each system.
struct Base {
    label: Color32,
    sheet: Color32,
    field: Color32,
    stripe: Color32,
    link: Color32,
    selection: Color32,
    /// A tick box or radio button, visible on every row.
    tick: Color32,
}

fn base(dark: bool) -> Base {
    let rgb = Color32::from_rgb;
    #[cfg(target_os = "linux")]
    return if dark {
        Base { label: grey(0xff), sheet: rgb(0x36, 0x36, 0x3a), field: rgb(0x2a, 0x2a, 0x2d), stripe: rgb(0x22, 0x22, 0x25), link: rgb(0x78, 0xae, 0xed), selection: rgb(0x00, 0x73, 0xe5), tick: grey(0x5c) }
    } else {
        Base { label: rgb(0x2f, 0x2f, 0x34), sheet: grey(0xff), field: grey(0xff), stripe: grey(0xf7), link: rgb(0x00, 0x62, 0xc4), selection: rgb(0x00, 0x73, 0xe5), tick: grey(0xc8) }
    };
    #[cfg(windows)]
    return if dark {
        Base { label: grey(0xff), sheet: grey(0x20), field: grey(0x2d), stripe: grey(0x1d), link: rgb(0x99, 0xeb, 0xff), selection: rgb(0x00, 0x5f, 0xb8), tick: grey(0x5c) }
    } else {
        Base { label: grey(0x1a), sheet: grey(0xf9), field: grey(0xff), stripe: grey(0xfa), link: rgb(0x00, 0x3e, 0x92), selection: rgb(0x00, 0x67, 0xc0), tick: grey(0xc8) }
    };
    #[allow(unreachable_code)]
    if dark {
        // The stripe is the system's second row colour: 5% white on dark, #f4f5f5 on light.
        Base { label: grey(0xdd), sheet: grey(0x2a), field: grey(0x30), stripe: grey(0x29), link: rgb(0x41, 0x9c, 0xff), selection: rgb(0x00, 0x59, 0xd1), tick: grey(0x5c) }
    } else {
        Base { label: grey(0x26), sheet: grey(0xf6), field: grey(0xff), stripe: rgb(0xf4, 0xf5, 0xf5), link: rgb(0x00, 0x68, 0xda), selection: rgb(0x00, 0x64, 0xe1), tick: grey(0xc8) }
    }
}

/// The system's accent colour (the selection's, before a list pales it for its rows).
pub fn accent(dark: bool) -> Color32 {
    base(dark).selection
}

/// A selected line's fill, in the list and the sidebar: the accent as a tint under the line's own words.
pub fn selected_row(v: &egui::Visuals) -> Color32 {
    v.selection.bg_fill.gamma_multiply(if v.dark_mode { 0.45 } else { 0.22 })
}

/// The red of words in the list: on a selected row's tint, a stronger one that still reads.
pub fn row_danger(dark: bool, selected: bool) -> Color32 {
    match (selected, dark) {
        (false, _) => palette(dark).danger,
        (true, true) => Color32::from_rgb(0xff, 0xa8, 0xa4),
        (true, false) => Color32::from_rgb(0xa0, 0x00, 0x10),
    }
}

/// A toggled glyph's colour: the accent, lighter in dark mode so it reads on a grey tile.
pub fn accent_glyph(dark: bool) -> Color32 {
    if dark { base(dark).link } else { base(dark).selection }
}

/// A button with red words (Delete for Good, Replace): under the pointer and pressed its fill moves a step away from
/// its red (darker in dark mode, lighter in light), as the usual step toward it took the red under 4.5:1, and it's
/// outlined in its red, which shows the state plainly where that step is faint (light mode).
pub fn red_words_button(v: &mut egui::Visuals, red: Color32) {
    let rest = v.widgets.inactive.weak_bg_fill;
    let dark = v.dark_mode;
    // `t` of the way to black (dark) or to the fill's own white (light), keeping its opacity.
    let step = |t: f32| {
        let [r, g, b, a] = rest.to_array();
        let move_to = |c: u8| if dark { f32::from(c) * (1.0 - t) } else { f32::from(c) + (f32::from(a) - f32::from(c)) * t };
        Color32::from_rgba_premultiplied(move_to(r).round() as u8, move_to(g).round() as u8, move_to(b).round() as u8, a)
    };
    v.widgets.hovered.weak_bg_fill = step(0.2);
    v.widgets.active.weak_bg_fill = step(0.4);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, red);
    v.widgets.active.bg_stroke = Stroke::new(1.5, red);
}

/// The palette for the appearance this part of the window is drawn in.
pub fn of(ui: &egui::Ui) -> Palette {
    palette(ui.visuals().dark_mode)
}

fn visuals(dark: bool) -> egui::Visuals {
    let p = palette(dark);
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let b = base(dark);
    let label = b.label;
    let radius = CornerRadius::same(6);
    v.panel_fill = p.content;
    v.window_fill = b.sheet;
    v.extreme_bg_color = p.content;
    v.text_edit_bg_color = Some(b.field);
    v.faint_bg_color = b.stripe;
    v.weak_text_color = Some(p.secondary);
    v.hyperlink_color = b.link;
    v.selection.bg_fill = b.selection;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_stroke = Stroke::new(1.0, p.separator);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.separator);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, label);
    for (widget, fill) in [(&mut v.widgets.inactive, p.capsule), (&mut v.widgets.hovered, p.capsule_on), (&mut v.widgets.active, p.capsule_on), (&mut v.widgets.open, p.capsule_on)] {
        // Tick boxes and radio buttons are filled with this one, buttons with the weak one.
        widget.bg_fill = b.tick;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke = Stroke::new(1.0, label);
        widget.corner_radius = radius;
        widget.expansion = 0.0;
    }
    v.widgets.noninteractive.corner_radius = radius;
    // GNOME's dark buttons are white laid over what is behind them, so one on an alert's lighter sheet shows as
    // plainly as one on the window (opaque, an alert's buttons had almost the sheet's own fill). Over the content
    // these give the palette's capsule and capsule_on.
    #[cfg(target_os = "linux")]
    if dark {
        v.widgets.inactive.weak_bg_fill = Color32::from_white_alpha(26);
        for widget in [&mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            widget.weak_bg_fill = Color32::from_white_alpha(54);
        }
    }
    v
}

/// The window's fonts: `primary` (SF on the Mac, Inter elsewhere) first, then egui's own for what it lacks.
pub fn fonts(primary: Vec<u8>) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("system".into(), egui::FontData::from_owned(primary).into());
    fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "system".into());
    fonts
}

/// Gives the window its fonts, sizes, spacing and both sets of colours.
pub fn install(ctx: &egui::Context) {
    // The Mac's own font on the Mac; elsewhere Inter, which is close to it and travels inside the app,
    // so the three versions look alike whatever fonts a machine has.
    #[cfg(target_os = "macos")]
    let font = std::fs::read("/System/Library/Fonts/SFNS.ttf").ok();
    #[cfg(not(target_os = "macos"))]
    let font = Some(include_bytes!("../assets/Inter-Variable.ttf").to_vec());
    if let Some(bytes) = font {
        ctx.set_fonts(fonts(bytes));
    }
    ctx.set_visuals_of(egui::Theme::Dark, visuals(true));
    ctx.set_visuals_of(egui::Theme::Light, visuals(false));
    ctx.all_styles_mut(|style| {
        use egui::{FontFamily::Proportional, FontId, TextStyle};
        style.text_styles.insert(TextStyle::Body, FontId::new(13.5, Proportional));
        style.text_styles.insert(TextStyle::Button, FontId::new(13.5, Proportional));
        style.text_styles.insert(TextStyle::Small, FontId::new(11.0, Proportional));
        style.text_styles.insert(TextStyle::Heading, FontId::new(19.0, Proportional));
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.interact_size.y = 26.0;
        // Hover texts as narrow as the Mac's, so they open below their control and cover little.
        style.spacing.tooltip_width = 300.0;
        // A list that scrolls shows so at rest, with a thin bar beside what is in it.
        style.spacing.scroll.floating_width = 4.0;
        style.spacing.scroll.floating_allocated_width = 8.0;
        style.spacing.scroll.dormant_handle_opacity = 0.35;
    });
}

/// Bold, from the variable font's weight axis (SF on the Mac, Inter elsewhere).
pub fn bold(text: impl Into<egui::RichText>) -> egui::RichText {
    text.into().variation("wght", 680.0)
}

/// Follows the desktop's light or dark on Linux. winit doesn't ask the desktop there (on Wayland a window's theme is
/// only what the app sets), so egui knew no system theme and drew dark always. The portal's color-scheme says it,
/// inside the Flatpak and out: 1 prefers dark; 0 (no preference) and 2 are light, as GNOME draws them. A change
/// (SettingChanged) turns the window at once. The window opened again after a close brings its own context.
#[cfg(target_os = "linux")]
pub fn follow_desktop(ctx: &egui::Context) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, Once};
    use zbus::zvariant::OwnedValue;

    static DARK: AtomicBool = AtomicBool::new(false);
    static LIVE: Mutex<Option<egui::Context>> = Mutex::new(None);
    static STARTED: Once = Once::new();
    const PORTAL: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    const SETTINGS: &str = "org.freedesktop.portal.Settings";

    fn scheme(value: &OwnedValue) -> Option<u32> {
        // ReadOne answers the number; the older Read wraps it in one more variant.
        u32::try_from(value).ok().or_else(|| match &**value {
            zbus::zvariant::Value::Value(inner) => u32::try_from(&**inner).ok(),
            _ => None,
        })
    }
    // A window's frame reads the scheme when it's made; a change while it's open needs telling (`frames`).
    fn set(dark: bool, frames: bool) {
        DARK.store(dark, Ordering::SeqCst);
        if let Some(ctx) = LIVE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            ctx.options_mut(|o| o.fallback_theme = if dark { egui::Theme::Dark } else { egui::Theme::Light });
            if frames {
                let theme = if dark { egui::SystemTheme::Dark } else { egui::SystemTheme::Light };
                for id in ctx.input(|i| i.raw.viewports.keys().copied().collect::<Vec<_>>()) {
                    ctx.send_viewport_cmd_to(id, egui::ViewportCommand::SetTheme(theme));
                }
            }
            ctx.request_repaint();
        }
    }

    *LIVE.lock().unwrap_or_else(|e| e.into_inner()) = Some(ctx.clone());
    STARTED.call_once(|| {
        let Ok(bus) = zbus::blocking::Connection::session() else { return };
        let read = |method: &str| -> Option<u32> {
            let reply = bus.call_method(Some(PORTAL), PATH, Some(SETTINGS), method, &("org.freedesktop.appearance", "color-scheme")).ok()?;
            scheme(&reply.body().deserialize::<OwnedValue>().ok()?)
        };
        DARK.store(read("ReadOne").or_else(|| read("Read")) == Some(1), Ordering::SeqCst);
        std::thread::spawn(move || {
            let Ok(proxy) = zbus::blocking::Proxy::new(&bus, PORTAL, PATH, SETTINGS) else { return };
            let Ok(signals) = proxy.receive_signal("SettingChanged") else { return };
            for signal in signals {
                let Ok((space, key, value)) = signal.body().deserialize::<(String, String, OwnedValue)>() else { continue };
                if space == "org.freedesktop.appearance" && key == "color-scheme" {
                    set(scheme(&value) == Some(1), true);
                }
            }
        });
    });
    set(DARK.load(Ordering::SeqCst), false);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG's contrast ratio of two opaque colours.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let luminance = |c: Color32| {
            let channel = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
        };
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn small_text_reads() {
        for dark in [false, true] {
            let p = palette(dark);
            for (surface, behind) in [("content", p.content), ("sidebar", p.sidebar), ("bar", p.bar), ("sheet", base(dark).sheet)] {
                for (what, colour) in [("secondary", p.secondary), ("danger", p.danger)] {
                    let ratio = contrast(colour, behind);
                    assert!(ratio >= 4.5, "{what} on the {surface} ({}): {ratio:.2}:1", if dark { "dark" } else { "light" });
                }
            }
            // A failed row's red words, on both of the list's row colours, selected or not.
            for (row, behind) in [("plain", p.content), ("striped", base(dark).stripe)] {
                for (selected, drawn) in [(false, behind), (true, behind.blend(selected_row(&visuals(dark))))] {
                    let ratio = contrast(row_danger(dark, selected), drawn);
                    assert!(ratio >= 4.5, "red on a {row} row, selected {selected} ({}): {ratio:.2}:1", if dark { "dark" } else { "light" });
                }
            }
            // A button that deletes has red words on the fill the button really draws, at rest, under the pointer and
            // pressed, on the window and on an alert's sheet (Linux's dark fills are white laid over what is behind).
            let mut v = visuals(dark);
            red_words_button(&mut v, p.danger);
            assert_eq!((v.widgets.hovered.bg_stroke.color, v.widgets.active.bg_stroke.color), (p.danger, p.danger), "outlined in red under the pointer and pressed");
            for (surface, behind) in [("content", p.content), ("sheet", base(dark).sheet)] {
                for (state, fill) in [("at rest", v.widgets.inactive.weak_bg_fill), ("hovered", v.widgets.hovered.weak_bg_fill), ("pressed", v.widgets.active.weak_bg_fill)] {
                    let drawn = behind.blend(fill);
                    let ratio = contrast(p.danger, drawn);
                    assert!(ratio >= 4.5, "danger on a button {state} on the {surface} ({}): {ratio:.2}:1 on {drawn:?}", if dark { "dark" } else { "light" });
                }
            }
        }
    }
}
