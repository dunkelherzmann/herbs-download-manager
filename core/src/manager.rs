//! The download list (SPECIFICATION.md §2.2, §10): every download the user added, saved in `downloads.json`, each
//! running on the engine (`transfer`) when started. The apps ask for `rows()` a few times a second to draw the list.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::format::{self, FileKind};
use crate::limit::Limiter;
use crate::schedule::{Event, WhenDone};
use crate::settings::{SetAside, Settings};
use crate::transfer::{self, Control, Outcome, Progress, Request, ResumeState, Tuning};

mod app_trash;
mod retry;
mod torrent;
mod unpack;
pub use app_trash::TrashItem;
pub use torrent::{NewTorrent, TorrentEntry, TorrentFile, TorrentView, is_torrent_link};
pub use unpack::{PasswordAsk, Unpacking};

/// Where a download stands. Only Waiting, Paused, Finished and Failed are saved; a download that was running when
/// the app quit or crashed comes back Paused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Waiting,
    Connecting,
    Downloading,
    /// Every byte is in; the file is being flushed to disk and given its name (instead of sitting at 99%).
    Finishing,
    Paused,
    Finished,
    Failed(String),
}

impl Status {
    pub fn is_running(&self) -> bool {
        matches!(self, Status::Connecting | Status::Downloading | Status::Finishing)
    }
}

/// What the system calls the place deleted files go, for messages: the Recycle Bin on Windows, the Trash elsewhere.
pub const TRASH: &str = if cfg!(windows) { "Recycle Bin" } else { "Trash" };

/// `TRASH` in the language in use.
pub fn trash_name() -> String {
    crate::language::text(if cfg!(windows) { "trash.recycleBin" } else { "trash.trash" })
}

/// One download as saved.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub url: String,
    #[serde(default)]
    pub mirrors: Vec<String>,
    pub folder: PathBuf,
    /// The file name, once known (from the user or the server).
    pub name: Option<String>,
    /// The final path, once the first response chose it.
    pub dest: Option<PathBuf>,
    pub size: Option<u64>,
    pub downloaded: u64,
    pub status: Status,
    pub connections: u32,
    pub connections_per_server: u32,
    pub retries: u32,
    /// Seconds since 1970.
    pub added: u64,
    pub finished: Option<u64>,
    /// Paused by quitting the app while it ran: it starts again at the next launch (§10).
    #[serde(default)]
    pub resume_at_launch: bool,
    /// This download's own speed limit in bytes per second (the Options tab), on top of S5.
    #[serde(default)]
    pub speed_limit: Option<u64>,
    /// The checksum to verify (the Options tab, §6).
    #[serde(default)]
    pub checksum: Option<crate::checksum::Checksum>,
    /// What the check found: "SHA-256 matches (f.bin.sha256)", or for a finished file checked later, a mismatch.
    #[serde(default)]
    pub verified: Option<String>,
    /// The host that asked for a user name and password when it last ran (enhancements.md: links that need a login).
    #[serde(default)]
    pub needs_login: Option<String>,
    /// The user's own note on it (the Note column, found by the search).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The most connections it received data on at once, over its runs (the Connections column while it isn't
    /// running); none before it ever received data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_connections: Option<u32>,
    /// How many of its sources (link and mirrors) gave it data, over its runs (the Mirrors column while it isn't
    /// running).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_sources: Option<u32>,
    /// A streamed video (an HLS playlist, §15): its pieces are downloaded and joined into one MP4.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stream: bool,
    /// A stream's quality and sound track, fixed when it was added; none (older lists) is the best and the stream's
    /// own sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<crate::media::StreamChoice>,
    /// How the browser asked for it (its User-Agent and page), when the extension handed it over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dress: Option<transfer::Dress>,
    /// A torrent (§19): a magnet link or a `.torrent` file, run on the torrent engine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub torrent: Option<TorrentEntry>,
    /// Where unpacking it stands, once it was asked for (§20).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unpack: Option<Unpacking>,
    /// Files picked from inside a zip online (§22): only their parts are downloaded, then unpacked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zip: Option<crate::unpack::remote::Pick>,
    /// Its folder was chosen when it was added, or its file was moved by hand: S31 leaves it where it is (§21).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stays: bool,
    /// The folder it was saved in before S31 moved it into its category's folder (§21).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_in: Option<PathBuf>,
    /// Its S31 move under way (§21): the whole file and where it goes, saved before it moves, so a launch after the
    /// app was killed mid-move (a copy, on Android's shared storage) finds it finished and moves it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moving: Option<(PathBuf, PathBuf)>,
    /// Its own proxy, for it and its mirrors (Part II §9.2): the system's unless set on the Options tab.
    #[serde(default, skip_serializing_if = "crate::http::DownloadProxy::is_system")]
    pub proxy: crate::http::DownloadProxy,
}

/// The round of retries the queue waits for (§11.2): "retry 2 of 3 in 4:12" for 2 of the 3 failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetryRound {
    /// The round's number, 1 for the first retry.
    pub number: u32,
    /// Q6: how many rounds there are.
    pub times: u32,
    pub failed: usize,
    pub to_retry: usize,
    /// The wait left, as "4:12".
    pub wait: String,
}

/// What the list shows for one download.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: u64,
    pub name: String,
    pub kind: FileKind,
    /// Its category: the sidebar's group it counts in (§21).
    pub category: crate::categories::Id,
    pub status: Status,
    /// L2, e.g. "Downloading 47%".
    pub status_text: String,
    pub downloaded: u64,
    pub size: Option<u64>,
    /// 0.0–1.0, `None` while the size is unknown.
    pub fraction: Option<f64>,
    /// Bytes per second, 0 when not running.
    pub speed: u64,
    /// Seconds, when running with a known size and speed.
    pub time_left: Option<u64>,
    pub active_connections: u32,
    pub allowed_connections: u32,
    pub sources_in_use: u32,
    pub sources_known: u32,
    /// L6 and L7 as the list shows them: live while it runs ("6 / 32", "1 / 3"), what it used when not ("14",
    /// "2 of 3"), and the number the columns sort by.
    pub connections_text: String,
    pub mirrors_text: String,
    pub connections_sort: u32,
    pub mirrors_sort: u32,
    pub added: u64,
    pub finished: Option<u64>,
    pub folder: PathBuf,
    pub url: String,
    pub path: Option<PathBuf>,
    /// While running: each source with connections now, as "host — N connections" for the Connections menu.
    pub live: Vec<String>,
    /// False when it runs on a source that can't resume: pausing it means starting over.
    pub resumable: bool,
    /// A failed download's host that asks for a user name and password.
    pub needs_login: Option<String>,
    /// The user's note, "" for none.
    pub note: String,
    /// The folder a finished archive was unpacked into: Show in Finder shows it (§20).
    pub unpacked: Option<PathBuf>,
    /// Unpacking it failed: `status_text` says why, and Android's row says it in red (§20).
    pub unpack_failed: bool,
    /// The share of the archive read while it unpacks, for Android's slim bar under the row (§20).
    pub unpack_percent: Option<u8>,
}

impl Row {
    /// The search (T10): whether the name, the link or the note contains `text`, ignoring case; blank text matches
    /// every row.
    pub fn matches(&self, text: &str) -> bool {
        search_matches(text, &[&self.name, &self.url, &self.note])
    }
}

/// Whether any of `fields` contains `text`, ignoring case; blank text matches.
pub fn search_matches(text: &str, fields: &[&str]) -> bool {
    let needle = text.trim().to_lowercase();
    needle.is_empty() || fields.iter().any(|s| s.to_lowercase().contains(&needle))
}

/// What `add` needs.
#[derive(Clone, Debug, Default)]
pub struct NewDownload {
    pub url: String,
    pub mirrors: Vec<String>,
    pub folder: PathBuf,
    pub name: Option<String>,
    pub connections: u32,
    pub connections_per_server: u32,
    pub retries: u32,
    /// Start now; otherwise it waits in the queue.
    pub start: bool,
    /// The size the server gave when the link was checked, if it was.
    pub size: Option<u64>,
    /// The early download New Download started for this link (`start_early`), adopted instead of starting afresh.
    pub early: Option<u64>,
    /// A streamed video's playlist (§15), even when its address doesn't end in `.m3u8`.
    pub stream: bool,
    /// A stream's quality and sound track; `None` takes Settings' (S13, S14).
    pub choice: Option<crate::media::StreamChoice>,
    /// How the browser asked for it (the extension): its User-Agent and page.
    pub dress: Option<transfer::Dress>,
    /// Files picked from inside a zip online (§22): only their parts are downloaded. Never a mirror of another.
    pub zip: Option<crate::unpack::remote::Pick>,
    /// Its folder was chosen in New Download or Add Links: it stays there when it finishes (S31, §21).
    pub stays: bool,
}

/// The folder S31 moves a download's file into once it finishes (§21), or `None` when it stays where it was saved:
/// S31 is off, its folder was chosen when it was added (or it was moved by hand), it's a torrent (it shares from
/// where it is), or no category takes it (Other).
fn sorted_folder(e: &Entry, s: &Settings) -> Option<PathBuf> {
    if !s.categories.move_finished || e.stays || e.torrent.is_some() {
        return None;
    }
    let name = e
        .dest
        .as_ref()
        .and_then(|d| d.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .or_else(|| e.name.clone())
        .unwrap_or_else(|| name_from_url(&e.url));
    let id = s.categories.of(&name, &e.url, e.dress.as_ref().and_then(|d| d.referer.as_deref()));
    // Named after it in the folder it was saved in (S1's): one moved there keeps its first folder as the base.
    Some(s.categories.get(&id)?.folder(e.saved_in.as_deref().unwrap_or(&e.folder)))
}

/// The first id of an early download.
const EARLY_IDS: u64 = 1 << 48;

/// How a download's file is saved, from its choice: only its sound, as MP3, as MKV, and the section it holds. A
/// choice of none (Settings' own for a stream) saves it as it comes.
fn output_of(choice: Option<&crate::media::StreamChoice>) -> (bool, bool, bool, Option<(u32, u32)>) {
    choice.map_or((false, false, false, None), |c| {
        let sound_only = c.sound_only || c.mp3;
        (sound_only, c.mp3, c.mkv && !sound_only, c.section)
    })
}

/// A choice as a download keeps it: MP3 is sound only, and sound only is never Matroska.
fn saved_as(mut c: crate::media::StreamChoice) -> crate::media::StreamChoice {
    c.sound_only |= c.mp3;
    c.mkv &= !c.sound_only;
    c
}

/// The name a stream is joined under, from the name it was asked for: sound only as `.aac` (`.mp3` when the sound is
/// MP3, once it's joined), MP3 as `.mp3`, MKV as `.mkv`, a section named after the part it holds, fitted to the folder
/// (§5.6), a long one shortened before its part so the part stays. A name that is already the saved one (Keep Both's
/// numbered name) stays as it is.
fn stream_saved_name(name: &str, c: &crate::media::StreamChoice, folder: &Path) -> String {
    let c = saved_as(c.clone());
    let name = if c.mp3 {
        crate::media::mp3_name(name)
    } else if c.sound_only {
        crate::media::sound_only_name(name)
    } else if c.mkv {
        crate::media::mkv_name(name)
    } else {
        name.to_string()
    };
    let name = match c.section {
        Some((from, to)) if !name.contains(&format!("({}\u{2013}{})", crate::media::clock(from), crate::media::clock(to))) => {
            // Fitted after, a long title would lose its part (cut from the end), and Keep Both's name would get it again.
            let over = crate::media::section_name(&name, (from, to)).len().saturating_sub(crate::names::room(folder));
            crate::media::section_name(&crate::names::shorten(&name, over), (from, to))
        }
        _ => name,
    };
    crate::names::fit(folder, &name)
}

/// What `add_or_mirror` did with a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    /// A new download with this id.
    New(u64),
    /// The link names the same file as this unfinished download, so it became one of its mirrors.
    MirrorOf(u64),
}

/// What adding a link would do; see `Manager::plan_add`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    New,
    /// The same file as this unfinished download: the link becomes its mirror.
    Mirror(u64),
    /// A different file has the name: the user chooses Skip, Replace or Keep Both.
    Clash(Clash),
}

/// A download or a file in the folder with the name a new download would take, but not the same file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    /// The download in the list, if the name belongs to one.
    pub id: Option<u64>,
    /// Its file (or the file already in the folder), if there is one.
    pub path: Option<PathBuf>,
    pub size: Option<u64>,
    pub finished: bool,
    /// The name Keep Both gives the new download: "name 2.ext", then "name 3.ext" and so on (the original is 1).
    pub kept_name: String,
}

/// Where download `id`'s file named `name` goes in `folder`: under its name when no file there and no other download
/// has it, else numbered as Keep Both numbers it (§5.6).
fn free_place(slots: &[Slot], id: u64, folder: &Path, name: &str) -> PathBuf {
    let plain = folder.join(name);
    let held = plain.exists()
        || transfer::part_path(&plain).exists()
        || slots.iter().filter(|s| s.entry.id != id).any(|s| {
            s.entry.dest.as_deref().is_some_and(|d| crate::names::same_place(d, &plain))
                || s.entry.name.as_ref().is_some_and(|n| crate::names::same_place(&s.entry.folder.join(n), &plain))
        });
    if held { folder.join(kept_name(folder, name, slots)) } else { plain }
}

/// "report 2.pdf", "report 3.pdf", … (the original counts as 1): the first not used in the folder or by a download in
/// the list.
fn kept_name(folder: &Path, name: &str, slots: &[Slot]) -> String {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    let used = |n: &str| {
        let p = folder.join(n);
        p.exists()
            || transfer::part_path(&p).exists()
            || slots.iter().any(|s| s.entry.name.as_ref().is_some_and(|name| crate::names::same_place(&s.entry.folder.join(name), &p)))
    };
    (2..).map(|i| format!("{stem} {i}{ext}")).find(|n| !used(n)).expect("some numbered name is free")
}

impl Added {
    pub fn id(self) -> u64 {
        match self {
            Added::New(id) | Added::MirrorOf(id) => id,
        }
    }
}

struct Running {
    /// Restart (§10) was asked while it ran: once stopped, its data is discarded and it starts again.
    restart: std::sync::atomic::AtomicBool,
    /// The scheduler stopped it (§11.1): once paused, it waits in the queue again instead of staying Paused.
    to_queue: std::sync::atomic::AtomicBool,
    control: Control,
    progress: Arc<Progress>,
    meter: Mutex<Meter>,
    /// The download's own speed limit; changing it takes effect at once.
    limiter: Arc<Limiter>,
    /// Started again for a new proxy: the status says it reconnects until a connection receives (§9.2).
    reconnecting: std::sync::atomic::AtomicBool,
    /// A Delete of it while it finished, and its finished file, met here whichever comes first (`removed_finish`).
    gone: Mutex<Gone>,
}

/// A download deleted while its finishing steps ran (its MP3, its join, its S31 move): Delete gives up waiting for it
/// after a few seconds, so the finish that ends later does with the file what the Delete said.
#[derive(Default)]
struct Gone {
    /// What the Delete said, once it has dealt with what it could see.
    files: Option<Files>,
    /// The whole file the finish ended with, for the Delete that is still dealing with the download.
    file: Option<PathBuf>,
    /// The run is over: an Undo puts its download back stopped, not running.
    ended: bool,
}

/// Speed over the last few seconds, smoothed so the number doesn't jump with every packet.
struct Meter {
    at: Instant,
    bytes: u64,
    speed: f64,
}

struct Slot {
    entry: Entry,
    running: Option<Arc<Running>>,
    /// Its proxy changed while it ran: it reconnects through the new one and says so until data comes (§9.2).
    reconnect: bool,
    /// Once its run ends paused, it starts again: a new proxy's reconnect (§9.2), or an update that stopped before
    /// the pause it asked for landed (Part II §18). Kept here, under the list's lock, so a Pause between the two runs
    /// still finds it and keeps it paused.
    go_on: bool,
}

