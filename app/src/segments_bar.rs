//! The segments bar (§6, layout.md "Segments bar under a name"): a finished download all green; otherwise each
//! segment's downloaded part green once the segment is complete, in the accent colour while a connection works on
//! it and grey while it waits, with a thin gap where each later segment starts; what is still to fetch left empty.
//! The list draws it small under a name, the Download window large at its top.

use egui::{Color32, Painter, Rect};
use hd_core::manager::{Row, Status};
use hd_core::segments::Segment;

/// What one coloured piece of the bar stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Done,
    Working,
    Waiting,
    Failed,
}

/// The bar's pieces as fractions of its width (start, end, what), and where each later segment starts.
pub fn pieces(row: &Row, segments: &[Segment]) -> (Vec<(f32, f32, Piece)>, Vec<f32>) {
    if row.status == Status::Finished {
        return (vec![(0.0, 1.0, Piece::Done)], Vec::new());
    }
    let failed = matches!(row.status, Status::Failed(_));
    let size = row.size.unwrap_or(0);
    if size == 0 || segments.is_empty() {
        // No segments known: one piece up to the fraction done.
        let done = row.fraction.unwrap_or(0.0).clamp(0.0, 1.0) as f32;
        let what = if failed { Piece::Failed } else if row.status.is_running() { Piece::Working } else { Piece::Waiting };
        let end = if failed { done.max(0.01) } else { done };
        return (if end > 0.0 { vec![(0.0, end, what)] } else { Vec::new() }, Vec::new());
    }
    let at = |b: u64| (b as f64 / size as f64).clamp(0.0, 1.0) as f32;
    let list = segments
        .iter()
        .filter(|s| s.pos > s.start)
        .map(|s| {
            let what = if s.pos >= s.end {
                Piece::Done
            } else if failed {
                Piece::Failed
            } else if s.owner.is_some() {
                Piece::Working
            } else {
                Piece::Waiting
            };
            (at(s.start), at(s.pos), what)
        })
        .collect();
    (list, segments.iter().skip(1).map(|s| at(s.start)).collect())
}

/// Paints the bar in `rect`: the track, the pieces and the gaps between segments.
pub fn paint(painter: &Painter, rect: Rect, row: &Row, segments: &[Segment], colors: Colors) {
    let radius = (rect.height() / 2.0).min(4.0);
    painter.rect_filled(rect, radius, colors.track);
    let (list, starts) = pieces(row, segments);
    let clip = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let x = |f: f32| rect.left() + rect.width() * f;
    for (a, b, what) in list {
        let color = match what {
            Piece::Done => colors.done,
            Piece::Working => colors.working,
            Piece::Waiting => colors.waiting,
            Piece::Failed => colors.failed,
        };
        let piece = Rect::from_x_y_ranges(x(a)..=x(b).max(x(a) + 1.0), rect.y_range());
        clip.rect_filled(piece, radius, color);
    }
    for s in starts {
        clip.rect_filled(Rect::from_x_y_ranges(x(s)..=x(s) + 1.0, rect.y_range()), 0.0, colors.gap);
    }
}

/// Paints a torrent's bar in `rect`: the track, and green where it has the pieces, one part per piece or run of
/// pieces (`hd_core::torrent::piece_map`), side by side parts joined into one.
pub fn paint_map(painter: &Painter, rect: Rect, map: &[bool], colors: Colors) {
    let radius = (rect.height() / 2.0).min(4.0);
    painter.rect_filled(rect, radius, colors.track);
    let clip = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let x = |i: usize| rect.left() + rect.width() * i as f32 / map.len().max(1) as f32;
    let mut i = 0;
    while i < map.len() {
        if !map[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < map.len() && map[i] {
            i += 1;
        }
        // At least a point wide, so a lone piece of thousands still shows.
        clip.rect_filled(Rect::from_x_y_ranges(x(start)..=x(i).max(x(start) + 1.0), rect.y_range()), 0.0, colors.done);
    }
}

#[derive(Clone, Copy)]
pub struct Colors {
    pub track: Color32,
    pub done: Color32,
    pub working: Color32,
    pub waiting: Color32,
    pub failed: Color32,
    /// The background, where each later segment starts.
    pub gap: Color32,
}

impl Colors {
    pub fn of(ui: &egui::Ui) -> Colors {
        let p = crate::theme::of(ui);
        Colors {
            track: p.capsule_on,
            done: p.success,
            working: crate::theme::accent(ui.visuals().dark_mode),
            waiting: p.secondary,
            failed: p.danger,
            gap: p.content,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(status: Status, size: u64) -> Row {
        let mut r: Row = base_row();
        r.status = status;
        r.size = Some(size);
        r
    }

    fn base_row() -> Row {
        Row {
            id: 1,
            name: "a.bin".into(),
            kind: hd_core::format::FileKind::of("a.bin"),
            category: hd_core::categories::Id::Other,
            status: Status::Downloading,
            status_text: String::new(),
            downloaded: 0,
            size: None,
            fraction: Some(0.5),
            speed: 0,
            time_left: None,
            active_connections: 0,
            allowed_connections: 8,
            sources_in_use: 1,
            sources_known: 1,
            connections_text: String::new(),
            mirrors_text: String::new(),
            connections_sort: 0,
            mirrors_sort: 0,
            added: 0,
            finished: None,
            folder: Default::default(),
            url: String::new(),
            path: None,
            live: Vec::new(),
            resumable: true,
            needs_login: None,
            unpacked: None,
            unpack_failed: false,
            unpack_percent: None,
            note: String::new(),
        }
    }

    fn seg(start: u64, end: u64, pos: u64, owner: Option<usize>) -> Segment {
        Segment { start, end, pos, owner }
    }

    #[test]
    fn finished_is_all_done() {
        let (list, starts) = pieces(&row(Status::Finished, 100), &[seg(0, 50, 50, None), seg(50, 100, 100, None)]);
        assert_eq!(list, vec![(0.0, 1.0, Piece::Done)]);
        assert!(starts.is_empty());
    }

    #[test]
    fn segments_are_coloured_by_state_with_gaps_left_empty() {
        let segs = [seg(0, 40, 40, None), seg(40, 70, 50, Some(1)), seg(70, 100, 80, None)];
        let (list, starts) = pieces(&row(Status::Downloading, 100), &segs);
        assert_eq!(list, vec![(0.0, 0.4, Piece::Done), (0.4, 0.5, Piece::Working), (0.7, 0.8, Piece::Waiting)]);
        assert_eq!(starts, vec![0.4, 0.7]);
    }

    #[test]
    fn untouched_segments_draw_nothing() {
        let (list, _) = pieces(&row(Status::Paused, 100), &[seg(0, 50, 0, None), seg(50, 100, 60, None)]);
        assert_eq!(list, vec![(0.5, 0.6, Piece::Waiting)]);
    }

    #[test]
    fn without_segments_the_fraction_fills_one_piece() {
        let (list, _) = pieces(&row(Status::Paused, 100), &[]);
        assert_eq!(list, vec![(0.0, 0.5, Piece::Waiting)]);
        let mut failed = row(Status::Failed("404".into()), 0);
        failed.fraction = None;
        assert_eq!(pieces(&failed, &[]).0, vec![(0.0, 0.01, Piece::Failed)]);
    }
}
