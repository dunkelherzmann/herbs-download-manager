//! The Swift-facing API of hd-core, generated into Swift by UniFFI for the macOS app.
//! The Windows and Linux apps are Rust and call hd-core directly.

uniffi::setup_scaffolding!();

use hd_core::schedule;
use hd_core::settings;

/// The scheduler's "When the queue is done" (§11.1 Q4).
#[derive(uniffi::Enum, Clone, Copy, PartialEq, Eq)]
pub enum WhenDone {
    Nothing,
    Quit,
    Sleep,
    ShutDown,
}

impl From<schedule::WhenDone> for WhenDone {
    fn from(w: schedule::WhenDone) -> Self {
        match w {
            schedule::WhenDone::Nothing => WhenDone::Nothing,
            schedule::WhenDone::Quit => WhenDone::Quit,
            schedule::WhenDone::Sleep => WhenDone::Sleep,
            schedule::WhenDone::ShutDown => WhenDone::ShutDown,
        }
    }
}

impl From<WhenDone> for schedule::WhenDone {
    fn from(w: WhenDone) -> Self {
        match w {
            WhenDone::Nothing => schedule::WhenDone::Nothing,
            WhenDone::Quit => schedule::WhenDone::Quit,
            WhenDone::Sleep => schedule::WhenDone::Sleep,
            WhenDone::ShutDown => schedule::WhenDone::ShutDown,
        }
    }
}

#[derive(uniffi::Enum)]
pub enum WhenFileExists {
    Ask,
    KeepBoth,
    Skip,
    Replace,
}

#[derive(uniffi::Record)]
pub struct Settings {
    pub save_to: Option<String>,
    pub connections: u32,
    pub connections_per_server: u32,
    pub downloads_at_once: u32,
    pub speed_limit: Option<u64>,
    pub retries: u32,
    pub when_file_exists: WhenFileExists,
    pub look_for_checksum_files: bool,
    pub notify_when_finished: bool,
    /// S16: links copied in other apps open Add Links.
    pub watch_clipboard: bool,
    pub keep_server_date: bool,
    /// The scheduler (§11.1): start and stop times in minutes after midnight, `None` for off.
    pub schedule_start: Option<u32>,
    pub schedule_stop: Option<u32>,
    /// Seven days, Monday first.
    pub schedule_days: Vec<bool>,
    pub when_done: WhenDone,
    /// S13: the most lines of a stream's picture (1080 for 1080p); `None` is Highest.
    pub stream_quality: Option<u32>,
    /// S14: sound languages in order; empty is the stream's own sound.
    pub sound_languages: Vec<String>,
    /// S15: subtitle languages kept in a stream's file; empty for none, `*` for all.
    pub subtitle_languages: Vec<String>,
    /// S24: `off`, `cloudflare`, `google`, `quad9`, or a custom `https://` address (§9.3).
    pub secure_dns: String,
    /// S27: unpack archives when they finish (§20).
    pub unpack_on: bool,
    /// S28: once unpacked, the archive goes to the app's own Trash (else it stays).
    pub unpack_trash: bool,
}

impl From<settings::Settings> for Settings {
    fn from(s: settings::Settings) -> Self {
        Settings {
            save_to: s.save_to,
            connections: s.connections,
            connections_per_server: s.connections_per_server,
            downloads_at_once: s.downloads_at_once,
            speed_limit: s.speed_limit,
            retries: s.retries,
            when_file_exists: match s.when_file_exists {
                settings::WhenFileExists::Ask => WhenFileExists::Ask,
                settings::WhenFileExists::KeepBoth => WhenFileExists::KeepBoth,
                settings::WhenFileExists::Skip => WhenFileExists::Skip,
                settings::WhenFileExists::Replace => WhenFileExists::Replace,
            },
            look_for_checksum_files: s.look_for_checksum_files,
            notify_when_finished: s.notify_when_finished,
            watch_clipboard: s.watch_clipboard,
            keep_server_date: s.keep_server_date,
            schedule_start: s.schedule.start,
            schedule_stop: s.schedule.stop,
            schedule_days: s.schedule.days.to_vec(),
            when_done: s.schedule.when_done.into(),
            stream_quality: s.stream_quality,
            sound_languages: s.sound_languages,
            subtitle_languages: s.subtitle_languages,
            secure_dns: s.dns.key().to_string(),
            unpack_on: s.unpack.on,
            unpack_trash: s.unpack.then == hd_core::unpack::Then::Trash,
        }
    }
}

impl From<Settings> for settings::Settings {
    fn from(s: Settings) -> Self {
        s.over(settings::Settings::default())
    }
}

impl Settings {
    /// The phone's settings over `kept`: every setting this record doesn't carry (the retry rounds, the torrents, the
    /// desktop's own) keeps its value from `kept`.
    fn over(self, kept: settings::Settings) -> settings::Settings {
        let s = self;
        settings::Settings {
            save_to: s.save_to.filter(|p| !p.is_empty()),
            connections: s.connections,
            connections_per_server: s.connections_per_server,
            downloads_at_once: s.downloads_at_once,
            speed_limit: s.speed_limit,
            retries: s.retries,
            when_file_exists: match s.when_file_exists {
                WhenFileExists::Ask => settings::WhenFileExists::Ask,
                WhenFileExists::KeepBoth => settings::WhenFileExists::KeepBoth,
                WhenFileExists::Skip => settings::WhenFileExists::Skip,
                WhenFileExists::Replace => settings::WhenFileExists::Replace,
            },
            look_for_checksum_files: s.look_for_checksum_files,
            notify_when_finished: s.notify_when_finished,
            watch_clipboard: s.watch_clipboard,
            keep_server_date: s.keep_server_date,
            schedule: schedule::Schedule {
                start: s.schedule_start,
                stop: s.schedule_stop,
                days: std::array::from_fn(|i| s.schedule_days.get(i).copied().unwrap_or(true)),
                when_done: s.when_done.into(),
                retry: kept.schedule.retry,
            },
            stream_quality: s.stream_quality,
            sound_languages: s.sound_languages,
            subtitle_languages: s.subtitle_languages,
            dns: hd_core::dns::SecureDns::from_key(&s.secure_dns),
            unpack: hd_core::unpack::Settings {
                on: s.unpack_on,
                then: if s.unpack_trash { hd_core::unpack::Then::Trash } else { hd_core::unpack::Then::Stays },
            },
            ..kept
        }
    }
}

/// What Add Links says of a link that didn't answer as a file: "Needs a sign-in", or "Offline (404 Not Found)".
#[uniffi::export]
pub fn offline_text(error: String) -> String {
    hd_core::format::offline_text(&error)
}

#[uniffi::export]
pub fn core_version() -> String {
    hd_core::version().to_string()
}

#[uniffi::export]
pub fn default_settings() -> Settings {
    settings::Settings::default().into()
}

/// Checks a custom Secure DNS address with one lookup (S24, §9.3): the setting to keep (`secure_dns`), or why it can't
/// be used ("Couldn't reach dns.example.com: it stays Off"). Blocks: call it off the main thread.
#[uniffi::export]
pub fn check_secure_dns(address: String) -> Result<String, CoreError> {
    hd_core::dns::check_now(&address).map(|dns| dns.key().to_string()).map_err(|text| CoreError::Message { text })
}

/// The choices in the connections picker (1 to 32).
#[uniffi::export]
pub fn connection_choices() -> Vec<u32> {
    settings::CONNECTIONS.collect()
}

/// A stream's file name when only its sound is saved: the name given (else the stream's own, from its link), with
/// `.mp4` (or `.m4a`) made `.aac`.
#[uniffi::export]
pub fn sound_only_name(name: Option<String>, url: String) -> String {
    hd_core::media::sound_only_name(&name.unwrap_or_else(|| hd_core::media::download::stream_name(&url)))
}

/// A stream's file name from its link (`…/clip/index.m3u8` is `clip.mp4`): New Download's Name for a stream link.
#[uniffi::export]
pub fn stream_name(url: String) -> String {
    hd_core::media::download::stream_name(&url)
}

/// Whether a link is a stream's playlist or manifest by its address (`.m3u8`, `.mpd`).
#[uniffi::export]
pub fn is_stream_link(url: String) -> bool {
    hd_core::media::download::is_stream_link(&url)
}

/// S13's choices besides Highest, largest first (2160 … 360).
#[uniffi::export]
pub fn stream_quality_choices() -> Vec<u32> {
    hd_core::media::QUALITIES.to_vec()
}

/// A sound language S14 offers: its code (`de`) and its name in its own language (`Deutsch`).
#[derive(uniffi::Record)]
pub struct SoundLanguage {
    pub code: String,
    pub name: String,
}

#[uniffi::export]
pub fn sound_language_choices() -> Vec<SoundLanguage> {
    hd_core::media::LANGUAGES.iter().map(|(code, name)| SoundLanguage { code: code.to_string(), name: name.to_string() }).collect()
}

// --- The download list ------------------------------------------------------------------------------------------

use hd_core::format::{self, FileKind as CoreKind, Filter as CoreFilter};
use hd_core::manager::{self, Manager};

#[derive(uniffi::Enum, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Compressed,
    Documents,
    Music,
    Pictures,
    Video,
    Programs,
    Other,
}

impl From<CoreKind> for FileKind {
    fn from(k: CoreKind) -> Self {
        match k {
            CoreKind::Compressed => FileKind::Compressed,
            CoreKind::Documents => FileKind::Documents,
            CoreKind::Music => FileKind::Music,
            CoreKind::Pictures => FileKind::Pictures,
            CoreKind::Video => FileKind::Video,
            CoreKind::Programs => FileKind::Programs,
            CoreKind::Other => FileKind::Other,
        }
    }
}

impl From<FileKind> for CoreKind {
    fn from(k: FileKind) -> Self {
        CoreKind::ALL.into_iter().find(|c| FileKind::from(*c) == k).unwrap_or(CoreKind::Other)
    }
}

#[derive(uniffi::Enum, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Downloading,
    Paused,
    Finished,
    Unfinished,
}

