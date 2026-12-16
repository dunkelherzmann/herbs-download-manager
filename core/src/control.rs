//! The command line's and the MCP server's way into the running app (SPECIFICATION.md §12). The app listens on
//! 127.0.0.1 at a port of its choosing and writes the port and a secret token to `control.json` in its data folder,
//! which only the user can read; `hdm` reads them to connect. One JSON request per line, one JSON answer per line.
//! Nothing listens beyond this computer, and a request without the token is refused.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::addflow::{AddSession, Choice, PendingLink, Step};
use crate::format::Filter;
use crate::manager::{Manager, Row, Status};

/// The file the app writes and `hdm` reads.
pub const FILE: &str = "control.json";
/// What `hdm` says when the app isn't open.
pub const NOT_RUNNING: &str = "Herb's Download Manager isn't running. Open it, then try again.";
/// The longest request line read (a batch of links is far shorter).
/// The longest request: a scan from the browser carries the page's text, every frame of it.
const MAX_LINE: u64 = 32 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Door {
    port: u16,
    token: String,
}

/// A request: the command and what it needs.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Request {
    pub token: String,
    /// list, add, pause, resume, remove, note or export.
    pub command: String,
    pub ids: Vec<u64>,
    pub urls: Vec<String>,
    /// add: the folder to save to (S1 when absent).
    pub folder: Option<String>,
    /// add: wait in the queue instead of starting now.
    pub queue: bool,
    /// show, from a second launch: the files it was handed (Open With, a drop on its icon), for their links (§5.4).
    pub files: Vec<String>,
    /// show, from a second launch: the token the desktop started it with (`XDG_ACTIVATION_TOKEN`), which lets the
    /// running copy raise its window where the compositor raises one only with a token (GNOME on Wayland).
    pub activation: Option<String>,
    /// note: the text ("" removes it).
    pub text: String,
    /// list: all, downloading, paused, finished or unfinished.
    pub filter: Option<String>,
    /// list: only downloads whose name, link or note contains this.
    pub search: String,
    /// remove: move the files to the Trash too.
    pub delete_files: bool,
    /// add, from the browser extension (§13): the page the link was on, sent with each request to its site.
    pub referer: Option<String>,
    /// add, from the browser extension: the Origin the player sent for the link ("" when it sent none); without it
    /// one is derived from `referer`.
    pub origin: Option<String>,
    /// add, from the browser extension: the rest of the headers the player sent for the link ([name, value]), sent
    /// with every request of the download (Accept, Sec-Fetch-*, …).
    pub headers: Vec<(String, String)>,
    /// add, from the browser extension: the browser's cookies for the link (a Cookie header). Kept for this session
    /// only, as an unremembered sign-in for the link's site (§9.1); never written to disk.
    pub cookies: Option<String>,
    /// add, from the browser extension's right-click menu (§13): open the app, in the background and minimized, when
    /// it isn't running, then add.
    pub open: bool,
    /// add: check each link first, and add nothing if one doesn't work, so the browser can keep the download.
    pub check: bool,
    /// add, from the browser extension: the browser's own download, taken over. A link that answers the check with a
    /// web page is refused (a form's result asked again as a plain GET gives the form or its login page), so the
    /// browser keeps its file.
    pub takeover: bool,
    /// add, from the browser extension: the link is a streamed video's playlist (§15), whatever its address says.
    pub stream: bool,
    /// add, one link: the file's name (the extension names a stream after its page).
    pub name: Option<String>,
    /// add, a stream: its quality, `highest` or the most lines (`1080`); absent takes Settings' (S13).
    pub quality: Option<String>,
    /// add, a stream: its sound language (`de`); absent takes Settings' (S14), empty is the stream's own sound.
    pub sound: Option<String>,
    /// add, a stream: its subtitle language (`de`), `all`, or `none`; absent takes Settings' (S15).
    pub subtitles: Option<String>,
    /// add: a sub-folder of the folder (`Music/Live`), made if need be; its parts are made safe and can't leave it.
    pub subfolder: Option<String>,
    /// add, a stream or a whole MP4 file: only its sound (`.aac`, or `.mp3`), never re-encoded.
    pub sound_only: bool,
    /// add, a stream or a whole MP4 file: only its sound, as MP3: kept as it came when it is MP3, else converted at
    /// the source's quality (§15).
    pub mp3: bool,
    /// add, a stream or a whole MP4 file: the picture and sound as Matroska (`.mkv`) instead of MP4, never re-encoded.
    pub mkv: bool,
    /// add, from the browser extension: a DASH manifest a page carries in its data (Facebook's reels) instead of a
    /// link, or an HLS master playlist the browser read that refuses anyone else (`urls` then holds its address, for
    /// the addresses in it). Saved in the app's data folder and downloaded from there; `urls` may be empty for DASH.
    pub manifest: Option<String>,
    /// add and scan, from the browser extension: the browser's User-Agent, sent with the download's requests.
    pub user_agent: Option<String>,
    /// add, a stream: download only the section from this time ("0:12:00", hours, minutes and seconds).
    pub from: Option<String>,
    /// add, a stream: … to this time; absent with `from`, to its end.
    pub to: Option<String>,
    /// scan, from the browser extension: the page as the browser shows it, every frame with its own cookies.
    pub pages: Vec<ScanPage>,
    /// scan, from the browser extension: the addresses the page already fetched.
    pub resources: Vec<String>,
    /// add and feed, from the browser extension: a stream it fetches itself in the page and hands over piece by
    /// piece (YouTube's, §15), by the id it chose.
    pub feed: Option<String>,
    /// add, a fed stream: the bytes it will bring, for the progress.
    pub size: Option<u64>,
    /// feed: the piece's track (0 the picture, 1 the sound), whether it's the track's start section, and its bytes
    /// (base64); or `end`, with `failed` when the browser couldn't finish it.
    pub track: usize,
    pub init: bool,
    pub data: Option<String>,
    pub end: bool,
    pub failed: Option<String>,
    /// add (a browser's own download) and browser, from the browser extension: the browser it runs in ("Chrome",
    /// "Edge", "Brave", "Vivaldi" or "Firefox"), for Settings ▸ Browser's From browsers (S23).
    pub browser: Option<String>,
    /// add, a browser's own download: the MIME type the browser gave it, for its file type when its name has none (S21).
    pub mime: Option<String>,
    /// browser: turn the browser's Take over downloads on or off (absent: only ask).
    pub on: Option<bool>,
    /// control, from the extension's Downloads (§13.2): pause, resume, open, reveal, show, start-queue, stop-queue
    /// or stop-all.
    pub action: String,
}

/// One frame of a page the browser extension hands over for a scan.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ScanPage {
    pub url: String,
    pub html: String,
    /// The browser's cookies for the frame's address (a Cookie header), for this session only.
    pub cookies: Option<String>,
}

/// One download as `list` reports it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Download {
    pub id: u64,
    pub name: String,
    /// waiting, connecting, downloading, finishing, paused, finished or failed.
    pub state: String,
    /// As the list's Status column shows it ("Downloading 47%", "Failed (…)").
    pub status: String,
    pub downloaded: u64,
    pub size: Option<u64>,
    /// Bytes per second.
    pub speed: u64,
    pub url: String,
    pub folder: String,
    pub path: Option<String>,
    pub note: String,
    /// Seconds since 1970.
    pub added: u64,
    pub finished: Option<u64>,
}

