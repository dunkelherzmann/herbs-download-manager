//! Torrents in the download list (Part I §19): a magnet link or a `.torrent` file is a download like any other, run
//! on the one torrent engine (`crate::torrent`) instead of `transfer`. Its `.torrent` file is kept in
//! `state/<id>.torrent`, so it's added again after a restart without asking anyone; its handle in the engine stays
//! while it's paused or sharing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{Entry, Manager, Running, Status};
use crate::torrent::{Adding, Config, DETAILS_WAIT, Details, Engine, Source, State, Torrent, sharing_done};
use crate::transfer::Outcome;

/// What the list keeps of a torrent (`Entry::torrent`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TorrentEntry {
    /// The info hash, once its details are known.
    pub hash: Option<String>,
    /// The files it downloads, by index; `None` is all of them.
    pub chosen: Option<Vec<usize>>,
    /// Bytes sent to others in earlier runs.
    pub uploaded: u64,
    /// The files on the disk are its own: true once it was first added (or added to share files you have).
    pub existing: bool,
    /// Its files were on the disk before it was added (added to share them): Restart sends them to the Trash.
    pub theirs: bool,
}

/// A torrent to add with its details known (New Download for a torrent).
#[derive(Clone, Debug)]
pub struct NewTorrent {
    pub details: Details,
    pub folder: PathBuf,
    /// The files to download; `None` is all of them.
    pub chosen: Option<Vec<usize>>,
    pub start: bool,
    /// The files are already on the disk and are its own (sharing files you have).
    pub existing: bool,
}

/// One file of a torrent, for its window.
#[derive(Clone, Debug, PartialEq)]
pub struct TorrentFile {
    pub index: usize,
    /// Its path in the torrent, "Sub/b.bin".
    pub path: String,
    pub size: u64,
    pub have: u64,
    pub chosen: bool,
}

/// A torrent as its window shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct TorrentView {
    pub hash: String,
    pub files: Vec<TorrentFile>,
    pub pieces_have: u32,
    pub pieces: u32,
    /// Which parts of the torrent it has, in order, for the Download window's bar (`torrent::piece_map`); every part
    /// once it's finished, and empty while an unfinished one isn't in the engine.
    pub piece_map: Vec<bool>,
    /// Bytes sent to others over every run.
    pub uploaded: u64,
    /// Uploaded over the chosen files' size.
    pub ratio: f64,
    /// "↓ 2.1 MB/s · ↑ 180 KB/s · 14 peers (3 sending)", empty while it isn't in the engine.
    pub line: String,
    pub peers: Vec<crate::torrent::Peer>,
    pub trackers: Vec<String>,
    /// Finished and still sending to others.
    pub sharing: bool,
}

/// One torrent in the engine.
struct Run {
    torrent: Torrent,
    /// What the earlier handles sent (a check again starts the count anew), with earlier runs'.
    base: u64,
    last: Option<crate::torrent::Status>,
    sharing: bool,
}

/// The engine, started the first time a torrent runs, and the torrents in it.
#[derive(Default)]
pub(super) struct Torrents {
    engine: OnceLock<Arc<Engine>>,
    starting: tokio::sync::Mutex<()>,
    /// Tests: listen on 127.0.0.1 only, no DHT or UPnP.
    local_only: AtomicBool,
    runs: Mutex<HashMap<u64, Run>>,
    /// Details read by `torrent_details`, by hash, for the add that follows.
    details: Mutex<HashMap<String, Details>>,
}

/// Whether a link is a torrent: a magnet link, or a link or file ending in `.torrent`.
pub fn is_torrent_link(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    if lower.starts_with("magnet:") {
        return true;
    }
    let path = reqwest::Url::parse(url).map(|u| u.path().to_ascii_lowercase()).unwrap_or(lower);
    path.ends_with(".torrent")
}

/// A magnet link's name (`dn`) or info hash (`xt=urn:btih:`).
pub(super) fn magnet_part(url: &str, key: &str) -> Option<String> {
    let u = reqwest::Url::parse(url).ok().filter(|u| u.scheme() == "magnet")?;
    let found = u.query_pairs().find(|(k, _)| k == key).map(|(_, v)| v.into_owned())?;
    match key {
        "xt" => found.strip_prefix("urn:btih:").map(|h| base32_to_hex(h).unwrap_or_else(|| h.to_ascii_lowercase())),
        _ => Some(found),
    }
}