impl Slot {
    /// Whether this is the download's current run.
    fn runs(&self, running: &Arc<Running>) -> bool {
        self.running.as_ref().is_some_and(|r| Arc::ptr_eq(r, running))
    }
}

struct Inner {
    dir: PathBuf,
    /// The list or settings set aside at the start, for the app to say once (§10).
    damaged: Vec<SetAside>,
    slots: Mutex<Vec<Slot>>,
    tuning: Tuning,
    queue: Mutex<Queue>,
    settings: Mutex<Settings>,
    /// Where Delete puts files in tests; `None` is the system's Trash.
    trash_dir: Mutex<Option<PathBuf>>,
    /// The app's own Trash (Android), with Restore: `use_app_trash`.
    app_trash: Mutex<Option<PathBuf>>,
    /// What the last Delete removed, for Undo. Taken before the list's lock, never while holding it: a Delete's
    /// hand-over, an Undo and a removed download's finish each hold it to the end, so none sees another half done.
    last_removed: Mutex<Vec<app_trash::Removed>>,
    /// Connection limits learned from servers (host-limits.json).
    learned: Arc<crate::hosts::Learned>,
    vault: Arc<crate::vault::Vault>,
    /// Downloads started while New Download is still open (enhancements.md), not in the list until Download or Add
    /// adopts them; Cancel discards them. Their ids start at EARLY_IDS so they never meet the list's.
    early: Mutex<Vec<Slot>>,
    /// S5, shared by every download.
    limiter: Arc<Limiter>,
    /// Seconds added to the clock the scheduler reads, so tests can move time forward.
    clock_offset: std::sync::atomic::AtomicI64,
    /// Held through each look of the scheduler (`tick`): the timer's and Retry Now's never run at once.
    ticking: Mutex<()>,
    /// Held while `downloads.json` is written, so the list taken last is the one written last.
    saving: Mutex<()>,
    /// The torrent engine and the torrents in it.
    torrents: torrent::Torrents,
    /// Unpacks under way and the passwords asked for (§20).
    unpacks: unpack::Unpacks,
    /// Downloads done downloading whose S31 move (§21) is running, with the run that finished (its `Running`'s
    /// address) and the folder decided then; each reads Finished once it has moved. A split archive waits for these
    /// to come. A Restart that finishes while the first finish still moves its file puts its own here, which the
    /// first never takes or clears.
    sorting: Mutex<std::collections::HashMap<u64, (usize, PathBuf)>>,
    /// Tests only: runs on a download's own thread just after it is marked Finished, before what follows it.
    finish_hook: Mutex<Option<FinishHook>>,
    /// Tests only: runs on a download's own thread once its S31 move is decided, before the file moves.
    moving_hook: Mutex<Option<FinishHook>>,
    /// Tests only: runs on a download's own thread once its finishing steps are over, before it reads Finished.
    finishing_hook: Mutex<Option<FinishHook>>,
}

/// At launch, a download whose S31 move from `file` to `to` was cut short (the app killed mid-copy): it reads
/// Finished with whichever is whole, and a copy's `.hdpart` goes. Returns the folder it still moves into, when the
/// copy hadn't taken its name.
fn moved_before(e: &mut Entry, file: PathBuf, to: PathBuf, state: &Path) -> Option<PathBuf> {
    let _ = std::fs::remove_file(transfer::part_path(&to));
    let (whole, again) = match (file.is_file(), to.is_file()) {
        // The copy was whole and named; only removing the first file was left.
        (first, true) => {
            if first {
                let _ = std::fs::remove_file(&file);
            }
            (to.clone(), false)
        }
        (true, false) => (file, true),
        (false, false) => return None,
    };
    // Finished: nothing is resumed from its state, as when the finish ends.
    let _ = std::fs::remove_file(state);
    finished_entry(e, whole.clone());
    crate::web_mark::mark(&whole, &e.url, e.dress.as_ref().and_then(|d| d.referer.as_deref()));
    again.then(|| to.parent().map(Path::to_path_buf)).flatten()
}

/// A download's entry once it has finished with `file` (`finished` sets the same, with more it knows then).
fn finished_entry(e: &mut Entry, file: PathBuf) {
    if let Some(folder) = file.parent().filter(|f| !crate::names::same_place(f, &e.folder)) {
        e.saved_in.get_or_insert_with(|| e.folder.clone());
        e.folder = folder.to_path_buf();
    }
    e.name = file.file_name().map(|n| n.to_string_lossy().into_owned()).or(e.name.take());
    e.downloaded = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(e.downloaded);
    e.size = Some(e.downloaded);
    e.dest = Some(file);
    e.status = Status::Finished;
    e.finished = Some(now());
}

/// The queue (§11): whether it starts waiting downloads, and how many may run at once.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Queue {
    running: bool,
    /// When the scheduler last looked (seconds since 1970): events after it fire, including those the app was
    /// closed or the computer asleep for.
    #[serde(default)]
    checked: Option<i64>,
    /// The queue has had something to do since it last was done.
    #[serde(skip)]
    busy: bool,
    /// The queue became done and the app hasn't been told yet (`take_queue_done`).
    #[serde(skip)]
    done: bool,
    /// Downloads at once, kept here before it moved to `settings.json` (read once, never written).
    #[serde(default, skip_serializing)]
    at_once: Option<u32>,
    /// Quitting: nothing new starts, but `running` is kept for the next launch.
    #[serde(skip)]
    quitting: bool,
    /// Idle with a round of retries due (§11.2): done once no round is left, whatever ended them.
    #[serde(skip)]
    awaiting_round: bool,
    /// The failed downloads that may get another round (§11.2): each one's rounds made and when its next is due.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    retry: retry::Rounds,
}

/// What `remove` does with a download's files.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Files {
    Keep,
    Trash,
    Erase,
}

/// A test's hook run when a download is marked Finished (`Manager::on_marked_finished`).
type FinishHook = Arc<dyn Fn(u64) + Send + Sync>;