impl From<Filter> for CoreFilter {
    fn from(f: Filter) -> Self {
        match f {
            Filter::All => CoreFilter::All,
            Filter::Downloading => CoreFilter::Downloading,
            Filter::Paused => CoreFilter::Paused,
            Filter::Finished => CoreFilter::Finished,
            Filter::Unfinished => CoreFilter::Unfinished,
        }
    }
}

/// What adding a link would do (see `DownloadManager::plan_add`).
#[derive(uniffi::Enum)]
pub enum AddPlan {
    New,
    /// The same file as this unfinished download: the link becomes its mirror.
    Mirror { id: u64 },
    /// A different file has the name the link is saved under (`name`): ask Skip, Replace or Keep Both (as
    /// `kept_name`).
    Clash { name: String, id: Option<u64>, path: Option<String>, size: Option<u64>, finished: bool, kept_name: String },
}

/// What adding a link did: a new download, or a mirror of the download with this id.
#[derive(uniffi::Record)]
pub struct AddResult {
    pub id: u64,
    pub as_mirror: bool,
}

#[derive(uniffi::Enum, Clone, PartialEq, Eq)]
pub enum DownloadStatus {
    Waiting,
    Connecting,
    Downloading,
    /// Every byte is in; the file is being flushed to disk and given its name.
    Finishing,
    Paused,
    Finished,
    Failed { reason: String },
}

impl From<manager::Status> for DownloadStatus {
    fn from(s: manager::Status) -> Self {
        match s {
            manager::Status::Waiting => DownloadStatus::Waiting,
            manager::Status::Connecting => DownloadStatus::Connecting,
            manager::Status::Downloading => DownloadStatus::Downloading,
            manager::Status::Finishing => DownloadStatus::Finishing,
            manager::Status::Paused => DownloadStatus::Paused,
            manager::Status::Finished => DownloadStatus::Finished,
            manager::Status::Failed(reason) => DownloadStatus::Failed { reason },
        }
    }
}

/// One line of the download list, with its texts ready to show.
#[derive(uniffi::Record)]
pub struct DownloadRow {
    pub id: u64,
    pub name: String,
    pub kind: FileKind,
    pub status: DownloadStatus,
    pub status_text: String,
    pub downloaded: u64,
    pub size: Option<u64>,
    pub size_text: String,
    /// 0–1, absent while the size is unknown.
    pub fraction: Option<f64>,
    pub speed: u64,
    pub speed_text: String,
    pub time_left: Option<u64>,
    pub time_left_text: String,
    pub active_connections: u32,
    pub allowed_connections: u32,
    pub sources_in_use: u32,
    pub sources_known: u32,
    /// The Connections and Mirrors columns: live while it runs ("6 / 32", "1 / 3"), what it used when not ("14",
    /// "2 of 3"), and the numbers they sort by.
    pub connections_text: String,
    pub mirrors_text: String,
    pub connections_sort: u32,
    pub mirrors_sort: u32,
    /// Seconds since 1970.
    pub added: u64,
    pub finished: Option<u64>,
    pub folder: String,
    pub url: String,
    pub path: Option<String>,
    /// While running: "host — N connections" per source in use.
    pub live: Vec<String>,
    /// False when pausing it means starting over (no source can resume).
    pub resumable: bool,
    /// A failed download's host that asks for a user name and password.
    pub needs_login: Option<String>,
    /// The user's note, "" for none.
    pub note: String,
    /// The folder a finished archive was unpacked into (§20).
    #[uniffi(default = None)]
    pub unpacked: Option<String>,
    /// Unpacking it failed: `status_text` says why, in red.
    #[uniffi(default = false)]
    pub unpack_failed: bool,
    /// While it unpacks: the share of the archive read, for the row's slim bar.
    #[uniffi(default = None)]
    pub unpack_percent: Option<u8>,
    /// Its category's key (§21): "music", "own:Lectures", "other".
    #[uniffi(default = "other")]
    pub category: String,
}

impl From<manager::Row> for DownloadRow {
    fn from(r: manager::Row) -> Self {
        let done = r.status == manager::Status::Finished;
        DownloadRow {
            id: r.id,
            kind: r.kind.into(),
            status_text: r.status_text,
            status: r.status.into(),
            size_text: format::size_text(r.downloaded, r.size, done),
            speed_text: format::speed_text(r.speed),
            time_left_text: format::time_left_text(r.time_left),
            name: r.name,
            downloaded: r.downloaded,
            size: r.size,
            fraction: r.fraction,
            speed: r.speed,
            time_left: r.time_left,
            active_connections: r.active_connections,
            allowed_connections: r.allowed_connections,
            sources_in_use: r.sources_in_use,
            sources_known: r.sources_known,
            connections_text: r.connections_text,
            mirrors_text: r.mirrors_text,
            connections_sort: r.connections_sort,
            mirrors_sort: r.mirrors_sort,
            added: r.added,
            finished: r.finished,
            folder: r.folder.to_string_lossy().into_owned(),
            url: r.url,
            path: r.path.map(|p| p.to_string_lossy().into_owned()),
            live: r.live,
            resumable: r.resumable,
            needs_login: r.needs_login,
            note: r.note,
            unpacked: r.unpacked.map(|p| p.to_string_lossy().into_owned()),
            unpack_failed: r.unpack_failed,
            unpack_percent: r.unpack_percent,
            category: r.category.key(),
        }
    }
}

/// An archive asking for its password (§20): "Photos.zip needs a password".
#[derive(uniffi::Record)]
pub struct PasswordAsk {
    pub id: u64,
    pub name: String,
    /// The password given last was wrong.
    pub wrong: bool,
    pub tries_left: u32,
}

/// The kind of archive a file of this name is, as a download's Info says it ("Zip", "7z"), or `None`.
#[uniffi::export]
pub fn archive_kind(name: String) -> Option<String> {
    hd_core::unpack::format_name(&name).map(str::to_string)
}

#[derive(Debug, uniffi::Error, thiserror::Error)]
pub enum CoreError {
    // The field isn't called `message`: Kotlin's exceptions have a `message` of their own (the Android bindings).
    #[error("{text}")]
    Io { text: String },
    /// A message to show as it is ("404 Not Found", "That isn't a web link").
    #[error("{text}")]
    Message { text: String },
}

/// What the server says about a link (New Download's Name and Size, A3 and A6).
#[derive(uniffi::Record)]
pub struct LinkInfo {
    pub name: String,
    pub size: Option<u64>,
    pub resumable: bool,
    /// A web page: Add Links scans it for its files (`scan_page`).
    pub page: bool,
}

/// A list or settings file the core couldn't read at its start and set aside (§10), for the app to say once.
#[derive(uniffi::Record)]
pub struct SetAside {
    /// `downloads.json` or `settings.json`.
    pub file: String,
    /// The name it is kept under in the data folder: `downloads.json.damaged-20261207-071200`.
    pub kept_as: String,
    /// The copy kept before the last save was read instead; otherwise the app started without it.
    pub from_backup: bool,
}

/// One file a page scan found (§15).
#[derive(uniffi::Record)]
pub struct FoundLink {
    pub url: String,
    pub name: String,
    pub size: Option<u64>,
    /// "Video stream", "Video", "Sound", "Picture"…
    pub kind: String,
    /// Added as a stream (joined into one MP4 under `name`).
    pub stream: bool,
}

#[derive(uniffi::Record)]
pub struct PageScan {
    pub title: String,
    pub found: Vec<FoundLink>,
}

/// What the in-app browser knows of a download a page started: the page (its Referer), its cookies for the link (a
/// Cookie header) and the browser's User-Agent.
#[derive(uniffi::Record)]
pub struct PageRequest {
    pub referer: Option<String>,
    pub cookies: Option<String>,
    pub user_agent: Option<String>,
}

/// The download list, kept in a folder (the app's data folder).
#[derive(uniffi::Object)]
pub struct DownloadManager {
    inner: Manager,
}

#[uniffi::export]
impl DownloadManager {
    #[uniffi::constructor]
    pub fn open(data_dir: String) -> Result<std::sync::Arc<Self>, CoreError> {
        Manager::open(std::path::Path::new(&data_dir))
            .map(|inner| std::sync::Arc::new(DownloadManager { inner }))
            .map_err(|e| CoreError::Io { text: e.to_string() })
    }

    /// The list or settings set aside as the list was opened (§10); empty when everything was read.
    pub fn damaged(&self) -> Vec<SetAside> {
        self.inner
            .damaged()
            .into_iter()
            .map(|d| SetAside {
                file: d.file.to_string(),
                kept_as: d.moved_to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                from_backup: d.from_backup,
            })
            .collect()
    }

    /// Adds a link; `start` runs it at once, otherwise it waits in the queue. A link to the same file as an
    /// unfinished download (same name, and same size when both are known) becomes that download's mirror.
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &self,
        url: String,
        mirrors: Vec<String>,
        folder: String,
        name: Option<String>,
        size: Option<u64>,
        connections: u32,
        start: bool,
        early: Option<u64>,
        stream: bool,
        sound_only: bool,
    ) -> AddResult {
        self.add_dressed(url, mirrors, folder, name, size, connections, start, early, stream, sound_only, None)
    }

    /// `add` for a download a page started in the in-app browser: asked for as the browser asked (its User-Agent, the
    /// page as Referer) and with the page's cookies, kept for this session as a sign-in for the link's site, as the
    /// desktop browser extension's downloads are (§13).
    #[allow(clippy::too_many_arguments)]
    pub fn add_from_page(
        &self,
        url: String,
        mirrors: Vec<String>,
        folder: String,
        name: Option<String>,
        size: Option<u64>,
        connections: u32,
        start: bool,
        early: Option<u64>,
        stream: bool,
        sound_only: bool,
        page: PageRequest,
    ) -> AddResult {
        self.remember_page(url.clone(), page.cookies.clone().unwrap_or_default(), page.referer.clone().unwrap_or_default());
        let dress = hd_core::transfer::Dress { user_agent: page.user_agent, referer: page.referer, origin: None, headers: Vec::new() };
        self.add_dressed(url, mirrors, folder, name, size, connections, start, early, stream, sound_only, Some(dress))
    }

    /// A page's cookies and address for a link's site, for this session only (New Download checks a link a page
    /// started with them, so a guarded link answers).
    pub fn remember_page(&self, url: String, cookies: String, referer: String) {
        if !cookies.is_empty() || !referer.is_empty() {
            hd_core::control::remember_page_sign_in(&self.inner, &url, &cookies, &referer);
        }
    }

    /// A message of the in-app browser's extension (the desktop extension's `hdm` requests: add, scan, feed,
    /// preview), as JSON, answered as JSON. `downloads`: where an add saves when Settings ▸ Save to is unset. Blocks.
    pub fn browser_message(&self, json: String, downloads: String) -> String {
        let answer = match serde_json::from_str::<hd_core::control::Request>(&json) {
            Ok(r) => hd_core::control::handle_browser(&self.inner, std::path::Path::new(&downloads), &r),
            Err(e) => hd_core::control::Answer { error: Some(hd_core::language::text_with("browser.notRequest", &[("error", &e.to_string())])), ..Default::default() },
        };
        serde_json::to_string(&answer).unwrap_or_else(|_| r#"{"ok":false}"#.into())
    }
}