impl From<&Row> for Download {
    fn from(r: &Row) -> Self {
        let state = match &r.status {
            Status::Waiting => "waiting",
            Status::Connecting => "connecting",
            Status::Downloading => "downloading",
            Status::Finishing => "finishing",
            Status::Paused => "paused",
            Status::Finished => "finished",
            Status::Failed(_) => "failed",
        };
        Download {
            id: r.id,
            name: r.name.clone(),
            state: state.into(),
            status: r.status_text.clone(),
            downloaded: r.downloaded,
            size: r.size,
            speed: r.speed,
            url: r.url.clone(),
            folder: r.folder.display().to_string(),
            path: r.path.as_ref().map(|p| p.display().to_string()),
            note: r.note.clone(),
            added: r.added,
            finished: r.finished,
        }
    }
}

/// The answer: `ok` with a message or downloads, or the error.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Answer {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<Vec<Download>>,
    /// scan: the page's files and media.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<Vec<FoundFile>>,
    /// preview (browser extension): a stream's first picture as a tiny MP4, in base64, and its length in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<PreviewAnswer>,
    /// The app isn't running (the browser extension then offers to open it).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_running: bool,
    /// words (browser extension): its own texts (`extension.*`) in the app's language, English where it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<std::collections::BTreeMap<String, String>>,
    /// browser: whether the app takes over that browser's downloads (S23).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    /// list with the filter `recent` (the extension's Downloads): whether the queue is started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue: Option<bool>,
}

/// A stream's preview for the extension's list (§15).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PreviewAnswer {
    /// The MP4, base64.
    pub mp4: String,
    pub seconds: Option<f64>,
}

/// One file `scan` found on a page (§15).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FoundFile {
    pub url: String,
    pub name: String,
    pub size: Option<u64>,
    /// "Video stream", "Video", "Audio", "Picture", "Archive", "Document", "Program" or "File".
    pub kind: String,
    /// A stream: add it with `stream` and `name`, so it's joined into one MP4 under this name.
    pub stream: bool,
}

impl Answer {
    /// What `send` failing becomes: the app isn't running, or another problem.
    pub fn failed(e: String) -> Answer {
        Answer { not_running: e == NOT_RUNNING, error: Some(e), ..Default::default() }
    }

    fn error(e: impl Into<String>) -> Answer {
        Answer { error: Some(e.into()), ..Default::default() }
    }
    fn message(m: impl Into<String>) -> Answer {
        Answer { ok: true, message: Some(m.into()), ..Default::default() }
    }
}

/// The data folder the app uses: `$HD_DATA_DIR` (tests), or the platform's own. On Linux the Flatpak keeps it under
/// `~/.var/app`, so a command run outside the sandbox finds it there.
pub fn default_data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("HD_DATA_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Herb's Download Manager")
    } else if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Herb's Download Manager")
    } else {
        let mut candidates = Vec::new();
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty()) {
            candidates.push(PathBuf::from(xdg).join("herbs-download-manager"));
        }
        candidates.push(home.join(".var/app/org.herbsdownloadmanager.app/data/herbs-download-manager"));
        candidates.push(home.join(".local/share/herbs-download-manager"));
        candidates.iter().find(|d| d.join(FILE).exists()).or_else(|| candidates.iter().find(|d| d.exists()))
            .unwrap_or(&candidates[0]).clone()
    }
}

static SHOW: std::sync::OnceLock<fn(Vec<String>, Option<String>)> = std::sync::OnceLock::new();
static WINDOW_ASK: std::sync::OnceLock<fn(WindowAsk)> = std::sync::OnceLock::new();

/// What the extension's Downloads (§13.2) asks of the app's window: open a file, show it in its folder, or show a
/// download in the list (bringing the window forward).
#[derive(Clone, Debug, PartialEq)]
pub enum WindowAsk {
    Open(PathBuf),
    Reveal(PathBuf),
    Show(u64),
}

/// What a `control` request's open, reveal and show do in this copy. Set once, by an app with a window.
pub fn on_window_ask(ask: fn(WindowAsk)) {
    let _ = WINDOW_ASK.set(ask);
}

/// What a `show` request (a second launch) does in this copy: bring its window back, with the files that launch was
/// handed (none for a plain launch) and its activation token, if it had one. Set once, by an app with one.
pub fn on_show(show: fn(Vec<String>, Option<String>)) {
    let _ = SHOW.set(show);
}

/// Starts listening for `hdm` and writes `control.json` to the list's data folder. `downloads` is the Downloads
/// folder, used when Settings ▸ Save to (S1) is unset or gone.
pub fn serve(manager: &Manager, downloads: PathBuf) -> std::io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    let mut secret = [0u8; 32];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut secret)
        .map_err(|_| std::io::Error::other("no random numbers"))?;
    let token: String = secret.iter().map(|b| format!("{b:02x}")).collect();
    write_private(&manager.data_dir().join(FILE), &serde_json::to_vec(&Door { port, token: token.clone() })?)?;
    let manager = manager.detached();
    std::thread::Builder::new().name("hdm control".into()).spawn(move || {
        for stream in listener.incoming().flatten() {
            let (manager, token, downloads) = (manager.clone(), token.clone(), downloads.clone());
            let _ = std::thread::Builder::new().name("hdm request".into()).spawn(move || {
                let _ = answer_requests(stream, &manager, &token, &downloads);
            });
        }
    })?;
    Ok(())
}

/// Written so only the user can read it (the token lets anyone who has it control the app).
/// Keeps a manifest the browser read as `manifests/<sha256>.mpd` (or `.m3u8`) in the data folder; returns its
/// `file:` link. A DASH manifest from a page's data (Facebook's reels), or an HLS master playlist only the browser may
/// read (Dailymotion's answers anyone but its player 403, while its quality playlists and pieces don't): the
/// playlist's addresses are made whole against `base`, the address it came from, as the kept copy has none of its own.
fn save_manifest(manager: &Manager, text: &str, base: Option<&str>) -> Result<String, String> {
    if text.len() > 4 * 1024 * 1024 {
        return Err(crate::language::text("browser.manifestTooBig"));
    }
    let (text, kind) = if text.contains("<MPD") {
        (text.to_string(), "mpd")
    } else if text.trim_start().starts_with("#EXTM3U") {
        let base = base.and_then(|b| reqwest::Url::parse(b).ok()).ok_or_else(|| crate::language::text("browser.playlistNeedsAddress"))?;
        let whole = absolute_playlist(text, &base);
        // Made whole, a playlist of short lines grows (each a full address): the copy has a limit of its own.
        if whole.len() > 16 * 1024 * 1024 {
            return Err(crate::language::text("browser.manifestTooBig"));
        }
        (whole, "m3u8")
    } else {
        return Err(crate::language::text("browser.notManifest"));
    };
    let digest = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
    let name: String = digest.as_ref()[..12].iter().map(|b| format!("{b:02x}")).collect();
    let dir = manager.data_dir().join("manifests");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{name}.{kind}"));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    reqwest::Url::from_file_path(&path).map(|u| u.to_string()).map_err(|_| crate::language::text("browser.manifestNotKept"))
}

/// An HLS playlist with each address in it (a line of its own, or a tag's `URI="…"`) made whole against `base`.
fn absolute_playlist(text: &str, base: &reqwest::Url) -> String {
    let whole = |u: &str| base.join(u).map(|u| u.to_string()).unwrap_or_else(|_| u.to_string());
    let mut out = String::with_capacity(text.len() + 1024);
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if !t.starts_with('#') {
            out.push_str(&whole(t));
        } else if let Some(at) = t.find("URI=\"") {
            let start = at + 5;
            match t[start..].find('"') {
                Some(len) => {
                    out.push_str(&t[..start]);
                    out.push_str(&whole(&t[start..start + len]));
                    out.push_str(&t[start + len..]);
                }
                None => out.push_str(t),
            }
        } else {
            out.push_str(t);
        }
        out.push('\n');
    }
    out
}

