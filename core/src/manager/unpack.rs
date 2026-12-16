//! Unpacking finished downloads (SPECIFICATION.md Part I §20): S27 starts it when an archive finishes, Unpack starts
//! it by hand whatever S27 is; the row's texts, the password asks and S28.
//!
//! The work itself is `crate::unpack`; this keeps where each download's unpacking stands, runs it on a thread of its
//! own and says it on the row.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::{Entry, Manager, Row, Status};
use crate::unpack::{self, Failure, Plan, Set, remote};

/// Where a download's unpacking stands, saved with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unpacking {
    /// Under way; one the app quit in starts again at the next launch.
    Running,
    /// A part of a split archive waits for these parts.
    Waiting(Vec<u32>),
    /// Unpacked into this folder.
    Done(PathBuf),
    /// Failed, or no right password was given: the row's message.
    Failed(String),
}

/// A password the app asks for: "Photos.zip needs a password".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasswordAsk {
    pub id: u64,
    /// The archive's name.
    pub name: String,
    /// The password given last was wrong.
    pub wrong: bool,
    /// How many more passwords are tried before it stays packed.
    pub tries_left: u32,
}

/// What the app keeps only while it runs.
#[derive(Default)]
pub(super) struct Unpacks {
    /// The percent read, by download, while one unpacks.
    progress: Mutex<HashMap<u64, u8>>,
    /// Each ask with the downloads it covers: every part of a split archive shows it, not only the one asked about.
    asks: Mutex<Vec<(PasswordAsk, Vec<u64>)>>,
    /// The password given for each archive, never saved (§20).
    passwords: Mutex<HashMap<u64, String>>,
    /// Wrong passwords given, by download, since Unpack was last asked for.
    wrong: Mutex<HashMap<u64, u32>>,
    /// Whether a finished torrent's folder holds an archive, by download: its menu asks every time it draws, and a
    /// torrent can hold thousands of files. Asked again once its folder or finish time differs, or after Unpack.
    torrent_offers: Mutex<HashMap<u64, (FolderStamp, bool)>>,
}

/// What a torrent's folder looked like when it was walked: its path, when the download finished and when the folder
/// itself last changed (a file added, removed or renamed at its top).
#[derive(Clone, PartialEq, Eq)]
struct FolderStamp {
    folder: PathBuf,
    finished: Option<u64>,
    changed: Option<std::time::SystemTime>,
}

/// What one run unpacks.
struct Job {
    /// The downloads whose rows show it: the parts of a split archive, or the one download.
    members: Vec<u64>,
    sets: Vec<Set>,
    /// A torrent's archives: S28 leaves them, since the torrent shares them.
    torrent: bool,
    /// A password is asked for: not for the archives in a torrent of several files.
    ask: bool,
    origin: (String, Option<String>),
    /// The smaller zip of files picked from a zip online (§22): it goes once they're unpacked, whatever S27 is.
    picked: bool,
}

impl Manager {
    /// Reads the list of files of the zip at `url`, `size` bytes long, from its end (§22): `WholeOnly` when its server
    /// sends it only whole. Blocks the calling thread (never the app's main thread) while it reads.
    pub fn list_zip(&self, url: &str, size: u64) -> Result<remote::Listing, remote::Unlisted> {
        let url = reqwest::Url::parse(url.trim()).ok().filter(|u| matches!(u.scheme(), "http" | "https")).ok_or(remote::Unlisted::Unreadable)?;
        let source = remote::Source { client: self.client.clone(), url, vault: self.inner.vault.clone(), dress: None };
        self.handle.block_on(async move { remote::list(&source, size).await })
    }

    /// Unpack (the row's menu): unpacks these finished archives whatever S27 is, asking again for a password.
    pub fn unpack(&self, ids: &[u64]) {
        for &id in ids {
            self.forget_password(id);
            self.start_unpack(id);
        }
    }

    /// Forgets a download's password, its wrong tries and its ask: Unpack, Skip, a success and Restart start afresh.
    /// Its menu looks at its folder afresh too: what Unpack found there isn't offered from memory.
    pub(super) fn forget_password(&self, id: u64) {
        self.inner.unpacks.torrent_offers.lock().unwrap().remove(&id);
        self.inner.unpacks.wrong.lock().unwrap().remove(&id);
        self.inner.unpacks.passwords.lock().unwrap().remove(&id);
        self.inner.unpacks.asks.lock().unwrap().retain(|(a, _)| a.id != id);
    }

