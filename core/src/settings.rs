//! Settings S1–S9 (SPECIFICATION.md §9): defaults and allowed ranges.

use std::io::Write;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Connections a download may use (S2, and the New Download window's picker, A5).
pub const CONNECTIONS: RangeInclusive<u32> = 1..=32;
/// Connections to any one server (S3).
pub const CONNECTIONS_PER_SERVER: RangeInclusive<u32> = 1..=32;
/// Downloads the queue runs at once (S4).
pub const DOWNLOADS_AT_ONCE: RangeInclusive<u32> = 1..=10;
/// Retries per source (S6).
pub const RETRIES: RangeInclusive<u32> = 0..=20;

/// What happens when a different file already has the new download's name (S7, §5.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhenFileExists {
    /// Skip, Replace or Keep Both, asked each time.
    Ask,
    /// The new download is named "<name> 2.<ext>" (then 3, 4, …).
    KeepBoth,
    /// The new link is not added.
    Skip,
    /// The existing file goes to the Trash and its download leaves the list.
    Replace,
}

/// Kept in `settings.json` in the app's data folder. A missing or unknown value takes its default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// S1; `None` means the user's Downloads folder.
    pub save_to: Option<String>,
    pub connections: u32,
    pub connections_per_server: u32,
    pub downloads_at_once: u32,
    /// S5, in bytes per second; `None` is no limit.
    pub speed_limit: Option<u64>,
    pub retries: u32,
    pub when_file_exists: WhenFileExists,
    pub look_for_checksum_files: bool,
    pub notify_when_finished: bool,
    /// S12: a finished file gets the date the server gives it (`Last-Modified`) instead of the time it finished.
    pub keep_server_date: bool,
    /// The scheduler (§11.1).
    pub schedule: crate::schedule::Schedule,
    /// S13: the quality of streamed video, as the most lines (1080 for 1080p); `None` is Highest.
    pub stream_quality: Option<u32>,
    /// S14: sound languages for streams with several sound tracks, in order; empty is the stream's own.
    pub sound_languages: Vec<String>,
    /// S15: subtitle languages a stream's file keeps; empty for none, `*` for all the stream has.
    pub subtitle_languages: Vec<String>,
    /// S16: links copied in other apps open Add Links (off by default).
    pub watch_clipboard: bool,
    /// S30, desktop only: while anything downloads, the total speed shows on the Dock icon or the status area's or
    /// notification area's icon (Part II §2; on by default).
    pub show_speed: bool,
    /// S17, S18, S21–S23: which of the browsers' downloads are taken over (Part II §13.1).
    pub takeover: Takeover,
    /// S19: the app opens at login (Part II §1.1). The checkbox shows what the system has; this is what was last set.
    pub open_at_login: bool,
    /// S20 and what checking for updates keeps (Part II §18).
    pub updates: Updates,
    /// S25, S26 and the listening port (Part I §19).
    pub torrents: crate::torrent::Settings,
    /// S24: who looks names up (Part I §9.3).
    pub dns: crate::dns::SecureDns,
    /// S27 and S28: unpacking finished archives (Part I §20).
    pub unpack: crate::unpack::Settings,
    /// S31 and S32: the categories, and whether finished files move into their folders (Part I §21).
    pub categories: crate::categories::Categories,
    /// S33 to S35: the aria2 address for apps made for aria2 (Part I §23).
    pub aria2: Aria2,
}

/// S33 to S35 (Part I §23): whether apps made for aria2 can send downloads, at which port, with which token.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aria2 {
    /// S33 (off).
    pub on: bool,
    /// S34 (6800, aria2's own).
    pub port: u16,
    /// S35: made when S33 is first turned on ("" until then: nothing listens without one).
    pub token: String,
}

impl Default for Aria2 {
    fn default() -> Self {
        Aria2 { on: false, port: crate::aria2::DEFAULT_PORT, token: String::new() }
    }
}

/// S17 and S21: whether a list (sites, file types) names what is left out or the only ones taken over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TakeoverMode {
    /// All sites (types) except these.
    #[default]
    AllExcept,
    /// Only these sites (types).
    Only,
}