// Not exported: the private helpers the adds and `plan_add` share.
impl DownloadManager {
    /// Sound only: Settings' quality and sound language, the picture left out.
    fn choice(&self, sound_only: bool) -> Option<hd_core::media::StreamChoice> {
        sound_only.then(|| hd_core::media::StreamChoice { sound_only: true, ..self.inner.settings().stream_choice() })
    }

    #[allow(clippy::too_many_arguments)]
    fn add_dressed(
        &self,
        url: String,
        mirrors: Vec<String>,
        folder: String,
        name: Option<String>,
        size: Option<u64>,
        connections: u32,
        start: bool,
        early: Option<u64>,
        stream: bool,
        sound_only: bool,
        dress: Option<hd_core::transfer::Dress>,
    ) -> AddResult {
        let s = self.inner.settings();
        let choice = self.choice(sound_only);
        let added = self.inner.add_or_mirror(manager::NewDownload {
            url,
            mirrors,
            folder: folder.into(),
            name,
            connections,
            connections_per_server: s.connections_per_server,
            retries: s.retries,
            start,
            size,
            early,
            stream,
            choice,
            dress,
            zip: None,
            stays: false,
        });
        AddResult { id: added.id(), as_mirror: matches!(added, manager::Added::MirrorOf(_)) }
    }
}

#[uniffi::export]
impl DownloadManager {

    /// What adding a link would do: become a mirror of an unfinished download of the same file, clash with a
    /// different file of that name in the list or the folder, or be a new download. `stream` and `sound_only` as
    /// `add` takes them: a stream is asked about the name it's saved under (`Rain.aac` for its sound), not its link's.
    pub fn plan_add(&self, url: String, name: Option<String>, folder: String, size: Option<u64>, stream: bool, sound_only: bool) -> AddPlan {
        let folder = std::path::Path::new(&folder);
        let choice = self.choice(sound_only);
        match self.inner.plan_add_link(&url, name.as_deref(), folder, size, stream, choice.as_ref()) {
            manager::Plan::New => AddPlan::New,
            manager::Plan::Mirror(id) => AddPlan::Mirror { id },
            manager::Plan::Clash(c) => AddPlan::Clash {
                name: self.inner.saved_name(&url, name.as_deref(), folder, stream, choice.as_ref()),
                id: c.id,
                path: c.path.map(|p| p.to_string_lossy().into_owned()),
                size: c.size,
                finished: c.finished,
                kept_name: c.kept_name,
            },
        }
    }

    pub fn resume(&self, ids: Vec<u64>) {
        self.inner.resume(&ids);
    }

    pub fn pause(&self, ids: Vec<u64>) {
        self.inner.pause(&ids);
    }

    /// Stop All: stops the queue and pauses every running download.
    pub fn pause_all(&self) {
        self.inner.pause_all();
    }

    /// Start Queue: starts waiting downloads, oldest first, while fewer than "Downloads at once" run.
    pub fn start_queue(&self) {
        self.inner.start_queue();
    }

    /// Stop Queue: starts no more waiting downloads; running ones carry on.
    pub fn stop_queue(&self) {
        self.inner.stop_queue();
    }

    pub fn queue_running(&self) -> bool {
        self.inner.queue_running()
    }

    /// Export Links (§5.8): these downloads (all with none), each name with its link and mirrors under it, as a tree.
    pub fn links_tree(&self, ids: Vec<u64>) -> String {
        self.inner.links_tree(&ids)
    }

    /// Once, when the running queue has finished everything: the scheduler's "When the queue is done" action.
    pub fn take_queue_done(&self) -> Option<WhenDone> {
        self.inner.take_queue_done().map(Into::into)
    }

    /// Registers `hdm` (at `hdm_path`) as the browser extension's native messaging host with the browsers found
    /// (§13). Returns the problems, if any.
    pub fn register_browser_host(&self, hdm_path: String) -> Vec<String> {
        hd_core::browser::register(std::path::Path::new(&hdm_path), self.inner.data_dir())
    }

    /// The browser extension, unpacked in the data folder, for Load Unpacked.
    pub fn extension_folder(&self) -> Result<String, CoreError> {
        hd_core::browser::extension_folder(self.inner.data_dir()).map(|p| p.display().to_string()).map_err(|e| CoreError::Io { text: e.to_string() })
    }

    /// The footer's words for the queue: "Queue running, 2 waiting, stops at 07:00, then sleeps".
    pub fn queue_text(&self) -> Option<String> {
        self.inner.queue_text()
    }

    /// Downloads at once (1–10).
    pub fn set_downloads_at_once(&self, n: u32) {
        self.inner.set_downloads_at_once(n);
    }

    /// Unpack (§20): unpacks these finished archives whatever S27 is, asking again for a password.
    pub fn unpack(&self, ids: Vec<u64>) {
        self.inner.unpack(&ids);
    }

    /// Whether a download's menu offers Unpack: a finished archive not unpacking now.
    pub fn can_unpack(&self, id: u64) -> bool {
        self.inner.can_unpack(id)
    }

    /// The share of an archive read while it unpacks, for its row's bar.
    pub fn unpack_percent(&self, id: u64) -> Option<u8> {
        self.inner.unpack_percent(id)
    }

    /// The archives waiting for a password, oldest first.
    pub fn password_asks(&self) -> Vec<PasswordAsk> {
        self.inner.password_asks().into_iter().map(|a| PasswordAsk { id: a.id, name: a.name, wrong: a.wrong, tries_left: a.tries_left }).collect()
    }

    /// The answer to a password ask: a password to try, or `None` (Skip, Cancel) to leave it packed.
    pub fn answer_password(&self, id: u64, password: Option<String>) {
        self.inner.answer_password(id, password);
    }

    /// The settings (§9) as saved in the data folder.
    pub fn settings(&self) -> Settings {
        self.inner.settings().into()
    }

    /// Saves and applies the settings; numbers out of range are brought into it.
    /// Settings this record doesn't carry (the retry rounds, Q5–Q7, the torrents and the desktop's own) keep their
    /// saved values.
    pub fn set_settings(&self, settings: Settings) {
        self.inner.set_settings(settings.over(self.inner.settings()));
    }

    /// The checksum to verify (§6), or `None` to clear it. Returns why a value is refused ("A SHA-256 value is 64
    /// hexadecimal digits"), or `None` when it was set.
    pub fn set_checksum(&self, id: u64, algorithm: Option<ChecksumAlgorithm>, value: String) -> Option<String> {
        match algorithm {
            None => {
                self.inner.set_checksum(id, None);
                None
            }
            Some(a) => match hd_core::checksum::Checksum::new(a.into(), &value) {
                Ok(c) => {
                    self.inner.set_checksum(id, Some(c));
                    None
                }
                Err(e) => Some(e),
            },
        }
    }

    /// One download's own speed limit in bytes per second (`None`: no limit). Applies at once.
    pub fn set_speed_limit(&self, id: u64, limit: Option<u64>) {
        self.inner.set_speed_limit(id, limit);
    }

    pub fn any_running(&self) -> bool {
        self.inner.any_running()
    }

    /// Quitting: pauses running downloads, marks them to start again at the next launch, and waits up to
    /// `seconds` for them to save. False if some were still running.
    /// Lets `hdm` (the command line and MCP server) control this list while the app runs (§12). `downloads` is the
    /// Downloads folder, used when Settings ▸ Save to is unset.
    pub fn start_control_server(&self, downloads: String) -> Result<(), CoreError> {
        hd_core::control::serve(&self.inner, downloads.into()).map_err(|e| CoreError::Io { text: e.to_string() })
    }

    pub fn quit(&self, seconds: f64) -> bool {
        self.inner.quit(std::time::Duration::from_secs_f64(seconds))
    }

    /// Waits up to `seconds` for every download to stop; false if some still run.
    pub fn wait_idle(&self, seconds: f64) -> bool {
        self.inner.wait_idle(std::time::Duration::from_secs_f64(seconds))
    }

    /// Asks the server for the link's name, size and resume support. Blocks: call it off the main thread.
    pub fn probe(&self, url: String) -> Result<LinkInfo, CoreError> {
        self.inner
            .probe(&url)
            .map(|p| LinkInfo { name: p.name, size: p.size, resumable: p.resumable, page: p.page })
            .map_err(|text| CoreError::Message { text })
    }

    /// Reads a web page and lists its files and media, each checked. Blocks: call it off the main thread.
    pub fn scan_page(&self, url: String) -> Result<PageScan, CoreError> {
        self.scan_page_played(url, Vec::new())
    }

