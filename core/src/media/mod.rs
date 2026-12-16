//! Streamed video and sound (SPECIFICATION.md §15): HLS playlists, and joining a stream's pieces into one MP4 file
//! without re-encoding anything. MPEG-TS pieces are read sample by sample and written into MP4 as they are; MP4
//! fragments are read the same way, so a separate sound track can join the video. Nothing is transcoded: every
//! sample keeps its bytes, so the file has the quality the site sent.

pub mod adts;
pub mod bits;
pub mod dash;
pub mod hls;
pub mod download;
pub mod feed;
pub mod join;
pub mod mkv;
pub mod mp4;
pub mod mp3;
pub mod played;
pub mod scan;
pub mod scan_text;
pub mod subtitles;
pub mod ts;
pub mod vimeo;
pub mod youtube;

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Which quality and sound track of a stream to download (S13, S14, or the extension's pickers). Fixed when the
/// download is added, so a paused stream goes on with the same playlists.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StreamChoice {
    /// The most lines the picture may have (its shorter side: 1080 for 1080p); `None` is the best there is.
    pub quality: Option<u32>,
    /// Sound languages in order of preference (`en`, `de`…); empty, or none of them there, is the stream's own.
    pub sound: Vec<String>,
    /// Only the sound track is downloaded and saved as it is (`.aac`, or `.mp3`): the picture is left out.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sound_only: bool,
    /// The sound is saved as MP3 (with `sound_only`): kept as it came when it is MP3, otherwise converted at the
    /// source's quality (§15.9, `mp3.rs`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mp3: bool,
    /// The picture and sound are saved as Matroska (`.mkv`) instead of MP4: the same samples, never re-encoded.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mkv: bool,
    /// Subtitle languages to keep in the file (S15): empty for none, `*` for every one the stream has.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subtitles: Vec<String>,
    /// Only this part of the stream: from and to, in seconds from its start. The pieces that cover it are
    /// downloaded and joined, so the file starts and ends on the stream's piece boundaries (a few seconds wider).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<(u32, u32)>,
}

/// A time written as hours, minutes and seconds ("1:02:03", "02:03", "75"), in seconds.
pub fn parse_time(text: &str) -> Option<u32> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.is_empty() || parts.len() > 3 || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) || p.len() > 6) {
        return None;
    }
    let n: Vec<u32> = parts.iter().map(|p| p.parse().unwrap_or(0)).collect();
    // Minutes and seconds after the first part stay under 60.
    if n.iter().skip(1).any(|v| *v >= 60) {
        return None;
    }
    Some(n.iter().fold(0, |t, v| t * 60 + v))
}

/// A time for a file's name: "1h02m03s", "12m00s".
pub fn clock(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { format!("{h}h{m:02}m{s:02}s") } else { format!("{m}m{s:02}s") }
}

/// A section's file name: "Rain.mp4" becomes "Rain (1h02m00s–1h10m00s).mp4".
pub fn section_name(name: &str, (from, to): (u32, u32)) -> String {
    let (stem, ext) = name.rsplit_once('.').map(|(s, e)| (s, format!(".{e}"))).unwrap_or((name, String::new()));
    format!("{stem} ({}–{}){ext}", clock(from), clock(to))
}

/// The pieces of a stream's track that cover `from`..`to` seconds, counted from its first piece.
pub fn pieces_in_section<T>(pieces: Vec<T>, duration: impl Fn(&T) -> f64, (from, to): (u32, u32)) -> Vec<T> {
    let (from, to) = (from as f64, to as f64);
    let mut at = 0.0;
    pieces
        .into_iter()
        .filter(|p| {
            let (start, end) = (at, at + duration(p));
            at = end;
            start < to && end > from
        })
        .collect()
}

/// A stream's file name when only its sound is saved: `.mp4`, `.ts` or `.m4a` becomes `.aac` (an `.mp3` name stays).
pub fn sound_only_name(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if ["mp4", "ts", "m4a"].iter().any(|e| ext.eq_ignore_ascii_case(e)) => format!("{stem}.aac"),
        Some(_) => name.to_string(),
        None => format!("{name}.aac"),
    }
}

/// A file name when its sound is saved as MP3 (§15.9): `.mp4`, `.m4a` or `.ts` becomes `.mp3`.
pub fn mp3_name(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if ["mp4", "m4a", "ts", "aac", "mp3"].iter().any(|e| ext.eq_ignore_ascii_case(e)) => format!("{stem}.mp3"),
        _ => format!("{name}.mp3"),
    }
}

/// A stream's file name when it's saved as Matroska: `.mp4` (or `.ts`) becomes `.mkv`.
pub fn mkv_name(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if ext.eq_ignore_ascii_case("mp4") || ext.eq_ignore_ascii_case("ts") => format!("{stem}.mkv"),
        Some((_, ext)) if ext.eq_ignore_ascii_case("mkv") => name.to_string(),
        _ => format!("{name}.mkv"),
    }
}

/// The qualities offered in Settings and the extension, besides Highest.
pub const QUALITIES: [u32; 6] = [2160, 1440, 1080, 720, 480, 360];

