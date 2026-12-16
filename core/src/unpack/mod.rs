//! Unpacking a finished archive into a folder beside it (SPECIFICATION.md §20): ZIP, 7z (split ones too) and tar
//! with gz, bz2, xz or zst, read by pure-Rust crates (docs/torrents-and-archives.md). RAR is named but not read.
//!
//! [`plan`] says whether a file can be unpacked yet; [`unpack`] does it into a hidden folder beside the archive and
//! moves the result into place only when everything went in, so a failure leaves nothing behind and the archive as
//! it was.

mod formats;
pub mod remote;
pub mod safety;
mod split;

use std::cell::Cell;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::language::{plural, text, text_with};
use crate::names;

/// How many times a password is asked for before the archive stays packed. The caller counts.
pub const PASSWORD_TRIES: u32 = 3;

/// S27 and S28, kept in `settings.json` under `unpack`.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    /// S27: a finished archive is unpacked into a folder beside it (off by default).
    pub on: bool,
    /// S28: what happens to the archive once it was unpacked.
    pub then: Then,
}

/// S28: the archive once unpacked. A failed unpack always keeps it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Then {
    #[default]
    Stays,
    /// To the Trash (the system's on the desktop, the app's own on Android), so it can be put back.
    Trash,
}

/// Whether a file of this name is an archive Herb's DM knows (a part of a split one too), by its ending.
pub fn is_archive(name: &str) -> bool {
    split::kind(name) != split::Kind::NotArchive
}

/// The kind of archive a file of this name is, as a download's Info says it ("Zip", "7z", "Tar", "RAR"), or `None`
/// for a file that is no archive.
pub fn format_name(name: &str) -> Option<&'static str> {
    Some(match split::kind(name) {
        split::Kind::Whole { format, .. } => match format {
            Format::Zip => "Zip",
            Format::SevenZip => "7z",
            Format::Tar(_) => "Tar",
            Format::Rar => "RAR",
        },
        split::Kind::SevenZipPart { .. } => "7z",
        split::Kind::RarPart { .. } => "RAR",
        split::Kind::Spanned => "Zip",
        split::Kind::NotArchive => return None,
    })
}

/// Removes the hidden folders an unpack of `set` left beside it when the app stopped midway.
pub fn clear_leftovers(set: &Set) {
    let folder = set.parts[0].parent().unwrap_or(Path::new("."));
    let start = format!(".{}.unpacking", names::fit(folder, &set.stem));
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let rest = name.strip_prefix(&start);
        // Only the names `temp_folder` makes: ".Photos.unpacking" and ".Photos.unpacking-N".
        let ours = rest.is_some_and(|r| r.is_empty() || r.strip_prefix('-').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())));
        if ours && entry.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compression {
    None,
    Gz,
    Bz2,
    Xz,
    Zst,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Zip,
    SevenZip,
    Tar(Compression),
    Rar,
}

/// An archive ready to unpack: its parts in order (one, unless it's split).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set {
    pub format: Format,
    pub parts: Vec<PathBuf>,
    /// The folder's name before " 2" is added: the archive's name without its ending.
    pub stem: String,
}