/// A name from a page's title made fit for a file: no folder separators or characters Windows refuses, at most 120
/// characters.
/// A sub-folder's parts, each made safe for a folder name; `.`, `..` and empty parts are left out, so it stays inside.
fn subfolder_parts(text: &str) -> Vec<String> {
    text.split(['/', '\\']).map(safe_name).filter(|p| !p.is_empty() && p != "." && p != "..").collect()
}

pub(crate) fn safe_name(name: &str) -> String {
    let clean: String = name.chars().map(|c| if "/\\:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let words: Vec<&str> = clean.split_whitespace().collect();
    let mut out = words.join(" ");
    if out.chars().count() > 120 {
        let (stem, ext) = out.rsplit_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((out.clone(), String::new()));
        out = stem.chars().take(120 - ext.chars().count()).collect::<String>().trim_end().to_string() + &ext;
    }
    out.trim_matches('.').trim().to_string()
}

/// The browser's cookies and page for the links' sites, as sign-ins for this session (they win over saved ones, whose
/// user name and password they keep).
fn browser_sign_ins(manager: &Manager, r: &Request) {
    remember_browser_sign_ins(manager, r)
}

/// A page's cookies and address for a link's site, as `add` takes them from the browser extension: Android's in-app
/// browser hands them over so for a download a page starts (New Download checks the link with them).
pub fn remember_page_sign_in(manager: &Manager, url: &str, cookies: &str, referer: &str) {
    let r = Request { urls: vec![url.to_string()], cookies: Some(cookies.to_string()), referer: Some(referer.to_string()), ..Default::default() };
    remember_browser_sign_ins(manager, &r)
}

/// What the browser extension asks of the app, answered in the app itself: Android's in-app browser runs the
/// extension and has no `hdm` between them, so the list's previews are made here too. Opening the app is a no-op.
pub fn handle_browser(manager: &Manager, downloads: &Path, r: &Request) -> Answer {
    match r.command.as_str() {
        "preview" => crate::cli::preview_with(r, manager.vault()),
        "open" => Answer { ok: true, ..Default::default() },
        "words" => extension_words(),
        "add" | "scan" | "feed" => handle(manager, downloads, r),
        other => Answer::error(crate::language::text_with("browser.cantAsk", &[("command", other)])),
    }
}

/// The browser extension's own texts in the language in use, so the helper's button and its long-press pop-up speak it
/// (they were English on a phone set to Spanish, 2026-12-04).
pub fn extension_words() -> Answer {
    let words = crate::language::table().into_iter().filter(|(key, _)| key.starts_with("extension.")).collect();
    Answer { ok: true, words: Some(words), ..Default::default() }
}

fn remember_browser_sign_ins(manager: &Manager, r: &Request) {
    let (cookies, referer) = (r.cookies.clone().unwrap_or_default(), r.referer.clone().unwrap_or_default());
    // An empty Referer from the browser is an answer too (the player sent none): it replaces an earlier one.
    if cookies.is_empty() && r.referer.is_none() {
        return;
    }
    let vault = manager.vault();
    let mut hosts: Vec<String> = r.urls.iter().filter_map(|u| reqwest::Url::parse(u).ok()?.host_str().map(str::to_string)).collect();
    hosts.dedup();
    for host in hosts {
        let mut sign_in = match vault.for_host(&host) {
            crate::vault::Lookup::Found(s) => s,
            _ => crate::vault::SignIn::default(),
        };
        sign_in.site = host;
        sign_in.cookies = cookies.clone();
        sign_in.referer = referer.clone();
        vault.remember_for_session(sign_in);
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    let _ = std::fs::remove_file(&tmp);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(&tmp)?.write_all(bytes)?;
    std::fs::rename(&tmp, path)
}

fn answer_requests(stream: TcpStream, manager: &Manager, token: &str, downloads: &Path) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    loop {
        let mut line = String::new();
        if (&mut reader).take(MAX_LINE).read_line(&mut line)? == 0 {
            return Ok(());
        }
        let answer = match serde_json::from_str::<Request>(&line) {
            Ok(r) if same_token(&r.token, token) => {
                handle(manager, downloads, &r)
            }
            Ok(_) => Answer::error("The request's token is wrong."),
            Err(e) => Answer::error(format!("Not a request: {e}")),
        };
        let wrong_token = answer.error.as_deref() == Some("The request's token is wrong.");
        let mut out = serde_json::to_vec(&answer)?;
        out.push(b'\n');
        writer.write_all(&out)?;
        if wrong_token {
            return Ok(());
        }
    }
}

/// Compares in constant time, so the time an answer takes says nothing about how much of a guess was right.
fn same_token(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Carries out one request on the list, as the app's own commands do.
pub fn handle(manager: &Manager, downloads: &Path, r: &Request) -> Answer {
    let rows = manager.rows();
    let known = |ids: &[u64]| -> Result<(), String> {
        if ids.is_empty() {
            return Err("Give the id of at least one download (hdm list shows them).".into());
        }
        match ids.iter().find(|id| !rows.iter().any(|r| r.id == **id)) {
            Some(id) => Err(format!("There's no download with id {id}.")),
            None => Ok(()),
        }
    };
    let count = |n: usize| if n == 1 { "1 download".to_string() } else { format!("{n} downloads") };
    match r.command.as_str() {
        // The browser extension's texts, in the app's language (hdm passes the extension's ask on).
        "words" => extension_words(),
        // A piece of a stream the browser fetches itself, or its end (§15).
        "feed" => {
            let Some(id) = r.feed.as_deref() else { return Answer::error(crate::language::text("browser.feedWhich")) };
            let result = if r.end {
                crate::media::feed::end(id, r.failed.clone())
            } else {
                use base64::Engine;
                match base64::engine::general_purpose::STANDARD.decode(r.data.as_deref().unwrap_or("")) {
                    Ok(bytes) => crate::media::feed::put(id, r.track, r.init, &bytes),
                    Err(_) => Err(crate::language::text("browser.pieceUnreadable")),
                }
            };
            match result {
                Ok(()) => Answer { ok: true, ..Default::default() },
                Err(e) => Answer::error(e),
            }
        }
        "scan" => {
            let [url] = r.urls.as_slice() else { return Answer::error(crate::language::text("browser.scanOne")) };
            // From the browser extension: the page is read with the browser's cookies, and each frame it hands over
            // brings its own, so the files they name are checked as the browser would fetch them.
            browser_sign_ins(manager, &r);
            for p in r.pages.iter().filter(|p| p.cookies.as_deref().is_some_and(|c| !c.is_empty())) {
                let frame = Request { urls: vec![p.url.clone()], cookies: p.cookies.clone(), referer: r.referer.clone(), ..Default::default() };
                browser_sign_ins(manager, &frame);
            }
            let given = crate::media::scan::Given {
                pages: r.pages.iter().map(|p| crate::media::scan::GivenPage { url: p.url.clone(), html: p.html.clone() }).collect(),
                resources: r.resources.clone(),
                user_agent: r.user_agent.clone(),
                played: Vec::new(),
            };
            // hdm and MCP (no page from a browser): the page is scanned as Add Links scans it, its player run too.
            let from_browser = !r.pages.is_empty() || !r.resources.is_empty();
            let scanned = if from_browser { manager.scan_page_given(url, given) } else { scan_as_add_links(manager, url, given) };
            match scanned {
                Err(e) => Answer::error(crate::language::text_with("browser.cantScan", &[("url", url), ("error", &e.to_string())])),
                // Its only streams are protected: said so, never got round.
                Ok(scan) if scan.found.is_empty() && scan.protected => Answer::error(crate::language::text("media.drm")),
                Ok(scan) => Answer {
                    ok: true,
                    message: Some(scan.title),
                    found: Some(
                        scan.found
                            .into_iter()
                            .map(|f| FoundFile { stream: f.kind == crate::media::scan::Kind::Stream, kind: f.kind.word().into(), url: f.url, name: f.name, size: f.size })
                            .collect(),
                    ),
                    ..Default::default()
                },
            }
        }
        // Export Links (§5.8): the downloads asked for (all with none), as a tree of names and their links.
        "export" => {
            let unknown: Vec<String> = r.ids.iter().filter(|id| !rows.iter().any(|row| row.id == **id)).map(u64::to_string).collect();
            if !unknown.is_empty() {
                return Answer::error(format!("No download {}", unknown.join(", ")));
            }
            Answer { ok: true, message: Some(manager.links_tree(&r.ids).trim_end().to_string()), ..Default::default() }
        }
        // A second launch of the app: the running copy brings its window back.
        "show" => match SHOW.get() {
            Some(show) => {
                show(r.files.clone(), r.activation.clone());
                Answer { ok: true, ..Default::default() }
            }
            None => Answer::error("This copy has no window to show."),
        },
        // The extension's Downloads (§13.2): the running ones, then the queue, then the 20 that ended last.
        "list" if r.filter.as_deref() == Some("recent") => {
            Answer { ok: true, downloads: Some(recent(&rows).iter().map(|row| Download::from(*row)).collect()), queue: Some(manager.queue_running()), ..Default::default() }
        }
        // The extension's switch, or its list opening: the browser is seen, and its Take over downloads set or read.
        "browser" => {
            let Some(name) = r.browser.as_deref().filter(|b| crate::settings::BROWSERS.contains(b)) else {
                return Answer::error(crate::language::text("browser.whichBrowser"));
            };
            let mut s = manager.settings();
            let now = chrono::Utc::now().timestamp();
            s.takeover.seen(name, now);
            if let Some(on) = r.on {
                s.takeover.browsers.entry(name.to_string()).or_default().on = on;
            }
            let on = s.takeover.browser_on(name);
            manager.set_settings(s);
            Answer { ok: true, on: Some(on), ..Default::default() }
        }
        // The buttons of the extension's Downloads: the same as the main window's.
        "control" => control(manager, &rows, r),
        "list" => {
            let filter = match r.filter.as_deref().unwrap_or("all") {
                "all" => Filter::All,
                "downloading" => Filter::Downloading,
                "paused" => Filter::Paused,
                "finished" => Filter::Finished,
                "unfinished" => Filter::Unfinished,
                other => return Answer::error(format!("No filter “{other}”: use all, downloading, paused, finished or unfinished.")),
            };
            let list = rows.iter().filter(|row| filter.matches(&row.status) && row.matches(&r.search)).map(Download::from).collect();
            Answer { ok: true, downloads: Some(list), ..Default::default() }
        }
        "add" => {
            // A manifest from a page: kept in the data folder, and its file is the download's link.
            let mut r = r.clone();
            // A stream the browser fetches itself: its link names it, and there's nothing to check.
            if let Some(id) = r.feed.take() {
                r.urls = vec![crate::media::feed::link(&id, r.size)];
                r.stream = true;
                r.check = false;
            }
            if let Some(text) = r.manifest.take() {
                // The browser's cookies are for the address it came with (TikTok's tracks answer only with the site's
                // cookie): kept for that site before the kept copy, a file, takes its place.
                browser_sign_ins(manager, &r);
                match save_manifest(manager, &text, r.urls.first().map(String::as_str)) {
                    Ok(link) => {
                        r.urls = vec![link];
                        r.stream = true;
                        r.check = false;
                    }
                    Err(e) => return Answer::error(e),
                }
            }
            if r.urls.is_empty() {
                return Answer::error(crate::language::text("browser.giveLink"));
            }
            // A YouTube link is its video, as in Add Links (§15), never its watch page: through the app's player.
            if !r.stream && r.urls.len() == 1 && crate::media::youtube::video_id(&r.urls[0]).is_some() && let Some(player) = crate::media::scan::player() {
                let line = (player.describe)(&r.urls[0]);
                let lines = manager.settings().stream_choice().quality;
                match line.as_deref().and_then(|l| crate::media::youtube::found(l, lines)) {
                    Some(f) => {
                        r.urls = vec![f.url];
                        r.name = r.name.take().or(Some(f.name));
                        r.stream = true;
                        r.check = false;
                    }
                    None => return Answer::error(crate::media::youtube::why_not(line.as_deref())),
                }
            }
            let saved = |u: &reqwest::Url| u.scheme() == "file" && u.path().contains("/manifests/");
            let fed = |u: &str| crate::media::feed::is_feed_link(u);
            if let Some(bad) = r.urls.iter().find(|u| !fed(u) && !reqwest::Url::parse(u).is_ok_and(|u| matches!(u.scheme(), "http" | "https" | "ftp") || saved(&u))) {
                return Answer::error(crate::language::text_with("browser.notHttp", &[("url", bad)]));
            }
            // The browser's own download that Settings ▸ Browser's rules don't take over (§13.1: its browser, its site or
            // its file type): it stays with the browser, whose extension shows why. Links asked for (right-click, its
            // list, the page's button) always come.
            if r.takeover && let Some(why) = left_by_rule(&manager.settings().takeover, &r) {
                return Answer::error(why);
            }
            let folder = match &r.folder {
                Some(f) => {
                    let f = PathBuf::from(f);
                    if !f.is_absolute() {
                        return Answer::error(crate::language::text_with("browser.folderNotFull", &[("folder", &f.display().to_string())]));
                    }
                    if let Err(e) = std::fs::create_dir_all(&f) {
                        return Answer::error(crate::language::text_with("browser.cantUseFolder", &[("folder", &f.display().to_string()), ("error", &e.to_string())]));
                    }
                    f
                }
                None => {
                    let f = manager.settings().save_to.map(PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(|| downloads.to_path_buf());
                    if let Err(e) = std::fs::create_dir_all(&f) {
                        return Answer::error(crate::language::text_with("browser.cantUseFolder", &[("folder", &f.display().to_string()), ("error", &e.to_string())]));
                    }
                    f
                }
            };
            // A naming rule's sub-folder (§13): inside the folder, whatever it says.
            let folder = match r.subfolder.as_deref().map(subfolder_parts).filter(|p| !p.is_empty()) {
                Some(parts) => {
                    let f = parts.iter().fold(folder, |f, p| f.join(p));
                    if let Err(e) = std::fs::create_dir_all(&f) {
                        return Answer::error(crate::language::text_with("browser.cantUseFolder", &[("folder", &f.display().to_string()), ("error", &e.to_string())]));
                    }
                    f
                }
                None => folder,
            };
            browser_sign_ins(manager, &r);
            // Asked for as the browser asked: its User-Agent and the page, and the player's own headers.
            let dress = (r.user_agent.is_some() || r.referer.is_some() || r.origin.is_some() || !r.headers.is_empty())
                .then(|| crate::transfer::Dress {
                    user_agent: r.user_agent.clone(),
                    referer: r.referer.clone(),
                    origin: r.origin.clone(),
                    headers: r.headers.clone(),
                });
            if r.check {
                for url in &r.urls {
                    // Checked as it will be downloaded: a playlist that wants the player's token gets it here too.
                    match manager.probe_dressed(url, dress.as_ref()) {
                        Err(e) => return Answer::error(crate::language::text_with("browser.cantDownload", &[("url", url), ("error", &e.to_string())])),
                        Ok(probe) if probe.page && r.takeover && !r.stream => {
                            return Answer::error(crate::language::text_with("browser.cantDownload", &[("url", url), ("error", &crate::language::text("browser.isPage"))]));
                        }
                        Ok(_) => {}
                    }
                }
            }
            // A name given for one link, made safe for a file name.
            let name = r.name.as_deref().filter(|_| r.urls.len() == 1).map(safe_name).filter(|n| !n.is_empty());
            let choice = match stream_choice(&manager.settings(), &r) {
                Ok(c) => c,
                Err(e) => return Answer::error(e),
            };
            // A section is taken from a stream's pieces; a whole video file isn't split (yet).
            if (r.from.is_some() || r.to.is_some())
                && !r.stream
                && let Some(url) = r.urls.iter().find(|u| !crate::media::download::is_stream_link(u))
            {
                return Answer::error(crate::language::text_with("browser.sectionNeedsStream", &[("url", url)]));
            }
            // MKV, sound only and MP3: a stream is joined so; a whole MP4 file is saved so once it's downloaded, and any
            // other file is kept as it came (`media::join::save_whole_as`, then `media::mp3::finish`).
            let links = r
                .urls
                .iter()
                .map(|u| PendingLink { url: u.clone(), name: name.clone(), stream: r.stream, choice: choice.clone(), dress: dress.clone(), ..Default::default() })
                .collect();
            let mut session = AddSession::new(manager, links, &folder, manager.settings().connections, !r.queue);
            loop {
                match session.step(manager) {
                    // A name already in use: keep both, never replacing a file without asking.
                    Step::Ask(_) => session.answer(manager, Choice::KeepBoth, false),
                    Step::Done(summary) => {
                        let text = summary.text().unwrap_or_else(|| crate::language::plural("add.summary.added", 1, &[]));
                        let key = if r.queue { "browser.added.queued" } else { "browser.added.started" };
                        return Answer::message(crate::language::text_with(key, &[("summary", &text), ("folder", &folder.display().to_string())]));
                    }
                }
            }
        }
        "pause" | "resume" => {
            if let Err(e) = known(&r.ids) {
                return Answer::error(e);
            }
            if r.command == "pause" {
                manager.pause(&r.ids);
                Answer::message(format!("Paused {}.", count(r.ids.len())))
            } else {
                manager.resume(&r.ids);
                Answer::message(format!("Resumed {}.", count(r.ids.len())))
            }
        }
        "remove" => {
            if let Err(e) = known(&r.ids) {
                return Answer::error(e);
            }
            // Files that couldn't go to the Trash (a volume without one) are left where they are.
            let left = manager.remove(&r.ids, r.delete_files);
            if r.delete_files && !left.is_empty() {
                let names: Vec<String> = left.iter().map(|p| p.display().to_string()).collect();
                Answer::message(format!("Removed {} from the list. These files couldn't go to the {} and were left where they are: {}",
                                        count(r.ids.len()), crate::manager::TRASH, names.join(", ")))
            } else if r.delete_files {
                Answer::message(format!("Removed {} from the list and moved their files to the {}.", count(r.ids.len()), crate::manager::TRASH))
            } else {
                Answer::message(format!("Removed {} from the list; the files stay where they are.", count(r.ids.len())))
            }
        }
        "note" => {
            if let Err(e) = known(&r.ids) {
                return Answer::error(e);
            }
            if r.ids.len() != 1 {
                return Answer::error("Give one download's id.");
            }
            manager.set_note(r.ids[0], &r.text);
            Answer::message(if r.text.trim().is_empty() { "Description removed." } else { "Description saved." })
        }
        other => Answer::error(format!("No command “{other}”.")),
    }
}

/// A page scanned for hdm and MCP as Add Links scans it (§15): with the app's player lent (`scan::player`), a YouTube
/// link is its video, and a page whose text names no video, audio or stream is run out of sight and what it played is
/// checked. Without one, its text only. Blocks for up to `youtube::WAIT_SECS`.
pub fn scan_as_add_links(manager: &Manager, url: &str, given: crate::media::scan::Given) -> Result<crate::media::scan::Scan, String> {
    use crate::media::{played, scan, youtube};
    let player = scan::player();
    if let Some(p) = player.filter(|_| youtube::video_id(url).is_some()) {
        let line = (p.describe)(url);
        let lines = manager.settings().stream_choice().quality;
        let found = line.as_deref().and_then(|l| youtube::found(l, lines)).ok_or_else(|| youtube::why_not(line.as_deref()))?;
        return Ok(scan::Scan { title: found.name.trim_end_matches(".mp4").to_string(), found: vec![found], protected: false });
    }
    let first = manager.scan_page_given(url, given.clone())?;
    let Some(p) = player.filter(|_| first.needs_player()) else { return Ok(first) };
    let seen: Vec<_> = (p.played)(url).iter().filter_map(|j| played::parse(j)).collect();
    if seen.is_empty() {
        return Ok(first);
    }
    let again = manager.scan_page_given(url, scan::Given { played: played::picked(&seen), ..given })?;
    Ok(scan::Scan { protected: again.protected || first.protected, ..again })
}

/// Sends a request to the app whose data folder is `dir` and returns its answer; `Err` when it can't be reached.
pub fn send(dir: &Path, request: &Request) -> Result<Answer, String> {
    let door: Door = std::fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or(NOT_RUNNING)?;
    let address = (Ipv4Addr::LOCALHOST, door.port).into();
    let stream = TcpStream::connect_timeout(&address, Duration::from_secs(2)).map_err(|_| NOT_RUNNING)?;
    stream.set_read_timeout(Some(Duration::from_secs(120))).map_err(|e| e.to_string())?;
    let mut line = serde_json::to_vec(&Request { token: door.token, ..request.clone() }).map_err(|e| e.to_string())?;
    line.push(b'\n');
    (&stream).write_all(&line).map_err(|_| NOT_RUNNING)?;
    let mut reply = String::new();
    BufReader::new(&stream).take(MAX_LINE * 16).read_line(&mut reply).map_err(|e| format!("No answer from the app: {e}"))?;
    serde_json::from_str(&reply).map_err(|_| NOT_RUNNING.to_string())
}

/// Removes `control.json` (the app is quitting).
pub fn close(manager: &Manager) {
    let _ = std::fs::remove_file(manager.data_dir().join(FILE));
}

/// The app's program, beside `hdm`: in the Mac app bundle, the Flatpak (or a Linux install), or the Windows folder.
fn app_program() -> Result<PathBuf, String> {
    let hdm = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = hdm.parent().ok_or("hdm has no folder")?;
    let names: &[&str] = if cfg!(windows) {
        &["HerbsDownloadManager.exe", "Herbs Download Manager.exe"]
    } else if cfg!(target_os = "macos") {
        &["HerbsDownloadManager"]
    } else {
        &["herbs-download-manager"]
    };
    names.iter().map(|n| dir.join(n)).find(|p| p.is_file()).ok_or_else(|| format!("Herb's Download Manager isn't next to hdm in {}", dir.display()))
}

/// Opens the app (the browser extension's "Open and Download"), apart from `hdm` so it keeps running when the browser
/// closes `hdm`, and waits up to `wait` for it to answer. The app gets hdm's environment (a test copy's data folder).
/// `background`: it starts minimized, without taking the focus (`--background`; the extension's right-click menu).
pub fn open_app(dir: &Path, wait: Duration, background: bool) -> Result<(), String> {
    if send(dir, &Request { command: "list".into(), filter: Some("downloading".into()), ..Default::default() }).is_ok() {
        return Ok(());
    }
    let program = app_program()?;
    let mut command = std::process::Command::new(&program);
    if background {
        command.arg("--background");
    }
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // A session of its own: closing hdm's doesn't close the app.
        unsafe {
            command.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    let started = {
        use std::os::windows::process::CommandExt;
        // hdm's own input and output (the browser's pipe) stop being inheritable first: Windows hands every
        // inheritable handle to the app, which would then hold the browser's pipe open for as long as it runs.
        unsafe {
            use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
            use windows_sys::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE};
            for which in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
                SetHandleInformation(GetStdHandle(which), HANDLE_FLAG_INHERIT, 0);
            }
        }
        const DETACHED_PROCESS: u32 = 0x8;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        // Out of the browser's job too, when it allows that, so closing the browser doesn't close the app.
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB);
        command.spawn().or_else(|_| {
            command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
            command.spawn()
        })
    };
    #[cfg(not(windows))]
    let started = command.spawn();
    started.map_err(|e| format!("Herb's Download Manager couldn't be opened: {e}"))?;
    let until = std::time::Instant::now() + wait;
    while std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(250));
        if send(dir, &Request { command: "list".into(), filter: Some("downloading".into()), ..Default::default() }).is_ok() {
            return Ok(());
        }
    }
    Err("Herb's Download Manager was opened but didn't answer in time".into())
}

