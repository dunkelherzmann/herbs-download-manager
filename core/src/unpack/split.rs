//! Which archive a file is, by its name, and which parts make up a split one (SPECIFICATION.md §20, Split
//! archives): `Photos.7z.001`, `.002`… is one 7z cut in pieces, read here as its parts joined in order.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use super::{Compression, Format};

/// What a file's name says it is.
#[derive(Debug, PartialEq, Eq)]
pub enum Kind {
    /// One whole archive; `stem` names the folder it unpacks into.
    Whole { format: Format, stem: String },
    /// Part `number` of a 7z cut in pieces: `base` is the name before ".001". Always three digits, as 7-Zip and
    /// `split` name them, so each part has one name and a set has at most 999.
    SevenZipPart { base: String, number: u32 },
    /// A RAR in volumes (`.part1.rar`, `.part2.rar`…).
    RarPart { stem: String },
    /// A ZIP spanned across `.z01`, `.z02`… and `.zip`.
    Spanned,
    NotArchive,
}

/// Endings and what they are, longest first so ".tar.gz" wins over ".gz".
const ENDINGS: &[(&str, Format)] = &[
    (".tar.gz", Format::Tar(Compression::Gz)),
    (".tar.bz2", Format::Tar(Compression::Bz2)),
    (".tar.xz", Format::Tar(Compression::Xz)),
    (".tar.zst", Format::Tar(Compression::Zst)),
    (".tgz", Format::Tar(Compression::Gz)),
    (".tbz2", Format::Tar(Compression::Bz2)),
    (".tbz", Format::Tar(Compression::Bz2)),
    (".txz", Format::Tar(Compression::Xz)),
    (".tzst", Format::Tar(Compression::Zst)),
    (".tar", Format::Tar(Compression::None)),
    (".zip", Format::Zip),
    (".7z", Format::SevenZip),
    (".rar", Format::Rar),
];

/// What `name` (a file name, no folder) is.
pub fn kind(name: &str) -> Kind {
    // ASCII only, so a byte offset in it is one in `name` too.
    let lower = name.to_ascii_lowercase();
    if let Some((base, number)) = numbered(&lower, ".7z.", 3..=3).filter(|(_, n)| *n > 0) {
        return Kind::SevenZipPart { base: name[..base.len()].to_string(), number };
    }
    if numbered(&lower, ".z", 2..=usize::MAX).is_some_and(|(base, _)| !base.is_empty()) {
        return Kind::Spanned;
    }
    if let Some(rest) = lower.strip_suffix(".rar")
        && let Some(at) = rest.rfind(".part")
        && at > 0
        && rest[at + 5..].parse::<u32>().is_ok()
    {
        return Kind::RarPart { stem: name[..at].to_string() };
    }
    for (ending, format) in ENDINGS {
        if lower.ends_with(ending) && lower.len() > ending.len() {
            return Kind::Whole { format: *format, stem: name[..name.len() - ending.len()].to_string() };
        }
    }
    Kind::NotArchive
}

/// `name` split as "<base><mark><digits>" (".7z.001", ".z01"), with as many digits as `width` allows: the base (with
/// its mark) and the number.
fn numbered<'n>(name: &'n str, mark: &str, width: std::ops::RangeInclusive<usize>) -> Option<(&'n str, u32)> {
    let at = name.rfind(mark)?;
    let digits = &name[at + mark.len()..];
    if !width.contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((&name[..at + mark.len() - 1], digits.parse().ok()?))
}

/// The numbers of the parts of `base` (e.g. "Photos.7z") in `folder`, each with its path.
pub fn parts_in(folder: &Path, base: &str) -> Vec<(u32, PathBuf)> {
    let Ok(dir) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut parts: Vec<(u32, PathBuf)> = dir
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            match kind(&name) {
                Kind::SevenZipPart { base: b, number } if b.eq_ignore_ascii_case(base) => Some((number, e.path())),
                _ => None,
            }
        })
        .collect();
    parts.sort();
    parts
}

/// Whether a ZIP in `folder` named `name` is the last piece of a spanned set: a `.z01` lies beside it.
pub fn has_spanned_parts(folder: &Path, name: &str) -> bool {
    let Some(stem) = name.get(..name.len().saturating_sub(4)) else { return false };
    std::fs::read_dir(folder).into_iter().flatten().flatten().any(|e| {
        let other = e.file_name().to_string_lossy().into_owned();
        other.len() == stem.len() + 4 && other.is_char_boundary(stem.len()) && other[..stem.len()] == *stem && other[stem.len()..].eq_ignore_ascii_case(".z01")
    })
}

/// Files read as one, in order, with how far it has been read shared with the progress.
pub struct Joined {
    parts: Vec<(File, u64)>,
    pos: u64,
    size: u64,
    /// The part whose file is already where `pos` says, so reading on needs no seek.
    in_place: Option<usize>,
    read: std::rc::Rc<std::cell::Cell<u64>>,
}

impl Joined {
    pub fn open(paths: &[PathBuf], read: std::rc::Rc<std::cell::Cell<u64>>) -> io::Result<Joined> {
        let mut parts = Vec::new();
        for p in paths {
            let f = File::open(p)?;
            let len = f.metadata()?.len();
            parts.push((f, len));
        }
        let size = parts.iter().map(|(_, l)| l).sum();
        Ok(Joined { parts, pos: 0, size, in_place: None, read })
    }

    pub fn size(&self) -> u64 {
        self.size
    }
}

impl Read for Joined {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut start = 0;
        for (i, (file, len)) in self.parts.iter_mut().enumerate() {
            if self.pos < start + *len {
                if self.in_place != Some(i) {
                    file.seek(SeekFrom::Start(self.pos - start))?;
                    self.in_place = Some(i);
                }
                let want = buf.len().min((start + *len - self.pos) as usize);
                let n = file.read(&mut buf[..want])?;
                self.pos += n as u64;
                self.read.set(self.pos);
                return Ok(n);
            }
            start += *len;
        }
        Ok(0)
    }
}

impl Seek for Joined {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let pos = match to {
            SeekFrom::Start(p) => Some(p),
            SeekFrom::End(d) => self.size.checked_add_signed(d),
            SeekFrom::Current(d) => self.pos.checked_add_signed(d),
        };
        self.pos = pos.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek before the start"))?;
        self.in_place = None;
        self.read.set(self.pos);
        Ok(self.pos)
    }
}
