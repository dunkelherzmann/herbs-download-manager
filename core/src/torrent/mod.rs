//! Torrents (Part I §19), built on librqbit (`docs/torrents-and-archives.md`): adding a magnet link or a `.torrent`,
//! its details and files, choosing files, progress, speeds, peers, sharing after it finishes, and resuming.
//!
//! What librqbit 9.1.0 allows, checked in its source when this was built:
//! - **SOCKS proxy** (`Config::proxy`, `socks5://` or `socks5h://`): outgoing peer connections and HTTP(S) trackers go
//!   through it. UDP trackers, DHT and local discovery are UDP, which it doesn't send through the proxy, and peers
//!   that reach out to the listening port come in directly.
//! - **An HTTP proxy** from the system reaches only the trackers (its HTTP client reads the system's settings, as
//!   ours does); peers go directly.
//! - **Secure DNS:** no resolver can be handed in, so trackers' names are looked up by the system (by the proxy with
//!   `socks5h://`).
//! - **Peers:** address, client, what each sent and took; not how much of the torrent each has.
//! - **Trackers:** their addresses, from the magnet link and the torrent; not their status or next announce.
//! - **Pieces:** the torrent's count; the count it has is worked out from the bytes it has.
//! - **Android:** its HTTPS trackers need its pending fix (librqbit #722); until then they fail there and the rest
//!   (DHT, UDP and HTTP trackers) works.

mod storage;
mod tree;

use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use librqbit::{AddTorrent, AddTorrentOptions, AddTorrentResponse, ConnectionOptions, ListenerOptions};
use librqbit::{Session, SessionOptions};
use serde::{Deserialize, Serialize};

pub use storage::PARTS;

/// Tests: every read of a torrent's files takes `ms` longer (0: as fast as the disk), which widens librqbit's gap
/// between taking a piece out of its in-flight list and checking it (Engine::resume).
#[doc(hidden)]
pub fn slow_reads(ms: u64) {
    storage::SLOW_READS_MS.store(ms, std::sync::atomic::Ordering::SeqCst);
}
pub use tree::{File, Node, summary, tree};

/// How long a magnet link may wait for a peer to send the torrent's details.
pub const DETAILS_WAIT: Duration = Duration::from_secs(60);

/// S25: what a torrent does once it has every chosen file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfterFinish {
    /// Shares until it has sent as much as the chosen files' size (ratio 1.0).
    #[default]
    ShareToRatio,
    StopAtOnce,
    ShareUntilStopped,
}

/// Kept in `settings.json` under `torrents`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub after_finish: AfterFinish,
    /// S26, in bytes per second; `None` is no limit.
    pub upload_limit: Option<u64>,
    /// The listening port, chosen at random the first time and kept.
    pub port: Option<u16>,
}

impl Settings {
    /// The listening port, choosing it (49152 to 65535, the ports left for programs to pick) the first time.
    pub fn port(&mut self) -> u16 {
        *self.port.get_or_insert_with(|| {
            let mut b = [0u8; 2];
            let _ = ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut b);
            49152 + u16::from_le_bytes(b) % 16384
        })
    }
}

/// How the engine runs.
#[derive(Clone, Debug)]
pub struct Config {
    /// Where torrents go when none is named.
    pub folder: PathBuf,
    /// Where peers reach this computer (its port is `Settings::port`).
    pub listen: SocketAddr,
    /// Opens the port on the router with UPnP when the router allows it.
    pub upnp: bool,
    /// The DHT, and local peer discovery (off in tests, which have no internet).
    pub dht: bool,
    /// A SOCKS proxy (`socks5://host:port`, `socks5h://`, with `user:password@` if it needs one).
    pub proxy: Option<String>,
    /// S5 for torrents' downloading, in bytes per second.
    pub download_limit: Option<u64>,
    /// S26, in bytes per second.
    pub upload_limit: Option<u64>,
    /// Where the DHT keeps what it learned between runs (the app's data folder); none keeps nothing. Never librqbit's
    /// default, the system's cache folder: Android gives the app none ("error initializing persistent DHT"), and on
    /// the desktop it is a file outside the app's data.
    pub dht_file: Option<PathBuf>,
}

impl Config {
    /// The app's engine: listening on every address at `port`, the DHT and UPnP on, the system's SOCKS proxy if any.
    pub fn new(folder: PathBuf, port: u16, proxy: Option<String>) -> Config {
        Config {
            folder,
            listen: SocketAddr::new(std::net::Ipv6Addr::UNSPECIFIED.into(), port),
            upnp: true,
            dht: true,
            proxy: proxy.filter(|p| p.starts_with("socks5://") || p.starts_with("socks5h://")),
            download_limit: None,
            upload_limit: None,
            dht_file: None,
        }
    }
}

/// Where a torrent comes from.
#[derive(Clone, Debug)]
pub enum Source {
    Magnet(String),
    /// A `.torrent` file's bytes.
    File(Vec<u8>),
}

impl Source {
    /// A `magnet:` link, or a `.torrent` file's bytes, told apart by their first bytes.
    pub fn from_text_or_bytes(bytes: Vec<u8>) -> Source {
        match std::str::from_utf8(&bytes) {
            Ok(text) if text.trim_start().starts_with("magnet:") => Source::Magnet(text.trim().to_string()),
            _ => Source::File(bytes),
        }
    }

    /// Peers a magnet link names itself (`x.pe=host:port`, BEP 9), tried first.
    pub(crate) fn peers(&self) -> Vec<SocketAddr> {
        let Source::Magnet(link) = self else { return Vec::new() };
        let Ok(url) = reqwest::Url::parse(link) else { return Vec::new() };
        url.query_pairs().filter(|(k, _)| k == "x.pe").filter_map(|(_, v)| v.parse().ok()).collect()
    }
}

/// What a torrent holds, before it's added (New Download for a torrent).
#[derive(Clone, Debug)]
pub struct Details {
    pub name: String,
    /// The info hash, as 40 hexadecimal digits.
    pub hash: String,
    pub files: Vec<File>,
    pub pieces: u32,
    pub piece_size: u32,
    pub trackers: Vec<String>,
    /// The `.torrent` file, kept in the download's record to add it again after a restart.
    pub torrent: Vec<u8>,
    /// Peers already found, so adding it doesn't look for them again.
    pub peers: Vec<SocketAddr>,
}

