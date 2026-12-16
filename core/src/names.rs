//! File names that work on every system (SPECIFICATION.md §5.6): what a server, a page or a person names a file is
//! fitted before the file is made, so no download fails for its name.

use std::path::Path;

/// Bytes a name may take: 255 is every system's limit for one name, less room for " (12)" and ".hdpart(s)".
const NAME_BYTES: usize = 230;
/// Characters a whole path may take on Windows, where many programs still stop at 260.
#[cfg(windows)]
const PATH_CHARS: usize = 250;

/// Names Windows keeps for devices, whatever their extension.
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3",
    "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// `name` made safe and short enough to be saved in `folder` on this system: characters a system refuses become
/// `_`, leading dots (hidden files) and trailing dots and spaces go, a device name gets `_` after it, and a name too
/// long is shortened before its extension, which is kept.
pub fn fit(folder: &Path, name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if "/\\:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
    let mut name = cleaned.trim().trim_start_matches('.').trim_end_matches(['.', ' ']).trim().to_string();
    if name.is_empty() {
        name = "download".into();
    }
    let stem = name.split('.').next().unwrap_or("").trim().to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        name = match name.split_once('.') {
            Some((a, b)) => format!("{a}_.{b}"),
            None => format!("{name}_"),
        };
    }
    let limit = room(folder);
    if name.len() <= limit {
        return name;
    }
    // Keep a short extension ("…mp4"); a long "extension" is part of the name.
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && e.len() <= 10 => (s.to_string(), format!(".{e}")),
        _ => (name.clone(), String::new()),
    };
    let mut keep = limit.saturating_sub(ext.len()).max(1);
    while keep > 0 && !stem.is_char_boundary(keep.min(stem.len())) {
        keep -= 1;
    }
    format!("{}{ext}", stem[..keep.min(stem.len())].trim_end_matches(['.', ' ']))
}

/// Whether two paths name one place on a disk that ignores case, as the Mac's and Windows' do, or that keeps one
/// name for two spellings of an accent ("é" as one letter or as "e" and its accent), as the Mac's does. Asked of a
/// name the list holds, on every system: a disk that tells them apart loses only a number by it.
pub fn same_place(a: &Path, b: &Path) -> bool {
    place_key(a) == place_key(b)
}

/// A path as `same_place` compares it: two paths with one key name one place.
pub fn place_key(p: &Path) -> Vec<String> {
    // Unicode's canonical caseless match: accents spelled one way, then the case folded, then spelled one way again.
    // Lower, upper, then lower, so letters with two lower-case forms ("σ" and "ς") and the capital sharp s match.
    let nfd = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd();
    p.components()
        .map(|c| {
            let name = nfd.normalize(&c.as_os_str().to_string_lossy()).into_owned();
            let folded: String =
                name.chars().flat_map(char::to_lowercase).flat_map(char::to_uppercase).flat_map(char::to_lowercase).collect();
            nfd.normalize(&folded).into_owned()
        })
        .collect()
}

/// `name` with `over` bytes cut from the end of its stem, its extension kept ("Rain Rain.mp4" less 5 is "Rain.mp4").
pub(crate) fn shorten(name: &str, over: usize) -> String {
    let (stem, ext) = name.rsplit_once('.').map(|(s, e)| (s, format!(".{e}"))).unwrap_or((name, String::new()));
    let mut keep = stem.len().saturating_sub(over);
    while !stem.is_char_boundary(keep) {
        keep -= 1;
    }
    format!("{}{ext}", stem[..keep].trim_end_matches(['.', ' ']))
}

