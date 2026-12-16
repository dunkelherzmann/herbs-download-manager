//! Where a torrent's pieces are written. librqbit's own storage makes every file of the torrent, chosen or not, and
//! writes a piece shared by two files into both. Here a file not chosen stays out of the folder: what lands in it (the
//! ends of pieces it shares with chosen files) goes into the hidden `.hdparts` folder beside them, and moves into
//! place if the file is chosen later.

use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use librqbit::storage::{BoxStorageFactory, StorageFactory, StorageFactoryExt, TorrentStorage};
use librqbit::{ManagedTorrentShared, TorrentMetadata};

/// Folder of the pieces of files not chosen, in the torrent's folder.
pub const PARTS: &str = ".hdparts";

/// How much longer each read takes, in milliseconds (`super::slow_reads`, for tests).
pub(super) static SLOW_READS_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A torrent's files: where each is, which are chosen, and the ones open now.
pub(super) struct Places {
    folder: PathBuf,
    /// Each file's path inside the torrent, by its index.
    paths: Vec<Vec<String>>,
    chosen: Mutex<HashSet<usize>>,
    open: Mutex<HashMap<usize, (PathBuf, File)>>,
}

impl Places {
    pub(super) fn new(folder: &Path, paths: Vec<Vec<String>>, chosen: &[usize]) -> Arc<Places> {
        Arc::new(Places {
            folder: folder.to_path_buf(),
            paths,
            chosen: Mutex::new(chosen.iter().copied().collect()),
            open: Mutex::new(HashMap::new()),
        })
    }

    fn real(&self, id: usize) -> PathBuf {
        self.paths.get(id).map(|p| p.iter().fold(self.folder.clone(), |f, s| f.join(s))).unwrap_or_default()
    }

    fn part(&self, id: usize) -> PathBuf {
        self.folder.join(PARTS).join(id.to_string())
    }

    /// A chosen file, or one already in the folder, is written in place; any other into `.hdparts`.
    fn path(&self, id: usize) -> PathBuf {
        let real = self.real(id);
        if self.chosen.lock().unwrap().contains(&id) || real.exists() { real } else { self.part(id) }
    }

    pub(super) fn chosen(&self) -> HashSet<usize> {
        self.chosen.lock().unwrap().clone()
    }

    pub(super) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Chooses files: the pieces kept for a newly chosen file move into its place first. Returns the files whose
    /// part was dropped because the file itself was already in place: the pieces librqbit counts as had for them
    /// were the part's, so they must be checked again in the file.
    pub(super) fn choose(&self, chosen: &[usize]) -> std::io::Result<Vec<usize>> {
        let mut open = self.open.lock().unwrap();
        let mut set = self.chosen.lock().unwrap();
        let mut dropped = Vec::new();
        for &id in chosen {
            let (part, real) = (self.part(id), self.real(id));
            if !set.contains(&id) && part.exists() {
                open.remove(&id);
                if real.exists() {
                    // The file was already in place (added again over its own files, or put there by another
                    // program): the part kept beside it goes, and its pieces are checked again in the file.
                    std::fs::remove_file(&part)?;
                    dropped.push(id);
                } else {
                    if let Some(parent) = real.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::rename(&part, &real)?;
                }
            }
        }
        *set = chosen.iter().copied().collect();
        Ok(dropped)
    }

    /// Runs `f` on the file `id`, opened (and made, with its folders) where it belongs now.
    /// The path is decided under the `open` lock, which `choose` holds while it moves a part into place: decided
    /// before it, a write could make the part again after the move and its bytes would never reach the file.
    fn with<R>(&self, id: usize, f: impl FnOnce(&mut File) -> std::io::Result<R>) -> anyhow::Result<R> {
        let mut open = self.open.lock().unwrap();
        let path = self.path(id);
        if open.get(&id).is_none_or(|(p, _)| *p != path) {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let file = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&path)?;
            open.insert(id, (path, file));
        }
        let (_, file) = open.get_mut(&id).expect("opened above");
        Ok(f(file)?)
    }

    /// Removes the parts it kept (as the torrent is deleted with its files), and `.hdparts` once that is empty: a
    /// folder shared with other downloads can hold other torrents' parts too.
    pub(super) fn remove_parts(&self) {
        self.open.lock().unwrap().clear();
        for id in 0..self.paths.len() {
            let _ = std::fs::remove_file(self.part(id));
        }
        let _ = std::fs::remove_dir(self.folder.join(PARTS));
    }
}

#[derive(Clone)]
pub(super) struct Factory(pub(super) Arc<Places>);

impl Factory {
    pub(super) fn boxed(self) -> BoxStorageFactory {
        StorageFactoryExt::boxed(self)
    }
}

impl StorageFactory for Factory {
    type Storage = Storage;

    fn create(&self, _: &ManagedTorrentShared, _: &TorrentMetadata) -> anyhow::Result<Storage> {
        Ok(Storage(self.0.clone()))
    }