impl Set {
    /// The archive's name as messages show it: its first part's.
    pub fn name(&self) -> String {
        self.parts[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    Ready(Set),
    /// Parts of a split archive not finished yet, by number.
    Waiting(Vec<u32>),
    /// A ZIP spanned across `.z01`, `.z02`…: left packed.
    Packed,
    NotArchive,
}

impl Plan {
    /// The row's text while it waits: "Waiting for parts 3 and 4"; `None` for the others.
    pub fn waiting_text(&self) -> Option<String> {
        let Plan::Waiting(missing) = self else { return None };
        let numbers: Vec<String> = missing.iter().map(u32::to_string).collect();
        let list = match numbers.split_last() {
            Some((last, rest)) if !rest.is_empty() => text_with("unpack.list", &[("items", &rest.join(", ")), ("last", last)]),
            _ => numbers.concat(),
        };
        Some(plural("unpack.waiting", missing.len() as u64, &[("parts", &list)]))
    }
}

/// What `archive` is and whether it can be unpacked now. `pending`: the names of the downloads that aren't finished
/// yet, so a split archive waits for them.
pub fn plan(archive: &Path, pending: &[String]) -> Plan {
    plan_among(archive, pending, &[])
}

/// `plan`, where a split archive's part missing beside it may be one of `elsewhere`: finished files in other folders
/// (one left in Save to's folder while the others moved, §21). A part beside it wins over a same-named one elsewhere,
/// so two whole sets of one name in two folders stay apart; the set unpacks beside its first part.
pub fn plan_among(archive: &Path, pending: &[String], elsewhere: &[PathBuf]) -> Plan {
    let Some(name) = archive.file_name().map(|n| n.to_string_lossy().into_owned()) else { return Plan::NotArchive };
    let folder = archive.parent().unwrap_or(Path::new("."));
    match split::kind(&name) {
        split::Kind::NotArchive => Plan::NotArchive,
        split::Kind::Spanned => Plan::Packed,
        split::Kind::Whole { format: Format::Zip, .. } if split::has_spanned_parts(folder, &name) => Plan::Packed,
        split::Kind::Whole { format, stem } => Plan::Ready(Set { format, parts: vec![archive.to_path_buf()], stem }),
        split::Kind::RarPart { stem } => Plan::Ready(Set { format: Format::Rar, parts: vec![archive.to_path_buf()], stem }),
        split::Kind::SevenZipPart { base, .. } => {
            let mut on_disk = split::parts_in(folder, &base);
            let numbered = |p: &PathBuf| match split::kind(&p.file_name()?.to_string_lossy()) {
                split::Kind::SevenZipPart { base: b, number } if b.eq_ignore_ascii_case(&base) => Some((number, p.clone())),
                _ => None,
            };
            for (n, p) in elsewhere.iter().filter_map(numbered) {
                if !on_disk.iter().any(|(m, _)| *m == n) {
                    on_disk.push((n, p));
                }
            }
            on_disk.sort();
            let unfinished: Vec<u32> = pending
                .iter()
                .filter_map(|p| match split::kind(p) {
                    split::Kind::SevenZipPart { base: b, number } if b.eq_ignore_ascii_case(&base) => Some(number),
                    _ => None,
                })
                .collect();
            let finished = |n: u32| !unfinished.contains(&n) && on_disk.iter().any(|(m, _)| *m == n);
            let highest = on_disk.iter().map(|(n, _)| *n).chain(unfinished.iter().copied()).max().unwrap_or(1);
            let missing: Vec<u32> = (1..=highest).filter(|n| !finished(*n)).collect();
            if !missing.is_empty() {
                return Plan::Waiting(missing);
            }
            let stem = base[..base.len() - 3].to_string();
            Plan::Ready(Set { format: Format::SevenZip, parts: on_disk.into_iter().map(|(_, p)| p).collect(), stem })
        }
    }
}

/// When unpacking stops (SPECIFICATION.md §20, Safety).
#[derive(Clone, Debug)]
pub struct Limits {
    /// Bytes left free on the disk.
    pub reserve: u64,
    /// The unpacked size may pass this many times the archive's…
    pub ratio: u64,
    /// …but only when it is past this as well.
    pub floor: u64,
    pub entries: u64,
    /// The disk's free bytes, when tests set them; `None`: the system's.
    pub free: Option<u64>,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { reserve: 1_000_000_000, ratio: 100, floor: 10_000_000_000, entries: 100_000, free: None }
    }
}

#[derive(Clone, Default)]
pub struct Options<'a> {
    pub password: Option<&'a str>,
    /// The download's link and the page it was found on, for the "from the internet" mark on every file.
    pub origin: Option<(&'a str, Option<&'a str>)>,
    pub limits: Limits,
}

