//! Text the list shows, the same on every platform (SPECIFICATION.md §2.1, §2.2).

use crate::language::{text, text_with};
use crate::manager::Status;

/// The fixed file-type groups under each sidebar filter (§2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileKind {
    Compressed,
    Documents,
    Music,
    Pictures,
    Video,
    Programs,
    Other,
}

impl FileKind {
    pub const ALL: [FileKind; 7] = [
        FileKind::Compressed,
        FileKind::Documents,
        FileKind::Music,
        FileKind::Pictures,
        FileKind::Video,
        FileKind::Programs,
        FileKind::Other,
    ];

    pub fn of(name: &str) -> FileKind {
        let lower = name.to_ascii_lowercase();
        let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
        // A part of a split archive ("Film.7z.001") is one too (§20).
        if !ext.is_empty() && ext.bytes().all(|b| b.is_ascii_digit()) && crate::unpack::is_archive(&lower) {
            return FileKind::Compressed;
        }
        FileKind::ALL.into_iter().find(|k| k.types().contains(&ext)).unwrap_or(FileKind::Other)
    }

    /// The file types (extensions, lower case, without the dot) of this group; the built-in categories start with
    /// them (§21). Other has none.
    pub fn types(self) -> &'static [&'static str] {
        match self {
            FileKind::Compressed => &["zip", "rar", "7z", "gz", "tgz", "xz", "bz2", "zst", "tar", "lz", "lzma", "cab", "z"],
            FileKind::Documents => &[
                "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "txt", "rtf", "md", "csv", "epub", "pages",
                "numbers", "key",
            ],
            FileKind::Music => &["mp3", "flac", "wav", "aac", "m4a", "ogg", "opus", "wma", "aiff", "alac"],
            FileKind::Pictures => &["jpg", "jpeg", "png", "gif", "webp", "heic", "tif", "tiff", "bmp", "svg", "raw", "psd"],
            FileKind::Video => &["mp4", "mkv", "mov", "avi", "webm", "m4v", "wmv", "flv", "mpg", "mpeg", "ts"],
            FileKind::Programs => &[
                "dmg", "pkg", "app", "exe", "msi", "msix", "deb", "rpm", "appimage", "flatpak", "apk", "iso", "img", "jar",
            ],
            FileKind::Other => &[],
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            FileKind::Compressed => "Compressed",
            FileKind::Documents => "Documents",
            FileKind::Music => "Music",
            FileKind::Pictures => "Pictures",
            FileKind::Video => "Video",
            FileKind::Programs => "Programs",
            FileKind::Other => "Other",
        }
    }

    /// Its name's key in the language file.
    pub fn key(self) -> &'static str {
        match self {
            FileKind::Compressed => "kind.compressed",
            FileKind::Documents => "kind.documents",
            FileKind::Music => "kind.music",
            FileKind::Pictures => "kind.pictures",
            FileKind::Video => "kind.video",
            FileKind::Programs => "kind.programs",
            FileKind::Other => "kind.otherFiles",
        }
    }
}

/// The sidebar's status filters (§2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    All,
    Downloading,
    Paused,
    Finished,
    Unfinished,
}

impl Filter {
    pub const ALL: [Filter; 5] = [Filter::All, Filter::Downloading, Filter::Paused, Filter::Finished, Filter::Unfinished];

    pub fn title(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Downloading => "Downloading",
            Filter::Paused => "Paused",
            Filter::Finished => "Finished",
            Filter::Unfinished => "Unfinished",
        }
    }

    /// Its name's key in the language file.
    pub fn key(self) -> &'static str {
        match self {
            Filter::All => "filter.all",
            Filter::Downloading => "filter.downloading",
            Filter::Paused => "filter.paused",
            Filter::Finished => "filter.finished",
            Filter::Unfinished => "filter.unfinished",
        }
    }

    pub fn matches(self, status: &Status) -> bool {
        match self {
            Filter::All => true,
            Filter::Downloading => status.is_running(),
            Filter::Paused => matches!(status, Status::Paused | Status::Waiting),
            Filter::Finished => *status == Status::Finished,
            Filter::Unfinished => *status != Status::Finished,
        }
    }
}

/// L2: Waiting, Connecting, Downloading 47%, Finishing…, Paused 47%, Finished, Failed (reason).
pub fn status_text(status: &Status, fraction: Option<f64>) -> String {
    let pct = |key: &str, with_percent: &str| match fraction {
        Some(f) => text_with(with_percent, &[("percent", &((f * 100.0).floor() as u32).to_string())]),
        None => text(key),
    };
    match status {
        Status::Waiting => text("status.waiting"),
        Status::Connecting => text("status.connecting"),
        Status::Downloading => pct("status.downloading", "status.downloading.percent"),
        Status::Finishing => text("status.finishing"),
        Status::Paused => pct("status.paused", "status.paused.percent"),
        Status::Finished => text("status.finished"),
        Status::Failed(reason) => text_with("status.failed", &[("reason", reason)]),
    }
}

/// What Add Links says of a link that didn't answer as a file (§5.3): "Needs a login", or "Offline (404 Not
/// Found)". Such a row is unchecked.
pub fn offline_text(error: &str) -> String {
    if error.starts_with(crate::transfer::LOGIN_NEEDED) || error.starts_with(&crate::transfer::login_needed()) || error.starts_with("401") {
        text("status.needsSignIn")
    } else {
        text_with("status.offline", &[("error", error)])
    }
}

/// "1.2 GB", "340 KB", "12 B" (decimal units, as Finder shows them; small figures in B, as torrent apps write them).
pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if n < 1000 {
        return format!("{n} B");
    }
    let mut value = n as f64 / 1000.0;
    let mut unit = 0;
    while value >= 999.95 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{} {}", value.round() as u64, UNITS[unit])
    } else {
        format!("{} {}", format!("{value:.1}").replace('.', &text("number.decimal")), UNITS[unit])
    }
}