/// The download list. Cheap to clone; every clone is the same list.
#[derive(Clone)]
pub struct Manager {
    inner: Arc<Inner>,
    /// Owned by the clones the app holds; the downloads' own tasks hold none (`_runtime: None`), so the runtime is
    /// never dropped from inside itself.
    _runtime: Option<Arc<tokio::runtime::Runtime>>,
    handle: tokio::runtime::Handle,
    client: reqwest::Client,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A mirror becomes the download's main link; the old link goes first among its mirrors.
fn promote(e: &mut Entry, new: &str) {
    let old = std::mem::replace(&mut e.url, new.to_string());
    e.mirrors.retain(|m| !transfer::same_link(m, new));
    if !e.mirrors.iter().any(|m| transfer::same_link(m, &old)) {
        e.mirrors.insert(0, old);
    }
}

/// The hold one copy of the app keeps on its list while it runs (§10), released when dropped (or the app ends).
pub struct ListLock(#[allow(dead_code)] std::fs::File);

/// Takes the list in `dir` for this copy of the app: `None` while another copy holds it. Two launches at once (two
/// right-click Download Now with the app closed) would otherwise both run and write over each other's list.
pub fn lock_list(dir: &Path) -> std::io::Result<Option<ListLock>> {
    std::fs::create_dir_all(dir)?;
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("instance.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(ListLock(file))),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// What a launch gets when it asks for the list (§10).
pub enum Claim {
    /// The list is this copy's: it starts.
    Mine(ListLock),
    /// Another copy answers for it (or still holds it, silent, when the wait ran out): hand over to it.
    Running,
    /// The folder can't be locked (some network drives): the copy runs without the lock.
    Unlockable(std::io::Error),
}

/// Asks for the list in `dir` until `wait` runs out. A copy that `answers` gets the request; a copy that holds the
/// list without answering is one still starting or one quitting, so the lock is asked for again until it is free: a
/// launch just after Quit starts once the old copy is gone, never handing over to it.
pub fn claim_list(dir: &Path, answers: impl Fn() -> bool, wait: std::time::Duration) -> Claim {
    let until = std::time::Instant::now() + wait;
    loop {
        if answers() {
            return Claim::Running;
        }
        match lock_list(dir) {
            Ok(Some(lock)) => return Claim::Mine(lock),
            Ok(None) if std::time::Instant::now() >= until => return Claim::Running,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
            Err(e) => return Claim::Unlockable(e),
        }
    }
}

impl Manager {
    /// Opens the list kept in `dir` (created when missing). Downloads that were running come back Paused.
    pub fn open(dir: &Path) -> std::io::Result<Manager> {
        Self::open_with(dir, Tuning::default())
    }

    /// A sign-in asked for when a server wants one is kept in memory until the app quits, and none is ever read from
    /// or written to disk (`vault.rs`).
    pub fn open_with(dir: &Path, tuning: Tuning) -> std::io::Result<Manager> {
        std::fs::create_dir_all(dir.join("state"))?;
        // A list that can't be read never stops the app (§10): it is set aside and the last good copy read instead.
        let (entries, list_aside) =
            crate::settings::read_kept(dir, "downloads.json", |b| serde_json::from_slice::<Vec<Entry>>(b).ok())?;
        let entries = entries.unwrap_or_default();
        let (saved_settings, settings_aside) = Settings::load_kept(dir)?;
        let damaged: Vec<SetAside> = list_aside.into_iter().chain(settings_aside).collect();
        let mut again_moving = Vec::new();
        let slots: Vec<Slot> = entries
            .into_iter()
            .map(|mut entry| {
                let state = dir.join("state").join(format!("{}.json", entry.id));
                if entry.status.is_running()
                    && let Some((file, to)) = entry.moving.take()
                    && let Some(folder) = moved_before(&mut entry, file, to, &state)
                {
                    again_moving.push((entry.id, folder));
                }
                entry.moving = None;
                if entry.status.is_running() {
                    entry.status = Status::Paused;
                }
                // After a crash the list's numbers are older than the saved resume state: take them from it.
                if entry.status != Status::Finished
                    && let Ok(state) = ResumeState::load(&dir.join("state").join(format!("{}.json", entry.id)))
                {
                    entry.size = state.size.or(entry.size);
                    entry.dest = Some(state.dest);
                    if state.resumable {
                        entry.downloaded = state.segments.iter().map(|g| g.pos - g.start).sum();
                    }
                }
                Slot { entry, running: None, reconnect: false, go_on: false }
            })
            .collect();
        let queue = std::fs::read(dir.join("queue.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Queue>(&b).ok())
            .unwrap_or_default();
        let settings = saved_settings.unwrap_or_else(|| {
            let mut s = Settings::default();
            s.downloads_at_once = queue.at_once.unwrap_or(s.downloads_at_once);
            s.clamped()
        });
        crate::dns::set(settings.dns.clone());
        let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().worker_threads(4).build()?;
        let manager = Manager {
            inner: Arc::new(Inner {
                dir: dir.to_path_buf(),
                damaged,
                slots: Mutex::new(slots),
                tuning,
                queue: Mutex::new(queue),
                limiter: Arc::new(Limiter::new(settings.speed_limit)),
                settings: Mutex::new(settings),
                trash_dir: Mutex::new(None),
                app_trash: Mutex::new(None),
                last_removed: Mutex::new(Vec::new()),
                learned: Arc::new(crate::hosts::Learned::open(Some(dir))),
                vault: Arc::new(crate::vault::Vault::default()),
                early: Mutex::new(Vec::new()),
                torrents: Default::default(),
                unpacks: Default::default(),
                sorting: Default::default(),
                finish_hook: Mutex::new(None),
                moving_hook: Mutex::new(None),
                finishing_hook: Mutex::new(None),
                clock_offset: std::sync::atomic::AtomicI64::new(0),
                ticking: Mutex::new(()),
                saving: Mutex::new(()),
            }),
            handle: runtime.handle().clone(),
            _runtime: Some(Arc::new(runtime)),
            client: crate::http::client(),
        };
        manager.save();
        let again: Vec<u64> = manager
            .inner
            .slots
            .lock()
            .unwrap()
            .iter_mut()
            .filter_map(|s| std::mem::take(&mut s.entry.resume_at_launch).then_some(s.entry.id))
            .collect();
        manager.resume(&again);
        // A move cut short goes on, apart from the launch: a copy takes as long as the file is big.
        if !again_moving.is_empty() {
            let this = Manager { _runtime: None, ..manager.clone() };
            manager.handle.spawn_blocking(move || {
                for (id, folder) in again_moving {
                    this.sort_into(id, folder);
                }
            });
        }
        manager.pump();
        manager.resume_unpacks();
        manager.tick();
        let (weak, handle, client) = (Arc::downgrade(&manager.inner), manager.handle.clone(), manager.client.clone());
        manager.handle.spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                let Some(inner) = weak.upgrade() else { break };
                Manager { inner, _runtime: None, handle: handle.clone(), client: client.clone() }.tick();
            }
        });
        Ok(manager)
    }

    /// Quitting (§10): pauses every running download, marks it to start again at the next launch, and waits up
    /// to `timeout` for them to save. Returns false if some were still running.
    pub fn quit(&self, timeout: std::time::Duration) -> bool {
        let q = {
            let mut q = self.inner.queue.lock().unwrap();
            q.quitting = true;
            q.clone()
        };
        self.save_queue(&q);
        crate::control::close(self);
        {
            let mut slots = self.inner.slots.lock().unwrap();
            for slot in slots.iter_mut().filter(|s| s.running.is_some()) {
                slot.entry.resume_at_launch = true;
            }
        }
        self.pause_running();
        // New Download's early downloads go with the app.
        let early: Vec<u64> = self.inner.early.lock().unwrap().iter().map(|s| s.entry.id).collect();
        for token in early {
            self.cancel_early(token);
        }
        let stopped = self.wait_idle(timeout);
        self.stop_torrents();
        self.save();
        stopped
    }

    /// The folder the list is kept in.
    pub fn data_dir(&self) -> &Path {
        &self.inner.dir
    }

    /// A clone for long-lived helpers (the control server): it shares the list but never owns the runtime.
    pub(crate) fn detached(&self) -> Manager {
        Manager { _runtime: None, ..self.clone() }
    }

    fn state_file(&self, id: u64) -> PathBuf {
        self.inner.dir.join("state").join(format!("{id}.json"))
    }

    /// Writes `downloads.json`, synced before it replaces the old one, which is kept as `downloads.json.bak`.
    /// One save at a time: a download ending takes the list and writes it apart from the Delete that may come
    /// between, and without the lock its older list, written last, brought the deleted download back.
    fn save(&self) {
        let _saving = self.inner.saving.lock().unwrap_or_else(|e| e.into_inner());
        let entries: Vec<Entry> = self.inner.slots.lock().unwrap().iter().map(|s| s.entry.clone()).collect();
        let Ok(text) = serde_json::to_vec_pretty(&entries) else { return };
        let _ = crate::settings::write_kept(&self.inner.dir, "downloads.json", &text, true);
    }

    /// The list or settings the app couldn't read at its start and set aside (§10), for the window to say once.
    pub fn damaged(&self) -> Vec<SetAside> {
        self.inner.damaged.clone()
    }

    /// What adding a link would do (§7.1 M5, §5.6): become a mirror of an unfinished download of the same file (the
    /// same file name, and the same size when both are known, or the very same link), clash with a different file
    /// of that name in the list or in the folder, or be a new download.
    pub fn plan_add(&self, url: &str, name: Option<&str>, folder: &Path, size: Option<u64>) -> Plan {
        self.plan_add_as(url, name, folder, size, false, None)
    }

    /// `plan_add` for a link that may be a stream asked for in a format: a stream is asked about the name it will be
    /// saved under (`saved_name`), not the one it came with.
    pub fn plan_add_link(
        &self,
        url: &str,
        name: Option<&str>,
        folder: &Path,
        size: Option<u64>,
        stream: bool,
        choice: Option<&crate::media::StreamChoice>,
    ) -> Plan {
        self.plan_add_as(url, name, folder, size, stream, choice)
    }

    /// The name a link will be saved under: a stream's in the format it's saved in (Settings' own when `choice` is
    /// none), a file's as it comes.
    pub fn saved_name(&self, url: &str, name: Option<&str>, folder: &Path, stream: bool, choice: Option<&crate::media::StreamChoice>) -> String {
        let stream = stream || crate::media::download::is_stream_link(url);
        let wanted = name.map(str::to_string).unwrap_or_else(|| if stream { crate::media::download::stream_name(url) } else { name_from_url(url) });
        if !stream {
            return wanted;
        }
        let choice = choice.cloned().unwrap_or_else(|| self.settings().stream_choice());
        stream_saved_name(&wanted, &choice, folder)
    }

    /// `plan_add` for a link asked for in a format (MKV, its sound, MP3, a section): only a download saved the same
    /// way can take it as a mirror, since another format is another file (the extension's "Download as" on a video
    /// already downloading, bugs.md 2026-12-05).
    fn plan_add_as(
        &self,
        url: &str,
        name: Option<&str>,
        folder: &Path,
        size: Option<u64>,
        stream: bool,
        choice: Option<&crate::media::StreamChoice>,
    ) -> Plan {
        let format = output_of(choice);
        let wanted = name.map(str::to_string).unwrap_or_else(|| name_from_url(url));
        // A stream is saved under the name of its format (`Rain.mkv` from `Rain.mp4`): that's the name a clash is
        // about, the file Replace puts away and the one Keep Both numbers.
        let saved = self.saved_name(url, name, folder, stream, choice);
        let slots = self.inner.slots.lock().unwrap();
        let name_of = |e: &Entry| e.name.clone().unwrap_or_else(|| name_from_url(&e.url));
        let unfinished = |s: &&Slot| s.entry.status != Status::Finished && output_of(s.entry.choice.as_ref()) == format;
        let uses = |e: &Entry| transfer::same_link(&e.url, url) || e.mirrors.iter().any(|m| transfer::same_link(m, url));
        if let Some(s) = slots.iter().filter(unfinished).find(|s| uses(&s.entry)) {
            return Plan::Mirror(s.entry.id);
        }
        let same_size = |e: &Entry| !matches!((e.size, size), (Some(a), Some(b)) if a != b);
        if let Some(s) = slots.iter().filter(unfinished).find(|s| name_of(&s.entry) == wanted && same_size(&s.entry)) {
            return Plan::Mirror(s.entry.id);
        }
        let kept = || kept_name(folder, &saved, &slots);
        let path = folder.join(&saved);
        if let Some(s) = slots.iter().rev().find(|s| crate::names::same_place(&s.entry.folder.join(name_of(&s.entry)), &path)) {
            let e = &s.entry;
            return Plan::Clash(Clash {
                id: Some(e.id),
                path: e.dest.clone(),
                size: e.size,
                finished: e.status == Status::Finished,
                kept_name: kept(),
            });
        }
        // New Download's own early download isn't a clash: adopting takes its file. While it runs its entry has no
        // destination yet, and its file already has the final name for a moment before the list hears it finished
        // (Download pressed just then asked about a name in use). Its running name counts only once its part file is
        // gone: until then a file under that name is someone else's, and finishing would overwrite it. The name is
        // looked at first, so a rename between the two looks can't bring the question back.
        let taken = path.exists();
        let early_file = self.inner.early.lock().unwrap().iter().any(|s| {
            s.entry.dest.as_deref() == Some(path.as_path())
                || s.running.as_ref().is_some_and(|r| r.progress.name.lock().unwrap().as_ref().is_some_and(|n| s.entry.folder.join(n) == path))
                    && !transfer::part_path(&path).exists()
        });
        if taken && !early_file {
            let size = std::fs::metadata(&path).ok().map(|m| m.len());
            return Plan::Clash(Clash { id: None, path: Some(path), size, finished: true, kept_name: kept() });
        }
        Plan::New
    }

    /// Adds a link: as a mirror of an unfinished download of the same file, otherwise as a new download (a clash
    /// is added as new; the apps ask first with `plan_add`). Mirrors are checked before use, so a link that turns
    /// out to be another file is dropped as "Different file" without harming the download.
    pub fn add_or_mirror(&self, new: NewDownload) -> Added {
        // A stream the browser hands over piece by piece is always its own download: its pieces come from its page.
        if crate::media::feed::is_feed_link(&new.url) || new.zip.is_some() {
            return Added::New(self.add(new));
        }
        // A torrent has no mirrors: the same torrent listed already is the one added.
        if is_torrent_link(&new.url) {
            let listed = torrent::magnet_part(&new.url, "xt").and_then(|hash| self.torrent_listed(&hash));
            return match listed {
                Some(id) => {
                    if new.start {
                        self.resume(&[id]);
                    }
                    Added::MirrorOf(id)
                }
                None => Added::New(self.add(new)),
            };
        }
        let plan = self.plan_add_as(&new.url, new.name.as_deref(), &new.folder, new.size, new.stream, new.choice.as_ref());
        let Plan::Mirror(id) = plan else { return Added::New(self.add(new)) };
        if let Some(token) = new.early {
            self.cancel_early(token);
        }
        let mut urls = vec![new.url.clone()];
        urls.extend(new.mirrors.iter().cloned());
        self.add_mirrors(id, &urls);
        if new.start {
            self.resume(&[id]);
        }
        Added::MirrorOf(id)
    }

    /// Adds a new download at the top of the list and returns its id.
    pub fn add(&self, new: NewDownload) -> u64 {
        // A zip's picked files are fetched part by part: the whole zip downloaded early isn't theirs.
        if let (Some(token), Some(_)) = (new.early, &new.zip) {
            self.cancel_early(token);
        }
        let new = if new.zip.is_some() { NewDownload { early: None, ..new } } else { new };
        if let Some(token) = new.early {
            if let Some(id) = self.adopt_early(token, &new) {
                return id;
            }
            self.cancel_early(token);
        }
        let torrent = is_torrent_link(&new.url);
        let stream = !torrent && (new.stream || crate::media::download::is_stream_link(&new.url));
        // A stream's name is known now (it's joined under it at the end); a file's comes from the server. A whole file
        // keeps only a format chosen for it (MKV, or its sound), applied once it's downloaded (`save_whole_as`).
        let choice = if stream {
            Some(new.choice.unwrap_or_else(|| self.settings().stream_choice()))
        } else {
            // MP3 takes the sound out first (an MP3 inside the MP4 is kept as it is), then converts it if need be.
            new.choice.filter(|c| c.mkv || c.sound_only || c.mp3).map(|c| crate::media::StreamChoice {
                sound_only: c.sound_only || c.mp3,
                mp3: c.mp3,
                mkv: c.mkv && !c.sound_only && !c.mp3,
                ..Default::default()
            })
        };
        let name = new.name.or_else(|| stream.then(|| crate::media::download::stream_name(&new.url)));
        let name = name.or_else(|| torrent::magnet_part(&new.url, "dn"));
        // A zip's picks need a name to fetch into: the link's, when none came.
        let name = name.or_else(|| new.zip.is_some().then(|| name_from_url(&new.url)));
        let choice = choice.map(saved_as);
        let name = match &choice {
            Some(c) if stream => name.map(|n| stream_saved_name(&n, c, &new.folder)),
            _ => name,
        };
        let id = {
            let mut slots = self.inner.slots.lock().unwrap();
            // A stream's name in the format it's saved in may not be the one a clash was asked about (`.mkv` from
            // `.mp4`): one holding a file already, or held by an unfinished download, gets a number, so nothing is
            // replaced and two downloads never share a folder of pieces.
            // A zip's picks are fetched into the smaller zip's own name, which may not be the one asked about either.
            let picked = new.zip.is_some();
            let name = match name {
                Some(n) if stream || picked => {
                    let path = new.folder.join(&n);
                    let held = path.exists()
                        || transfer::part_path(&path).exists()
                        || slots.iter().filter(|s| s.entry.status != Status::Finished).any(|s| {
                            // A restarted one has no destination again until it's joined: its name still holds.
                            let taken = |other: &Path| crate::names::same_place(other, &path);
                            s.entry.dest.as_deref().is_some_and(taken)
                                || s.entry.name.as_ref().is_some_and(|name| taken(&s.entry.folder.join(name)))
                        });
                    Some(if held { kept_name(&new.folder, &n, &slots) } else { n })
                }
                name => name,
            };
            let dest = name.as_ref().filter(|_| stream || picked).map(|n| new.folder.join(n));
            let id = slots.iter().map(|s| s.entry.id).max().unwrap_or(0) + 1;
            slots.push(Slot {
                entry: Entry {
                    id,
                    url: new.url,
                    mirrors: new.mirrors,
                    folder: new.folder,
                    name,
                    dest,
                    size: new.size,
                    downloaded: 0,
                    status: Status::Waiting,
                    connections: new.connections.clamp(1, 32),
                    connections_per_server: new.connections_per_server.clamp(1, 32),
                    retries: new.retries,
                    added: now(),
                    finished: None,
                    resume_at_launch: false,
                    stream,
                    choice,
                    dress: new.dress.clone(),
                    speed_limit: None,
                    checksum: None,
                    verified: None,
                    needs_login: None,
                    note: None,
                    used_connections: None,
                    used_sources: None,
                    torrent: torrent.then(TorrentEntry::default),
                    unpack: None,
                    zip: new.zip,
                    stays: new.stays,
                    saved_in: None,
                    moving: None,
                    proxy: Default::default(),
                },
                running: None,
                reconnect: false,
                go_on: false,
            });
            id
        };
        self.save();
        if new.start {
            self.resume(&[id]);
        } else {
            self.pump();
        }
        id
    }

    /// Starts or continues these downloads (finished and running ones are left alone).
    pub fn resume(&self, ids: &[u64]) {
        self.leave_rounds(ids);
        for &id in ids {
            self.start(id);
        }
        self.save();
    }

    /// A run that ended paused, asked to go on (`Slot::go_on`): it starts again unless a Pause came since.
    fn go_on(&self, id: u64) {
        let asked = {
            let slots = self.inner.slots.lock().unwrap();
            let early = self.inner.early.lock().unwrap();
            slots.iter().chain(early.iter()).any(|s| s.entry.id == id && s.go_on)
        };
        if asked {
            self.leave_rounds(&[id]);
            self.start_if(id, true);
            self.save();
        }
    }

    fn start(&self, id: u64) {
        self.start_if(id, false);
    }

    /// Starts its run; `going_on` only while it is still asked to go on (`Slot::go_on`), checked under the same lock.
    fn start_if(&self, id: u64, going_on: bool) {
        let (req, running, stream, format, is_torrent, zip) = {
            let mut slots = self.inner.slots.lock().unwrap();
            let mut early = self.inner.early.lock().unwrap();
            let Some(slot) = slots.iter_mut().chain(early.iter_mut()).find(|s| s.entry.id == id) else { return };
            if slot.running.is_some() || slot.entry.status == Status::Finished {
                return;
            }
            // A new run is never asked to go on until something asks again.
            if !std::mem::take(&mut slot.go_on) && going_on {
                return;
            }
            let e = &slot.entry;
            // Started again, a fed download waits for its page's pieces, not "stopped", until its engine begins.
            crate::media::feed::started(&e.url);
            let settings = self.inner.settings.lock().unwrap().clone();
            let limiter = Arc::new(Limiter::new(e.speed_limit));
            let req = Request {
                url: e.url.clone(),
                mirrors: e.mirrors.clone(),
                folder: e.folder.clone(),
                name: e.name.clone(),
                connections: e.connections,
                // S3 and S6 apply to every download from its next start.
                connections_per_server: settings.connections_per_server,
                retries: settings.retries,
                state_file: Some(self.state_file(id)),
                limits: vec![self.inner.limiter.clone(), limiter.clone()],
                look_for_checksum_files: settings.look_for_checksum_files,
                keep_server_date: settings.keep_server_date,
                learned: self.inner.learned.clone(),
                vault: self.inner.vault.clone(),
                dress: e.dress.clone(),
                proxy: e.proxy.clone(),
            };
            let stream = e.stream.then(|| crate::media::download::StreamRequest {
                url: e.url.clone(),
                mirrors: e.mirrors.clone(),
                folder: e.folder.clone(),
                name: e.name.clone().unwrap_or_else(|| crate::media::download::stream_name(&e.url)),
                connections: e.connections,
                retries: settings.retries,
                limits: vec![self.inner.limiter.clone(), limiter.clone()],
                vault: self.inner.vault.clone(),
                choice: e.choice.clone().unwrap_or_default(),
                dress: e.dress.clone(),
                proxy: e.proxy.clone(),
            });
            // A whole file's format, applied once it's downloaded.
            let format = e.choice.clone().filter(|c| !e.stream && (c.mkv || c.sound_only));
            let progress = Progress::new();
            // A stream counts the pieces already in its parts folder itself.
            progress.downloaded.store(if e.stream { 0 } else { e.downloaded }, Ordering::SeqCst);
            *progress.checksum.lock().unwrap() = e.checksum.clone();
            let running = Arc::new(Running {
                restart: std::sync::atomic::AtomicBool::new(false),
                to_queue: std::sync::atomic::AtomicBool::new(false),
                control: transfer::control(),
                progress,
                meter: Mutex::new(Meter { at: Instant::now(), bytes: e.downloaded, speed: 0.0 }),
                limiter,
                reconnecting: std::sync::atomic::AtomicBool::new(std::mem::take(&mut slot.reconnect)),
                gone: Mutex::default(),
            });
            // A zip's picks go to the smaller zip under the zip's own name, beside where its folder will be.
            let zip = e.zip.clone().zip(e.name.clone()).map(|(pick, name)| (pick, e.folder.join(name)));
            slot.entry.status = Status::Connecting;
            slot.entry.needs_login = None;
            slot.running = Some(running.clone());
            (req, running, stream, format, slot.entry.torrent.is_some(), zip)
        };
        let this = Manager { _runtime: None, ..self.clone() };
        let tuning = self.inner.tuning.clone();
        // Through its own proxy, when it has one (§9.2).
        let client = if req.proxy.is_system() { self.client.clone() } else { crate::http::client_for(&req.proxy) };
        if is_torrent {
            self.handle.spawn(async move {
                let outcome = this.run_torrent(id, running.clone()).await;
                this.finished(id, &running, outcome);
            });
            return;
        }
        if let Some((pick, dest)) = zip {
            self.handle.spawn(async move {
                let outcome = match reqwest::Url::parse(&req.url) {
                    Ok(url) => {
                        let source = crate::unpack::remote::Source { client, url, vault: req.vault.clone(), dress: req.dress.clone() };
                        crate::unpack::remote::fetch(&source, &pick, &dest, &req.limits, &running.progress, &running.control, req.retries).await
                    }
                    Err(_) => Outcome::Failed(crate::language::text("links.notWebLink")),
                };
                this.finished(id, &running, outcome);
            });
            return;
        }
        self.handle.spawn(async move {
            // A stream's MP3 is made before its pieces go (`media::download`); a whole file's, here.
            let mut mp3 = format.as_ref().is_some_and(|c| c.mp3);
            let outcome = match stream {
                Some(s) => crate::media::download::download(&client, s, running.progress.clone(), running.control.clone()).await,
                None => transfer::download(&client, req, tuning, running.progress.clone(), running.control.clone()).await,
            };
            // A whole file with a format chosen is saved so now. The new file isn't the one a checksum verified.
            let outcome = match (outcome, format) {
                (Outcome::Finished(path), Some(format)) => {
                    let original = path.clone();
                    let saved = tokio::task::spawn_blocking(move || crate::media::join::save_whole_as(&path, &format)).await;
                    match saved {
                        Ok(saved) => {
                            if saved != original {
                                *running.progress.verified.lock().unwrap() = None;
                            } else {
                                // Not an MP4 (a FLAC, a page, a zip): kept as it came, as any other whole file, with
                                // no sound taken out to make an MP3 of.
                                mp3 = false;
                            }
                            Outcome::Finished(saved)
                        }
                        Err(e) => Outcome::Failed(crate::language::text_with("media.joinStopped", &[("error", &e.to_string())])),
                    }
                }
                (outcome, _) => outcome,
            };
            // MP3 chosen: a whole file's sound, taken out above, becomes an MP3 while the row shows Finishing (§15).
            let outcome = match outcome {
                Outcome::Finished(path) if mp3 => {
                    running.progress.finishing.store(true, Ordering::SeqCst);
                    match tokio::task::spawn_blocking(move || crate::media::mp3::finish(&path)).await {
                        Ok(Ok(path)) => Outcome::Finished(path),
                        Ok(Err(e)) => Outcome::Failed(e),
                        Err(e) => Outcome::Failed(crate::language::text_with("media.mp3.encoder", &[("error", &e.to_string())])),
                    }
                }
                other => other,
            };
            this.finished(id, &running, outcome);
        });
    }

    /// The engine is done with a download: record how it ended.
    fn finished(&self, id: u64, running: &Arc<Running>, outcome: Outcome) {
        let mut promoted: Option<String> = None;
        let paused = matches!(outcome, Outcome::Paused);
        let done = matches!(outcome, Outcome::Finished(_));
        if running.restart.load(Ordering::SeqCst) {
            self.restart_finished(running, &outcome);
            return;
        }
        // §11.2: a failure that may pass gets rounds once the queue is done; any other end leaves them. Recorded
        // while the download still counts as running, so a look in between can't find the queue idle with no round
        // planned and make it done (Q4).
        let rounds = match &outcome {
            Outcome::Failed(_) => Some(running.progress.may_pass.load(Ordering::SeqCst)),
            Outcome::Finished(_) => Some(false),
            Outcome::Paused => None,
        };
        if let Some(may_pass) = rounds {
            // Only while Q5 is on: a failure from when it was off gets no rounds once it's turned on.
            let on = self.inner.settings.lock().unwrap().schedule.retry.on;
            let mut q = self.inner.queue.lock().unwrap();
            let changed = if may_pass && on {
                q.retry.entry(id).or_default().due = None;
                true
            } else {
                q.retry.remove(&id).is_some()
            };
            if changed {
                let q = q.clone();
                self.save_queue(&q);
            }
        }
        let state = ResumeState::load(&self.state_file(id)).ok();
        // S31 as it is at the finish: whether the file moves is decided then, once (§21). It moves before it reads
        // Finished, so the place its row shows then, and a notification's Open made from it, is the file's last one:
        // Android's shared storage refuses hard links, so a move there copies and then removes the first file.
        let settings = done.then(|| self.settings());
        let run = Arc::as_ptr(running) as usize;
        let mut outcome = outcome;
        let mut sorted: Option<Option<PathBuf>> = None;
        if let (Outcome::Finished(path), Some(s)) = (&mut outcome, settings.as_ref())
            && let Some((target, folder, saved_in)) = self.sort_target(id, running, path, s)
        {
            self.edit_entry(id, |e| e.moving = Some((path.clone(), target.clone())));
            if let Some(hook) = self.inner.moving_hook.lock().unwrap().clone() {
                hook(id);
            }
            match std::fs::create_dir_all(&folder).and_then(|()| crate::names::move_to(path, &target)) {
                Ok(()) => {
                    *path = target;
                    sorted = Some(Some(saved_in));
                }
                Err(why) => {
                    // It stays where it is from now on, so a split archive's other parts don't wait for it to come.
                    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    eprintln!("Categories: {}", crate::language::text_with("error.cantMove", &[("name", &name), ("error", &why.to_string())]));
                    sorted = Some(None);
                }
            }
        }
        if done && let Some(hook) = self.inner.finishing_hook.lock().unwrap().clone() {
            hook(id);
        }
        let asked = id;
        let id = loop {
            let mut slots = self.inner.slots.lock().unwrap();
            let mut early = self.inner.early.lock().unwrap();
            // Its move is over: it reads Finished, in its new place, in the same step (only its own: see `sorting`).
            self.end_sorting(asked, run);
            let Some(slot) = slots.iter_mut().chain(early.iter_mut()).find(|s| s.runs(running)) else {
                // A Delete pressed while it finished deals with the file it ended with, unless an Undo came since.
                drop((slots, early));
                if self.removed_finish(running, &outcome) {
                    return;
                }
                continue;
            };
            // A Restart pressed during its finishing steps: the file they made goes and it starts again. Read under
            // the list's lock, which `restart` holds too, so none is lost before it reads Finished.
            if running.restart.load(Ordering::SeqCst) {
                drop((slots, early));
                self.restart_finished(running, &outcome);
                return;
            }
            // An Undo may have put it back under a new number: the old one, and its state, can be another's now.
            let id = slot.entry.id;
            let state = state.filter(|_| id == asked);
            slot.running = None;
            slot.entry.moving = None;
            // A new proxy's reconnect goes on; any other end leaves it.
            slot.go_on &= paused;
            slot.reconnect &= slot.go_on;
            let e = &mut slot.entry;
            e.downloaded = running.progress.downloaded.load(Ordering::SeqCst);
            e.size = running.progress.size().or(e.size);
            if let Some(name) = running.progress.name.lock().unwrap().clone() {
                e.name.get_or_insert(name);
            }
            if let Some(state) = state {
                e.dest = Some(state.dest);
            }
            // A main link that failed (gone, a sign-in, another file…) while a mirror served the file gives way to
            // that mirror, so the download shows, and starts from, a link that works (dunkelherzmann, 2026-11-11).
            let sources = running.progress.sources();
            let main_dead = sources.iter().any(|s| transfer::same_link(&s.url, &e.url) && s.status.is_dead());
            if main_dead
                && let Some(best) = sources
                    .iter()
                    .filter(|s| !transfer::same_link(&s.url, &e.url) && s.enabled && !s.status.is_dead())
                    .filter(|s| s.bytes > 0 || s.status == transfer::SourceStatus::Working)
                    .max_by_key(|s| (s.status == transfer::SourceStatus::Working, s.bytes))
            {
                let new = best.url.clone();
                promote(e, &new);
                promoted = Some(new);
            }
            // What it used, for the list while it doesn't run: the most connections at once, and the sources that gave
            // data (a stream's or a fed download's one source counts once data came).
            let peak = running.progress.peak.load(Ordering::SeqCst) as u32;
            if peak > 0 {
                e.used_connections = Some(e.used_connections.unwrap_or(0).max(peak));
            }
            let gave = sources.iter().filter(|s| s.bytes > 0).count() as u32;
            let gave = if gave == 0 && e.downloaded > 0 { 1 } else { gave };
            if gave > 0 {
                e.used_sources = Some(e.used_sources.unwrap_or(0).max(gave));
            }
            // Only a download that quitting paused starts again at launch.
            e.resume_at_launch &= paused;
            match outcome {
                Outcome::Finished(path) if e.torrent.is_some() => {
                    e.dest = Some(path).filter(|p| !p.as_os_str().is_empty()).or(e.dest.take());
                    e.size = Some(e.downloaded);
                    e.status = Status::Finished;
                    e.finished = Some(now());
                }
                Outcome::Finished(path) => {
                    // An Undo while it finished put its resume state back.
                    let _ = std::fs::remove_file(self.state_file(id));
                    // Marked as from the internet, as a browser marks what it saves (§10).
                    crate::web_mark::mark(&path, &e.url, e.dress.as_ref().and_then(|d| d.referer.as_deref()));
                    e.verified = running.progress.verified.lock().unwrap().clone();
                    e.name = path.file_name().map(|n| n.to_string_lossy().into_owned()).or(e.name.take());
                    // The file's own size: a stream's pieces add up to more than the file joined from them.
                    e.downloaded = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(e.downloaded);
                    e.dest = Some(path);
                    e.size = Some(e.downloaded);
                    e.status = Status::Finished;
                    e.finished = Some(now());
                    match sorted {
                        // Where it was saved goes with the new place: a Restart bases its folder on it (§21).
                        Some(Some(saved_in)) => {
                            if let Some(folder) = e.dest.as_ref().and_then(|d| d.parent()) {
                                e.folder = folder.to_path_buf();
                            }
                            e.saved_in = Some(saved_in);
                        }
                        Some(None) => e.stays = true,
                        None => {}
                    }
                }
                Outcome::Paused if running.to_queue.load(Ordering::SeqCst) => e.status = Status::Waiting,
                Outcome::Paused => e.status = Status::Paused,
                Outcome::Failed(reason) => {
                    e.needs_login = running.progress.needs_login.lock().unwrap().clone();
                    e.status = Status::Failed(reason);
                }
            }
            break id;
        };
        if done && let Some(hook) = self.inner.finish_hook.lock().unwrap().clone() {
            hook(id);
        }
        if let Some(new) = promoted {
            self.edit_state(id, |s| s.url = new);
        }
        self.save();
        if paused {
            self.go_on(id);
        }
        self.pump();
        if done {
            // Moved first, so an archive unpacks beside where it ends up and its folder is there with it (§21).
            self.unpack_finished(id);
        }
    }

    /// A Restart pressed while it ran, found once its run ended (before its finishing steps or after them): what it
    /// got goes, a whole file too, and it starts again.
    fn restart_finished(&self, running: &Arc<Running>, outcome: &Outcome) {
        let (id, whole) = loop {
            let mut slots = self.inner.slots.lock().unwrap();
            let Some(slot) = slots.iter_mut().find(|s| s.runs(running)) else {
                // Deleted after the Restart: its file goes as the Delete said, unless an Undo came since.
                drop(slots);
                if self.removed_finish(running, outcome) {
                    return;
                }
                continue;
            };
            let id = slot.entry.id;
            slot.running = None;
            if let Some(dest) = ResumeState::load(&self.state_file(id)).ok().map(|s| s.dest) {
                slot.entry.dest = Some(dest);
            }
            // Not Finished yet, so `discard` leaves it: the file it ended with, made or moved by the finish.
            let whole = match outcome {
                Outcome::Finished(path) if slot.entry.torrent.is_none() => Some(path.clone()),
                _ => None,
            };
            break (id, whole);
        };
        if let Some(path) = whole.filter(|p| p.is_file()) {
            let _ = std::fs::remove_file(path);
        }
        self.discard(id);
        self.resume(&[id]);
    }

    /// The S31 move of this run (`sorting`) is over; a later run's own is left alone.
    fn end_sorting(&self, id: u64, run: usize) {
        let mut sorting = self.inner.sorting.lock().unwrap();
        if sorting.get(&id).is_some_and(|(by, _)| *by == run) {
            sorting.remove(&id);
        }
    }

    /// The run of a download Delete removed is over. A whole file it ended with goes as the Delete said, or is left for
    /// the Delete to take while that still deals with the rest. False when an Undo put the download back meanwhile: the
    /// run then ends as its row's own.
    fn removed_finish(&self, running: &Arc<Running>, outcome: &Outcome) -> bool {
        let mut last = self.inner.last_removed.lock().unwrap();
        if self.inner.slots.lock().unwrap().iter().any(|s| s.runs(running)) {
            return false;
        }
        let (file, files) = {
            let mut gone = running.gone.lock().unwrap();
            gone.ended = true;
            let Outcome::Finished(file) = outcome else { return true };
            let Some(files) = gone.files else {
                gone.file = Some(file.clone());
                return true;
            };
            (file, files)
        };
        if let Some(kept) = self.removed_finished(&mut last, running, file, files) {
            let name = kept.file_name().unwrap_or_default().to_string_lossy().into_owned();
            eprintln!("Delete: {name} finished after its download was deleted and couldn't go: it was left where it is");
        }
        true
    }

    /// These downloads leave the rounds of retries (§11.2): the user resumed, restarted or deleted them.
    fn leave_rounds(&self, ids: &[u64]) {
        let q = {
            let mut q = self.inner.queue.lock().unwrap();
            let before = q.retry.len();
            q.retry.retain(|id, _| !ids.contains(id));
            (q.retry.len() != before).then(|| q.clone())
        };
        if let Some(q) = q {
            self.save_queue(&q);
        }
    }

    /// Restart (§10): discards what was downloaded (and a finished file) and starts again from every source.
    pub fn restart(&self, ids: &[u64]) {
        let mut now_ids = Vec::new();
        {
            let slots = self.inner.slots.lock().unwrap();
            for slot in slots.iter().filter(|s| ids.contains(&s.entry.id)) {
                match &slot.running {
                    Some(r) => {
                        r.restart.store(true, Ordering::SeqCst);
                        r.control.pause();
                    }
                    None => now_ids.push(slot.entry.id),
                }
            }
        }
        for id in now_ids {
            self.discard(id);
        }
        self.resume(ids);
    }

    /// Forgets a stopped download's data: its resume state, its `.hdpart` file and its finished file.
    fn discard(&self, id: u64) {
        self.forget_password(id);
        let is_torrent = self.inner.slots.lock().unwrap().iter().any(|s| s.entry.id == id && s.entry.torrent.is_some());
        if is_torrent {
            self.discard_torrent(id);
        }
        let state = self.state_file(id);
        let dest = ResumeState::load(&state).ok().map(|s| s.dest);
        let _ = std::fs::remove_file(&state);
        let mut slots = self.inner.slots.lock().unwrap();
        let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id) else { return };
        let e = &mut slot.entry;
        if let Some(dest) = dest.or(e.dest.take()) {
            let _ = std::fs::remove_file(transfer::part_path(&dest));
            let _ = std::fs::remove_dir_all(crate::media::download::parts_folder(&dest));
            if e.status == Status::Finished {
                let _ = std::fs::remove_file(&dest);
            }
        }
        e.dest = None;
        e.moving = None;
        e.size = None;
        e.downloaded = 0;
        e.finished = None;
        e.used_connections = None;
        e.used_sources = None;
        e.unpack = None;
        e.status = Status::Waiting;
    }

    /// Connections ▸ Add / Remove Connection: how many connections a download may use (1–32), applied at once
    /// when it runs.
    pub fn set_connections(&self, id: u64, n: u32) {
        let n = n.clamp(1, 32);
        {
            let mut slots = self.inner.slots.lock().unwrap();
            let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id) else { return };
            slot.entry.connections = n;
            if let Some(r) = &slot.running {
                r.control.set_connections(n);
            }
        }
        self.save();
    }

    /// Pauses these downloads, keeping what's downloaded.
    pub fn pause(&self, ids: &[u64]) {
        let mut slots = self.inner.slots.lock().unwrap();
        for slot in slots.iter_mut().filter(|s| ids.contains(&s.entry.id)) {
            slot.reconnect = false;
            slot.go_on = false;
            if let Some(r) = &slot.running {
                r.control.pause();
            }
            // One fed by the browser that hasn't begun tells it to stop sending.
            crate::media::feed::stop(&slot.entry.url);
        }
    }

    /// Before an update replaces the app (Part II §18): pauses every running download and marks it to start again
    /// at the next launch, as Quit does; like Quit, nothing new starts meanwhile, and the queue keeps its state for
    /// the next launch. Returns the downloads paused, for `resume_after_update` when the update doesn't happen.
    pub fn pause_for_update(&self) -> Vec<u64> {
        self.inner.queue.lock().unwrap().quitting = true;
        let ids: Vec<u64> = {
            let mut slots = self.inner.slots.lock().unwrap();
            slots
                .iter_mut()
                .filter(|s| s.running.is_some())
                .map(|s| {
                    s.entry.resume_at_launch = true;
                    s.entry.id
                })
                .collect()
        };
        self.pause(&ids);
        self.save();
        ids
    }

    /// The update stopped (a failure, Cancel): the queue goes on, and so do the downloads `pause_for_update` paused,
    /// unmarked. One whose pause hasn't landed yet (the update failed at once) starts again when it does; one that
    /// failed meanwhile is left as it is.
    pub fn resume_after_update(&self, ids: &[u64]) {
        self.inner.queue.lock().unwrap().quitting = false;
        let mut again = Vec::new();
        for slot in self.inner.slots.lock().unwrap().iter_mut().filter(|s| ids.contains(&s.entry.id)) {
            // Still marked: the pause `pause_for_update` asked for, landed or not; any other end unmarked it.
            if !std::mem::take(&mut slot.entry.resume_at_launch) {
                continue;
            }
            if slot.running.is_some() {
                slot.go_on = true;
            }
            again.push(slot.entry.id);
        }
        self.resume(&again);
        self.save();
        self.pump();
    }

    /// Stop All (T6): stops the queue and pauses every running download.
    pub fn pause_all(&self) {
        self.stop_queue();
        self.pause_running();
    }

    fn pause_running(&self) {
        let ids: Vec<u64> = self.inner.slots.lock().unwrap().iter().filter(|s| s.running.is_some()).map(|s| s.entry.id).collect();
        self.pause(&ids);
    }

    /// Whether any download is running.
    pub fn any_running(&self) -> bool {
        self.inner.slots.lock().unwrap().iter().any(|s| s.running.is_some())
    }

    /// Removes these downloads from the list; with `delete_files`, their file or `.hdpart` file too.
    /// Delete (§10): removes the entries, and with `delete_files` sends their files (the finished file, or the
    /// `.hdpart` of an unfinished one) to the Trash, never erasing them. Returns the files that couldn't go to the
    /// Trash (a volume without one): they are left where they are.
    pub fn remove(&self, ids: &[u64], delete_files: bool) -> Vec<PathBuf> {
        self.remove_with(ids, if delete_files { Files::Trash } else { Files::Keep })
    }

    /// Delete Files for Good (the desktop apps' Delete alert, 2026-12-04): removes these downloads and erases their
    /// files (the finished file, or the `.hdpart` and a stream's pieces), never through any Trash, and leaves nothing
    /// for Undo; a torrent added to share files he already had sends them to the Trash instead (Undo brings it back).
    /// Returns the files that couldn't be erased.
    pub fn remove_for_good(&self, ids: &[u64]) -> Vec<PathBuf> {
        self.remove_with(ids, Files::Erase)
    }

    fn remove_with(&self, ids: &[u64], what: Files) -> Vec<PathBuf> {
        self.leave_rounds(ids);
        let delete_files = what != Files::Keep;
        let removed: Vec<Slot> = {
            let mut slots = self.inner.slots.lock().unwrap();
            let (gone, kept): (Vec<Slot>, Vec<Slot>) = slots.drain(..).partition(|s| ids.contains(&s.entry.id));
            *slots = kept;
            gone
        };
        let mut kept = Vec::new();
        let mut undo = Vec::new();
        let app_trash = self.app_trash();
        for r in removed.iter().filter_map(|s| s.running.as_ref()) {
            r.control.pause();
        }
        for s in &removed {
            crate::media::feed::stop(&s.entry.url);
        }
        // Kept for Undo and Restore, or sent to the Trash with its file, a running download is first let stop and save
        // where it got to: its task holds the other reference to `Running` until it has (on Windows an open file
        // can't be moved, so it stayed behind; reviewer, #89).
        if app_trash.is_some() || delete_files {
            let until = Instant::now() + std::time::Duration::from_secs(5);
            while Instant::now() < until && removed.iter().filter_map(|s| s.running.as_ref()).any(|r| Arc::strong_count(r) > 1) {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        // A torrent leaves the engine before its files move: it holds them open while it shares or is paused.
        for s in removed.iter().filter(|s| s.entry.torrent.is_some()) {
            self.drop_torrent_now(s.entry.id, false);
        }
        for slot in &removed {
            // A running download's file is named in its resume state until it ends.
            let mut entry = slot.entry.clone();
            if entry.dest.is_none() {
                entry.dest = ResumeState::load(&self.state_file(entry.id)).ok().map(|s| s.dest);
            }
            // Its finishing steps (an MP3, a join, an S31 move) ended while this Delete waited: it goes as Finished,
            // with the file they made.
            if entry.torrent.is_none()
                && let Some(file) = slot.running.as_ref().and_then(|r| r.gone.lock().unwrap().file.take())
            {
                finished_entry(&mut entry, file);
            }
            let files: Vec<PathBuf> = match (&entry.dest, delete_files) {
                // A torrent's own files: its folder, or its files and their kept parts in a folder shared with others.
                (Some(_), true) if entry.torrent.is_some() => self.torrent_files(&entry).into_iter().filter(|f| f.exists()).collect(),
                (Some(dest), true) => {
                    let part = transfer::part_path(dest);
                    let pieces = entry.stream.then(|| crate::media::download::parts_folder(dest));
                    let done = (entry.status == Status::Finished).then(|| dest.clone());
                    [Some(part), pieces, done].into_iter().flatten().filter(|f| f.exists()).collect()
                }
                _ => Vec::new(),
            };
            // Files that were his before a torrent was added to share them go to the Trash, as on Restart.
            let his = entry.torrent.as_ref().is_some_and(|t| t.theirs);
            if what == Files::Erase && !his {
                let _ = std::fs::remove_file(self.state_file(entry.id));
                kept.extend(files.into_iter().filter(|f| if f.is_dir() { std::fs::remove_dir_all(f).is_err() } else { std::fs::remove_file(f).is_err() }));
                continue;
            }
            let run = slot.running.clone().filter(|_| entry.torrent.is_none());
            match &app_trash {
                // The app's own Trash keeps each download with its files, so Restore and Undo can put both back.
                Some(trash) => {
                    let (removed, not_moved) = self.put_away(&entry, run, &files, trash);
                    undo.push(removed);
                    kept.extend(not_moved);
                }
                // The system's Trash (the desktop apps): Undo brings the entry back; its files, if they went, are put
                // back from the Trash itself.
                None => {
                    undo.push(self.keep_for_undo(&entry, run));
                    kept.extend(files.into_iter().filter(|f| self.trash(f).is_err()));
                }
            }
        }
        let mut last = self.inner.last_removed.lock().unwrap();
        if what == Files::Erase {
            // Nothing of a delete for good comes back, and an older Delete's Undo would bring back the wrong thing.
            last.clear();
        }
        // A Delete that removed nothing leaves the last one's Undo as it was.
        if !undo.is_empty() {
            *last = undo;
        }
        // One whose finishing steps still run (this Delete stopped waiting for them) leaves its file to the finish,
        // which ends with it as this Delete says; one that ended meanwhile is dealt with here.
        for r in removed.iter().filter(|s| s.entry.torrent.is_none()).filter_map(|s| s.running.as_ref()) {
            let file = {
                let mut gone = r.gone.lock().unwrap();
                gone.files = Some(what);
                gone.file.take()
            };
            if let Some(file) = file {
                kept.extend(self.removed_finished(&mut last, r, &file, what));
            }
        }
        drop(last);
        self.save();
        self.pump();
        kept
    }

    /// Starts fetching a link while New Download is still open (enhancements.md), into `folder` under `name` (or the
    /// server's name). It isn't in the list: `add` with `NewDownload::early` adopts it, `cancel_early` discards it.
    /// Returns its token.
    pub fn start_early(&self, url: &str, mirrors: &[String], folder: &Path, name: Option<&str>) -> u64 {
        let s = self.settings();
        let token = {
            let mut early = self.inner.early.lock().unwrap();
            let token = early.iter().map(|s| s.entry.id + 1).max().unwrap_or(EARLY_IDS);
            early.push(Slot {
                entry: Entry {
                    id: token,
                    url: url.to_string(),
                    mirrors: mirrors.to_vec(),
                    folder: folder.to_path_buf(),
                    name: name.map(str::to_string),
                    dest: None,
                    size: None,
                    downloaded: 0,
                    status: Status::Waiting,
                    connections: s.connections,
                    connections_per_server: s.connections_per_server,
                    retries: s.retries,
                    added: now(),
                    finished: None,
                    resume_at_launch: false,
                    stream: false,
                    choice: None,
                    dress: None,
                    speed_limit: None,
                    checksum: None,
                    verified: None,
                    needs_login: None,
                    note: None,
                    used_connections: None,
                    used_sources: None,
                    torrent: None,
                    unpack: None,
                    zip: None,
                    stays: false,
                    saved_in: None,
                    moving: None,
                    proxy: Default::default(),
                },
                running: None,
                reconnect: false,
                go_on: false,
            });
            token
        };
        self.start(token);
        token
    }

    /// Bytes an early download has fetched, and its size when known; `None` once it's gone.
    pub fn early_progress(&self, token: u64) -> Option<(u64, Option<u64>)> {
        let early = self.inner.early.lock().unwrap();
        let slot = early.iter().find(|s| s.entry.id == token)?;
        Some(match &slot.running {
            Some(r) => (r.progress.downloaded.load(Ordering::SeqCst), r.progress.size()),
            None => (slot.entry.downloaded, slot.entry.size),
        })
    }

    /// Stops an early download and waits (up to 10 s) until it has saved; returns its entry.
    fn stop_early(&self, token: u64) -> Option<Entry> {
        let running = self.inner.early.lock().unwrap().iter().find(|s| s.entry.id == token)?.running.clone();
        if let Some(r) = running {
            r.control.pause();
            let until = Instant::now() + std::time::Duration::from_secs(10);
            while Instant::now() < until && self.inner.early.lock().unwrap().iter().any(|s| s.entry.id == token && s.running.is_some()) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        let mut early = self.inner.early.lock().unwrap();
        let i = early.iter().position(|s| s.entry.id == token)?;
        Some(early.remove(i).entry)
    }

    /// Cancel in New Download: the early download and what it fetched are discarded.
    pub fn cancel_early(&self, token: u64) {
        if let Some(e) = self.stop_early(token) {
            self.discard_early(token, &e);
        }
    }

    fn discard_early(&self, token: u64, e: &Entry) {
        let dest = e.dest.clone().or_else(|| ResumeState::load(&self.state_file(token)).ok().map(|s| s.dest));
        if let Some(dest) = dest {
            let _ = std::fs::remove_file(transfer::part_path(&dest));
            if e.status == Status::Finished {
                let _ = std::fs::remove_file(&dest);
            }
        }
        let _ = std::fs::remove_file(self.state_file(token));
    }

    /// Download or Add in New Download: the early download becomes a list entry, its data moved to the chosen folder
    /// and name. `None` when it can't be used (another link, or it failed): the caller starts afresh.
    fn adopt_early(&self, token: u64, new: &NewDownload) -> Option<u64> {
        let fits = self.inner.early.lock().unwrap().iter().any(|s| s.entry.id == token && transfer::same_link(&s.entry.url, &new.url));
        if !fits {
            return None;
        }
        let e = self.stop_early(token)?;
        let state = ResumeState::load(&self.state_file(token)).ok();
        let finished = e.status == Status::Finished;
        let from = e.dest.clone().or_else(|| state.as_ref().map(|s| s.dest.clone()));
        // Failed, or can't continue where it stopped: discarded, and the caller starts afresh.
        let Some(from) = from.filter(|_| finished || state.as_ref().is_some_and(|s| s.resumable)) else {
            self.discard_early(token, &e);
            return None;
        };
        let name = new.name.clone().or(e.name.clone()).unwrap_or_else(|| name_from_url(&new.url));
        let mut to = new.folder.join(&name);
        if to != from {
            // A name taken meanwhile gets "name (2)" as a fresh download would.
            if to.exists() || transfer::part_path(&to).exists() {
                to = new.folder.join(free_name(&new.folder, &name));
            }
            let (src, dst) = if finished { (from.clone(), to.clone()) } else { (transfer::part_path(&from), transfer::part_path(&to)) };
            if std::fs::rename(&src, &dst).is_err() {
                // Another drive.
                let size = std::fs::metadata(&src).map(|m| m.len()).ok();
                if size.is_none() || std::fs::copy(&src, &dst).ok() != size {
                    let _ = std::fs::remove_file(&dst);
                    self.discard_early(token, &e);
                    return None;
                }
                let _ = std::fs::remove_file(&src);
            }
        }
        let id = {
            let mut slots = self.inner.slots.lock().unwrap();
            let id = slots.iter().map(|s| s.entry.id).max().unwrap_or(0) + 1;
            if let Some(mut state) = state.filter(|_| !finished) {
                state.dest = to.clone();
                state.url = new.url.clone();
                let _ = state.save(&self.state_file(id));
            }
            slots.push(Slot {
                entry: Entry {
                    id,
                    url: new.url.clone(),
                    mirrors: new.mirrors.clone(),
                    folder: new.folder.clone(),
                    name: Some(to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(name)),
                    dest: Some(to),
                    size: e.size,
                    downloaded: e.downloaded,
                    status: if finished { Status::Finished } else { Status::Waiting },
                    connections: new.connections.clamp(1, 32),
                    connections_per_server: new.connections_per_server.clamp(1, 32),
                    retries: new.retries,
                    added: now(),
                    finished: finished.then(now),
                    resume_at_launch: false,
                    stream: false,
                    choice: None,
                    dress: None,
                    speed_limit: None,
                    checksum: None,
                    verified: e.verified,
                    needs_login: None,
                    note: None,
                    used_connections: None,
                    used_sources: None,
                    torrent: None,
                    unpack: None,
                    zip: None,
                    stays: new.stays,
                    saved_in: None,
                    moving: None,
                    proxy: Default::default(),
                },
                running: None,
                reconnect: false,
                go_on: false,
            });
            id
        };
        let _ = std::fs::remove_file(self.state_file(token));
        // Mirrors added in New Download are checked from the download's next start.
        if !new.mirrors.is_empty() {
            let _ = transfer::add_mirrors_to_state(&self.state_file(id), &new.mirrors);
        }
        self.save();
        if new.start && !finished {
            self.resume(&[id]);
        } else {
            self.pump();
        }
        if finished {
            self.sort_finished(id);
        }
        Some(id)
    }

    /// Rename… (enhancements.md: more to do with a finished download): gives a finished download's file a new name in
    /// its folder. Returns the new path, or why it can't.
    pub fn rename_file(&self, id: u64, name: &str) -> Result<PathBuf, String> {
        let name = name.trim();
        if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) || (cfg!(windows) && name.contains([':', '*', '?', '"', '<', '>', '|'])) {
            return Err(crate::language::text("error.notFileName"));
        }
        let dest = self.finished_file(id)?;
        let folder = dest.parent().map(Path::to_path_buf).unwrap_or_default();
        self.move_file(id, &folder.join(name))
    }

    /// Move To… : moves a finished download's file to `target` (a new path, in this folder or another, on this drive or
    /// another). An existing file is never replaced. Returns the new path, or why it can't.
    pub fn move_file(&self, id: u64, target: &Path) -> Result<PathBuf, String> {
        // Moved by hand: S31 leaves it there from now on (§21).
        self.relocate(id, target, |e| {
            e.stays = true;
            e.saved_in = None;
        })
    }

    /// S31 (§21): a finished file moves into its category's folder, unless it stays where it was saved (see
    /// `sorted_folder`). A name in use there gets a number, as Keep Both names it (§5.6). One that can't be moved stays
    /// where it is.
    pub(crate) fn sort_finished(&self, id: u64) {
        let settings = self.settings();
        let folder = {
            let slots = self.inner.slots.lock().unwrap();
            slots.iter().find(|s| s.entry.id == id).and_then(|s| sorted_folder(&s.entry, &settings))
        };
        if let Some(folder) = folder {
            self.sort_into(id, folder);
        }
    }

    /// S31 at the finish (§21): where download `id`'s just-downloaded `file` moves, the folder made for it and the
    /// folder it was saved in, or `None` when it stays. Kept in `sorting` from now until it reads Finished.
    fn sort_target(&self, id: u64, running: &Arc<Running>, file: &Path, s: &Settings) -> Option<(PathBuf, PathBuf, PathBuf)> {
        let slots = self.inner.slots.lock().unwrap();
        // Only one in the list: an early download moves once it's added (`sort_finished`).
        let slot = slots.iter().find(|s| s.entry.id == id)?;
        if !slot.running.as_ref().is_some_and(|r| Arc::ptr_eq(r, running)) {
            return None;
        }
        let mut e = slot.entry.clone();
        e.dest = Some(file.to_path_buf());
        let folder = sorted_folder(&e, s)?;
        if file.parent().is_some_and(|p| crate::names::same_place(p, &folder)) {
            return None;
        }
        let name = file.file_name()?.to_string_lossy().into_owned();
        let target = free_place(&slots, id, &folder, &name);
        self.inner.sorting.lock().unwrap().insert(id, (Arc::as_ptr(running) as usize, folder.clone()));
        Some((target, folder, e.saved_in.unwrap_or(e.folder)))
    }

    /// Moves finished download `id`'s file into `folder`, its category's, as decided when it finished.
    fn sort_into(&self, id: u64, folder: PathBuf) {
        let target = {
            let slots = self.inner.slots.lock().unwrap();
            let Some(e) = slots.iter().find(|s| s.entry.id == id).map(|s| &s.entry) else { return };
            let Some(dest) = e.dest.clone().filter(|_| e.status == Status::Finished) else { return };
            if dest.parent().is_some_and(|p| crate::names::same_place(p, &folder)) {
                return;
            }
            let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if name.is_empty() {
                return;
            }
            let saved_in = e.saved_in.clone().unwrap_or_else(|| e.folder.clone());
            let mark = (e.url.clone(), e.dress.as_ref().and_then(|d| d.referer.clone()));
            (free_place(&slots, id, &folder, &name), saved_in, folder, mark)
        };
        let (target, saved_in, folder, (url, referer)) = target;
        if let Err(e) = std::fs::create_dir_all(&folder) {
            eprintln!("Categories: couldn't make {}: {e}", folder.display());
            self.edit_entry(id, |e| e.stays = true);
            return;
        }
        // Where it was saved goes with the new place at once: a Restart the moment it moved bases its folder on it
        // (moved a second time, into Music/Music, when it came a moment later).
        match self.relocate(id, &target, |e| e.saved_in = Some(saved_in)) {
            Ok(moved) => {
                // A copy to another drive doesn't carry the from-the-internet mark: put it on again.
                crate::web_mark::mark(&moved, &url, referer.as_deref());
            }
            Err(why) => {
                // It stays where it is from now on, so a split archive's other parts don't wait for it to come.
                eprintln!("Categories: {why}");
                self.edit_entry(id, |e| e.stays = true);
            }
        }
    }

    /// Moves finished download `id`'s file to `target`; `then` changes its entry together with its new place.
    fn relocate(&self, id: u64, target: &Path, then: impl FnOnce(&mut Entry)) -> Result<PathBuf, String> {
        let dest = self.finished_file(id)?;
        if target == dest {
            self.edit_entry(id, then);
            return Ok(dest);
        }
        let shown = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // Never onto another file, even one put there a moment ago; a new spelling of its own name is a rename.
        if let Err(e) = crate::names::move_to(&dest, target) {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                return Err(crate::language::text_with("error.fileExists", &[("name", &shown)]));
            }
            return Err(crate::language::text_with(
                "error.cantMove",
                &[("name", &dest.file_name().unwrap_or_default().to_string_lossy()), ("error", &e.to_string())],
            ));
        }
        {
            let mut slots = self.inner.slots.lock().unwrap();
            if let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id) {
                slot.entry.dest = Some(target.to_path_buf());
                slot.entry.name = Some(shown);
                if let Some(folder) = target.parent() {
                    slot.entry.folder = folder.to_path_buf();
                }
                then(&mut slot.entry);
            }
        }
        self.save();
        Ok(target.to_path_buf())
    }

    fn finished_file(&self, id: u64) -> Result<PathBuf, String> {
        let slots = self.inner.slots.lock().unwrap();
        let e = &slots.iter().find(|s| s.entry.id == id).ok_or_else(|| crate::language::text("error.downloadGone"))?.entry;
        match (&e.status, &e.dest) {
            (Status::Finished, Some(dest)) if dest.exists() => Ok(dest.clone()),
            (Status::Finished, _) => Err(crate::language::text("error.fileGone")),
            _ => Err(crate::language::text("error.onlyFinished")),
        }
    }

    /// Moves a file to the system's Trash (the Recycle Bin on Windows), or into the test trash folder when one is set.
    fn trash(&self, file: &Path) -> std::io::Result<()> {
        // A running download may still have its file open for a moment after the pause.
        let attempt = || match self.inner.trash_dir.lock().unwrap().clone() {
            Some(dir) => {
                std::fs::create_dir_all(&dir)?;
                let name = file.file_name().ok_or_else(|| std::io::Error::other("no file name"))?;
                std::fs::rename(file, dir.join(name))
            }
            None => crate::trash::to_system_trash(file),
        };
        let mut result = attempt();
        for _ in 0..20 {
            if result.is_ok() || !file.exists() {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
            result = attempt();
        }
        result
    }

    /// Servers' remembered connection limits, by host ("example.com:443"), for Settings.
    pub fn host_limits(&self) -> Vec<(String, u32)> {
        self.inner.learned.all().into_iter().map(|(h, l)| (h, l.connections)).collect()
    }

    /// Settings ▸ Forget: downloads learn every server's limit again.
    /// The sign-ins for links that need a login.
    pub fn vault(&self) -> &crate::vault::Vault {
        &self.inner.vault
    }

    /// Downloads that failed for want of a sign-in to `site` (or of the Administrator Password), to start again
    /// once it's given.
    pub fn waiting_for_login(&self, site: &str) -> Vec<u64> {
        let slots = self.inner.slots.lock().unwrap();
        slots
            .iter()
            .filter(|s| s.running.is_none() && s.entry.needs_login.as_deref().is_some_and(|h| site.is_empty() || crate::vault::covers(site, h)))
            .map(|s| s.entry.id)
            .collect()
    }

    pub fn forget_host_limits(&self) {
        self.inner.learned.forget();
    }

    /// Tests and test copies of the app: "the Trash" is this folder, so they never fill the user's real Trash.
    pub fn use_trash_folder(&self, dir: &Path) {
        *self.inner.trash_dir.lock().unwrap() = Some(dir.to_path_buf());
    }

    /// Tests only: `hook` runs on a download's thread the moment it is marked Finished, in its last place, before it
    /// unpacks.
    #[doc(hidden)]
    pub fn on_marked_finished(&self, hook: impl Fn(u64) + Send + Sync + 'static) {
        *self.inner.finish_hook.lock().unwrap() = Some(Arc::new(hook));
    }

    /// Tests only: `hook` runs on a download's thread once it is done downloading and S31 has decided to move it, in
    /// the instant before its file moves (it reads Finished once moved, §21).
    #[doc(hidden)]
    pub fn on_moving(&self, hook: impl Fn(u64) + Send + Sync + 'static) {
        *self.inner.moving_hook.lock().unwrap() = Some(Arc::new(hook));
    }

    /// Tests only: `hook` runs on a download's thread once its finishing steps are over (its S31 move too), in the
    /// instant before it reads Finished.
    #[doc(hidden)]
    pub fn on_finishing(&self, hook: impl Fn(u64) + Send + Sync + 'static) {
        *self.inner.finishing_hook.lock().unwrap() = Some(Arc::new(hook));
    }

    /// Start Queue (T4): starts waiting downloads, oldest first, while fewer than "Simultaneous downloads" run.
    pub fn start_queue(&self) {
        self.set_queue(|q| {
            // A new queue run: what an earlier stop ended gets rounds again, as in any run (§11.2).
            if !q.running {
                retry::forget_ended(&mut q.retry);
            }
            q.running = true;
        });
    }

    /// Stop Queue (T5): starts no more waiting downloads; running ones carry on. Rounds of retries end (§11.2).
    pub fn stop_queue(&self) {
        self.set_queue(|q| {
            q.running = false;
            retry::end(&mut q.retry);
        });
    }

    /// When the next round of retries starts (§11.2, seconds since 1970 on the scheduler's clock), while one is due.
    pub fn retry_due(&self) -> Option<i64> {
        retry::next(&self.inner.queue.lock().unwrap().retry).map(|(due, _)| due)
    }

    /// Retry Now (§11.2): the round that is due starts at once.
    pub fn retry_now(&self) {
        {
            let now = self.clock();
            retry::bring_forward(&mut self.inner.queue.lock().unwrap().retry, now);
        }
        self.tick();
    }

    /// Stop Retrying (§11.2): no more rounds; the failed stay failed, and a queue that was waiting for a round is
    /// done (Q4) at the next look, or once what runs now ends.
    pub fn stop_retrying(&self) {
        let q = {
            let mut q = self.inner.queue.lock().unwrap();
            retry::end(&mut q.retry);
            q.clone()
        };
        self.save_queue(&q);
    }

    pub fn queue_running(&self) -> bool {
        self.inner.queue.lock().unwrap().running
    }

    /// Downloads at once (S4, 1–10).
    pub fn set_downloads_at_once(&self, n: u32) {
        let s = Settings { downloads_at_once: n, ..self.settings() };
        self.set_settings(s);
    }

    /// The settings (§9) as saved.
    pub fn settings(&self) -> Settings {
        self.inner.settings.lock().unwrap().clone()
    }

    /// Saves the settings and applies them: the speed limit and Secure DNS at once, downloads at once to the queue, connections
    /// per server and retries to each download from its next start.
    pub fn set_settings(&self, s: Settings) {
        let s = s.clamped();
        let _ = s.save(&self.inner.dir);
        if !s.schedule.retry.on && self.inner.settings.lock().unwrap().schedule.retry.on {
            self.stop_retrying();
        }
        if s.schedule != self.inner.settings.lock().unwrap().schedule {
            // A new schedule counts from now: times already past today don't fire.
            let now = self.clock();
            self.inner.queue.lock().unwrap().checked = Some(now);
        }
        self.inner.limiter.set_rate(s.speed_limit);
        crate::dns::set(s.dns.clone());
        self.torrent_limits(s.speed_limit, s.torrents.upload_limit);
        *self.inner.settings.lock().unwrap() = s;
        self.pump();
    }

    /// The checksum to verify (the Options tab, §6), `None` for none. A running download checks it before naming
    /// its file; a finished one is checked now, on another thread, and its note says whether it matches.
    pub fn set_checksum(&self, id: u64, checksum: Option<crate::checksum::Checksum>) {
        let finished_file = {
            let mut slots = self.inner.slots.lock().unwrap();
            let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id) else { return };
            slot.entry.checksum = checksum.clone();
            slot.entry.verified = None;
            if let Some(r) = &slot.running {
                *r.progress.checksum.lock().unwrap() = checksum.clone();
            }
            (slot.entry.status == Status::Finished).then(|| slot.entry.dest.clone()).flatten()
        };
        self.save();
        if let (Some(path), Some(expected)) = (finished_file, checksum) {
            let this = Manager { _runtime: None, ..self.clone() };
            std::thread::spawn(move || {
                let name = expected.algorithm.name();
                let note = match crate::checksum::hash_file(&path, expected.algorithm) {
                    Ok(got) if got == expected.value => crate::language::text_with("checksum.matches", &[("name", &name)]),
                    Ok(_) => crate::language::text_with("checksum.differs", &[("name", &name)]),
                    Err(e) => crate::language::text_with("checksum.cantRead", &[("error", &e.to_string())]),
                };
                {
                    let mut slots = this.inner.slots.lock().unwrap();
                    if let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id && s.entry.checksum.as_ref() == Some(&expected)) {
                        slot.entry.verified = Some(note);
                    }
                }
                this.save();
            });
        }
    }