/// Sound languages offered in Settings, each named in its own language.
pub const LANGUAGES: [(&str, &str); 24] = [
    ("en", "English"), ("de", "Deutsch"), ("es", "Español"), ("fr", "Français"), ("it", "Italiano"),
    ("pt", "Português"), ("nl", "Nederlands"), ("sv", "Svenska"), ("da", "Dansk"), ("no", "Norsk"), ("fi", "Suomi"),
    ("pl", "Polski"), ("cs", "Čeština"), ("el", "Ελληνικά"), ("tr", "Türkçe"), ("ru", "Русский"), ("uk", "Українська"),
    ("ar", "العربية"), ("he", "עברית"), ("hi", "हिन्दी"), ("ja", "日本語"), ("ko", "한국어"), ("zh", "中文"),
    ("id", "Bahasa Indonesia"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Video,
    Audio,
    /// Subtitles (`tx3g`).
    Text,
}

/// One frame of video or block of sound, its bytes kept in the spool file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    /// Decode time, in the track's timescale.
    pub dts: i64,
    /// Presentation time minus decode time (B-frames).
    pub cts: i32,
    /// 0 until the next sample's time is known.
    pub duration: u32,
    /// A frame the picture can start from (a key frame); every sound sample is one.
    pub sync: bool,
    /// Where its bytes are in the spool, and how many.
    pub offset: u64,
    pub size: u32,
}

/// A track ready for MP4: its sample description and its samples in decode order.
#[derive(Clone, Debug)]
pub struct Track {
    pub kind: Kind,
    pub timescale: u32,
    /// The sample entry box (`avc1`, `hvc1`, `mp4a`…) as it goes into `stsd`, with its configuration.
    pub entry: Vec<u8>,
    /// Pixels (video) for the track header.
    pub width: u32,
    pub height: u32,
    /// ISO 639-2 code ("und" when unknown).
    pub language: String,
    pub samples: Vec<Sample>,
    /// The source's own edit list, for MP4 fragments: (seconds of nothing before it, the media time it starts at).
    /// `None`: it starts at its first sample's presentation time.
    pub edit: Option<(f64, i64)>,
    /// A whole MP4 file's edit list: how much of the media it shows from where it starts, in the track's timescale
    /// (a sound encoder's padding after the end is left out). `None`: to the last sample's end.
    pub shown: Option<u64>,
}

/// Where samples' bytes wait while a stream is read, so a long video never has to fit in memory.
pub struct Spool {
    file: std::fs::File,
    len: u64,
}

impl Spool {
    pub fn create(path: &Path) -> std::io::Result<Spool> {
        let file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(path)?;
        Ok(Spool { file, len: 0 })
    }

    /// A file whose samples are read where they lie (a whole MP4, `mp4::read_whole`); nothing is added to it.
    pub fn open(path: &Path) -> std::io::Result<Spool> {
        let file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        Ok(Spool { file, len })
    }

    /// Keeps `bytes`; returns their offset.
    pub fn put(&mut self, bytes: &[u8]) -> std::io::Result<u64> {
        let at = self.len;
        self.file.seek(SeekFrom::Start(at))?;
        self.file.write_all(bytes)?;
        self.len += bytes.len() as u64;
        Ok(at)
    }

    pub fn read(&mut self, offset: u64, size: u32, into: &mut Vec<u8>) -> std::io::Result<()> {
        into.resize(size as usize, 0);
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(into)
    }
}

/// Why a stream couldn't be joined into MP4: the pieces are then kept as one `.ts` file instead.
#[derive(Debug)]
pub enum JoinError {
    Io(std::io::Error),
    /// A codec MP4 isn't given here (AC-3, for one): the stream is saved as it came.
    Unsupported(String),
    /// The pieces aren't what they should be.
    Damaged(String),
    /// Sound only was asked for, and the stream has none.
    NoSound,
}

impl From<std::io::Error> for JoinError {
    fn from(e: std::io::Error) -> Self {
        JoinError::Io(e)
    }
}

impl std::fmt::Display for JoinError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JoinError::Io(e) => write!(f, "{e}"),
            JoinError::Unsupported(what) | JoinError::Damaged(what) => write!(f, "{what}"),
            JoinError::NoSound => write!(f, "{}", crate::language::text("media.noSoundToSave")),
        }
    }
}

#[cfg(test)]
mod section_tests {
    use super::*;

    #[test]
    fn times_names_and_pieces_of_a_section() {
        assert_eq!(parse_time("1:02:03"), Some(3723));
        assert_eq!(parse_time("02:03"), Some(123));
        assert_eq!(parse_time("75"), Some(75));
        assert_eq!(parse_time("00:00:00"), Some(0));
        for bad in ["", "1:60:00", "1:2:3:4", "a:00", "1::2", "-5"] {
            assert_eq!(parse_time(bad), None, "{bad}");
        }
        assert_eq!(clock(3723), "1h02m03s");
        assert_eq!(clock(125), "2m05s");
        assert_eq!(section_name("Rain.mp4", (3720, 4200)), "Rain (1h02m00s–1h10m00s).mp4");
        assert_eq!(mkv_name("Rain.mp4"), "Rain.mkv");
        assert_eq!(mkv_name("Rain.TS"), "Rain.mkv");
        assert_eq!(mkv_name("Rain.mkv"), "Rain.mkv");
        assert_eq!(mkv_name("Rain"), "Rain.mkv");
        assert_eq!(mkv_name("Rain 2.0"), "Rain 2.0.mkv");
        // Pieces of 6 s: 0:10–0:20 needs the second (6–12), third (12–18) and fourth (18–24).
        let kept = pieces_in_section((0..10).collect::<Vec<u32>>(), |_| 6.0, (10, 20));
        assert_eq!(kept, [1, 2, 3]);
        assert_eq!(pieces_in_section((0..3).collect::<Vec<u32>>(), |_| 6.0, (0, u32::MAX)), [0, 1, 2], "to the end");
    }
}