impl Details {
    /// A `.torrent` file's details, read here without asking anyone (the file holds them all).
    pub fn from_file(bytes: &[u8]) -> Result<Details, String> {
        let damaged = || crate::language::text("torrent.damaged");
        let meta = librqbit::torrent_from_bytes(bytes).map_err(|_| damaged())?;
        let hash = meta.info_hash.as_string();
        let text = |b: &librqbit::ByteBuf<'_>| String::from_utf8_lossy(b.as_ref()).into_owned();
        let mut trackers: Vec<String> = Vec::new();
        for t in meta.announce.iter().chain(meta.announce_list.iter().flatten()).map(text) {
            if !trackers.contains(&t) {
                trackers.push(t);
            }
        }
        let info = meta.info.data.validate().map_err(|_| damaged())?;
        Ok(Details {
            name: info.name().map(|n| n.into_owned()).unwrap_or_else(|| hash.clone()),
            files: files_of(&info),
            pieces: info.lengths().total_pieces(),
            piece_size: info.lengths().default_piece_length(),
            hash,
            trackers,
            torrent: bytes.to_vec(),
            peers: Vec::new(),
        })
    }

    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// The folder its files go into in `folder`: one named after the torrent when it has folders or several files,
    /// as other torrent apps do.
    pub fn folder_in(&self, folder: &Path) -> PathBuf {
        if self.files.len() > 1 || self.files.iter().any(|f| f.path.len() > 1) {
            folder.join(crate::names::fit(folder, &self.name))
        } else {
            folder.to_path_buf()
        }
    }

    /// Its files already on the disk in `into` (the folder `add` is given), chosen or not: a new torrent would write
    /// over them, so the app asks about each (§5.6) before adding it.
    pub fn in_use(&self, into: &Path) -> Vec<PathBuf> {
        self.files
            .iter()
            .map(|f| f.path.iter().fold(into.to_path_buf(), |p, s| p.join(s)))
            .filter(|p| std::fs::symlink_metadata(p).is_ok())
            .collect()
    }
}

/// How a torrent is added: whether the files already on the disk are its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adding {
    /// Added for the first time: a file of the same name already there is someone else's, and stops it.
    New,
    /// Its files are there already, to check and carry on from: the app opening again, or sharing files you have.
    Existing,
}

/// A torrent in the engine.
#[derive(Clone)]
pub struct Torrent {
    handle: Arc<librqbit::ManagedTorrent>,
    places: Arc<storage::Places>,
    size: u64,
    pieces: u32,
    piece_size: u32,
    /// The peers it was given when added, asked again when it's added anew (`check_again`).
    peers: Vec<SocketAddr>,
    /// Its own download limit (a download's Options), in bytes a second; librqbit takes it only as it's added.
    limit: Option<u64>,
    /// Held by Pause. Ours, not librqbit's flag: a Pause as its check ends finds it Paused, which librqbit refuses
    /// without noting the Pause, and the start that Resume left waiting would undo it.
    hold: Arc<tokio::sync::watch::Sender<bool>>,
    /// What became of this one once it was taken out to be added anew (`add_again`): a copy made before (the list's,
    /// until it is handed the new one) still holds it, and its state in librqbit is gone, which reads as an error.
    anew: Arc<Mutex<Anew>>,
}

#[derive(Default)]
enum Anew {
    /// Not taken out: it is the one in the engine.
    #[default]
    No,
    /// Taken out, the new one not added yet.
    Coming,
    /// The one added in its place.
    Here(Box<Torrent>),
}

impl Torrent {
    /// Tests: whether a start Resume left waiting for its check is still waiting.
    #[doc(hidden)]
    pub fn waiting_to_start(&self) -> bool {
        self.hold.receiver_count() > 0
    }

    fn held(&self) -> bool {
        *self.hold.borrow()
    }

    /// Whether this copy was taken out of the engine to be added anew: its counts are gone, the new one has them.
    pub(crate) fn replaced(&self) -> bool {
        !matches!(*self.anew.lock().unwrap(), Anew::No)
    }

    /// The torrent added in this copy's place (the newest, had that one been taken out too), once it is in the engine.
    #[doc(hidden)]
    pub fn successor(&self) -> Option<Torrent> {
        let mut new = match &*self.anew.lock().unwrap() {
            Anew::Here(new) => (**new).clone(),
            _ => return None,
        };
        while let Some(newer) = new.next() {
            new = newer;
        }
        Some(new)
    }

    fn next(&self) -> Option<Torrent> {
        match &*self.anew.lock().unwrap() {
            Anew::Here(new) => Some((**new).clone()),
            _ => None,
        }
    }

    /// Whether both are the same torrent in the engine, not one and the one added in its place.
    pub(crate) fn same(&self, other: &Torrent) -> bool {
        Arc::ptr_eq(&self.handle, &other.handle)
    }
}

/// How often and how long a torrent paused in its check is watched for a start (`Engine::pause`): 30 s.
const CHECK_WATCH_EVERY: Duration = Duration::from_millis(50);
const CHECK_WATCH_ROUNDS: u32 = 600;

/// A limit as librqbit takes it: none for nothing or 0, at most what a u32 holds.
fn bps(v: Option<u64>) -> Option<std::num::NonZeroU32> {
    v.and_then(|v| std::num::NonZeroU32::new(v.min(u32::MAX as u64) as u32))
}

/// Where a torrent is.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Checking the pieces already on the disk, or waiting for its details.
    Checking,
    Running,
    Paused,
    Failed(String),
}

/// A torrent's progress, for its row, its window and the queue.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub state: State,
    /// Bytes of the chosen files it has, and their size.
    pub have: u64,
    pub size: u64,
    /// Every chosen file is there and checked.
    pub finished: bool,
    /// Bytes per second.
    pub down: u64,
    pub up: u64,
    /// Bytes sent to others since it was added this time (with earlier runs' added by the caller).
    pub uploaded: u64,
    /// Peers connected, and how many of them are sending.
    pub peers: u32,
    pub sending: u32,
    pub pieces_have: u32,
    pub pieces: u32,
    /// Which parts of the torrent it has, for the Download window's bar (`piece_map`); empty when librqbit can't tell.
    pub piece_map: Vec<bool>,
    /// Per file, in the torrent's order: bytes it has.
    pub file_progress: Vec<u64>,
}

/// The most parts the Download window's bar is drawn in: one per piece up to this, else runs of pieces.
pub const MAP_PARTS: usize = 400;

/// The bar's parts: one per piece when there are `parts` or fewer, otherwise `parts` runs of pieces (the last one
/// shorter), each set once it has every piece in it.
pub fn piece_map(pieces: usize, parts: usize, has: impl Fn(usize) -> bool) -> Vec<bool> {
    if pieces == 0 || parts == 0 {
        return Vec::new();
    }
    let run = pieces.div_ceil(parts);
    (0..pieces.div_ceil(run)).map(|i| (i * run..((i + 1) * run).min(pieces)).all(&has)).collect()
}