/// Kept in `settings.json` under `takeover`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Takeover {
    pub mode: TakeoverMode,
    /// S18: sites as kept (`example.com`, no `www.`).
    pub sites: Vec<String>,
    /// S21: which file types S22 lists.
    pub types_mode: TakeoverMode,
    /// S22: file extensions as kept (`pdf`, lower case, no dot).
    pub types: Vec<String>,
    /// S23: each browser the extension has answered from ("Chrome", "Edge", …), by name.
    pub browsers: std::collections::BTreeMap<String, SeenBrowser>,
}

/// One browser of S23: whether its downloads are taken over, and when its extension last answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeenBrowser {
    pub on: bool,
    /// Seconds since 1970.
    pub seen: i64,
}

impl Default for SeenBrowser {
    fn default() -> Self {
        SeenBrowser { on: true, seen: 0 }
    }
}

/// A browser not heard from in this long is dropped from S23's list.
pub const BROWSER_FORGOTTEN_AFTER: i64 = 30 * 24 * 60 * 60;

/// The browser names S23 accepts, as the extension names its browser.
pub const BROWSERS: [&str; 5] = ["Chrome", "Edge", "Brave", "Vivaldi", "Firefox"];

/// Typed file types as S22 keeps them: split at spaces and commas, lower case, without a leading dot, each once.
pub fn file_types(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in text.split([' ', ',', ';', '\t', '\n']) {
        let t = t.trim().trim_start_matches('*').trim_start_matches('.').trim().to_lowercase();
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// Whether a typed file type can be one: letters and digits, with `-`, `_` or `.` between (`tar.gz`), up to 16.
pub fn is_file_type(text: &str) -> bool {
    !text.is_empty()
        && text.chars().count() <= 16
        && text.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !text.starts_with(['-', '_', '.'])
        && !text.ends_with(['-', '_', '.'])
}

impl Takeover {
    /// The extension in `browser` answered at `now`: added (ticked) when new, its time kept; browsers not heard from in
    /// 30 days are dropped. Returns whether its downloads are taken over.
    pub fn seen(&mut self, browser: &str, now: i64) -> bool {
        self.forget_old(now);
        let entry = self.browsers.entry(browser.to_string()).or_default();
        entry.seen = now;
        entry.on
    }

    /// Drops the ticked browsers not heard from in 30 days; an unticked one stays, so its "off" holds.
    pub fn forget_old(&mut self, now: i64) {
        self.browsers.retain(|_, b| !b.on || now - b.seen <= BROWSER_FORGOTTEN_AFTER);
    }

    /// Whether `browser`'s downloads are taken over: an unknown browser's are, until it's unticked.
    pub fn browser_on(&self, browser: &str) -> bool {
        self.browsers.get(browser).is_none_or(|b| b.on)
    }
}

/// Kept in `settings.json` under `updates`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    /// S20: check once a day.
    pub check: bool,
    /// The version Skip This Version passed over (`0.2.40`); asked again only for a newer one.
    pub skipped: Option<String>,
    /// When the last check was answered, in seconds since 1970.
    pub last_checked: Option<i64>,
    /// The ETag of the last answer, so an unchanged one comes back "not modified".
    pub etag: Option<String>,
}

impl Default for Updates {
    fn default() -> Self {
        Updates { check: true, skipped: None, last_checked: None, etag: None }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            save_to: None,
            connections: 32,
            connections_per_server: 32,
            downloads_at_once: 3,
            speed_limit: None,
            retries: 5,
            when_file_exists: WhenFileExists::Ask,
            look_for_checksum_files: true,
            notify_when_finished: true,
            keep_server_date: false,
            schedule: crate::schedule::Schedule::default(),
            stream_quality: None,
            watch_clipboard: false,
            show_speed: true,
            sound_languages: Vec::new(),
            subtitle_languages: Vec::new(),
            takeover: Takeover::default(),
            open_at_login: false,
            updates: Updates::default(),
            torrents: crate::torrent::Settings::default(),
            dns: crate::dns::SecureDns::Off,
            unpack: crate::unpack::Settings::default(),
            categories: crate::categories::Categories::default(),
            aria2: Aria2::default(),
        }
    }
}

