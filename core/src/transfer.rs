//! Downloads one file from one or more sources over up to 32 connections (SPECIFICATION.md §7, §8, §10).
//!
//! A download has sources: the link it was added with and any mirrors serving the same file. The first answer
//! (`Range: bytes=0-`) gives the size, whether ranges work and that source's validator; every other source is checked
//! (`Range: bytes=0-0`) before it gets connections. Connections go to the working source with the fewest
//! connections on its host, and each takes the second half of the largest remaining range (see `segments`). Data
//! goes to `<name>.hdpart`, written in place at its offset, and the file gets its final name once every byte is in.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use reqwest::header::{ACCEPT_ENCODING, COOKIE, IF_RANGE, RANGE, REFERER};
use serde::{Deserialize, Serialize};
use tokio::sync::{Notify, watch};

use crate::language::{text, text_with};
use crate::http;
use crate::segments::{Segment, Segments};

/// What to download and how.
#[derive(Clone, Debug, Default)]
pub struct Request {
    pub url: String,
    /// Other links to the same file (M1).
    pub mirrors: Vec<String>,
    pub folder: PathBuf,
    /// The file name; `None` takes it from the server.
    pub name: Option<String>,
    /// Connections for this download (1–32).
    pub connections: u32,
    /// Connections to any one server (1–32).
    pub connections_per_server: u32,
    /// Consecutive failures before a source counts as failed.
    pub retries: u32,
    /// Where the resume state is kept (`None`: not saved).
    pub state_file: Option<PathBuf>,
    /// Speed limits this download shares (all downloads', its own); every received chunk is paid to each.
    pub limits: Vec<Arc<crate::limit::Limiter>>,
    /// S8: with no checksum set, look for `<link>.sha256` and the like before naming the file.
    pub look_for_checksum_files: bool,
    /// S12: the finished file gets the server's date for it.
    pub keep_server_date: bool,
    /// Connection limits learned from servers, shared by every download (and kept by the manager).
    pub learned: Arc<crate::hosts::Learned>,
    /// Sign-ins for links that need a login: each request gets its host's user name, password, cookies and referer.
    pub vault: Arc<crate::vault::Vault>,
    /// How the browser asked for it, when the browser extension handed it over: sent with every request.
    pub dress: Option<Dress>,
    /// Its own proxy (Part II §9.2); the client given goes through it, and so does every other one it picks.
    pub proxy: http::DownloadProxy,
}

/// A download handed over by the browser extension is asked for as the browser asked for it (§13): its User-Agent,
/// and the page it was on as Referer, with that page's Origin when the request goes to another site (as a web
/// player's fetches do). Servers that guard streams answer 403 to a downloader that introduces itself otherwise.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dress {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referer: Option<String>,
    /// The Origin the browser sent ("" for none); `None` derives one from `referer` for another site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// The rest of what the browser sent ([name, value]: Accept, Sec-Fetch-*, …), as it sent it: servers behind
    /// Cloudflare refuse a stream's pieces to a request that doesn't look like the player's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<(String, String)>,
}

/// Timings and sizes the spec fixes; tests shorten them.
#[derive(Clone, Debug)]
pub struct Tuning {
    /// No range is split into halves smaller than this.
    pub min_split: u64,
    /// A connection that receives nothing for this long is closed and its range goes back to the pool.
    pub stall_timeout: Duration,
    /// Waits before retrying a failed source: 5 s, 10, 20, 40, then 60 s.
    pub retry_delays: Vec<Duration>,
    /// After a server turns away a connection, the wait before trying one more.
    pub refusal_wait: Duration,
    /// Each connection writes to disk in pieces of this size.
    pub write_buffer: usize,
    /// How often the resume state is saved while downloading.
    pub save_interval: Duration,
    /// How often speeds are measured, mirrors added and slow connections looked for.
    pub tick: Duration,
    /// A connection under a quarter of the average speed (or of what a source whose connections are done gave each)
    /// for this long hands its range to a faster source.
    pub slow_after: Duration,
    /// A server that accepts a request and sends no answer for this long counts as not answering, so a source that
    /// hangs never holds up the others.
    pub first_answer_timeout: Duration,
    /// Tests only: how long the scheduler's look waits between taking a due round of retries and putting its
    /// downloads back in the queue, so a test can prove another look never runs in between. None in the app.
    pub round_start_pause: Duration,
    /// Auto speed-up (§8): how long each number of connections is measured before one more is added (or the last one
    /// closed). None keeps the number the download was given, as set by hand.
    pub speed_up_every: Option<Duration>,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            min_split: 256 * 1024,
            stall_timeout: Duration::from_secs(20),
            retry_delays: [5, 10, 20, 40, 60].map(Duration::from_secs).to_vec(),
            refusal_wait: Duration::from_secs(60),
            write_buffer: 256 * 1024,
            save_interval: Duration::from_secs(5),
            tick: Duration::from_secs(1),
            slow_after: Duration::from_secs(15),
            first_answer_timeout: Duration::from_secs(30),
            round_start_pause: Duration::ZERO,
            speed_up_every: Some(Duration::from_secs(5)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Finished(PathBuf),
    Paused,
    Failed(String),
}

/// A source's state, as the Mirrors tab shows it (§7.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceStatus {
    Checking,
    Working,
    Idle,
    Slow,
    Failed(String),
    DifferentFile,
    FileChanged,
    NoResumeSupport,
}

impl SourceStatus {
    /// Never used again in this run.
    pub fn is_dead(&self) -> bool {
        matches!(
            self,
            SourceStatus::Failed(_) | SourceStatus::DifferentFile | SourceStatus::FileChanged | SourceStatus::NoResumeSupport
        )
    }

    pub fn text(&self) -> String {
        match self {
            SourceStatus::Checking => text("source.checking"),
            SourceStatus::Working => text("source.working"),
            SourceStatus::Idle => text("source.idle"),
            SourceStatus::Slow => text("source.slow"),
            SourceStatus::Failed(reason) => text_with("source.failed", &[("reason", reason)]),
            SourceStatus::DifferentFile => text("source.differentFile"),
            SourceStatus::FileChanged => text("source.fileChanged"),
            SourceStatus::NoResumeSupport => text("source.noResume"),
        }
    }
}

/// One source in the resume state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedSource {
    pub url: String,
    /// This server's own ETag or Last-Modified, sent back as `If-Range`.
    pub validator: Option<String>,
    pub enabled: bool,
    pub status: SourceStatus,
}

/// One source, live, for the Mirrors tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceInfo {
    pub url: String,
    pub status: SourceStatus,
    pub enabled: bool,
    pub active: usize,
    /// Bytes per second.
    pub speed: u64,
    pub bytes: u64,
}

/// Live numbers for the UI; read them at any time.
#[derive(Debug, Default)]
pub struct Progress {
    /// Total size, or `u64::MAX` while unknown.
    pub size: AtomicU64,
    pub downloaded: AtomicU64,
    /// Connections receiving data now.
    pub active: AtomicUsize,
    /// The most connections that received data at once.
    pub peak: AtomicUsize,
    pub resumable: AtomicBool,
    /// Connections allowed now: the ceiling auto speed-up works under, or the number set by hand.
    pub allowed: AtomicUsize,
    /// Connections auto speed-up uses now (§8), at most `allowed`.
    pub using: AtomicUsize,
    /// Auto speed-up's state: `SPEED_UP_OFF` (the number was set by hand, or it doesn't apply), `SPEED_UP_ADDING` or
    /// `SPEED_UP_DONE` (one more made it no faster, or the ceiling is reached) or `SPEED_UP_LIMITED` (the speed
    /// limits hold it back).
    pub speed_up: AtomicU8,
    /// The ranges and who works on them, refreshed every tick (the Download window's segments bar).
    pub segments: Mutex<Vec<Segment>>,
    /// One line per connection in use, refreshed every tick (the Connections tab).
    pub connections: Mutex<Vec<ConnInfo>>,
    pub name: Mutex<Option<String>>,
    pub sources: Mutex<Vec<SourceInfo>>,
    /// Every byte is in: the file is being flushed to disk and given its name.
    pub finishing: AtomicBool,
    /// The checksum to verify before the file gets its name (§6); can be set while the download runs.
    pub checksum: Mutex<Option<crate::checksum::Checksum>>,
    /// A checksum the server announced in its first answer's headers.
    pub announced: Mutex<Option<crate::checksum::Checksum>>,
    /// After a verified finish: "SHA-256 matches (f.bin.sha256)".
    pub verified: Mutex<Option<String>>,
    /// A host that answered 401: the app asks for a sign-in (or the Administrator Password) for it.
    pub needs_login: Mutex<Option<String>>,
    /// The run failed for a reason that may pass (§11.2): the network or a busy server, so a later round may finish it.
    pub may_pass: AtomicBool,
}

pub const SPEED_UP_OFF: u8 = 0;
pub const SPEED_UP_ADDING: u8 = 1;
pub const SPEED_UP_DONE: u8 = 2;
/// Not adding while the speed limits hold the download back (a lifted or raised limit starts it over).
pub const SPEED_UP_LIMITED: u8 = 3;

/// A connection as the Connections tab shows it (§6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnInfo {
    pub id: usize,
    /// The source's link, empty while it has none.
    pub source: String,
    /// The range it works on: `start..end`, with bytes up to `pos` written. All 0 when it has none.
    pub start: u64,
    pub end: u64,
    pub pos: u64,
    /// Bytes this connection received.
    pub bytes: u64,
    pub speed: u64,
    /// Connecting, Downloading, Idle, Retrying in 5 s.
    pub state: String,
}

impl Progress {
    pub fn new() -> Arc<Self> {
        let p = Progress::default();
        p.size.store(u64::MAX, Ordering::SeqCst);
        Arc::new(p)
    }

    pub fn size(&self) -> Option<u64> {
        Some(self.size.load(Ordering::SeqCst)).filter(|&s| s != u64::MAX)
    }

    pub fn sources(&self) -> Vec<SourceInfo> {
        self.sources.lock().unwrap().clone()
    }
}

enum Command {
    AddMirrors(Vec<String>),
    Enable(String, bool),
    SetConnections(usize),
    Remove(String),
}

/// Steers a running download from another task or thread: pause it, add mirrors (M2), turn sources on or off.
#[derive(Clone)]
pub struct Control {
    stop: Arc<watch::Sender<u8>>,
    inbox: Arc<Mutex<Vec<Command>>>,
}

/// Connection slots per download; `allowed` says how many are in use.
const MAX_CONNECTIONS: usize = 32;
/// What a source that answers 401 fails with.
/// Its English text: what a failure is compared with (see `is_login_needed`); shown through `login_needed()`.
pub const LOGIN_NEEDED: &str = "The server asks for a user name and password";

/// `LOGIN_NEEDED` in the language in use.
pub fn login_needed() -> String {
    text("error.loginNeeded")
}

/// Whether a failure is `LOGIN_NEEDED`, in English or in the language in use.
pub fn is_login_needed(msg: &str) -> bool {
    msg == LOGIN_NEEDED || msg == login_needed()
}
/// Bytes compared again when a range continues on a server without validators.
const OVERLAP: u64 = 32 * 1024;

const RUN: u8 = 0;
const PAUSE: u8 = 1;
const ABORT: u8 = 2;

impl Control {
    /// For the engines: returns what says when to stop. A control is one run's: a pause that came before the run
    /// began is still there.
    pub(crate) fn begin(&self) -> watch::Receiver<u8> {
        self.stop.subscribe()
    }

    /// Whether this run was already told to stop (a pause, or a cancel).
    pub fn is_stopping(&self) -> bool {
        *self.stop.borrow() != RUN
    }

    pub fn pause(&self) {
        // `send` drops the value while no engine listens yet.
        self.stop.send_replace(PAUSE);
    }

    /// Adds mirrors to the running download; each is checked at once and then gets connections.
    pub fn add_mirrors(&self, urls: Vec<String>) {
        self.inbox.lock().unwrap().push(Command::AddMirrors(urls));
    }

    /// Turns a source on or off; its connections move to the others. The last source on stays on.
    /// Changes how many connections the running download may use (1–32); extra ones finish their write, hand
    /// their range back and close.
    pub fn set_connections(&self, n: u32) {
        self.inbox.lock().unwrap().push(Command::SetConnections(n.clamp(1, 32) as usize));
    }

    /// Removes a mirror from the running download: its connections move to the other sources and it isn't saved.
    /// The original link can only be turned off.
    pub fn remove_source(&self, url: &str) {
        self.inbox.lock().unwrap().push(Command::Remove(url.to_string()));
    }

    pub fn set_source_enabled(&self, url: &str, enabled: bool) {
        self.inbox.lock().unwrap().push(Command::Enable(url.to_string(), enabled));
    }
}

/// Each source's file size, asked with a one-byte request (10 seconds at most each): `None` when it doesn't say.
async fn sizes_of(client: &reqwest::Client, req: &Request, urls: Vec<(usize, reqwest::Url)>) -> Vec<(usize, Option<u64>)> {
    let mut tasks = tokio::task::JoinSet::new();
    for (i, url) in urls {
        let (client, vault, dress) = (client.clone(), req.vault.clone(), req.dress.clone());
        tasks.spawn(async move {
            let rb = signed_as(client.get(url.clone()), &url, &vault, dress.as_ref()).header(RANGE, "bytes=0-0").header(ACCEPT_ENCODING, "identity");
            let size = match tokio::time::timeout(Duration::from_secs(10), rb.send()).await {
                Ok(Ok(r)) if r.status() == StatusCode::PARTIAL_CONTENT => http::content_range_total(r.headers()),
                Ok(Ok(r)) if r.status().is_success() => r.content_length(),
                _ => None,
            };
            (i, size)
        });
    }
    let mut out = Vec::new();
    while let Some(Ok(done)) = tasks.join_next().await {
        out.push(done);
    }
    out
}

/// Whether a running download was told to stop, and how it ends then.
pub(crate) fn stop_outcome(rx: &watch::Receiver<u8>) -> Option<Outcome> {
    match *rx.borrow() {
        RUN => None,
        PAUSE => Some(Outcome::Paused),
        _ => Some(Outcome::Failed(text("error.stopped"))),
    }
}

pub fn control() -> Control {
    let (tx, _) = watch::channel(RUN);
    Control { stop: Arc::new(tx), inbox: Arc::new(Mutex::new(Vec::new())) }
}

/// Everything needed to continue a download after a pause, a quit, a crash or a power loss, saved as JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumeState {
    /// The link the download was added with; it identifies the download.
    pub url: String,
    /// The final file; the data is in `<dest>.hdpart` until it is complete.
    pub dest: PathBuf,
    pub size: Option<u64>,
    /// False when no source has ranges or the size is unknown: such a download starts over.
    pub resumable: bool,
    pub segments: Vec<Segment>,
    pub sources: Vec<SavedSource>,
    /// A checksum the server announced in its first answer, kept so a resumed download still checks it.
    #[serde(default)]
    pub announced: Option<crate::checksum::Checksum>,
    /// The file's date on the server (seconds since 1970), from its first answer (S12).
    #[serde(default)]
    pub server_date: Option<u64>,
}

impl ResumeState {
    pub fn load(path: &Path) -> std::io::Result<Self> {
        let text = std::fs::read(path)?;
        serde_json::from_slice(&text).map_err(std::io::Error::other)
    }

    /// Writes as the list is written: a temporary file synced to the disk, then renamed, so neither a crash nor a
    /// power cut leaves an empty or half-written state file.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(std::io::Error::other("no file name"));
        };
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        crate::settings::write_kept(dir, &name.to_string_lossy(), &bytes, false)
    }
}

/// Adds mirrors to a paused, waiting or failed download (M3); they are checked when it resumes. Mirrors equal to
/// an existing source are ignored. Returns how many were added.
pub fn add_mirrors_to_state(state_file: &Path, urls: &[String]) -> std::io::Result<usize> {
    let mut state = ResumeState::load(state_file)?;
    let mut added = 0;
    for url in urls.iter().map(|u| u.trim()).filter(|u| !u.is_empty()) {
        if reqwest::Url::parse(url).is_ok() && !state.sources.iter().any(|s| same_link(&s.url, url)) {
            state.sources.push(SavedSource { url: url.to_string(), validator: None, enabled: true, status: SourceStatus::Checking });
            added += 1;
        }
    }
    state.save(state_file)?;
    Ok(added)
}