/// One peer of the Peers tab.
#[derive(Clone, Debug, PartialEq)]
pub struct Peer {
    pub address: String,
    pub client: Option<String>,
    /// Bytes per second, measured over a second at least.
    pub down: u64,
    pub up: u64,
}

/// A peer of a torrent: the torrent's id in the engine and the peer's address.
type PeerKey = (usize, String);

/// A peer's counters when its speeds were last measured, and those speeds.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    at: Instant,
    fetched: u64,
    sent: u64,
    down: u64,
    up: u64,
}

impl Sample {
    /// Speeds are measured over a second at least: a look sooner (the Status cell and the Peers tab ask a few ms
    /// apart) keeps the last speeds rather than dividing a few bytes by a few ms.
    fn next(last: Option<Sample>, now: Instant, fetched: u64, sent: u64) -> Sample {
        let Some(last) = last else { return Sample { at: now, fetched, sent, down: 0, up: 0 } };
        let secs = now.duration_since(last.at).as_secs_f64();
        if secs < 1.0 {
            return last;
        }
        let per_second = |now: u64, then: u64| (now.saturating_sub(then) as f64 / secs) as u64;
        Sample { at: now, fetched, sent, down: per_second(fetched, last.fetched), up: per_second(sent, last.sent) }
    }
}

/// The librqbit session the engine runs, listening at `listen` (the config's, or its IPv4 fallback).
fn session_options(config: &Config, listen: SocketAddr) -> SessionOptions {
    let nz = |v: Option<u64>| v.and_then(|v| std::num::NonZeroU32::new(v.min(u32::MAX as u64) as u32));
    SessionOptions {
        dht: config.dht.then(|| librqbit::DhtSessionConfig {
            persistence: config.dht_file.clone().map(|f| librqbit::dht::DhtPersistenceConfig { config_filename: Some(f), ..Default::default() }),
            ..Default::default()
        }),
        // The DHT binds 0.0.0.0 rather than [::] when the listening address is IPv4.
        ipv4_only: listen.is_ipv4(),
        // Local peer discovery binds 0.0.0.0:6771 for multicast, so it runs only with the DHT.
        disable_local_service_discovery: !config.dht,
        // No session persistence or fast resume, and TCP alone: librqbit's defaults, which a test pins.
        // uTP is left off at first (docs/torrents-and-archives.md).
        listen: Some(ListenerOptions { listen_addr: listen, enable_upnp_port_forwarding: config.upnp, ..Default::default() }),
        connect: Some(ConnectionOptions { proxy_url: config.proxy.clone(), ..Default::default() }),
        ratelimits: librqbit::limits::LimitsConfig {
            upload_bps: nz(config.upload_limit),
            download_bps: nz(config.download_limit),
        },
        client_name_and_version: Some(format!("HerbsDownloadManager/{}", crate::version())),
        ..Default::default()
    }
}

/// The torrent engine: one librqbit session for the whole app, on the core's tokio runtime.
pub struct Engine {
    session: Arc<Session>,
    /// Each peer's counters when its speeds were last measured.
    samples: Mutex<HashMap<PeerKey, Sample>>,
}

impl Engine {
    pub async fn start(config: Config) -> Result<Engine, String> {
        // The core's TLS (ring), as for every download (http.rs).
        let _ = rustls::crypto::ring::default_provider().install_default();
        let options = |listen: SocketAddr| session_options(&config, listen);
        let session = match Session::new_with_opts(config.folder.clone(), options(config.listen)).await {
            Ok(session) => session,
            // A computer with IPv6 turned off can't listen on [::]: IPv4 alone then.
            Err(e) => match ipv4_fallback(config.listen) {
                Some(listen) => Session::new_with_opts(config.folder.clone(), options(listen)).await.map_err(|e| e.to_string())?,
                None => return Err(e.to_string()),
            },
        };
        Ok(Engine { session, samples: Mutex::new(HashMap::new()) })
    }

    /// The port peers reach this computer on.
    pub fn port(&self) -> Option<u16> {
        self.session.announce_port().or_else(|| self.session.listen_addr().map(|a| a.port()))
    }

    /// S5 and S26, at once for every torrent; `None` is no limit.
    pub fn set_limits(&self, download: Option<u64>, upload: Option<u64>) {
        let nz = |v: Option<u64>| v.and_then(|v| std::num::NonZeroU32::new(v.min(u32::MAX as u64) as u32));
        self.session.ratelimits.set_download_bps(nz(download));
        self.session.ratelimits.set_upload_bps(nz(upload));
    }

    /// A torrent's name, files and size, before it's added: a magnet link waits up to `wait` for a peer to send them.
    pub async fn details(&self, source: &Source, wait: Duration) -> Result<Details, String> {
        let add = match source {
            Source::Magnet(link) => AddTorrent::from_url(link.clone()),
            Source::File(bytes) => AddTorrent::from_bytes(bytes.clone()),
        };
        let peers = source.peers();
        let options = AddTorrentOptions {
            list_only: true,
            initial_peers: (!peers.is_empty()).then_some(peers),
            ..Default::default()
        };
        let added = tokio::time::timeout(wait, self.session.add_torrent(add, Some(options))).await;
        let listed = match (added, source) {
            (Err(_), _) => return Err(crate::language::text("torrent.noDetails")),
            (Ok(Ok(AddTorrentResponse::ListOnly(l))), _) => l,
            (Ok(Ok(_)), _) => return Err(crate::language::text("torrent.damaged")),
            (Ok(Err(_)), Source::File(_)) => return Err(crate::language::text("torrent.damaged")),
            // No way to reach a peer (no DHT, trackers or peers named), or none answered.
            (Ok(Err(_)), Source::Magnet(_)) => return Err(crate::language::text("torrent.noDetails")),
        };
        let files = files_of(&listed.info);
        // Two files on one place (names that fitting, case or accents make one) would write over each other, and a
        // file can't also be a folder of another ("a" and "a/b").
        let mut keys: Vec<Vec<String>> =
            files.iter().map(|f| crate::names::place_key(&f.path.iter().collect::<PathBuf>())).collect();
        keys.sort();
        if keys.windows(2).any(|w| w[1].starts_with(&w[0])) {
            return Err(crate::language::text("torrent.damaged"));
        }
        let name = listed.info.name().map(|n| n.into_owned()).unwrap_or_else(|| listed.info_hash.as_string());
        let mut trackers = match source {
            Source::Magnet(link) => librqbit::Magnet::parse(link).map(|m| m.trackers).unwrap_or_default(),
            Source::File(_) => Vec::new(),
        };
        if let Ok(meta) = librqbit::torrent_from_bytes(&listed.torrent_bytes) {
            let text = |b: &librqbit::ByteBuf<'_>| String::from_utf8_lossy(b.as_ref()).into_owned();
            for t in meta.announce.iter().chain(meta.announce_list.iter().flatten()) {
                let t = text(t);
                if !trackers.contains(&t) {
                    trackers.push(t);
                }
            }
        }
        Ok(Details {
            name,
            hash: listed.info_hash.as_string(),
            files,
            pieces: listed.info.lengths().total_pieces(),
            piece_size: listed.info.lengths().default_piece_length(),
            trackers,
            torrent: listed.torrent_bytes.to_vec(),
            peers: listed.seen_peers,
        })
    }