    fn clone_box(&self) -> BoxStorageFactory {
        self.clone().boxed()
    }
}

pub(super) struct Storage(Arc<Places>);

impl TorrentStorage for Storage {
    /// Files are opened as they're first read or written, so a file never touched is never made.
    fn init(&mut self, _: &ManagedTorrentShared, _: &TorrentMetadata) -> anyhow::Result<()> {
        Ok(())
    }

    fn pread_exact(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        let slow = SLOW_READS_MS.load(std::sync::atomic::Ordering::SeqCst);
        if slow > 0 {
            std::thread::sleep(std::time::Duration::from_millis(slow));
        }
        self.0.with(file_id, |f| {
            f.seek(SeekFrom::Start(offset))?;
            f.read_exact(buf)
        })
    }

    fn pwrite_all(&self, file_id: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        self.0.with(file_id, |f| {
            f.seek(SeekFrom::Start(offset))?;
            f.write_all(buf)
        })
    }

    fn remove_file(&self, file_id: usize, _: &Path) -> anyhow::Result<()> {
        let mut open = self.0.open.lock().unwrap();
        open.remove(&file_id);
        let path = self.0.path(file_id);
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// librqbit names the folder by the torrent's own path parts: fitted here as the files' are (`files_of`).
    fn remove_directory_if_empty(&self, path: &Path) -> anyhow::Result<()> {
        let mut parts = Vec::new();
        for part in path.components() {
            match part {
                std::path::Component::Normal(name) => parts.push(super::fit_part(&name.to_string_lossy())),
                _ => return Ok(()),
            }
        }
        let path = parts.iter().fold(self.0.folder.clone(), |p, s| p.join(s));
        if path.is_dir() && std::fs::read_dir(&path)?.next().is_none() {
            std::fs::remove_dir(&path)?;
        }
        Ok(())
    }

    /// Only chosen files are given their length (librqbit asks for those alone). A file already longer than the
    /// torrent says isn't this torrent's file as it was: it fails rather than lose its end.
    fn ensure_file_length(&self, file_id: usize, length: u64) -> anyhow::Result<()> {
        self.0.with(file_id, |f| {
            let now = f.metadata()?.len();
            if now > length {
                let name = self.0.real(file_id);
                Err(std::io::Error::other(format!("{} is larger than the torrent says", name.display())))
            } else if now < length {
                f.set_len(length)
            } else {
                Ok(())
            }
        })
    }

    /// Pausing: the files are closed, and the torrent goes on with a new storage over the same places.
    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        self.0.open.lock().unwrap().clear();
        Ok(Box::new(Storage(self.0.clone())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file already in place when it's chosen: a part kept for it before goes, rather than linger (librqbit
    /// checks the file's own pieces and fetches what's missing).
    #[test]
    fn choosing_a_file_already_in_place_removes_its_old_part() {
        let dir = std::env::temp_dir().join(format!("hdm-places-stale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let places = Places::new(&dir, vec![vec!["a".into()], vec!["b".into()]], &[0]);
        places.with(1, |f| f.write_all(b"part")).unwrap();
        std::fs::write(dir.join("b"), b"TEST in place").unwrap();
        assert_eq!(places.choose(&[0, 1]).unwrap(), [1]);
        assert!(!places.part(1).exists());
        assert_eq!(std::fs::read(dir.join("b")).unwrap(), b"TEST in place");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file chosen while pieces are being written into its part: every byte ends in the real file, none in a part
    /// made again after the move (the path was once decided before the lock that `choose` holds).
    #[test]
    fn choosing_a_file_while_it_is_written_keeps_every_byte() {
        const N: usize = 4000;
        for round in 0..30 {
            let dir = std::env::temp_dir().join(format!("hdm-places-{}-{round}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let places = Places::new(&dir, vec![vec!["a".into()], vec!["b".into()]], &[0]);
            let started = Arc::new(std::sync::Barrier::new(2));
            let writer = {
                let (places, started) = (places.clone(), started.clone());
                std::thread::spawn(move || {
                    for i in 0..N {
                        places.with(1, |f| {
                            f.seek(SeekFrom::Start(i as u64))?;
                            f.write_all(&[(i % 251) as u8 + 1])
                        })
                        .unwrap();
                        if i == 50 {
                            started.wait();
                        }
                    }
                })
            };
            started.wait();
            places.choose(&[0, 1]).unwrap();
            writer.join().unwrap();
            places.open.lock().unwrap().clear();
            let bytes = std::fs::read(dir.join("b")).unwrap();
            let lost = (0..N).filter(|&i| bytes.get(i) != Some(&((i % 251) as u8 + 1))).count();
            assert_eq!(lost, 0, "round {round}: {lost} bytes missing from the chosen file");
            assert!(!places.part(1).exists(), "round {round}: a part was made again after the move");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