pub(crate) fn same_link(a: &str, b: &str) -> bool {
    match (reqwest::Url::parse(a), reqwest::Url::parse(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

enum Problem {
    /// The connection should go back to the pool and reconnect at once.
    Stalled,
    /// Far slower than the others: its range goes to a faster source.
    Slow,
    /// Its source was turned off.
    Moved,
    /// Paused or aborted.
    Stopped,
    /// A failure that may pass: counted against the source's retries.
    Transient(String),
    /// The server turned away this connection (429, 503), saying when to come back (Retry-After) or not.
    Refused(Option<Duration>),
    /// The file on this server isn't the one being downloaded any more.
    FileChanged,
    /// Retrying won't help (404, 403…).
    Permanent(String),
}

struct Source {
    url: reqwest::Url,
    text: String,
    host: String,
    validator: Mutex<Option<String>>,
    status: Mutex<SourceStatus>,
    enabled: AtomicBool,
    active: AtomicUsize,
    failures: AtomicU32,
    retry_at: Mutex<Option<Instant>>,
    /// When it was last marked Slow; the mark stays at least `slow_after`, so it doesn't flicker.
    slow_since: Mutex<Option<Instant>>,
    bytes: AtomicU64,
    last_bytes: AtomicU64,
    speed: AtomicU64,
    /// What each of its connections received in a tick, smoothed, from the last ticks any was receiving: what slow
    /// connections are judged against once its own are gone. Forgotten when one of its connections fails.
    each: AtomicU64,
    /// Removed while running: off, never saved or shown.
    removed: AtomicBool,
}

impl Source {
    fn new(saved: SavedSource) -> Option<Arc<Source>> {
        let url = reqwest::Url::parse(&saved.url).ok()?;
        let host = format!("{}:{}", url.host_str().unwrap_or(""), url.port_or_known_default().unwrap_or(0));
        Some(Arc::new(Source {
            url,
            text: saved.url,
            host,
            validator: Mutex::new(saved.validator),
            status: Mutex::new(saved.status),
            enabled: AtomicBool::new(saved.enabled),
            active: AtomicUsize::new(0),
            failures: AtomicU32::new(0),
            retry_at: Mutex::new(None),
            slow_since: Mutex::new(None),
            bytes: AtomicU64::new(0),
            last_bytes: AtomicU64::new(0),
            speed: AtomicU64::new(0),
            each: AtomicU64::new(0),
            removed: AtomicBool::new(false),
        }))
    }

    fn status(&self) -> SourceStatus {
        self.status.lock().unwrap().clone()
    }

    fn set_status(&self, status: SourceStatus) {
        *self.status.lock().unwrap() = status;
    }

    /// Marks it Slow, unless it is dead: one that failed or changed while an older answer of it was still slowly
    /// arriving stays so (Slow would bring it back into use).
    fn mark_slow(&self) -> bool {
        let mut status = self.status.lock().unwrap();
        let alive = !status.is_dead();
        if alive {
            *status = SourceStatus::Slow;
        }
        alive
    }

    fn saved(&self) -> SavedSource {
        SavedSource {
            url: self.text.clone(),
            validator: self.validator.lock().unwrap().clone(),
            enabled: self.enabled.load(Ordering::SeqCst),
            status: self.status(),
        }
    }
}

/// After a server turns connections away: at most `cap` to that host until `until`, then one more.
#[derive(Clone, Copy)]
struct HostLimit {
    cap: usize,
    until: Instant,
}

/// A connection's numbers, for finding slow ones.
#[derive(Default)]
struct ConnStat {
    /// The source it is using, or `usize::MAX`.
    source: AtomicUsize,
    bytes: AtomicU64,
    slow_ticks: AtomicU32,
    handoff: AtomicBool,
    /// Asked to reconnect, so its range moves to a source with fewer connections.
    moving: AtomicBool,
    /// Set when it starts on a source: its bytes in that tick are partly from before, so it isn't judged by them.
    joined: AtomicBool,
    /// The finished source whose figure got it handed off, or `usize::MAX`: that one is tried first.
    toward: AtomicUsize,
    /// Set when the finished source it went to was no faster, and it was handed on to try another.
    let_down: AtomicBool,
    /// The source that turned it away, while it waits to try again, or `usize::MAX`.
    refused_by: AtomicUsize,
    /// A task is working in this slot.
    running: AtomicBool,
    speed: AtomicU64,
    /// Bytes received (counted as they arrive, before they're written), for its speed.
    received: AtomicU64,
    last_received: AtomicU64,
    /// IDLE, CONNECTING, DOWNLOADING or WAITING.
    phase: AtomicU8,
}

impl ConnStat {
    fn new() -> ConnStat {
        let none = || AtomicUsize::new(usize::MAX);
        ConnStat { source: none(), toward: none(), refused_by: none(), ..Default::default() }
    }

    /// Starts receiving from `src`.
    fn join(&self, src: usize) {
        self.joined.store(true, Ordering::SeqCst);
        self.source.store(src, Ordering::SeqCst);
        self.handoff.store(false, Ordering::SeqCst);
        self.moving.store(false, Ordering::SeqCst);
        self.slow_ticks.store(0, Ordering::SeqCst);
    }
}

const IDLE: u8 = 0;
const CONNECTING: u8 = 1;
const DOWNLOADING: u8 = 2;
const WAITING: u8 = 3;

enum Pick {
    Use(usize),
    Wait,
    NoneLeft,
}

/// Auto speed-up's measuring (§8).
struct SpeedUp {
    /// Off once the number is set by hand, and for a download that keeps the number it was given.
    on: bool,
    /// Still adding: off once one more made it no faster, or none could be added.
    adding: bool,
    /// The last period, the speed limits held it back: why it isn't adding.
    limited: bool,
    /// The first period, while the connections open and the line gets going, is only a warm-up: measured, it would
    /// make the next one look faster than it is.
    warm: bool,
    /// When the current period began (tokio's clock, so tests can stop it), and what came in since.
    since: tokio::time::Instant,
    /// `taken` and `held` when last looked at.
    seen: u64,
    got: u64,
    seen_held: u64,
    held: u64,
    /// The speed of the period before the last one was added; once done adding, the speed it holds to.
    before: u64,
    /// One was added at this period's start: judged at its end.
    added: bool,
    /// The last period, once done adding, was a quarter slower than it held to.
    low: bool,
    /// The most connections receiving at one tick this period. A connection between two ranges is out for a tick,
    /// so the count at the period's last tick alone could stop the adding on a line that still gains.
    most: usize,
    /// When it added one that isn't receiving yet: its period starts once it is, so its connecting isn't counted
    /// against it, but after one period of waiting it is judged as it is (a server that turns it away).
    joining: Option<tokio::time::Instant>,
}

/// Auto speed-up starts with this many connections (§8).
const SPEED_UP_FROM: usize = 4;

struct Job {
    /// Connections this download may use at most now: its ceiling (Control::set_connections changes it).
    allowed: AtomicUsize,
    /// Of those, the ones auto speed-up uses now.
    using: AtomicUsize,
    speed_up: Mutex<SpeedUp>,
    /// Bytes received and paid to the speed limits: the speed the download really gets, which auto speed-up measures.
    /// (Counted as they arrive, a limited line's bytes come in growing lumps at first and read faster than it is.)
    taken: AtomicU64,
    /// Time its connections spent waiting on the speed limits, in nanoseconds: a download held at its limit can't get
    /// faster with more connections, so auto speed-up adds none then.
    held: AtomicU64,
    /// Tasks of connections added while running.
    extra: Mutex<Vec<tokio::task::JoinHandle<()>>>,
    client: reqwest::Client,
    tuning: Tuning,
    retries: u32,
    per_server: usize,
    limits: Vec<Arc<crate::limit::Limiter>>,
    /// The speed limits' rates at the last tick: a change makes what sources gave before say nothing.
    limit_rates: Mutex<Vec<Option<u64>>>,
    look_for_checksum_files: bool,
    keep_server_date: bool,
    learned: Arc<crate::hosts::Learned>,
    vault: Arc<crate::vault::Vault>,
    dress: Option<Dress>,
    proxy: http::DownloadProxy,
    sequential: bool,
    /// What gets saved; `segments` and `sources` are filled in at each save.
    state: ResumeState,
    state_file: Option<PathBuf>,
    file: File,
    segs: Mutex<Segments>,
    sources: RwLock<Vec<Arc<Source>>>,
    hosts: Mutex<HashMap<String, HostLimit>>,
    pick_lock: Mutex<()>,
    refusal_gate: tokio::sync::Mutex<()>,
    conns: Vec<ConnStat>,
    progress: Arc<Progress>,
    changed: Notify,
    inbox: Arc<Mutex<Vec<Command>>>,
    last_reason: Mutex<Option<String>>,
    /// Whether `last_reason` may pass (§11.2).
    last_may_pass: AtomicBool,
    /// When the disk's free space was last looked at (§9: a download never fills it).
    space_checked: Mutex<Instant>,
    fatal: Mutex<Option<String>>,
    stop_tx: watch::Sender<u8>,
    stop: watch::Receiver<u8>,
}

/// Runs a download to the end, a pause or a failure.
///
/// With `req.state_file`, the resume state is saved there every `save_interval` while downloading, on pause and on
/// failure, and removed when the download finishes; if the file already holds a state for this link, the download
/// continues from it (or starts over when it can't resume, or when the `.hdpart` file no longer matches).
pub async fn download(client: &reqwest::Client, req: Request, tuning: Tuning, progress: Arc<Progress>, control: Control) -> Outcome {
    let stop = control.begin();
    if let Some(outcome) = stop_outcome(&stop) {
        return outcome;
    }
    if reqwest::Url::parse(&req.url).is_err() {
        return Outcome::Failed(text("error.notValidLink"));
    }
    // An ftp:// link has its own engine, over one connection (§8.1).
    if crate::ftp::is_ftp(&req.url) {
        drop(stop);
        return crate::ftp::download(req, tuning, progress, control).await;
    }
    let max_conns = req.connections.clamp(1, 32) as usize;
    // The saved state is this download's while its link is among the sources: a mirror made the main link (by hand
    // or on its own) keeps what was downloaded.
    let saved = req.state_file.as_deref().and_then(|p| ResumeState::load(p).ok()).filter(|s| {
        same_link(&s.url, &req.url) || req.mirrors.iter().any(|m| same_link(m, &s.url))
    });

    // The sources: saved ones first (with their validators and states), then the link and mirrors from the request.
    let mut sources: Vec<SavedSource> = saved.as_ref().map(|s| s.sources.clone()).unwrap_or_default();
    for url in std::iter::once(&req.url).chain(req.mirrors.iter()) {
        let url = url.trim();
        if reqwest::Url::parse(url).is_ok() && !sources.iter().any(|s| same_link(&s.url, url)) {
            sources.push(SavedSource { url: url.to_string(), validator: None, enabled: true, status: SourceStatus::Checking });
        }
    }

    // The app shows the sources from the start, while the first answer is awaited.
    *progress.sources.lock().unwrap() = sources
        .iter()
        .map(|s| SourceInfo { url: s.url.clone(), status: s.status.clone(), enabled: s.enabled, active: 0, speed: 0, bytes: 0 })
        .collect();

    // Continue saved ranges when the .hdpart file is still the one they describe.
    if let Some(state) = &saved
        && let Some(size) = state.size
        && state.resumable
        && Segments::valid_for(&state.segments, size)
    {
        let part = part_path(&state.dest);
        let file = std::fs::OpenOptions::new().read(true).write(true).open(&part);
        if let Ok(file) = file
            && file.metadata().is_ok_and(|m| m.len() == size)
        {
            // A source that failed gets another chance; one with a validator was already checked.
            for s in &mut sources {
                s.status = match &s.status {
                    st if st.is_dead() && !matches!(st, SourceStatus::Failed(_)) => st.clone(),
                    _ if s.validator.is_some() => SourceStatus::Working,
                    _ => SourceStatus::Checking,
                };
            }
            let segs = Segments::from_saved(state.segments.clone(), tuning.min_split);
            *progress.announced.lock().unwrap() = state.announced.clone();
            progress.downloaded.store(segs.downloaded(), Ordering::SeqCst);
            let mut state = state.clone();
            state.url = req.url.clone();
            let job = Job::new(client, &req, tuning, state, sources, file, segs, progress, &control, false, max_conns);
            return run(job, None, max_conns, stop).await;
        }
    }

    // A fresh start: ask every source at once for the whole file, so a source that hangs or fails never holds up the
    // others. One with ranges and a size is preferred (the earliest in the list among those answering within a moment
    // of the first), so a mirror can save a download whose link has no ranges; a web page is taken only when no source
    // sends anything else (an expired link's "please sign in" page isn't the file).
    let mut attempt = 0usize;
    let (first_idx, first) = 'chosen: loop {
    let (first_idx, first) = loop {
        let mut asks = tokio::task::JoinSet::new();
        for (i, s) in sources.iter().enumerate() {
            if !s.enabled || s.status.is_dead() {
                continue;
            }
            let Ok(url) = reqwest::Url::parse(&s.url) else { continue };
            let host = url.host_str().unwrap_or("").to_string();
            let (client, vault, dress, proxy) = (client.clone(), req.vault.clone(), req.dress.clone(), req.proxy.clone());
            let sent = async move {
                let ask = |ranged: bool| {
                    let (client, url, vault, dress, proxy) = (&client, &url, &vault, &dress, &proxy);
                    async move {
                        http::send_via(client, proxy, url, |c| {
                            let rb = signed_as(c.get(url.clone()), url, vault, dress.as_ref()).header(ACCEPT_ENCODING, "identity");
                            if ranged { rb.header(RANGE, "bytes=0-") } else { rb }
                        })
                        .await
                    }
                };
                // An empty file has no byte 0 to send, so servers (S3 among them) answer 416: asked again without a
                // range, it comes as an ordinary empty answer.
                match ask(true).await {
                    Ok(r) if r.status() == StatusCode::RANGE_NOT_SATISFIABLE => ask(false).await,
                    other => other,
                }
            };
            let wait = tuning.first_answer_timeout;
            asks.spawn(async move { (i, host, tokio::time::timeout(wait, sent).await) });
        }
        let mut ranged: Option<(usize, reqwest::Response)> = None;
        let mut plain: Option<(usize, reqwest::Response)> = None;
        let mut page: Option<(usize, reqwest::Response)> = None;
        let mut reason = None;
        // Whether `reason` may pass (§11.2).
        let mut passes = false;
        // The longest wait a refusing server asked for (Retry-After).
        let mut asked: Option<Duration> = None;
        let mut grace: Option<tokio::time::Instant> = None;
        let earlier = |kept: &Option<(usize, reqwest::Response)>, i: usize| kept.as_ref().is_none_or(|(j, _)| i < *j);
        loop {
            let joined = match grace {
                Some(until) => match tokio::time::timeout_at(until, asks.join_next()).await {
                    Ok(j) => j,
                    Err(_) => break,
                },
                None => tokio::select! {
                    j = asks.join_next() => j,
                    _ = stopped(stop.clone()) => return outcome_for_stop(&stop),
                },
            };
            let Some(joined) = joined else { break };
            let Ok((i, host, result)) = joined else { continue };
            match result {
                Err(_) => (reason, passes) = (Some(text("error.noAnswer")), true),
                Ok(Err(e)) => (reason, passes) = (Some(error_text(&e)), true),
                Ok(Ok(r)) if r.status().is_success() => {
                    if http::is_page(r.headers()) {
                        if earlier(&page, i) {
                            page = Some((i, r));
                        }
                    } else if r.status() == StatusCode::PARTIAL_CONTENT && http::content_range_total(r.headers()).is_some() {
                        if earlier(&ranged, i) {
                            ranged = Some((i, r));
                        }
                        grace.get_or_insert_with(|| tokio::time::Instant::now() + Duration::from_millis(300));
                    } else if earlier(&plain, i) {
                        plain = Some((i, r));
                    }
                }
                Ok(Ok(r)) => match response_problem(&r) {
                    Problem::Refused(wait) => {
                        asked = asked.max(wait);
                        reason = Some(format!("{} {}", r.status().as_u16(), r.status().canonical_reason().unwrap_or("")));
                        passes = true;
                    }
                    Problem::Permanent(msg) => {
                        if r.status() == StatusCode::UNAUTHORIZED {
                            *progress.needs_login.lock().unwrap() = Some(host);
                        }
                        sources[i].status = SourceStatus::Failed(msg.clone());
                        (reason, passes) = (Some(msg), false);
                    }
                    Problem::Transient(msg) => (reason, passes) = (Some(msg), status_may_pass(r.status())),
                    _ => (reason, passes) = (Some(format!("{} {}", r.status().as_u16(), r.status().canonical_reason().unwrap_or(""))), false),
                },
            }
        }
        asks.abort_all();
        let file = ranged.or(plain);
        // A source that sent a web page while another sent the file isn't serving it.
        if file.is_some()
            && let Some((j, _)) = &page
        {
            sources[*j].status = SourceStatus::DifferentFile;
        }
        let plain = file.or(page);
        if let Some(found) = plain {
            break found;
        }
        let reason = reason.unwrap_or_else(|| text("error.noSource"));
        let alive = sources.iter().any(|s| s.enabled && !s.status.is_dead());
        if !alive || attempt >= req.retries as usize {
            progress.may_pass.store(passes, Ordering::SeqCst);
            return Outcome::Failed(failure_text(sources.len(), &reason));
        }
        if !sleep_unless_stopped(asked.unwrap_or_else(|| retry_delay(&tuning, attempt)), &stop).await {
            return outcome_for_stop(&stop);
        }
        attempt += 1;
    };
    // With two or more other sources, the file is the one most of them serve: a link (or first mirror) serving
    // another file, when two or more of the others agree on a different size, is set aside as a "Different file"
    // and the download starts from one that agrees (dunkelherzmann: a bad link is ignored like a bad mirror).
    let first_size = if first.status() == StatusCode::PARTIAL_CONTENT { http::content_range_total(first.headers()) } else { first.content_length() };
    let others: Vec<(usize, reqwest::Url)> = sources
        .iter()
        .enumerate()
        .filter(|(i, s)| *i != first_idx && s.enabled && !s.status.is_dead())
        .filter_map(|(i, s)| reqwest::Url::parse(&s.url).ok().map(|u| (i, u)))
        .collect();
    if first_size.is_some() && others.len() >= 2 {
        let sizes = sizes_of(client, &req, others).await;
        let mut votes: HashMap<u64, usize> = HashMap::new();
        for size in sizes.iter().filter_map(|(_, s)| *s) {
            *votes.entry(size).or_default() += 1;
        }
        let first_votes = first_size.and_then(|f| votes.get(&f)).copied().unwrap_or(0) + 1;
        if let Some((&size, &count)) = votes.iter().max_by_key(|(_, c)| **c)
            && Some(size) != first_size
            && count >= 2
            && count > first_votes
        {
            drop(first);
            sources[first_idx].status = SourceStatus::DifferentFile;
            // The ones that disagree with the majority are set aside too.
            for (i, s) in sizes {
                if s.is_some() && s != Some(size) {
                    sources[i].status = SourceStatus::DifferentFile;
                }
            }
            continue 'chosen;
        }
    }
    break 'chosen (first_idx, first);
    };

    let ranges = first.status() == StatusCode::PARTIAL_CONTENT;
    let size = if ranges { http::content_range_total(first.headers()) } else { first.content_length() };
    // A checksum the server announces is checked at the end when none was set.
    *progress.announced.lock().unwrap() = crate::checksum::announced(first.headers(), !ranges);
    let resumable = ranges && size.is_some();
    sources[first_idx].validator = http::validator(first.headers());
    sources[first_idx].status = SourceStatus::Working;
    // The other sources are checked before they get connections.
    for (i, s) in sources.iter_mut().enumerate() {
        if i != first_idx && !s.status.is_dead() {
            s.status = SourceStatus::Checking;
            s.validator = None;
        }
    }
    // Will it fit? Said before anything is written, so a download never fills the drive (or hits FAT32's 4 GB limit).
    if let Some(size) = size
        && let Some(problem) = crate::disk::space_problem(&req.folder, size)
    {
        return Outcome::Failed(problem);
    }
    // Starting over keeps the name the download already had.
    let claimed = match &saved {
        Some(state) => File::create(part_path(&state.dest)).map(|f| (state.dest.clone(), f)),
        None => {
            let name = req.name.clone().unwrap_or_else(|| http::file_name(first.headers(), first.url()));
            claim_path(&req.folder, &name)
        }
    };
    let (dest, file) = match claimed {
        Ok(c) => c,
        Err(e) => return Outcome::Failed(text_with("error.cantCreateFile", &[("folder", &req.folder.display().to_string()), ("error", &e.to_string())])),
    };
    // On Windows a large part file is sparse: a connection starting halfway in would otherwise make NTFS write
    // zeros up to there first (minutes of writing, at 0%, for a big file).
    #[cfg(windows)]
    if size.is_some_and(|s| s >= sparse::FROM) {
        sparse::set(&file);
    }
    if let Some(size) = size
        && let Err(e) = file.set_len(size)
    {
        return Outcome::Failed(text_with("error.cantMakeRoom", &[("error", &e.to_string())]));
    }
    // Ranged downloads are split over connections; without ranges or a size, one connection reads to the end.
    let segs = if resumable { Segments::new(size.unwrap_or(0), tuning.min_split) } else { Segments::new(u64::MAX, u64::MAX) };
    progress.downloaded.store(0, Ordering::SeqCst);
    let announced = progress.announced.lock().unwrap().clone();
    let server_date = http::last_modified(first.headers());
    let state = ResumeState { url: req.url.clone(), dest, size, resumable, segments: Vec::new(), sources: Vec::new(), announced, server_date };
    let job = Job::new(client, &req, tuning, state, sources, file, segs, progress, &control, !resumable, max_conns);
    run(job, Some((first_idx, first)), max_conns, stop).await
}

fn failure_text(sources: usize, reason: &str) -> String {
    if sources > 1 { text_with("error.allSourcesFailed", &[("reason", reason)]) } else { reason.to_string() }
}

async fn run(job: Arc<Job>, first: Option<(usize, reqwest::Response)>, max_conns: usize, stop: watch::Receiver<u8>) -> Outcome {
    {
        let p = &job.progress;
        *p.name.lock().unwrap() = job.state.dest.file_name().map(|n| n.to_string_lossy().into_owned());
        p.size.store(job.state.size.unwrap_or(u64::MAX), Ordering::SeqCst);
        p.resumable.store(job.state.resumable, Ordering::SeqCst);
    }
    job.save();
    job.publish_sources();
    let count = job.sources.read().unwrap().len();
    for i in 0..count {
        job.spawn_check_if_needed(i);
    }

    let mut tasks = Vec::new();
    let mut next_id = 0;
    if let Some((src, response)) = first {
        job.sources.read().unwrap()[src].active.fetch_add(1, Ordering::SeqCst);
        job.segs.lock().unwrap().take(0).expect("a new download has one free segment");
        job.conns[0].running.store(true, Ordering::SeqCst);
        tasks.push(tokio::spawn(connection(job.clone(), 0, Some((src, response)))));
        next_id = 1;
    }
    let conns = if job.sequential { 1 } else { max_conns };
    for id in next_id..conns {
        job.conns[id].running.store(true, Ordering::SeqCst);
        tasks.push(tokio::spawn(connection(job.clone(), id, None)));
    }

    // Saves the resume state, measures speeds and handles commands until the connections are done.
    let (done_tx, done_rx) = watch::channel(false);
    let saver = tokio::spawn({
        let job = job.clone();
        let mut done = done_rx.clone();
        async move {
            loop {
                tokio::select! {
                    _ = tokio::time::sleep(job.tuning.save_interval) => job.save(),
                    _ = done.changed() => break,
                }
            }
        }
    });
    let monitor = tokio::spawn({
        let job = job.clone();
        let mut done = done_rx;
        async move {
            loop {
                tokio::select! {
                    _ = tokio::time::sleep(job.tuning.tick) => job.tick(),
                    _ = done.changed() => break,
                }
            }
        }
    });
    for t in tasks {
        let _ = t.await;
    }
    // Connections added while running (Control::set_connections).
    loop {
        let next = job.extra.lock().unwrap().pop();
        match next {
            Some(t) => {
                let _ = t.await;
            }
            None => break,
        }
    }
    let _ = done_tx.send(true);
    let _ = saver.await;
    let _ = monitor.await;
    job.publish_sources();

    if let Some(msg) = job.fatal.lock().unwrap().clone() {
        job.save();
        return Outcome::Failed(msg);
    }
    if *stop.borrow() == PAUSE {
        job.save();
        return Outcome::Paused;
    }
    let complete = job.sequential || job.segs.lock().unwrap().is_complete();
    if !complete {
        job.save();
        job.progress.may_pass.store(true, Ordering::SeqCst);
        return Outcome::Failed(text("error.incomplete"));
    }
    job.progress.finishing.store(true, Ordering::SeqCst);
    let size = job.state.size;
    if job.sequential {
        let got = job.progress.downloaded.load(Ordering::SeqCst);
        if size.is_some_and(|s| s != got) {
            job.progress.may_pass.store(true, Ordering::SeqCst);
            return Outcome::Failed(text_with("error.shortBody", &[("got", &got.to_string()), ("size", &size.unwrap_or(0).to_string())]));
        }
        let _ = job.file.set_len(got);
    }
    let finish = Finish {
        progress: &job.progress,
        file: &job.file,
        dest: job.state.dest.clone(),
        look: job.look_for_checksum_files.then_some((&job.client, job.state.url.as_str())),
        server_date: if job.keep_server_date { job.state.server_date } else { None },
        state_file: job.state_file.as_deref(),
    };
    finish_file(finish, || job.save()).await
}

/// A whole file's last steps, every byte in: what `finish_file` needs.
pub(crate) struct Finish<'a> {
    pub progress: &'a Progress,
    pub file: &'a File,
    /// The name it gets; the data is in its `.hdpart`.
    pub dest: PathBuf,
    /// Where to look for `<link>.sha256` and the like when no checksum is set (S8).
    pub look: Option<(&'a reqwest::Client, &'a str)>,
    /// The date the file gets (S12), when it's kept.
    pub server_date: Option<u64>,
    pub state_file: Option<&'a Path>,
}

/// Syncs the file, checks it against its checksum (§6) and gives it its name; `save` keeps the resume state when the
/// check fails.
pub(crate) async fn finish_file(f: Finish<'_>, save: impl Fn()) -> Outcome {
    if let Err(e) = f.file.sync_all() {
        return Outcome::Failed(text_with("error.cantWrite", &[("error", &e.to_string())]));
    }
    let dest = f.dest.clone();
    // §6, S8: the whole file is checked against its checksum before it gets its name.
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let set = f.progress.checksum.lock().unwrap().clone();
    let announced = f.progress.announced.lock().unwrap().clone();
    let expected = match (set, announced) {
        (Some(c), _) => Some((c, None)),
        (None, Some(c)) => Some((c, Some(text("checksum.announced")))),
        (None, None) => match f.look {
            Some((client, url)) => crate::checksum::look_for(client, url, &name).await.map(|(c, from)| (c, Some(from))),
            None => None,
        },
    };
    if let Some((expected, from)) = expected {
        let (part, algorithm) = (part_path(&dest), expected.algorithm);
        let from = from.map(|f| format!(" ({f})")).unwrap_or_default();
        let algorithm_name = algorithm.name();
        match tokio::task::spawn_blocking(move || crate::checksum::hash_file(&part, algorithm)).await {
            Ok(Ok(got)) if got == expected.value => {
                *f.progress.verified.lock().unwrap() = Some(text_with("checksum.matchesFrom", &[("name", algorithm_name), ("from", &from)]));
            }
            Ok(Ok(_)) => {
                save();
                return Outcome::Failed(text_with("checksum.failedFrom", &[("name", algorithm_name), ("from", &from)]));
            }
            _ => return Outcome::Failed(text("checksum.cantReadForCheck")),
        }
    }
    #[cfg(windows)]
    sparse::clear(f.file);
    let part = part_path(&dest);
    let named = tokio::task::spawn_blocking(move || name_finished(&part, &dest, rename_no_replace, RENAME_WAITS))
        .await
        .unwrap_or_else(|e| Err(std::io::Error::other(e.to_string())));
    match named {
        Ok(dest) => {
            // S12: the server's date for the file, when it gives one.
            if let Some(secs) = f.server_date
                && let Ok(file) = std::fs::OpenOptions::new().write(true).open(&dest)
            {
                let _ = file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(secs));
            }
            if let Some(path) = f.state_file {
                let _ = std::fs::remove_file(path);
            }
            Outcome::Finished(dest)
        }
        Err(e) => Outcome::Failed(text_with("error.cantRename", &[("error", &e.to_string())])),
    }
}

/// One connection: picks a source, works on a range until it is done, then takes another, until nothing is left.
async fn connection(job: Arc<Job>, id: usize, first: Option<(usize, reqwest::Response)>) {
    work(&job, id, first).await;
    job.conns[id].refused_by.store(usize::MAX, Ordering::SeqCst);
    job.release(id);
    job.conns[id].running.store(false, Ordering::SeqCst);
    job.changed.notify_waiters();
}

