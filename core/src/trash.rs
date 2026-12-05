//! The system's Trash (the Recycle Bin on Windows). Android has none for ordinary files: there the app gives the
//! manager a Trash folder of its own (`Manager::set_trash_dir`), and this answers with an error instead.

use std::path::Path;

/// Moves a file or folder to the system's Trash.
#[cfg(not(target_os = "android"))]
pub fn to_system_trash(path: &Path) -> std::io::Result<()> {
    trash::delete(path).map_err(std::io::Error::other)
}

/// Android has no system Trash for files: the app must set its own Trash folder.
#[cfg(target_os = "android")]
pub fn to_system_trash(path: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        crate::language::text_with("trash.error.androidNone", &[("file", &path.display().to_string())]),
    ))
}