/// An info hash in base32 (32 characters, as some magnet links give it) in hex, as the list compares hashes.
fn base32_to_hex(hash: &str) -> Option<String> {
    if hash.len() != 32 {
        return None;
    }
    let (mut bits, mut have, mut hex) = (0u64, 0u32, String::with_capacity(40));
    for c in hash.bytes() {
        let v = match c.to_ascii_uppercase() {
            c @ b'A'..=b'Z' => c - b'A',
            c @ b'2'..=b'7' => c - b'2' + 26,
            _ => return None,
        };
        bits = (bits << 5) | u64::from(v);
        have += 5;
        if have >= 8 {
            have -= 8;
            hex.push_str(&format!("{:02x}", (bits >> have) & 0xff));
        }
    }
    Some(hex)
}

/// Where the engine is given a torrent's files: its own folder when it has one, else the download's folder.
fn into_of(details: &Details, folder: &Path, dest: Option<&Path>) -> PathBuf {
    match dest {
        Some(dest) if details.folder_in(folder) != folder => dest.to_path_buf(),
        _ => details.folder_in(folder),
    }
}

/// What the row shows as the download's file: the torrent's folder, or its one file.
fn dest_of(details: &Details, into: &Path) -> PathBuf {
    match details.files.as_slice() {
        [one] if one.path.len() == 1 && details.folder_in(into) == into => into.join(&one.path[0]),
        _ => into.to_path_buf(),
    }
}

fn all(details: &Details) -> Vec<usize> {
    details.files.iter().map(|f| f.index).collect()
}

impl Manager {
    /// Tests: the engine listens on 127.0.0.1 only, with no DHT or UPnP. Call it before any torrent runs.
    pub fn torrents_local_only(&self) {
        self.inner.torrents.local_only.store(true, Ordering::SeqCst);
    }

    fn torrent_file(&self, id: u64) -> PathBuf {
        self.inner.dir.join("state").join(format!("{id}.torrent"))
    }

