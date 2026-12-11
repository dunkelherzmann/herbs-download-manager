//! Herb's Download Manager engine. It has no UI: each platform's app draws its own window over it (SPECIFICATION.md §1).

pub mod addflow;
pub mod aria2;
pub mod names;
pub mod browser;
pub mod categories;
pub mod checksum;
pub mod cli;
pub mod control;
pub mod disk;
pub mod dns;
pub mod format;
pub mod ftp;
pub mod language;
pub mod hosts;
pub mod http;
pub mod limit;
pub mod links;
pub mod manager;
pub mod media;
pub mod scenario;
pub mod schedule;
pub mod torrent;
pub mod scratch;
pub mod segments;
pub mod settings;
pub mod transfer;
pub mod trash;
pub mod unpack;
pub mod vault;
pub mod web_mark;

const VERSION_MARK: &str = "app-version:";

/// The app's version ("0.1.113"), as each platform's build writes it (core/build.rs), kept whole in the program between
/// a mark and an end: scripts/version-check.sh looks for it in the files of a release.
#[used]
static MARKED_VERSION: &str = concat!("app-version:", env!("HDM_APP_VERSION"), ";");

/// The core's version, shown in the app's About window and given to servers.
pub fn version() -> &'static str {
    &MARKED_VERSION[VERSION_MARK.len()..MARKED_VERSION.len() - 1]
}

/// The `core/` folder the tests read their sample files from: `HD_CORE_DIR` when set (the tests run on an Android
/// device or emulator, where the build's folder doesn't exist, with the files copied there), else the build's own.
#[doc(hidden)]
pub fn test_crate_dir() -> std::path::PathBuf {
    std::env::var_os("HD_CORE_DIR").map_or_else(|| env!("CARGO_MANIFEST_DIR").into(), Into::into)
}
