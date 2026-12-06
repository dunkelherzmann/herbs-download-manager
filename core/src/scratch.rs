//! Scratch files and folders in the system's temp folder that go when they're dropped: at the end of a test, passed
//! or failed (a failing test unwinds), and when a stream preview returns early on an error. Tests made them by hand
//! and left them: 3,000 on the Mac in a week (2026-12-06), and 46 GB of them once filled a Windows disk (2026-11-11).

use std::path::{Path, PathBuf};

/// `<temp>/<name>-<process>-<n>`: numbered, so tests running side by side in one process never share one (one
/// removing its own at its end under the other's feet made Windows answer "Access is denied", PR #122).
/// Declare it before what uses it (a `Manager`, an open file), so that goes first.
pub struct Scratch(PathBuf);

impl Scratch {
    /// An empty folder, made now.
    pub fn dir(name: &str) -> Scratch {
        let s = Scratch::path(name, "");
        std::fs::create_dir_all(&s.0).unwrap_or_else(|e| panic!("making {}: {e}", s.0.display()));
        s
    }

    /// A path for a file or folder not made yet (`ext` is added to the name, with its dot: ".mp4"); whatever is there
    /// when it's dropped goes.
    pub fn path(name: &str, ext: &str) -> Scratch {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{name}-{}-{n}{ext}", std::process::id()));
        remove(&path); // left by a run that was killed, whose process number came round again
        Scratch(path)
    }
}

fn remove(path: &Path) {
    // Files a stopped download still holds open (Windows) can keep it a moment: tried a few times.
    for i in 0..5 {
        let gone = match std::fs::symlink_metadata(path) {
            Err(_) => return,
            Ok(m) if m.is_dir() => std::fs::remove_dir_all(path).is_ok(),
            Ok(_) => std::fs::remove_file(path).is_ok(),
        };
        if gone || i == 4 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

impl std::ops::Deref for Scratch {
    type Target = PathBuf;
    fn deref(&self) -> &PathBuf {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        remove(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_and_a_file_go_when_dropped_even_by_a_failing_test() {
        let (dir, file) = (Scratch::dir("hd-scratch-test"), Scratch::path("hd-scratch-test", ".bin"));
        let (d, f) = (dir.to_path_buf(), file.to_path_buf());
        assert_ne!(d, f);
        std::fs::write(dir.join("inside"), b"x").unwrap();
        std::fs::write(&*file, b"x").unwrap();
        let failed = std::panic::catch_unwind(move || {
            let _keep = (dir, file);
            panic!("a failing test");
        });
        assert!(failed.is_err());
        assert!(!d.exists() && !f.exists(), "both removed as the test unwound");
    }

    #[test]
    fn names_asked_for_at_once_are_each_their_own() {
        let all: Vec<PathBuf> = std::thread::scope(|s| {
            let threads: Vec<_> = (0..8).map(|_| s.spawn(|| (0..500).map(|_| Scratch::path("hd-scratch-many", "").to_path_buf()).collect::<Vec<_>>())).collect();
            threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        let unique: std::collections::HashSet<_> = all.iter().collect();
        assert_eq!(unique.len(), all.len());
    }
}