/// Bytes the name may take in `folder`.
pub(crate) fn room(folder: &Path) -> usize {
    #[cfg(windows)]
    {
        let used = folder.to_string_lossy().encode_utf16().count() + 1 + ".hdparts".len();
        // At least a short name, even in a deep folder.
        return NAME_BYTES.min(PATH_CHARS.saturating_sub(used).max(24));
    }
    #[cfg(not(windows))]
    {
        let _ = folder;
        NAME_BYTES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_to_another_drive_keeps_the_file_and_never_replaces_one() {
        let dir = crate::scratch::Scratch::dir("names-copy");
        let (from, to) = (dir.join("a.bin"), dir.join("b.bin"));
        std::fs::write(&from, b"whole file").unwrap();
        let date = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        std::fs::File::options().write(true).open(&from).unwrap().set_modified(date).unwrap();
        copy_new(&mut std::fs::File::open(&from).unwrap(), &from, &to).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"whole file");
        assert_eq!(std::fs::metadata(&to).unwrap().modified().unwrap(), date, "its date is kept");
        assert!(!from.exists(), "the original goes once the copy is whole");
        assert!(!crate::transfer::part_path(&to).exists());

        // A file already at the name stays, and so does the original.
        std::fs::write(&from, b"second").unwrap();
        let e = copy_new(&mut std::fs::File::open(&from).unwrap(), &from, &to).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!((std::fs::read(&to).unwrap(), std::fs::read(&from).unwrap()), (b"whole file".to_vec(), b"second".to_vec()));

        // A copy that comes up short is dropped, the original kept.
        let to = dir.join("c.bin");
        let e = copy_new(&mut &b"sec"[..], &from, &to).unwrap_err();
        assert_eq!(e.to_string(), crate::language::text("error.copyIncomplete"));
        assert!(!to.exists() && !crate::transfer::part_path(&to).exists() && from.exists());
    }

    #[test]
    fn a_copy_cut_short_leaves_no_file_under_its_name() {
        // The app killed mid-copy (here the copy's thread dies, so nothing after it runs): no cut file is left
        // under the final name, only the .hdpart, which holds the name as a download's does.
        struct Dies(bool);
        impl std::io::Read for Dies {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                assert!(!self.0, "killed");
                self.0 = true;
                buf[..4].copy_from_slice(b"half");
                Ok(4)
            }
        }
        let dir = crate::scratch::Scratch::dir("names-killed");
        let (from, to) = (dir.join("a.bin"), dir.join("b.bin"));
        std::fs::write(&from, b"whole file").unwrap();
        let killed = std::panic::catch_unwind(|| copy_new(&mut Dies(false), &from, &to));
        assert!(killed.is_err());
        assert!(!to.exists(), "a cut file under the final name");
        assert_eq!(std::fs::read(&from).unwrap(), b"whole file");
    }

    #[test]
    fn a_drive_that_numbers_no_file_never_has_two_names_for_one() {
        assert!(one_file(Some((7, 42)), Some((7, 42))));
        assert!(!one_file(Some((7, 42)), Some((7, 43))) && !one_file(Some((7, 42)), Some((8, 42))));
        assert!(!one_file(Some((7, 0)), Some((7, 0))), "0 numbers no file");
        assert!(!one_file(None, None) && !one_file(Some((7, 42)), None));
    }

    #[test]
    fn a_new_spelling_of_a_files_own_name_renames_it_and_another_file_is_never_replaced() {
        let dir = crate::scratch::Scratch::dir("names-case");
        let (upper, lower) = (dir.join("A.txt"), dir.join("a.txt"));
        std::fs::write(&upper, b"upper").unwrap();
        std::fs::write(&lower, b"lower").unwrap();
        if std::fs::read_dir(&*dir).unwrap().count() == 2 {
            // A disk that tells case apart (Linux's): two files, and the move leaves both.
            let e = move_to(&upper, &lower).unwrap_err();
            assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
            assert_eq!((std::fs::read(&upper).unwrap(), std::fs::read(&lower).unwrap()), (b"upper".to_vec(), b"lower".to_vec()));
        } else {
            // One that ignores it (the Mac's, Windows'): one file, and the move gives it the new spelling.
            move_to(&upper, &lower).unwrap();
            let names: Vec<_> = std::fs::read_dir(&*dir).unwrap().map(|e| e.unwrap().file_name()).collect();
            assert_eq!(names, ["a.txt"]);
        }
    }

    #[test]
    fn shortening_cuts_the_stem_and_keeps_the_extension() {
        assert_eq!(shorten("Rain Rain.mp4", 5), "Rain.mp4");
        assert_eq!(shorten("Rain Rain.mp4", 0), "Rain Rain.mp4");
        assert_eq!(shorten("Rainé.mp4", 1), "Rain.mp4", "never inside a letter");
        assert_eq!(shorten("README", 2), "READ");
    }

    #[test]
    fn places_differing_only_in_case_are_one() {
        let same = |a: &str, b: &str| same_place(Path::new(a), Path::new(b));
        assert!(same("/d/Show.mkv", "/D/show.MKV"));
        assert!(same("/d/ΟΔΟΣ", "/d/οδος") && same("/d/Été", "/d/éTÉ"));
        assert!(!same("/d/Show.mkv", "/d/Show 2.mkv"));
        assert!(!same("/d/e/Show.mkv", "/d/Show.mkv"));
    }

    #[test]
    fn two_spellings_of_one_accented_name_are_one_place() {
        let same = |a: &str, b: &str| same_place(Path::new(a), Path::new(b));
        // "Été" written with precomposed letters and with combining accents: one name to the Mac's disk.
        assert!(same("/d/\u{c9}t\u{e9}.mkv", "/d/E\u{301}te\u{301}.mkv"));
        assert!(same("/d/\u{e9}t\u{e9}.mkv", "/d/E\u{301}TE\u{301}.MKV"), "case and spelling together");
        assert!(same("/\u{c9}t\u{e9}/a.mkv", "/E\u{301}te\u{301}/a.mkv"), "in a folder's name too");
        // The capital sharp s is the small one's capital.
        assert!(same("/d/Stra\u{df}e.mkv", "/d/STRA\u{1e9e}E.mkv"));
        // A different accent is a different name.
        assert!(!same("/d/\u{e9}t\u{e9}.mkv", "/d/e\u{300}te\u{300}.mkv"));
        assert!(!same("/d/ete.mkv", "/d/e\u{301}te\u{301}.mkv"));
    }

    #[test]
    fn names_are_fitted() {
        let here = Path::new("/tmp");
        assert_eq!(fit(here, "a/b:c*d?.mp4"), "a_b_c_d_.mp4");
        assert_eq!(fit(here, "  ..hidden.txt. "), "hidden.txt");
        assert_eq!(fit(here, "con.txt"), "con_.txt");
        assert_eq!(fit(here, "NUL"), "NUL_");
        assert_eq!(fit(here, "console.txt"), "console.txt", "only a device name exactly");
        assert_eq!(fit(here, "..."), "download");
        let long = format!("{}.mp4", "a".repeat(400));
        let fitted = fit(here, &long);
        assert_eq!(fitted, format!("{}.mp4", "a".repeat(NAME_BYTES - 4)), "shortened to the limit, extension kept");
        // Cut on a character, never inside one: 225 bytes of "é" would split one, so 224 are kept.
        let wide = format!("{}.flac", "é".repeat(300));
        assert_eq!(fit(here, &wide), format!("{}.flac", "é".repeat(112)));
        // A long "extension" is part of the name, so the cut takes it with the rest.
        let tail = format!("{}.{}", "a".repeat(200), "b".repeat(100));
        assert_eq!(fit(here, &tail), format!("{}.{}", "a".repeat(200), "b".repeat(NAME_BYTES - 201)));
    }

    #[cfg(windows)]
    #[test]
    fn a_deep_folder_leaves_less_room_on_windows() {
        let deep = Path::new("C:\\").join("x".repeat(180));
        let fitted = fit(&deep, &format!("{}.zip", "b".repeat(200)));
        assert!(deep.join(&fitted).to_string_lossy().encode_utf16().count() + ".hdparts".len() <= PATH_CHARS);
        assert!(fitted.ends_with(".zip"));
    }
}