    /// Note… : the download's own note; blank removes it. Line breaks become spaces, so it fits one line of the list.
    pub fn set_note(&self, id: u64, note: &str) {
        let note = note.split_whitespace().collect::<Vec<_>>().join(" ");
        {
            let mut slots = self.inner.slots.lock().unwrap();
            let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id) else { return };
            slot.entry.note = (!note.is_empty()).then_some(note);
        }
        self.save();
    }

    /// One download's own speed limit (the Options tab), in bytes per second; `None` is none. Applies at once.
    pub fn set_speed_limit(&self, id: u64, limit: Option<u64>) {
        let limit = limit.filter(|&l| l > 0);
        {
            let mut slots = self.inner.slots.lock().unwrap();
            let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id) else { return };
            slot.entry.speed_limit = limit;
            if let Some(r) = &slot.running {
                r.limiter.set_rate(limit);
            }
        }
        self.save();
        // A torrent's engine keeps a limit of its own.
        self.set_torrent_limit(id, limit);
    }

    /// A download's own proxy (the Options tab, Part II §9.2), for it and its mirrors. Changed while it runs, it closes
    /// its connections and reconnects through the new one, going on from where it was; the status says so meanwhile.
    /// A torrent keeps the system's (its engine has one proxy for all), and so does an FTP download (its engine goes
    /// straight to the server). One finishing isn't stopped for it, and one already stopping (a pause) keeps it for
    /// its next run instead of starting again.
    pub fn set_proxy(&self, id: u64, proxy: crate::http::DownloadProxy) {
        {
            let mut slots = self.inner.slots.lock().unwrap();
            let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id) else { return };
            if slot.entry.torrent.is_some() || crate::ftp::is_ftp(&slot.entry.url) || slot.entry.proxy == proxy {
                return;
            }
            slot.entry.proxy = proxy;
            if let Some(r) = &slot.running
                && !r.progress.finishing.load(Ordering::SeqCst)
                && !r.control.is_stopping()
            {
                slot.reconnect = true;
                slot.go_on = true;
                r.control.pause();
            }
        }
        self.save();
    }

    fn set_queue(&self, change: impl FnOnce(&mut Queue)) {
        let q = {
            let mut q = self.inner.queue.lock().unwrap();
            change(&mut q);
            q.clone()
        };
        self.save_queue(&q);
        self.pump();
    }

    fn save_queue(&self, q: &Queue) {
        if let Ok(text) = serde_json::to_vec_pretty(q) {
            let _ = crate::settings::write_kept(&self.inner.dir, "queue.json", &text, false);
        }
    }

    /// The time the scheduler goes by, in seconds since 1970.
    fn clock(&self) -> i64 {
        now() as i64 + self.inner.clock_offset.load(Ordering::SeqCst)
    }

    /// The scheduler's now (moved by `advance_clock` in tests).
    pub fn scheduler_now(&self) -> i64 {
        self.clock()
    }

    /// Tests: moves the scheduler's clock forward by `seconds` and lets it look at once.
    pub fn advance_clock(&self, seconds: i64) {
        self.inner.clock_offset.fetch_add(seconds, Ordering::SeqCst);
        self.tick();
    }

    /// Runs every second: fires the schedule's events (§11.1) and notices when the queue is done.
    fn tick(&self) {
        // One look at a time: a look that ran between another's taking a due round and its downloads going back in
        // the queue saw a queue waiting for a round with none left, and ended it early (Q4 slept mid-rounds).
        let _ticking = self.inner.ticking.lock().unwrap_or_else(|e| e.into_inner());
        let now = self.clock();
        let schedule = self.inner.settings.lock().unwrap().schedule.clone();
        let event = {
            let mut q = self.inner.queue.lock().unwrap();
            if q.quitting {
                return;
            }
            let since = *q.checked.get_or_insert(now);
            q.checked = Some(now);
            schedule.last_event(since, now).map(|(_, e)| e)
        };
        match event {
            Some(Event::Start) => self.start_queue(),
            Some(Event::Stop) => self.stop_for_schedule(),
            None => {}
        }
        // §11.2: failed downloads whose round has come (at once, or the first look after the app was closed) go back
        // in the queue.
        let due = {
            let mut q = self.inner.queue.lock().unwrap();
            // Q5 off with a round still due (a queue.json kept from before it was turned off): the rounds end.
            if !schedule.retry.on && retry::next(&q.retry).is_some() {
                retry::end(&mut q.retry);
                let saved = q.clone();
                self.save_queue(&saved);
            }
            let due = if q.running && !q.quitting && schedule.retry.on { retry::take_due(&mut q.retry, now) } else { Vec::new() };
            (!due.is_empty()).then(|| (due, q.clone()))
        };
        if let Some((due, q)) = due {
            std::thread::sleep(self.inner.tuning.round_start_pause);
            {
                let mut slots = self.inner.slots.lock().unwrap();
                for slot in slots.iter_mut().filter(|s| due.contains(&s.entry.id) && s.running.is_none()) {
                    if matches!(slot.entry.status, Status::Failed(_)) {
                        slot.entry.status = Status::Waiting;
                    }
                }
            }
            self.save_queue(&q);
            self.save();
            self.pump();
        }
        let idle = self.idle();
        let mut q = self.inner.queue.lock().unwrap();
        if !q.running || q.quitting {
            q.busy = false;
            q.awaiting_round = false;
        } else if !idle {
            q.busy = true;
            q.awaiting_round = false;
        } else if q.busy {
            q.busy = false;
            // The failed whose reason may pass wait Q7 for their next round; Q4 waits for the last one.
            let planned = schedule.retry.on && {
                let slots = self.inner.slots.lock().unwrap();
                // A download deleted while its failure was being recorded leaves the rounds here.
                q.retry.retain(|id, _| slots.iter().any(|s| s.entry.id == *id));
                let still_failed = |id: u64| slots.iter().any(|s| s.entry.id == id && matches!(s.entry.status, Status::Failed(_)));
                retry::plan(&mut q.retry, still_failed, schedule.retry.times, now + i64::from(schedule.retry.wait_minutes) * 60)
            };
            if planned {
                let saved = q.clone();
                self.save_queue(&saved);
            }
            if retry::next(&q.retry).is_none() {
                q.done = true;
            } else {
                q.awaiting_round = true;
            }
        } else if q.awaiting_round && retry::next(&q.retry).is_none() {
            // Waiting for a round, and none is left: Stop Retrying, Q5 turned off, or the download deleted.
            q.awaiting_round = false;
            q.done = true;
        }
    }

    /// The schedule's stop time: the queue stops, and running downloads pause and wait in the queue again, so the
    /// next start carries on with them.
    fn stop_for_schedule(&self) {
        self.stop_queue();
        let mut slots = self.inner.slots.lock().unwrap();
        for slot in slots.iter_mut().filter(|s| s.running.is_some()) {
            slot.go_on = false;
            let r = slot.running.as_ref().unwrap();
            r.to_queue.store(true, Ordering::SeqCst);
            r.control.pause();
        }
    }

    /// Once, after the running queue finished its last download with nothing left waiting: what the scheduler's
    /// "When the queue is done" (Q4) asks for. `None` until then, or when it's set to do nothing.
    pub fn take_queue_done(&self) -> Option<WhenDone> {
        let done = std::mem::take(&mut self.inner.queue.lock().unwrap().done);
        let when = self.inner.settings.lock().unwrap().schedule.when_done;
        (done && when != WhenDone::Nothing).then_some(when)
    }

    /// The footer's words for the queue (§11): "Queue running, 2 waiting, stops at 07:00, then sleeps", or
    /// `None` when the queue is stopped with nothing waiting and nothing scheduled.
    pub fn queue_text(&self) -> Option<String> {
        if let Some(text) = self.retry_text() {
            return Some(text);
        }
        let waiting = self.inner.slots.lock().unwrap().iter().filter(|s| s.entry.status == Status::Waiting).count();
        let running = self.queue_running();
        let schedule = self.inner.settings.lock().unwrap().schedule.clone();
        let mut parts = Vec::new();
        match (running, waiting) {
            (true, 0) => parts.push(crate::language::text("queue.running")),
            (true, n) => parts.push(crate::language::text_with("queue.runningWaiting", &[("n", &n.to_string())])),
            (false, 0) => {}
            (false, n) => parts.push(crate::language::text_with("queue.stoppedWaiting", &[("n", &n.to_string())])),
        }
        if let Some(next) = schedule.next_text(self.clock()) {
            if parts.is_empty() {
                parts.push(crate::language::text("queue.stopped"));
            }
            parts.push(next);
        }
        if running {
            match schedule.when_done {
                WhenDone::Nothing => {}
                WhenDone::Quit => parts.push(crate::language::text("queue.thenQuits")),
                WhenDone::Sleep => parts.push(crate::language::text("queue.thenSleeps")),
                WhenDone::ShutDown => parts.push(crate::language::text("queue.thenShutsDown")),
            }
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// Nothing runs or waits in the queue.
    fn idle(&self) -> bool {
        !self.inner.slots.lock().unwrap().iter().any(|s| s.running.is_some() || s.entry.status == Status::Waiting)
    }

    /// The round of retries the queue waits for (§11.2), while it is done and one is due: what the footer's Retry Now
    /// and Stop Retrying act on.
    pub fn retry_round(&self) -> Option<RetryRound> {
        let q = self.inner.queue.lock().unwrap();
        let (due, number) = retry::next(&q.retry).filter(|_| q.running && self.idle())?;
        let to_retry = q.retry.values().filter(|r| r.due.is_some()).count();
        let failed = self.inner.slots.lock().unwrap().iter().filter(|s| matches!(s.entry.status, Status::Failed(_))).count();
        let times = self.inner.settings.lock().unwrap().schedule.retry.times;
        Some(RetryRound { number, times, failed, to_retry, wait: retry::minutes_seconds(due - self.clock()) })
    }

    /// A failed download's status hover while it waits for its round (§11.2): its reason, then "Retry 2 of 3 starts
    /// in 4:12, when the queue's failed downloads go back in it".
    pub fn retry_hover(&self, id: u64) -> Option<String> {
        let round = *self.inner.queue.lock().unwrap().retry.get(&id)?;
        let due = round.due?;
        let status = self.inner.slots.lock().unwrap().iter().find(|s| s.entry.id == id).map(|s| s.entry.status.clone())?;
        if !matches!(status, Status::Failed(_)) {
            return None;
        }
        let times = self.inner.settings.lock().unwrap().schedule.retry.times;
        Some(crate::language::text_with(
            "retry.statusHover",
            &[
                ("status", &crate::format::status_text(&status, None)),
                ("n", &(round.made + 1).to_string()),
                ("of", &times.to_string()),
                ("time", &retry::minutes_seconds(due - self.clock())),
            ],
        ))
    }

    /// While a round of retries is due (§11.2): "Queue done · 3 failed, 2 to retry · retry 2 of 3 in 4:12".
    fn retry_text(&self) -> Option<String> {
        let r = self.retry_round()?;
        Some(crate::language::text_with(
            "retry.queueDone",
            &[
                ("failed", &r.failed.to_string()),
                ("toRetry", &r.to_retry.to_string()),
                ("n", &r.number.to_string()),
                ("of", &r.times.to_string()),
                ("time", &r.wait),
            ],
        ))
    }

    /// Starts the oldest waiting downloads while the queue runs and has room. The queue lock is held throughout,
    /// so two calls can't both fill the same free place.
    fn pump(&self) {
        let mut q = self.inner.queue.lock().unwrap();
        if !q.running || q.quitting {
            return;
        }
        let next: Vec<u64> = {
            let slots = self.inner.slots.lock().unwrap();
            let busy = slots.iter().filter(|s| s.running.is_some()).count();
            let at_once = self.inner.settings.lock().unwrap().downloads_at_once;
            let free = (at_once as usize).saturating_sub(busy);
            let mut waiting: Vec<&Slot> =
                slots.iter().filter(|s| s.running.is_none() && s.entry.status == Status::Waiting).collect();
            waiting.sort_by_key(|s| s.entry.id);
            waiting.into_iter().take(free).map(|s| s.entry.id).collect()
        };
        for id in &next {
            self.start(*id);
        }
        // A download can finish between two of the scheduler's looks: starting one makes the queue busy.
        q.busy |= !next.is_empty();
        drop(q);
        if !next.is_empty() {
            self.save();
        }
    }

    /// Waits until no download is running (for tests and for quitting).
    pub fn wait_idle(&self, timeout: std::time::Duration) -> bool {
        let until = Instant::now() + timeout;
        while self.any_running() {
            if Instant::now() > until {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        true
    }

    /// The list, newest first.
    pub fn rows(&self) -> Vec<Row> {
        let rounds = self.inner.queue.lock().unwrap().retry.clone();
        let (times, categories) = {
            let s = self.inner.settings.lock().unwrap();
            (s.schedule.retry.times, s.categories.clone())
        };
        let now = self.clock();
        let slots = self.inner.slots.lock().unwrap();
        let mut rows: Vec<Row> = slots.iter().map(|s| row(s, &categories)).collect();
        for (r, slot) in rows.iter_mut().zip(slots.iter()) {
            if let Some(t) = &slot.entry.torrent {
                self.torrent_row(r, t);
            }
            self.unpack_row(r, &slot.entry);
        }
        // A failed download waiting for its round says so (§11.2): "Failed · retry 2 of 3 in 4:12".
        for r in rows.iter_mut().filter(|r| matches!(r.status, Status::Failed(_))) {
            if let Some(round) = rounds.get(&r.id)
                && let Some(due) = round.due
            {
                r.status_text = crate::language::text_with(
                    "retry.status",
                    &[("n", &(round.made + 1).to_string()), ("of", &times.to_string()), ("time", &retry::minutes_seconds(due - now))],
                );
            }
        }
        rows.sort_by(|a, b| b.added.cmp(&a.added).then(b.id.cmp(&a.id)));
        rows
    }
}

/// Whether it reconnects for a new proxy now: from the change until a connection of its new run receives.
fn reconnecting(slot: &Slot) -> bool {
    if slot.reconnect {
        return true;
    }
    let Some(r) = slot.running.as_ref().filter(|r| r.reconnecting.load(Ordering::SeqCst)) else { return false };
    if r.progress.active.load(Ordering::SeqCst) > 0 {
        r.reconnecting.store(false, Ordering::SeqCst);
        return false;
    }
    true
}

/// Auto speed-up's line on the Connections tab (§8), while it decides the number: "6 of 32 connections in use: a 7th
/// made it no faster". None once the number was set by hand, where it doesn't apply, or at the ceiling.
fn speed_up_text(p: &transfer::Progress) -> Option<String> {
    let (using, ceiling) = (p.using.load(Ordering::SeqCst) as u64, p.allowed.load(Ordering::SeqCst) as u64);
    let (u, c) = (using.to_string(), ceiling.to_string());
    match p.speed_up.load(Ordering::SeqCst) {
        transfer::SPEED_UP_ADDING => Some(crate::language::plural("connections.speedUp.adding", ceiling, &[("using", &u), ("ceiling", &c)])),
        transfer::SPEED_UP_DONE if using > 0 && using < ceiling => {
            let next = ordinal(using + 1);
            Some(crate::language::plural("connections.speedUp.stopped", ceiling, &[("using", &u), ("ceiling", &c), ("next", &next)]))
        }
        transfer::SPEED_UP_LIMITED if using < ceiling => {
            Some(crate::language::plural("connections.speedUp.limited", ceiling, &[("using", &u), ("ceiling", &c)]))
        }
        _ => None,
    }
}

/// 7 → "7th" (English), "7.ª" (Spanish).
fn ordinal(n: u64) -> String {
    let key = match (n % 100, n % 10) {
        (11..=13, _) => "connections.ordinal.th",
        (_, 1) => "connections.ordinal.st",
        (_, 2) => "connections.ordinal.nd",
        (_, 3) => "connections.ordinal.rd",
        _ => "connections.ordinal.th",
    };
    crate::language::text_with(key, &[("n", &n.to_string())])
}

fn row(slot: &Slot, categories: &crate::categories::Categories) -> Row {
    let e = &slot.entry;
    let mut status = e.status.clone();
    let (mut downloaded, mut size, mut speed, mut active) = (e.downloaded, e.size, 0u64, 0u32);
    let mut allowed = e.connections;
    let mut name = e.name.clone();
    let (mut in_use, mut known) = (0u32, 1 + e.mirrors.len() as u32);
    let mut live = Vec::new();
    let mut resumable = true;
    if let Some(r) = &slot.running {
        let p = &r.progress;
        downloaded = p.downloaded.load(Ordering::SeqCst);
        size = p.size().or(size);
        active = p.active.load(Ordering::SeqCst) as u32;
        // What it may use now: a stream's few pieces at once, a fed download's one, or what the engine allows.
        let now = p.allowed.load(Ordering::SeqCst) as u32;
        if now > 0 {
            allowed = now;
        }
        // While auto speed-up holds it below that ceiling, the number in use, so + and − start from it.
        let using = p.using.load(Ordering::SeqCst) as u32;
        if using > 0 {
            allowed = allowed.min(using);
        }
        if name.is_none() {
            name = p.name.lock().unwrap().clone();
        }
        let sources = p.sources();
        live = sources
            .iter()
            .filter(|s| s.active > 0)
            .map(|s| {
                let host = reqwest::Url::parse(&s.url).ok().and_then(|u| u.host_str().map(|h| match u.port() {
                    Some(port) => format!("{h}:{port}"),
                    None => h.to_string(),
                }));
                let n = s.active;
                crate::language::plural("connection.live", n as u64, &[("host", &host.unwrap_or_else(|| s.url.clone()))])
            })
            .collect();
        if !sources.is_empty() {
            // Mirrors just added count at once, before the engine takes them in at its next tick.
            known = (sources.len() as u32).max(known);
            in_use = sources.iter().filter(|s| s.active > 0).count() as u32;
        }
        // A stream or a fed download counts no connections per source: the one it's on is in use while data comes.
        if active > 0 && in_use == 0 {
            in_use = (sources.iter().filter(|s| s.status == transfer::SourceStatus::Working).count() as u32).max(1);
        }
        if active > 0 || downloaded > e.downloaded {
            status = Status::Downloading;
            resumable = p.resumable.load(Ordering::SeqCst);
        }
        if p.finishing.load(Ordering::SeqCst) || size.is_some_and(|s| s > 0 && downloaded >= s) {
            status = Status::Finishing;
        }
        speed = r.meter.lock().unwrap().sample(downloaded);
    }
    let fraction = size.filter(|&s| s > 0).map(|s| (downloaded as f64 / s as f64).min(1.0));
    let time_left = match (size, speed) {
        (Some(s), v) if v > 0 && slot.running.is_some() => Some(seconds_left(s, downloaded, v)),
        _ => None,
    };
    let name = name.unwrap_or_else(|| name_from_url(&e.url));
    // "photos-2026.zip (4 files)": its picks, not the whole zip; its kind is the zip's.
    let kind = FileKind::of(&name);
    let category = categories.of(&name, &e.url, e.dress.as_ref().and_then(|d| d.referer.as_deref()));
    let name = match &e.zip {
        Some(pick) => crate::language::plural("zip.picked", pick.files as u64, &[("name", &name)]),
        None => name,
    };
    // A new proxy's reconnect says so, through the gap between its runs too (§9.2).
    let reconnecting = reconnecting(slot);
    let status_text = if reconnecting { e.proxy.reconnecting_text() } else { format::status_text(&status, fraction) };
    if reconnecting && status == Status::Paused {
        status = Status::Connecting;
    }
    let running = slot.running.is_some();
    let used = e.used_sources.unwrap_or(if e.status == Status::Finished { 1 } else { 0 });
    let (connections_text, connections_sort) = if running {
        (format!("{active} / {allowed}"), active)
    } else {
        (e.used_connections.map(|n| n.to_string()).unwrap_or_default(), e.used_connections.unwrap_or(0))
    };
    let (mirrors_text, mirrors_sort) =
        if running { (format!("{in_use} / {known}"), in_use) } else { (crate::language::text_with("mirrors.usedOfKnown", &[("used", &used.to_string()), ("known", &known.to_string())]), used) };
    Row {
        id: e.id,
        kind,
        category,
        status_text,
        status,
        name,
        downloaded,
        size,
        fraction,
        speed,
        time_left,
        active_connections: active,
        allowed_connections: allowed,
        sources_in_use: in_use,
        sources_known: known,
        connections_text,
        mirrors_text,
        connections_sort,
        mirrors_sort,
        added: e.added,
        finished: e.finished,
        folder: e.folder.clone(),
        url: e.url.clone(),
        path: e.dest.clone(),
        live,
        resumable,
        needs_login: if slot.running.is_none() { e.needs_login.clone() } else { None },
        note: e.note.clone().unwrap_or_default(),
        unpacked: None,
        unpack_failed: false,
        unpack_percent: None,
    }
}

/// A link's file name before the server answers: the last part of its path, percent-decoded, without the query
/// ("My Movie.mkv"), or a stream's own name.
pub fn name_from_url(url: &str) -> String {
    if crate::media::download::is_stream_link(url) {
        return crate::media::download::stream_name(url);
    }
    if url.trim().to_ascii_lowercase().starts_with("magnet:") {
        return torrent::magnet_part(url, "dn").or_else(|| torrent::magnet_part(url, "xt")).unwrap_or_else(|| url.to_string());
    }
    if !url.contains("://") && is_torrent_link(url) {
        return Path::new(url).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| url.to_string());
    }
    reqwest::Url::parse(url)
        .map(|u| crate::http::file_name(&reqwest::header::HeaderMap::new(), &u))
        .unwrap_or_else(|_| url.to_string())
}

impl Meter {
    /// Bytes per second, averaged over about 3 seconds.
    fn sample(&mut self, bytes: u64) -> u64 {
        let elapsed = self.at.elapsed().as_secs_f64();
        if elapsed >= 0.25 {
            let now = bytes.saturating_sub(self.bytes) as f64 / elapsed;
            let weight = (elapsed / 3.0).min(1.0);
            self.speed = if self.speed == 0.0 { now } else { self.speed + (now - self.speed) * weight };
            self.at = Instant::now();
            self.bytes = bytes;
        }
        self.speed as u64
    }
}

/// What the New Download window shows once the first source answers (A3, A6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    pub name: String,
    pub size: Option<u64>,
    pub resumable: bool,
    /// The link is a web page (HTML): Add Links scans it for its files instead (§15).
    pub page: bool,
}

impl Manager {
    /// Asks the server about a link with a one-byte request: the file's name, size and whether it can resume.
    /// Reads a web page and lists the files and media it links to or plays, each checked with its server (§15). Blocks
    /// the calling thread (never the app's main thread) while it reads and checks.
    pub fn scan_page(&self, url: &str) -> Result<crate::media::scan::Scan, String> {
        self.scan_page_given(url, crate::media::scan::Given::default())
    }

    /// `scan_page` with what the browser extension hands over: the page as the browser shows it, every frame, the
    /// addresses it fetched and the browser's User-Agent.
    pub fn scan_page_given(&self, url: &str, given: crate::media::scan::Given) -> Result<crate::media::scan::Scan, String> {
        let (client, vault, url) = (self.client.clone(), self.inner.vault.clone(), url.to_string());
        self.handle.block_on(async move { crate::media::scan::scan(&client, &url, vault, given).await })
    }

    /// Blocks the calling thread (never the app's main thread) for up to 20 seconds.
    pub fn probe(&self, url: &str) -> Result<Probe, String> {
        self.probe_dressed(url, None)
    }

    /// `probe` asked for as the browser asked (`Dress`): a player's own headers, its token among them, which a guarded
    /// playlist wants for its first answer too.
    pub fn probe_dressed(&self, url: &str, dress: Option<&transfer::Dress>) -> Result<Probe, String> {
        let parsed = reqwest::Url::parse(url.trim()).map_err(|_| crate::language::text("links.notWebLink"))?;
        if parsed.scheme() == "ftp" {
            let vault = self.inner.vault.clone();
            return self.handle.block_on(async move { crate::ftp::probe(parsed.as_str(), &vault).await });
        }
        let client = self.client.clone();
        let vault = self.inner.vault.clone();
        let dress = dress.cloned();
        self.handle.block_on(async move {
            let sent = transfer::signed_as(client.get(parsed.clone()), &parsed, &vault, dress.as_ref())
                .header(reqwest::header::RANGE, "bytes=0-0")
                .header(reqwest::header::ACCEPT_ENCODING, "identity")
                .send();
            let response = tokio::time::timeout(std::time::Duration::from_secs(20), sent)
                .await
                .map_err(|_| crate::language::text("error.noAnswer"))?
                .map_err(|e| transfer::error_text(&e))?;
            let status = response.status();
            if status == reqwest::StatusCode::UNAUTHORIZED {
                return Err(transfer::login_needed());
            }
            if !status.is_success() {
                return Err(format!("{} {}", status.as_u16(), status.canonical_reason().unwrap_or("")).trim().to_string());
            }
            let ranged = status == reqwest::StatusCode::PARTIAL_CONTENT;
            let size = if ranged { crate::http::content_range_total(response.headers()) } else { response.content_length() };
            Ok(Probe {
                name: crate::http::file_name(response.headers(), response.url()),
                size,
                resumable: ranged && size.is_some(),
                page: response
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|t| t.to_ascii_lowercase().contains("html")),
            })
        })
    }
}