/// A site as the sites list keeps it: lower case, without `www.`; a whole link keeps only its site. A name in its own
/// letters (`bücher.de`) becomes the one links carry (`xn--bcher-kva.de`), and a port is left out.
pub(crate) fn site_of(text: &str) -> String {
    let text = text.trim().to_lowercase();
    let link = if text.contains("://") { text.clone() } else { format!("https://{text}") };
    let host = match reqwest::Url::parse(&link) {
        Ok(url) if url.host_str().is_some() => url.host_str().unwrap_or_default().to_string(),
        _ => text.split(['/', '?', '#']).next().unwrap_or_default().to_string(),
    };
    host.trim_start_matches("www.").trim_end_matches('.').to_string()
}

/// Whether a browser's download of `urls` (from the page `referer`) stays with the browser under the sites list
/// (§13.1): the site that decided it (the listed one, or with Only these sites the link's own), or None when it's
/// taken over. A site covers its subdomains; the link's site and its page's both count.
fn left_to_browser(takeover: &crate::settings::Takeover, urls: &[String], referer: Option<&str>) -> Option<String> {
    let listed: Vec<String> = takeover.sites.iter().map(|s| site_of(s)).filter(|s| !s.is_empty()).collect();
    let hosts: Vec<String> = urls.iter().map(String::as_str).chain(referer).filter_map(|u| reqwest::Url::parse(u).ok()?.host_str().map(site_of)).collect();
    let on_list = hosts.iter().find_map(|h| listed.iter().find(|s| h == *s || h.ends_with(&format!(".{s}"))));
    match takeover.mode {
        crate::settings::TakeoverMode::AllExcept => on_list.cloned(),
        crate::settings::TakeoverMode::Only if on_list.is_none() => hosts.first().cloned(),
        crate::settings::TakeoverMode::Only => None,
    }
}