async fn work(job: &Arc<Job>, id: usize, mut first: Option<(usize, reqwest::Response)>) {
    let job = job.clone();
    let mut avoid: Option<usize> = None;
    loop {
        if job.is_stopped() || id >= job.allowed() {
            break;
        }
        let (src, (mut response, early)) = match first.take() {
            Some((src, r)) => (src, (r, Vec::new())),
            None => {
                if job.segs.lock().unwrap().owned_by(id).is_none() && job.segs.lock().unwrap().take(id).is_none() {
                    break;
                }
                job.conns[id].phase.store(CONNECTING, Ordering::SeqCst);
                let toward = job.conns[id].toward.load(Ordering::SeqCst);
                let src = match job.pick(avoid, toward) {
                    Pick::Use(src) => {
                        job.conns[id].refused_by.store(usize::MAX, Ordering::SeqCst);
                        src
                    }
                    Pick::Wait => {
                        job.conns[id].phase.store(WAITING, Ordering::SeqCst);
                        job.release(id);
                        job.wait_for_change().await;
                        continue;
                    }
                    Pick::NoneLeft => {
                        job.fail_no_sources();
                        break;
                    }
                };
                match job.open(id, src).await {
                    Ok(r) => (src, r),
                    Err(p) => {
                        job.unuse(src);
                        if !job.handle(id, src, p, &mut avoid).await {
                            break;
                        }
                        continue;
                    }
                }
            }
        };
        let stat = &job.conns[id];
        stat.join(src);
        stat.phase.store(DOWNLOADING, Ordering::SeqCst);
        let now = job.progress.active.fetch_add(1, Ordering::SeqCst) + 1;
        job.progress.peak.fetch_max(now, Ordering::SeqCst);
        let result = job.stream(id, src, &mut response, early).await;
        stat.phase.store(IDLE, Ordering::SeqCst);
        job.progress.active.fetch_sub(1, Ordering::SeqCst);
        // Only now let the connection go: it stops counting before the server can see it close and take another.
        drop(response);
        stat.source.store(usize::MAX, Ordering::SeqCst);
        job.unuse(src);
        match result {
            Ok(()) => {
                avoid = None;
                job.conns[id].toward.store(usize::MAX, Ordering::SeqCst);
                job.conns[id].let_down.store(false, Ordering::SeqCst);
                let source = job.source(src);
                let settled = source.slow_since.lock().unwrap().is_none_or(|t| t.elapsed() >= job.tuning.slow_after);
                if source.status() == SourceStatus::Slow && settled {
                    source.set_status(SourceStatus::Working);
                }
                if job.sequential {
                    break;
                }
            }
            Err(p) => {
                if !job.handle(id, src, p, &mut avoid).await {
                    break;
                }
            }
        }
    }
    job.release(id);
    job.changed.notify_waiters();
}

impl Job {
    #[allow(clippy::too_many_arguments)]
    fn new(
        client: &reqwest::Client,
        req: &Request,
        tuning: Tuning,
        state: ResumeState,
        sources: Vec<SavedSource>,
        file: File,
        segs: Segments,
        progress: Arc<Progress>,
        control: &Control,
        sequential: bool,
        max_conns: usize,
    ) -> Arc<Job> {
        let (stop_tx, _) = watch::channel(RUN);
        let stop = merged_stop(control.stop.subscribe(), &stop_tx);
        let allowed = if sequential { 1 } else { max_conns.clamp(1, MAX_CONNECTIONS) };
        progress.allowed.store(allowed, Ordering::SeqCst);
        let auto = !sequential && tuning.speed_up_every.is_some();
        let using = if auto { allowed.min(SPEED_UP_FROM) } else { allowed };
        progress.using.store(using, Ordering::SeqCst);
        // Without auto speed-up, the ceiling alone says how many.
        let held = if auto { using } else { MAX_CONNECTIONS };
        let speed_up = match (auto, using < allowed) {
            (false, _) => SPEED_UP_OFF,
            (true, true) => SPEED_UP_ADDING,
            (true, false) => SPEED_UP_DONE,
        };
        progress.speed_up.store(speed_up, Ordering::SeqCst);
        let built: Vec<Arc<Source>> = sources.into_iter().filter_map(Source::new).collect();
        let sources_hosts: Vec<String> = built.iter().map(|s| s.host.clone()).collect();
        let tuning_wait = tuning.refusal_wait;
        Arc::new(Job {
            allowed: AtomicUsize::new(allowed),
            using: AtomicUsize::new(held),
            taken: AtomicU64::new(0),
            held: AtomicU64::new(0),
            speed_up: Mutex::new(SpeedUp { on: auto, adding: using < allowed, limited: false, warm: false, since: tokio::time::Instant::now(), seen: 0, got: 0, seen_held: 0, held: 0, before: 0, added: false, low: false, most: 0, joining: None }),
            extra: Mutex::new(Vec::new()),
            client: client.clone(),
            tuning,
            retries: req.retries,
            per_server: req.connections_per_server.clamp(1, 32) as usize,
            limits: req.limits.clone(),
            look_for_checksum_files: req.look_for_checksum_files,
            keep_server_date: req.keep_server_date,
            learned: req.learned.clone(),
            vault: req.vault.clone(),
            dress: req.dress.clone(),
            proxy: req.proxy.clone(),
            sequential,
            state,
            state_file: req.state_file.clone(),
            file,
            segs: Mutex::new(segs),
            sources: RwLock::new(built),
            // Limits learned by earlier downloads apply from the start; past the wait, one more is tried as usual.
            hosts: Mutex::new(
                sources_hosts
                    .iter()
                    .filter_map(|h| req.learned.get(h).map(|c| (h.clone(), HostLimit { cap: c as usize, until: Instant::now() + tuning_wait })))
                    .collect(),
            ),
            pick_lock: Mutex::new(()),
            refusal_gate: tokio::sync::Mutex::new(()),
            conns: (0..MAX_CONNECTIONS).map(|_| ConnStat::new()).collect(),
            limit_rates: Mutex::new(req.limits.iter().map(|l| l.rate()).collect()),
            progress,
            changed: Notify::new(),
            inbox: control.inbox.clone(),
            last_reason: Mutex::new(None),
            last_may_pass: AtomicBool::new(false),
            space_checked: Mutex::new(Instant::now()),
            fatal: Mutex::new(None),
            stop,
            stop_tx,
        })
    }

    fn source(&self, idx: usize) -> Arc<Source> {
        self.sources.read().unwrap()[idx].clone()
    }

    /// Saves the resume state, after making sure every byte it counts is on disk.
    fn save(&self) {
        let Some(path) = &self.state_file else { return };
        let segments = self.segs.lock().unwrap().all().to_vec();
        let _ = self.file.sync_data();
        let mut state = self.state.clone();
        state.segments = if state.resumable { segments } else { Vec::new() };
        state.sources = self.sources.read().unwrap().iter().filter(|s| !s.removed.load(Ordering::SeqCst)).map(|s| s.saved()).collect();
        let _ = state.save(path);
    }

    /// The connections it uses now: the ceiling, or fewer while auto speed-up holds it below.
    fn allowed(&self) -> usize {
        self.allowed.load(Ordering::SeqCst).min(self.using.load(Ordering::SeqCst))
    }

    /// Uses `n` connections from now: starts the ones missing; extra ones finish their write, hand their range back
    /// and close.
    fn use_connections(self: &Arc<Self>, n: usize) {
        self.using.store(n, Ordering::SeqCst);
        self.progress.using.store(n, Ordering::SeqCst);
        for id in 0..self.allowed() {
            if !self.conns[id].running.swap(true, Ordering::SeqCst) {
                let task = tokio::spawn(connection(self.clone(), id, None));
                self.extra.lock().unwrap().push(task);
            }
        }
        self.changed.notify_waiters();
    }

    /// Auto speed-up (§8), each tick, with how many connections are receiving now: every
    /// `speed_up_every`, adds one while the last one added made it at least a tenth faster; one that didn't is closed
    /// and adding stops, until the speed stays a quarter lower for two periods. Never past the ceiling, and none added while one in use
    /// received nothing all period (a server turning more away, or no ranges left for them).
    fn speed_up(self: &Arc<Self>, receiving: usize) {
        let Some(every) = self.tuning.speed_up_every else { return };
        let mut s = self.speed_up.lock().unwrap();
        if !s.on {
            return;
        }
        let taken = self.taken.load(Ordering::SeqCst);
        let got = taken - std::mem::replace(&mut s.seen, taken);
        let held = self.held.load(Ordering::SeqCst);
        let held = held - std::mem::replace(&mut s.seen_held, held);
        // Nothing coming in (connecting, or waiting on a server): nothing to measure.
        let now = tokio::time::Instant::now();
        if receiving == 0 {
            (s.since, s.got, s.held, s.most) = (now, 0, 0, 0);
            return;
        }
        if let Some(at) = s.joining {
            if receiving < self.using.load(Ordering::SeqCst) && now.duration_since(at) < every {
                (s.since, s.got, s.held, s.most) = (now, 0, 0, 0);
                return;
            }
            s.joining = None;
        }
        s.got += got;
        s.held += held;
        s.most = s.most.max(receiving);
        let took = now.duration_since(s.since);
        if took < every {
            return;
        }
        // Bytes a second over the time it really took: a tick that runs late under load would read as faster.
        let got = (std::mem::take(&mut s.got) as f64 / took.as_secs_f64()) as u64;
        let receiving = std::mem::take(&mut s.most);
        // The speed limits held it back: its connections waited on them a tenth of their time or more. More
        // connections only wait longer, and the speed's ups and downs under a limit would read as a gain.
        let limited = std::mem::take(&mut s.held) as f64 * 10.0 >= took.as_secs_f64() * 1e9 * receiving as f64;
        s.limited = limited;
        s.since = now;
        if !std::mem::replace(&mut s.warm, true) {
            return;
        }
        let using = self.using.load(Ordering::SeqCst);
        // Nothing to gain once what is left comes in within two periods.
        let worth = self.segs.lock().unwrap().left() as f64 > got as f64 * every.as_secs_f64() * 2.0;
        if std::mem::take(&mut s.added) && (limited || got * 10 < s.before * 11) {
            s.adding = false;
            self.use_connections(using - 1);
        } else if limited {
            // Nothing to add, and nothing to try again while the limit holds it: a lifted or raised limit starts over.
            (s.adding, s.low, s.before) = (false, false, got);
        } else if !s.adding && got * 4 >= s.before * 3 {
            // Holding: a faster line raises what it holds to.
            s.low = false;
            s.before = s.before.max(got);
        } else if !s.adding && !std::mem::replace(&mut s.low, true) {
            // A quarter lower once is a dip (connections between ranges): only a second period in a row counts.
        } else {
            s.low = false;
            s.before = got;
            s.adding = using < self.allowed.load(Ordering::SeqCst) && receiving >= using && worth;
            if s.adding {
                s.added = true;
                s.joining = Some(now);
                self.use_connections(using + 1);
            }
        }
        self.progress.speed_up.store(
            match (s.adding, s.limited) {
                (true, _) => SPEED_UP_ADDING,
                (false, true) => SPEED_UP_LIMITED,
                (false, false) => SPEED_UP_DONE,
            },
            Ordering::SeqCst,
        );
    }

    /// A speed limit changed: what auto speed-up found under the old one says nothing now, so it starts over (§8),
    /// with a warm-up first. One added and not yet judged is closed: it would be judged against the old speed.
    fn speed_up_again(self: &Arc<Self>) {
        let mut s = self.speed_up.lock().unwrap();
        if !s.on {
            return;
        }
        let mut using = self.using.load(Ordering::SeqCst);
        if std::mem::take(&mut s.added) {
            using -= 1;
            self.use_connections(using);
        }
        let now = tokio::time::Instant::now();
        (s.warm, s.low, s.limited, s.before, s.joining) = (false, false, false, 0, None);
        (s.since, s.got, s.held, s.most) = (now, 0, 0, 0);
        s.adding = using < self.allowed.load(Ordering::SeqCst);
        self.progress.speed_up.store(if s.adding { SPEED_UP_ADDING } else { SPEED_UP_DONE }, Ordering::SeqCst);
    }

    fn is_stopped(&self) -> bool {
        *self.stop.borrow() != RUN
    }

    fn release(&self, id: usize) {
        let mut segs = self.segs.lock().unwrap();
        if let Some(idx) = segs.owned_by(id) {
            segs.release(idx);
        }
    }

    fn unuse(&self, src: usize) {
        self.source(src).active.fetch_sub(1, Ordering::SeqCst);
        self.changed.notify_waiters();
    }

    fn fail(&self, msg: String) {
        self.fatal.lock().unwrap().get_or_insert(msg);
        let _ = self.stop_tx.send(ABORT);
    }

    fn fail_no_sources(&self) {
        let count = self.sources.read().unwrap().len();
        let reason = self.last_reason.lock().unwrap().clone().unwrap_or_else(|| text("error.noSourceWorking"));
        self.progress.may_pass.store(self.last_may_pass.load(Ordering::SeqCst), Ordering::SeqCst);
        self.fail(failure_text(count, &reason));
    }

    /// Marks a source as never to be used again in this run, remembering why.
    fn note_login(&self, url: &reqwest::Url, status: StatusCode) {
        if status == StatusCode::UNAUTHORIZED {
            *self.progress.needs_login.lock().unwrap() = url.host_str().map(str::to_string);
        }
    }

    fn kill(&self, src: usize, status: SourceStatus) {
        // The download's failure message gives the plain reason ("404 Not Found"), not the Mirrors tab's text.
        let reason = match &status {
            SourceStatus::Failed(reason) => reason.clone(),
            SourceStatus::FileChanged => text("error.fileChangedOnServer"),
            other => other.text(),
        };
        *self.last_reason.lock().unwrap() = Some(reason);
        self.last_may_pass.store(false, Ordering::SeqCst);
        self.source(src).set_status(status);
        self.changed.notify_waiters();
    }

    /// `kill` for a failure that may pass (§11.2): the network, or a busy server.
    fn kill_passing(&self, src: usize, msg: String) {
        let passes = reason_may_pass(&msg);
        self.kill(src, SourceStatus::Failed(msg));
        self.last_may_pass.store(passes, Ordering::SeqCst);
    }

    /// Chooses a source for a new connection: a working, enabled one whose host has room, with the fewest
    /// connections on its host (counting those on their way there), then the best speed. Slow sources and `avoid` come
    /// last; `toward`, the finished source a slow connection was handed off for, comes before the other working ones.
    fn pick(&self, avoid: Option<usize>, toward: usize) -> Pick {
        let _guard = self.pick_lock.lock().unwrap();
        let sources = self.sources.read().unwrap();
        let now = Instant::now();
        let mut per_host: HashMap<&str, usize> = HashMap::new();
        for s in sources.iter() {
            *per_host.entry(s.host.as_str()).or_default() += s.active.load(Ordering::SeqCst);
        }
        // Connections asked to go that haven't left yet are on their way to where they were sent: they count there
        // too, so one handed off in the same tick for another reason doesn't open on the same source.
        let mut coming = per_host.clone();
        for c in self.conns.iter() {
            let (from, to) = (c.source.load(Ordering::SeqCst), c.toward.load(Ordering::SeqCst));
            if c.handoff.load(Ordering::SeqCst) && from < sources.len() && to < sources.len() {
                coming.entry(sources[from].host.as_str()).and_modify(|n| *n = n.saturating_sub(1));
                coming.entry(sources[to].host.as_str()).and_modify(|n| *n += 1);
            }
        }
        let share = self.share(&sources);
        let mut hosts = self.hosts.lock().unwrap();
        let mut alive = false;
        type Key = (bool, bool, bool, usize, std::cmp::Reverse<u64>);
        let mut best: Option<(usize, Key)> = None;
        for (i, s) in sources.iter().enumerate() {
            let status = s.status();
            if !s.enabled.load(Ordering::SeqCst) || status.is_dead() {
                continue;
            }
            alive = true;
            if status == SourceStatus::Checking {
                continue;
            }
            let on_host = per_host[s.host.as_str()].max(coming[s.host.as_str()]);
            if !self.has_room(s, s.active.load(Ordering::SeqCst), on_host, share, &hosts, now) {
                continue;
            }
            // A source marked Slow comes last, after the one just left (it may have turned this connection away
            // and taken it back after its wait): back on a slow one, it would only be handed off again.
            let key = (status == SourceStatus::Slow, Some(i) == avoid, i != toward, on_host, std::cmp::Reverse(s.speed.load(Ordering::SeqCst)));
            if best.as_ref().is_none_or(|(_, k)| key < *k) {
                best = Some((i, key));
            }
        }
        match best {
            Some((i, _)) => {
                let s = &sources[i];
                // Past a refusal's wait, this connection is the one more that gets tried.
                if let Some(limit) = hosts.get_mut(&s.host)
                    && per_host[s.host.as_str()] >= limit.cap
                {
                    limit.cap += 1;
                    limit.until = now + self.tuning.refusal_wait;
                }
                s.active.fetch_add(1, Ordering::SeqCst);
                Pick::Use(i)
            }
            None if alive => Pick::Wait,
            None => Pick::NoneLeft,
        }
    }

    /// While mirrors are still being checked, no source takes more than its fair share, so the connections left over
    /// go to the mirrors once they are confirmed instead of all piling onto the first link.
    fn share(&self, sources: &[Arc<Source>]) -> usize {
        let live = sources.iter().filter(|s| s.enabled.load(Ordering::SeqCst) && !s.status().is_dead()).count();
        let checking = sources.iter().any(|s| s.enabled.load(Ordering::SeqCst) && s.status() == SourceStatus::Checking);
        if checking && !self.sequential { self.allowed().div_ceil(live.max(1)) } else { usize::MAX }
    }

    /// Whether a new connection may go to `s` now, with `active` connections of its own and `on_host` on its server:
    /// not while it waits for a retry, nor past its share, the connections per server or the limit a refusing server
    /// set.
    fn has_room(&self, s: &Source, active: usize, on_host: usize, share: usize, hosts: &HashMap<String, HostLimit>, now: Instant) -> bool {
        s.retry_at.lock().unwrap().is_none_or(|t| t <= now)
            && active < share
            && on_host < self.per_server
            && hosts.get(&s.host).is_none_or(|limit| on_host < limit.cap || now >= limit.until)
    }

    /// After a refusal: no more connections to the host than are receiving data now, until `wait` is over.
    fn limit_host(&self, host: &str, wait: Duration) {
        let sources = self.sources.read().unwrap();
        let accepted = self
            .conns
            .iter()
            .filter_map(|c| sources.get(c.source.load(Ordering::SeqCst)))
            .filter(|s| s.host == host)
            .count()
            .max(1);
        let now = Instant::now();
        let mut hosts = self.hosts.lock().unwrap();
        // A wait still running (a longer Retry-After) is never cut short by a later, shorter one.
        let (cap, until) = match hosts.get(host) {
            Some(limit) if limit.until > now => (limit.cap.min(accepted), limit.until.max(now + wait)),
            _ => (accepted, now + wait),
        };
        hosts.insert(host.to_string(), HostLimit { cap, until });
        self.learned.learn(host, cap as u32);
    }

    async fn wait_for_change(&self) {
        let mut stop = self.stop.clone();
        tokio::select! {
            _ = self.changed.notified() => {}
            _ = tokio::time::sleep(self.tuning.tick) => {}
            _ = stopped_ref(&mut stop) => {}
        }
    }