/// The name a new file gets in `folder`: `name` itself, or "name (2).ext"… when taken (§5.1).
pub fn free_name(folder: &Path, name: &str) -> String {
    transfer::unique_path(folder, name).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| name.to_string())
}

/// What the Download window shows (§6): the segments, the connections and the sources.
#[derive(Clone, Debug)]
pub struct Detail {
    pub row: Row,
    pub segments: Vec<crate::segments::Segment>,
    pub connections: Vec<transfer::ConnInfo>,
    pub sources: Vec<transfer::SourceInfo>,
    /// The download's own speed limit, bytes per second.
    pub speed_limit: Option<u64>,
    pub checksum: Option<crate::checksum::Checksum>,
    /// "SHA-256 matches (f.bin.sha256)", or a finished file's mismatch.
    pub verified: Option<String>,
    /// Its own proxy (the Options tab, Part II §9.2).
    pub proxy: crate::http::DownloadProxy,
    /// It reconnects through a new proxy: the header shows `row.status_text` with a spinner.
    pub reconnecting: bool,
    /// Auto speed-up's line, while it decides the number (§8): "6 of 32 connections in use: a 7th made it no faster".
    pub speed_up: Option<String>,
}

impl Manager {
    /// Export Links (§5.8): these downloads (all with none given), oldest first, each named with its link and mirrors
    /// under it, as a tree.
    pub fn links_tree(&self, ids: &[u64]) -> String {
        let categories = self.settings().categories;
        let slots = self.inner.slots.lock().unwrap();
        let mut files: Vec<(u64, String, Vec<String>)> = slots
            .iter()
            .filter(|s| ids.is_empty() || ids.contains(&s.entry.id))
            .map(|s| {
                let name = row(s, &categories).name;
                (s.entry.id, name, std::iter::once(s.entry.url.clone()).chain(s.entry.mirrors.iter().cloned()).collect())
            })
            .collect();
        files.sort_by_key(|f| f.0);
        crate::links::tree(&files.into_iter().map(|(_, n, l)| (n, l)).collect::<Vec<_>>())
    }