    /// `scan_page` with what the app's hidden run of the page saw (`played_seen`, one line of the catch script each).
    pub fn scan_page_played(&self, url: String, played_seen: Vec<String>) -> Result<PageScan, CoreError> {
        let seen: Vec<_> = played_seen.iter().filter_map(|j| hd_core::media::played::parse(j)).collect();
        let given = hd_core::media::scan::Given { played: hd_core::media::played::picked(&seen), ..Default::default() };
        let scan = self.inner.scan_page_given(&url, given).map_err(|text| CoreError::Message { text })?;
        Ok(PageScan {
            title: scan.title,
            found: scan
                .found
                .into_iter()
                .map(|f| FoundLink {
                    stream: f.kind == hd_core::media::scan::Kind::Stream,
                    kind: hd_core::language::text(f.kind.key()),
                    url: f.url,
                    name: f.name,
                    size: f.size,
                })
                .collect(),
        })
    }

    /// What a YouTube page's bridge said about its video (`line`), as Add Links lists it: the video, downloaded at
    /// Settings' stream quality, or a live one's playlist. `None` when it can't be downloaded.
    pub fn youtube_found(&self, line: String) -> Option<FoundLink> {
        let f = hd_core::media::youtube::found(&line, self.inner.settings().stream_choice().quality)?;
        Some(FoundLink { stream: true, kind: if f.url.starts_with("hdm-feed:") { hd_core::language::text("media.youtubeVideo") } else { hd_core::language::text(f.kind.key()) }, url: f.url, name: f.name, size: f.size })
    }

    /// The Download window's view (§6), or nothing if the download was removed.
    pub fn detail(&self, id: u64) -> Option<DownloadDetail> {
        let d = self.inner.detail(id)?;
        let original = d.row.url.clone();
        Some(DownloadDetail {
            segments: d.segments.iter().map(|s| SegmentInfo { start: s.start, end: s.end, pos: s.pos, active: s.owner.is_some() }).collect(),
            connections: d
                .connections
                .into_iter()
                .map(|c| ConnectionRow {
                    id: c.id as u32,
                    host: reqwest_host(&c.source),
                    // An open-ended stream (one connection, no Range) has no end: it fetches the rest of the file.
                    range_text: match (c.start, c.end) {
                        (0, 0) if c.bytes > 0 || c.speed > 0 => hd_core::language::text("connection.wholeFile"),
                        (start, 0) if start > 0 => hd_core::language::text_with("connection.from", &[("start", &format::bytes(start))]),
                        (_, 0) => String::new(),
                        (0, end) => format!("0–{}", format::bytes(end)),
                        (start, end) => format!("{}–{}", format::bytes(start), format::bytes(end)),
                    },
                    downloaded_text: if c.bytes > 0 { format::bytes(c.bytes) } else { String::new() },
                    speed_text: format::speed_text(c.speed),
                    state: c.state,
                })
                .collect(),
            sources: d
                .sources
                .into_iter()
                .map(|s| SourceRow {
                    is_original: s.url == original,
                    status_text: s.status.text(),
                    failed: matches!(s.status, hd_core::transfer::SourceStatus::Failed(_) | hd_core::transfer::SourceStatus::DifferentFile | hd_core::transfer::SourceStatus::FileChanged),
                    url: s.url,
                    enabled: s.enabled,
                    active: s.active as u32,
                    speed_text: format::speed_text(s.speed),
                    bytes_text: if s.bytes > 0 { format::bytes(s.bytes) } else { String::new() },
                })
                .collect(),
            speed_limit: d.speed_limit,
            checksum_algorithm: d.checksum.as_ref().map(|c| c.algorithm.into()),
            checksum_value: d.checksum.as_ref().map(|c| c.value.clone()),
            verified: d.verified,
            proxy_fixed: d.row.status == manager::Status::Finished || self.inner.torrent(id).is_some() || hd_core::ftp::is_ftp(&d.row.url),
            proxy: match &d.proxy {
                hd_core::http::DownloadProxy::System => String::new(),
                hd_core::http::DownloadProxy::None => "none".to_string(),
                hd_core::http::DownloadProxy::Custom(address) => address.clone(),
            },
            speed_up: d.speed_up,
            row: d.row.into(),
        })
    }

    /// Add Mirror… (§7.1): used at once when running, saved for later otherwise. Returns how many were new.
    pub fn add_mirrors(&self, id: u64, urls: Vec<String>) -> u32 {
        self.inner.add_mirrors(id, &urls) as u32
    }

    /// Make Main Link: a mirror becomes the download's link, the old link a mirror; false if `url` isn't a mirror.
    pub fn make_main(&self, id: u64, url: String) -> bool {
        self.inner.make_main(id, &url)
    }

    /// Remove a mirror (the original link stays).
    pub fn remove_source(&self, id: u64, url: String) {
        self.inner.remove_source(id, &url);
    }

    /// A source's on/off checkbox; at least one stays on.
    pub fn set_source_enabled(&self, id: u64, url: String, enabled: bool) {
        self.inner.set_source_enabled(id, &url, enabled);
    }

    /// Discards the downloaded data and starts again (§10).
    pub fn restart(&self, ids: Vec<u64>) {
        self.inner.restart(&ids);
    }

    /// How many connections a download may use (1–32), applied at once when running.
    pub fn set_connections(&self, id: u64, connections: u32) {
        self.inner.set_connections(id, connections);
    }

    /// Delete: with `delete_files`, the files go to the Trash. Returns the paths that couldn't (left in place).
    pub fn remove(&self, ids: Vec<u64>, delete_files: bool) -> Vec<String> {
        self.inner.remove(&ids, delete_files).into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
    }

    /// Tests and test copies: Delete moves files into this folder instead of the system's Trash.
    pub fn use_trash_folder(&self, dir: String) {
        self.inner.use_trash_folder(std::path::Path::new(&dir));
    }

    /// The whole list, newest first.
    pub fn rows(&self) -> Vec<DownloadRow> {
        self.inner.rows().into_iter().map(Into::into).collect()
    }
}

/// Whether a row shows under a sidebar filter.
/// The search (T10): whether the row's name, link or note contains `text`, ignoring case.
#[uniffi::export]
pub fn search_matches(row: &DownloadRow, text: String) -> bool {
    manager::search_matches(&text, &[&row.name, &row.url, &row.note])
}

#[uniffi::export]
pub fn filter_matches(filter: Filter, status: DownloadStatus) -> bool {
    let s = match status {
        DownloadStatus::Waiting => manager::Status::Waiting,
        DownloadStatus::Connecting => manager::Status::Connecting,
        DownloadStatus::Downloading => manager::Status::Downloading,
        DownloadStatus::Finishing => manager::Status::Finishing,
        DownloadStatus::Paused => manager::Status::Paused,
        DownloadStatus::Finished => manager::Status::Finished,
        DownloadStatus::Failed { reason } => manager::Status::Failed(reason),
    };
    CoreFilter::from(filter).matches(&s)
}

#[uniffi::export]
pub fn filter_title(filter: Filter) -> String {
    hd_core::language::text(CoreFilter::from(filter).key())
}

#[uniffi::export]
pub fn file_kind_title(kind: FileKind) -> String {
    hd_core::language::text(CoreKind::from(kind).key())
}

/// "2.4 MB/s" for the footer's total speed.
#[uniffi::export]
pub fn speed_text(bytes_per_second: u64) -> String {
    format::speed_text(bytes_per_second)
}

/// Every link in pasted or dropped text or HTML (§5.2–§5.4).
#[uniffi::export]
pub fn find_links(text: String) -> Vec<String> {
    hd_core::links::find(&text)
}

/// The script the hidden run of a page puts into every frame (§15).
#[uniffi::export]
pub fn played_catch_script() -> String {
    hd_core::media::played::CATCH_SCRIPT.to_string()
}

/// How long the hidden run of a page waits, in seconds, and how much longer once a playlist turned up, in
/// milliseconds.
#[uniffi::export]
pub fn played_wait() -> Vec<u64> {
    vec![hd_core::media::played::WAIT_SECS, hd_core::media::played::AFTER_PLAYLIST_MS]
}

/// Whether a line from the catch script names a playlist (the run can end soon after).
#[uniffi::export]
pub fn played_is_playlist(seen: String) -> bool {
    hd_core::media::played::parse(&seen).is_some_and(|s| hd_core::media::played::is_playlist(&s.url, &s.mime))
}

/// Whether a page scan found no video, sound or stream, so the page's player is worth a hidden run (§15): a page's
/// pictures (a video site's thumbnails) don't stand for its video.
#[uniffi::export]
pub fn scan_needs_player(scan: PageScan) -> bool {
    // The words are the ones `scan_page` made, in the language in use then (or English).
    let (video, sound) = (hd_core::language::text("media.kind.video"), hd_core::language::text("media.kind.audio"));
    !scan.found.iter().any(|f| f.stream || f.kind == "Video" || f.kind == "Audio" || f.kind == video || f.kind == sound)
}

/// The video a YouTube link names, when it names one (§15): the app opens it out of sight with `youtube_script` and
/// `youtube_bridge` in the page instead of reading the page.
#[uniffi::export]
pub fn youtube_video_id(url: String) -> Option<String> {
    hd_core::media::youtube::video_id(&url)
}

/// The page the app opens for a YouTube video.
#[uniffi::export]
pub fn youtube_watch_url(id: String) -> String {
    hd_core::media::youtube::watch_url(&id)
}

/// The browser extension's YouTube script and the app's bridge to it, both run in the page's own world, in its main
/// frame, at its start.
#[uniffi::export]
pub fn youtube_scripts() -> Vec<String> {
    vec![hd_core::media::youtube::SCRIPT.to_string(), hd_core::media::youtube::BRIDGE.to_string()]
}

/// What Add Links says when a YouTube link gave nothing to list (`line`: the bridge's line about the video, if any).
#[uniffi::export]
pub fn youtube_not_found(line: Option<String>) -> String {
    hd_core::media::youtube::why_not(line.as_deref())
}

/// How long a YouTube page is given to start streaming its video, in seconds.
#[uniffi::export]
pub fn youtube_wait() -> u64 {
    hd_core::media::youtube::WAIT_SECS
}

/// What a download of the bridge's video (`line`) comes to, for its progress.
#[uniffi::export]
pub fn youtube_size(line: String, sound_only: bool, lines: u32) -> Option<u64> {
    hd_core::media::youtube::size(&line, sound_only, lines)
}