    /// Deals with a problem; returns whether the connection should keep going.
    async fn handle(&self, id: usize, src: usize, problem: Problem, avoid: &mut Option<usize>) -> bool {
        let source = self.source(src);
        if !matches!(problem, Problem::Stopped) {
            self.release(id);
        }
        // Only a source whose connections ran out of ranges is something to compare slow ones with: what one that
        // drops, refuses or stalls gave before says nothing about a connection moved to it now.
        if !matches!(problem, Problem::Stopped | Problem::Moved | Problem::Slow) {
            source.each.store(0, Ordering::SeqCst);
            // The finished source it was sent to for what that one gave turns it away or fails it: the others
            // come first now, or one that goes on refusing would be asked again and again.
            if self.conns[id].toward.load(Ordering::SeqCst) == src {
                self.conns[id].toward.store(usize::MAX, Ordering::SeqCst);
                *avoid = Some(src);
            }
        }
        // Moved to even the sources out: the finished one it was sent to doesn't come first any more, or it would go
        // straight back there, and be moved again every tick.
        if matches!(problem, Problem::Moved) {
            self.conns[id].toward.store(usize::MAX, Ordering::SeqCst);
            self.conns[id].let_down.store(false, Ordering::SeqCst);
        }
        match problem {
            Problem::Stopped => false,
            Problem::Stalled | Problem::Moved => true,
            Problem::Slow => {
                if source.mark_slow() {
                    *source.slow_since.lock().unwrap() = Some(Instant::now());
                }
                self.publish_sources();
                *avoid = Some(src);
                true
            }
            Problem::Refused(asked) => {
                // The server's Retry-After when it gives one, else the usual wait.
                let wait = asked.unwrap_or(self.tuning.refusal_wait);
                // Keep the connections the host accepted (those receiving data now); one more is tried after the wait.
                self.limit_host(&source.host, wait);
                // A refused connection waits its turn, so a busy server sees at most one new try per wait. It stops
                // waiting once every byte is in: the others may finish long before the wait is over.
                self.conns[id].refused_by.store(src, Ordering::SeqCst);
                let _gate = self.refusal_gate.lock().await;
                let until = Instant::now() + wait;
                loop {
                    if self.segs.lock().unwrap().is_complete() {
                        return false;
                    }
                    let left = until.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return true;
                    }
                    if !sleep_unless_stopped(left.min(Duration::from_millis(250)), &self.stop).await {
                        return false;
                    }
                }
            }
            Problem::FileChanged => {
                self.kill(src, SourceStatus::FileChanged);
                true
            }
            Problem::Permanent(msg) => {
                if is_login_needed(&msg) {
                    self.note_login(&self.source(src).url, StatusCode::UNAUTHORIZED);
                }
                self.kill(src, SourceStatus::Failed(msg));
                true
            }
            Problem::Transient(msg) => {
                // Connections to one source that drop together (a server restart, a file being replaced) are one
                // failure: while the source waits for its retry, more drops don't count again.
                let mut retry_at = source.retry_at.lock().unwrap();
                if retry_at.is_some_and(|t| t > Instant::now()) {
                    return true;
                }
                let failures = source.failures.fetch_add(1, Ordering::SeqCst) + 1;
                if failures > self.retries {
                    self.kill_passing(src, msg);
                } else {
                    self.last_may_pass.store(reason_may_pass(&msg), Ordering::SeqCst);
                    *self.last_reason.lock().unwrap() = Some(msg);
                    let delay = retry_delay(&self.tuning, failures as usize - 1);
                    *retry_at = Some(Instant::now() + delay);
                }
                true
            }
        }
    }

    /// Opens a request on `src` for the rest of the range this connection owns.
    async fn open(&self, id: usize, src: usize) -> Result<(reqwest::Response, Vec<u8>), Problem> {
        let source = self.source(src);
        let (start, end, written_from) = if self.sequential {
            // Without ranges a failed download starts over.
            let mut segs = self.segs.lock().unwrap();
            *segs = Segments::new(u64::MAX, u64::MAX);
            segs.take(id);
            self.progress.downloaded.store(0, Ordering::SeqCst);
            (0, u64::MAX, 0)
        } else {
            let segs = self.segs.lock().unwrap();
            let s = segs.get(segs.owned_by(id).ok_or(Problem::Stopped)?);
            (s.pos, s.end, s.start)
        };
        // Overlap check (§10): a server without validators can't say the file changed, so the range starts a little
        // before the bytes this connection's range already holds, and those are compared first.
        let overlap = if self.sequential || source.validator.lock().unwrap().is_some() { 0 } else { OVERLAP.min(start - written_from) };
        let from = start - overlap;
        let validator = if self.sequential { None } else { source.validator.lock().unwrap().clone() };
        let build = |c: &reqwest::Client| {
            let mut req = signed_as(c.get(source.url.clone()), &source.url, &self.vault, self.dress.as_ref()).header(ACCEPT_ENCODING, "identity");
            if !self.sequential {
                req = req.header(RANGE, format!("bytes={from}-{}", end - 1));
                if let Some(v) = &validator {
                    req = req.header(IF_RANGE, v);
                }
            }
            req
        };
        let mut stop = self.stop.clone();
        let response = tokio::select! {
            r = tokio::time::timeout(self.tuning.first_answer_timeout, http::send_via(&self.client, &self.proxy, &source.url, build)) => match r {
                Ok(r) => r.map_err(|e| Problem::Transient(error_text(&e)))?,
                Err(_) => return Err(Problem::Transient(text("error.noAnswer"))),
            },
            _ = stopped_ref(&mut stop) => return Err(Problem::Stopped),
        };
        let status = response.status();
        if self.sequential {
            return if status.is_success() { Ok((response, Vec::new())) } else { Err(response_problem(&response)) };
        }
        match status {
            StatusCode::PARTIAL_CONTENT if http::content_range_start(response.headers()) == Some(from) => {
                self.compare_overlap(response, from, overlap).await
            }
            StatusCode::PARTIAL_CONTENT => Err(Problem::Transient(text("error.wrongRange"))),
            // A full answer to a range request with If-Range: the file is no longer the same.
            StatusCode::OK => Err(Problem::FileChanged),
            // The range was there when the download began: the file is shorter now.
            StatusCode::RANGE_NOT_SATISFIABLE => Err(Problem::FileChanged),
            _ => Err(response_problem(&response)),
        }
    }

    /// Reads the first `overlap` bytes of the answer and compares them with the file at `from`: a difference means
    /// the file changed on the server. Returns the answer with the bytes read past the overlap.
    async fn compare_overlap(&self, mut response: reqwest::Response, from: u64, overlap: u64) -> Result<(reqwest::Response, Vec<u8>), Problem> {
        let mut got: Vec<u8> = Vec::new();
        while (got.len() as u64) < overlap {
            let mut stop = self.stop.clone();
            let next = tokio::select! {
                r = tokio::time::timeout(self.tuning.stall_timeout, response.chunk()) => r,
                _ = stopped_ref(&mut stop) => return Err(Problem::Stopped),
            };
            match next {
                Err(_) => return Err(Problem::Stalled),
                Ok(Err(e)) => return Err(Problem::Transient(error_text(&e))),
                Ok(Ok(None)) => return Err(Problem::Transient(text("error.closedEarly"))),
                Ok(Ok(Some(bytes))) => got.extend_from_slice(&bytes),
            }
        }
        if overlap > 0 {
            let mut have = vec![0u8; overlap as usize];
            read_at(&self.file, &mut have, from).map_err(|e| Problem::Permanent(text_with("error.cantRead", &[("error", &e.to_string())])))?;
            if have != got[..overlap as usize] {
                return Err(Problem::FileChanged);
            }
        }
        Ok((response, got.split_off(overlap as usize)))
    }

    /// Reads a response into the file until the connection's range is done; `early` holds bytes already read from it.
    async fn stream(&self, id: usize, src: usize, response: &mut reqwest::Response, early: Vec<u8>) -> Result<(), Problem> {
        let source = self.source(src);
        let stat = &self.conns[id];
        stat.received.fetch_add(early.len() as u64, Ordering::SeqCst);
        let mut buf: Vec<u8> = Vec::with_capacity(self.tuning.write_buffer.max(early.len()));
        buf.extend_from_slice(&early);
        // Written at least once a tick, so the downloaded amount moves while a speed limit makes a buffer fill slowly.
        let mut flushed = Instant::now();
        let mut stop = self.stop.clone();
        let mut heard = Instant::now();
        loop {
            // Looked at every tick while nothing arrives too: one asked to leave that receives nothing (a server that
            // fell silent) leaves then, not at the stall timeout, and its range and its place go to another.
            let next = {
                let chunk = response.chunk();
                tokio::pin!(chunk);
                loop {
                    let wait = self.tuning.stall_timeout.saturating_sub(heard.elapsed());
                    tokio::select! {
                        r = &mut chunk => break Ok(r),
                        _ = stopped_ref(&mut stop) => break Err(Problem::Stopped),
                        _ = tokio::time::sleep(wait.min(self.tuning.tick)) => {
                            if heard.elapsed() >= self.tuning.stall_timeout {
                                break Err(Problem::Stalled);
                            }
                            if let Some(p) = self.asked_to_leave(id, &source) {
                                break Err(p);
                            }
                        }
                    }
                }
            };
            match next {
                Err(p) => {
                    self.flush(id, &source, &mut buf)?;
                    return Err(p);
                }
                Ok(Err(e)) => {
                    self.flush(id, &source, &mut buf)?;
                    return Err(Problem::Transient(error_text(&e)));
                }
                Ok(Ok(None)) => {
                    let done = self.flush(id, &source, &mut buf)?;
                    return if done || self.sequential {
                        Ok(())
                    } else {
                        Err(Problem::Transient(text("error.closedEarly")))
                    };
                }
                Ok(Ok(Some(bytes))) => {
                    heard = Instant::now();
                    stat.received.fetch_add(bytes.len() as u64, Ordering::SeqCst);
                    buf.extend_from_slice(&bytes);
                    if !self.limits.is_empty() {
                        self.wait_on_limits(id, &source, bytes.len(), &mut buf, &mut stop).await?;
                    }
                    self.taken.fetch_add(bytes.len() as u64, Ordering::SeqCst);
                    let (pos, end) = self.position(id).ok_or(Problem::Stopped)?;
                    if buf.len() >= self.tuning.write_buffer
                        || pos + buf.len() as u64 >= end
                        || flushed.elapsed() >= self.tuning.tick
                    {
                        flushed = Instant::now();
                        if self.flush(id, &source, &mut buf)? {
                            return Ok(());
                        }
                    }
                    if let Some(p) = self.asked_to_leave(id, &source) {
                        self.flush(id, &source, &mut buf)?;
                        return Err(p);
                    }
                }
            }
        }
    }

    /// Whether connection `id` on `source` is to leave it: handed off as slow, or moved (its source turned off, evening
    /// out the sources, or fewer connections in use).
    fn asked_to_leave(&self, id: usize, source: &Source) -> Option<Problem> {
        let stat = &self.conns[id];
        if self.sequential {
            None
        } else if stat.handoff.load(Ordering::SeqCst) {
            Some(Problem::Slow)
        } else if !source.enabled.load(Ordering::SeqCst) || stat.moving.load(Ordering::SeqCst) || id >= self.allowed() {
            Some(Problem::Moved)
        } else {
            None
        }
    }

    fn position(&self, id: usize) -> Option<(u64, u64)> {
        let segs = self.segs.lock().unwrap();
        let s = segs.get(segs.owned_by(id)?);
        Some((s.pos, s.end))
    }

    /// Pays a received chunk of `bytes` to the speed limits and waits until they let it through. Woken early when a
    /// limit is lifted or raised (crate::limit::pay). A low limit's wait can last minutes, so one asked to leave
    /// (closed by auto speed-up, moved) leaves within a tick, its buffer written. The time waited is added to `held`
    /// at each tick of the wait and when it ends, however it ends: at 5 KB/s one chunk's wait outlasts auto speed-up's
    /// period, and counted only at its end, the periods in between read as not held (bugs.md, 2026-12-12).
    async fn wait_on_limits(
        &self,
        id: usize,
        source: &Source,
        bytes: usize,
        buf: &mut Vec<u8>,
        stop: &mut watch::Receiver<u8>,
    ) -> Result<(), Problem> {
        let pay = crate::limit::pay(&self.limits, bytes);
        tokio::pin!(pay);
        let mut counted = tokio::time::Instant::now();
        let count = |counted: &mut tokio::time::Instant| {
            let now = tokio::time::Instant::now();
            self.held.fetch_add(now.duration_since(*counted).as_nanos() as u64, Ordering::SeqCst);
            *counted = now;
        };
        loop {
            tokio::select! {
                _ = &mut pay => {
                    count(&mut counted);
                    return Ok(());
                }
                _ = stopped_ref(stop) => {
                    count(&mut counted);
                    self.flush(id, source, buf)?;
                    return Err(Problem::Stopped);
                }
                _ = tokio::time::sleep(self.tuning.tick) => {
                    count(&mut counted);
                    if let Some(p) = self.asked_to_leave(id, source) {
                        self.taken.fetch_add(bytes as u64, Ordering::SeqCst);
                        self.flush(id, source, buf)?;
                        return Err(p);
                    }
                }
            }
        }
    }

    /// Writes the buffer at the connection's position, never past its range's end (which another connection may
    /// have moved), and returns whether the range is done.
    fn flush(&self, id: usize, source: &Source, buf: &mut Vec<u8>) -> Result<bool, Problem> {
        let mut segs = self.segs.lock().unwrap();
        let Some(idx) = segs.owned_by(id) else {
            buf.clear();
            return Ok(true);
        };
        let s = segs.get(idx);
        let n = (buf.len() as u64).min(s.remaining()) as usize;
        if n > 0 {
            write_at(&self.file, &buf[..n], s.pos).map_err(|e| Problem::Permanent(text_with("error.cantWrite", &[("error", &e.to_string())])))?;
            segs.advance(idx, n as u64);
            self.progress.downloaded.fetch_add(n as u64, Ordering::SeqCst);
            source.bytes.fetch_add(n as u64, Ordering::SeqCst);
            source.failures.store(0, Ordering::SeqCst);
            self.conns[id].bytes.fetch_add(n as u64, Ordering::SeqCst);
        }
        buf.clear();
        let done = segs.get(idx).remaining() == 0;
        if done {
            segs.release(idx);
        }
        Ok(done)
    }

    /// Checks a source before it gets connections (§7.2), unless it is already checked or dead.
    fn spawn_check_if_needed(self: &Arc<Self>, idx: usize) {
        let source = self.source(idx);
        if source.status() != SourceStatus::Checking || !source.enabled.load(Ordering::SeqCst) {
            return;
        }
        let job = self.clone();
        tokio::spawn(async move { job.check(idx).await });
    }

    async fn check(&self, idx: usize) {
        let source = self.source(idx);
        let mut attempt = 0usize;
        loop {
            let build = |c: &reqwest::Client| {
                signed_as(c.get(source.url.clone()), &source.url, &self.vault, self.dress.as_ref()).header(RANGE, "bytes=0-0").header(ACCEPT_ENCODING, "identity")
            };
            let mut stop = self.stop.clone();
            let result = tokio::select! {
                r = tokio::time::timeout(self.tuning.first_answer_timeout, http::send_via(&self.client, &self.proxy, &source.url, build)) => {
                    r.map_err(|_| text("error.noAnswer")).and_then(|r| r.map_err(|e| error_text(&e)))
                }
                _ = stopped_ref(&mut stop) => return,
            };
            let problem = match result {
                Ok(r) if r.status() == StatusCode::PARTIAL_CONTENT || (r.status().is_success() && self.sequential) => {
                    let total = if r.status() == StatusCode::PARTIAL_CONTENT {
                        http::content_range_total(r.headers())
                    } else {
                        r.content_length()
                    };
                    if self.state.size.is_some() && total != self.state.size {
                        self.kill(idx, SourceStatus::DifferentFile);
                    } else {
                        *source.validator.lock().unwrap() = http::validator(r.headers());
                        source.set_status(SourceStatus::Working);
                        self.changed.notify_waiters();
                    }
                    return;
                }
                Ok(r) if r.status().is_success() => {
                    self.kill(idx, SourceStatus::NoResumeSupport);
                    return;
                }
                Ok(r) => {
                    self.note_login(&source.url, r.status());
                    response_problem(&r)
                }
                Err(e) => Problem::Transient(e),
            };
            // A refusing server's own wait, when it gives one.
            let wait = match problem {
                Problem::Refused(Some(wait)) => wait,
                _ => retry_delay(&self.tuning, attempt),
            };
            match problem {
                Problem::Transient(msg) if attempt >= self.retries as usize => {
                    self.kill_passing(idx, msg);
                    return;
                }
                Problem::Permanent(msg) => {
                    self.kill(idx, SourceStatus::Failed(msg));
                    return;
                }
                _ => {}
            }
            if !sleep_unless_stopped(wait, &self.stop).await {
                return;
            }
            attempt += 1;
        }
    }

    /// Whether another source could take over from a slow connection of `src`. The first one of a source that is
    /// still Working may always go (it marks it Slow). Any other needs a place that is free now, after those already
    /// asked to go have taken theirs: otherwise it would just come back to the slow one.
    fn can_take_over(&self, src: usize) -> bool {
        let sources = self.sources.read().unwrap();
        let leaving: Vec<usize> = self
            .conns
            .iter()
            .filter(|c| c.handoff.load(Ordering::SeqCst))
            .map(|c| c.source.load(Ordering::SeqCst))
            .filter(|&s| s < sources.len())
            .collect();
        // A source with a connection leaving it as slow is about to be marked Slow: nothing to go to.
        let usable = |i: usize| {
            i != src && !leaving.contains(&i) && sources[i].enabled.load(Ordering::SeqCst) && sources[i].status() == SourceStatus::Working
        };
        if sources[src].status() == SourceStatus::Working && !leaving.contains(&src) {
            return (0..sources.len()).any(usable);
        }
        let mut active: Vec<usize> = sources.iter().map(|s| s.active.load(Ordering::SeqCst)).collect();
        let share = self.share(&sources);
        let now = Instant::now();
        let mut hosts = self.hosts.lock().unwrap().clone();
        // Past a refusal's wait, the one more place is for the connection the server turned away, while one waits.
        for c in self.conns.iter() {
            if let Some(s) = sources.get(c.refused_by.load(Ordering::SeqCst))
                && let Some(limit) = hosts.get_mut(&s.host)
            {
                limit.until = limit.until.max(now + self.tuning.refusal_wait);
            }
        }
        // Moves one connection off `from`, freeing its place, to where `pick` would take it.
        let mut place = |from: usize| {
            active[from] = active[from].saturating_sub(1);
            let on_host = |i: usize| (0..sources.len()).filter(|&j| sources[j].host == sources[i].host).map(|j| active[j]).sum::<usize>();
            let to = (0..sources.len())
                .filter(|&i| i != from && usable(i) && self.has_room(&sources[i], active[i], on_host(i), share, &hosts, now))
                .min_by_key(|&i| on_host(i));
            let Some(to) = to else {
                active[from] += 1;
                return false;
            };
            let there = on_host(to);
            if let Some(limit) = hosts.get_mut(&sources[to].host)
                && there >= limit.cap
            {
                limit.cap += 1;
                limit.until = now + self.tuning.refusal_wait;
            }
            active[to] += 1;
            true
        };
        for &from in &leaving {
            place(from);
        }
        place(src)
    }

    /// Runs every `tick`: handles commands, measures speeds, hands slow connections' ranges to faster sources.
    fn tick(self: &Arc<Self>) {
        // Every few seconds: stop before the disk is full (its file grows as it's written: holes take no space).
        {
            let mut at = self.space_checked.lock().unwrap();
            if at.elapsed() >= Duration::from_secs(5) {
                *at = Instant::now();
                drop(at);
                if let Some(msg) = self.state.dest.parent().and_then(crate::disk::nearly_full) {
                    self.fail(msg);
                    return;
                }
            }
        }
        let commands: Vec<Command> = std::mem::take(&mut *self.inbox.lock().unwrap());
        for command in commands {
            match command {
                Command::AddMirrors(urls) => {
                    for url in urls.iter().map(|u| u.trim()).filter(|u| !u.is_empty()) {
                        let idx = {
                            let mut sources = self.sources.write().unwrap();
                            if sources.iter().any(|s| same_link(&s.text, url)) {
                                continue;
                            }
                            let saved = SavedSource { url: url.to_string(), validator: None, enabled: true, status: SourceStatus::Checking };
                            let Some(source) = Source::new(saved) else { continue };
                            sources.push(source);
                            sources.len() - 1
                        };
                        self.spawn_check_if_needed(idx);
                    }
                }
                Command::Remove(url) => {
                    let sources = self.sources.read().unwrap();
                    if let Some(s) = sources.iter().skip(1).find(|s| same_link(&s.text, &url)) {
                        s.removed.store(true, Ordering::SeqCst);
                        s.enabled.store(false, Ordering::SeqCst);
                    }
                    drop(sources);
                    self.changed.notify_waiters();
                }
                Command::SetConnections(n) => {
                    if self.sequential {
                        continue;
                    }
                    // Set by hand: auto speed-up stops for this download.
                    self.speed_up.lock().unwrap().on = false;
                    self.progress.speed_up.store(SPEED_UP_OFF, Ordering::SeqCst);
                    self.allowed.store(n, Ordering::SeqCst);
                    self.progress.allowed.store(n, Ordering::SeqCst);
                    self.use_connections(n);
                }
                Command::Enable(url, on) => {
                    let sources = self.sources.read().unwrap();
                    let others_on = sources.iter().filter(|s| !same_link(&s.text, &url) && s.enabled.load(Ordering::SeqCst)).count();
                    if let Some(s) = sources.iter().find(|s| same_link(&s.text, &url))
                        && (on || others_on > 0)
                    {
                        s.enabled.store(on, Ordering::SeqCst);
                        if on && matches!(s.status(), SourceStatus::Failed(_)) {
                            s.failures.store(0, Ordering::SeqCst);
                            s.set_status(SourceStatus::Working);
                        }
                    }
                    drop(sources);
                    let count = self.sources.read().unwrap().len();
                    for i in 0..count {
                        self.spawn_check_if_needed(i);
                    }
                }
            }
        }

        let secs = self.tuning.tick.as_secs_f64().max(0.001);
        for s in self.sources.read().unwrap().iter() {
            let now = s.bytes.load(Ordering::SeqCst);
            let delta = now - s.last_bytes.swap(now, Ordering::SeqCst);
            let rate = (delta as f64 / secs) as u64;
            let old = s.speed.load(Ordering::SeqCst);
            s.speed.store(if old == 0 { rate } else { (old + rate) / 2 }, Ordering::SeqCst);
        }

        // Slow connections: under a quarter of the average for `slow_after`, when another source could take over.
        let limit_rates: Vec<Option<u64>> = self.limits.iter().map(|l| l.rate()).collect();
        if std::mem::replace(&mut *self.limit_rates.lock().unwrap(), limit_rates.clone()) != limit_rates {
            self.forget_figures();
            self.speed_up_again();
        }
        let mut rates = Vec::new();
        for (id, c) in self.conns.iter().enumerate() {
            // Bytes received this tick, not written: writes come in `write_buffer` pieces, so below about 2.5 MB/s
            // a connection writes nothing in most ticks, the average drops to 0 and no slow source was ever found.
            let got = c.received.load(Ordering::SeqCst);
            let delta = got - c.last_received.swap(got, Ordering::SeqCst);
            let rate = (delta as f64 / secs) as u64;
            let old = c.speed.load(Ordering::SeqCst);
            let idle = c.source.load(Ordering::SeqCst) == usize::MAX;
            c.speed.store(if idle { 0 } else if old == 0 { rate } else { (old * 2 + rate) / 3 }, Ordering::SeqCst);
            let src = c.source.load(Ordering::SeqCst);
            if src != usize::MAX {
                rates.push((id, src, delta, c.joined.swap(false, Ordering::SeqCst)));
            }
        }
        // Whether another source can take over is asked per connection below, so a second slow connection of a source
        // already marked Slow is handed off too (it kept its range at the slow source's speed otherwise). One that
        // only just started on its source isn't judged or counted yet.
        if !rates.is_empty() && !self.sequential {
            let judged = || rates.iter().filter(|r| !r.3);
            let average = judged().map(|r| r.2).sum::<u64>() / judged().count().max(1) as u64;
            // At a download's end the faster connections run out of ranges first, and the slow ones left would only
            // be compared with each other (a lone one with itself): a working source with none receiving any more
            // counts with what each of its connections got.
            let mut done: Vec<(usize, u64)> = Vec::new();
            for (i, s) in self.sources.read().unwrap().iter().enumerate() {
                let (count, sum) = judged().filter(|r| r.1 == i).fold((0, 0), |(n, sum), r| (n + 1, sum + r.2));
                if count > 0 {
                    let old = s.each.load(Ordering::SeqCst);
                    s.each.store(if old == 0 { sum / count } else { (old + sum / count) / 2 }, Ordering::SeqCst);
                } else if !rates.iter().any(|r| r.1 == i) && s.enabled.load(Ordering::SeqCst) && s.status() == SourceStatus::Working {
                    done.push((i, s.each.load(Ordering::SeqCst)));
                }
            }
            let finished = done.iter().map(|d| d.1).max().unwrap_or(0);
            let reference = average.max(finished);
            let needed = (self.tuning.slow_after.as_secs_f64() / secs).ceil() as u32;
            let mut stale = false;
            for &(id, src, delta, joined) in &rates {
                if joined {
                    continue;
                }
                let c = &self.conns[id];
                if delta * 4 < if stale { average } else { reference } {
                    let ticks = c.slow_ticks.fetch_add(1, Ordering::SeqCst) + 1;
                    if ticks < needed {
                        continue;
                    }
                    let on_the_figure = delta * 4 >= average;
                    // It went to a finished source for what that one had given, and gets no more there. Once, that may
                    // be this source's fault (it hangs, or throttles): another is tried. Twice, with bytes arriving,
                    // and the line itself is slower now: what the finished ones gave says nothing any more.
                    let let_down = on_the_figure && c.toward.load(Ordering::SeqCst) == src;
                    if let_down && delta > 0 && c.let_down.load(Ordering::SeqCst) {
                        c.toward.store(usize::MAX, Ordering::SeqCst);
                        c.slow_ticks.store(0, Ordering::SeqCst);
                        self.forget_figures();
                        stale = true;
                    } else if self.can_take_over(src) {
                        // Handed off against the connections receiving now, it starts over with the finished ones.
                        if let_down || !on_the_figure {
                            c.let_down.store(let_down, Ordering::SeqCst);
                        }
                        let toward = if on_the_figure { self.finished_for(id, src, &done, delta) } else { usize::MAX };
                        c.toward.store(toward, Ordering::SeqCst);
                        c.handoff.store(true, Ordering::SeqCst);
                    }
                } else {
                    c.slow_ticks.store(0, Ordering::SeqCst);
                    // The source it went to does well by it (the one it was sent to, or another it ended up on): should
                    // it slow later, that is judged afresh. One asked to go that hasn't left yet keeps where it was sent.
                    if !c.handoff.load(Ordering::SeqCst) {
                        c.toward.store(usize::MAX, Ordering::SeqCst);
                        c.let_down.store(false, Ordering::SeqCst);
                    }
                }
            }
        }
        if !self.sequential {
            self.speed_up(rates.len());
        }
        self.rebalance();
        self.publish_sources();
        self.changed.notify_waiters();
    }

    /// Where to send connection `id` of `src`, which got `delta` this tick, of the finished sources (`done`, each with
    /// what its connections got) whose figure shows it slow and isn't far behind the best: one with a place for it, with the fewest connections on
    /// it or sent to it, so several falling due at once spread out, then the fastest.
    fn finished_for(&self, id: usize, src: usize, done: &[(usize, u64)], delta: u64) -> usize {
        let sources = self.sources.read().unwrap();
        // Each source's connections once this one has left `src`, and the others asked to go have left theirs for
        // where they were sent.
        let mut active: Vec<usize> = sources.iter().map(|s| s.active.load(Ordering::SeqCst)).collect();
        active[src] = active[src].saturating_sub(1);
        let mut coming = vec![0; sources.len()];
        for (n, c) in self.conns.iter().enumerate() {
            let from = c.source.load(Ordering::SeqCst);
            if n == id || !c.handoff.load(Ordering::SeqCst) || from >= sources.len() {
                continue;
            }
            active[from] = active[from].saturating_sub(1);
            if let Some(there) = coming.get_mut(c.toward.load(Ordering::SeqCst)) {
                *there += 1;
            }
        }
        let settled = active.clone();
        for (n, more) in active.iter_mut().zip(&coming) {
            *n += more;
        }
        let share = self.share(&sources);
        let now = Instant::now();
        let hosts = self.hosts.lock().unwrap();
        let full = |i: usize| {
            let on_host = |of: &[usize]| (0..sources.len()).filter(|&j| sources[j].host == sources[i].host).map(|j| of[j]).sum::<usize>();
            let on = on_host(&active);
            // Past a refusal's wait the server takes one more than it has (or may have), so only one is sent there.
            let one_more_taken = hosts.get(&sources[i].host).is_some_and(|l| now >= l.until && on > l.cap.max(on_host(&settled)));
            !self.has_room(&sources[i], active[i], on, share, &hosts, now) || one_more_taken
        };
        // One far behind the best of them isn't spread to: it would look no good once the best is done again.
        let best = done.iter().map(|d| d.1).max().unwrap_or(0);
        done.iter()
            .filter(|d| delta * 4 < d.1 && d.1 * 4 >= best)
            .min_by_key(|d| (full(d.0), active[d.0], std::cmp::Reverse(d.1)))
            .map_or(usize::MAX, |d| d.0)
    }

    /// Forgets what each source's connections gave, and so which of them let a connection down.
    fn forget_figures(&self) {
        for c in self.conns.iter() {
            c.let_down.store(false, Ordering::SeqCst);
        }
        for s in self.sources.read().unwrap().iter() {
            s.each.store(0, Ordering::SeqCst);
        }
    }

    /// Moves one connection a tick from the busiest working source to the least busy one when they differ by two or
    /// more, so a mirror that joins mid-download (or comes back) gets its share.
    fn rebalance(&self) {
        if self.sequential {
            return;
        }
        let sources = self.sources.read().unwrap();
        let now = Instant::now();
        let hosts = self.hosts.lock().unwrap();
        let open = |s: &Source| {
            s.enabled.load(Ordering::SeqCst)
                && s.status() == SourceStatus::Working
                && s.retry_at.lock().unwrap().is_none_or(|t| t <= now)
                && hosts.get(&s.host).is_none_or(|l| l.until <= now)
        };
        let usable: Vec<usize> = (0..sources.len()).filter(|&i| open(&sources[i])).collect();
        let active = |i: usize| sources[i].active.load(Ordering::SeqCst);
        let (Some(&low), Some(&high)) = (usable.iter().min_by_key(|&&i| active(i)), usable.iter().max_by_key(|&&i| active(i)))
        else {
            return;
        };
        if active(high) < active(low) + 2 || active(low) >= self.per_server {
            return;
        }
        if self.conns.iter().any(|c| c.moving.load(Ordering::SeqCst)) {
            return;
        }
        if let Some(c) = self.conns.iter().find(|c| c.source.load(Ordering::SeqCst) == high) {
            c.moving.store(true, Ordering::SeqCst);
        }
    }

    fn publish_sources(&self) {
        let infos = self
            .sources
            .read()
            .unwrap()
            .iter()
            .filter(|s| !s.removed.load(Ordering::SeqCst))
            .map(|s| {
                let active = s.active.load(Ordering::SeqCst);
                let status = match s.status() {
                    SourceStatus::Working if active == 0 => SourceStatus::Idle,
                    other => other,
                };
                SourceInfo {
                    url: s.text.clone(),
                    status,
                    enabled: s.enabled.load(Ordering::SeqCst),
                    active,
                    speed: s.speed.load(Ordering::SeqCst),
                    bytes: s.bytes.load(Ordering::SeqCst),
                }
            })
            .collect();
        *self.progress.sources.lock().unwrap() = infos;
        self.publish_detail();
    }

    /// The segments and the connections in use, for the Download window.
    fn publish_detail(&self) {
        let segs = self.segs.lock().unwrap().clone();
        let sources = self.sources.read().unwrap();
        let now = Instant::now();
        let retry = sources
            .iter()
            .filter(|s| s.enabled.load(Ordering::SeqCst) && !s.status().is_dead())
            .filter_map(|s| *s.retry_at.lock().unwrap())
            .filter(|&t| t > now)
            .min();
        let allowed = self.allowed();
        let mut conns = Vec::new();
        for (id, c) in self.conns.iter().enumerate() {
            if !c.running.load(Ordering::SeqCst) && id >= allowed {
                continue;
            }
            let src = c.source.load(Ordering::SeqCst);
            let source = sources.get(src).map(|s| s.text.clone()).unwrap_or_default();
            let (start, end, pos) = segs.owned_by(id).map(|i| segs.get(i)).map_or((0, 0, 0), |g| (g.start, g.end, g.pos));
            let state = match c.phase.load(Ordering::SeqCst) {
                _ if !c.running.load(Ordering::SeqCst) => text("connection.idle"),
                CONNECTING => text("connection.connecting"),
                DOWNLOADING => text("connection.downloading"),
                WAITING => match retry {
                    Some(t) => text_with("connection.retrying", &[("s", &(t - now).as_secs().max(1).to_string())]),
                    None => text("connection.idle"),
                },
                _ => text("connection.idle"),
            };
            conns.push(ConnInfo {
                id,
                source,
                start,
                end: if end == u64::MAX { 0 } else { end },
                pos,
                bytes: c.bytes.load(Ordering::SeqCst),
                speed: c.speed.load(Ordering::SeqCst),
                state,
            });
        }
        drop(sources);
        *self.progress.segments.lock().unwrap() = if self.sequential { Vec::new() } else { segs.all().to_vec() };
        *self.progress.connections.lock().unwrap() = conns;
    }
}