/// Why a browser's own download stays with the browser under Settings ▸ Browser's rules (§13.1), or None when it's
/// taken over: its browser is unticked (S23), its site (S17, S18), or its file type (S21, S22).
fn left_by_rule(takeover: &crate::settings::Takeover, r: &Request) -> Option<String> {
    use crate::language::text_with;
    if let Some(browser) = r.browser.as_deref().filter(|b| !takeover.browser_on(b)) {
        return Some(text_with("browser.takeover.browser", &[("browser", browser)]));
    }
    if let Some(site) = left_to_browser(takeover, &r.urls, r.referer.as_deref()) {
        let key = match takeover.mode {
            crate::settings::TakeoverMode::AllExcept => "browser.takeover.listed",
            crate::settings::TakeoverMode::Only => "browser.takeover.notListed",
        };
        return Some(text_with(key, &[("site", &site)]));
    }
    let name = r.name.clone().filter(|n| !n.trim().is_empty()).or_else(|| {
        let url = reqwest::Url::parse(r.urls.first()?).ok()?;
        url.path_segments()?.next_back().map(|p| p.to_string()).filter(|p| !p.is_empty())
    });
    type_left(takeover, name.as_deref().unwrap_or(""), r.mime.as_deref()).map(|t| text_with("browser.takeover.type", &[("type", &t)]))
}