/// A download the app feeds itself from a page it opens out of sight (a YouTube video).
#[derive(uniffi::Record)]
pub struct WantedFeed {
    pub feed: String,
    pub page: String,
    pub sound_only: bool,
    /// The picture's most lines; 0 for the best.
    pub lines: u32,
}

/// The app's own fed downloads that have just started and need their page opened (each handed out once per start).
#[uniffi::export]
pub fn feeds_wanted() -> Vec<WantedFeed> {
    hd_core::media::feed::wanted().into_iter().map(|w| WantedFeed { feed: w.feed, page: w.page, sound_only: w.sound_only, lines: w.lines }).collect()
}

/// One piece of a fed download (`data` in base64, as the page sends it): `None` when kept, else why not ("stopped":
/// paused, cancelled or gone, so the page stops).
#[uniffi::export]
pub fn feed_put(feed: String, track: u32, init: bool, data: String) -> Option<String> {
    hd_core::media::feed::put_base64(&feed, track as usize, init, &data).err()
}

/// The size a fed download comes to, once its page says.
#[uniffi::export]
pub fn feed_expect(feed: String, size: u64) {
    hd_core::media::feed::expect(&feed, size)
}

/// A fed download's page has sent everything (`failed`: it couldn't, and why).
#[uniffi::export]
pub fn feed_end(feed: String, failed: Option<String>) {
    let _ = hd_core::media::feed::end(&feed, failed);
}

/// Copied HTML with its relative links made whole against the page it was copied from (`base`, §5.2).
#[uniffi::export]
pub fn absolute_html(html: String, base: String) -> String {
    hd_core::links::absolute_html(&html, &base)
}

/// The links a batch pattern like `https://e.com/img^(###1-100).jpg` makes (§5.5).
#[uniffi::export]
pub fn expand_batch(pattern: String) -> Result<Vec<String>, CoreError> {
    hd_core::links::expand_batch(&pattern).map_err(|text| CoreError::Message { text })
}

/// The name a new file gets in a folder: the name itself, or "name (2).ext"… when taken.
#[uniffi::export]
pub fn free_name(folder: String, name: String) -> String {
    manager::free_name(std::path::Path::new(&folder), &name)
}

/// A column of Add Links' list that its rows can be sorted by.
#[derive(uniffi::Enum, Clone, Copy)]
pub enum LinkColumn {
    Name,
    Size,
    Folder,
    Link,
}

/// What Add Links sorts one row by.
#[derive(uniffi::Record)]
pub struct LinkSortRow {
    pub name: String,
    pub size: Option<u64>,
    pub folder: String,
    pub url: String,
}

/// Add Links' rows sorted by a column, as indexes into `rows` (`hd_core::links::sort_order`).
#[uniffi::export]
pub fn link_sort_order(rows: Vec<LinkSortRow>, column: LinkColumn, ascending: bool) -> Vec<u32> {
    use hd_core::links::{LinkColumn as C, LinkRow};
    let rows: Vec<LinkRow> =
        rows.iter().map(|r| LinkRow { name: &r.name, size: r.size, folder: &r.folder, url: &r.url }).collect();
    let column = match column {
        LinkColumn::Name => C::Name,
        LinkColumn::Size => C::Size,
        LinkColumn::Folder => C::Folder,
        LinkColumn::Link => C::Link,
    };
    hd_core::links::sort_order(&rows, column, ascending).into_iter().map(|i| i as u32).collect()
}

/// "4.0 GB".
#[uniffi::export]
pub fn bytes_text(bytes: u64) -> String {
    format::bytes(bytes)
}

fn reqwest_host(url: &str) -> String {
    url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(url).to_string()
}

/// One range of the file for the segments bar: `start..end`, bytes up to `pos` in; `active` while a connection
/// works on it.
#[derive(uniffi::Record)]
pub struct SegmentInfo {
    pub start: u64,
    pub end: u64,
    pub pos: u64,
    pub active: bool,
}

/// One line of the Connections tab.
#[derive(uniffi::Record)]
pub struct ConnectionRow {
    pub id: u32,
    pub host: String,
    pub range_text: String,
    pub downloaded_text: String,
    pub speed_text: String,
    pub state: String,
}

/// One line of the Mirrors tab (§7.3).
#[derive(uniffi::Record)]
pub struct SourceRow {
    pub url: String,
    pub is_original: bool,
    pub enabled: bool,
    pub status_text: String,
    /// It failed or turned out not to be the same file (shown in red).
    pub failed: bool,
    pub active: u32,
    pub speed_text: String,
    pub bytes_text: String,
}

/// What the Download window shows.
#[derive(uniffi::Record)]
pub struct DownloadDetail {
    pub row: DownloadRow,
    pub segments: Vec<SegmentInfo>,
    pub connections: Vec<ConnectionRow>,
    pub sources: Vec<SourceRow>,
    /// The download's own speed limit, bytes per second.
    pub speed_limit: Option<u64>,
    pub checksum_algorithm: Option<ChecksumAlgorithm>,
    pub checksum_value: Option<String>,
    /// "SHA-256 matches (f.bin.sha256)", or a mismatch found on a finished file.
    pub verified: Option<String>,
    /// Its own proxy (Part III §9.2): "" for the phone's, "none", or the address ("socks5h://host:1080").
    #[uniffi(default = "")]
    pub proxy: String,
    /// The proxy can't be changed: it finished, or it's a torrent or an FTP download (their engines have their own).
    #[uniffi(default = false)]
    pub proxy_fixed: bool,
    /// Auto speed-up's line while it decides the number (§8): "6 of 32 connections in use: a 7th made it no faster".
    #[uniffi(default = None)]
    pub speed_up: Option<String>,
}

#[derive(uniffi::Enum, Clone, Copy, PartialEq, Eq)]
pub enum ChecksumAlgorithm {
    Md5,
    Sha1,
    Sha256,
    Sha512,
}

impl From<ChecksumAlgorithm> for hd_core::checksum::Algorithm {
    fn from(a: ChecksumAlgorithm) -> Self {
        match a {
            ChecksumAlgorithm::Md5 => Self::Md5,
            ChecksumAlgorithm::Sha1 => Self::Sha1,
            ChecksumAlgorithm::Sha256 => Self::Sha256,
            ChecksumAlgorithm::Sha512 => Self::Sha512,
        }
    }
}

impl From<hd_core::checksum::Algorithm> for ChecksumAlgorithm {
    fn from(a: hd_core::checksum::Algorithm) -> Self {
        match a {
            hd_core::checksum::Algorithm::Md5 => Self::Md5,
            hd_core::checksum::Algorithm::Sha1 => Self::Sha1,
            hd_core::checksum::Algorithm::Sha256 => Self::Sha256,
            hd_core::checksum::Algorithm::Sha512 => Self::Sha512,
        }
    }
}

/// The algorithm a pasted checksum's length implies (32 hex digits: MD5, 40: SHA-1, 64: SHA-256, 128: SHA-512).
#[uniffi::export]
pub fn checksum_algorithm_of(value: String) -> Option<ChecksumAlgorithm> {
    hd_core::checksum::Algorithm::of_value(&value).map(Into::into)
}

// --- The system's proxy (§9.2) ----------------------------------------------------------------------------------

/// The app's way to find the system's proxy for an address (the Mac asks CFNetwork, which runs automatic setup
/// scripts): its URL ("http://proxy:8080", "socks5://…"), or `None` / "direct://" to connect directly.
#[uniffi::export(with_foreign)]
pub trait ProxyFinder: Send + Sync {
    fn proxy_for(&self, url: String) -> Option<String>;
}

/// Sets how each address's proxy is found. Call before `DownloadManager.open`, whose client is made once.
#[uniffi::export]
pub fn set_proxy_finder(finder: std::sync::Arc<dyn ProxyFinder>) {
    hd_core::http::set_proxy_resolver(std::sync::Arc::new(move |url| finder.proxy_for(url.to_string())));
}

// --- Feature tests -----------------------------------------------------------------------------------------------

/// The app side of a feature test (core/src/scenario.rs): runs a command through the app's own code on its main thread,
/// with these downloads selected. Returns why it couldn't, or `None`.
#[uniffi::export(with_foreign)]
pub trait ScenarioHost: Send + Sync {
    fn command(&self, name: String, ids: Vec<u64>, args: Vec<String>) -> Option<String>;
}

struct HostAdapter(std::sync::Arc<dyn ScenarioHost>);

impl hd_core::scenario::Host for HostAdapter {
    fn command(&self, name: &str, ids: &[u64], args: &[String]) -> Result<(), String> {
        match self.0.command(name.to_string(), ids.to_vec(), args.to_vec()) {
            None => Ok(()),
            Some(e) => Err(e),
        }
    }
}

#[derive(uniffi::Record)]
pub struct ScenarioVar {
    pub name: String,
    pub value: String,
}

#[uniffi::export]
impl DownloadManager {
    /// Runs a feature-test scenario and returns its report ("PASS  Download a file (0.1 s)" lines and a summary).
    /// Blocks: call it off the main thread, which the host's commands need.
    pub fn run_scenario(&self, host: std::sync::Arc<dyn ScenarioHost>, script: String, vars: Vec<ScenarioVar>) -> String {
        let vars: Vec<(String, String)> = vars.into_iter().map(|v| (v.name, v.value)).collect();
        let results = hd_core::scenario::run(&self.inner, &HostAdapter(host), &script, &vars);
        hd_core::scenario::report(&results)
    }
}

/// Why a file of `size` bytes won't fit in `folder` (not enough space, or a FAT32 drive and 4 GB or more), or `None`.
#[uniffi::export]
pub fn space_problem(folder: String, size: u64) -> Option<String> {
    hd_core::disk::space_problem(std::path::Path::new(&folder), size)
}

#[derive(uniffi::Record)]
pub struct HostLimitRow {
    pub host: String,
    pub connections: u32,
}

#[uniffi::export]
impl DownloadManager {
    /// Servers' remembered connection limits (Settings).
    pub fn host_limits(&self) -> Vec<HostLimitRow> {
        self.inner.host_limits().into_iter().map(|(host, connections)| HostLimitRow { host, connections }).collect()
    }