    /// Whether the row's menu offers Unpack: a finished download whose file is an archive, not unpacking now.
    pub fn can_unpack(&self, id: u64) -> bool {
        if self.inner.unpacks.progress.lock().unwrap().contains_key(&id) {
            return false;
        }
        let (dest, torrent, finished) = {
            let slots = self.inner.slots.lock().unwrap();
            let Some(s) = slots.iter().find(|s| s.entry.id == id) else { return false };
            let e = &s.entry;
            if s.running.is_some() || e.status != Status::Finished {
                return false;
            }
            let Some(dest) = e.dest.clone() else { return false };
            (dest, e.torrent.is_some(), e.finished)
        };
        if !dest.is_dir() {
            return dest.is_file() && dest.file_name().is_some_and(|n| unpack::is_archive(&n.to_string_lossy()));
        }
        if !torrent {
            return false;
        }
        let stamp = FolderStamp { changed: std::fs::metadata(&dest).and_then(|m| m.modified()).ok(), folder: dest, finished };
        if let Some((seen, offer)) = self.inner.unpacks.torrent_offers.lock().unwrap().get(&id)
            && *seen == stamp
        {
            return *offer;
        }
        let offer = !torrent_sets(&stamp.folder).is_empty();
        self.inner.unpacks.torrent_offers.lock().unwrap().insert(id, (stamp, offer));
        offer
    }

    /// Whether an archive is being unpacked (for tests and quitting).
    pub fn unpack_percent(&self, id: u64) -> Option<u8> {
        self.inner.unpacks.progress.lock().unwrap().get(&id).copied()
    }

    /// Whether any download unpacks now.
    pub fn unpacking(&self) -> bool {
        !self.inner.unpacks.progress.lock().unwrap().is_empty()
    }

    /// The passwords the app should ask for, oldest first.
    pub fn password_asks(&self) -> Vec<PasswordAsk> {
        self.inner.unpacks.asks.lock().unwrap().iter().map(|(a, _)| a.clone()).collect()
    }

    /// The answer to a password ask: `Some` tries that password, `None` (Skip) leaves the archive packed.
    pub fn answer_password(&self, id: u64, password: Option<String>) {
        // Every part of a split archive shows the ask, so the answer reaches them all.
        let members = self.inner.unpacks.asks.lock().unwrap().iter().find(|(a, _)| a.id == id).map_or_else(|| vec![id], |(_, m)| m.clone());
        // A password to try: the rows read "Unpacking" before the ask goes, so between the two they never read as
        // failed (Android would turn them red and post a failure notice for a password being tried).
        if password.is_some() {
            self.set_unpacking(&members, Some(Unpacking::Running));
        }
        self.inner.unpacks.asks.lock().unwrap().retain(|(a, _)| a.id != id);
        match password {
            Some(p) => {
                self.inner.unpacks.passwords.lock().unwrap().insert(id, p);
                if self.start_unpack(id).is_empty() {
                    // Nothing started (the archive has gone): the parts set to "Unpacking" above stop saying it,
                    // unless an unpack of theirs runs.
                    let idle: Vec<u64> = {
                        let progress = self.inner.unpacks.progress.lock().unwrap();
                        members.iter().copied().filter(|m| !progress.contains_key(m)).collect()
                    };
                    self.set_unpacking(&idle, None);
                    self.save();
                }
            }
            None => {
                // A wrong password skipped past isn't tried again by the next Unpack.
                self.forget_password(id);
                self.set_unpacking(&members, None);
                self.save();
            }
        }
    }

    /// A download just finished: S27 unpacks it, and split archives in its folder that waited for it go on.
    pub(super) fn unpack_finished(&self, id: u64) {
        let (folder, waiting, picked) = {
            let slots = self.inner.slots.lock().unwrap();
            let Some(e) = slots.iter().find(|s| s.entry.id == id).map(|s| &s.entry) else { return };
            let folder = e.dest.as_ref().and_then(|d| d.parent()).map(Path::to_path_buf);
            let waiting: Vec<u64> = slots
                .iter()
                .filter(|s| s.entry.id != id && matches!(s.entry.unpack, Some(Unpacking::Waiting(_))))
                .filter(|s| s.entry.dest.as_ref().and_then(|d| d.parent()) == folder.as_deref())
                .map(|s| s.entry.id)
                .collect();
            (folder, waiting, e.zip.is_some())
        };
        if folder.is_none() {
            return;
        }
        // A waiting part's set may hold this download too: it is unpacked once, with them.
        let mut started = Vec::new();
        for other in waiting {
            started.extend(self.start_unpack(other));
        }
        if (picked || self.inner.settings.lock().unwrap().unpack.on) && !started.contains(&id) {
            self.start_unpack(id);
        }
    }