    /// Adds a torrent whose details are known, with only the `chosen` files, into `folder` (`Details::folder_in`).
    /// Pieces already in its files are checked and kept, so adding it again after a restart resumes it. Fails before
    /// starting when the disk hasn't room for what's left.
    pub async fn add(
        &self,
        details: &Details,
        folder: &Path,
        chosen: &[usize],
        adding: Adding,
        paused: bool,
        limit: Option<u64>,
    ) -> Result<Torrent, String> {
        let limit = limit.filter(|&l| l > 0);
        // A new torrent never writes over a file that is already there (§5.6 asks about it first), and a file longer
        // than the torrent says isn't its file either, however it's added.
        let place = |f: &File| f.path.iter().fold(folder.to_path_buf(), |p, s| p.join(s));
        let longer = details.files.iter().find(|&f| std::fs::metadata(place(f)).is_ok_and(|m| m.len() > f.size));
        let stranger = if adding == Adding::New { details.in_use(folder).into_iter().next() } else { None };
        if let Some(path) = stranger.or_else(|| longer.map(place)) {
            let name = path.strip_prefix(folder).unwrap_or(&path).to_string_lossy().into_owned();
            let shown = folder.to_string_lossy().into_owned();
            return Err(crate::language::text_with("torrent.inUse", &[("name", &name), ("folder", &shown)]));
        }
        let wanted: Vec<&File> = details.files.iter().filter(|f| chosen.contains(&f.index)).collect();
        let size: u64 = wanted.iter().map(|f| f.size).sum();
        let on_disk: u64 = wanted
            .iter()
            .map(|f| std::fs::metadata(place(f)).map(|m| m.len().min(f.size)).unwrap_or(0))
            .sum();
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        if let Some(problem) = crate::disk::space_problem(folder, size.saturating_sub(on_disk)) {
            return Err(problem);
        }
        let mut paths = vec![Vec::new(); details.files.iter().map(|f| f.index + 1).max().unwrap_or(0)];
        for f in &details.files {
            paths[f.index] = f.path.clone();
        }
        let places = storage::Places::new(folder, paths, chosen);
        let options = AddTorrentOptions {
            paused,
            overwrite: true,
            storage_factory: Some(storage::Factory(places.clone()).boxed()),
            only_files: Some(chosen.to_vec()),
            output_folder: Some(folder.to_string_lossy().into_owned()),
            initial_peers: (!details.peers.is_empty()).then(|| details.peers.clone()),
            ratelimits: librqbit::limits::LimitsConfig { download_bps: bps(limit), upload_bps: None },
            ..Default::default()
        };
        let added = self
            .session
            .add_torrent(AddTorrent::from_bytes(details.torrent.clone()), Some(options))
            .await
            .map_err(|e| e.to_string())?;
        let handle = added.into_handle().ok_or_else(|| crate::language::text("torrent.damaged"))?;
        Ok(Torrent { handle, places, size, pieces: details.pieces, piece_size: details.piece_size, peers: details.peers.clone(), limit, hold: Arc::new(tokio::sync::watch::Sender::new(paused)), anew: Default::default() })
    }

    /// Chooses which files it downloads, also while it runs. True when it had to be checked again: taken out and added
    /// anew, its count of what it sent starts again from nothing.
    pub async fn choose(&self, torrent: &mut Torrent, chosen: &[usize]) -> Result<bool, String> {
        let set: HashSet<usize> = chosen.iter().copied().collect();
        let dropped = torrent.places.choose(chosen).map_err(|e| e.to_string())?;
        let anew = !dropped.is_empty();
        // (Before it is added anew: the copy left for who holds the old one is made there.)
        torrent.size = torrent
            .handle
            .with_metadata(|m| files_of(&m.info).iter().filter(|f| set.contains(&f.index)).map(|f| f.size).sum())
            .unwrap_or(torrent.size);
        if !anew {
            self.session.update_only_files(&torrent.handle, &set).await.map_err(|e| e.to_string())?;
        } else {
            // A chosen file was already in place, so the part kept for it went: librqbit still counts that part's
            // pieces as had, and without a fresh check the file could finish without them.
            self.check_again(torrent, chosen).await?;
        }
        Ok(anew)
    }

    /// Its own download limit, at once: librqbit sets a torrent's limit only as it's added, so a running one is taken
    /// out and added anew (`check_again`). True when it was, as `choose`.
    pub async fn set_limit(&self, torrent: &mut Torrent, limit: Option<u64>) -> Result<bool, String> {
        let limit = limit.filter(|&l| l > 0);
        if limit == torrent.limit {
            return Ok(false);
        }
        torrent.limit = limit;
        let mut chosen: Vec<usize> = torrent.places.chosen().into_iter().collect();
        chosen.sort_unstable();
        self.check_again(torrent, &chosen).await?;
        Ok(true)
    }

    /// Checks every piece of the torrent again, in the files where they are now: librqbit can't be asked to check a
    /// torrent it holds, so it's taken out (its files kept) and added again over the same places, paused or not as it
    /// was, with the peers it had.
    async fn check_again(&self, torrent: &mut Torrent, chosen: &[usize]) -> Result<(), String> {
        // Ours too: a Pause as its check ended left librqbit's flag cleared (Engine::pause).
        let paused = torrent.held() || torrent.handle.is_paused();
        self.add_again(torrent, chosen, paused).await
    }

    /// Takes it out (its files kept) and adds it again over the same places, `paused` or not, with the peers it had:
    /// librqbit checks every piece as it's added.
    async fn add_again(&self, torrent: &mut Torrent, chosen: &[usize], paused: bool) -> Result<(), String> {
        // Copies of it made before (the list's run loop, until it is handed the new one) read it as being checked from
        // here on, not as failed: librqbit empties the state of one it takes out (bugs.md "Torrents: a limit or a file
        // choice could fail a running torrent").
        let old = std::mem::take(&mut torrent.anew);
        *old.lock().unwrap() = Anew::Coming;
        let added = self.take_out_and_add(torrent, chosen, paused).await;
        // Not added back, it is gone for the copies too: they read the failure.
        *old.lock().unwrap() = if added.is_ok() { Anew::Here(Box::new(torrent.clone())) } else { Anew::No };
        added?;
        // A Pause that came meanwhile, after `paused` was read, found nothing to pause (`Engine::pause`).
        // (It is added whether that Pause takes or not: the change itself went through.)
        if !paused && torrent.held() {
            let _ = Box::pin(self.pause(torrent)).await;
        }
        Ok(())
    }

