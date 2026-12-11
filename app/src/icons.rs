//! The window's monochrome icons, drawn by the app so they are sharp at any size and the same on every system
//! (layout.md [28]). Each is drawn on a 16-point grid scaled into its rectangle, in the colour of the text beside it.

use egui::{Color32, Painter, Pos2, Rect, Stroke, vec2};
use hd_core::format::{FileKind, Filter};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    NewDownload,
    Resume,
    Pause,
    StartQueue,
    StopQueue,
    StopAll,
    Delete,
    Settings,
    Search,
    Pin,
    /// Keep on Top while on: the pin filled.
    PinOn,
    Menu,
    Folder,
    Down,
    Check,
    Clock,
    Compressed,
    Document,
    Music,
    Picture,
    Video,
    Program,
    Other,
    ChevronRight,
    ChevronDown,
    ChevronUp,
    /// A torrent: a horseshoe magnet, its poles up (torrent-add.png).
    Magnet,
    /// A category of one's own (main-categories.png, P12): a price tag, its hole at the upper left.
    Tag,
}

impl Icon {
    pub fn of_filter(f: Filter) -> Icon {
        match f {
            Filter::All => Icon::Folder,
            Filter::Downloading => Icon::Down,
            Filter::Paused => Icon::Pause,
            Filter::Finished => Icon::Check,
            Filter::Unfinished => Icon::Clock,
        }
    }

    pub fn of_kind(k: FileKind) -> Icon {
        match k {
            FileKind::Compressed => Icon::Compressed,
            FileKind::Documents => Icon::Document,
            FileKind::Music => Icon::Music,
            FileKind::Pictures => Icon::Picture,
            FileKind::Video => Icon::Video,
            FileKind::Programs => Icon::Program,
            FileKind::Other => Icon::Other,
        }
    }
}