static NO_LINKS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Tests only: moves refuse hard links, as Android's shared storage does, so they copy (`copy_new`).
#[doc(hidden)]
pub fn refuse_links_for_tests(on: bool) {
    NO_LINKS.store(on, std::sync::atomic::Ordering::SeqCst);
}

/// Moves the file `from` to `to`, never replacing a file at `to` (`AlreadyExists` then, both left as they were): a
/// hard link and the old name removed, or on another drive (or one without hard links) a copy (`copy_new`).
pub fn move_new(from: &Path, to: &Path) -> std::io::Result<()> {
    let linked = if NO_LINKS.load(std::sync::atomic::Ordering::SeqCst) {
        Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
    } else {
        std::fs::hard_link(from, to)
    };
    match linked {
        Ok(()) => std::fs::remove_file(from).inspect_err(|_| {
            let _ = std::fs::remove_file(to);
        }),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(e),
        Err(_) => copy_new(&mut std::fs::File::open(from)?, from, to),
    }
}

/// Moves `from` to `to` as Move To… and S31 do (§21): a new name for the same file (only its case or an accent's
/// spelling changed, on a disk that ignores them) is a rename; anything else is `move_new`, so a different file
/// that only differs in case, as Linux keeps them, is never replaced.
pub fn move_to(from: &Path, to: &Path) -> std::io::Result<()> {
    if same_file(from, to) {
        std::fs::rename(from, to)
    } else {
        move_new(from, to)
    }
}