#[cfg(unix)]
pub(crate) fn write_at(file: &File, data: &[u8], offset: u64) -> std::io::Result<()> {
    std::os::unix::fs::FileExt::write_all_at(file, data, offset)
}

#[cfg(unix)]
fn read_at(file: &File, buf: &mut [u8], offset: u64) -> std::io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(file, buf, offset)
}

#[cfg(windows)]
fn read_at(file: &File, mut buf: &mut [u8], mut offset: u64) -> std::io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        let n = file.seek_read(buf, offset)?;
        if n == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        buf = &mut buf[n..];
        offset += n as u64;
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) fn write_at(file: &File, mut data: &[u8], mut offset: u64) -> std::io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !data.is_empty() {
        let n = file.seek_write(data, offset)?;
        data = &data[n..];
        offset += n as u64;
    }
    Ok(())
}

/// A request with the sign-in for its link's host, if there is one (enhancements.md: links that need a login).
/// reqwest drops the Authorization and Cookie headers when a redirect leads to another host.
pub(crate) fn signed(rb: reqwest::RequestBuilder, url: &reqwest::Url, vault: &crate::vault::Vault) -> reqwest::RequestBuilder {
    signed_as(rb, url, vault, None)
}

/// `signed`, asked for as the browser asked (`Dress`): its User-Agent, the page as Referer (unless the sign-in gives
/// one) and the page's Origin for another site.
pub(crate) fn signed_as(rb: reqwest::RequestBuilder, url: &reqwest::Url, vault: &crate::vault::Vault, dress: Option<&Dress>) -> reqwest::RequestBuilder {
    let mut rb = rb;
    let sign_in = url.host_str().and_then(|host| match vault.for_host(host) {
        crate::vault::Lookup::Found(s) => Some(s),
        _ => None,
    });
    if let Some(d) = dress {
        if let Some(agent) = d.user_agent.as_deref().filter(|a| !a.is_empty()) {
            rb = rb.header(reqwest::header::USER_AGENT, agent);
        }
        // Never the transfer's own lines (it sets Range, the length and the connection itself), nor cookies, which
        // go with the sign-in.
        const OURS: [&str; 9] = ["host", "range", "content-length", "connection", "cookie", "accept-encoding", "referer", "origin", "user-agent"];
        for (name, value) in &d.headers {
            let lower = name.to_ascii_lowercase();
            if OURS.contains(&lower.as_str()) || lower.starts_with(':') || lower.starts_with("if-") {
                continue;
            }
            if let (Ok(name), Ok(value)) = (reqwest::header::HeaderName::from_bytes(name.as_bytes()), reqwest::header::HeaderValue::from_str(value)) {
                rb = rb.header(name, value);
            }
        }
        let page = d.referer.as_deref().and_then(|r| reqwest::Url::parse(r).ok());
        if let Some(page) = &page
            && sign_in.as_ref().is_none_or(|s| s.referer.is_empty())
        {
            rb = rb.header(REFERER, page.as_str());
        }
        match d.origin.as_deref() {
            // As the browser sent it, or none when it sent none.
            Some(origin) => {
                if !origin.is_empty() {
                    rb = rb.header(reqwest::header::ORIGIN, origin);
                }
            }
            None => {
                if let Some(page) = &page
                    && page.origin() != url.origin()
                {
                    rb = rb.header(reqwest::header::ORIGIN, page.origin().ascii_serialization());
                }
            }
        }
    }
    let Some(s) = sign_in else { return rb };
    if !s.user.is_empty() || !s.password.is_empty() {
        rb = rb.basic_auth(&s.user, Some(&s.password));
    }
    if !s.cookies.is_empty() {
        rb = rb.header(COOKIE, s.cookies);
    }
    if !s.referer.is_empty() {
        rb = rb.header(REFERER, s.referer);
    }
    rb
}

fn status_problem(status: StatusCode) -> Problem {
    if status == StatusCode::UNAUTHORIZED {
        return Problem::Permanent(login_needed());
    }
    let text = format!("{} {}", status.as_u16(), status.canonical_reason().unwrap_or("")).trim().to_string();
    match status.as_u16() {
        429 | 503 => Problem::Refused(None),
        408 | 500..=599 => Problem::Transient(text),
        _ => Problem::Permanent(text),
    }
}

/// A busy server's answer, which a later round may find gone (§11.2): 408, 429, 500, 502, 503 and 504.
pub(crate) fn status_may_pass(status: StatusCode) -> bool {
    matches!(status.as_u16(), 408 | 429 | 500 | 502 | 503 | 504)
}

/// Whether a failure's reason may pass in a later round (§11.2): the network's always, a server's answer
/// ("501 Not Implemented") only when it says the server is busy.
pub(crate) fn reason_may_pass(reason: &str) -> bool {
    match reason.split(' ').next().and_then(|code| code.parse::<u16>().ok()).and_then(|code| StatusCode::from_u16(code).ok()) {
        Some(status) => status_may_pass(status),
        None => true,
    }
}

/// What an answer that isn't the file means, with the wait a refusing server asked for.
fn response_problem(r: &reqwest::Response) -> Problem {
    match status_problem(r.status()) {
        Problem::Refused(_) => Problem::Refused(retry_after(r.headers(), std::time::SystemTime::now())),
        other => other,
    }
}

/// The longest wait a server's Retry-After is followed for; past it, the download asks again anyway.
const RETRY_AFTER_CAP: Duration = Duration::from_secs(300);

/// A refusal's Retry-After, in seconds or as an HTTP date (`now` is the time it's counted from), at least a second
/// (so a 0 doesn't make every connection ask at once again) and at most `RETRY_AFTER_CAP`.
fn retry_after(headers: &reqwest::header::HeaderMap, now: std::time::SystemTime) -> Option<Duration> {
    let value = headers.get(reqwest::header::RETRY_AFTER)?.to_str().ok()?.trim();
    let wait = match value.parse::<u64>() {
        Ok(secs) => Duration::from_secs(secs),
        Err(_) => {
            // A date years ahead is the cap; fields out of their range (a year past 9999, a day past 31, 25 o'clock)
            // aren't a date, and their seconds could overflow.
            let parts: Vec<&str> = value.split_whitespace().collect();
            let (day, year): (u64, u64) = (parts.get(1)?.parse().ok()?, parts.get(3)?.parse().ok()?);
            let time: Vec<u64> = parts.get(4)?.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
            if !(1..=31).contains(&day) || year > 9999 || time.len() != 3 || time[0] > 23 || time[1] > 59 || time[2] > 60 {
                return None;
            }
            let now = now.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            Duration::from_secs(http::parse_http_date(value)?.saturating_sub(now))
        }
    };
    Some(wait.clamp(Duration::from_secs(1), RETRY_AFTER_CAP))
}

pub(crate) fn error_text(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        text("error.timeout")
    } else if e.is_connect() {
        text("error.cantConnect")
    } else {
        text("error.connectionLost")
    }
}

pub(crate) fn retry_delay(tuning: &Tuning, attempt: usize) -> Duration {
    tuning.retry_delays.get(attempt).or(tuning.retry_delays.last()).copied().unwrap_or_default()
}

async fn stopped(mut rx: watch::Receiver<u8>) {
    let _ = rx.wait_for(|v| *v != RUN).await;
}

pub(crate) async fn stopped_ref(rx: &mut watch::Receiver<u8>) {
    let _ = rx.wait_for(|v| *v != RUN).await;
}

/// Sleeps, or returns false early if the download stops.
pub(crate) async fn sleep_unless_stopped(d: Duration, stop: &watch::Receiver<u8>) -> bool {
    let mut rx = stop.clone();
    tokio::select! {
        _ = tokio::time::sleep(d) => *stop.borrow() == RUN,
        _ = stopped_ref(&mut rx) => false,
    }
}

pub(crate) fn outcome_for_stop(stop: &watch::Receiver<u8>) -> Outcome {
    if *stop.borrow() == PAUSE { Outcome::Paused } else { Outcome::Failed(text("error.stopped")) }
}

/// One receiver that fires when the user pauses or the job aborts itself.
fn merged_stop(user: watch::Receiver<u8>, job: &watch::Sender<u8>) -> watch::Receiver<u8> {
    let (tx, rx) = watch::channel(*user.borrow());
    let mut job_rx = job.subscribe();
    let mut user = user;
    tokio::spawn(async move {
        loop {
            tokio::select! {
                r = user.changed() => if r.is_err() { break },
                r = job_rx.changed() => if r.is_err() { break },
            }
            let v = (*user.borrow()).max(*job_rx.borrow());
            if tx.send(v).is_err() {
                break;
            }
        }
    });
    rx
}

/// Sparse part files on Windows (NTFS); elsewhere a file set to its size is sparse already.
#[cfg(windows)]
mod sparse {
    use std::fs::File;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{FILE_SET_SPARSE_BUFFER, FSCTL_SET_SPARSE};

    /// Part files this large or larger are made sparse.
    pub const FROM: u64 = 64 * 1024 * 1024;

    fn mark(file: &File, on: bool) {
        let buffer = FILE_SET_SPARSE_BUFFER { SetSparse: on };
        let mut returned = 0u32;
        // A drive that can't (FAT32, exFAT) answers with an error: the file is then written as before.
        unsafe {
            DeviceIoControl(
                file.as_raw_handle() as _,
                FSCTL_SET_SPARSE,
                &buffer as *const FILE_SET_SPARSE_BUFFER as *const _,
                std::mem::size_of::<FILE_SET_SPARSE_BUFFER>() as u32,
                std::ptr::null_mut(),
                0,
                &mut returned,
                std::ptr::null_mut(),
            );
        }
    }

    pub fn set(file: &File) {
        mark(file, true);
    }

    /// At the finish, when every byte is written: the file is an ordinary one again.
    pub fn clear(file: &File) {
        mark(file, false);
    }
}

/// Waits between tries at naming a finished file: on Windows an antivirus or the indexer can hold a new file for a
/// moment, and a whole download shouldn't fail for that.
const RENAME_WAITS: &[Duration] =
    &[Duration::from_millis(200), Duration::from_millis(500), Duration::from_secs(1), Duration::from_secs(2), Duration::from_secs(4)];

/// Names the finished `part` as `wanted` and returns the name it got. Only the `.hdpart` name was held while it
/// downloaded: a file another program saved under the name meanwhile is never written over, and the download takes a
/// free numbered name instead, picked again if one is taken while it is being given.
fn name_finished(part: &Path, wanted: &Path, rename: impl Fn(&Path, &Path) -> std::io::Result<()>, waits: &[Duration]) -> std::io::Result<PathBuf> {
    let mut last = None;
    for _ in 0..10 {
        let dest = free_for(wanted.to_path_buf(), wanted);
        match give_name(part, &dest, &rename, waits) {
            Ok(()) => return Ok(dest),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("no free file name")))
}

/// Renames `from` to `to` unless a file has that name: then `AlreadyExists`, and neither is touched. On Unix a hard
/// link, then the old name removed; a drive without links (FAT32, exFAT) renames after a last check instead.
#[cfg(unix)]
pub(crate) fn rename_no_replace(from: &Path, to: &Path) -> std::io::Result<()> {
    match std::fs::hard_link(from, to) {
        // The file has its name: a part file left behind can't take it from it.
        Ok(()) => {
            let _ = std::fs::remove_file(from);
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(e),
        Err(_) if std::fs::symlink_metadata(to).is_ok() => Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists)),
        Err(_) => std::fs::rename(from, to),
    }
}

/// Renames `from` to `to` unless a file has that name: then `AlreadyExists`, and neither is touched (`MoveFileExW`
/// without MOVEFILE_REPLACE_EXISTING, which `std::fs::rename` sets).
#[cfg(windows)]
pub(crate) fn rename_no_replace(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (from, to) = (wide(from), wide(to));
    if unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } != 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// A rename that may pass in a moment: the file held by an antivirus or the indexer (access denied, a sharing or
/// lock violation on Windows).
fn held_for_now(e: &std::io::Error) -> bool {
    matches!(e.kind(), std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ResourceBusy)
        || (cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)))
}

/// Gives the finished `part` the free name `dest` with `rename`. A rename the file is only held from is tried again
/// after each of `waits`, then the file is copied there (synced) and the part file removed; any other failure is
/// returned at once. `AlreadyExists` when a file took the name meanwhile: nothing of it is touched, and the part file
/// stays. A copy that fails leaves no half file and keeps the part file.
fn give_name(part: &Path, dest: &Path, rename: impl Fn(&Path, &Path) -> std::io::Result<()>, waits: &[Duration]) -> std::io::Result<()> {
    let taken = || std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{} was taken", dest.display()));
    let mut tries = waits.iter();
    loop {
        if std::fs::symlink_metadata(dest).is_ok() {
            return Err(taken());
        }
        let e = match rename(part, dest) {
            Ok(()) => return Ok(()),
            Err(e) if !held_for_now(&e) => return Err(e),
            Err(e) => e,
        };
        if let Some(wait) = tries.next() {
            std::thread::sleep(*wait);
            continue;
        }
        // Made new, so a file that took the name since is never written over.
        let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(dest)?;
        let copied = File::open(part).and_then(|mut from| std::io::copy(&mut from, &mut out)).and_then(|_| out.sync_all());
        drop(out);
        if let Err(copy) = copied {
            let _ = std::fs::remove_file(dest);
            return Err(std::io::Error::new(copy.kind(), format!("{e}; {copy}")));
        }
        let _ = std::fs::remove_file(part);
        return Ok(());
    }
}

/// `<name>.hdpart` next to the destination.
pub fn part_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".hdpart");
    PathBuf::from(s)
}