/// The file type that leaves a download to the browser under S21 and S22, or None. Its type is its name's extension
/// (a listed `tar.gz` matches `a.tar.gz`), else its MIME type's usual one; with neither it passes.
fn type_left(takeover: &crate::settings::Takeover, name: &str, mime: Option<&str>) -> Option<String> {
    let name = name.trim().to_lowercase();
    let name = match name.rsplit_once('.') {
        // A type has a letter and no space: "Report v1.2"'s "2" is a version, not a type.
        Some((stem, ext)) if !stem.is_empty() && ext.chars().any(|c| c.is_ascii_alphabetic()) && !ext.contains(char::is_whitespace) => name.clone(),
        _ => format!("file.{}", crate::http::type_extension(mime?)?),
    };
    let listed = takeover.types.iter().find(|t| name.ends_with(&format!(".{t}")));
    match takeover.types_mode {
        crate::settings::TakeoverMode::AllExcept => listed.cloned(),
        crate::settings::TakeoverMode::Only if listed.is_none() => name.rsplit_once('.').map(|(_, e)| e.to_string()),
        crate::settings::TakeoverMode::Only => None,
    }
}

/// The extension's Downloads (§13.2): running first, then waiting in the queue, then the 20 that ended last
/// (finished, failed or paused), each group newest first.
fn recent(rows: &[Row]) -> Vec<&Row> {
    recent_by(rows, |r| &r.status, |r| r.finished.unwrap_or(r.added))
}

fn recent_by<T>(rows: &[T], status: impl Fn(&T) -> &Status, ended: impl Fn(&T) -> u64) -> Vec<&T> {
    let running = |s: &Status| matches!(s, Status::Connecting | Status::Downloading | Status::Finishing);
    let mut list: Vec<&T> = rows.iter().filter(|r| running(status(r))).collect();
    list.extend(rows.iter().filter(|r| *status(r) == Status::Waiting));
    let mut done: Vec<&T> = rows.iter().filter(|r| !running(status(r)) && *status(r) != Status::Waiting).collect();
    done.sort_by_key(|r| std::cmp::Reverse(ended(r)));
    list.extend(done.into_iter().take(20));
    list
}

/// A button of the extension's Downloads (§13.2), as the main window's own button does it.
fn control(manager: &Manager, rows: &[Row], r: &Request) -> Answer {
    let one = || -> Result<&Row, Answer> {
        match r.ids.as_slice() {
            [id] => rows.iter().find(|row| row.id == *id).ok_or_else(|| Answer::error(format!("There's no download with id {id}."))),
            _ => Err(Answer::error("Give one download's id.")),
        }
    };
    let window = |ask: WindowAsk| match WINDOW_ASK.get() {
        Some(f) => {
            f(ask);
            Answer { ok: true, ..Default::default() }
        }
        None => Answer::error("This copy has no window to show."),
    };
    let file = |row: &Row| row.path.clone().filter(|p| p.exists()).ok_or_else(|| Answer::error(crate::language::text_with("browser.fileGone", &[("name", &row.name)])));
    let done = Answer { ok: true, ..Default::default() };
    match r.action.as_str() {
        "pause" | "resume" => match one() {
            Err(a) => a,
            Ok(row) => {
                if r.action == "pause" { manager.pause(&[row.id]) } else { manager.resume(&[row.id]) }
                done
            }
        },
        "open" | "reveal" => match one().and_then(file) {
            Err(a) => a,
            Ok(path) => window(if r.action == "open" { WindowAsk::Open(path) } else { WindowAsk::Reveal(path) }),
        },
        "show" => match one() {
            Err(a) => a,
            Ok(row) => window(WindowAsk::Show(row.id)),
        },
        "start-queue" => {
            manager.start_queue();
            done
        }
        "stop-queue" => {
            manager.stop_queue();
            done
        }
        "stop-all" => {
            manager.pause_all();
            done
        }
        other => Answer::error(format!("No action “{other}”.")),
    }
}

