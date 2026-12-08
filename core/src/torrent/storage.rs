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

    /// Chooses files: the pieces kept for a newly chosen file move into its place first.
    pub(super) fn choose(&self, chosen: &[usize]) -> std::io::Result<()> {
        let mut open = self.open.lock().unwrap();
        let mut set = self.chosen.lock().unwrap();
        for &id in chosen {
            let (part, real) = (self.part(id), self.real(id));
            if !set.contains(&id) && part.exists() && !real.exists() {
                open.remove(&id);
                if let Some(parent) = real.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::rename(&part, &real)?;
            }
        }
        *set = chosen.iter().copied().collect();
        Ok(())
    }

    /// Runs `f` on the file `id`, opened (and made, with its folders) where it belongs now.
    fn with<R>(&self, id: usize, f: impl FnOnce(&mut File) -> std::io::Result<R>) -> anyhow::Result<R> {
        let path = self.path(id);
        let mut open = self.open.lock().unwrap();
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

    /// Removes the `.hdparts` folder (as the torrent is deleted with its files).
    pub(super) fn remove_parts(&self) {
        self.open.lock().unwrap().clear();
        let _ = std::fs::remove_dir_all(self.folder.join(PARTS));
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
        self.0.open.lock().unwrap().remove(&file_id);
        let path = self.0.path(file_id);
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    fn remove_directory_if_empty(&self, path: &Path) -> anyhow::Result<()> {
        let path = self.0.folder.join(path);
        if path.is_dir() && std::fs::read_dir(&path)?.next().is_none() {
            std::fs::remove_dir(&path)?;
        }
        Ok(())
    }

    /// Only chosen files are given their length (librqbit asks for those alone).
    fn ensure_file_length(&self, file_id: usize, length: u64) -> anyhow::Result<()> {
        self.0.with(file_id, |f| if f.metadata()?.len() != length { f.set_len(length) } else { Ok(()) })
    }

    /// Pausing: the files are closed, and the torrent goes on with a new storage over the same places.
    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        self.0.open.lock().unwrap().clear();
        Ok(Box::new(Storage(self.0.clone())))
    }
}
