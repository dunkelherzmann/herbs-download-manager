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

/// Moves the file `from` to `to`, never replacing a file at `to` (`AlreadyExists` then, both left as they were): a
/// hard link and the old name removed, or on another drive (or one without hard links) a copy into a new file, its
/// date and permissions kept, then the original removed once the copy is whole.
pub fn move_new(from: &Path, to: &Path) -> std::io::Result<()> {
    match std::fs::hard_link(from, to) {
        Ok(()) => std::fs::remove_file(from).inspect_err(|_| {
            let _ = std::fs::remove_file(to);
        }),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(e),
        Err(_) => {
            let meta = std::fs::metadata(from)?;
            let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(to)?;
            let copied = (|| {
                let n = std::io::copy(&mut std::fs::File::open(from)?, &mut out)?;
                if n != meta.len() {
                    return Err(std::io::Error::other(crate::language::text("error.copyIncomplete")));
                }
                out.sync_all()?;
                if let Ok(t) = meta.modified() {
                    let _ = out.set_modified(t);
                }
                let _ = out.set_permissions(meta.permissions());
                drop(out);
                std::fs::remove_file(from)
            })();
            if copied.is_err() && from.exists() {
                // The original is still there: drop the partial copy.
                let _ = std::fs::remove_file(to);
            }
            copied
        }
    }
}