    /// The Download window's view of a download: live while it runs, from its saved state otherwise.
    pub fn detail(&self, id: u64) -> Option<Detail> {
        let categories = self.settings().categories;
        let slots = self.inner.slots.lock().unwrap();
        let slot = slots.iter().find(|s| s.entry.id == id)?;
        let mut row = row(slot, &categories);
        // As in the list: "Unpacking 45%", or the folder it was unpacked into (§20; Android's Info shows it).
        self.unpack_row(&mut row, &slot.entry);
        if let Some(r) = &slot.running {
            let p = &r.progress;
            let mut sources = p.sources();
            if sources.is_empty() {
                sources = saved_sources(&slot.entry, None);
            }
            return Some(Detail {
                row,
                segments: p.segments.lock().unwrap().clone(),
                connections: p.connections.lock().unwrap().clone(),
                sources,
                speed_limit: slot.entry.speed_limit,
                checksum: slot.entry.checksum.clone(),
                verified: slot.entry.verified.clone(),
                proxy: slot.entry.proxy.clone(),
                reconnecting: reconnecting(slot),
                speed_up: speed_up_text(p),
            });
        }
        let state = ResumeState::load(&self.state_file(id)).ok();
        let segments = match (&state, slot.entry.status == Status::Finished, slot.entry.size) {
            (_, true, Some(size)) => vec![crate::segments::Segment { start: 0, end: size, pos: size, owner: None }],
            (Some(s), _, _) => s.segments.clone(),
            _ => Vec::new(),
        };
        Some(Detail {
            sources: saved_sources(&slot.entry, state.as_ref()),
            row,
            segments,
            connections: Vec::new(),
            speed_limit: slot.entry.speed_limit,
            checksum: slot.entry.checksum.clone(),
            verified: slot.entry.verified.clone(),
            proxy: slot.entry.proxy.clone(),
            reconnecting: reconnecting(slot),
            speed_up: None,
        })
    }