    /// Runs `work` on the Manager's runtime and waits for it, up to 10 s, from code that isn't async.
    fn wait_on<T: Send + 'static>(&self, work: impl std::future::Future<Output = T> + Send + 'static) -> Option<T> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.handle.spawn(async move {
            let _ = tx.send(work.await);
        });
        rx.recv_timeout(Duration::from_secs(10)).ok()
    }

    async fn engine(&self) -> Result<Arc<Engine>, String> {
        let t = &self.inner.torrents;
        let _one = t.starting.lock().await;
        if let Some(e) = t.engine.get() {
            return Ok(e.clone());
        }
        let config = {
            let mut s = self.inner.settings.lock().unwrap();
            let had = s.torrents.port;
            let port = s.torrents.port();
            if had.is_none() {
                let _ = s.save(&self.inner.dir);
            }
            let mut config = if t.local_only.load(Ordering::SeqCst) {
                Config {
                    listen: std::net::SocketAddr::new(std::net::Ipv4Addr::LOCALHOST.into(), 0),
                    upnp: false,
                    dht: false,
                    ..Config::new(self.inner.dir.clone(), 0, None)
                }
            } else {
                let proxy = crate::http::proxy_resolver()
                    .and_then(|r| reqwest::Url::parse("https://example.com/").ok().and_then(|u| r(&u)));
                Config::new(self.inner.dir.clone(), port, proxy)
            };
            // The DHT's state in the app's own data folder, never the system's cache (none on Android).
            if config.dht {
                config.dht_file = Some(self.inner.dir.join("torrent-dht.json"));
            }
            config.download_limit = s.speed_limit;
            config.upload_limit = s.torrents.upload_limit;
            config
        };
        let engine = Arc::new(Engine::start(config).await?);
        let _ = t.engine.set(engine.clone());
        Ok(engine)
    }

    /// Reads a torrent's details: from a `.torrent` file (a path or a link), or from a peer for a magnet link.
    async fn fetch_details(&self, link: &str) -> Result<Details, String> {
        let link = link.trim();
        if link.to_ascii_lowercase().starts_with("magnet:") {
            let engine = self.engine().await?;
            return engine.details(&Source::Magnet(link.to_string()), DETAILS_WAIT).await;
        }
        let bytes = match reqwest::Url::parse(link) {
            Ok(u) if u.scheme() == "http" || u.scheme() == "https" => {
                let response = self.client.get(u).send().await.map_err(|e| e.to_string())?;
                let response = response.error_for_status().map_err(|e| e.to_string())?;
                response.bytes().await.map_err(|e| e.to_string())?.to_vec()
            }
            Ok(u) if u.scheme() == "file" => {
                let path = u.to_file_path().map_err(|_| crate::language::text("torrent.damaged"))?;
                std::fs::read(path).map_err(|e| e.to_string())?
            }
            _ => std::fs::read(link).map_err(|e| e.to_string())?,
        };
        Details::from_file(&bytes)
    }

    /// New Download for a torrent: its name, files and size (a magnet link waits for a peer, up to a minute).
    pub fn torrent_details(&self, link: &str) -> Result<Details, String> {
        let this = Manager { _runtime: None, ..self.clone() };
        let link = link.to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.handle.spawn(async move {
            let _ = tx.send(this.fetch_details(&link).await);
        });
        let details = rx.recv_timeout(DETAILS_WAIT + Duration::from_secs(30)).map_err(|_| crate::language::text("torrent.noDetails"))??;
        self.inner.torrents.details.lock().unwrap().insert(details.hash.clone(), details.clone());
        Ok(details)
    }

    /// Details `torrent_details` read, by hash.
    pub fn torrent_details_read(&self, hash: &str) -> Option<Details> {
        self.inner.torrents.details.lock().unwrap().get(hash).cloned()
    }

    /// Adds a torrent whose details are known, with the files chosen. Returns its id.
    pub fn add_torrent(&self, new: NewTorrent) -> u64 {
        let d = &new.details;
        let url = format!("magnet:?xt=urn:btih:{}&dn={}", d.hash, urlencoding_name(&d.name));
        let into = d.folder_in(&new.folder);
        let id = self.add(super::NewDownload {
            url,
            mirrors: Vec::new(),
            folder: new.folder.clone(),
            name: Some(d.name.clone()),
            connections: 1,
            connections_per_server: 1,
            retries: 0,
            start: false,
            size: Some(new.chosen.as_ref().map_or(d.size(), |c| d.files.iter().filter(|f| c.contains(&f.index)).map(|f| f.size).sum())),
            early: None,
            stream: false,
            choice: None,
            dress: None,
            zip: None,
            stays: false,
        });
        let _ = std::fs::write(self.torrent_file(id), &d.torrent);
        self.edit_entry(id, |e| {
            e.dest = Some(dest_of(d, &into));
            e.torrent = Some(TorrentEntry {
                hash: Some(d.hash.clone()),
                chosen: new.chosen.clone(),
                uploaded: 0,
                existing: new.existing,
                theirs: new.existing,
            });
        });
        self.inner.torrents.details.lock().unwrap().insert(d.hash.clone(), d.clone());
        if new.start {
            self.resume(&[id]);
        }
        id
    }

    pub(super) fn edit_entry(&self, id: u64, change: impl FnOnce(&mut super::Entry)) {
        {
            let mut slots = self.inner.slots.lock().unwrap();
            let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id) else { return };
            change(&mut slot.entry);
        }
        self.save();
    }

    /// The details kept for a download: its `.torrent` file when its hash is the entry's (ids are reused).
    fn stored_details(&self, id: u64, hash: Option<&str>) -> Option<Details> {
        let hash = hash?;
        if let Some(d) = self.inner.torrents.details.lock().unwrap().get(hash) {
            return Some(d.clone());
        }
        // Kept once read: the list asks for a torrent's files on every frame.
        let d = Details::from_file(&std::fs::read(self.torrent_file(id)).ok()?).ok()?;
        (d.hash == hash).then(|| {
            self.inner.torrents.details.lock().unwrap().insert(d.hash.clone(), d.clone());
            d
        })
    }

    /// Runs a torrent download until it finishes, fails or is paused (`start`).
    pub(super) async fn run_torrent(&self, id: u64, running: Arc<Running>) -> Outcome {
        let stop = running.control.begin();
        if let Some(out) = crate::transfer::stop_outcome(&stop) {
            return out;
        }
        let engine = match self.engine().await {
            Ok(e) => e,
            Err(e) => return Outcome::Failed(e),
        };
        let Some(entry) = self.inner.slots.lock().unwrap().iter().find(|s| s.entry.id == id).map(|s| s.entry.clone()) else {
            return Outcome::Failed(crate::language::text("error.stopped"));
        };
        let mut te = entry.torrent.clone().unwrap_or_default();
        // Still in the engine (paused): carries on there.
        let held = self.inner.torrents.runs.lock().unwrap().get(&id).map(|r| r.torrent.clone());
        let mut torrent = match held {
            Some(mut t) => {
                match engine.resume(&mut t).await {
                    // Taken out but not added back, it's dropped: the next start adds it from its `.torrent` file.
                    Err(e) => {
                        self.drop_torrent(id, false).await;
                        return Outcome::Failed(e);
                    }
                    // Checked again, the engine counts what it sends anew.
                    Ok(true) => self.adopt(id, t.clone()),
                    Ok(false) => {}
                }
                t
            }
            None => {
                let details = match self.stored_details(id, te.hash.as_deref()) {
                    // Peers the magnet link names are asked again (a `.torrent` file read back holds none).
                    Some(mut d) => {
                        for p in Source::Magnet(entry.url.clone()).peers() {
                            if !d.peers.contains(&p) {
                                d.peers.push(p);
                            }
                        }
                        d
                    }
                    None => {
                        tokio::select! {
                            d = self.fetch_details(&entry.url) => match d {
                                Ok(d) => d,
                                Err(e) => return Outcome::Failed(e),
                            },
                            _ = async { let mut rx = stop.clone(); let _ = rx.wait_for(|v| *v != 0).await; } => {
                                return crate::transfer::stop_outcome(&stop).unwrap_or(Outcome::Paused);
                            }
                        }
                    }
                };
                let _ = std::fs::write(self.torrent_file(id), &details.torrent);
                self.inner.torrents.details.lock().unwrap().insert(details.hash.clone(), details.clone());
                let into = into_of(&details, &entry.folder, entry.dest.as_deref().filter(|_| te.existing));
                te.hash = Some(details.hash.clone());
                // Only what the run owns is written back: files chosen while it waited for the details hold.
                let chosen = {
                    let mut slots = self.inner.slots.lock().unwrap();
                    let now = slots.iter_mut().find(|s| s.entry.id == id).map(|slot| {
                        let e = &mut slot.entry;
                        let t = e.torrent.get_or_insert_with(Default::default);
                        t.hash = te.hash.clone();
                        te.chosen = t.chosen.clone();
                        let chosen = te.chosen.clone().unwrap_or_else(|| all(&details));
                        e.name = Some(details.name.clone());
                        e.dest = Some(dest_of(&details, &into));
                        e.size = Some(details.files.iter().filter(|f| chosen.contains(&f.index)).map(|f| f.size).sum());
                        chosen
                    });
                    now.unwrap_or_else(|| te.chosen.clone().unwrap_or_else(|| all(&details)))
                };
                let size: u64 = details.files.iter().filter(|f| chosen.contains(&f.index)).map(|f| f.size).sum();
                running.progress.size.store(size, Ordering::SeqCst);
                *running.progress.name.lock().unwrap() = Some(details.name.clone());
                let adding = if te.existing { Adding::Existing } else { Adding::New };
                let torrent = match engine.add(&details, &into, &chosen, adding, false, entry.speed_limit).await {
                    Ok(t) => t,
                    Err(e) => return Outcome::Failed(e),
                };
                te.existing = true;
                self.edit_entry(id, |e| {
                    if let Some(t) = e.torrent.as_mut() {
                        t.existing = true;
                    }
                });
                let run = Run { torrent: torrent.clone(), base: te.uploaded, last: None, sharing: false };
                self.inner.torrents.runs.lock().unwrap().insert(id, run);
                // Files chosen while the engine added it reached only the list: they're given to the engine now.
                let later = self.inner.slots.lock().unwrap().iter().find(|s| s.entry.id == id).and_then(|s| s.entry.torrent.as_ref()?.chosen.clone());
                match later.filter(|c| *c != chosen) {
                    Some(later) => {
                        // The one in the engine now: a choice just after the insert can have put a new one in place.
                        let mut t = self.inner.torrents.runs.lock().unwrap().get(&id).map_or_else(|| torrent.clone(), |r| r.torrent.clone());
                        match engine.choose(&mut t, &later).await {
                            Ok(_) => {
                                if let Some(run) = self.inner.torrents.runs.lock().unwrap().get_mut(&id) {
                                    run.torrent = t.clone();
                                }
                                t
                            }
                            Err(e) => {
                                self.drop_torrent(id, false).await;
                                return Outcome::Failed(e);
                            }
                        }
                    }
                    None => torrent,
                }
            }
        };
        loop {
            // Choosing files can check it again, which puts a new torrent in the engine in place of this one.
            if let Some(now) = self.inner.torrents.runs.lock().unwrap().get(&id).map(|r| r.torrent.clone()) {
                torrent = now;
            }
            // The change that put it there hands it over, unless it gave up waiting (`wait_on`): taken from the old one.
            if let Some(new) = torrent.successor() {
                self.adopt(id, new.clone());
                torrent = new;
            }
            // One being added anew by a limit or a file choice (the new one isn't here yet) has no counts to read: the
            // last ones stay, what it sent too, until the new one is read.
            if !torrent.replaced() {
                let status = engine.status(&torrent);
                let p = &running.progress;
                p.size.store(status.size, Ordering::SeqCst);
                p.downloaded.store(status.have, Ordering::SeqCst);
                p.active.store(status.sending as usize, Ordering::SeqCst);
                p.peak.fetch_max(status.sending as usize, Ordering::SeqCst);
                p.allowed.store(status.peers as usize, Ordering::SeqCst);
                if let Some(run) = self.inner.torrents.runs.lock().unwrap().get_mut(&id) {
                    run.last = Some(status.clone());
                }
                if let State::Failed(reason) = &status.state {
                    self.drop_torrent(id, false).await;
                    return Outcome::Failed(if reason.is_empty() { crate::language::text("torrent.damaged") } else { reason.clone() });
                }
                if status.finished {
                    let dest = self.inner.slots.lock().unwrap().iter().find(|s| s.entry.id == id).and_then(|s| s.entry.dest.clone());
                    self.share(id, &engine, &torrent).await;
                    return Outcome::Finished(dest.unwrap_or_default());
                }
            }
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(250)) => {}
                _ = async { let mut rx = stop.clone(); let _ = rx.wait_for(|v| *v != 0).await; } => {
                    let out = crate::transfer::stop_outcome(&stop).unwrap_or(Outcome::Paused);
                    match out {
                        Outcome::Paused => {
                            // The torrent in the engine now: a file choice or a limit during the sleep can have put
                            // a new one in place of the one read before it.
                            if let Some(now) = self.inner.torrents.runs.lock().unwrap().get(&id).map(|r| r.torrent.clone()) {
                                torrent = now;
                            }
                            let _ = engine.pause(&torrent).await;
                            self.record_uploaded(id);
                        }
                        _ => self.drop_torrent(id, false).await,
                    }
                    return out;
                }
            }
        }
    }

    /// S25 once it has every chosen file: stops now, or shares on in the background until it has sent enough.
    async fn share(&self, id: u64, engine: &Arc<Engine>, torrent: &Torrent) {
        let after = self.inner.settings.lock().unwrap().torrents.after_finish;
        let uploaded = self.torrent_uploaded(id);
        if sharing_done(after, uploaded, torrent.size()) {
            self.drop_torrent(id, false).await;
            return;
        }
        if let Some(run) = self.inner.torrents.runs.lock().unwrap().get_mut(&id) {
            run.sharing = true;
        }
        let this = Manager { _runtime: None, ..self.clone() };
        let engine = engine.clone();
        self.handle.spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                // Its torrent as it is now: choosing files can have put a new one in the engine.
                let Some(torrent) = this.inner.torrents.runs.lock().unwrap().get(&id).filter(|r| r.sharing).map(|r| r.torrent.clone()) else {
                    break;
                };
                // (One added anew, as in `run_torrent`; one not added yet has no counts.)
                let torrent = match torrent.successor() {
                    Some(new) => {
                        this.adopt(id, new.clone());
                        new
                    }
                    None => torrent,
                };
                if torrent.replaced() {
                    continue;
                }
                let status = engine.status(&torrent);
                if let Some(run) = this.inner.torrents.runs.lock().unwrap().get_mut(&id) {
                    run.last = Some(status);
                }
                let after = this.inner.settings.lock().unwrap().torrents.after_finish;
                if engine.stop_sharing_if_done(&torrent, after, this.torrent_uploaded(id)).await {
                    this.drop_torrent(id, false).await;
                    break;
                }
            }
        });
    }

    /// Bytes it sent over every run.
    fn torrent_uploaded(&self, id: u64) -> u64 {
        // The list's lock is never taken while the runs' is held (`rows` takes them the other way round).
        let held = self.inner.torrents.runs.lock().unwrap().get(&id).map(|run| run.base + run.last.as_ref().map_or(0, |s| s.uploaded));
        held.unwrap_or_else(|| {
            self.inner.slots.lock().unwrap().iter().find(|s| s.entry.id == id).and_then(|s| s.entry.torrent.as_ref()).map_or(0, |t| t.uploaded)
        })
    }

    /// Keeps what it sent in the list.
    fn record_uploaded(&self, id: u64) {
        let total = self.torrent_uploaded(id);
        let mut slots = self.inner.slots.lock().unwrap();
        if let Some(t) = slots.iter_mut().find(|s| s.entry.id == id).and_then(|s| s.entry.torrent.as_mut()) {
            t.uploaded = total;
        }
    }

    /// Takes a torrent out of the engine, recording what it sent; its files go too when `delete_files`.
    pub(super) async fn drop_torrent(&self, id: u64, delete_files: bool) {
        if let Some(run) = self.inner.torrents.runs.lock().unwrap().get_mut(&id) {
            run.last = self.inner.torrents.engine.get().map(|e| e.status(&run.torrent));
        }
        self.record_uploaded(id);
        let run = self.inner.torrents.runs.lock().unwrap().remove(&id);
        if let (Some(run), Some(engine)) = (run, self.inner.torrents.engine.get()) {
            let _ = engine.remove(run.torrent, delete_files).await;
        }
        self.save();
    }

    /// `drop_torrent` from code that isn't async (Delete, Restart).
    pub(super) fn drop_torrent_now(&self, id: u64, delete_files: bool) {
        if !self.inner.torrents.runs.lock().unwrap().contains_key(&id) {
            return;
        }
        let this = Manager { _runtime: None, ..self.clone() };
        self.wait_on(async move { this.drop_torrent(id, delete_files).await });
    }

    /// Restart: its files and the parts kept for files not chosen go, and it's added anew. Files that were his before it
    /// was added go to the Trash, never deleted for good.
    pub(super) fn discard_torrent(&self, id: u64) {
        let Some(entry) = self.inner.slots.lock().unwrap().iter().find(|s| s.entry.id == id).map(|s| s.entry.clone()) else {
            return;
        };
        let theirs = entry.torrent.as_ref().is_some_and(|t| t.theirs);
        self.drop_torrent_now(id, !theirs);
        for f in self.torrent_files(&entry).into_iter().filter(|f| f.exists()) {
            let _ = if theirs {
                self.trash(&f)
            } else if f.is_dir() {
                std::fs::remove_dir_all(&f)
            } else {
                std::fs::remove_file(&f)
            };
        }
        let _ = std::fs::remove_dir(entry.folder.join(crate::torrent::PARTS));
        self.edit_entry(id, |e| {
            e.dest = None;
            if let Some(t) = e.torrent.as_mut() {
                t.existing = false;
                t.theirs = false;
                t.uploaded = 0;
            }
        });
    }

    /// A torrent's own files on the disk: its folder, or in a folder shared with other downloads its files and the
    /// parts kept of its files not chosen (other torrents can keep parts there too).
    pub(super) fn torrent_files(&self, entry: &Entry) -> Vec<PathBuf> {
        let Some(dest) = entry.dest.clone() else { return Vec::new() };
        if dest != entry.folder {
            return vec![dest];
        }
        let hash = entry.torrent.as_ref().and_then(|t| t.hash.clone());
        let Some(details) = self.stored_details(entry.id, hash.as_deref()) else { return Vec::new() };
        let parts = entry.folder.join(crate::torrent::PARTS);
        details
            .files
            .iter()
            .flat_map(|f| [f.path.iter().fold(entry.folder.clone(), |p, s| p.join(s)), parts.join(f.index.to_string())])
            .collect()
    }

    /// Quitting: what each torrent sent is kept, and the engine stops.
    pub(super) fn stop_torrents(&self) {
        let ids: Vec<u64> = self.inner.torrents.runs.lock().unwrap().keys().copied().collect();
        for id in ids {
            if let Some(run) = self.inner.torrents.runs.lock().unwrap().get_mut(&id) {
                run.last = self.inner.torrents.engine.get().map(|e| e.status(&run.torrent));
            }
            self.record_uploaded(id);
        }
        self.inner.torrents.runs.lock().unwrap().clear();
        if let Some(engine) = self.inner.torrents.engine.get().cloned() {
            self.wait_on(async move { engine.stop().await });
        }
    }

    /// S5 and S26 changed.
    pub(super) fn torrent_limits(&self, download: Option<u64>, upload: Option<u64>) {
        if let Some(engine) = self.inner.torrents.engine.get() {
            engine.set_limits(download, upload);
        }
    }

    /// Which files a torrent downloads, also while it runs. A finished one given more files downloads again.
    /// A running torrent's own download limit, at once (`Engine::set_limit`); a torrent not running takes it as it
    /// starts. Called by `set_speed_limit`, which has saved it.
    pub(crate) fn set_torrent_limit(&self, id: u64, limit: Option<u64>) {
        let held = self.inner.torrents.runs.lock().unwrap().get(&id).map(|run| run.torrent.clone());
        let (Some(mut torrent), Some(engine)) = (held, self.inner.torrents.engine.get().cloned()) else { return };
        let done = self.wait_on(async move {
            let r = engine.set_limit(&mut torrent, limit).await;
            (r, torrent)
        });
        if let Some((Ok(_), torrent)) = done {
            self.adopt(id, torrent);
        }
    }

    /// Puts a torrent's copy after a change in the list's run. One added anew counts what it sends from nothing
    /// again, so what the old one sent is kept, once: the run loop may have taken the new one already.
    fn adopt(&self, id: u64, torrent: Torrent) {
        // The newest: another change can have put one in its place already, and the run loop taken that one.
        let torrent = torrent.successor().unwrap_or(torrent);
        if let Some(run) = self.inner.torrents.runs.lock().unwrap().get_mut(&id) {
            if !run.torrent.same(&torrent) {
                run.base += run.last.take().map_or(0, |s| s.uploaded);
            }
            run.torrent = torrent;
        }
    }

    pub fn choose_torrent_files(&self, id: u64, chosen: &[usize]) -> Result<(), String> {
        let mut chosen = chosen.to_vec();
        chosen.sort_unstable();
        chosen.dedup();
        let Some(entry) = self.inner.slots.lock().unwrap().iter().find(|s| s.entry.id == id).map(|s| s.entry.clone()) else {
            return Ok(());
        };
        let Some(te) = entry.torrent.clone() else { return Ok(()) };
        let Some(details) = self.stored_details(id, te.hash.as_deref()) else {
            // Its details aren't known yet: kept for when they are.
            self.edit_entry(id, |e| e.torrent.as_mut().unwrap().chosen = Some(chosen));
            return Ok(());
        };
        let before = te.chosen.clone().unwrap_or_else(|| all(&details));
        let more = chosen.iter().any(|i| !before.contains(i));
        let size: u64 = details.files.iter().filter(|f| chosen.contains(&f.index)).map(|f| f.size).sum();
        let held = {
            let mut runs = self.inner.torrents.runs.lock().unwrap();
            runs.get_mut(&id).map(|run| {
                // A finished one given more files downloads them: it shares again once it has them.
                if more {
                    run.sharing = false;
                }
                run.torrent.clone()
            })
        };
        if let (Some(mut torrent), Some(engine)) = (held, self.inner.torrents.engine.get().cloned()) {
            let set = chosen.clone();
            let done = self.wait_on(async move {
                let r = engine.choose(&mut torrent, &set).await;
                (r, torrent)
            });
            match done {
                Some((Ok(_), torrent)) => self.adopt(id, torrent),
                Some((Err(e), _)) => return Err(e),
                None => return Err(crate::language::text("error.stopped")),
            }
        }
        let mut again = false;
        self.edit_entry(id, |e| {
            e.torrent.as_mut().unwrap().chosen = Some(chosen);
            e.size = Some(size);
            if more && e.status == Status::Finished {
                e.status = Status::Paused;
                e.finished = None;
                again = true;
            }
        });
        // Files added to a finished torrent are asked for now: it downloads them at once.
        if again {
            self.resume(&[id]);
        }
        self.pump();
        Ok(())
    }

    /// Whether a finished torrent is sending to others now.
    pub(super) fn is_sharing(&self, id: u64) -> bool {
        self.inner.torrents.runs.lock().unwrap().get(&id).is_some_and(|r| r.sharing)
    }

    /// Stops sharing a finished torrent.
    pub fn stop_sharing(&self, id: u64) {
        let sharing = self.inner.torrents.runs.lock().unwrap().get(&id).is_some_and(|r| r.sharing);
        if sharing {
            self.drop_torrent_now(id, false);
        }
    }

    /// A torrent as its window shows it; `None` for other downloads, or before its details are known.
    pub fn torrent(&self, id: u64) -> Option<TorrentView> {
        let (te, finished) = {
            let slots = self.inner.slots.lock().unwrap();
            let e = &slots.iter().find(|s| s.entry.id == id)?.entry;
            (e.torrent.clone()?, e.status == Status::Finished)
        };
        let details = self.stored_details(id, te.hash.as_deref())?;
        let runs = self.inner.torrents.runs.lock().unwrap();
        let run = runs.get(&id);
        let engine = self.inner.torrents.engine.get();
        let status = match (run, engine) {
            (Some(run), Some(e)) => Some(e.status(&run.torrent)),
            _ => None,
        };
        // A set: a torrent of thousands of files is asked for on every frame.
        let chosen: std::collections::HashSet<usize> = te.chosen.clone().unwrap_or_else(|| all(&details)).into_iter().collect();
        let files = details
            .files
            .iter()
            .map(|f| {
                let is_chosen = chosen.contains(&f.index);
                let have = match &status {
                    Some(s) => s.file_progress.get(f.index).copied().unwrap_or(0).min(f.size),
                    None if finished && is_chosen => f.size,
                    None => 0,
                };
                TorrentFile { index: f.index, path: f.path.join("/"), size: f.size, have, chosen: is_chosen }
            })
            .collect();
        let size: u64 = details.files.iter().filter(|f| chosen.contains(&f.index)).map(|f| f.size).sum();
        let uploaded = run.map_or(te.uploaded, |r| r.base) + status.as_ref().map_or(0, |s| s.uploaded);
        Some(TorrentView {
            hash: details.hash.clone(),
            files,
            pieces_have: status.as_ref().map_or(if finished { details.pieces } else { 0 }, |s| s.pieces_have),
            pieces: details.pieces,
            piece_map: match &status {
                Some(s) => s.piece_map.clone(),
                None if finished => crate::torrent::piece_map(details.pieces as usize, crate::torrent::MAP_PARTS, |_| true),
                None => Vec::new(),
            },
            uploaded,
            ratio: if size > 0 { uploaded as f64 / size as f64 } else { 0.0 },
            line: status.as_ref().map(crate::torrent::status_line).unwrap_or_default(),
            peers: match (run, engine) {
                (Some(run), Some(e)) => e.peers(&run.torrent),
                _ => Vec::new(),
            },
            trackers: details.trackers.clone(),
            sharing: run.is_some_and(|r| r.sharing),
        })
    }

    /// A torrent's row: peers in the Connections column, nothing in Mirrors, and "Sharing" while it shares.
    pub(super) fn torrent_row(&self, row: &mut super::Row, te: &TorrentEntry) {
        let runs = self.inner.torrents.runs.lock().unwrap();
        let run = runs.get(&row.id);
        row.mirrors_text = String::new();
        row.mirrors_sort = 0;
        if let Some(s) = run.and_then(|r| r.last.as_ref()) {
            row.connections_text =
                crate::torrent::peers_text(s.peers, s.sending);
            row.connections_sort = s.peers;
        } else if row.status != Status::Downloading && row.status != Status::Connecting {
            row.connections_text = String::new();
        }
        if row.status != Status::Finished {
            return;
        }
        match run {
            Some(r) if r.sharing => {
                let up = r.last.as_ref().map_or(0, |s| s.up);
                row.status_text = crate::language::text_with("torrent.sharing", &[("speed", &crate::torrent::speed(up))]);
                row.speed = 0;
            }
            _ if te.uploaded > 0 => {
                let size = row.size.unwrap_or(0).max(1);
                let ratio = format!("{:.1}", te.uploaded as f64 / size as f64).replace('.', &crate::language::text("number.decimal"));
                row.status_text = crate::language::text_with("torrent.shared", &[("ratio", &ratio)]);
            }
            _ => {}
        }
    }

    /// Whether a torrent with this hash is in the list already.
    pub(super) fn torrent_listed(&self, hash: &str) -> Option<u64> {
        let slots = self.inner.slots.lock().unwrap();
        slots
            .iter()
            .find(|s| {
                s.entry.torrent.as_ref().and_then(|t| t.hash.as_deref()) == Some(hash)
                    || magnet_part(&s.entry.url, "xt").as_deref() == Some(hash)
            })
            .map(|s| s.entry.id)
    }
}