    async fn take_out_and_add(&self, torrent: &mut Torrent, chosen: &[usize], paused: bool) -> Result<(), String> {
        let bytes = torrent.handle.with_metadata(|m| m.torrent_bytes.clone()).map_err(|e| e.to_string())?;
        let mut peers: Vec<SocketAddr> = self.peers(torrent).iter().filter_map(|p| p.address.parse().ok()).collect();
        peers.extend(torrent.peers.iter().filter(|p| !peers.contains(p)).copied().collect::<Vec<_>>());
        let id = torrent.handle.id();
        self.samples.lock().unwrap().retain(|(t, _), _| *t != id);
        self.session.delete(id.into(), false).await.map_err(|e| e.to_string())?;
        let options = AddTorrentOptions {
            paused,
            overwrite: true,
            storage_factory: Some(storage::Factory(torrent.places.clone()).boxed()),
            only_files: Some(chosen.to_vec()),
            output_folder: Some(torrent.places.folder().to_string_lossy().into_owned()),
            initial_peers: (!peers.is_empty()).then_some(peers),
            ratelimits: librqbit::limits::LimitsConfig { download_bps: bps(torrent.limit), upload_bps: None },
            ..Default::default()
        };
        let added = self.session.add_torrent(AddTorrent::from_bytes(bytes), Some(options)).await.map_err(|e| e.to_string())?;
        torrent.handle = added.into_handle().ok_or_else(|| crate::language::text("torrent.damaged"))?;
        Ok(())
    }

    pub async fn pause(&self, torrent: &Torrent) -> Result<(), String> {
        torrent.hold.send_replace(true);
        // A copy of one taken out to be added anew: the Pause is for the new one. One not added yet is paused by
        // `add_again`, which reads `hold` once it is.
        if matches!(*torrent.anew.lock().unwrap(), Anew::Coming) {
            return Ok(());
        }
        if let Some(new) = torrent.successor() {
            return Box::pin(self.pause(&new)).await;
        }
        let paused = || torrent.handle.is_paused() || matches!(torrent.handle.stats().state, librqbit::TorrentStatsState::Paused);
        if paused() {
            return Ok(());
        }
        let checking = matches!(torrent.handle.stats().state, librqbit::TorrentStatsState::Initializing { .. });
        let r = match self.session.pause(&torrent.handle).await {
            // Its check ended between the two: it is paused all the same.
            Err(_) if paused() => Ok(()),
            r => r.map_err(|e| e.to_string()),
        };
        // librqbit's check looks for a Pause only before each piece: one that comes as the last piece is checked is
        // lost, and the torrent starts and downloads with its row saying Paused (bugs.md "Torrents: a Pause as its
        // check ends is lost"; one just added anew by a limit or a file choice, on a busy machine). So one paused in
        // its check is watched until the check has stopped or ended, and paused again if it started.
        if checking && r.is_ok() {
            // (The sender itself, not a receiver: `waiting_to_start` counts receivers.)
            let (session, handle, hold) = (self.session.clone(), torrent.handle.clone(), torrent.hold.clone());
            tokio::spawn(async move {
                // A stopped check stays in its checking state (Engine::resume), so the watch has an end of its own: the
                // piece being checked as Pause came is done long before.
                for _ in 0..CHECK_WATCH_ROUNDS {
                    tokio::time::sleep(CHECK_WATCH_EVERY).await;
                    if !*hold.borrow() {
                        return;
                    }
                    match handle.stats().state {
                        librqbit::TorrentStatsState::Initializing { .. } => {}
                        librqbit::TorrentStatsState::Live => {
                            let _ = session.pause(&handle).await;
                            return;
                        }
                        _ => return,
                    }
                }
            });
        }
        r
    }

    /// True when it was checked again: added anew, its count of what it sent starts again from nothing (`choose`).
    pub async fn resume(&self, torrent: &mut Torrent) -> Result<bool, String> {
        let free = || torrent.hold.send_replace(false);
        match torrent.handle.stats().state {
            // One added paused (check_again) checks its pieces first, and librqbit's unpause then only marks it wanted:
            // the check would still end paused. So it's started once the check ends, unless a Pause came meanwhile.
            // Nothing waits for that here, so Pause, Remove and Quit stay quick; a failed check shows in its status.
            librqbit::TorrentStatsState::Initializing { .. } => {
                self.session.unpause(&torrent.handle).await.map_err(|e| e.to_string())?;
                free();
                let (session, handle, mut hold) = (self.session.clone(), torrent.handle.clone(), torrent.hold.subscribe());
                tokio::spawn(async move {
                    // A Pause during the check ends the wait: librqbit leaves a check it stopped in its checking state,
                    // and its wait would poll every 100 ms until Resume or Remove.
                    let checked = tokio::select! {
                        r = handle.wait_until_initialized() => r.is_ok(),
                        _ = hold.wait_for(|held| *held) => false,
                    };
                    let held = move || *hold.borrow();
                    if checked && !held() && matches!(handle.stats().state, librqbit::TorrentStatsState::Paused) {
                        let _ = session.unpause(&handle).await;
                        // A Pause that came as it started: Pause saw it still Paused and left it, so it's paused here.
                        if held() {
                            let _ = session.pause(&handle).await;
                        }
                    }
                });
                Ok(false)
            }
            // librqbit 9.1 takes a piece out of its in-flight list once its last chunk is in, then checks it: a Pause
            // during that check drops the piece from the queue (never asked for again, it stops at 96%), and one just
            // after counts it as had but not in its file (finished 16 KB short). So rather than unpaused, it's added
            // anew and its pieces checked from the disk (bugs.md "Torrents: a Pause as a piece is checked").
            librqbit::TorrentStatsState::Paused => {
                free();
                let mut chosen: Vec<usize> = torrent.places.chosen().into_iter().collect();
                chosen.sort_unstable();
                self.add_again(torrent, &chosen, false).await?;
                Ok(true)
            }
            _ => {
                free();
                Ok(false)
            }
        }
    }