impl Settings {
    /// What a stream added now downloads, unless it was chosen for it (S13, S14).
    pub fn stream_choice(&self) -> crate::media::StreamChoice {
        crate::media::StreamChoice {
            quality: self.stream_quality,
            sound: self.sound_languages.clone(),
            sound_only: false,
            mp3: false,
            mkv: false,
            subtitles: self.subtitle_languages.clone(),
            section: None,
        }
    }

    /// Brings every number into its allowed range, so a hand-edited settings file can't break a download.
    pub fn clamped(mut self) -> Self {
        let clamp = |v: u32, r: &RangeInclusive<u32>| v.clamp(*r.start(), *r.end());
        self.connections = clamp(self.connections, &CONNECTIONS);
        self.connections_per_server = clamp(self.connections_per_server, &CONNECTIONS_PER_SERVER);
        self.downloads_at_once = clamp(self.downloads_at_once, &DOWNLOADS_AT_ONCE);
        self.retries = clamp(self.retries, &RETRIES);
        self.schedule = self.schedule.clamped();
        // A quality not offered takes the nearest offered one; 0 is Highest.
        self.stream_quality = self.stream_quality.filter(|q| *q > 0).map(|q| {
            *crate::media::QUALITIES.iter().min_by_key(|o| o.abs_diff(q)).unwrap_or(&1080)
        });
        self.sound_languages.retain(|l| !l.trim().is_empty());
        self.subtitle_languages.retain(|l| !l.trim().is_empty());
        self.takeover.sites.retain(|s| !s.trim().is_empty());
        self.takeover.types = file_types(&self.takeover.types.join(" ")).into_iter().filter(|t| is_file_type(t)).collect();
        self.takeover.browsers.retain(|name, _| BROWSERS.contains(&name.as_str()));
        self.categories = self.categories.tidied();
        if !crate::aria2::PORTS.contains(&self.aria2.port) {
            self.aria2.port = crate::aria2::DEFAULT_PORT;
        }
        if self.speed_limit == Some(0) {
            self.speed_limit = None;
        }
        self
    }

    /// Reads `settings.json` in `dir`; `None` when there is none yet.
    pub fn load(dir: &Path) -> Option<Settings> {
        let bytes = std::fs::read(dir.join("settings.json")).ok()?;
        serde_json::from_slice::<Settings>(&bytes)
            .ok()
            .map(Settings::clamped)
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        write_kept(dir, "settings.json", &serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?, true)
    }

    /// Reads `settings.json` as the app starts (§10): a damaged one is set aside and the copy kept before the last
    /// save is read instead.
    pub(crate) fn load_kept(dir: &Path) -> std::io::Result<(Option<Settings>, Option<SetAside>)> {
        read_kept(dir, "settings.json", |b| serde_json::from_slice::<Settings>(b).ok().map(Settings::clamped))
    }
}

/// A file the app couldn't read at its start (§10), kept under another name and never written over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetAside {
    /// `downloads.json` or `settings.json`.
    pub file: &'static str,
    /// Where it is now: `downloads.json.damaged-20261207-071200` beside it.
    pub moved_to: PathBuf,
    /// The copy kept before the last save was read instead; otherwise the app started without it.
    pub from_backup: bool,
}