/// The password never shows in a log.
impl std::fmt::Debug for Options<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Options")
            .field("password", &self.password.map(|_| "***"))
            .field("origin", &self.origin)
            .field("limits", &self.limits)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unpacked {
    /// The folder it went into, beside the archive.
    pub folder: PathBuf,
    pub files: Vec<PathBuf>,
    /// Entries not made: links, and names that would leave the folder.
    pub left_out: Vec<String>,
}

impl Unpacked {
    /// "Finished · unpacked into Photos".
    pub fn text(&self) -> String {
        let folder = self.folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        text_with("unpack.done", &[("folder", &folder)])
    }
}

/// "Unpacking 45%".
pub fn progress_text(percent: u8) -> String {
    text_with("unpack.progress", &[("percent", &percent.to_string())])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    NeedsPassword,
    WrongPassword,
    Damaged,
    Unsupported,
    NoSpace,
    /// Past 100 times its size and this many bytes.
    TooBig(u64),
    /// Past this many entries.
    TooManyEntries(u64),
    Io(String),
}

impl Failure {
    /// The row's message for the archive `name`.
    pub fn message(&self, name: &str) -> String {
        match self {
            Failure::NeedsPassword => text_with("unpack.needsPassword", &[("name", name)]),
            Failure::WrongPassword => text_with("unpack.wrongPassword", &[]),
            Failure::Damaged => text_with("unpack.damaged", &[("name", name)]),
            Failure::Unsupported => text_with("unpack.unsupported", &[("name", name)]),
            Failure::NoSpace => text_with("unpack.noSpace", &[("name", name)]),
            Failure::TooBig(most) => {
                // A round limit reads as one: "10 GB", not "10.0 GB".
                let size = crate::format::bytes(*most).replacen(&format!("{}0 ", text("number.decimal")), " ", 1);
                text_with("unpack.tooBig", &[("name", name), ("size", &size)])
            }
            Failure::TooManyEntries(most) => text_with("unpack.tooMany", &[("name", name), ("n", &most.to_string())]),
            // The next step follows the reason as a sentence of its own: a reason's own period isn't doubled.
            Failure::Io(error) => text_with("unpack.failed", &[("name", name), ("error", error.trim().trim_end_matches('.'))]),
        }
    }
}

/// Unpacks `set` into a folder beside it, reporting the percent read to `progress`.
pub fn unpack(set: &Set, options: &Options, progress: &mut dyn FnMut(u8)) -> Result<Unpacked, Failure> {
    if set.format == Format::Rar {
        return Err(Failure::Unsupported);
    }
    let folder = set.parts[0].parent().unwrap_or(Path::new(".")).to_path_buf();
    let temp = temp_folder(&folder, &set.stem)?;
    let result = into(set, options, &temp, progress);
    match result {
        Ok((files, left_out)) => match settle(&folder, &set.stem, &temp, files) {
            Ok((folder, files)) => Ok(Unpacked { folder, files, left_out }),
            Err(e) => {
                let _ = std::fs::remove_dir_all(&temp);
                Err(Failure::Io(e.to_string()))
            }
        },
        Err(f) => {
            let _ = std::fs::remove_dir_all(&temp);
            Err(f)
        }
    }
}

/// Unpacks into `temp`: the files written and the entries left out.
fn into(set: &Set, options: &Options, temp: &Path, progress: &mut dyn FnMut(u8)) -> Result<(Vec<PathBuf>, Vec<String>), Failure> {
    let read = Rc::new(Cell::new(0));
    let src = split::Joined::open(&set.parts, read.clone()).map_err(|e| Failure::Io(e.to_string()))?;
    let size = src.size();
    let shown = read.clone();
    let mut sink = safety::Sink::new(temp.to_path_buf(), size, &options.limits, options.origin, Box::new(move || (shown.get(), size)), progress);
    let src = BufReader::new(src);
    let result = caught(|| match set.format {
        Format::Zip => formats::zip(src, options.password, &mut sink),
        Format::SevenZip => formats::seven(src, options.password, &mut sink),
        Format::Tar(c) => formats::tar(src, c, &mut sink),
        Format::Rar => Err(Failure::Unsupported),
    });
    match result {
        // A password that opens nothing shows as damaged data: it's the password when the archive has one.
        Err(Failure::Damaged) if options.password.is_some() && crate::media::mp3::catching(|| locked(set)).unwrap_or(false) => Err(Failure::WrongPassword),
        Err(f) => Err(f),
        Ok(()) => Ok(sink.finish()),
    }
}