    /// Takes it out of the engine, its files kept unless `delete_files`.
    pub async fn remove(&self, torrent: Torrent, delete_files: bool) -> Result<(), String> {
        // A copy of one taken out to be added anew: the one in the engine is the new one.
        let torrent = torrent.successor().unwrap_or(torrent);
        let id = torrent.handle.id();
        self.samples.lock().unwrap().retain(|(t, _), _| *t != id);
        self.session.delete(id.into(), delete_files).await.map_err(|e| e.to_string())?;
        if delete_files {
            torrent.places.remove_parts();
        }
        Ok(())
    }

    /// Its progress now.
    pub fn status(&self, torrent: &Torrent) -> Status {
        let stats = torrent.handle.stats();
        let state = match stats.state {
            // Taken out to be added anew: the new one starts with its check.
            _ if torrent.replaced() => State::Checking,
            _ if stats.error.is_some() => State::Failed(stats.error.clone().unwrap_or_default()),
            librqbit::TorrentStatsState::Initializing { .. } => State::Checking,
            librqbit::TorrentStatsState::Live => State::Running,
            librqbit::TorrentStatsState::Paused => State::Paused,
            librqbit::TorrentStatsState::Error => State::Failed(String::new()),
        };
        let speed = |mbps: f64| (mbps * 1024.0 * 1024.0) as u64;
        let (down, up, peers) = stats
            .live
            .as_ref()
            .map(|l| (speed(l.download_speed.mbps), speed(l.upload_speed.mbps), l.snapshot.peer_stats.live))
            .unwrap_or((0, 0, 0));
        let sending = sending(&self.peers(torrent));
        // The pieces it has, counted where librqbit can tell (a finished torrent with files left out hasn't them all).
        let api = librqbit::Api::new(self.session.clone(), None);
        let haves = api.api_dump_haves(torrent.handle.id().into()).ok();
        let has = |i: usize| haves.as_ref().is_some_and(|(bits, _)| bits.get(i).is_some_and(|b| *b));
        let counted = haves.as_ref().map(|(_, total)| (0..*total as usize).filter(|i| has(*i)).count() as u32);
        let pieces_have = pieces_held(counted, stats.finished, stats.progress_bytes, torrent.piece_size, torrent.pieces);
        // librqbit counts whole pieces, so the ends of files not chosen too: only the chosen files' bytes count here.
        let mut chosen: Vec<usize> = torrent.places.chosen().into_iter().collect();
        chosen.sort_unstable();
        let have = stats.file_progress.iter().enumerate().filter(|(i, _)| chosen.contains(i)).map(|(_, b)| b).sum();
        let piece_map = match &haves {
            Some((_, total)) => piece_map(*total as usize, MAP_PARTS, has),
            None => Vec::new(),
        };
        Status {
            state,
            have,
            size: torrent.size,
            finished: stats.finished,
            down,
            up,
            uploaded: stats.uploaded_bytes,
            peers,
            sending,
            pieces_have,
            pieces: torrent.pieces,
            piece_map,
            file_progress: stats.file_progress,
        }
    }

    /// The peers it's connected to, with their speeds over the last second or more.
    pub fn peers(&self, torrent: &Torrent) -> Vec<Peer> {
        let id = torrent.handle.id();
        let Some(live) = torrent.handle.live() else {
            // Paused: its peers' counters start again when it resumes, and so do their speeds.
            self.samples.lock().unwrap().retain(|(t, _), _| *t != id);
            return Vec::new();
        };
        let snapshot = live.per_peer_stats_snapshot(Default::default());
        let now = Instant::now();
        let mut samples = self.samples.lock().unwrap();
        let mut peers: Vec<Peer> = snapshot
            .peers
            .into_iter()
            .map(|(address, s)| {
                let key = (id, address.clone());
                let (fetched, sent) = (s.counters.fetched_bytes, s.counters.uploaded_bytes);
                let sample = Sample::next(samples.get(&key).copied(), now, fetched, sent);
                samples.insert(key, sample);
                Peer { address, client: s.client_name, down: sample.down, up: sample.up }
            })
            .collect();
        // Peers gone since the last look leave no sample behind.
        samples.retain(|(t, address), _| *t != id || peers.iter().any(|p| p.address == *address));
        peers.sort_by(|a, b| b.down.cmp(&a.down).then_with(|| a.address.cmp(&b.address)));
        peers
    }

    /// Stops sharing a finished torrent when S25 says so: at once, or once it has sent as much as the size of its
    /// chosen files (`uploaded` counting earlier runs too). Returns whether it stopped.
    pub async fn stop_sharing_if_done(&self, torrent: &Torrent, after: AfterFinish, uploaded: u64) -> bool {
        if !torrent.handle.stats().finished || torrent.handle.is_paused() || !sharing_done(after, uploaded, torrent.size) {
            return false;
        }
        self.pause(torrent).await.is_ok()
    }

    /// Stops every torrent, as the app quits.
    pub async fn stop(&self) {
        self.session.stop().await;
    }
}

impl Torrent {
    /// The info hash, as 40 hexadecimal digits.
    pub fn hash(&self) -> String {
        self.handle.info_hash().as_string()
    }

    /// The size of the chosen files.
    pub fn size(&self) -> u64 {
        self.size
    }
}

/// Whether S25 ends the sharing of a finished torrent that has sent `uploaded` bytes of its `size`.
pub fn sharing_done(after: AfterFinish, uploaded: u64, size: u64) -> bool {
    match after {
        AfterFinish::StopAtOnce => true,
        AfterFinish::ShareToRatio => uploaded >= size,
        AfterFinish::ShareUntilStopped => false,
    }
}

/// How many of these peers are sending: those whose download speed from them is above nothing.
fn sending(peers: &[Peer]) -> u32 {
    peers.iter().filter(|p| p.down > 0).count() as u32
}

/// The pieces it has: as counted from librqbit's map when there is one; else all of them once finished, or the
/// whole pieces its bytes so far make, never more than it has.
fn pieces_held(counted: Option<u32>, finished: bool, progress_bytes: u64, piece_size: u32, pieces: u32) -> u32 {
    match counted {
        Some(n) => n,
        None if finished => pieces,
        None => (progress_bytes / u64::from(piece_size.max(1))).min(u64::from(pieces)) as u32,
    }
}

/// The Status cell's hover text and the window's header: "↓ 2.1 MB/s · ↑ 180 KB/s · 14 peers (3 sending)".
/// Empty while paused; a finished torrent only sends, so its ↓ (still fading in librqbit's 5 s average) is left out.
pub fn status_line(status: &Status) -> String {
    if status.state == State::Paused {
        return String::new();
    }
    let peers = peers_text(status.peers, status.sending);
    if status.finished {
        return format!("↑ {} · {peers}", speed(status.up));
    }
    format!("↓ {} · ↑ {} · {peers}", speed(status.down), speed(status.up))
}