/// Writes `name` in `dir` so a crash or a power cut never leaves it half written: a temporary file, synced to the
/// disk, then renamed over it. With `keep`, the file it replaces becomes `name.bak`. Writing what is already
/// there does nothing, so the copy kept is the one before the last change.
pub(crate) fn write_kept(dir: &Path, name: &str, bytes: &[u8], keep: bool) -> std::io::Result<()> {
    let path = dir.join(name);
    if std::fs::read(&path).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    let tmp = dir.join(format!("{name}.tmp"));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    // A damaged file left in place (copied aside, `read_kept`) is replaced without becoming the kept copy: the good
    // copy it was read from stays in `.bak`.
    let left_in_place = || LEFT_IN_PLACE.lock().unwrap_or_else(|e| e.into_inner());
    let damaged = left_in_place().contains(&path);
    if keep && !damaged && path.exists() {
        std::fs::rename(&path, dir.join(format!("{name}.bak")))?;
    }
    std::fs::rename(&tmp, &path)?;
    if damaged {
        left_in_place().retain(|p| *p != path);
    }
    // The renames themselves reach the disk with the folder.
    #[cfg(unix)]
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Damaged files `read_kept` copied aside but couldn't move: the next `write_kept` of each replaces it without keeping it.
static LEFT_IN_PLACE: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Reads `name` in `dir` with `parse`. One that can't be read is moved aside as `name.damaged-TIME` (never written
/// over) and `name.bak` is read instead; a missing one (a crash between `write_kept`'s renames) is `name.bak` too,
/// and needs no word. An error other than a missing file is returned: the file may be fine, so nothing is moved.
pub(crate) fn read_kept<T>(
    dir: &Path,
    name: &'static str,
    parse: impl Fn(&[u8]) -> Option<T>,
) -> std::io::Result<(Option<T>, Option<SetAside>)> {
    let path = dir.join(name);
    let backup = || std::fs::read(dir.join(format!("{name}.bak"))).ok().and_then(|b| parse(&b));
    match std::fs::read(&path) {
        Ok(bytes) => {
            if let Some(v) = parse(&bytes) {
                return Ok((Some(v), None));
            }
            let moved_to = dir.join(format!("{name}.damaged-{}", chrono::Local::now().format("%Y%m%d-%H%M%S")));
            // Set aside, never overwritten: moved, or copied where it can't be moved (held open on Windows). A folder
            // that takes neither (read-only) can't be written over either: the file stays where it is, and the app
            // still starts.
            let moved_to = match std::fs::rename(&path, &moved_to) {
                Ok(()) => moved_to,
                Err(_) => match std::fs::copy(&path, &moved_to) {
                    Ok(_) => {
                        LEFT_IN_PLACE.lock().unwrap_or_else(|e| e.into_inner()).push(path.clone());
                        moved_to
                    }
                    Err(_) => path.clone(),
                },
            };
            let kept = backup();
            let from_backup = kept.is_some();
            Ok((kept, Some(SetAside { file: name, moved_to, from_backup })))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((backup(), None)),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_follow_the_spec() {
        let s = Settings::default();
        assert_eq!((s.connections, s.connections_per_server, s.downloads_at_once, s.retries), (32, 32, 3, 5));
        assert_eq!(s.when_file_exists, WhenFileExists::Ask);
        assert!(s.look_for_checksum_files && s.notify_when_finished);
        // S24: Secure DNS is Off, kept as "dns": "off".
        assert_eq!(s.dns, crate::dns::SecureDns::Off);
        assert_eq!(serde_json::to_value(&s).unwrap()["dns"], "off");
        assert_eq!(s.clone().clamped(), s);
    }

    #[test]
    fn blank_takeover_sites_are_dropped_and_the_others_kept() {
        let mut s = Settings::default();
        s.takeover.sites = vec!["example.com".into(), "  ".into(), String::new(), "video.example.org".into()];
        assert_eq!(s.clamped().takeover.sites, ["example.com", "video.example.org"]);
    }

    #[test]
    fn file_types_are_split_lowered_and_kept_once_without_the_dot() {
        assert_eq!(file_types("zip rar,7Z  .PDF *.tar.gz zip"), ["zip", "rar", "7z", "pdf", "tar.gz"]);
        assert!(file_types(" , ").is_empty());
        assert!(is_file_type("tar.gz") && is_file_type("7z") && !is_file_type("a/b") && !is_file_type(".") && !is_file_type(""));
        let mut s = Settings::default();
        s.takeover.types = vec!["PDF".into(), "zip rar".into(), "bad/one".into(), "pdf".into()];
        assert_eq!(s.clamped().takeover.types, ["pdf", "zip", "rar"]);
    }

    #[test]
    fn a_browser_is_ticked_when_first_seen_and_dropped_after_30_days_unseen() {
        let mut t = Takeover::default();
        assert!(t.browser_on("Firefox"), "unknown: taken over");
        assert!(t.seen("Firefox", 1000));
        t.browsers.get_mut("Firefox").unwrap().on = false;
        assert!(!t.seen("Firefox", 2000) && !t.browser_on("Firefox"), "unticked stays unticked");
        assert!(t.seen("Vivaldi", 2000));
        assert!(t.seen("Edge", 2000 + BROWSER_FORGOTTEN_AFTER));
        assert_eq!(t.browsers.keys().collect::<Vec<_>>(), ["Edge", "Firefox", "Vivaldi"], "30 days to the second: kept");
        t.forget_old(2001 + BROWSER_FORGOTTEN_AFTER);
        assert_eq!(t.browsers.keys().collect::<Vec<_>>(), ["Edge", "Firefox"], "an unticked browser stays, so its off holds");
        let mut s = Settings::default();
        s.takeover.browsers.insert("Netscape".into(), SeenBrowser::default());
        s.takeover.browsers.insert("Brave".into(), SeenBrowser::default());
        assert_eq!(s.clamped().takeover.browsers.keys().collect::<Vec<_>>(), ["Brave"]);
    }

    #[test]
    fn the_new_settings_take_their_defaults_and_ranges() {
        // §11.2 Q5–Q7, Part II §13.1 S17–S18, §1.1 S19, §18 S20.
        let s = Settings::default();
        let r = &s.schedule.retry;
        assert_eq!((r.on, r.times, r.wait_minutes), (false, 3, 5));
        assert_eq!((s.takeover.mode, s.takeover.sites.len()), (TakeoverMode::AllExcept, 0));
        assert!(!s.open_at_login);
        assert!(s.updates.check && s.updates.skipped.is_none() && s.updates.last_checked.is_none() && s.updates.etag.is_none());
        let mut odd = Settings::default();
        odd.schedule.retry.times = 0;
        odd.schedule.retry.wait_minutes = 7;
        let odd = odd.clamped();
        assert_eq!((odd.schedule.retry.times, odd.schedule.retry.wait_minutes), (1, 5), "1–10 times; 7 min isn't offered");
        let mut odd = Settings::default();
        odd.schedule.retry.times = 50;
        odd.schedule.retry.wait_minutes = 40;
        let odd = odd.clamped();
        assert_eq!((odd.schedule.retry.times, odd.schedule.retry.wait_minutes), (10, 30), "the nearest offered");
        // Kept under the names the spec gives, and read back from a file written before they existed.
        let json: serde_json::Value = serde_json::to_value(&s).unwrap();
        assert_eq!(json["schedule"]["retry"]["times"], 3);
        assert_eq!(json["takeover"]["mode"], "all_except");
        assert_eq!(json["updates"]["check"], true);
        let old: Settings = serde_json::from_str(r#"{"schedule": {"start": 60}}"#).unwrap();
        assert_eq!((old.schedule.retry, old.takeover, old.updates), (s.schedule.retry.clone(), s.takeover.clone(), s.updates.clone()));
    }

    #[test]
    fn a_stream_quality_not_offered_takes_the_nearest() {
        let s = |q| Settings { stream_quality: q, ..Settings::default() }.clamped().stream_quality;
        assert_eq!(Settings::default().stream_quality, None, "Highest");
        assert_eq!(s(Some(1000)), Some(1080));
        assert_eq!(s(Some(100)), Some(360));
        assert_eq!(s(Some(0)), None);
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let s = Settings { connections: 0, connections_per_server: 99, downloads_at_once: 50, retries: 100, speed_limit: Some(0), ..Settings::default() }
            .clamped();
        assert_eq!((s.connections, s.connections_per_server, s.downloads_at_once, s.retries), (1, 32, 10, 20));
        assert_eq!(s.speed_limit, None);
    }

    #[test]
    fn saved_settings_come_back_and_missing_ones_take_defaults() {
        let dir = crate::scratch::Scratch::dir("hd-settings");
        assert_eq!(Settings::load(&dir), None);
        let s = Settings {
            retries: 7,
            speed_limit: Some(500_000),
            when_file_exists: WhenFileExists::KeepBoth,
            ..Settings::default()
        };
        s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), Some(s));
        std::fs::write(
            dir.join("settings.json"),
            r#"{"retries": 99, "when_file_exists": "skip"}"#,
        )
        .unwrap();
        let s = Settings::load(&dir).unwrap();
        assert_eq!(
            (s.retries, s.when_file_exists, s.connections),
            (20, WhenFileExists::Skip, 32)
        );
    }
}