/// The destination, or "name (2).ext", "name (3).ext"… when that name is taken (by a file or a partial download).
/// Picks a free name like `unique_path` and creates its `.hdpart` file in the same step, so two downloads of the
/// same file starting together never pick the same name: one that loses the race takes the next number. Once its
/// `.hdpart` exists no other download can claim the name, so checking the finished name after creating it is enough.
pub(crate) fn claim_path(folder: &Path, name: &str) -> std::io::Result<(PathBuf, File)> {
    // A name every system takes, short enough for this folder (§5.6).
    let name = &crate::names::fit(folder, name);
    // On Windows a file that another download is deleting or renaming lingers "delete pending" for a moment, and
    // creating that name meanwhile fails with access denied rather than "already exists". That passes within
    // milliseconds; an access denied that lasts is a folder that can't be written, and is reported as such.
    let mut denied = 0;
    for _ in 0..1000 {
        let dest = unique_path(folder, name);
        match std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(part_path(&dest)) {
            // Another download may have finished under this name after it was picked, or a stream started saving
            // under it: then try the next.
            Ok(_) if dest.exists() || crate::media::download::parts_folder(&dest).exists() => {
                let _ = std::fs::remove_file(part_path(&dest));
                continue;
            }
            Ok(file) => return Ok((dest, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && cfg!(windows) && denied < 50 => {
                denied += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("no free file name"))
}

/// The name, or "name (2).ext", "name (3).ext"… when it is taken: by a file, a whole file's partial download
/// (`.hdpart`) or a stream's pieces (`.hdparts`), whose join writes `.hdpart` at its end.
pub fn unique_path(folder: &Path, name: &str) -> PathBuf {
    let taken = |p: &Path| p.exists() || part_path(p).exists() || crate::media::download::parts_folder(p).exists();
    let first = folder.join(name);
    if !taken(&first) {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    (2..)
        .map(|i| folder.join(format!("{stem} ({i}){ext}")))
        .find(|p| !taken(p))
        .expect("some numbered name is free")
}

/// Where a file joined under `wanted`'s name is put: there, unless a file is already there, or a download under way
/// holds the name (`own` is the name this one was joining under, whose part file is its own): then a free numbered
/// name. Nothing is ever replaced.
pub fn free_for(wanted: PathBuf, own: &Path) -> PathBuf {
    if !wanted.exists() && (wanted == own || !part_path(&wanted).exists()) {
        return wanted;
    }
    match (wanted.parent(), wanted.file_name()) {
        (Some(folder), Some(name)) => unique_path(folder, &name.to_string_lossy()),
        _ => wanted,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_network_and_a_busy_server_may_pass() {
        use super::reason_may_pass;
        for busy in ["408 Request Timeout", "429 Too Many Requests", "500 Internal Server Error", "502 Bad Gateway", "503 Service Unavailable", "504 Gateway Timeout"] {
            assert!(reason_may_pass(busy), "{busy}");
        }
        for other in ["404 Not Found", "410 Gone", "403 Forbidden", "401 Unauthorized", "501 Not Implemented", "505 HTTP Version Not Supported"] {
            assert!(!reason_may_pass(other), "{other}");
        }
        for network in [super::text("error.timeout"), super::text("error.cantConnect"), super::text("error.connectionLost"), super::text("error.noAnswer")] {
            assert!(reason_may_pass(&network), "{network}");
        }
    }

    use super::*;

    #[test]
    fn a_name_refused_for_a_moment_is_given_on_a_later_try() {
        let dir = crate::scratch::Scratch::dir("give-name-retry");
        let (part, dest) = (dir.join("f.bin.hdpart"), dir.join("f.bin"));
        std::fs::write(&part, b"data").unwrap();
        let tries = std::cell::Cell::new(0);
        let held_twice = |from: &Path, to: &Path| {
            tries.set(tries.get() + 1);
            if tries.get() <= 2 { Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)) } else { std::fs::rename(from, to) }
        };
        give_name(&part, &dest, held_twice, &[Duration::ZERO; 5]).unwrap();
        assert_eq!(tries.get(), 3);
        assert_eq!(std::fs::read(&dest).unwrap(), b"data");
        assert!(!part.exists());
    }

    #[test]
    fn a_name_refused_every_time_is_given_by_a_copy() {
        let dir = crate::scratch::Scratch::dir("give-name-copy");
        let (part, dest) = (dir.join("f.bin.hdpart"), dir.join("f.bin"));
        std::fs::write(&part, b"data").unwrap();
        let tries = std::cell::Cell::new(0);
        let always_held = |_: &Path, _: &Path| {
            tries.set(tries.get() + 1);
            Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
        };
        give_name(&part, &dest, always_held, &[Duration::ZERO; 3]).unwrap();
        assert_eq!(tries.get(), 4, "one try and three more");
        assert_eq!(std::fs::read(&dest).unwrap(), b"data");
        assert!(!part.exists(), "the part file stayed after the copy");
    }

    #[test]
    fn a_rename_that_cant_pass_is_not_tried_again_nor_copied() {
        let dir = crate::scratch::Scratch::dir("give-name-final");
        let (part, dest) = (dir.join("f.bin.hdpart"), dir.join("f.bin"));
        std::fs::write(&part, b"data").unwrap();
        let tries = std::cell::Cell::new(0);
        let no_folder = |_: &Path, _: &Path| {
            tries.set(tries.get() + 1);
            Err(std::io::Error::from(std::io::ErrorKind::NotFound))
        };
        assert_eq!(give_name(&part, &dest, no_folder, &[Duration::ZERO; 5]).unwrap_err().kind(), std::io::ErrorKind::NotFound);
        assert_eq!(tries.get(), 1);
        assert!(!dest.exists() && part.exists());
    }

    #[test]
    fn a_file_saved_under_the_name_while_it_is_held_is_kept_and_the_next_number_taken() {
        let dir = crate::scratch::Scratch::dir("give-name-taken");
        let (part, wanted) = (dir.join("f.bin.hdpart"), dir.join("f.bin"));
        std::fs::write(&part, b"data").unwrap();
        // While the finished file is held, another program saves its own file under the name.
        let held_then_taken = |from: &Path, to: &Path| {
            if to == wanted.as_path() {
                std::fs::write(to, b"theirs").unwrap();
                Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
            } else {
                std::fs::rename(from, to)
            }
        };
        let got = name_finished(&part, &wanted, held_then_taken, &[Duration::ZERO; 5]).unwrap();
        assert_eq!(got, dir.join("f (2).bin"));
        assert_eq!(std::fs::read(&wanted).unwrap(), b"theirs");
        assert_eq!(std::fs::read(&got).unwrap(), b"data");
        assert!(!part.exists());
    }

    #[test]
    fn a_file_saved_under_the_name_before_the_copy_is_never_written_over() {
        let dir = crate::scratch::Scratch::dir("give-name-copy-taken");
        let (part, wanted) = (dir.join("f.bin.hdpart"), dir.join("f.bin"));
        std::fs::write(&part, b"data").unwrap();
        let tries = std::cell::Cell::new(0);
        // Held every time; on the last try, just before the copy, another program saves under the name.
        let held = |_: &Path, to: &Path| {
            tries.set(tries.get() + 1);
            if tries.get() == 3 && to == wanted.as_path() {
                std::fs::write(to, b"theirs").unwrap();
            }
            Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
        };
        let err = give_name(&part, &wanted, held, &[Duration::ZERO; 2]).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&wanted).unwrap(), b"theirs");
        assert!(part.exists());
    }

    #[test]
    fn the_finishing_rename_never_replaces_a_file() {
        let dir = crate::scratch::Scratch::dir("rename-no-replace");
        let (part, dest) = (dir.join("f.bin.hdpart"), dir.join("f.bin"));
        std::fs::write(&part, b"data").unwrap();
        std::fs::write(&dest, b"theirs").unwrap();
        assert_eq!(rename_no_replace(&part, &dest).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&dest).unwrap(), b"theirs");
        assert_eq!(std::fs::read(&part).unwrap(), b"data");
        std::fs::remove_file(&dest).unwrap();
        rename_no_replace(&part, &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"data");
        assert!(!part.exists());
    }

    #[test]
    fn a_copy_that_fails_leaves_the_part_file_and_no_half_file() {
        let dir = crate::scratch::Scratch::dir("give-name-nocopy");
        // The part file is gone (as if another program took it): nothing to copy.
        let (part, dest) = (dir.join("f.bin.hdpart"), dir.join("f.bin"));
        let held = |_: &Path, _: &Path| Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        assert!(give_name(&part, &dest, held, &[]).is_err());
        assert!(!dest.exists());
    }

    #[test]
    fn retry_after_is_read_in_seconds_or_as_a_date_within_bounds() {
        use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};
        let now = std::time::UNIX_EPOCH + Duration::from_secs(784_111_777); // Sun, 06 Nov 1994 08:49:37 GMT
        let read = |v: &str| {
            let mut h = HeaderMap::new();
            h.insert(RETRY_AFTER, HeaderValue::from_str(v).unwrap());
            retry_after(&h, now)
        };
        assert_eq!(read("2"), Some(Duration::from_secs(2)));
        assert_eq!(read(" 120 "), Some(Duration::from_secs(120)));
        assert_eq!(read("Sun, 06 Nov 1994 08:50:07 GMT"), Some(Duration::from_secs(30)));
        // Capped at five minutes; a moment already past, or 0, is a second.
        assert_eq!(read("86400"), Some(Duration::from_secs(300)));
        assert_eq!(read("Sun, 06 Nov 1994 09:49:37 GMT"), Some(Duration::from_secs(300)));
        assert_eq!(read("Sun, 06 Nov 1994 08:00:00 GMT"), Some(Duration::from_secs(1)));
        assert_eq!(read("Fri, 31 Dec 9999 23:59:59 GMT"), Some(Duration::from_secs(300)));
        // Years no clock can hold are ignored, never a panic.
        assert_eq!(read("Sun, 06 Nov 40000 08:49:37 GMT"), None);
        assert_eq!(read("Sun, 06 Nov 99999999999999 08:49:37 GMT"), None);
        assert_eq!(read("Sun, 9223372036854775807 Nov 2024 08:49:37 GMT"), None);
        assert_eq!(read("Sun, 06 Nov 2024 9223372036854775807:49:37 GMT"), None);
        assert_eq!(read("Sun, 06 Nov 2024 08:99999999999999999:37 GMT"), None);
        assert_eq!(read("0"), Some(Duration::from_secs(1)));
        assert_eq!(read("soon"), None);
        assert_eq!(retry_after(&HeaderMap::new(), now), None);
    }

    #[test]
    fn a_joined_file_goes_under_its_name_unless_that_is_held() {
        let dir = crate::scratch::Scratch::dir("hd-free-for");
        let (own, other) = (dir.join("a.m4a"), dir.join("a.mp3"));
        // Its own part file doesn't hold its own name; nothing holds the other.
        std::fs::write(part_path(&own), b"").unwrap();
        assert_eq!(free_for(own.clone(), &own), own);
        assert_eq!(free_for(other.clone(), &own), other);
        // Another download's part file does hold it, and so does a file.
        std::fs::write(part_path(&other), b"").unwrap();
        assert_eq!(free_for(other.clone(), &own), dir.join("a (2).mp3"));
        std::fs::write(&own, b"").unwrap();
        assert_eq!(free_for(own.clone(), &own), dir.join("a (2).m4a"));
    }

    /// A job over two sources with three connections receiving: 0 on the first, 1 and 2 on the second, driven tick
    /// by tick by hand.
    fn job(folder: &Path, per_server: u32) -> Arc<Job> {
        job_limited(folder, per_server, Vec::new())
    }

    fn job_limited(folder: &Path, per_server: u32, limits: Vec<Arc<crate::limit::Limiter>>) -> Arc<Job> {
        job_with(folder, per_server, limits, &control())
    }

    /// `job_limited` under `control`: one kept alive, as streaming needs (a dropped control reads as stopped).
    fn job_with(folder: &Path, per_server: u32, limits: Vec<Arc<crate::limit::Limiter>>, control: &Control) -> Arc<Job> {
        let sources = ["http://fast.test/f.bin", "http://slow.test/f.bin"]
            .map(|url| SavedSource { url: url.into(), validator: None, enabled: true, status: SourceStatus::Working });
        let dest = folder.join("f.bin");
        let file = File::create(part_path(&dest)).unwrap();
        let tuning = Tuning { tick: Duration::from_millis(100), slow_after: Duration::from_millis(400), speed_up_every: None, ..Tuning::default() };
        let state = ResumeState {
            url: sources[0].url.clone(),
            dest,
            size: Some(1 << 24),
            resumable: true,
            segments: Vec::new(),
            sources: Vec::new(),
            announced: None,
            server_date: None,
        };
        let req = Request { connections_per_server: per_server, retries: 3, limits, ..Request::default() };
        let segs = Segments::new(1 << 24, tuning.min_split);
        let job = Job::new(&crate::http::client(), &req, tuning, state, sources.to_vec(), file, segs, Progress::new(), control, false, 3);
        for (id, src) in [(0, 0), (1, 1), (2, 1)] {
            job.conns[id].source.store(src, Ordering::SeqCst);
        }
        job
    }

    fn tick(job: &Arc<Job>, received: [u64; 3]) {
        for (id, n) in received.into_iter().enumerate() {
            job.conns[id].received.fetch_add(n, Ordering::SeqCst);
        }
        job.tick();
    }

    /// Connections 1 and 2 are slow, 2 falling due a tick after 1; 1 is then handed off, which marks its source Slow
    /// and takes it off the source. Returns whether 2 is handed off at the next tick.
    fn second_slow_connection_flagged(label: &str, per_server: u32, on_fast: usize, arrange: impl FnOnce(&Job)) -> bool {
        let folder = crate::scratch::Scratch::dir(&format!("hd-transfer-{label}"));
        let job = job(&folder, per_server);
        job.source(0).active.store(on_fast, Ordering::SeqCst);
        arrange(&job);
        let flagged = |id: usize| job.conns[id].handoff.load(Ordering::SeqCst);
        // Connection 2 receives enough in the first tick not to count it as slow.
        tick(&job, [100_000, 1_000, 100_000]);
        for _ in 0..3 {
            tick(&job, [100_000, 1_000, 1_000]);
        }
        assert!(flagged(1) && !flagged(2) && !flagged(0));
        job.source(1).set_status(SourceStatus::Slow);
        job.conns[1].source.store(usize::MAX, Ordering::SeqCst);
        tick(&job, [100_000, 0, 1_000]);
        assert!(!flagged(0));
        let second = flagged(2);
        drop(job);
        second
    }

    fn host_cap(job: &Job, cap: usize, until: Instant) {
        job.hosts.lock().unwrap().insert(job.source(0).host.clone(), HostLimit { cap, until });
    }

    #[tokio::test]
    async fn a_second_slow_connection_is_handed_off_after_its_source_was_marked_slow() {
        assert!(second_slow_connection_flagged("slow", 32, 2, |_| {}));
    }

    #[tokio::test]
    async fn a_slow_source_keeps_its_connections_when_the_others_are_full() {
        assert!(!second_slow_connection_flagged("full", 2, 2, |_| {}));
    }

    #[tokio::test]
    async fn a_slow_source_keeps_its_connections_while_the_others_server_turns_more_away() {
        let later = Instant::now() + Duration::from_secs(60);
        assert!(!second_slow_connection_flagged("capped", 32, 2, |job| host_cap(job, 2, later)));
        assert!(second_slow_connection_flagged("under-cap", 32, 2, |job| host_cap(job, 3, later)));
        // The wait is over: one more is tried.
        assert!(second_slow_connection_flagged("cap-over", 32, 2, |job| host_cap(job, 2, Instant::now())));
    }

    #[tokio::test]
    async fn a_slow_source_keeps_its_connections_while_the_others_wait_for_a_retry() {
        let wait = |until| move |job: &Job| *job.source(0).retry_at.lock().unwrap() = Some(until);
        assert!(!second_slow_connection_flagged("retrying", 32, 2, wait(Instant::now() + Duration::from_secs(60))));
        assert!(second_slow_connection_flagged("retried", 32, 2, wait(Instant::now())));
    }

    #[tokio::test]
    async fn a_slow_source_keeps_its_connections_while_the_others_hold_their_share_for_a_mirror_being_checked() {
        let checking = |job: &Job| {
            let saved = SavedSource { url: "http://new.test/f.bin".into(), validator: None, enabled: true, status: SourceStatus::Checking };
            job.sources.write().unwrap().push(Source::new(saved).unwrap());
        };
        // Three connections over three sources: a share of one each.
        assert!(!second_slow_connection_flagged("share", 32, 1, checking));
        assert!(second_slow_connection_flagged("under-share", 32, 0, checking));
    }

    #[tokio::test]
    async fn handing_off_a_slow_answer_never_brings_a_dead_source_back() {
        let folder = crate::scratch::Scratch::dir("hd-transfer-dead");
        let job = job(&folder, 2);
        job.source(1).set_status(SourceStatus::FileChanged);
        // The other source is full: a dead source's slow connection waits for room like a Slow one's.
        job.source(0).active.store(2, Ordering::SeqCst);
        assert!(!job.can_take_over(1));
        job.source(0).active.store(1, Ordering::SeqCst);
        assert!(job.can_take_over(1));
        let mut avoid = None;
        assert!(job.handle(1, 1, Problem::Slow, &mut avoid).await);
        assert_eq!(job.source(1).status(), SourceStatus::FileChanged);
        assert_eq!(avoid, Some(1));
        assert!(job.handle(0, 0, Problem::Slow, &mut avoid).await);
        assert_eq!(job.source(0).status(), SourceStatus::Slow);
        assert!(job.source(0).slow_since.lock().unwrap().is_some());
        drop(job);
    }

    #[tokio::test]
    async fn a_dead_source_takes_no_share_and_a_tick_with_nothing_receiving_passes() {
        let folder = crate::scratch::Scratch::dir("hd-transfer-idle");
        let job = job(&folder, 32);
        job.allowed.store(8, Ordering::SeqCst);
        job.source(0).set_status(SourceStatus::Checking);
        job.source(1).set_status(SourceStatus::FileChanged);
        assert_eq!(job.share(&job.sources.read().unwrap()), 8);
        job.conns.iter().for_each(|c| c.source.store(usize::MAX, Ordering::SeqCst));
        job.tick();
        drop(job);
    }

    /// The second source's connections 1 and 2 beside the first source's connection 0, which is then gone (its ranges
    /// done) while they go on at `slow` a tick. Returns whether 1 and 2 are handed off within `slow_after`.
    fn after_the_fast_one_left(label: &str, slow: [u64; 2], arrange: impl FnOnce(&Job)) -> [bool; 2] {
        let folder = crate::scratch::Scratch::dir(&format!("hd-transfer-left-{label}"));
        let job = job(&folder, 32);
        tick(&job, [100_000, slow[0], slow[1]]);
        job.conns[0].source.store(usize::MAX, Ordering::SeqCst);
        arrange(&job);
        for _ in 0..4 {
            tick(&job, [0, slow[0], slow[1]]);
        }
        let flagged = |id: usize| job.conns[id].handoff.load(Ordering::SeqCst);
        let result = [flagged(1), flagged(2)];
        drop(job);
        result
    }

    fn leave(job: &Job, id: usize) {
        job.conns[id].source.store(usize::MAX, Ordering::SeqCst);
    }

    #[tokio::test]
    async fn the_slow_connections_left_at_the_end_are_judged_against_the_source_that_is_done() {
        assert_eq!(after_the_fast_one_left("two", [1_000, 1_000], |_| {}), [true, true]);
        assert_eq!(after_the_fast_one_left("lone", [1_000, 1_000], |job| leave(job, 2)), [true, false]);
        // Over a quarter of what the other source gave each connection: not far slower.
        assert_eq!(after_the_fast_one_left("near", [30_000, 30_000], |_| {}), [false, false]);
        assert_eq!(after_the_fast_one_left("quarter", [25_000, 25_000], |_| {}), [false, false]);
    }

    /// A third source that could take a connection but never gave any: only the first one's figure can show the
    /// second's connections slow.
    fn spare(job: &Job) {
        add_source(job, "http://spare.test/f.bin");
    }

    fn add_source(job: &Job, url: &str) {
        let saved = SavedSource { url: url.into(), validator: None, enabled: true, status: SourceStatus::Working };
        job.sources.write().unwrap().push(Source::new(saved).unwrap());
    }

    #[tokio::test]
    async fn a_source_that_cannot_be_used_is_nothing_to_compare_with() {
        for (label, status) in [("slow", SourceStatus::Slow), ("changed", SourceStatus::FileChanged)] {
            let arrange = |job: &Job| {
                spare(job);
                job.source(0).set_status(status);
            };
            assert_eq!(after_the_fast_one_left(label, [1_000, 1_000], arrange), [false, false]);
        }
        let off = |job: &Job| {
            spare(job);
            job.source(0).enabled.store(false, Ordering::SeqCst);
        };
        assert_eq!(after_the_fast_one_left("off", [1_000, 1_000], off), [false, false]);
        // It never gave anything, so there is nothing known about it.
        let unused = |job: &Job| job.source(0).each.store(0, Ordering::SeqCst);
        assert_eq!(after_the_fast_one_left("unused", [1_000, 1_000], unused), [false, false]);
    }

    #[tokio::test]
    async fn a_source_that_failed_is_nothing_to_compare_with_until_it_gives_again() {
        // Its connections left because the server dropped, refused or stopped answering them, not for want of a range.
        let problems: [(&str, fn() -> Problem); 3] =
            [("dropped", || Problem::Transient("reset".into())), ("refused", || Problem::Refused(None)), ("stalled", || Problem::Stalled)];
        for (label, problem) in problems {
            let folder = crate::scratch::Scratch::dir(&format!("hd-transfer-{label}"));
            let job = job(&folder, 32);
            tick(&job, [100_000, 1_000, 1_000]);
            leave(&job, 0);
            // A refused connection then waits its turn.
            let _ = tokio::time::timeout(Duration::from_millis(10), job.handle(0, 0, problem(), &mut None)).await;
            assert_eq!(job.source(0).status(), SourceStatus::Working, "{label}");
            // Its retry wait is over: it could take a connection again, but nothing shows it would serve one.
            *job.source(0).retry_at.lock().unwrap() = None;
            for _ in 0..5 {
                tick(&job, [0, 1_000, 1_000]);
            }
            assert!(!job.conns[1].handoff.load(Ordering::SeqCst) && !job.conns[2].handoff.load(Ordering::SeqCst), "{label}");
            drop(job);
        }
        // A connection moved off it for another reason says nothing against it.
        let moved = |job: &Job| job.source(0).each.load(Ordering::SeqCst);
        let folder = crate::scratch::Scratch::dir("hd-transfer-moved");
        let job = job(&folder, 32);
        tick(&job, [100_000, 1_000, 1_000]);
        for problem in [Problem::Moved, Problem::Stopped] {
            job.handle(0, 0, problem, &mut None).await;
            assert_eq!(moved(&job), 100_000);
        }
        drop(job);
    }

    #[tokio::test]
    async fn what_a_source_gave_each_connection_is_smoothed_over_its_connections_and_ticks() {
        let folder = crate::scratch::Scratch::dir("hd-transfer-each");
        let job = job(&folder, 32);
        let each = |i: usize| job.source(i).each.load(Ordering::SeqCst);
        job.conns[1].source.store(0, Ordering::SeqCst);
        tick(&job, [100_000, 50_000, 8_000]);
        assert_eq!((each(0), each(1)), (75_000, 8_000));
        tick(&job, [30_000, 20_000, 2_000]);
        assert_eq!((each(0), each(1)), (50_000, 5_000));
        // Gone, it keeps its figure; while a faster source still receives, only the average of those counts.
        leave(&job, 0);
        leave(&job, 1);
        tick(&job, [0, 0, 2_000]);
        assert_eq!(each(0), 50_000);
        job.conns[0].source.store(0, Ordering::SeqCst);
        job.conns[1].source.store(1, Ordering::SeqCst);
        job.conns[2].slow_ticks.store(0, Ordering::SeqCst);
        tick(&job, [24_000, 8_000, 8_000]);
        assert_eq!(job.conns[2].slow_ticks.load(Ordering::SeqCst), 0);
        drop(job);
    }

    #[tokio::test]
    async fn a_handed_off_last_connection_is_not_sent_back() {
        let folder = crate::scratch::Scratch::dir("hd-transfer-back");
        let job = job(&folder, 32);
        tick(&job, [100_000, 1_000, 1_000]);
        leave(&job, 0);
        leave(&job, 2);
        // It moved to the first source, and the one it left is marked Slow: a slow start there flags nothing.
        job.source(1).set_status(SourceStatus::Slow);
        job.conns[1].source.store(0, Ordering::SeqCst);
        job.conns[1].slow_ticks.store(0, Ordering::SeqCst);
        for _ in 0..5 {
            tick(&job, [0, 100, 0]);
        }
        assert!(!job.conns[1].handoff.load(Ordering::SeqCst));
        drop(job);
    }

    /// The second source, marked Slow, with its connections 1 and 2 falling due in the same tick. Returns whether
    /// each is handed off.
    fn both_due(label: &str, per_server: u32, status: SourceStatus, on_fast: usize) -> [bool; 2] {
        let folder = crate::scratch::Scratch::dir(&format!("hd-transfer-due-{label}"));
        let job = job(&folder, per_server);
        job.source(0).active.store(on_fast, Ordering::SeqCst);
        job.source(1).active.store(2, Ordering::SeqCst);
        job.source(1).set_status(status);
        for _ in 0..4 {
            tick(&job, [100_000, 1_000, 1_000]);
        }
        let flagged = |id: usize| job.conns[id].handoff.load(Ordering::SeqCst);
        let result = [flagged(1), flagged(2)];
        drop(job);
        result
    }

    #[tokio::test]
    async fn no_more_slow_connections_are_handed_off_than_the_others_have_room_for() {
        for (label, status) in [("slow", SourceStatus::Slow), ("working", SourceStatus::Working)] {
            assert_eq!(both_due(&format!("one-{label}"), 3, status.clone(), 2), [true, false], "{label}: one place");
            assert_eq!(both_due(&format!("two-{label}"), 3, status, 1), [true, true], "{label}: two places");
        }
    }

    #[tokio::test]
    async fn a_slow_connections_own_place_counts_on_a_server_two_sources_share() {
        for (label, per_server, cap) in [("full", 2, None), ("capped", 32, Some(2))] {
            let folder = crate::scratch::Scratch::dir(&format!("hd-transfer-shared-{label}"));
            let job = job(&folder, per_server);
            let saved = SavedSource { url: "http://slow.test/other.bin".into(), validator: None, enabled: true, status: SourceStatus::Working };
            job.sources.write().unwrap().push(Source::new(saved).unwrap());
            // The first source can take nothing; the third shares the slow one's server, at its limit with this
            // connection on it.
            job.source(0).set_status(SourceStatus::FileChanged);
            job.source(1).set_status(SourceStatus::Slow);
            job.source(1).active.store(1, Ordering::SeqCst);
            job.source(2).active.store(1, Ordering::SeqCst);
            if let Some(cap) = cap {
                let limit = HostLimit { cap, until: Instant::now() + Duration::from_secs(60) };
                job.hosts.lock().unwrap().insert(job.source(1).host.clone(), limit);
            }
            leave(&job, 0);
            leave(&job, 2);
            job.conns[0].source.store(2, Ordering::SeqCst);
            for _ in 0..4 {
                tick(&job, [100_000, 1_000, 0]);
            }
            assert!(job.conns[1].handoff.load(Ordering::SeqCst), "{label}");
            drop(job);
        }
    }

    #[tokio::test]
    async fn a_connection_a_server_refused_gets_its_next_place_not_a_handed_off_one() {
        let folder = crate::scratch::Scratch::dir("hd-transfer-gate");
        let job = job(&folder, 32);
        // Connection 0 is turned away by the first source and waits its turn; that wait is then over.
        leave(&job, 0);
        let waiting = tokio::spawn({
            let job = job.clone();
            async move { job.handle(0, 0, Problem::Refused(None), &mut None).await }
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        job.source(0).active.store(1, Ordering::SeqCst);
        job.hosts.lock().unwrap().insert(job.source(0).host.clone(), HostLimit { cap: 1, until: Instant::now() });
        job.source(1).set_status(SourceStatus::Slow);
        job.conns[0].source.store(0, Ordering::SeqCst);
        for _ in 0..5 {
            tick(&job, [100_000, 1_000, 1_000]);
        }
        assert!(!job.conns[1].handoff.load(Ordering::SeqCst) && !job.conns[2].handoff.load(Ordering::SeqCst));
        waiting.abort();
        drop(job);
    }

    /// Three sources with a connection each, all as fast; then the first two are done and the third one's connection
    /// goes on at `slow` a tick until it is handed off.
    fn two_finished(job: &Arc<Job>, slow: u64) {
        spare(job);
        job.conns[1].source.store(1, Ordering::SeqCst);
        job.conns[2].source.store(2, Ordering::SeqCst);
        tick(job, [90_000, 100_000, 100_000]);
        leave(job, 0);
        leave(job, 1);
        for _ in 0..4 {
            tick(job, [0, 0, slow]);
        }
        assert!(job.conns[2].handoff.load(Ordering::SeqCst));
    }

    /// What the connection's task does when it is handed off: leaves, picks again and starts on what it picked.
    async fn moves(job: &Arc<Job>, id: usize) -> usize {
        let src = job.conns[id].source.swap(usize::MAX, Ordering::SeqCst);
        let mut avoid = None;
        assert!(job.handle(id, src, Problem::Slow, &mut avoid).await);
        let Pick::Use(to) = job.pick(avoid, job.conns[id].toward.load(Ordering::SeqCst)) else { panic!("nothing to pick") };
        job.conns[id].join(to);
        to
    }

    fn scratch(label: &str) -> crate::scratch::Scratch {
        crate::scratch::Scratch::dir(&format!("hd-transfer-{label}"))
    }

    #[tokio::test]
    async fn a_line_that_slows_at_the_end_costs_two_switches_however_many_sources_are_done() {
        let folder = scratch("line");
        let job = job(&folder, 32);
        spare(&job);
        let saved = SavedSource { url: "http://third.test/f.bin".into(), validator: None, enabled: true, status: SourceStatus::Working };
        job.sources.write().unwrap().push(Source::new(saved).unwrap());
        // Three sources finish, each as fast; the fourth's connection is left, and the line slows.
        job.conns[1].source.store(1, Ordering::SeqCst);
        job.conns[2].source.store(2, Ordering::SeqCst);
        tick(&job, [90_000, 100_000, 100_000]);
        job.source(3).each.store(80_000, Ordering::SeqCst);
        leave(&job, 0);
        leave(&job, 1);
        for to in [1, 0] {
            for _ in 0..6 {
                tick(&job, [0, 0, 1_000]);
            }
            assert!(job.conns[2].handoff.load(Ordering::SeqCst), "to {to}");
            // To the source whose figure got it handed off, the fastest one left.
            assert_eq!(moves(&job, 2).await, to);
        }
        for _ in 0..8 {
            tick(&job, [0, 0, 1_000]);
        }
        assert!(!job.conns[2].handoff.load(Ordering::SeqCst), "no better at the second: not on to a third");
        assert_eq!(job.source(3).each.load(Ordering::SeqCst), 0);
        drop(job);
    }

    #[tokio::test]
    async fn a_connection_that_does_well_where_it_went_is_handed_off_again_when_it_should() {
        let folder = scratch("well");
        let job = job(&folder, 32);
        two_finished(&job, 1_000);
        assert_eq!(moves(&job, 2).await, 1);
        for _ in 0..4 {
            tick(&job, [0, 0, 100_000]);
        }
        // Done there too, and another slow one is left: judged as before.
        job.conns[0].join(0);
        for _ in 0..5 {
            tick(&job, [1_000, 0, 100_000]);
        }
        assert!(job.conns[0].handoff.load(Ordering::SeqCst));
        drop(job);
    }

    #[tokio::test]
    async fn a_changed_speed_limit_forgets_what_the_finished_sources_gave() {
        let folder = scratch("limit");
        let limiter = Arc::new(crate::limit::Limiter::new(None));
        let job = job_limited(&folder, 32, vec![limiter.clone()]);
        tick(&job, [100_000, 100_000, 100_000]);
        leave(&job, 0);
        limiter.set_rate(Some(10_000));
        for _ in 0..8 {
            tick(&job, [0, 1_000, 1_000]);
        }
        assert!(!job.conns[1].handoff.load(Ordering::SeqCst) && !job.conns[2].handoff.load(Ordering::SeqCst));
        drop(job);
    }

    #[tokio::test]
    async fn a_connection_closed_while_it_waits_out_a_speed_limit_leaves_within_a_tick() {
        // Auto speed-up closing a connection that made it no faster (bugs.d/feat-a3-android-gd3.md): at 1 KB/s its
        // first chunk owes seconds of waiting, and it stayed listed as Downloading until that wait was over.
        let server = hd_mock::MockServer::start().await.unwrap();
        server.put("/f.bin", hd_mock::MockFile::new(hd_mock::pattern(1 << 20, 7)));
        let folder = scratch("leave-limited");
        let control = control();
        let job = job_with(&folder, 32, vec![Arc::new(crate::limit::Limiter::new(Some(1_000)))], &control);
        job.using.store(3, Ordering::SeqCst);
        job.segs.lock().unwrap().take(2).unwrap();
        let mut response = reqwest::get(server.url("/f.bin")).await.unwrap();
        let streaming = {
            let job = job.clone();
            tokio::spawn(async move { job.stream(2, 1, &mut response, Vec::new()).await })
        };
        let receiving = async {
            while job.conns[2].received.load(Ordering::SeqCst) == 0 && !streaming.is_finished() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(5), receiving).await.expect("the connection should receive its first chunk");
        assert!(!streaming.is_finished(), "it ended before it was asked to leave");
        let asked = Instant::now();
        job.using.store(2, Ordering::SeqCst);
        let left = tokio::time::timeout(Duration::from_secs(3), streaming).await;
        assert!(matches!(left, Ok(Ok(Err(Problem::Moved)))), "still waiting out the limit after {:?}", asked.elapsed());
        assert!(asked.elapsed() < job.tuning.tick * 10, "left after {:?}", asked.elapsed());
        assert!(job.progress.downloaded.load(Ordering::SeqCst) > 0, "what it received is written before it leaves");
        drop(job);
    }

    #[tokio::test]
    async fn what_a_connection_got_before_it_changed_source_counts_for_neither() {
        let folder = scratch("joined");
        let job = job(&folder, 32);
        tick(&job, [100_000, 8_000, 8_000]);
        // Connection 0 goes to the second source within a tick: its last bytes were the first one's.
        job.conns[0].join(1);
        tick(&job, [100_000, 8_000, 8_000]);
        assert_eq!((job.source(0).each.load(Ordering::SeqCst), job.source(1).each.load(Ordering::SeqCst)), (100_000, 8_000));
        assert_eq!(job.conns[1].slow_ticks.load(Ordering::SeqCst), 2, "judged against the first one's figure");
        tick(&job, [8_000, 8_000, 8_000]);
        assert_eq!(job.source(1).each.load(Ordering::SeqCst), 8_000);
        // Alone on a source it only just reached, it isn't judged, and that source isn't taken as done.
        job.conns[0].join(0);
        tick(&job, [1, 8_000, 8_000]);
        assert_eq!(job.conns[0].slow_ticks.load(Ordering::SeqCst), 0);
        assert_eq!(job.source(0).each.load(Ordering::SeqCst), 100_000);
        drop(job);
    }

    #[tokio::test]
    async fn a_slow_source_and_the_one_just_left_are_picked_last_however_few_their_connections() {
        for (label, status, avoid) in [("slow", SourceStatus::Slow, None), ("left", SourceStatus::Working, Some(0))] {
            let folder = scratch(&format!("last-{label}"));
            let job = job(&folder, 32);
            job.source(0).set_status(status);
            job.source(1).active.store(2, Ordering::SeqCst);
            assert!(matches!(job.pick(avoid, usize::MAX), Pick::Use(1)), "{label}");
            drop(job);
        }
    }

    /// A connection handed to the first finished source, the fastest, of two.
    async fn went_to_the_faster_finished_one(job: &Arc<Job>) {
        spare(job);
        job.conns[1].source.store(1, Ordering::SeqCst);
        job.conns[2].source.store(2, Ordering::SeqCst);
        tick(job, [100_000, 90_000, 90_000]);
        leave(job, 0);
        leave(job, 1);
        for _ in 0..4 {
            tick(job, [0, 0, 1_000]);
        }
        assert_eq!(moves(job, 2).await, 0);
    }

    #[tokio::test]
    async fn a_finished_source_that_hangs_or_trickles_does_not_keep_the_last_range_from_another() {
        for (label, got) in [("hangs", 0), ("trickles", 100)] {
            let folder = scratch(label);
            let job = job(&folder, 32);
            went_to_the_faster_finished_one(&job).await;
            for _ in 0..6 {
                tick(&job, [0, 0, got]);
            }
            assert!(job.conns[2].handoff.load(Ordering::SeqCst), "{label}");
            assert_eq!(moves(&job, 2).await, 1, "{label}");
            drop(job);
        }
    }

    #[tokio::test]
    async fn a_source_that_did_well_for_a_connection_and_then_slows_is_left_like_any_other() {
        let folder = scratch("later");
        let job = job(&folder, 32);
        went_to_the_faster_finished_one(&job).await;
        for _ in 0..4 {
            tick(&job, [0, 0, 100_000]);
        }
        for _ in 0..8 {
            tick(&job, [0, 0, 100]);
        }
        assert!(job.conns[2].handoff.load(Ordering::SeqCst));
        assert_eq!(job.source(1).each.load(Ordering::SeqCst), 90_000);
        drop(job);
    }

    #[tokio::test]
    async fn a_finished_source_that_turns_the_connection_away_is_not_gone_back_to_before_the_others() {
        // Refused, dropped or stalled there: whatever the finished source had given no longer speaks for it.
        let problems: [(&str, fn() -> Problem); 3] =
            [("refused", || Problem::Refused(None)), ("dropped", || Problem::Transient("reset".into())), ("stalled", || Problem::Stalled)];
        for (label, problem) in problems {
            let folder = scratch(&format!("away-{label}"));
            let job = job(&folder, 32);
            went_to_the_faster_finished_one(&job).await;
            // It never got to receive there.
            job.conns[2].source.store(usize::MAX, Ordering::SeqCst);
            job.source(0).active.fetch_sub(1, Ordering::SeqCst);
            // A refused connection then waits its turn.
            let mut avoid = None;
            let _ = tokio::time::timeout(Duration::from_millis(10), job.handle(2, 0, problem(), &mut avoid)).await;
            *job.source(0).retry_at.lock().unwrap() = None;
            job.hosts.lock().unwrap().clear();
            let Pick::Use(next) = job.pick(avoid, job.conns[2].toward.load(Ordering::SeqCst)) else { panic!("{label}") };
            assert_eq!(next, 1, "{label}");
            drop(job);
        }
    }

    #[tokio::test]
    async fn a_handoff_against_live_connections_or_a_forgotten_figure_starts_the_count_over() {
        let folder = scratch("over");
        let job = job(&folder, 32);
        let let_down = || job.conns[1].let_down.load(Ordering::SeqCst);
        job.conns[1].let_down.store(true, Ordering::SeqCst);
        for _ in 0..4 {
            tick(&job, [100_000, 1_000, 100_000]);
        }
        assert!(job.conns[1].handoff.load(Ordering::SeqCst) && !let_down());
        job.conns[1].let_down.store(true, Ordering::SeqCst);
        job.forget_figures();
        assert!(!let_down());
        drop(job);
    }

    #[tokio::test]
    async fn the_slower_of_two_uneven_connections_is_still_sent_to_the_finished_source() {
        let folder = scratch("uneven");
        let job = job(&folder, 32);
        spare(&job);
        job.conns[1].source.store(1, Ordering::SeqCst);
        job.conns[2].source.store(2, Ordering::SeqCst);
        tick(&job, [100_000, 40_000, 40_000]);
        leave(&job, 0);
        for _ in 0..4 {
            tick(&job, [0, 20_000, 10_000]);
        }
        assert!(job.conns[2].handoff.load(Ordering::SeqCst));
        assert_eq!(job.conns[2].toward.load(Ordering::SeqCst), 0);
        drop(job);
    }

    #[tokio::test]
    async fn a_connection_moved_to_even_out_the_sources_is_not_sent_back_where_it_was() {
        let folder = scratch("even");
        let job = job(&folder, 32);
        spare(&job);
        // Source 0 finishes; the two on source 1 fall due together and both are handed to it.
        tick(&job, [100_000, 1_000, 1_000]);
        leave(&job, 0);
        job.source(0).active.store(0, Ordering::SeqCst);
        job.source(1).active.store(2, Ordering::SeqCst);
        for _ in 0..4 {
            tick(&job, [0, 1_000, 1_000]);
        }
        assert_eq!(moves(&job, 1).await, 0);
        assert_eq!(moves(&job, 2).await, 0);
        job.source(0).active.store(2, Ordering::SeqCst);
        job.source(1).active.store(0, Ordering::SeqCst);
        job.source(2).active.store(0, Ordering::SeqCst);
        tick(&job, [0, 0, 0]);
        let id = (0..3).find(|&id| job.conns[id].moving.load(Ordering::SeqCst)).expect("one is asked to move");
        // What the connection's task does when it is asked to move.
        let src = job.conns[id].source.swap(usize::MAX, Ordering::SeqCst);
        job.unuse(src);
        let mut avoid = None;
        assert!(job.handle(id, src, Problem::Moved, &mut avoid).await);
        let Pick::Use(to) = job.pick(avoid, job.conns[id].toward.load(Ordering::SeqCst)) else { panic!("nothing to pick") };
        assert_ne!(to, 0);
        drop(job);
    }

    /// Connections 1 and 2, on the second source, falling due in the same tick after the first source is done, with a
    /// third at `url`, done too, that gave `third` a tick; `arrange` sets up the rest. Returns where each goes.
    async fn two_due_with_two_sources_done(label: &str, per_server: u32, url: &str, third: u64, arrange: impl FnOnce(&Job)) -> [usize; 2] {
        let folder = scratch(label);
        let job = job(&folder, per_server);
        add_source(&job, url);
        job.source(1).active.store(2, Ordering::SeqCst);
        tick(&job, [100_000, 1_000, 1_000]);
        leave(&job, 0);
        job.source(2).each.store(third, Ordering::SeqCst);
        arrange(&job);
        for _ in 0..4 {
            tick(&job, [0, 1_000, 1_000]);
        }
        assert!(job.conns[1].handoff.load(Ordering::SeqCst) && job.conns[2].handoff.load(Ordering::SeqCst), "{label}");
        let mut result = [0; 2];
        for (n, id) in [1, 2].into_iter().enumerate() {
            // It gives up its place before it picks, as its task does.
            job.unuse(1);
            result[n] = moves(&job, id).await;
        }
        // Each is judged where it went: that is the finished source it was sent to.
        for (id, to) in [(1, result[0]), (2, result[1])] {
            assert_eq!(job.conns[id].toward.load(Ordering::SeqCst), to, "{label}");
        }
        drop(job);
        result
    }

    #[tokio::test]
    async fn slow_connections_due_at_once_spread_over_the_finished_sources() {
        let spare = "http://spare.test/f.bin";
        let on_their_way = |job: &Job| job.source(2).active.store(1, Ordering::SeqCst);
        let none = |_: &Job| {};
        // The faster of the two first, the other for the second one.
        assert_eq!(two_due_with_two_sources_done("spread", 32, spare, 80_000, none).await, [0, 2]);
        assert_eq!(two_due_with_two_sources_done("faster", 32, spare, 200_000, none).await, [2, 0]);
        // One already on its way to a finished source counts for it.
        assert_eq!(two_due_with_two_sources_done("busy", 32, spare, 200_000, on_their_way).await, [0, 2]);
        // One that gave too little to show these slow is no place to send them for what it gave.
        assert_eq!(two_due_with_two_sources_done("little", 32, spare, 4_000, none).await, [0, 0]);
    }

    #[tokio::test]
    async fn slow_connections_are_spread_only_to_finished_sources_whose_server_has_a_place() {
        // The third's server is at its limit with another source's connection on it: neither is sent there.
        let capped = |job: &Job| {
            add_source(job, "http://spare.test/other.bin");
            job.source(3).active.store(1, Ordering::SeqCst);
            let limit = HostLimit { cap: 1, until: Instant::now() + Duration::from_secs(60) };
            job.hosts.lock().unwrap().insert(job.source(2).host.clone(), limit);
        };
        assert_eq!(two_due_with_two_sources_done("spread-capped", 32, "http://spare.test/f.bin", 80_000, capped).await, [0, 0]);
        // The third shares the slow ones' server, two at most: the places they leave there are theirs to take.
        let shared = "http://slow.test/other.bin";
        assert_eq!(two_due_with_two_sources_done("shared", 2, shared, 200_000, |_| {}).await, [2, 0]);
        let on_their_way = |job: &Job| job.source(0).active.store(1, Ordering::SeqCst);
        assert_eq!(two_due_with_two_sources_done("shared-both", 2, shared, 200_000, on_their_way).await, [2, 2]);
    }

    #[tokio::test]
    async fn a_connection_not_asked_to_leave_keeps_its_place_when_finished_sources_are_weighed() {
        let folder = scratch("stays");
        let job = job(&folder, 32);
        spare(&job);
        add_source(&job, "http://spare.test/other.bin");
        // Connection 0 stays on the spare server's other source, which is at its limit with it.
        job.conns[0].source.store(3, Ordering::SeqCst);
        job.source(3).active.store(1, Ordering::SeqCst);
        let limit = HostLimit { cap: 1, until: Instant::now() + Duration::from_secs(60) };
        job.hosts.lock().unwrap().insert(job.source(2).host.clone(), limit);
        assert_eq!(job.finished_for(1, 1, &[(0, 100_000), (2, 200_000)], 1_000), 0);
        drop(job);
    }

    #[tokio::test]
    async fn slow_connections_are_not_spread_to_a_finished_source_far_behind_the_best() {
        let spare = "http://spare.test/f.bin";
        // A quarter of what the best one gave is still worth spreading to; less isn't.
        assert_eq!(two_due_with_two_sources_done("quarter", 32, spare, 25_000, |_| {}).await, [0, 2]);
        assert_eq!(two_due_with_two_sources_done("behind", 32, spare, 20_000, |_| {}).await, [0, 0]);
        // Within a quarter of the best, but its figure doesn't show this connection slow.
        let folder = scratch("no-better");
        let job = job(&folder, 32);
        add_source(&job, spare);
        job.source(0).active.store(1, Ordering::SeqCst);
        assert_eq!(job.finished_for(1, 1, &[(0, 100_000), (2, 50_000)], 20_000), 0);
        drop(job);
    }

    #[tokio::test]
    async fn a_refusal_where_it_was_sent_stops_that_source_coming_first() {
        let folder = scratch("sent");
        let job = job(&folder, 32);
        two_finished(&job, 1_000);
        assert_eq!(moves(&job, 2).await, 1);
        job.conns[2].source.store(usize::MAX, Ordering::SeqCst);
        job.unuse(1);
        let mut avoid = Some(2);
        // A refused connection then waits its turn.
        let _ = tokio::time::timeout(Duration::from_millis(10), job.handle(2, 1, Problem::Refused(None), &mut avoid)).await;
        job.hosts.lock().unwrap().clear();
        assert!(matches!(job.pick(avoid, job.conns[2].toward.load(Ordering::SeqCst)), Pick::Use(0)));
        drop(job);
    }

    #[tokio::test]
    async fn the_one_more_try_after_a_refusals_wait_takes_one_slow_connection() {
        let folder = scratch("probe");
        let job = job(&folder, 32);
        job.source(0).active.store(1, Ordering::SeqCst);
        host_cap(&job, 1, Instant::now());
        job.source(1).active.store(2, Ordering::SeqCst);
        job.source(1).set_status(SourceStatus::Slow);
        for _ in 0..4 {
            tick(&job, [100_000, 1_000, 1_000]);
        }
        let flagged = |id: usize| job.conns[id].handoff.load(Ordering::SeqCst);
        assert_eq!([flagged(1), flagged(2)], [true, false]);
        drop(job);
    }

    #[tokio::test]
    async fn two_handed_off_for_different_reasons_in_one_tick_open_on_different_finished_sources() {
        for first in [1, 2] {
            let folder = scratch(&format!("reasons-{first}"));
            let job = job(&folder, 32);
            spare(&job);
            job.source(1).active.store(2, Ordering::SeqCst);
            tick(&job, [100_000, 100_000, 100_000]);
            leave(&job, 0);
            // Connection 1 is far slower than the one left beside it; 2 is slow only against the finished source.
            for _ in 0..4 {
                tick(&job, [0, 1_000, 20_000]);
            }
            assert!(job.conns[1].handoff.load(Ordering::SeqCst) && job.conns[2].handoff.load(Ordering::SeqCst));
            assert_eq!(job.conns[1].toward.load(Ordering::SeqCst), usize::MAX);
            assert_eq!(job.conns[2].toward.load(Ordering::SeqCst), 0);
            let mut went = [0; 3];
            for id in [first, 3 - first] {
                job.unuse(1);
                went[id] = moves(&job, id).await;
            }
            assert_eq!([went[1], went[2]], [2, 0], "{first} first");
            drop(job);
        }
    }

    #[tokio::test]
    async fn a_server_past_its_refusal_wait_is_sent_one_slow_connection() {
        // The finished first source's server turned connections away and has one on another of its sources; its wait
        // is over, so it takes one more, not two.
        let refused = |job: &Job| {
            add_source(job, "http://fast.test/other.bin");
            job.source(3).set_status(SourceStatus::Slow);
            job.source(3).active.store(1, Ordering::SeqCst);
            job.source(2).active.store(1, Ordering::SeqCst);
            host_cap(job, 1, Instant::now());
        };
        assert_eq!(two_due_with_two_sources_done("past-wait", 32, "http://spare.test/f.bin", 80_000, refused).await, [0, 2]);
    }

    #[tokio::test]
    async fn a_connection_that_does_well_where_it_ended_up_starts_its_let_downs_over() {
        let folder = scratch("episode");
        let job = job(&folder, 32);
        went_to_the_faster_finished_one(&job).await;
        // Let down there: handed on toward the other finished source, but it ends up back on the spare one, and does
        // well.
        for _ in 0..6 {
            tick(&job, [0, 0, 0]);
        }
        assert!(job.conns[2].handoff.load(Ordering::SeqCst) && job.conns[2].let_down.load(Ordering::SeqCst));
        assert_eq!(job.conns[2].toward.load(Ordering::SeqCst), 1);
        job.conns[2].source.store(usize::MAX, Ordering::SeqCst);
        job.unuse(0);
        job.conns[2].join(2);
        for _ in 0..3 {
            tick(&job, [0, 0, 100_000]);
        }
        assert!(!job.conns[2].let_down.load(Ordering::SeqCst));
        assert_eq!(job.conns[2].toward.load(Ordering::SeqCst), usize::MAX);
        drop(job);
    }

    #[tokio::test]
    async fn a_connection_that_can_no_longer_be_placed_frees_nothing_for_the_next() {
        let folder = scratch("stuck");
        let job = job(&folder, 32);
        // A third source on the slow one's server, which has since been limited to fewer than are on it: leaving
        // makes room only once two have left.
        let saved = SavedSource { url: "http://slow.test/other.bin".into(), validator: None, enabled: true, status: SourceStatus::Working };
        job.sources.write().unwrap().push(Source::new(saved).unwrap());
        job.source(0).set_status(SourceStatus::FileChanged);
        job.source(1).set_status(SourceStatus::Slow);
        job.source(1).active.store(2, Ordering::SeqCst);
        job.hosts.lock().unwrap().insert(job.source(1).host.clone(), HostLimit { cap: 1, until: Instant::now() + Duration::from_secs(60) });
        job.conns[1].handoff.store(true, Ordering::SeqCst);
        assert!(!job.can_take_over(1));
        drop(job);
    }

    #[tokio::test]
    async fn a_connection_a_finished_server_turned_away_tries_it_again_before_a_slow_mirror() {
        // The first source is done and turned away the connection sent to it; the second is marked Slow and has fewer
        // connections. Past the refusal's wait the first is tried again, not the slow one it was handed off from.
        let folder = scratch("refused-not-slow");
        let job = job(&folder, 32);
        job.source(0).active.store(2, Ordering::SeqCst);
        job.source(1).active.store(1, Ordering::SeqCst);
        job.source(1).set_status(SourceStatus::Slow);
        job.conns[2].toward.store(0, Ordering::SeqCst);
        let mut avoid = Some(1);
        let _ = tokio::time::timeout(Duration::from_millis(10), job.handle(2, 0, Problem::Refused(None), &mut avoid)).await;
        job.hosts.lock().unwrap().clear();
        assert!(matches!(job.pick(avoid, job.conns[2].toward.load(Ordering::SeqCst)), Pick::Use(0)));
        drop(job);
    }

    /// A download over one source with a ceiling of `cap` connections, measured every `every` ticks, driven by hand.
    fn speed_job(label: &str, cap: usize, every: u32) -> (crate::scratch::Scratch, Arc<Job>) {
        speed_job_of(label, cap, every, 1 << 30)
    }

    fn speed_job_of(label: &str, cap: usize, every: u32, size: u64) -> (crate::scratch::Scratch, Arc<Job>) {
        speed_job_under(label, cap, every, size, Vec::new(), &control())
    }

    /// `speed_job_of` under speed limits, with `control` kept alive (a dropped one reads as stopped).
    fn speed_job_under(
        label: &str,
        cap: usize,
        every: u32,
        size: u64,
        limits: Vec<Arc<crate::limit::Limiter>>,
        control: &Control,
    ) -> (crate::scratch::Scratch, Arc<Job>) {
        let folder = scratch(&format!("speed-{label}"));
        let saved = SavedSource { url: "http://one.test/f.bin".into(), validator: None, enabled: true, status: SourceStatus::Working };
        let dest = folder.join("f.bin");
        let file = File::create(part_path(&dest)).unwrap();
        let tick = Duration::from_millis(100);
        let tuning = Tuning { tick, slow_after: Duration::from_secs(60), speed_up_every: Some(tick * every), ..Tuning::default() };
        let state = ResumeState {
            url: saved.url.clone(),
            dest,
            size: Some(size),
            resumable: true,
            segments: Vec::new(),
            sources: Vec::new(),
            announced: None,
            server_date: None,
        };
        let req = Request { connections_per_server: 32, retries: 3, limits, ..Request::default() };
        let segs = Segments::new(size, tuning.min_split);
        let job = Job::new(&crate::http::client(), &req, tuning, state, vec![saved], file, segs, Progress::new(), control, false, cap);
        // No task runs here: the tests stand in for the connections.
        job.conns.iter().for_each(|c| c.running.store(true, Ordering::SeqCst));
        job.speed_up.lock().unwrap().warm = true;
        (folder, job)
    }

    /// One measuring period of `every` ticks with the connections in use receiving, each tick, `total(n)` between them
    /// (n of them receiving). Waits each tick out, as the measuring goes by the clock (stopped: the tests set it).
    async fn speed_period(job: &Arc<Job>, every: u32, total: impl Fn(usize) -> u64) {
        for _ in 0..every {
            let n = job.allowed();
            for (id, c) in job.conns.iter().enumerate() {
                c.source.store(if id < n { 0 } else { usize::MAX }, Ordering::SeqCst);
            }
            job.taken.fetch_add(total(n), Ordering::SeqCst);
            tokio::time::sleep(job.tuning.tick).await;
            job.tick();
        }
    }

    /// `speed_period`, with every connection in use waiting on a speed limit the whole time.
    async fn held_period(job: &Arc<Job>, every: u32, total: impl Fn(usize) -> u64) {
        for _ in 0..every {
            let n = job.allowed() as u64;
            job.held.fetch_add(n * job.tuning.tick.as_nanos() as u64, Ordering::SeqCst);
            speed_period(job, 1, &total).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_adds_none_while_a_speed_limit_holds_it() {
        let (_folder, job) = speed_job("held", 32, 3);
        // A limited speed swings: a tenth more, a quarter less, back again. None of it is a reason to add.
        for total in [400_000, 480_000, 250_000, 240_000, 500_000, 230_000, 260_000, 600_000] {
            held_period(&job, 3, |_| total).await;
            assert_eq!(speed_up(&job), (4, SPEED_UP_LIMITED), "{total}");
        }
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_adds_none_while_each_chunk_waits_longer_than_its_period() {
        // At 5 KB/s, a 64 KB chunk waits about 13 s, longer than the 5 s period; four of them waiting in turn take 52 s.
        // Counted only when a chunk's wait ended, the periods in between read as not held, and their swings (nothing
        // taken, then a whole chunk) added a 5th (bugs.md, 2026-12-12).
        let control = control();
        let limits = vec![Arc::new(crate::limit::Limiter::new(Some(5_000)))];
        let (_folder, job) = speed_job_under("held-long-wait", 32, 50, 1 << 30, limits, &control);
        let waiting: Vec<_> = (0..4)
            .map(|id| {
                job.conns[id].source.store(0, Ordering::SeqCst);
                let job = job.clone();
                tokio::spawn(async move {
                    let (source, mut stop, mut buf) = (job.source(0), job.stop.clone(), Vec::new());
                    while job.wait_on_limits(id, &source, 64 * 1024, &mut buf, &mut stop).await.is_ok() {
                        job.taken.fetch_add(64 * 1024, Ordering::SeqCst);
                    }
                })
            })
            .collect();
        for period in 0..12 {
            for _ in 0..50 {
                tokio::time::sleep(job.tuning.tick).await;
                job.tick();
            }
            assert_eq!(speed_up(&job), (4, SPEED_UP_LIMITED), "period {period}");
        }
        waiting.iter().for_each(|w| w.abort());
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_closes_the_one_it_added_once_a_speed_limit_holds_it() {
        let (_folder, job) = speed_job("held-added", 32, 3);
        speed_period(&job, 3, |_| 400_000).await;
        assert_eq!(job.allowed(), 5);
        // Faster by a quarter, but only because the limit's saved-up quarter second came in.
        held_period(&job, 3, |_| 500_000).await;
        assert_eq!(speed_up(&job), (4, SPEED_UP_LIMITED));
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_counts_a_limit_that_holds_it_only_a_little_as_none() {
        let (_folder, job) = speed_job("held-little", 32, 3);
        // Waiting under a tenth of the time: a limit near the line's speed, not holding it.
        for _ in 0..3 {
            job.held.fetch_add(job.tuning.tick.as_nanos() as u64 * 4 * 9 / 100, Ordering::SeqCst);
            speed_period(&job, 1, |_| 400_000).await;
        }
        assert_eq!(speed_up(&job), (5, SPEED_UP_ADDING));
        // Just over a tenth of the four connections' time: held.
        let (_folder, job) = speed_job("held-tenth", 32, 3);
        for _ in 0..3 {
            job.held.fetch_add(job.tuning.tick.as_nanos() as u64 * 4 * 11 / 100, Ordering::SeqCst);
            speed_period(&job, 1, |_| 400_000).await;
        }
        assert_eq!(speed_up(&job), (4, SPEED_UP_LIMITED));
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn a_changed_speed_limit_leaves_a_download_at_its_ceiling_done() {
        let (_folder, job) = speed_job("limit-changed-ceiling", 4, 3);
        job.speed_up_again();
        assert_eq!(speed_up(&job), (4, SPEED_UP_DONE));
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn a_changed_speed_limit_starts_auto_speed_up_over() {
        let (_folder, job) = speed_job("limit-changed", 32, 3);
        held_period(&job, 3, |_| 400_000).await;
        assert_eq!(speed_up(&job), (4, SPEED_UP_LIMITED));
        job.speed_up_again();
        assert_eq!(speed_up(&job), (4, SPEED_UP_ADDING));
        speed_period(&job, 3, |n| n as u64 * 200_000).await;
        assert_eq!(job.allowed(), 4, "the first period after the change only warms up");
        speed_period(&job, 3, |n| n as u64 * 200_000).await;
        assert_eq!(speed_up(&job), (5, SPEED_UP_ADDING));
        // A change while the one added is still to be judged closes it: it would be judged against the old speed.
        job.speed_up_again();
        assert_eq!(speed_up(&job), (4, SPEED_UP_ADDING));
        drop(job);
    }

    fn speed_up(job: &Job) -> (usize, u8) {
        (job.progress.using.load(Ordering::SeqCst), job.progress.speed_up.load(Ordering::SeqCst))
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_starts_with_four_and_adds_one_while_each_makes_it_faster() {
        let (_folder, job) = speed_job("adds", 7, 3);
        assert_eq!(job.allowed(), 4);
        assert_eq!(speed_up(&job), (4, SPEED_UP_ADDING));
        // Each connection gets as much as the others: a server that limits each connection, not the line.
        for want in 5..=7 {
            speed_period(&job, 3, |n| n as u64 * 100_000).await;
            assert_eq!(job.allowed(), want);
        }
        speed_period(&job, 3, |n| n as u64 * 100_000).await;
        assert_eq!(job.allowed(), 7, "never past the ceiling");
        assert_eq!(speed_up(&job), (7, SPEED_UP_DONE));
        assert_eq!(job.progress.allowed.load(Ordering::SeqCst), 7, "the ceiling stays what the window shows");
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_closes_the_one_that_made_it_no_faster_and_stops_adding() {
        let (_folder, job) = speed_job("stops", 32, 3);
        // The line gives 400 KB a tick however many share it.
        speed_period(&job, 3, |_| 400_000).await;
        assert_eq!(job.allowed(), 5);
        speed_period(&job, 3, |_| 400_000).await;
        assert_eq!(job.allowed(), 4, "the fifth made it no faster");
        assert_eq!(speed_up(&job), (4, SPEED_UP_DONE));
        for _ in 0..3 {
            speed_period(&job, 3, |_| 400_000).await;
        }
        assert_eq!(job.allowed(), 4, "no more tries while the speed holds");
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_ups_first_period_is_only_a_warm_up() {
        let (_folder, job) = speed_job("warm", 32, 3);
        job.speed_up.lock().unwrap().warm = false;
        speed_period(&job, 3, |_| 100_000).await;
        assert_eq!(job.allowed(), 4);
        speed_period(&job, 3, |_| 400_000).await;
        assert_eq!(job.allowed(), 5, "measured from the second period");
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_wants_a_tenth_more_for_each_one_added() {
        let (_folder, job) = speed_job("tenth", 32, 3);
        speed_period(&job, 3, |_| 400_000).await;
        speed_period(&job, 3, |_| 439_000).await;
        assert_eq!(job.allowed(), 4, "under 10% faster");
        let (_folder, job) = speed_job("tenth-ok", 32, 3);
        speed_period(&job, 3, |_| 400_000).await;
        speed_period(&job, 3, |_| 441_000).await;
        assert_eq!(job.allowed(), 6, "over 10% faster");
        let (_folder, job) = speed_job("tenth-exact", 32, 3);
        speed_period(&job, 3, |_| 400_000).await;
        speed_period(&job, 3, |_| 440_000).await;
        assert_eq!(job.allowed(), 6, "at least 10% faster: a tenth exactly counts");
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_tries_again_once_the_speed_drops_by_a_quarter() {
        let (_folder, job) = speed_job("again", 32, 3);
        speed_period(&job, 3, |_| 400_000).await;
        speed_period(&job, 3, |_| 400_000).await;
        assert_eq!(speed_up(&job), (4, SPEED_UP_DONE));
        speed_period(&job, 3, |_| 320_000).await;
        assert_eq!(job.allowed(), 4, "a fifth slower is no reason");
        speed_period(&job, 3, |_| 290_000).await;
        assert_eq!(speed_up(&job), (4, SPEED_UP_DONE), "once is a dip");
        speed_period(&job, 3, |_| 400_000).await;
        speed_period(&job, 3, |_| 290_000).await;
        assert_eq!(speed_up(&job), (4, SPEED_UP_DONE), "a dip, the speed back, and another dip");
        speed_period(&job, 3, |_| 290_000).await;
        assert_eq!(speed_up(&job), (5, SPEED_UP_ADDING), "twice in a row");
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_adds_none_once_what_is_left_comes_in_within_two_periods() {
        // 400 KB a tick is 4 MB/s, 1.2 MB a period: 2.4 MB left would be in within two.
        let (_folder, job) = speed_job_of("end", 32, 3, 2_400_000);
        speed_period(&job, 3, |_| 400_000).await;
        assert_eq!(speed_up(&job), (4, SPEED_UP_DONE));
        let (_folder, job) = speed_job_of("not-end", 32, 3, 2_400_001);
        speed_period(&job, 3, |_| 400_000).await;
        assert_eq!(speed_up(&job), (5, SPEED_UP_ADDING));
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_adds_none_while_a_connection_in_use_receives_nothing() {
        // A server that turns the rest away, or ranges running out at the end: one more would only wait.
        let (_folder, job) = speed_job("waiting", 32, 3);
        for _ in 0..3 {
            job.taken.fetch_add(300_000, Ordering::SeqCst);
            job.conns.iter().enumerate().for_each(|(id, c)| c.source.store(if id < 3 { 0 } else { usize::MAX }, Ordering::SeqCst));
            tokio::time::sleep(job.tuning.tick).await;
            job.tick();
        }
        assert_eq!(speed_up(&job), (4, SPEED_UP_DONE));
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_still_adds_when_a_connection_is_between_ranges_as_the_period_ends() {
        // All four receive through the period; at its last tick one has just finished a range and not yet joined the
        // next. That is a moment, not a connection that receives nothing.
        let (_folder, job) = speed_job("between", 32, 3);
        for tick in 0..3 {
            job.taken.fetch_add(400_000, Ordering::SeqCst);
            let receiving = if tick == 2 { 3 } else { 4 };
            job.conns.iter().enumerate().for_each(|(id, c)| c.source.store(if id < receiving { 0 } else { usize::MAX }, Ordering::SeqCst));
            tokio::time::sleep(job.tuning.tick).await;
            job.tick();
        }
        assert_eq!(speed_up(&job), (5, SPEED_UP_ADDING));
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_measures_the_one_it_added_from_when_it_receives() {
        // The fifth takes two ticks to connect. Counted from its start, those ticks at four's speed would hide its
        // gain (25% once in, 8% over the whole period) and it would be closed.
        let (_folder, job) = speed_job("joins", 32, 3);
        speed_period(&job, 3, |n| n as u64 * 100_000).await;
        assert_eq!(speed_up(&job), (5, SPEED_UP_ADDING));
        for _ in 0..2 {
            job.taken.fetch_add(400_000, Ordering::SeqCst);
            job.conns.iter().enumerate().for_each(|(id, c)| c.source.store(if id < 4 { 0 } else { usize::MAX }, Ordering::SeqCst));
            tokio::time::sleep(job.tuning.tick).await;
            job.tick();
        }
        speed_period(&job, 3, |n| n as u64 * 100_000).await;
        assert_eq!(speed_up(&job), (6, SPEED_UP_ADDING));
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn auto_speed_up_closes_one_it_added_that_never_receives() {
        // A server that turns the fifth away: it waits one period for it to come in, then judges it as it is.
        let (_folder, job) = speed_job("never", 32, 3);
        speed_period(&job, 3, |n| n as u64 * 100_000).await;
        assert_eq!(speed_up(&job), (5, SPEED_UP_ADDING));
        for _ in 0..9 {
            job.taken.fetch_add(400_000, Ordering::SeqCst);
            job.conns.iter().enumerate().for_each(|(id, c)| c.source.store(if id < 4 { 0 } else { usize::MAX }, Ordering::SeqCst));
            tokio::time::sleep(job.tuning.tick).await;
            job.tick();
        }
        assert_eq!(speed_up(&job), (4, SPEED_UP_DONE));
        drop(job);
    }

    #[tokio::test(start_paused = true)]
    async fn connections_set_by_hand_end_auto_speed_up() {
        let (_folder, job) = speed_job("hand", 32, 3);
        job.inbox.lock().unwrap().push(Command::SetConnections(6));
        speed_period(&job, 3, |n| n as u64 * 100_000).await;
        speed_period(&job, 3, |n| n as u64 * 100_000).await;
        assert_eq!(job.allowed(), 6);
        assert_eq!(speed_up(&job), (6, SPEED_UP_OFF));
        assert_eq!(job.progress.allowed.load(Ordering::SeqCst), 6);
        drop(job);
    }

    #[tokio::test]
    async fn without_auto_speed_up_a_download_uses_the_number_it_was_given() {
        for (label, every, sequential) in [("off", None, false), ("one", Some(Duration::from_secs(5)), true)] {
            let folder = scratch(&format!("speed-{label}"));
            let saved = SavedSource { url: "http://one.test/f.bin".into(), validator: None, enabled: true, status: SourceStatus::Working };
            let dest = folder.join("f.bin");
            let file = File::create(part_path(&dest)).unwrap();
            let tuning = Tuning { speed_up_every: every, ..Tuning::default() };
            let state = ResumeState { url: saved.url.clone(), dest, size: Some(1 << 30), resumable: true, segments: Vec::new(), sources: Vec::new(), announced: None, server_date: None };
            let segs = Segments::new(1 << 30, tuning.min_split);
            let job = Job::new(&crate::http::client(), &Request::default(), tuning, state, vec![saved], file, segs, Progress::new(), &control(), sequential, 8);
            assert_eq!(job.allowed(), if sequential { 1 } else { 8 }, "{label}");
            assert_eq!(job.progress.speed_up.load(Ordering::SeqCst), SPEED_UP_OFF, "{label}");
            drop(job);
        }
    }
}