    /// Settings ▸ Forget.
    pub fn forget_host_limits(&self) {
        self.inner.forget_host_limits();
    }
}

#[derive(uniffi::Record)]
pub struct HostLimitsText {
    pub summary: String,
    pub detail: String,
}

/// Settings' line for the remembered limits and its hover text.
#[uniffi::export]
pub fn host_limits_text(limits: Vec<HostLimitRow>) -> HostLimitsText {
    let pairs: Vec<(String, u32)> = limits.into_iter().map(|r| (r.host, r.connections)).collect();
    let (summary, detail) = hd_core::hosts::describe(&pairs);
    HostLimitsText { summary, detail }
}

// --- Sign-ins (links that need a login) ------------------------------------------------------------------------------

/// A site's sign-in for this session (SPECIFICATION.md §9.1): a server's login typed in its box, or a page's cookies.
#[derive(uniffi::Record)]
pub struct NewSignIn {
    pub site: String,
    pub user: String,
    pub password: String,
    pub cookies: String,
    pub referer: String,
}

impl From<NewSignIn> for hd_core::vault::SignIn {
    fn from(s: NewSignIn) -> Self {
        hd_core::vault::SignIn { site: s.site, user: s.user, password: s.password, cookies: s.cookies, referer: s.referer }
    }
}

fn message(r: Result<(), String>) -> Result<(), CoreError> {
    r.map_err(|text| CoreError::Message { text })
}

/// A site's cookies and referer, as Android keeps them between sessions.
#[derive(uniffi::Record)]
pub struct SiteCookies {
    pub site: String,
    pub cookies: String,
    pub referer: String,
}

#[uniffi::export]
impl DownloadManager {
    /// Uses a sign-in until the app quits, without saving it.
    pub fn use_sign_in_for_session(&self, sign_in: NewSignIn) {
        self.inner.vault().remember_for_session(sign_in.into());
    }

    /// The user name given this session for a host, when its server refused it (its box asks again with it filled).
    pub fn signed_in_user(&self, host: String) -> Option<String> {
        match self.inner.vault().for_host(&host) {
            hd_core::vault::Lookup::Found(s) if !s.user.is_empty() => Some(s.user),
            _ => None,
        }
    }

    /// Signs in to a server that asked for a login, for this session, and starts the downloads waiting for its site.
    pub fn sign_in(&self, host: String, user: String, password: String) {
        let site = hd_core::vault::site_of(&host);
        // A page's cookies for the site stay with the login.
        let (cookies, referer) = match self.inner.vault().for_host(&host) {
            hd_core::vault::Lookup::Found(s) => (s.cookies, s.referer),
            hd_core::vault::Lookup::None => (String::new(), String::new()),
        };
        self.inner.vault().remember_for_session(hd_core::vault::SignIn { site: site.clone(), user, password, cookies, referer });
        let ids = self.inner.waiting_for_login(&site);
        self.inner.resume(&ids);
    }

    /// Every site's cookies this session, without user names or passwords.
    pub fn site_cookies(&self) -> Vec<SiteCookies> {
        self.inner.vault().cookies().into_iter().map(|s| SiteCookies { site: s.site, cookies: s.cookies, referer: s.referer }).collect()
    }
}

/// The site a link or typed text belongs to ("https://www.example.com/a" → "example.com").
#[uniffi::export]
pub fn site_of(text: String) -> String {
    hd_core::vault::site_of(&text)
}

// --- Finished downloads ---------------------------------------------------------------------------------------------

#[uniffi::export]
impl DownloadManager {
    /// Rename…: a finished download's file gets a new name in its folder; returns the new path.
    pub fn rename_file(&self, id: u64, name: String) -> Result<String, CoreError> {
        self.inner.rename_file(id, &name).map(|p| p.display().to_string()).map_err(|text| CoreError::Message { text })
    }

    /// Note…: the download's own note; blank removes it.
    pub fn set_note(&self, id: u64, note: String) {
        self.inner.set_note(id, &note);
    }

    /// Move To…: a finished download's file goes to `target` (a full path); returns it.
    pub fn move_file(&self, id: u64, target: String) -> Result<String, CoreError> {
        self.inner
            .move_file(id, std::path::Path::new(&target))
            .map(|p| p.display().to_string())
            .map_err(|text| CoreError::Message { text })
    }
}

// --- Starting while New Download is open ------------------------------------------------------------------------------

#[derive(uniffi::Record)]
pub struct EarlyProgress {
    pub downloaded: u64,
    pub size: Option<u64>,
}

#[uniffi::export]
impl DownloadManager {
    /// Starts fetching the link while New Download is open, into `folder`; returns a token for `add` or `cancel_early`.
    pub fn start_early(&self, url: String, mirrors: Vec<String>, folder: String, name: Option<String>) -> u64 {
        self.inner.start_early(&url, &mirrors, std::path::Path::new(&folder), name.as_deref())
    }

    pub fn early_progress(&self, token: u64) -> Option<EarlyProgress> {
        self.inner.early_progress(token).map(|(downloaded, size)| EarlyProgress { downloaded, size })
    }

    /// Cancel in New Download: what was fetched is discarded.
    pub fn cancel_early(&self, token: u64) {
        self.inner.cancel_early(token);
    }
}

// --- The app's own Trash (Android) and Undo after Delete ------------------------------------------------------------

/// One deleted download in the app's own Trash.
#[derive(uniffi::Record)]
pub struct TrashItem {
    pub id: u64,
    pub name: String,
    /// Bytes its files take.
    pub size: u64,
    /// The folder its files came from.
    pub folder: String,
    /// Seconds since 1970.
    pub deleted: u64,
}

#[uniffi::export]
impl DownloadManager {
    /// Deleted files go to the app's own Trash in this folder, with their downloads, instead of the system's.
    pub fn use_app_trash(&self, dir: String) {
        self.inner.use_app_trash(std::path::Path::new(&dir));
    }

    /// The Trash's items, most recently deleted first.
    pub fn trash_items(&self) -> Vec<TrashItem> {
        self.inner
            .trash_items()
            .into_iter()
            .map(|i| TrashItem { id: i.id, name: i.name, size: i.size, folder: i.folder.to_string_lossy().into_owned(), deleted: i.deleted })
            .collect()
    }

    /// Puts these items' files back in their folders and their downloads back in the list; returns what couldn't be.
    pub fn restore_from_trash(&self, ids: Vec<u64>) -> Vec<String> {
        self.inner.restore_from_trash(&ids)
    }

    /// Erases these items' files for good.
    pub fn delete_forever(&self, ids: Vec<u64>) {
        self.inner.delete_forever(&ids);
    }

    /// Erases every item's files for good.
    pub fn empty_trash(&self) {
        self.inner.empty_trash();
    }

    /// Undo after Delete: the last Delete's downloads back in the list, with their files; returns how many.
    pub fn undo_remove(&self) -> u32 {
        self.inner.undo_remove() as u32
    }
}

#[uniffi::export]
impl DownloadManager {
    /// Replace in New Download, for a file that isn't in the list: it goes to the app's own Trash.
    pub fn trash_file(&self, path: String) -> Result<(), CoreError> {
        self.inner.trash_file(std::path::Path::new(&path)).map_err(|e| CoreError::Io { text: e.to_string() })
    }
}

/// A link's file name before the server answers (Add Links' rows): the last path part, decoded, without the query.
#[uniffi::export]
pub fn link_name(url: String) -> String {
    hd_core::manager::name_from_url(&url)
}

// --- Languages (the language file) -----------------------------------------------------------------------------------

/// A language to pick in Settings ▸ Language.
#[derive(uniffi::Record)]
pub struct LanguageInfo {
    pub code: String,
    pub name: String,
    /// Imported by the user (it can be removed); else built in.
    pub imported: bool,
    pub translated: u32,
    pub total: u32,
}

/// What an import did: the language's code and the message to show.
#[derive(uniffi::Record)]
pub struct LanguageImport {
    pub code: String,
    pub message: String,
}

/// The languages to pick from: the built-in ones, then the imported ones in the data folder's `languages/`.
#[uniffi::export]
pub fn language_list(data_dir: String) -> Vec<LanguageInfo> {
    hd_core::language::list(std::path::Path::new(&data_dir))
        .into_iter()
        .map(|l| LanguageInfo { code: l.code, name: l.name, imported: l.imported, translated: l.translated, total: l.total })
        .collect()
}

/// The language to use: `picked` (None follows the system) if the app has it, else the first of the system's
/// languages it has, else English.
#[uniffi::export]
pub fn language_choose(data_dir: String, picked: Option<String>, system: Vec<String>) -> String {
    hd_core::language::choose(std::path::Path::new(&data_dir), picked.as_deref(), &system)
}

/// Makes `code` the language every text answers in.
#[uniffi::export]
pub fn language_set(data_dir: String, code: String) {
    hd_core::language::set(std::path::Path::new(&data_dir), &code)
}

/// Every key and its text in the language in use (English where it has none).
#[uniffi::export]
pub fn language_table() -> std::collections::HashMap<String, String> {
    hd_core::language::table().into_iter().collect()
}

/// The English language file, complete for this version, to export.
#[uniffi::export]
pub fn english_language_file() -> String {
    hd_core::language::ENGLISH_FILE.to_string()
}

/// Checks a language file's text and keeps it in the data folder.
#[uniffi::export]
pub fn language_import(data_dir: String, json: String) -> Result<LanguageImport, CoreError> {
    let report = hd_core::language::import(std::path::Path::new(&data_dir), &json).map_err(|text| CoreError::Message { text })?;
    Ok(LanguageImport { message: hd_core::language::import_message(&report), code: report.code })
}

/// Takes an imported language away (a built-in one with its code comes back).
#[uniffi::export]
pub fn language_remove(data_dir: String, code: String) -> Result<(), CoreError> {
    message(hd_core::language::remove(std::path::Path::new(&data_dir), &code))
}

// --- Torrents (Part I §19) ----------------------------------------------------------------------------------------