/// A stream's quality and sound track from an add request, over Settings' (S13, S14); `None` when it gives neither.
fn stream_choice(settings: &crate::settings::Settings, r: &Request) -> Result<Option<crate::media::StreamChoice>, String> {
    if r.quality.is_none() && r.sound.is_none() && r.subtitles.is_none() && !r.sound_only && !r.mp3 && !r.mkv && r.from.is_none() && r.to.is_none() {
        return Ok(None);
    }
    let mut choice = settings.stream_choice();
    choice.mp3 = r.mp3;
    choice.sound_only = r.sound_only || r.mp3;
    choice.mkv = r.mkv && !choice.sound_only;
    if r.from.is_some() || r.to.is_some() {
        let time = |t: &Option<String>, default: u32| match t.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            None => Ok(default),
            Some(t) => crate::media::parse_time(t).ok_or_else(|| crate::language::text_with("browser.badTime", &[("time", t)])),
        };
        let (from, to) = (time(&r.from, 0)?, time(&r.to, u32::MAX)?);
        if from >= to {
            return Err(crate::language::text("browser.sectionOrder"));
        }
        choice.section = Some((from, to));
    }
    if let Some(q) = r.quality.as_deref().map(str::trim) {
        choice.quality = match q.trim_end_matches(['p', 'P']) {
            "" | "highest" | "best" => None,
            n => Some(n.parse().ok().filter(|n| *n > 0).ok_or_else(|| crate::language::text_with("browser.badQuality", &[("quality", q)]))?),
        };
    }
    if let Some(subs) = r.subtitles.as_deref().map(str::trim) {
        choice.subtitles = match subs.to_ascii_lowercase().as_str() {
            "" | "none" => Vec::new(),
            "all" | "*" => vec!["*".into()],
            code => vec![code.to_string()],
        };
    }
    if let Some(sound) = r.sound.as_deref().map(str::trim) {
        choice.sound = if sound.is_empty() { Vec::new() } else { vec![sound.to_string()] };
    }
    Ok(Some(choice))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subfolder_stays_inside_the_folder() {
        assert_eq!(subfolder_parts("Music/Live"), ["Music", "Live"]);
        assert_eq!(subfolder_parts("../../etc/./x:y"), ["etc", "x y"]);
        assert_eq!(subfolder_parts(" / .. / "), Vec::<String>::new());
        assert_eq!(subfolder_parts("a\\b"), ["a", "b"]);
    }

    #[test]
    fn the_sites_list_leaves_a_listed_sites_browser_downloads_to_the_browser() {
        use crate::settings::{Takeover, TakeoverMode};
        let list = |mode, sites: &[&str]| Takeover { mode, sites: sites.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let left = |t: &Takeover, url: &str, page: Option<&str>| left_to_browser(t, &[url.to_string()], page);
        let except = list(TakeoverMode::AllExcept, &["Example.com", "https://www.video.example.org/watch?v=1"]);
        assert_eq!(left(&except, "https://example.com/a.zip", None).as_deref(), Some("example.com"));
        assert_eq!(left(&except, "https://dl.www.example.com/a.zip", None).as_deref(), Some("example.com"), "a subdomain");
        assert_eq!(left(&except, "https://www.EXAMPLE.com/a.zip", None).as_deref(), Some("example.com"), "www. and case");
        assert_eq!(left(&except, "https://cdn.other.net/a.zip", Some("https://www.example.com/page")).as_deref(), Some("example.com"), "the page's site counts");
        assert_eq!(left(&except, "https://video.example.org/v.mp4", None).as_deref(), Some("video.example.org"), "a pasted link keeps its site");
        assert_eq!(left(&except, "https://notexample.com/a.zip", None), None, "another site that ends the same");
        assert_eq!(left(&except, "https://example.org/a.zip", None), None, "the parent of a listed subdomain");
        assert_eq!(left(&list(TakeoverMode::AllExcept, &[]), "https://example.com/a.zip", None), None, "empty: every site is taken over");
        let typed = list(TakeoverMode::AllExcept, &["Bücher.de:8080", "192.168.1.5"]);
        assert_eq!(left(&typed, "https://xn--bcher-kva.de/a", None).as_deref(), Some("xn--bcher-kva.de"), "a name typed in its own letters, with a port");
        assert_eq!(left(&typed, "http://192.168.1.5:8000/a", None).as_deref(), Some("192.168.1.5"), "an address");
        let only = list(TakeoverMode::Only, &["example.com"]);
        assert_eq!(left(&only, "https://files.example.com/a.zip", None), None);
        assert_eq!(left(&only, "https://cdn.other.net/a.zip", Some("https://example.com/page")), None, "its page is listed");
        assert_eq!(left(&only, "https://cdn.other.net/a.zip", Some("https://www.shop.net/")).as_deref(), Some("cdn.other.net"));
        assert_eq!(left(&list(TakeoverMode::Only, &[]), "https://example.com/a.zip", None).as_deref(), Some("example.com"), "empty: none is");
    }

    #[test]
    fn a_browser_download_from_a_site_not_taken_over_is_refused_with_the_reason() {
        let dir = crate::scratch::Scratch::dir("hdm-takeover");
        let m = Manager::open(&dir).unwrap();
        let mut s = m.settings();
        s.takeover = crate::settings::Takeover { mode: crate::settings::TakeoverMode::AllExcept, sites: vec!["example.com".into()], ..Default::default() };
        m.set_settings(s);
        let ask = |takeover: bool| {
            handle(&m, &dir.join("files"), &Request { command: "add".into(), urls: vec!["https://dl.example.com/a.zip".into()], queue: true, takeover, ..Default::default() })
        };
        let refused = ask(true);
        assert!(!refused.ok);
        assert_eq!(refused.error.as_deref(), Some(crate::language::text_with("browser.takeover.listed", &[("site", "example.com")]).as_str()));
        assert!(m.rows().is_empty());
        assert!(ask(false).ok, "a link asked for (right-click, the list, the page's button) always goes to the app");
        m.set_settings(crate::settings::Settings { takeover: crate::settings::Takeover { mode: crate::settings::TakeoverMode::Only, ..Default::default() }, ..m.settings() });
        let refused = ask(true);
        assert_eq!(refused.error.as_deref(), Some(crate::language::text_with("browser.takeover.notListed", &[("site", "dl.example.com")]).as_str()));
    }

    #[test]
    fn the_file_types_list_leaves_a_listed_types_browser_downloads_to_the_browser() {
        use crate::settings::{Takeover, TakeoverMode};
        let list = |types_mode, types: &[&str]| Takeover { types_mode, types: types.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let except = list(TakeoverMode::AllExcept, &["pdf", "tar.gz"]);
        assert_eq!(type_left(&except, "Report.PDF", None).as_deref(), Some("pdf"), "case doesn't matter");
        assert_eq!(type_left(&except, "src.tar.gz", None).as_deref(), Some("tar.gz"), "a type of two parts");
        assert_eq!(type_left(&except, "a.gz", None), None, "gz alone isn't tar.gz");
        assert_eq!(type_left(&except, "a.zip", None), None);
        assert_eq!(type_left(&except, "download", Some("application/pdf; charset=binary")).as_deref(), Some("pdf"), "no extension: its MIME type's");
        assert_eq!(type_left(&except, "", None), None, "neither: it passes");
        assert_eq!(type_left(&except, ".pdf", None), None, "a dot file has no extension");
        let only = list(TakeoverMode::Only, &["zip"]);
        assert_eq!(type_left(&only, "a.zip", None), None);
        assert_eq!(type_left(&only, "a.pdf", None).as_deref(), Some("pdf"));
        assert_eq!(type_left(&only, "a", None), None, "neither: it passes, with Only these types too");
        let pdf = list(TakeoverMode::Only, &["pdf"]);
        assert_eq!(type_left(&pdf, "Report v1.2", Some("application/pdf")), None, "a version's dot isn't a type: its MIME type's");
        assert_eq!(type_left(&pdf, "Report v1.2", None), None, "with no MIME type, no type: it passes");
        assert_eq!(type_left(&list(TakeoverMode::Only, &[]), "a.zip", None).as_deref(), Some("zip"), "empty: none is");
        assert_eq!(type_left(&list(TakeoverMode::AllExcept, &[]), "a.zip", None), None, "empty: every type is");
    }

    #[test]
    fn a_browser_download_is_refused_by_its_type_or_its_unticked_browser_with_the_reason() {
        let dir = crate::scratch::Scratch::dir("hdm-takeover-rules");
        let m = Manager::open(&dir).unwrap();
        let mut s = m.settings();
        s.takeover.types = vec!["pdf".into()];
        m.set_settings(s);
        let ask = |url: &str, name: Option<&str>, browser: Option<&str>| {
            let r = Request { command: "add".into(), urls: vec![url.into()], name: name.map(String::from), browser: browser.map(String::from), queue: true, takeover: true, ..Default::default() };
            handle(&m, &dir.join("files"), &r)
        };
        let text = |key: &str, k: &str, v: &str| Some(crate::language::text_with(key, &[(k, v)]));
        assert_eq!(ask("https://example.com/get?id=1", Some("Report.pdf"), None).error, text("browser.takeover.type", "type", "pdf"), "the browser's name");
        assert_eq!(ask("https://example.com/files/b.pdf", None, None).error, text("browser.takeover.type", "type", "pdf"), "else the link's");
        // The extension's switch in Firefox, or Settings' From browsers: the same setting.
        let set = |on: Option<bool>| handle(&m, &dir, &Request { command: "browser".into(), browser: Some("Firefox".into()), on, ..Default::default() });
        assert_eq!(set(None).on, Some(true), "a browser first seen is ticked");
        assert_eq!(set(Some(false)).on, Some(false));
        assert!(!m.settings().takeover.browser_on("Firefox"), "kept in Settings");
        assert_eq!(ask("https://example.com/a.zip", None, Some("Firefox")).error, text("browser.takeover.browser", "browser", "Firefox"));
        assert!(ask("https://example.com/a.zip", None, Some("Edge")).ok, "another browser's are taken over");
        assert!(handle(&m, &dir, &Request { command: "browser".into(), browser: Some("Netscape".into()), ..Default::default() }).error.is_some());
        assert!(m.rows().len() == 1);
    }

    #[test]
    fn the_extensions_downloads_lists_running_then_waiting_then_the_last_20_ended() {
        // (id, status, when it ended or was added)
        let mut rows = vec![(1, Status::Finished, 50), (2, Status::Waiting, 2), (3, Status::Downloading, 3), (4, Status::Paused, 60)];
        rows.extend((10..40).map(|i| (i, Status::Failed("x".into()), i)));
        let ids: Vec<u64> = recent_by(&rows, |r| &r.1, |r| r.2).iter().map(|r| r.0).collect();
        assert_eq!(&ids[..4], [3, 2, 4, 1], "running, waiting, then ended newest first");
        assert_eq!(ids.len(), 2 + 20);
        assert_eq!(ids.last(), Some(&22), "the oldest ended ones left out");
    }

    #[test]
    fn the_extensions_buttons_control_a_download_and_the_queue() {
        let dir = crate::scratch::Scratch::dir("hdm-control");
        let m = Manager::open(&dir).unwrap();
        let ask = |action: &str, ids: Vec<u64>| handle(&m, &dir, &Request { command: "control".into(), action: action.into(), ids, ..Default::default() });
        assert!(ask("pause", vec![]).error.is_some(), "one id");
        assert!(ask("pause", vec![9]).error.unwrap().contains("no download with id 9"));
        assert!(ask("start-queue", vec![]).ok && m.queue_running());
        assert!(ask("stop-queue", vec![]).ok && !m.queue_running());
        assert!(ask("stop-all", vec![]).ok);
        assert!(ask("fly", vec![]).error.is_some());
        let list = handle(&m, &dir, &Request { command: "list".into(), filter: Some("recent".into()), ..Default::default() });
        assert_eq!((list.queue, list.downloads.map(|d| d.len())), (Some(false), Some(0)));
    }

    #[test]
    fn an_add_request_chooses_a_streams_quality_and_sound_over_settings() {
        let settings = crate::settings::Settings { stream_quality: Some(720), sound_languages: vec!["fr".into()], ..Default::default() };
        let choice = |quality: Option<&str>, sound: Option<&str>| {
            stream_choice(&settings, &Request { quality: quality.map(str::to_string), sound: sound.map(str::to_string), ..Default::default() })
        };
        assert_eq!(choice(None, None), Ok(None), "neither: Settings' when the download is added");
        let c = choice(Some("1080p"), None).unwrap().unwrap();
        assert_eq!((c.quality, c.sound), (Some(1080), vec!["fr".to_string()]), "the sound stays Settings'");
        let c = choice(Some("highest"), Some("de")).unwrap().unwrap();
        assert_eq!((c.quality, c.sound), (None, vec!["de".to_string()]));
        assert_eq!(choice(None, Some("")).unwrap().unwrap().sound, Vec::<String>::new(), "empty: the stream's own sound");
        assert!(choice(Some("big"), None).is_err());
        let c = stream_choice(&settings, &Request { mkv: true, ..Default::default() }).unwrap().unwrap();
        assert_eq!((c.quality, c.mkv), (Some(720), true), "MKV keeps Settings' quality");
        let c = stream_choice(&settings, &Request { mkv: true, sound_only: true, ..Default::default() }).unwrap().unwrap();
        assert!(c.sound_only && !c.mkv, "sound only is .aac or .mp3, never Matroska");
        let c = stream_choice(&settings, &Request { mp3: true, mkv: true, ..Default::default() }).unwrap().unwrap();
        assert!(c.mp3 && c.sound_only && !c.mkv, "MP3 is sound only (§15.9)");
        let (r, _) = crate::cli::parse(&["add".into(), "https://x/a.m3u8".into(), "--mp3".into()]).unwrap();
        assert!(r.mp3 && !r.sound_only, "hdm add --mp3");
        let c = stream_choice(&settings, &Request { sound_only: true, ..Default::default() }).unwrap().unwrap();
        assert_eq!((c.quality, c.sound_only), (Some(720), true), "sound only keeps Settings' quality and sound");
        // A section: from and to, either one alone.
        let section = |from: Option<&str>, to: Option<&str>| {
            stream_choice(&settings, &Request { from: from.map(String::from), to: to.map(String::from), ..Default::default() }).map(|c| c.unwrap().section)
        };
        assert_eq!(section(Some("1:02:00"), Some("1:10:00")), Ok(Some((3720, 4200))));
        assert_eq!(section(Some("12:00"), None), Ok(Some((720, u32::MAX))), "without an end: to the end");
        assert_eq!(section(None, Some("0:30")), Ok(Some((0, 30))), "without a start: from the start");
        assert!(section(Some("1:10:00"), Some("1:02:00")).unwrap_err().contains("after its start"));
        assert!(section(Some("noon"), None).unwrap_err().contains("isn't a time"));
    }
}