/// A torrent's name in a magnet link.
fn urlencoding_name(name: &str) -> String {
    reqwest::Url::parse_with_params("magnet:?", &[("dn", name)])
        .ok()
        .and_then(|u| u.query().map(|q| q.trim_start_matches("dn=").to_string()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_torrent_with_a_folder_goes_in_it_and_one_file_alone_beside_the_others() {
        let folder = Path::new("/Downloads");
        let mine = Path::new("/Elsewhere/Mine");
        let many = Details::from_file(&std::fs::read(crate::test_crate_dir().join("tests/fixtures/torrent/test.torrent")).unwrap()).unwrap();
        let mut one = b"d4:infod6:lengthi5e4:name5:a.txt12:piece lengthi16384e6:pieces20:".to_vec();
        one.extend([0u8; 20]);
        one.extend(b"ee");
        let one = Details::from_file(&one).unwrap();
        assert_eq!(into_of(&many, folder, None), folder.join("TEST torrent"));
        assert_eq!(into_of(&many, folder, Some(mine)), mine);
        assert_eq!(dest_of(&many, &folder.join("TEST torrent")), folder.join("TEST torrent"));
        assert_eq!(into_of(&one, folder, Some(mine)), folder);
        assert_eq!(dest_of(&one, folder), folder.join("a.txt"));
    }

    #[test]
    fn torrent_links_are_told_apart() {
        assert!(is_torrent_link("magnet:?xt=urn:btih:cc35ab29073482c16e55c3d3d13ee20e0b1d3e72"));
        assert!(is_torrent_link("https://example.com/files/ubuntu.torrent?x=1"));
        assert!(is_torrent_link("/Users/me/Downloads/Ubuntu.TORRENT"));
        assert!(!is_torrent_link("https://example.com/torrent/page.html"));
        assert_eq!(
            magnet_part("magnet:?xt=urn:btih:CC35AB29073482C16E55C3D3D13EE20E0B1D3E72&dn=TEST%20torrent", "xt").as_deref(),
            Some("cc35ab29073482c16e55c3d3d13ee20e0b1d3e72")
        );
        assert_eq!(magnet_part("magnet:?xt=urn:btih:aa&dn=TEST%20torrent", "dn").as_deref(), Some("TEST torrent"));
        // A base32 hash (32 characters) is the same torrent as its hex one.
        assert_eq!(
            magnet_part("magnet:?xt=urn:btih:ZQ22WKIHGSBMC3SVYPJ5CPXCBYFR2PTS&dn=TEST%20torrent", "xt").as_deref(),
            Some("cc35ab29073482c16e55c3d3d13ee20e0b1d3e72")
        );
        assert_eq!(magnet_part("magnet:?xt=urn:btih:zq22wkihgsbmc3svypj5cpxcbyfr2pts", "xt").as_deref(), Some("cc35ab29073482c16e55c3d3d13ee20e0b1d3e72"));
    }
}