/// "14 peers (3 sending)", or "No peers".
pub fn peers_text(peers: u32, sending: u32) -> String {
    if peers == 0 {
        return crate::language::text("torrent.noPeers");
    }
    crate::language::plural("torrent.peers", peers as u64, &[("sending", &sending.to_string())])
}

/// A torrent's speed, "0 B/s" when nothing moves: the list's speed_text leaves 0 empty, which read "↓  · ↑ " here.
pub fn speed(bytes_per_second: u64) -> String {
    format!("{}/s", crate::format::bytes(bytes_per_second))
}

/// The files of a torrent's info, padding files left out.
fn files_of<B: AsRef<[u8]>>(info: &librqbit::ValidatedTorrentMetaV1Info<B>) -> Vec<File> {
    info.iter_file_details()
        .enumerate()
        .filter(|(_, d)| !d.attrs().padding)
        .map(|(index, d)| {
            let path = d.filename.to_vec().iter().map(|part| fit_part(part)).collect();
            File { index, path, size: d.len }
        })
        .collect()
}

/// One part of a file's path in a torrent, fitted as every file's name is (§5.6). librqbit refuses only `..` and
/// slashes: a drive ("C:evil"), an NTFS stream ("a:b") or a device name ("CON") would otherwise reach the disk, and
/// on Windows a drive would put the file outside the torrent's folder.
pub(super) fn fit_part(part: &str) -> String {
    crate::names::fit(Path::new(""), part)
}