/// Whether two files' (drive, number on it) are one file's: a missing one is no file, and a number of 0 is a drive
/// that numbers no file (some network and FUSE drives), so every file there is taken for another.
fn one_file(a: Option<(u64, u64)>, b: Option<(u64, u64)>) -> bool {
    a.is_some_and(|a| a.1 != 0 && Some(a) == b)
}

/// Whether `a` and `b` are one file on the disk: its drive and inode.
#[cfg(unix)]
fn same_file(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let id = |p: &Path| std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino()));
    one_file(id(a), id(b))
}

/// Whether `a` and `b` are one file on the disk: its drive and its file index.
#[cfg(windows)]
fn same_file(a: &Path, b: &Path) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};
    let id = |p: &Path| {
        let f = std::fs::File::open(p).ok()?;
        let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        (unsafe { GetFileInformationByHandle(f.as_raw_handle() as _, &mut info) } != 0)
            .then_some((info.dwVolumeSerialNumber as u64, ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64))
    };
    one_file(id(a), id(b))
}

/// `move_new`'s copy, read from `source` (`from`'s contents): into `<to>.hdpart` first, so a copy cut short (the app
/// killed, the disk full) never leaves a cut file under `to`'s name; then, whole and synced, with `from`'s date and
/// permissions, it takes `to`'s name unless a file has it, and `from` is removed.
fn copy_new(source: &mut impl std::io::Read, from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(to).is_ok() {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    let meta = std::fs::metadata(from)?;
    let part = crate::transfer::part_path(to);
    let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
    let copied = (|| {
        let n = std::io::copy(source, &mut out)?;
        if n != meta.len() {
            return Err(std::io::Error::other(crate::language::text("error.copyIncomplete")));
        }
        out.sync_all()?;
        if let Ok(t) = meta.modified() {
            let _ = out.set_modified(t);
        }
        let _ = out.set_permissions(meta.permissions());
        drop(out);
        crate::transfer::rename_no_replace(&part, to)
    })();
    if let Err(e) = copied {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    // The copy is whole under `to`: one of the two goes, the original once it can, else the copy.
    std::fs::remove_file(from).inspect_err(|_| {
        let _ = std::fs::remove_file(to);
    })
}
