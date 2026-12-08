//! What keeps an archive inside its folder and its size in check (SPECIFICATION.md §20, Safety), the same for every
//! format: each entry's name is checked here, and every byte unpacked goes through the [`Sink`].

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;

use super::{Failure, Limits};
use crate::names;

/// The folders and name of an entry, inside the archive's folder: `None` when it would leave it (an absolute path,
/// a `..` past the top, a drive letter or a Windows stream, which both hold a `:`) or names nothing.
/// `\` separates folders too, as Windows archivers write it.
pub fn inside(name: &str) -> Option<Vec<String>> {
    if name.contains(['\0', ':']) || name.starts_with(['/', '\\']) {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    for part in name.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part.to_string()),
        }
    }
    if parts.is_empty() { None } else { Some(parts) }
}

/// Where an archive's entries are written: a folder of its own, which only the sink writes in, so no link can be
/// in the way. It counts what goes in and stops at the limits.
pub struct Sink<'a> {
    root: PathBuf,
    /// Bytes the disk can take before only the reserve is left.
    room: u64,
    /// Bytes past which the archive counts as a bomb: 100 times its size, but never under the floor.
    most: u64,
    entries_most: u64,
    written: u64,
    entries: u64,
    files: Vec<PathBuf>,
    left_out: Vec<String>,
    origin: Option<(&'a str, Option<&'a str>)>,
    /// How far the archive has been read: (read so far, its size), from the reader on the archive's bytes.
    read: Box<dyn Fn() -> (u64, u64) + 'a>,
    progress: &'a mut dyn FnMut(u8),
    shown: Option<u8>,
}

impl<'a> Sink<'a> {
    pub fn new(
        root: PathBuf,
        archive_size: u64,
        limits: &Limits,
        origin: Option<(&'a str, Option<&'a str>)>,
        read: Box<dyn Fn() -> (u64, u64) + 'a>,
        progress: &'a mut dyn FnMut(u8),
    ) -> Sink<'a> {
        let free = limits.free.or_else(|| crate::disk::volume_of(&root).map(|v| v.available)).unwrap_or(u64::MAX);
        Sink {
            room: free.saturating_sub(limits.reserve),
            most: archive_size.saturating_mul(limits.ratio).max(limits.floor),
            entries_most: limits.entries,
            root,
            written: 0,
            entries: 0,
            files: Vec::new(),
            left_out: Vec::new(),
            origin,
            read,
            progress,
            shown: None,
        }
    }

    /// Counts one more entry, of any kind.
    fn count(&mut self) -> Result<(), Failure> {
        self.entries += 1;
        if self.entries > self.entries_most {
            return Err(Failure::TooManyEntries(self.entries_most));
        }
        Ok(())
    }

    /// Where `name` goes, its folders made; `None` (and the name listed as left out) when it may not be made.
    fn place(&mut self, name: &str, folder: bool) -> Option<PathBuf> {
        let Some(parts) = inside(name) else {
            self.left_out.push(name.to_string());
            return None;
        };
        // A Mac's zip keeps its resource forks under __MACOSX: not files anyone asked for.
        if parts[0] == "__MACOSX" {
            return None;
        }
        let mut path = self.root.clone();
        let last = parts.len() - 1;
        for (i, part) in parts.iter().enumerate() {
            path.push(names::fit(&path, part));
            if (i < last || folder) && std::fs::create_dir_all(&path).is_err() {
                self.left_out.push(name.to_string());
                return None;
            }
        }
        Some(path)
    }

    pub fn folder(&mut self, name: &str) -> Result<(), Failure> {
        self.count()?;
        self.place(name, true);
        Ok(())
    }

    /// A link, a device or anything else that isn't a file or a folder: never made.
    pub fn skip(&mut self, name: &str) -> Result<(), Failure> {
        self.count()?;
        self.left_out.push(name.to_string());
        Ok(())
    }

    /// Writes one file from `data`. `exec`: it may run (Unix modes with an x bit). A read error is the archive's
    /// (damaged, or a wrong password); a write error the disk's.
    pub fn file(&mut self, name: &str, data: &mut dyn Read, exec: bool) -> Result<(), Failure> {
        self.count()?;
        let Some(path) = self.place(name, false) else {
            return Ok(());
        };
        if path.is_dir() {
            self.left_out.push(name.to_string());
            return Ok(());
        }
        let Ok(mut out) = File::create(&path) else {
            self.left_out.push(name.to_string());
            return Ok(());
        };
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = match data.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return Err(Failure::Damaged),
            };
            self.written += n as u64;
            if self.written > self.room {
                return Err(Failure::NoSpace);
            }
            if self.written > self.most {
                return Err(Failure::TooBig(self.most));
            }
            out.write_all(&buf[..n]).map_err(write_failure)?;
            self.show();
        }
        out.flush().map_err(write_failure)?;
        drop(out);
        #[cfg(unix)]
        if exec {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
        }
        #[cfg(not(unix))]
        let _ = exec;
        if let Some((url, referer)) = self.origin {
            crate::web_mark::mark(&path, url, referer);
        }
        self.files.push(path);
        Ok(())
    }

    /// Reports the percent read when it has grown.
    fn show(&mut self) {
        let (read, size) = (self.read)();
        let percent = (read.min(size) * 100).checked_div(size).unwrap_or(100) as u8;
        if self.shown.is_none_or(|s| percent > s) {
            self.shown = Some(percent);
            (self.progress)(percent);
        }
    }

    pub fn finish(self) -> (Vec<PathBuf>, Vec<String>) {
        (self.files, self.left_out)
    }
}

fn write_failure(e: io::Error) -> Failure {
    if e.kind() == io::ErrorKind::StorageFull { Failure::NoSpace } else { Failure::Io(e.to_string()) }
}