/// L3: "1.2 GB / 4.0 GB", "1.2 GB / Unknown"; a finished download shows only its size.
pub fn size_text(downloaded: u64, size: Option<u64>, finished: bool) -> String {
    match size {
        Some(s) if finished => bytes(s),
        Some(s) => format!("{} / {}", bytes(downloaded), bytes(s)),
        None => text_with("size.ofUnknown", &[("done", &bytes(downloaded))]),
    }
}

/// L4: "2.4 MB/s"; empty when 0.
pub fn speed_text(speed: u64) -> String {
    if speed == 0 { String::new() } else { format!("{}/s", bytes(speed)) }
}

/// L5: "45 s", "12 min", "1 h 05 min", "3 d 4 h".
pub fn time_left_text(seconds: Option<u64>) -> String {
    let Some(s) = seconds else { return String::new() };
    match s {
        0..60 => text_with("time.seconds", &[("s", &s.to_string())]),
        60..3600 => text_with("time.minutes", &[("min", &s.div_ceil(60).min(59).to_string())]),
        3600..86400 => text_with("time.hours", &[("h", &(s / 3600).to_string()), ("min", &format!("{:02}", (s % 3600) / 60))]),
        _ => text_with("time.days", &[("d", &(s / 86400).to_string()), ("h", &((s % 86400) / 3600).to_string())]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_files_into_groups() {
        assert_eq!(FileKind::of("a.ZIP"), FileKind::Compressed);
        assert_eq!(FileKind::of("linux.tar.gz"), FileKind::Compressed);
        assert_eq!(FileKind::of("linux.tar.xz"), FileKind::Compressed);
        assert_eq!(FileKind::of("linux.tar.bz2"), FileKind::Compressed);
        assert_eq!(FileKind::of("Film.7z.001"), FileKind::Compressed);
        assert_eq!(FileKind::of("Film.part02.rar"), FileKind::Compressed);
        assert_eq!(FileKind::of("data.001"), FileKind::Other);
        assert_eq!(FileKind::of("Report.pdf"), FileKind::Documents);
        assert_eq!(FileKind::of("song.flac"), FileKind::Music);
        assert_eq!(FileKind::of("cat.heic"), FileKind::Pictures);
        assert_eq!(FileKind::of("movie.mkv"), FileKind::Video);
        assert_eq!(FileKind::of("Setup.exe"), FileKind::Programs);
        assert_eq!(FileKind::of("download"), FileKind::Other);
    }

    #[test]
    fn writes_sizes_speeds_and_times() {
        // Small figures in B, as torrent apps and AB Download Manager write them: "0 B/s" reads short in a column.
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1), "1 B");
        assert_eq!(bytes(999), "999 B");
        assert_eq!(bytes(1_000), "1.0 KB");
        assert_eq!(bytes(1_234), "1.2 KB");
        assert_eq!(bytes(340_000), "340 KB");
        assert_eq!(bytes(1_200_000_000), "1.2 GB");
        assert_eq!(bytes(999_999), "1.0 MB");
        assert_eq!(size_text(1_200_000_000, Some(4_000_000_000), false), "1.2 GB / 4.0 GB");
        assert_eq!(size_text(5_000, None, false), "5.0 KB / Unknown");
        assert_eq!(size_text(4_000, Some(4_000), true), "4.0 KB");
        assert_eq!(speed_text(2_400_000), "2.4 MB/s");
        assert_eq!(speed_text(12), "12 B/s");
        assert_eq!(speed_text(0), "");
        assert_eq!(time_left_text(Some(45)), "45 s");
        assert_eq!(time_left_text(Some(700)), "12 min");
        assert_eq!(time_left_text(Some(3900)), "1 h 05 min");
        assert_eq!(time_left_text(Some(277_200)), "3 d 5 h");
    }

    #[test]
    fn names_groups_and_filters() {
        let kinds: Vec<&str> = FileKind::ALL.iter().map(|k| k.title()).collect();
        assert_eq!(kinds, ["Compressed", "Documents", "Music", "Pictures", "Video", "Programs", "Other"]);
        let filters: Vec<&str> = Filter::ALL.iter().map(|f| f.title()).collect();
        assert_eq!(filters, ["All", "Downloading", "Paused", "Finished", "Unfinished"]);
    }

    #[test]
    fn filters_pick_their_downloads() {
        assert!(Filter::All.matches(&Status::Paused));
        assert!(Filter::Finished.matches(&Status::Finished));
        assert!(!Filter::Finished.matches(&Status::Downloading));
        assert!(!Filter::Paused.matches(&Status::Downloading));
        assert!(!Filter::Downloading.matches(&Status::Paused));
    }

    #[test]
    fn writes_status() {
        assert_eq!(status_text(&Status::Downloading, Some(0.479)), "Downloading 47%");
        assert_eq!(status_text(&Status::Finishing, Some(1.0)), "Finishing…");
        assert_eq!(offline_text("404 Not Found"), "Offline (404 Not Found)");
        assert_eq!(offline_text(crate::transfer::LOGIN_NEEDED), "Needs a login");
        assert!(Filter::Downloading.matches(&Status::Finishing));
        assert_eq!(status_text(&Status::Paused, None), "Paused");
        assert_eq!(status_text(&Status::Failed("404 Not Found".into()), None), "Failed (404 Not Found)");
        assert!(Filter::Paused.matches(&Status::Waiting));
        assert!(Filter::Unfinished.matches(&Status::Failed("x".into())));
        assert!(!Filter::Unfinished.matches(&Status::Finished));
    }
}