/// One file of a torrent: its index, its path in the torrent ("Sub/b.bin"), size, bytes it has, and whether it's
/// downloaded.
#[derive(uniffi::Record)]
pub struct TorrentFileInfo {
    pub index: u32,
    pub path: String,
    pub size: u64,
    pub have: u64,
    pub chosen: bool,
}

/// A torrent's details before it's added (New Download for a torrent).
#[derive(uniffi::Record)]
pub struct TorrentDetailsInfo {
    pub name: String,
    pub hash: String,
    pub size: u64,
    pub pieces: u32,
    pub piece_size: u32,
    pub trackers: Vec<String>,
    pub files: Vec<TorrentFileInfo>,
}

/// One peer of a torrent, with its speeds in bytes per second.
#[derive(uniffi::Record)]
pub struct TorrentPeer {
    pub address: String,
    pub client: Option<String>,
    pub down: u64,
    pub up: u64,
}

/// A torrent in the list, as its window shows it.
#[derive(uniffi::Record)]
pub struct TorrentInfo {
    pub hash: String,
    pub files: Vec<TorrentFileInfo>,
    pub pieces_have: u32,
    pub pieces: u32,
    /// Which parts of the torrent it has, in order, for the screen's bar (`hd_core::torrent::piece_map`); empty when
    /// librqbit can't tell.
    pub piece_map: Vec<bool>,
    pub uploaded: u64,
    pub ratio: f64,
    /// "↓ 2.1 MB/s · ↑ 180 KB/s · 14 peers (3 sending)", empty while it isn't running or sharing.
    pub line: String,
    pub peers: Vec<TorrentPeer>,
    pub trackers: Vec<String>,
    pub sharing: bool,
}

#[uniffi::export]
impl DownloadManager {
    /// A torrent's name, files and size from a magnet link or a `.torrent` link or file (a magnet link waits for a
    /// peer, up to a minute): call it off the main thread.
    pub fn torrent_details(&self, link: String) -> Result<TorrentDetailsInfo, CoreError> {
        let d = self.inner.torrent_details(&link).map_err(|text| CoreError::Message { text })?;
        Ok(TorrentDetailsInfo {
            name: d.name.clone(),
            hash: d.hash.clone(),
            size: d.size(),
            pieces: d.pieces,
            piece_size: d.piece_size,
            trackers: d.trackers.clone(),
            files: d
                .files
                .iter()
                .map(|f| TorrentFileInfo { index: f.index as u32, path: f.path.join("/"), size: f.size, have: 0, chosen: true })
                .collect(),
        })
    }

    /// Adds the torrent `torrent_details` read, with the files `chosen` (none: all), into `folder`; `existing` when
    /// its files are already there and are its own. Returns its id.
    pub fn add_torrent(&self, hash: String, folder: String, chosen: Option<Vec<u32>>, start: bool, existing: bool) -> Result<u64, CoreError> {
        let details = self.inner.torrent_details_read(&hash).ok_or_else(|| CoreError::Message { text: hd_core::language::text("torrent.noDetails") })?;
        Ok(self.inner.add_torrent(hd_core::manager::NewTorrent {
            details,
            folder: folder.into(),
            chosen: chosen.map(|c| c.into_iter().map(|i| i as usize).collect()),
            start,
            existing,
        }))
    }

    /// Which files a torrent downloads, also while it runs; a finished one given more downloads them.
    pub fn choose_torrent_files(&self, id: u64, chosen: Vec<u32>) -> Result<(), CoreError> {
        let chosen: Vec<usize> = chosen.into_iter().map(|i| i as usize).collect();
        self.inner.choose_torrent_files(id, &chosen).map_err(|text| CoreError::Message { text })
    }

    /// Stops sharing a finished torrent.
    pub fn stop_sharing(&self, id: u64) {
        self.inner.stop_sharing(id);
    }

    /// A torrent as its window shows it; none for other downloads, or before its details are known.
    pub fn torrent(&self, id: u64) -> Option<TorrentInfo> {
        let t = self.inner.torrent(id)?;
        Some(TorrentInfo {
            hash: t.hash,
            files: t
                .files
                .into_iter()
                .map(|f| TorrentFileInfo { index: f.index as u32, path: f.path, size: f.size, have: f.have, chosen: f.chosen })
                .collect(),
            pieces_have: t.pieces_have,
            pieces: t.pieces,
            piece_map: t.piece_map,
            uploaded: t.uploaded,
            ratio: t.ratio,
            line: t.line,
            peers: t.peers.into_iter().map(|p| TorrentPeer { address: p.address, client: p.client, down: p.down, up: p.up }).collect(),
            trackers: t.trackers,
            sharing: t.sharing,
        })
    }
}

// --- Categories (Part I §21, Part III §9) --------------------------------------------------------------------------

/// One category as Settings ▸ Categories shows it.
#[derive(uniffi::Record, Clone)]
pub struct CategoryInfo {
    /// "music", "own:Lectures": what a row's `category` names.
    pub key: String,
    /// One of the six every list starts with: it can be changed, not deleted, and its name follows the language.
    pub builtin: bool,
    pub name: String,
    /// The folder chosen for it, or `None` for one named after it in Save to's folder.
    pub folder: Option<String>,
    /// Where its finished files go.
    pub folder_shown: String,
    pub types: Vec<String>,
    pub sites: Vec<String>,
}

/// S31 and S32.
#[derive(uniffi::Record)]
pub struct CategoriesInfo {
    /// S31 (Android: Auto-categorize downloads): a finished file moves into its category's folder.
    pub move_finished: bool,
    /// In the list's order: the six, then one's own A to Z (Other, last, isn't one of them).
    pub list: Vec<CategoryInfo>,
}

/// A file type a category was given that another one has: it stays there.
#[derive(uniffi::Record)]
pub struct TypeTaken {
    pub file_type: String,
    pub category: String,
}

/// What saving a category did: its key (a renamed one's new key), the types left where they were, and whether its
/// new name was another category's (then it kept its old one).
#[derive(uniffi::Record)]
pub struct CategorySaved {
    pub key: String,
    pub taken: Vec<TypeTaken>,
    pub name_taken: bool,
}

/// A category's name: "Music", "Lectures", "Other".
#[uniffi::export]
pub fn category_name(key: String) -> String {
    hd_core::categories::Id::from_key(&key).unwrap_or(hd_core::categories::Id::Other).name()
}

impl DownloadManager {
    fn change_categories(&self, change: impl FnOnce(&mut hd_core::categories::Categories)) {
        let mut s = self.inner.settings();
        change(&mut s.categories);
        s.categories = s.categories.tidied();
        self.inner.set_settings(s);
    }
}

#[uniffi::export]
impl DownloadManager {
    /// Settings ▸ Categories; `save_to` is the folder downloads are saved in, where a category's own folder is.
    pub fn categories(&self, save_to: String) -> CategoriesInfo {
        let c = self.inner.settings().categories;
        let save_to = std::path::PathBuf::from(save_to);
        CategoriesInfo {
            move_finished: c.move_finished,
            list: c
                .list
                .iter()
                .map(|c| CategoryInfo {
                    key: c.id().key(),
                    builtin: c.builtin.is_some(),
                    name: c.name(),
                    folder: c.folder.clone(),
                    folder_shown: c.folder(&save_to).to_string_lossy().into_owned(),
                    types: c.types.clone(),
                    sites: c.sites.clone(),
                })
                .collect(),
        }
    }

    /// Auto-categorize downloads (S31).
    pub fn set_auto_categorize(&self, on: bool) {
        self.change_categories(|c| c.move_finished = on);
    }

    /// Whether another category has this name already (`key` None: a new one), as Name says in red while it's typed.
    /// A built-in one's name isn't changed, so it's never taken.
    pub fn category_name_taken(&self, key: Option<String>, name: String) -> bool {
        use hd_core::categories::Id;
        let now = self.inner.settings().categories;
        let index = key.as_deref().and_then(Id::from_key).and_then(|id| now.list.iter().position(|c| c.id() == id));
        index.is_none_or(|i| now.list[i].builtin.is_none()) && name_in_use(&now.list, index, &name)
    }

    /// Saves a category (`key` None: a new one of one's own). `types` and `sites` as typed, with spaces between; a
    /// built-in one's name isn't changed. A type another category has stays there and is returned; an empty name
    /// or another category's keeps the name it had (a new one isn't made).
    /// A key no longer there (deleted meanwhile) saves nothing.
    pub fn save_category(&self, key: Option<String>, name: String, folder: Option<String>, types: String, sites: String) -> CategorySaved {
        use hd_core::categories::{Category, Id};
        let now = self.inner.settings().categories;
        let index = key.as_deref().and_then(Id::from_key).and_then(|id| now.list.iter().position(|c| c.id() == id));
        // A key no longer in the list was deleted: nothing is saved, so a late save can't bring it back.
        if key.is_some() && index.is_none() {
            return CategorySaved { key: String::new(), taken: Vec::new(), name_taken: false };
        }
        let mut category = index.map(|i| now.list[i].clone()).unwrap_or_else(|| Category::own(&name));
        let name = name.trim().to_string();
        let mut name_taken = false;
        if category.builtin.is_none() {
            let other = name_in_use(&now.list, index, &name);
            if name.is_empty() || other {
                name_taken = other;
                if index.is_none() {
                    return CategorySaved { key: String::new(), taken: Vec::new(), name_taken };
                }
            } else {
                category.name = name;
            }
        }
        category.folder = folder.filter(|f| !f.trim().is_empty());
        let wanted: Vec<String> = settings::file_types(&types).into_iter().filter(|t| settings::is_file_type(t)).collect();
        let taken: Vec<(String, String)> = now.taken(index.unwrap_or(usize::MAX), &wanted);
        category.types = wanted.into_iter().filter(|t| !taken.iter().any(|(k, _)| k == t)).collect();
        category.sites = sites.split([' ', ',', ';', '\t', '\n']).map(hd_core::categories::site).filter(|s| !s.is_empty()).collect();
        let key = category.id().key();
        self.change_categories(|c| match index {
            Some(i) => c.list[i] = category,
            None => c.list.push(category),
        });
        CategorySaved { key, taken: taken.into_iter().map(|(file_type, category)| TypeTaken { file_type, category }).collect(), name_taken }
    }