    /// Add Mirror… (§7.1): M2 on a running download (checked at once, then used without a pause), M3 on a
    /// stopped one (saved and used when it resumes). Links already among its sources are ignored.
    pub fn add_mirrors(&self, id: u64, urls: &[String]) -> usize {
        let added = {
            let mut slots = self.inner.slots.lock().unwrap();
            let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id) else { return 0 };
            let e = &mut slot.entry;
            let mut added = Vec::new();
            for url in urls.iter().map(|u| u.trim()).filter(|u| reqwest::Url::parse(u).is_ok()) {
                let known = transfer::same_link(&e.url, url) || e.mirrors.iter().any(|m| transfer::same_link(m, url));
                if !known && !added.iter().any(|a: &String| transfer::same_link(a, url)) {
                    added.push(url.to_string());
                }
            }
            e.mirrors.extend(added.iter().cloned());
            match &slot.running {
                Some(r) => r.control.add_mirrors(added.clone()),
                None => {
                    let _ = transfer::add_mirrors_to_state(&self.state_file(id), &added);
                }
            }
            added.len()
        };
        self.save();
        added
    }

    /// Make Main Link (Mirrors tab, §7.3): a mirror becomes the download's link and the old link its first mirror.
    /// A running download goes on without a pause; what was downloaded is kept either way. False when `url` isn't
    /// one of its mirrors.
    pub fn make_main(&self, id: u64, url: &str) -> bool {
        {
            let mut slots = self.inner.slots.lock().unwrap();
            let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id) else { return false };
            if !slot.entry.mirrors.iter().any(|m| transfer::same_link(m, url)) {
                return false;
            }
            let new = slot.entry.mirrors.iter().find(|m| transfer::same_link(m, url)).cloned().unwrap_or_default();
            promote(&mut slot.entry, &new);
            if slot.running.is_none() {
                self.edit_state(id, |s| s.url = new);
            }
        }
        self.save();
        true
    }

    /// Remove (Mirrors tab): drops a mirror; its connections move to the other sources. The original link stays.
    pub fn remove_source(&self, id: u64, url: &str) {
        {
            let mut slots = self.inner.slots.lock().unwrap();
            let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id) else { return };
            if transfer::same_link(&slot.entry.url, url) {
                return;
            }
            slot.entry.mirrors.retain(|m| !transfer::same_link(m, url));
            match &slot.running {
                Some(r) => r.control.remove_source(url),
                None => self.edit_state(id, |s| s.sources.retain(|x| !transfer::same_link(&x.url, url))),
            }
        }
        self.save();
    }

    /// The on/off checkbox of a source (§7.3). At least one source stays on.
    pub fn set_source_enabled(&self, id: u64, url: &str, on: bool) {
        let slots = self.inner.slots.lock().unwrap();
        let Some(slot) = slots.iter().find(|s| s.entry.id == id) else { return };
        match &slot.running {
            Some(r) => r.control.set_source_enabled(url, on),
            None => self.edit_state(id, |s| {
                let others_on = s.sources.iter().any(|x| !transfer::same_link(&x.url, url) && x.enabled);
                if let Some(x) = s.sources.iter_mut().find(|x| transfer::same_link(&x.url, url))
                    && (on || others_on)
                {
                    x.enabled = on;
                }
            }),
        }
    }

    fn edit_state(&self, id: u64, change: impl FnOnce(&mut ResumeState)) {
        let path = self.state_file(id);
        if let Ok(mut state) = ResumeState::load(&path) {
            change(&mut state);
            let _ = state.save(&path);
        }
    }
}