/// Draws `icon` centred in `rect`, `size` points across.
pub fn paint(painter: &Painter, rect: Rect, size: f32, icon: Icon, color: Color32) {
    let s = size / 16.0;
    let o = rect.center() - vec2(8.0, 8.0) * s;
    let p = |x: f32, y: f32| -> Pos2 { o + vec2(x, y) * s };
    let stroke = Stroke::new((1.4 * s).max(1.0), color);
    let line = |pts: &[(f32, f32)]| {
        painter.line(pts.iter().map(|(x, y)| p(*x, *y)).collect(), stroke);
    };
    let rect_at = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(p(x0, y0), p(x1, y1));
    let page = || line(&[(10.0, 1.5), (3.5, 1.5), (3.5, 14.5), (12.5, 14.5), (12.5, 4.0), (10.0, 1.5), (10.0, 4.0), (12.5, 4.0)]);
    match icon {
        Icon::NewDownload => {
            // A chain link running from the lower left to the upper right, and apart from it a plus at the lower
            // right (as the mockup's glyph).
            let capsule = |c: (f32, f32)| {
                let (u, n) = (vec2(1.0, -1.0).normalized(), vec2(1.0, 1.0).normalized());
                let (half, r) = (1.8, 2.1);
                let centre = vec2(c.0, c.1);
                let mut pts = Vec::with_capacity(26);
                for (end, from) in [(centre + u * half, n), (centre - u * half, -n)] {
                    for i in 0..=12 {
                        let a = i as f32 / 12.0 * std::f32::consts::PI;
                        let v = from * a.cos() + (if from == n { u } else { -u }) * a.sin();
                        let q = end + v * r;
                        pts.push(p(q.x, q.y));
                    }
                }
                painter.add(egui::Shape::closed_line(pts, stroke));
            };
            capsule((5.0, 9.0));
            capsule((9.0, 5.0));
            line(&[(12.8, 10.1), (12.8, 15.5)]);
            line(&[(10.1, 12.8), (15.5, 12.8)]);
        }
        Icon::Resume => {
            painter.add(egui::Shape::convex_polygon(vec![p(4.0, 2.5), p(13.5, 8.0), p(4.0, 13.5)], color, Stroke::NONE));
        }
        Icon::Pause => {
            painter.rect_filled(rect_at(3.5, 2.5, 6.5, 13.5), 1.0 * s, color);
            painter.rect_filled(rect_at(9.5, 2.5, 12.5, 13.5), 1.0 * s, color);
        }
        Icon::StartQueue => {
            painter.add(egui::Shape::convex_polygon(vec![p(1.0, 2.0), p(5.5, 4.5), p(1.0, 7.0)], color, Stroke::NONE));
            line(&[(7.5, 4.5), (15.0, 4.5)]);
            line(&[(4.0, 8.5), (15.0, 8.5)]);
            line(&[(4.0, 12.5), (15.0, 12.5)]);
        }
        Icon::StopQueue => {
            painter.circle_stroke(p(8.0, 8.0), 6.5 * s, stroke);
            painter.rect_filled(rect_at(5.5, 5.5, 10.5, 10.5), 1.0 * s, color);
        }
        Icon::StopAll => {
            painter.rect_filled(rect_at(2.5, 2.5, 13.5, 13.5), 1.5 * s, color);
        }
        Icon::Delete => {
            line(&[(1.5, 3.5), (14.5, 3.5)]);
            line(&[(6.0, 3.5), (6.0, 1.5), (10.0, 1.5), (10.0, 3.5)]);
            line(&[(3.0, 3.5), (4.0, 14.5), (12.0, 14.5), (13.0, 3.5)]);
            line(&[(6.5, 6.5), (6.5, 11.5)]);
            line(&[(9.5, 6.5), (9.5, 11.5)]);
        }
        Icon::Settings => {
            painter.circle_stroke(p(8.0, 8.0), 2.3 * s, stroke);
            painter.circle_stroke(p(8.0, 8.0), 4.8 * s, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (sin, cos) = a.sin_cos();
                painter.line_segment([p(8.0 + 4.8 * cos, 8.0 + 4.8 * sin), p(8.0 + 7.3 * cos, 8.0 + 7.3 * sin)], Stroke::new(stroke.width * 1.5, color));
            }
        }
        Icon::Search => {
            painter.circle_stroke(p(6.5, 6.5), 4.8 * s, stroke);
            painter.line_segment([p(10.0, 10.0), p(14.5, 14.5)], Stroke::new(stroke.width * 1.2, color));
        }
        Icon::Pin => {
            // Head, body narrowing to a collar, the collar, and the needle (Herb's Contacts Optimizer's pin).
            line(&[(4.0, 0.5), (12.0, 0.5)]);
            line(&[(5.5, 0.5), (5.5, 6.0), (2.5, 9.5), (13.5, 9.5), (10.5, 6.0), (10.5, 0.5)]);
            line(&[(8.0, 9.5), (8.0, 16.0)]);
        }
        Icon::PinOn => {
            line(&[(4.0, 0.5), (12.0, 0.5)]);
            painter.add(egui::Shape::convex_polygon(vec![p(5.5, 0.5), p(10.5, 0.5), p(10.5, 6.0), p(13.5, 9.5), p(2.5, 9.5), p(5.5, 6.0)], color, stroke));
            line(&[(8.0, 9.5), (8.0, 16.0)]);
        }
        Icon::Menu => {
            for y in [3.5, 8.0, 12.5] {
                line(&[(1.5, y), (14.5, y)]);
            }
        }
        Icon::Folder => line(&[(1.5, 4.0), (1.5, 13.5), (14.5, 13.5), (14.5, 5.5), (7.5, 5.5), (6.0, 3.0), (1.5, 3.0), (1.5, 4.0)]),
        Icon::Down => {
            line(&[(8.0, 1.5), (8.0, 14.0)]);
            line(&[(3.0, 9.0), (8.0, 14.0), (13.0, 9.0)]);
        }
        Icon::Check => {
            painter.circle_stroke(p(8.0, 8.0), 6.5 * s, stroke);
            line(&[(5.0, 8.2), (7.2, 10.5), (11.2, 5.8)]);
        }
        Icon::Clock => {
            painter.circle_stroke(p(8.0, 8.0), 6.5 * s, stroke);
            line(&[(8.0, 4.0), (8.0, 8.0), (11.0, 9.5)]);
        }
        Icon::Compressed => {
            page();
            for y in [3.0, 6.0, 9.0] {
                line(&[(7.0, y), (8.5, y)]);
            }
            painter.rect_stroke(rect_at(6.5, 10.5, 9.0, 13.0), 0.5 * s, stroke, egui::StrokeKind::Middle);
        }
        Icon::Document | Icon::Other => page(),
        Icon::Music => {
            line(&[(6.0, 12.5), (6.0, 2.5), (13.0, 1.5), (13.0, 11.0)]);
            painter.circle_stroke(p(4.3, 12.7), 1.8 * s, stroke);
            painter.circle_stroke(p(11.3, 11.2), 1.8 * s, stroke);
        }
        Icon::Picture => {
            painter.rect_stroke(rect_at(1.5, 3.0, 14.5, 13.0), 1.0 * s, stroke, egui::StrokeKind::Middle);
            line(&[(1.5, 11.5), (6.0, 7.0), (9.0, 10.0), (11.0, 8.0), (14.5, 11.5)]);
        }
        Icon::Video => {
            painter.rect_stroke(rect_at(1.5, 3.5, 14.5, 12.5), 1.0 * s, stroke, egui::StrokeKind::Middle);
            line(&[(4.5, 3.5), (4.5, 12.5)]);
            line(&[(11.5, 3.5), (11.5, 12.5)]);
        }
        Icon::Program => {
            painter.rect_stroke(rect_at(2.0, 2.0, 14.0, 14.0), 1.0 * s, stroke, egui::StrokeKind::Middle);
            line(&[(8.0, 5.0), (8.0, 11.0)]);
            line(&[(5.0, 8.0), (11.0, 8.0)]);
        }
        Icon::ChevronRight => line(&[(6.0, 4.0), (10.0, 8.0), (6.0, 12.0)]),
        Icon::ChevronDown => line(&[(4.0, 6.0), (8.0, 10.0), (12.0, 6.0)]),
        Icon::ChevronUp => line(&[(4.0, 10.0), (8.0, 6.0), (12.0, 10.0)]),
        Icon::Magnet => {
            // Two legs joined by a half ring at the bottom, each pole closed and marked by a line across it.
            let arc = |r: f32, from_left: bool| -> Vec<Pos2> {
                (0..=12)
                    .map(|i| {
                        let t = i as f32 / 12.0 * std::f32::consts::PI;
                        let a = if from_left { std::f32::consts::PI - t } else { t };
                        p(8.0 + r * a.cos(), 8.5 + r * a.sin())
                    })
                    .collect()
            };
            let mut outline = vec![p(2.5, 1.5)];
            outline.extend(arc(5.5, true));
            outline.push(p(13.5, 1.5));
            outline.push(p(10.5, 1.5));
            outline.extend(arc(2.5, false));
            outline.push(p(5.5, 1.5));
            outline.push(p(2.5, 1.5));
            painter.add(egui::Shape::line(outline, stroke));
            line(&[(2.5, 5.0), (5.5, 5.0)]);
            line(&[(10.5, 5.0), (13.5, 5.0)]);
        }
        Icon::Tag => {
            line(&[(1.5, 2.5), (1.5, 8.0), (8.5, 15.0), (15.0, 8.5), (8.0, 1.5), (2.5, 1.5), (1.5, 2.5)]);
            painter.circle_stroke(p(5.0, 5.0), 1.2 * s, stroke);
        }
    }
}