    /// Delete category: one of one's own (a built-in one stays). Its files stay where they are.
    pub fn delete_category(&self, key: String) {
        let Some(id @ hd_core::categories::Id::Own(_)) = hd_core::categories::Id::from_key(&key) else { return };
        self.change_categories(|c| c.list.retain(|c| c.id() != id));
    }
}

// --- Files from inside a zip online (Part I §22) ------------------------------------------------------------------

/// A file inside the zip: its path in it ("Sub/b.jpg"), its size unpacked, and its record (`start..end`), what is
/// downloaded for it.
#[derive(uniffi::Record, Clone)]
pub struct ZipEntry {
    pub index: u32,
    pub path: String,
    pub size: u64,
    pub start: u64,
    pub end: u64,
}

/// A zip's files, read from its end.
#[derive(uniffi::Record, Clone)]
pub struct ZipListing {
    pub size: u64,
    pub validator: Option<String>,
    pub directory_start: u64,
    pub directory_end: u64,
    pub files: Vec<ZipEntry>,
}

/// What reading a zip's list found: its files, or that the server sends it only whole (`whole_only`), or neither
/// (not a zip this can read from its end: New download as for any file).
#[derive(uniffi::Record)]
pub struct ZipList {
    pub listing: Option<ZipListing>,
    pub whole_only: bool,
}

fn listing_of(l: &ZipListing) -> hd_core::unpack::remote::Listing {
    hd_core::unpack::remote::Listing {
        size: l.size,
        validator: l.validator.clone(),
        directory: (l.directory_start, l.directory_end),
        files: l
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| hd_core::unpack::remote::ZipFile { index: i, path: f.path.split('/').map(str::to_string).collect(), size: f.size, start: f.start, end: f.end })
            .collect(),
    }
}

#[uniffi::export]
impl DownloadManager {
    /// Reads the list of files of the zip at `url` (`size` bytes) with two small range requests. Blocks: call it off
    /// the main thread.
    pub fn list_zip(&self, url: String, size: u64) -> ZipList {
        use hd_core::unpack::remote::Unlisted;
        match self.inner.list_zip(&url, size) {
            Ok(l) => ZipList {
                listing: Some(ZipListing {
                    size: l.size,
                    validator: l.validator,
                    directory_start: l.directory.0,
                    directory_end: l.directory.1,
                    files: l.files.into_iter().map(|f| ZipEntry { index: f.index as u32, path: f.path.join("/"), size: f.size, start: f.start, end: f.end }).collect(),
                }),
                whole_only: false,
            },
            Err(Unlisted::WholeOnly) => ZipList { listing: None, whole_only: true },
            Err(Unlisted::Unreadable) => ZipList { listing: None, whole_only: false },
        }
    }

    /// The bytes downloaded for these files of the zip: their records and its list.
    pub fn zip_bytes(&self, listing: ZipListing, chosen: Vec<u32>) -> u64 {
        listing_of(&listing).pick(&chosen.iter().map(|&i| i as usize).collect::<Vec<_>>()).bytes()
    }

    /// Adds only these files of the zip: their parts are fetched, then unpacked into a folder named after the zip
    /// (§20). `name` is the zip's.
    #[allow(clippy::too_many_arguments)]
    pub fn add_zip_files(&self, url: String, mirrors: Vec<String>, folder: String, name: Option<String>, connections: u32, start: bool, early: Option<u64>, listing: ZipListing, chosen: Vec<u32>) -> AddResult {
        let s = self.inner.settings();
        // A Name cleared while picking leaves "" or ".zip": the link's own name is used then.
        let name = name.filter(|n| !matches!(n.trim(), "" | ".zip"));
        let pick = listing_of(&listing).pick(&chosen.iter().map(|&i| i as usize).collect::<Vec<_>>());
        let added = self.inner.add_or_mirror(manager::NewDownload {
            url,
            mirrors,
            folder: folder.into(),
            name,
            connections,
            connections_per_server: s.connections_per_server,
            retries: s.retries,
            start,
            size: Some(listing.size),
            early,
            stream: false,
            choice: self.choice(false),
            dress: None,
            zip: Some(pick),
            stays: false,
        });
        AddResult { id: added.id(), as_mirror: matches!(added, manager::Added::MirrorOf(_)) }
    }
}

/// Whether a category other than the one at `index` has this name, case ignored; an empty name is in no one's use.
fn name_in_use(list: &[hd_core::categories::Category], index: Option<usize>, name: &str) -> bool {
    let name = name.trim().to_lowercase();
    !name.is_empty() && list.iter().enumerate().any(|(i, c)| Some(i) != index && c.name().to_lowercase() == name)
}

// --- A download's own proxy (Part III §9.2) -----------------------------------------------------------------------

/// A proxy typed as Type, Hostname and Port, as kept: `http://host:3128` or `socks5h://host:1080` (the proxy looks
/// up names). `None` when it isn't one: no host, or a port outside 1–65535.
#[uniffi::export]
pub fn proxy_of(socks: bool, host: String, port: String) -> Option<String> {
    let host = host.trim();
    let scheme = if socks { "socks5h" } else { "http" };
    hd_core::http::proxy_address(&format!("{scheme}://{host}:{}", port.trim()))
}

/// The host and port of a kept proxy, as Manual proxy shows them again: `(socks, host, port)`.
#[uniffi::export]
pub fn proxy_parts(proxy: String) -> Vec<String> {
    let (scheme, rest) = proxy.split_once("://").unwrap_or(("http", &proxy));
    let rest = rest.trim_end_matches('/');
    let host_port = rest.rsplit_once('@').map_or(rest, |(_, h)| h);
    let (host, port) = host_port.rsplit_once(':').unwrap_or((host_port, ""));
    vec![if scheme.starts_with("socks") { "socks".into() } else { "http".into() }, host.to_string(), port.to_string()]
}

#[uniffi::export]
impl DownloadManager {
    /// Sets a download's proxy: "" for the phone's, "none", or an address from `proxy_of`. A running download
    /// reconnects through it and goes on from where it was; its status says "Reconnecting through …" meanwhile.
    pub fn set_proxy(&self, id: u64, proxy: String) {
        use hd_core::http::DownloadProxy;
        let proxy = match proxy.as_str() {
            "" => DownloadProxy::System,
            "none" => DownloadProxy::None,
            address => match hd_core::http::proxy_address(address) {
                Some(a) => DownloadProxy::Custom(a),
                None => return,
            },
        };
        self.inner.set_proxy(id, proxy);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(name: &str) -> std::sync::Arc<DownloadManager> {
        let dir = std::env::temp_dir().join(format!("hdm-ffi-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        DownloadManager::open(dir.to_string_lossy().into_owned()).unwrap()
    }

    /// bugs.md "Android: every settings change puts the torrent settings back to their defaults": a change made on the
    /// phone keeps every setting its Settings doesn't carry.
    #[test]
    fn a_settings_change_keeps_what_the_phone_does_not_show() {
        let m = opened("settings");
        let mut s = m.inner.settings();
        s.torrents.after_finish = hd_core::torrent::AfterFinish::StopAtOnce;
        s.torrents.upload_limit = Some(50_000);
        s.torrents.port = Some(51_413);
        s.show_speed = true;
        s.aria2.on = true;
        m.inner.set_settings(s.clone());
        let mut phone = m.settings();
        phone.retries = 7;
        m.set_settings(phone);
        let now = m.inner.settings();
        assert_eq!(now.retries, 7);
        assert_eq!(now.torrents, s.torrents);
        assert!(now.show_speed);
        assert_eq!(now.aria2, s.aria2);
    }

    /// bugs.md "Android: typing a new category's name can leave a stray category": Name says a name is in use
    /// without saving anything.
    #[test]
    fn a_name_in_use_is_told_without_saving() {
        let m = opened("category");
        let before = m.inner.settings().categories.list.len();
        assert!(m.category_name_taken(None, " music ".into()));
        assert!(!m.category_name_taken(None, "Musi".into()));
        assert!(!m.category_name_taken(None, "".into()));
        assert_eq!(m.inner.settings().categories.list.len(), before);
        let own = m.save_category(None, "TEST Talks".into(), None, String::new(), String::new());
        assert!(!m.category_name_taken(Some(own.key.clone()), "test talks".into()), "its own name");
        assert!(m.category_name_taken(None, "TEST Talks".into()));
        assert!(m.save_category(Some(own.key.clone()), "Music".into(), None, String::new(), String::new()).name_taken);
        m.delete_category(own.key.clone());
        let late = m.save_category(Some(own.key), "TEST Talks 2".into(), None, String::new(), String::new());
        assert!(late.key.is_empty(), "a deleted category came back");
        assert_eq!(m.inner.settings().categories.list.len(), before);
    }

    /// bugs.md "Android: a zip's picked files drop the mirrors New download shows": its mirrors go with it, and a Name
    /// cleared while picking ("" or ".zip") takes the zip's own name.
    #[test]
    fn a_zips_picked_files_keep_their_mirrors_and_name() {
        let m = opened("zip");
        let listing = ZipListing {
            size: 1_000,
            validator: None,
            directory_start: 900,
            directory_end: 1_000,
            files: vec![
                ZipEntry { index: 0, path: "a.txt".into(), size: 10, start: 0, end: 100 },
                ZipEntry { index: 1, path: "b.txt".into(), size: 10, start: 100, end: 200 },
            ],
        };
        let added = m.add_zip_files(
            "http://127.0.0.1:9/TEST album.zip".into(),
            vec!["http://127.0.0.2:9/TEST album.zip".into()],
            std::env::temp_dir().to_string_lossy().into_owned(),
            Some(".zip".into()),
            1,
            false,
            None,
            listing,
            vec![1],
        );
        let row = m.rows().into_iter().find(|r| r.id == added.id).unwrap();
        assert_eq!(row.sources_known, 2, "its mirror was dropped");
        assert!(row.name.contains("TEST album"), "named {:?}", row.name);
    }
}