    /// At launch: unpacks the app quit in the middle of start again.
    pub(super) fn resume_unpacks(&self) {
        let ids: Vec<u64> = self
            .inner
            .slots
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.entry.unpack == Some(Unpacking::Running))
            .map(|s| s.entry.id)
            .collect();
        for id in ids {
            self.start_unpack(id);
        }
    }

    /// The row's text while it unpacks, waits for parts, or once it did: "Unpacking 45%", "Waiting for parts 3 and
    /// 4", "Finished · unpacked into Photos", or what went wrong.
    pub(super) fn unpack_row(&self, r: &mut Row, e: &Entry) {
        if r.status != Status::Finished {
            return;
        }
        let percent = self.inner.unpacks.progress.lock().unwrap().get(&r.id).copied();
        if let Some(p) = percent {
            r.status_text = unpack::progress_text(p);
            r.unpack_percent = Some(p);
            return;
        }
        // A torrent sending to others says so; what its unpack did is in the row once it stops.
        let sharing = e.torrent.is_some() && self.is_sharing(r.id);
        if sharing {
            return;
        }
        match &e.unpack {
            Some(Unpacking::Running) => {
                r.status_text = unpack::progress_text(0);
                r.unpack_percent = Some(0);
            }
            Some(Unpacking::Waiting(missing)) => r.status_text = Plan::Waiting(missing.clone()).waiting_text().unwrap_or_default(),
            Some(Unpacking::Done(folder)) => {
                r.status_text = unpack::Unpacked { folder: folder.clone(), files: Vec::new(), left_out: Vec::new() }.text();
                r.unpacked = Some(folder.clone());
            }
            Some(Unpacking::Failed(message)) => {
                r.status_text = message.clone();
                // A password being asked for isn't a failure (Android's row stays its usual colour, no notice).
                r.unpack_failed = !self.inner.unpacks.asks.lock().unwrap().iter().any(|(_, members)| members.contains(&r.id));
            }
            None => {}
        }
    }

    /// Plans and starts unpacking download `id`, unless it or a part of its set already unpacks; the downloads the
    /// unpack it started covers.
    fn start_unpack(&self, id: u64) -> Vec<u64> {
        let Some(job) = self.plan_job(id) else {
            // Nothing left to unpack (an unpack the app quit in whose archive is gone): the row stops saying it.
            let mut slots = self.inner.slots.lock().unwrap();
            if let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id && s.entry.unpack == Some(Unpacking::Running)) {
                slot.entry.unpack = None;
                drop(slots);
                self.save();
            }
            return Vec::new();
        };
        {
            let mut progress = self.inner.unpacks.progress.lock().unwrap();
            if job.members.iter().any(|m| progress.contains_key(m)) {
                return Vec::new();
            }
            for m in &job.members {
                progress.insert(*m, 0);
            }
        }
        self.set_unpacking(&job.members, Some(Unpacking::Running));
        self.save();
        let members = job.members.clone();
        let this = self.detached();
        std::thread::Builder::new()
            .name("unpack".into())
            .spawn(move || this.run_unpack(id, job))
            .map(|_| ())
            .unwrap_or_else(|e| {
                self.inner.unpacks.progress.lock().unwrap().remove(&id);
                self.set_unpacking(&[id], Some(Unpacking::Failed(e.to_string())));
            });
        members
    }

    /// What unpacking `id` takes now; `None` when there's nothing to do (and a split archive's wait recorded).
    fn plan_job(&self, id: u64) -> Option<Job> {
        let settings = self.settings();
        let slots = self.inner.slots.lock().unwrap();
        let e = &slots.iter().find(|s| s.entry.id == id && s.running.is_none())?.entry;
        if e.status != Status::Finished {
            return None;
        }
        let dest = e.dest.clone().filter(|d| d.exists())?;
        let origin = (e.url.clone(), e.dress.as_ref().and_then(|d| d.referer.clone()));
        if e.torrent.is_some() && dest.is_dir() {
            let sets = torrent_sets(&dest);
            return (!sets.is_empty()).then_some(Job { members: vec![id], sets, torrent: true, ask: false, origin, picked: false });
        }
        let folder = dest.parent().map(Path::to_path_buf);
        let here = |p: &Path| folder.as_deref().is_some_and(|f| crate::names::same_place(p, f));
        // A split archive waits for its parts still to come into its folder: those not finished yet that are saved or
        // sorted there (S31, §21), and those done downloading whose move there is still running (they read
        // Finished once moved). Whether a download moves was decided when it finished, so one that
        // finished before S31 went on is never waited for: it is read where it lies (§20). A part waiting in another
        // folder isn't waited for, so a same-named download there never holds a set back.
        let sorting = self.inner.sorting.lock().unwrap();
        let pending: Vec<String> = slots
            .iter()
            .filter(|s| {
                let e = &s.entry;
                let saved_here = e.dest.as_ref().and_then(|d| d.parent()).map_or_else(|| here(&e.folder), here);
                match sorting.get(&e.id).map(|(_, folder)| folder) {
                    // Moving away, it is still beside it until it has gone.
                    Some(to) => here(to) || saved_here,
                    None if e.status == Status::Finished => false,
                    None => saved_here || super::sorted_folder(e, &settings).is_some_and(|f| here(&f)),
                }
            })
            .map(|s| {
                // One not started yet has no name of its own: the list shows the link's.
                let e = &s.entry;
                e.dest.as_ref().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).or_else(|| e.name.clone()).unwrap_or_else(|| super::name_from_url(&e.url))
            })
            .collect();
        // Finished files in other folders: a part missing beside it may be one of them (one reads Finished only once
        // its S31 move is over, §21).
        let elsewhere: Vec<PathBuf> = slots
            .iter()
            .filter(|s| s.entry.status == Status::Finished)
            .filter_map(|s| s.entry.dest.clone())
            .filter(|d| d.parent().is_some_and(|p| !here(p)) && d.is_file())
            .collect();
        drop(sorting);
        let torrent = e.torrent.is_some();
        let picked = e.zip.is_some();
        match unpack::plan_among(&dest, &pending, &elsewhere) {
            Plan::Ready(set) => {
                // Every finished download that is a part of the set shows its unpacking.
                let members = slots
                    .iter()
                    .filter(|s| s.entry.status == Status::Finished && s.entry.dest.as_ref().is_some_and(|d| set.parts.contains(d)))
                    .map(|s| s.entry.id)
                    .chain(std::iter::once(id))
                    .fold(Vec::new(), |mut v, m| {
                        if !v.contains(&m) {
                            v.push(m);
                        }
                        v
                    });
                // A torrent of one file asks for its password like any download (§20).
                Some(Job { members, sets: vec![set], torrent, ask: true, origin, picked })
            }
            Plan::Waiting(missing) => {
                drop(slots);
                self.set_unpacking(&[id], Some(Unpacking::Waiting(missing)));
                self.save();
                None
            }
            Plan::Packed | Plan::NotArchive => None,
        }
    }

    /// Unpacks a job's archives on this thread, then records how it went.
    fn run_unpack(&self, id: u64, job: Job) {
        let password = self.inner.unpacks.passwords.lock().unwrap().get(&id).cloned();
        let options = unpack::Options {
            password: password.as_deref(),
            origin: Some((job.origin.0.as_str(), job.origin.1.as_deref())),
            limits: unpack::Limits::default(),
        };
        let count = job.sets.len() as u32;
        let mut first: Option<PathBuf> = None;
        let mut failure: Option<(Failure, String)> = None;
        // The smaller zip of picked files, gone once they're all out: the row then points at their folder.
        let mut picked_gone = false;
        for (i, set) in job.sets.iter().enumerate() {
            unpack::clear_leftovers(set);
            let mut report = |p: u8| {
                let share = ((i as u32 * 100 + p as u32) / count.max(1)) as u8;
                let mut progress = self.inner.unpacks.progress.lock().unwrap();
                for m in &job.members {
                    progress.insert(*m, share);
                }
            };
            match unpack::unpack(set, &options, &mut report) {
                Ok(done) => {
                    // S28 is dimmed, and holds, only while S27 is on. Entries left out live only in the archive, so
                    // it stays then.
                    let trash = self.inner.settings.lock().unwrap().unpack == unpack::Settings { on: true, then: unpack::Then::Trash };
                    let whole = done.left_out.is_empty();
                    first.get_or_insert(done.folder);
                    if job.picked {
                        // Made by the app from the zip's parts, never the zip itself: removed, not put in the Trash.
                        picked_gone = whole && set.parts.iter().all(|p| std::fs::remove_file(p).is_ok());
                    } else if trash && whole && !job.torrent {
                        for part in &set.parts {
                            // It stays where it was: the row still says where it went, and nothing was lost.
                            // Android has no system Trash: the app's own takes it, as a file Restore puts back.
                            let moved = if self.app_trash().is_some() { self.trash_file(part) } else { self.trash(part) };
                            if let Err(e) = moved {
                                eprintln!("Unpacking: couldn't move {} to the Trash: {e}", part.display());
                            }
                        }
                    }
                }
                Err(f) => {
                    failure.get_or_insert((f, set.name()));
                    if job.ask {
                        break;
                    }
                }
            }
        }
        let (state, ask) = match failure {
            None => {
                // A file downloaded again under this id is asked for afresh.
                self.forget_password(id);
                (first.map(Unpacking::Done), None)
            }
            Some((f @ (Failure::NeedsPassword | Failure::WrongPassword), name)) if job.ask => {
                let (state, ask) = self.ask_password(id, f, &name);
                (Some(state), ask)
            }
            Some((f, name)) => (Some(Unpacking::Failed(f.message(&name))), None),
        };
        // Saved before the row shows it, so what the row says is what the list keeps.
        if let (true, Some(Unpacking::Done(folder))) = (picked_gone, &state) {
            let mut slots = self.inner.slots.lock().unwrap();
            if let Some(slot) = slots.iter_mut().find(|s| s.entry.id == id && s.entry.status == Status::Finished) {
                slot.entry.dest = Some(folder.clone());
            }
        }
        self.set_unpacking(&job.members, state);
        // Nor is it asked for a password.
        let finished = self.inner.slots.lock().unwrap().iter().any(|s| s.entry.id == id && s.entry.status == Status::Finished);
        self.save();
        // The ask and the end of the progress come together, under the asks' lock: the row never reads as failed
        // between them (no red row, no failure notice), and no answer comes before the unpack stopped, since only an
        // unpack that stopped starts again.
        let mut asks = self.inner.unpacks.asks.lock().unwrap();
        if let Some(ask) = ask.filter(|_| finished) {
            asks.retain(|(a, _)| a.id != id);
            asks.push((ask, job.members.clone()));
        }
        let mut progress = self.inner.unpacks.progress.lock().unwrap();
        for m in &job.members {
            progress.remove(m);
        }
    }

    /// A locked archive, or a wrong password: the ask while tries are left, else it stays packed.
    fn ask_password(&self, id: u64, failure: Failure, name: &str) -> (Unpacking, Option<PasswordAsk>) {
        let wrong = failure == Failure::WrongPassword;
        let made = {
            let mut tries = self.inner.unpacks.wrong.lock().unwrap();
            let made = tries.entry(id).or_insert(0);
            if wrong {
                *made += 1;
            }
            *made
        };
        if made >= unpack::PASSWORD_TRIES {
            self.forget_password(id);
            return (Unpacking::Failed(failure.message(name)), None);
        }
        let ask = PasswordAsk { id, name: name.to_string(), wrong, tries_left: unpack::PASSWORD_TRIES - made };
        (Unpacking::Failed(Failure::NeedsPassword.message(name)), Some(ask))
    }

    /// Only on rows still finished: one restarted while it unpacked keeps no word of that unpack.
    fn set_unpacking(&self, ids: &[u64], state: Option<Unpacking>) {
        let mut slots = self.inner.slots.lock().unwrap();
        for slot in slots.iter_mut().filter(|s| ids.contains(&s.entry.id) && s.entry.status == Status::Finished) {
            slot.entry.unpack = state.clone();
        }
    }
}

/// The archives among a torrent's files, each set once (a split archive from its first part).
fn torrent_sets(folder: &Path) -> Vec<Set> {
    let mut files = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(dir) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(t) if t.is_dir() => folders.push(entry.path()),
                Ok(t) if t.is_file() => files.push(entry.path()),
                _ => {}
            }
        }
    }
    files.sort();
    let mut sets: Vec<Set> = Vec::new();
    for file in files {
        if let Plan::Ready(set) = unpack::plan(&file, &[])
            && !sets.iter().any(|s| s.parts == set.parts)
        {
            sets.push(set);
        }
    }
    sets
}