/// The sources of a stopped download: from its saved state, else its link and mirrors (not checked yet).
fn saved_sources(e: &Entry, state: Option<&ResumeState>) -> Vec<transfer::SourceInfo> {
    let info = |url: &str, status: transfer::SourceStatus, enabled: bool| transfer::SourceInfo {
        url: url.to_string(),
        status,
        enabled,
        active: 0,
        speed: 0,
        bytes: 0,
    };
    match state {
        Some(s) if !s.sources.is_empty() => s
            .sources
            .iter()
            .map(|x| {
                let status = match &x.status {
                    transfer::SourceStatus::Working | transfer::SourceStatus::Slow => transfer::SourceStatus::Idle,
                    other => other.clone(),
                };
                info(&x.url, status, x.enabled)
            })
            .collect(),
        _ => std::iter::once(&e.url)
            .chain(e.mirrors.iter())
            .map(|u| info(u, transfer::SourceStatus::Idle, true))
            .collect(),
    }
}

/// Seconds until the rest is in at this speed, rounded up: it says 0 only when nothing is left (a row read "0 s"
/// with 1.3 MB to go at 1.4 MB/s).
fn seconds_left(size: u64, downloaded: u64, speed: u64) -> u64 {
    size.saturating_sub(downloaded).div_ceil(speed)
}

#[cfg(test)]
mod speed_up_tests {
    use std::sync::atomic::Ordering;

    fn line(state: u8, using: usize, ceiling: usize) -> Option<String> {
        let p = crate::transfer::Progress::new();
        p.speed_up.store(state, Ordering::SeqCst);
        p.using.store(using, Ordering::SeqCst);
        p.allowed.store(ceiling, Ordering::SeqCst);
        super::speed_up_text(&p)
    }

    #[test]
    fn auto_speed_ups_line_says_why_it_uses_the_number_it_does() {
        use crate::transfer::{SPEED_UP_ADDING, SPEED_UP_DONE, SPEED_UP_LIMITED, SPEED_UP_OFF};
        assert_eq!(line(SPEED_UP_DONE, 6, 32).as_deref(), Some("6 of 32 connections in use: a 7th made it no faster"));
        assert_eq!(line(SPEED_UP_ADDING, 5, 32).as_deref(), Some("5 of 32 connections in use: adding while each makes it faster"));
        // At the ceiling, or set by hand: the tab's usual count says it all.
        assert_eq!(line(SPEED_UP_LIMITED, 4, 32).as_deref(), Some("4 of 32 connections in use: the speed limit holds it back"));
        assert_eq!(line(SPEED_UP_DONE, 32, 32), None);
        assert_eq!(line(SPEED_UP_LIMITED, 32, 32), None);
        assert_eq!(line(SPEED_UP_OFF, 6, 32), None);
    }

    #[test]
    fn ordinals_end_as_english_writes_them() {
        let all: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 32, 111].into_iter().map(super::ordinal).collect();
        assert_eq!(all, ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "23rd", "32nd", "111th"]);
    }
}

#[cfg(test)]
mod time_left_tests {
    #[test]
    fn time_left_rounds_up_and_is_zero_only_when_nothing_is_left() {
        assert_eq!(super::seconds_left(2_000_000, 700_000, 1_400_000), 1);
        assert_eq!(super::seconds_left(8_400_000, 7_900_000, 615_000), 1);
        assert_eq!(super::seconds_left(9_000_000, 900_000, 350_000), 24);
        assert_eq!(super::seconds_left(4_000_000, 4_000_000, 1_000), 0);
    }
}