/// Where to listen instead when every IPv6 address ([::]) can't be bound: every IPv4 one, on the same port.
fn ipv4_fallback(listen: SocketAddr) -> Option<SocketAddr> {
    (listen.ip() == std::net::Ipv6Addr::UNSPECIFIED).then(|| SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), listen.port()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use librqbit::ListenerMode;

    #[test]
    fn without_ipv6_it_listens_on_ipv4_on_the_same_port() {
        let every = SocketAddr::new(std::net::Ipv6Addr::UNSPECIFIED.into(), 51_000);
        assert_eq!(ipv4_fallback(every), Some("0.0.0.0:51000".parse().unwrap()));
        assert_eq!(ipv4_fallback("127.0.0.1:51000".parse().unwrap()), None);
        assert_eq!(ipv4_fallback("[::1]:51000".parse().unwrap()), None);
    }

    #[test]
    fn a_peers_speed_is_measured_over_a_second_at_least() {
        let t0 = Instant::now();
        let first = Sample::next(None, t0, 1_000, 0);
        assert_eq!((first.down, first.up), (0, 0));
        // The Status cell and the Peers tab look a few ms apart: the second look keeps the speed it had.
        let soon = Sample::next(Some(first), t0 + Duration::from_millis(5), 50_000, 0);
        assert_eq!((soon.down, soon.at), (0, t0));
        let later = Sample::next(Some(soon), t0 + Duration::from_secs(2), 201_000, 4_000);
        assert_eq!((later.down, later.up), (100_000, 2_000));
        let again = Sample::next(Some(later), t0 + Duration::from_millis(2_010), 900_000, 4_000);
        assert_eq!(again.down, 100_000);
    }

    #[test]
    fn s25_decides_when_sharing_ends() {
        assert!(sharing_done(AfterFinish::StopAtOnce, 0, 100));
        assert!(!sharing_done(AfterFinish::ShareToRatio, 99, 100));
        assert!(sharing_done(AfterFinish::ShareToRatio, 100, 100));
        assert!(!sharing_done(AfterFinish::ShareUntilStopped, 1_000, 100));
    }

    #[test]
    fn the_port_is_chosen_once_and_kept() {
        let mut s = Settings::default();
        let port = s.port();
        assert!(port >= 49152);
        assert_eq!(s.port(), port);
        assert_eq!(s.port, Some(port));
    }

    #[test]
    fn a_torrent_gets_a_folder_of_its_own_only_with_several_files_or_folders() {
        let details = |paths: &[&[&str]]| Details {
            name: "TEST show".into(),
            hash: String::new(),
            files: paths
                .iter()
                .enumerate()
                .map(|(index, p)| File { index, path: p.iter().map(|s| s.to_string()).collect(), size: 1 })
                .collect(),
            pieces: 1,
            piece_size: 16_384,
            trackers: Vec::new(),
            torrent: Vec::new(),
            peers: Vec::new(),
        };
        let folder = Path::new("downloads");
        assert_eq!(details(&[&["a.mkv"]]).folder_in(folder), folder);
        assert_eq!(details(&[&["Sub", "a.mkv"]]).folder_in(folder), folder.join("TEST show"));
        assert_eq!(details(&[&["a.mkv"], &["b.srt"]]).folder_in(folder), folder.join("TEST show"));
    }

    #[test]
    fn a_magnet_link_names_its_own_peers() {
        let s = Source::from_text_or_bytes(b"magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&x.pe=127.0.0.1:6881".to_vec());
        assert!(matches!(s, Source::Magnet(_)));
        assert_eq!(s.peers(), ["127.0.0.1:6881".parse::<SocketAddr>().unwrap()]);
        assert!(matches!(Source::from_text_or_bytes(b"d8:announce".to_vec()), Source::File(_)));
    }

    /// On Android the engine failed with "error initializing persistent DHT": librqbit kept its DHT in the system's
    /// cache folder, which an Android app doesn't have. The session keeps the DHT in the file it's given, or nowhere,
    /// never librqbit's default. Checked on the options, which opens no socket on any machine.
    #[test]
    fn the_dht_is_kept_where_it_is_told_and_nowhere_else() {
        let dir = PathBuf::from("data");
        let listen = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), 0);
        let kept = |dht_file| session_options(&Config { dht_file, ..Config::new(dir.clone(), 0, None) }, listen);
        let file = kept(Some(dir.join("dht.json"))).dht.unwrap().persistence.unwrap().config_filename;
        assert_eq!(file, Some(dir.join("dht.json")));
        assert!(kept(None).dht.unwrap().persistence.is_none(), "no file: the DHT is kept nowhere");
    }

    /// Every setting the engine gives librqbit, the defaults it leans on included: a new librqbit default fails here.
    #[test]
    fn the_session_gets_the_engines_settings() {
        let v4 = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), 51_000);
        let v6 = SocketAddr::new(std::net::Ipv6Addr::UNSPECIFIED.into(), 51_000);
        let app = Config { upload_limit: Some(1000), ..Config::new(PathBuf::from("data"), 0, Some("socks5://127.0.0.1:9050".into())) };
        let o = session_options(&app, v6);
        assert!(o.dht.is_some() && !o.disable_local_service_discovery, "the app finds peers through the DHT and its network");
        assert!(!o.ipv4_only, "[::] listens on IPv6 too");
        assert!(o.persistence.is_none() && !o.fastresume, "the app's list keeps the torrents, not librqbit");
        let listen = o.listen.unwrap();
        assert!(matches!(listen.mode, ListenerMode::TcpOnly), "uTP is left off");
        assert_eq!(listen.listen_addr, v6);
        assert!(listen.enable_upnp_port_forwarding);
        let connect = o.connect.unwrap();
        assert_eq!(connect.proxy_url.as_deref(), Some("socks5://127.0.0.1:9050"));
        assert!(connect.enable_tcp);
        assert_eq!(o.client_name_and_version, Some(format!("HerbsDownloadManager/{}", crate::version())));
        assert_eq!(o.ratelimits.upload_bps.map(|v| v.get()), Some(1000));
        assert_eq!(o.ratelimits.download_bps, None);

        // The tests' engine: loopback alone, no DHT, so nothing listens beyond loopback.
        let test = Config { listen: v4, upnp: false, dht: false, proxy: None, ..app };
        let o = session_options(&test, v4);
        assert!(o.dht.is_none());
        assert!(o.disable_local_service_discovery, "local peer discovery would bind 0.0.0.0:6771");
        assert!(o.ipv4_only, "an IPv4 address keeps the DHT on 0.0.0.0, not [::]");
        let listen = o.listen.unwrap();
        assert_eq!(listen.listen_addr, v4);
        assert!(!listen.enable_upnp_port_forwarding);
        assert_eq!(o.connect.unwrap().proxy_url, None);
    }

    /// The same, with the engine started. Not on Windows: with the DHT on, librqbit binds its DHT and local peer
    /// discovery sockets to every address (it has no setting for loopback), and Windows' firewall asked dunkelherzmann about
    /// each new build of this test program (2026-12-11, bugs.d/fix-windows-firewall-prompts.md).
    #[test]
    #[cfg_attr(windows, ignore = "listens beyond loopback: Windows' firewall asks about it")]
    fn the_engine_starts_with_the_dht_kept_where_it_is_told() {
        let dir = std::env::temp_dir().join(format!("hdm-dht-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        for dht_file in [Some(dir.join("dht.json")), None] {
            let config = Config {
                listen: SocketAddr::new(Ipv4Addr::LOCALHOST.into(), 0),
                upnp: false,
                dht_file,
                ..Config::new(dir.clone(), 0, None)
            };
            let engine = rt.block_on(Engine::start(config));
            assert!(engine.is_ok(), "{:?}", engine.err());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_a_socks_proxy_is_used_for_peers() {
        assert_eq!(Config::new(PathBuf::new(), 1, Some("http://proxy:8080".into())).proxy, None);
        assert_eq!(Config::new(PathBuf::new(), 1, Some("socks5h://p:1080".into())).proxy.as_deref(), Some("socks5h://p:1080"));
    }

    #[test]
    fn the_piece_map_is_one_part_per_piece_or_runs_of_pieces() {
        assert_eq!(piece_map(3, 400, |i| i != 1), vec![true, false, true]);
        // 10 pieces in 4 parts: runs of 3, the last of 1; a run counts once it has all of its pieces.
        assert_eq!(piece_map(10, 4, |i| i < 3 || i == 4 || i == 9), vec![true, false, false, true]);
        let many = piece_map(3_120, MAP_PARTS, |i| i < 1_204);
        assert!(many.len() <= MAP_PARTS && many.len() > MAP_PARTS / 2, "{}", many.len());
        assert_eq!(many.iter().filter(|b| **b).count(), 1_204 / 3_120usize.div_ceil(MAP_PARTS));
        assert!(piece_map(0, 400, |_| true).is_empty());
    }

    #[test]
    fn the_status_line_reads_like_the_spec() {
        let s = Status {
            state: State::Running,
            have: 0,
            size: 0,
            finished: false,
            down: 0,
            up: 0,
            uploaded: 0,
            peers: 14,
            sending: 3,
            pieces_have: 0,
            pieces: 0,
            piece_map: vec![],
            file_progress: vec![],
        };
        assert!(status_line(&s).ends_with("14 peers (3 sending)"), "{}", status_line(&s));
        let one = Status { peers: 1, sending: 0, ..s.clone() };
        assert!(status_line(&one).ends_with("1 peer (0 sending)"), "{}", status_line(&one));
        // Nothing moving still says so (the phone showed "↓  · ↑ " while sharing, 2026-12-10).
        assert!(status_line(&s).starts_with("↓ 0 B/s · ↑ 0 B/s · "), "{}", status_line(&s));
        // Finished, it only sends: no fading ↓ from the last seconds of its download.
        let sharing = Status { finished: true, down: 2_500_000, up: 180_000, peers: 2, sending: 0, ..s.clone() };
        assert_eq!(status_line(&sharing), "↑ 180 KB/s · 2 peers (0 sending)");
        // No peer at all says so, without "(0 sending)".
        assert!(status_line(&Status { peers: 0, sending: 0, ..s.clone() }).ends_with(" · No peers"));
        // Paused, every figure is 0: no line.
        assert_eq!(status_line(&Status { state: State::Paused, ..s.clone() }), "");
    }

    #[test]
    fn only_peers_sending_something_count_as_sending() {
        let peer = |down| Peer { address: String::new(), client: None, down, up: 500 };
        assert_eq!(sending(&[]), 0);
        assert_eq!(sending(&[peer(0), peer(1), peer(0), peer(70_000)]), 2);
        assert_eq!(sending(&[peer(0)]), 0);
    }

    #[test]
    fn without_librqbits_map_the_pieces_held_come_from_the_bytes() {
        // librqbit's map, when it gives one, decides, finished or not.
        assert_eq!(pieces_held(Some(7), true, 0, 16_384, 31), 7);
        assert_eq!(pieces_held(Some(7), false, 31 * 16_384, 16_384, 31), 7);
        // No map: finished means every piece.
        assert_eq!(pieces_held(None, true, 0, 16_384, 31), 31);
        // Not finished: whole pieces of the bytes so far (2.5 pieces is 2), never more than the torrent has.
        assert_eq!(pieces_held(None, false, 40_960, 16_384, 31), 2);
        assert_eq!(pieces_held(None, false, 16_384, 16_384, 31), 1);
        assert_eq!(pieces_held(None, false, 40 * 16_384, 16_384, 31), 31);
        // A piece size of 0 (no details yet) counts bytes, not a division by zero.
        assert_eq!(pieces_held(None, false, 5, 0, 31), 5);
    }
}