/// A decoder that panics on a malformed archive gives damaged data, so the row doesn't stay "Unpacking" for good, a
/// wrong password is still told apart and the hidden folder is removed. Caught as the AAC decoder's are: the app's panic
/// hook writes no crash report for it.
fn caught(decode: impl FnOnce() -> Result<(), Failure>) -> Result<(), Failure> {
    crate::media::mp3::catching(decode).unwrap_or(Err(Failure::Damaged))
}

fn locked(set: &Set) -> bool {
    let Ok(src) = split::Joined::open(&set.parts, Rc::new(Cell::new(0))) else { return false };
    match set.format {
        Format::Zip => formats::zip_locked(BufReader::new(src)),
        Format::SevenZip => formats::seven_locked(BufReader::new(src)),
        _ => false,
    }
}

/// A new hidden folder beside the archive to unpack into.
fn temp_folder(folder: &Path, stem: &str) -> Result<PathBuf, Failure> {
    for n in 0..1000u32 {
        let path = folder.join(format!(".{}.unpacking{}", names::fit(folder, stem), if n == 0 { String::new() } else { format!("-{n}") }));
        match std::fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(Failure::Io(e.to_string())),
        }
    }
    Err(Failure::Io("no free name".into()))
}

/// Moves what was unpacked into place: a single folder at the archive's top moves out as it is, anything else
/// becomes a folder named after the archive. Returns the folder and the files' new paths.
fn settle(folder: &Path, stem: &str, temp: &Path, files: Vec<PathBuf>) -> std::io::Result<(PathBuf, Vec<PathBuf>)> {
    let top: Vec<PathBuf> = std::fs::read_dir(temp)?.map(|e| e.map(|e| e.path())).collect::<Result<_, _>>()?;
    let (from, name) = match top.as_slice() {
        [only] if only.is_dir() => (only.clone(), only.file_name().unwrap().to_string_lossy().into_owned()),
        _ => (temp.to_path_buf(), stem.to_string()),
    };
    let to = free_name(folder, &names::fit(folder, &name))?;
    std::fs::rename(&from, &to)?;
    if from != temp {
        // Everything is in place by now: a hidden empty folder left behind isn't a failure.
        let _ = std::fs::remove_dir(temp);
    }
    let files = files.into_iter().filter_map(|f| f.strip_prefix(&from).ok().map(|rest| to.join(rest))).collect();
    Ok((to, files))
}

/// `name` in `folder`, or "name 2", "name 3"… when it's taken; past "name 10000" it gives up.
fn free_name(folder: &Path, name: &str) -> std::io::Result<PathBuf> {
    for n in 1..=10_000u32 {
        let path = folder.join(if n == 1 { name.to_string() } else { format!("{name} {n}") });
        if std::fs::symlink_metadata(&path).is_err() {
            return Ok(path);
        }
    }
    Err(std::io::Error::other("no free name"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decoder_that_panics_gives_damaged_data() {
        assert_eq!(caught(|| panic!("a malformed archive")), Err(Failure::Damaged));
        assert_eq!(caught(|| Err(Failure::NoSpace)), Err(Failure::NoSpace));
        assert_eq!(caught(|| Ok(())), Ok(()));
    }

    #[test]
    fn an_archive_is_named_by_its_kind() {
        assert_eq!(format_name("Photos.zip"), Some("Zip"));
        assert_eq!(format_name("trip-videos.7z.001"), Some("7z"));
        assert_eq!(format_name("Backup.TAR.GZ"), Some("Tar"));
        assert_eq!(format_name("film.part1.rar"), Some("RAR"));
        assert_eq!(format_name("notes.txt"), None);
    }
}
