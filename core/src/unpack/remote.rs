//! Files from inside a zip online (SPECIFICATION.md Part I §22): the zip's list of files read from its end by range,
//! and only the files picked fetched.
//!
//! A zip ends with its central directory, which names every file and where its record (its header and packed data)
//! starts. [`list`] reads it with two small range requests. The picked files' records, fetched in order, followed by a
//! directory naming only them ([`rebuild`]), make a smaller zip of their own, which §20's unpacking then unpacks like
//! any finished archive: its safety rules, its password question and its folder named after the zip.

use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{ACCEPT_ENCODING, IF_RANGE, RANGE};
use serde::{Deserialize, Serialize};

use crate::language::text;
use crate::transfer::{self, Control, Dress, Outcome, Progress};

const END: u32 = 0x0605_4b50;
const END64: u32 = 0x0606_4b50;
const LOCATOR64: u32 = 0x0706_4b50;
const CENTRAL: u32 = 0x0201_4b50;
/// The end record without its comment, zip64's end record, and its locator.
const END_LEN: usize = 22;
const END64_LEN: usize = 56;
const LOCATOR_LEN: usize = 20;
/// The zip's last bytes read first: the end record with the longest comment it can have, and zip64's locator.
const TAIL: u64 = (END_LEN + 65_535 + LOCATOR_LEN) as u64;
/// A list of files longer than this is not read: the zip is downloaded whole.
const DIRECTORY_MOST: u64 = 64 << 20;
/// §20's limit on entries: a zip with more is downloaded whole.
const ENTRIES_MOST: u64 = 100_000;
/// How long one request may take to answer.
const ANSWER: Duration = Duration::from_secs(20);

/// A file inside the zip, as the list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZipFile {
    /// Its place in [`Listing::files`].
    pub index: usize,
    /// Its folders and name.
    pub path: Vec<String>,
    /// Unpacked.
    pub size: u64,
    /// Its record in the zip: `start..end`, what is downloaded for it.
    pub start: u64,
    pub end: u64,
}

impl ZipFile {
    /// The bytes downloaded for it.
    pub fn packed(&self) -> u64 {
        self.end - self.start
    }
}

/// A zip's files, read from its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    /// The zip's size.
    pub size: u64,
    /// The server's ETag or Last-Modified, sent back with each range so a zip changed meanwhile is noticed.
    pub validator: Option<String>,
    /// Where its central directory is: `start..end`.
    pub directory: (u64, u64),
    pub files: Vec<ZipFile>,
}

impl Listing {
    /// Every file's size unpacked.
    pub fn unpacked(&self) -> u64 {
        // Sizes a hostile directory makes up can't add past what a number holds.
        self.files.iter().fold(0u64, |sum, f| sum.saturating_add(f.size))
    }

    /// The files as the torrent's tree takes them, to tick.
    pub fn tree_files(&self) -> Vec<crate::torrent::File> {
        self.files.iter().map(|f| crate::torrent::File { index: f.index, path: f.path.clone(), size: f.size }).collect()
    }

    /// The bytes downloaded for these files.
    pub fn to_download(&self, chosen: &[usize]) -> u64 {
        chosen.iter().filter_map(|&i| self.files.get(i)).map(ZipFile::packed).sum()
    }

    /// What the download keeps of these files: their records, neighbours joined into one range.
    pub fn pick(&self, chosen: &[usize]) -> Pick {
        let mut records: Vec<(u64, u64)> = chosen.iter().filter_map(|&i| self.files.get(i)).map(|f| (f.start, f.end)).collect();
        records.sort_unstable();
        records.dedup();
        let mut ranges: Vec<(u64, u64)> = Vec::new();
        for (start, end) in records {
            match ranges.last_mut() {
                Some(last) if last.1 == start => last.1 = end,
                _ => ranges.push((start, end)),
            }
        }
        Pick { files: chosen.len() as u32, ranges, directory: self.directory, size: self.size, validator: self.validator.clone() }
    }
}

/// The files picked from a zip online, kept with its download: what is fetched for them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    /// How many files were picked.
    pub files: u32,
    /// Their records in the zip, in order, `start..end`.
    pub ranges: Vec<(u64, u64)>,
    /// The zip's central directory, fetched again to name them.
    pub directory: (u64, u64),
    /// The zip's size and validator when it was listed: another size or validator means it changed.
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validator: Option<String>,
}

impl Pick {
    /// The bytes it downloads: the records and the directory.
    pub fn bytes(&self) -> u64 {
        self.records() + (self.directory.1 - self.directory.0)
    }

    /// The records' bytes, the smaller zip's data before its directory.
    fn records(&self) -> u64 {
        self.ranges.iter().map(|(s, e)| e - s).sum()
    }
}

/// Why a zip's files can't be listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unlisted {
    /// The server sends it only whole: it's downloaded whole.
    WholeOnly,
    /// Not a zip, a zip this can't read from its end (split, or with data before it), or no answer: New Download
    /// as for any file.
    Unreadable,
}

fn u16_at(b: &[u8], i: usize) -> Option<u64> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as u64)
}

fn u32_at(b: &[u8], i: usize) -> Option<u64> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as u64)
}

fn u64_at(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?))
}

/// Where the central directory is, from the end records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Directory {
    start: u64,
    len: u64,
    entries: u64,
    /// Where the end record after the directory is: the directory must end there.
    ends_at: u64,
}

/// What the zip's last bytes say. `tail` starts at `tail_at`; zip64's end record may be before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Found(Directory),
    /// Zip64's end record is at this offset, outside the tail.
    Zip64At(u64),
}

/// Finds the end record in the zip's last bytes; `None` when there's none, or the zip spans disks.
fn end(tail: &[u8], tail_at: u64) -> Option<End> {
    // The last one whose comment reaches the end exactly: a comment may hold the signature too.
    let at = (0..=tail.len().checked_sub(END_LEN)?).rev().find(|&i| u32_at(tail, i) == Some(END as u64) && i + END_LEN + u16_at(tail, i + 20).unwrap_or(0) as usize == tail.len())?;
    let (disk, dir_disk) = (u16_at(tail, at + 4)?, u16_at(tail, at + 6)?);
    let (entries, len, start) = (u16_at(tail, at + 10)?, u32_at(tail, at + 12)?, u32_at(tail, at + 16)?);
    let wide = entries == 0xFFFF || len == 0xFFFF_FFFF || start == 0xFFFF_FFFF;
    let locator = at.checked_sub(LOCATOR_LEN).filter(|&l| u32_at(tail, l) == Some(LOCATOR64 as u64));
    if let Some(l) = locator.filter(|_| wide) {
        let record = u64_at(tail, l + 8)?;
        let inside = record.checked_sub(tail_at).map(|i| i as usize).filter(|&i| i + END64_LEN <= l);
        return match inside {
            Some(i) => end64(&tail[i..], record).map(End::Found),
            None => Some(End::Zip64At(record)),
        };
    }
    if disk != 0 || dir_disk != 0 {
        return None;
    }
    Some(End::Found(Directory { start, len, entries, ends_at: tail_at + at as u64 }))
}

/// Zip64's end record, at `at` in the zip.
fn end64(record: &[u8], at: u64) -> Option<Directory> {
    if u32_at(record, 0) != Some(END64 as u64) || u32_at(record, 16) != Some(0) || u32_at(record, 20) != Some(0) {
        return None;
    }
    Some(Directory { entries: u64_at(record, 32)?, len: u64_at(record, 40)?, start: u64_at(record, 48)?, ends_at: at })
}

/// One record of the central directory.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Record {
    name: String,
    size: u64,
    packed: u64,
    /// Where its local record starts in the zip.
    offset: u64,
    /// Where it is in the directory, its length, and where its offset is written (4 bytes, or 8 in zip64's extra).
    at: usize,
    len: usize,
    offset_at: usize,
    offset_wide: bool,
}

/// The directory's records; `None` when it doesn't read as one.
fn records(cd: &[u8]) -> Option<Vec<Record>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < cd.len() {
        if u32_at(cd, at)? != CENTRAL as u64 {
            return None;
        }
        let flags = u16_at(cd, at + 8)?;
        let (mut packed, mut size) = (u32_at(cd, at + 20)?, u32_at(cd, at + 24)?);
        let (name_len, extra_len, comment_len) = (u16_at(cd, at + 28)? as usize, u16_at(cd, at + 30)? as usize, u16_at(cd, at + 32)? as usize);
        let mut offset = u32_at(cd, at + 42)?;
        let (mut offset_at, mut offset_wide) = (at + 42, false);
        let name_at = at + 46;
        let raw = cd.get(name_at..name_at + name_len)?;
        // Bit 11: UTF-8; older zips use the DOS code page, shown here as close as UTF-8 reads it.
        let name = if flags & 0x800 != 0 { String::from_utf8_lossy(raw).into_owned() } else { String::from_utf8(raw.to_vec()).unwrap_or_else(|_| raw.iter().map(|&b| b as char).collect()) };
        // Zip64's extra field holds the values too big for their place, in this order.
        let extra_at = name_at + name_len;
        let extra = cd.get(extra_at..extra_at + extra_len)?;
        let mut e = 0;
        while e + 4 <= extra.len() {
            let (id, len) = (u16_at(extra, e)?, u16_at(extra, e + 2)? as usize);
            if id == 1 {
                let mut f = e + 4;
                if size == 0xFFFF_FFFF {
                    size = u64_at(extra, f)?;
                    f += 8;
                }
                if packed == 0xFFFF_FFFF {
                    packed = u64_at(extra, f)?;
                    f += 8;
                }
                if offset == 0xFFFF_FFFF {
                    offset = u64_at(extra, f)?;
                    offset_at = extra_at + f;
                    offset_wide = true;
                }
                break;
            }
            e += 4 + len;
        }
        let len = 46 + name_len + extra_len + comment_len;
        if at + len > cd.len() {
            return None;
        }
        out.push(Record { name, size, packed, offset, at, len, offset_at, offset_wide });
        at += len;
    }
    Some(out)
}

/// The files the directory `cd` (at `start` in the zip) names, folders and names that would leave the folder left
/// out, as §20 leaves them out; `None` when a record isn't where the directory says, or overlaps another.
fn files(cd: &[u8], start: u64) -> Option<Vec<ZipFile>> {
    let records = records(cd)?;
    // Each record ends where the next one starts, or the directory does: its data descriptor too.
    let mut starts: Vec<u64> = records.iter().map(|r| r.offset).chain(std::iter::once(start)).collect();
    starts.sort_unstable();
    starts.dedup();
    let mut out = Vec::new();
    for r in records {
        let end = *starts.iter().find(|&&s| s > r.offset)?;
        // A local header is 30 bytes and the name at least one; packed data that doesn't fit isn't this zip's.
        if end - r.offset < r.packed.saturating_add(31) {
            return None;
        }
        if r.name.ends_with('/') || r.name.ends_with('\\') {
            continue;
        }
        let Some(path) = super::safety::inside(&r.name) else { continue };
        if path[0] == "__MACOSX" {
            continue;
        }
        out.push(ZipFile { index: out.len(), path, size: r.size, start: r.offset, end });
    }
    Some(out)
}

/// The directory and end records of the smaller zip made of the records in `ranges`, fetched in order: the records
/// of `cd` that are among them, each with its new place.
pub fn rebuild(cd: &[u8], ranges: &[(u64, u64)]) -> Option<Vec<u8>> {
    let mut before = Vec::with_capacity(ranges.len());
    let mut total = 0u64;
    for (s, e) in ranges {
        before.push(total);
        total += e - s;
    }
    let mut out = Vec::new();
    let mut count = 0u64;
    for r in records(cd)? {
        let Some(i) = ranges.iter().position(|&(s, e)| (s..e).contains(&r.offset)) else { continue };
        let new = before[i] + r.offset - ranges[i].0;
        let mut record = cd[r.at..r.at + r.len].to_vec();
        let place = r.offset_at - r.at;
        // Never larger than it was: only records before it are left out.
        if r.offset_wide {
            record[place..place + 8].copy_from_slice(&new.to_le_bytes());
        } else {
            record[place..place + 4].copy_from_slice(&(new as u32).to_le_bytes());
        }
        out.extend_from_slice(&record);
        count += 1;
    }
    let len = out.len() as u64;
    let wide = count >= 0xFFFF || total >= 0xFFFF_FFFF || len >= 0xFFFF_FFFF;
    if wide {
        let at = total + len;
        out.extend_from_slice(&END64.to_le_bytes());
        out.extend_from_slice(&44u64.to_le_bytes());
        out.extend_from_slice(&45u16.to_le_bytes());
        out.extend_from_slice(&45u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&total.to_le_bytes());
        out.extend_from_slice(&LOCATOR64.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&at.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
    }
    let short = |v: u64, most: u64| if wide { most } else { v };
    out.extend_from_slice(&END.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&(short(count, 0xFFFF) as u16).to_le_bytes());
    out.extend_from_slice(&(short(count, 0xFFFF) as u16).to_le_bytes());
    out.extend_from_slice(&(short(len, 0xFFFF_FFFF) as u32).to_le_bytes());
    out.extend_from_slice(&(short(total, 0xFFFF_FFFF) as u32).to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    Some(out)
}

/// How a request for a zip's bytes is sent: its link, its sign-in and the browser's dress.
#[derive(Clone)]
pub(crate) struct Source {
    pub client: reqwest::Client,
    pub url: reqwest::Url,
    pub vault: Arc<crate::vault::Vault>,
    pub dress: Option<Dress>,
}

/// A range's answer, or why there's none.
enum Got {
    Part(reqwest::Response),
    /// The server sent the whole file: it has no ranges, or the zip changed (its validator no longer matches).
    Whole,
    Failed(String),
}

impl Source {
    /// Asks for `start..end` (the rest of the file when `end` is `None`). With `total`, a part of a file of
    /// another size is taken as the whole: the zip changed, which a server with no validator can't say otherwise.
    async fn range(&self, start: u64, end: Option<u64>, validator: Option<&str>, total: Option<u64>) -> Got {
        let range = match end {
            Some(e) => format!("bytes={start}-{}", e - 1),
            None => format!("bytes={start}-"),
        };
        let mut rb = transfer::signed_as(self.client.get(self.url.clone()), &self.url, &self.vault, self.dress.as_ref()).header(RANGE, range).header(ACCEPT_ENCODING, "identity");
        if let Some(v) = validator {
            rb = rb.header(IF_RANGE, v);
        }
        let response = match tokio::time::timeout(ANSWER, rb.send()).await {
            Err(_) => return Got::Failed(text("error.noAnswer")),
            Ok(Err(e)) => return Got::Failed(transfer::error_text(&e)),
            Ok(Ok(r)) => r,
        };
        match response.status() {
            StatusCode::PARTIAL_CONTENT if total.is_some_and(|t| crate::http::content_range_total(response.headers()) != Some(t)) => Got::Whole,
            StatusCode::PARTIAL_CONTENT if crate::http::content_range_start(response.headers()) == Some(start) => Got::Part(response),
            StatusCode::UNAUTHORIZED => Got::Failed(transfer::login_needed()),
            s if s.is_success() => Got::Whole,
            s => Got::Failed(format!("{} {}", s.as_u16(), s.canonical_reason().unwrap_or("")).trim().to_string()),
        }
    }

    /// `start..end` read whole, for the small parts read to list the files.
    async fn bytes(&self, start: u64, end: u64, validator: Option<&str>, total: u64) -> Result<Vec<u8>, Got> {
        match self.range(start, Some(end), validator, Some(total)).await {
            Got::Part(r) => {
                let body = tokio::time::timeout(ANSWER * 3, r.bytes()).await.map_err(|_| Got::Failed(text("error.noAnswer")))?.map_err(|e| Got::Failed(transfer::error_text(&e)))?;
                if body.len() as u64 != end - start {
                    return Err(Got::Failed(text("zip.cutShort")));
                }
                Ok(body.to_vec())
            }
            other => Err(other),
        }
    }
}

/// Reads the list of files of the zip at `source`, `size` bytes long, from its end.
pub(crate) async fn list(source: &Source, size: u64) -> Result<Listing, Unlisted> {
    // Shorter than an end record: no zip, and nothing to ask for.
    if size < END_LEN as u64 {
        return Err(Unlisted::Unreadable);
    }
    let tail_at = size.saturating_sub(TAIL);
    let first = match source.range(tail_at, Some(size), None, None).await {
        Got::Part(r) => r,
        Got::Whole => return Err(Unlisted::WholeOnly),
        Got::Failed(_) => return Err(Unlisted::Unreadable),
    };
    if crate::http::content_range_total(first.headers()) != Some(size) {
        return Err(Unlisted::Unreadable);
    }
    let validator = crate::http::validator(first.headers());
    let v = validator.as_deref();
    let tail = first.bytes().await.map_err(|_| Unlisted::Unreadable)?;
    let read = |got: Got| match got {
        Got::Whole => Unlisted::WholeOnly,
        _ => Unlisted::Unreadable,
    };
    let dir = match end(&tail, tail_at).ok_or(Unlisted::Unreadable)? {
        End::Found(d) => d,
        End::Zip64At(at) => {
            let record = source.bytes(at, at.checked_add(END64_LEN as u64).filter(|&e| e <= size).ok_or(Unlisted::Unreadable)?, v, size).await.map_err(read)?;
            end64(&record, at).ok_or(Unlisted::Unreadable)?
        }
    };
    // Data before the zip (a self-extracting program) moves every offset: such a zip is downloaded whole.
    let dir_end = dir.start.checked_add(dir.len).filter(|&e| e == dir.ends_at).ok_or(Unlisted::Unreadable)?;
    if dir.len > DIRECTORY_MOST || dir.entries > ENTRIES_MOST || dir.entries == 0 {
        return Err(Unlisted::Unreadable);
    }
    let cd = match dir.start.checked_sub(tail_at) {
        Some(i) if dir_end - tail_at <= tail.len() as u64 => tail[i as usize..(dir_end - tail_at) as usize].to_vec(),
        _ => source.bytes(dir.start, dir_end, v, size).await.map_err(read)?,
    };
    let files = files(&cd, dir.start).ok_or(Unlisted::Unreadable)?;
    if files.is_empty() {
        return Err(Unlisted::Unreadable);
    }
    Ok(Listing { size, validator, directory: (dir.start, dir_end), files })
}

/// Downloads a pick into `part` and makes it the smaller zip `dest`. A paused one goes on from what `part` holds;
/// every range sends the zip's validator, so a zip changed meanwhile fails rather than mixing two zips.
pub(crate) async fn fetch(source: &Source, pick: &Pick, dest: &Path, limits: &[Arc<crate::limit::Limiter>], progress: &Progress, control: &Control, retries: u32) -> Outcome {
    let mut stop = control.begin();
    let part = transfer::part_path(dest);
    progress.size.store(pick.bytes(), Ordering::SeqCst);
    progress.resumable.store(true, Ordering::SeqCst);
    progress.allowed.store(1, Ordering::SeqCst);
    let v = pick.validator.as_deref();
    let failed = |reason: String, may_pass: bool| {
        progress.may_pass.store(may_pass, Ordering::SeqCst);
        Outcome::Failed(reason)
    };
    let changed = || failed(text("zip.changed"), false);
    // The directory first: it's small, and a zip changed since it was listed fails before anything else is fetched.
    let mut tries = 0;
    let cd = loop {
        match source.bytes(pick.directory.0, pick.directory.1, v, pick.size).await {
            Ok(cd) => break cd,
            Err(Got::Whole) => return changed(),
            Err(Got::Failed(_)) if tries < retries => {
                tries += 1;
                if let Some(o) = wait(&mut stop, tries).await {
                    return o;
                }
            }
            Err(Got::Failed(e)) => return failed(e, true),
            Err(Got::Part(_)) => unreachable!("bytes() reads a part whole"),
        }
    };
    let Some(directory) = rebuild(&cd, &pick.ranges) else { return failed(text("zip.unreadable"), false) };
    let mut file = match std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&part) {
        Ok(f) => f,
        Err(e) => return failed(e.to_string(), false),
    };
    let records = pick.records();
    let mut have = file.metadata().map(|m| m.len()).unwrap_or(0);
    // The directory was written, and the file not named yet: write it again.
    if have > records {
        if let Err(e) = file.set_len(records) {
            return failed(e.to_string(), false);
        }
        have = records;
    }
    if let Err(e) = file.seek(SeekFrom::Start(have)) {
        return failed(e.to_string(), false);
    }
    let dir_len = pick.directory.1 - pick.directory.0;
    progress.downloaded.store(dir_len + have, Ordering::SeqCst);
    let mut done = 0u64;
    for &(s, e) in &pick.ranges {
        let len = e - s;
        if done + len <= have {
            done += len;
            continue;
        }
        let mut from = s + have.saturating_sub(done);
        let mut tries = 0;
        while from < e {
            let response = match source.range(from, Some(e), v, Some(pick.size)).await {
                Got::Part(r) => r,
                Got::Whole => return changed(),
                Got::Failed(reason) => {
                    tries += 1;
                    if tries > retries {
                        return failed(reason, true);
                    }
                    if let Some(o) = wait(&mut stop, tries).await {
                        return o;
                    }
                    continue;
                }
            };
            progress.active.store(1, Ordering::SeqCst);
            progress.peak.fetch_max(1, Ordering::SeqCst);
            let mut response = response;
            loop {
                let chunk = tokio::select! {
                    c = tokio::time::timeout(ANSWER, response.chunk()) => c,
                    _ = stop.changed() => {
                        progress.active.store(0, Ordering::SeqCst);
                        let _ = file.flush();
                        return transfer::stop_outcome(&stop).unwrap_or(Outcome::Paused);
                    }
                };
                match chunk {
                    Ok(Ok(Some(bytes))) => {
                        // Never past the record: a server that sends more is cut where it should end.
                        let take = (bytes.len() as u64).min(e - from) as usize;
                        if let Err(err) = file.write_all(&bytes[..take]) {
                            progress.active.store(0, Ordering::SeqCst);
                            return failed(err.to_string(), false);
                        }
                        from += take as u64;
                        progress.downloaded.fetch_add(take as u64, Ordering::SeqCst);
                        for l in limits {
                            let pause = l.take(take);
                            if !pause.is_zero() {
                                tokio::time::sleep(pause).await;
                            }
                        }
                        if let Some(o) = transfer::stop_outcome(&stop) {
                            progress.active.store(0, Ordering::SeqCst);
                            let _ = file.flush();
                            return o;
                        }
                        if from >= e {
                            break;
                        }
                    }
                    // Cut short or stalled: ask again from where it stopped.
                    Ok(Ok(None)) | Ok(Err(_)) | Err(_) => break,
                }
            }
            progress.active.store(0, Ordering::SeqCst);
            if from < e {
                tries += 1;
                if tries > retries {
                    return failed(text("zip.cutShort"), true);
                }
                if let Some(o) = wait(&mut stop, tries).await {
                    return o;
                }
            }
        }
        done += len;
    }
    progress.finishing.store(true, Ordering::SeqCst);
    let named = (|| -> std::io::Result<PathBuf> {
        file.write_all(&directory)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&part, dest)?;
        Ok(dest.to_path_buf())
    })();
    match named {
        Ok(path) => Outcome::Finished(path),
        Err(e) => failed(e.to_string(), false),
    }
}

/// Waits before try `n` again (1 s, 2 s, 4 s… up to 30 s); what it ends with when it's told to stop meanwhile.
async fn wait(stop: &mut tokio::sync::watch::Receiver<u8>, n: u32) -> Option<Outcome> {
    let pause = Duration::from_secs((1u64 << n.saturating_sub(1).min(5)).min(30));
    tokio::select! {
        _ = tokio::time::sleep(pause) => transfer::stop_outcome(stop),
        _ = stop.changed() => Some(transfer::stop_outcome(stop).unwrap_or(Outcome::Paused)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};

    /// A zip made by the zip crate: `names` with `size` bytes each, stored or deflated.
    fn zip_of(names: &[&str], size: usize, zip64: bool) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (i, n) in names.iter().enumerate() {
            let method = if i % 2 == 0 { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
            let o = zip::write::SimpleFileOptions::default().compression_method(method).large_file(zip64);
            if n.ends_with('/') {
                w.add_directory(*n, o).unwrap();
            } else {
                w.start_file(*n, o).unwrap();
                w.write_all(&vec![b'a' + i as u8; size]).unwrap();
            }
        }
        w.finish().unwrap().into_inner()
    }

    /// A directory record for "a" whose zip64 extra field says it holds `packed` bytes, at offset 0.
    fn record_packed(packed: u64) -> Vec<u8> {
        let mut r = Vec::new();
        r.extend((CENTRAL as u32).to_le_bytes());
        r.extend([0u8; 16]);
        r.extend(0xFFFF_FFFFu32.to_le_bytes());
        r.extend(0xFFFF_FFFFu32.to_le_bytes());
        r.extend(1u16.to_le_bytes());
        r.extend(20u16.to_le_bytes());
        r.extend([0u8; 10]);
        r.extend(0u32.to_le_bytes());
        r.push(b'a');
        r.extend(1u16.to_le_bytes());
        r.extend(16u16.to_le_bytes());
        r.extend(10u64.to_le_bytes());
        r.extend(packed.to_le_bytes());
        r
    }

    #[test]
    fn a_record_claiming_almost_every_byte_there_is_isnt_read_as_a_file() {
        assert_eq!(records(&record_packed(5)).unwrap()[0].packed, 5, "the record reads as made");
        assert!(files(&record_packed(u64::MAX - 5), 1_000).is_none());
    }

    fn listing(zip: &[u8]) -> Vec<ZipFile> {
        let tail_at = (zip.len() as u64).saturating_sub(TAIL);
        let Some(End::Found(d)) = end(&zip[tail_at as usize..], tail_at) else { panic!("no end record") };
        files(&zip[d.start as usize..(d.start + d.len) as usize], d.start).unwrap()
    }

    /// The smaller zip of the files at `chosen`, as `fetch` makes it.
    fn smaller(zip: &[u8], chosen: &[usize]) -> Vec<u8> {
        let tail_at = (zip.len() as u64).saturating_sub(TAIL);
        let Some(End::Found(d)) = end(&zip[tail_at as usize..], tail_at) else { panic!() };
        let files = listing(zip);
        let l = Listing { size: zip.len() as u64, validator: None, directory: (d.start, d.start + d.len), files };
        let pick = l.pick(chosen);
        let mut out = Vec::new();
        for (s, e) in &pick.ranges {
            out.extend_from_slice(&zip[*s as usize..*e as usize]);
        }
        out.extend(rebuild(&zip[d.start as usize..(d.start + d.len) as usize], &pick.ranges).unwrap());
        out
    }

    fn contents(zip: Vec<u8>) -> Vec<(String, Vec<u8>)> {
        let mut a = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
        (0..a.len())
            .map(|i| {
                let mut f = a.by_index(i).unwrap();
                let mut data = Vec::new();
                f.read_to_end(&mut data).unwrap();
                (f.name().unwrap().to_string(), data)
            })
            .collect()
    }

    #[test]
    fn the_files_are_listed_with_their_records_folders_left_out() {
        let zip = zip_of(&["a.txt", "docs/", "docs/b.txt", "../evil.txt", "__MACOSX/._a.txt", "c.bin"], 1000, false);
        let files = listing(&zip);
        let names: Vec<String> = files.iter().map(|f| f.path.join("/")).collect();
        assert_eq!(names, ["a.txt", "docs/b.txt", "c.bin"]);
        assert!(files.iter().all(|f| f.size == 1000));
        // Each record ends where the next one starts.
        assert!(files.windows(2).all(|w| w[0].end <= w[1].start));
        assert_eq!(files.iter().map(|f| f.index).collect::<Vec<_>>(), [0, 1, 2]);
    }

    #[test]
    fn the_picked_files_make_a_zip_of_their_own() {
        let zip = zip_of(&["a.txt", "b.txt", "c.txt", "d.txt"], 5000, false);
        let got = contents(smaller(&zip, &[1, 3]));
        assert_eq!(got, [("b.txt".to_string(), vec![b'b'; 5000]), ("d.txt".to_string(), vec![b'd'; 5000])]);
        // Neighbours are fetched as one range.
        let files = listing(&zip);
        let l = Listing { size: zip.len() as u64, validator: None, directory: (0, 0), files };
        assert_eq!(l.pick(&[1, 2]).ranges.len(), 1);
        assert_eq!(l.pick(&[0, 2]).ranges.len(), 2);
        assert_eq!(l.pick(&[2, 0]).files, 2);
    }

    #[test]
    fn a_zip64_zip_is_read_and_rebuilt() {
        let zip = zip_of(&["a.txt", "b.txt", "c.txt"], 300, true);
        assert_eq!(listing(&zip).len(), 3);
        let got = contents(smaller(&zip, &[2]));
        assert_eq!(got, [("c.txt".to_string(), vec![b'c'; 300])]);
    }

    #[test]
    fn a_comment_holding_the_end_signature_isnt_taken_for_the_end() {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        w.start_file("a.txt", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"hello").unwrap();
        let mut comment = b"PK\x05\x06".to_vec();
        comment.extend_from_slice(&[0; 30]);
        w.set_raw_comment(comment.into()).unwrap();
        let zip = w.finish().unwrap().into_inner();
        assert_eq!(listing(&zip).len(), 1);
    }

    #[test]
    fn a_zip_with_the_longest_comment_is_still_listed() {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        w.start_file("a.txt", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"hello").unwrap();
        w.set_raw_comment(vec![b'x'; 65_535].into()).unwrap();
        let zip = w.finish().unwrap().into_inner();
        assert_eq!(listing(&zip).len(), 1);
    }

    #[test]
    fn a_files_download_is_its_record_and_the_tree_shows_every_file() {
        let zip = zip_of(&["a.txt", "b.txt", "c.txt"], 1000, false);
        let files = listing(&zip);
        // b.txt is deflated: its record is its 30-byte header, its name and fewer bytes than it holds.
        let b = &files[1];
        assert!(b.start > 0);
        assert_eq!(b.packed(), b.end - b.start);
        assert!(b.packed() < 1000 && b.packed() > 30, "b.txt's record is {} bytes", b.packed());
        let l = Listing { size: zip.len() as u64, validator: None, directory: (0, 0), files: files.clone() };
        assert_eq!(l.to_download(&[0, 2]), files[0].packed() + files[2].packed());
        let tree: Vec<(usize, String, u64)> = l.tree_files().into_iter().map(|f| (f.index, f.path.join("/"), f.size)).collect();
        assert_eq!(tree, [(0, "a.txt".to_string(), 1000), (1, "b.txt".to_string(), 1000), (2, "c.txt".to_string(), 1000)]);
    }

    /// A central directory record made by hand.
    fn central(name: &[u8], flags: u16, packed: u32, size: u32, offset: u32, extra: &[u8], comment: &[u8]) -> Vec<u8> {
        let mut r = CENTRAL.to_le_bytes().to_vec();
        r.extend([20, 0, 20, 0]);
        r.extend(flags.to_le_bytes());
        r.extend([0u8; 10]);
        r.extend(packed.to_le_bytes());
        r.extend(size.to_le_bytes());
        for len in [name.len(), extra.len(), comment.len()] {
            r.extend((len as u16).to_le_bytes());
        }
        r.extend([0u8; 8]);
        r.extend(offset.to_le_bytes());
        r.extend(name);
        r.extend(extra);
        r.extend(comment);
        r
    }

    /// Zip64's extra field holding `values`.
    fn zip64_extra(values: &[u64]) -> Vec<u8> {
        let mut e = 1u16.to_le_bytes().to_vec();
        e.extend(((values.len() * 8) as u16).to_le_bytes());
        values.iter().for_each(|v| e.extend(v.to_le_bytes()));
        e
    }

    fn end_record(entries: u16, len: u32, start: u32, disk: u16, dir_disk: u16) -> Vec<u8> {
        let mut r = END.to_le_bytes().to_vec();
        r.extend(disk.to_le_bytes());
        r.extend(dir_disk.to_le_bytes());
        r.extend(entries.to_le_bytes());
        r.extend(entries.to_le_bytes());
        r.extend(len.to_le_bytes());
        r.extend(start.to_le_bytes());
        r.extend([0, 0]);
        r
    }

    fn end64_record(entries: u64, len: u64, start: u64, disk: u32, dir_disk: u32) -> Vec<u8> {
        let mut r = END64.to_le_bytes().to_vec();
        r.extend(44u64.to_le_bytes());
        r.extend([45, 0, 45, 0]);
        r.extend(disk.to_le_bytes());
        r.extend(dir_disk.to_le_bytes());
        r.extend(entries.to_le_bytes());
        r.extend(entries.to_le_bytes());
        r.extend(len.to_le_bytes());
        r.extend(start.to_le_bytes());
        r
    }

    fn locator(record: u64) -> Vec<u8> {
        let mut r = LOCATOR64.to_le_bytes().to_vec();
        r.extend(0u32.to_le_bytes());
        r.extend(record.to_le_bytes());
        r.extend(1u32.to_le_bytes());
        r
    }

    #[test]
    fn a_pick_downloads_its_records_and_the_directory() {
        let pick = Pick { files: 2, ranges: vec![(10, 30), (50, 60)], directory: (100, 140), size: 200, validator: None };
        assert_eq!(pick.records(), 30);
        assert_eq!(pick.bytes(), 70);
    }

    #[test]
    fn the_end_records_own_values_are_read_when_none_is_too_big_for_it() {
        let mut tail = vec![0u8; 50];
        tail.extend(end_record(3, 100, 7, 0, 0));
        assert_eq!(end(&tail, 1000), Some(End::Found(Directory { start: 7, len: 100, entries: 3, ends_at: 1050 })));
        // Zip64's records may be there too: they're read only for a value its place can't hold.
        let mut tail = end64_record(9, 11, 13, 0, 0);
        tail.extend(locator(1000));
        tail.extend(end_record(3, 100, 7, 0, 0));
        assert_eq!(end(&tail, 1000), Some(End::Found(Directory { start: 7, len: 100, entries: 3, ends_at: 1076 })));
        // Too big, and no zip64 locator: the values stand as written (and the directory then isn't where they say).
        let mut tail = vec![0u8; 40];
        tail.extend(end_record(0xFFFF, 100, 7, 0, 0));
        assert_eq!(end(&tail, 0), Some(End::Found(Directory { start: 7, len: 100, entries: 0xFFFF, ends_at: 40 })));
    }

    #[test]
    fn any_value_too_big_for_the_end_record_is_read_from_zip64s() {
        for (entries, len, start) in [(0xFFFF, 100, 7), (3, 0xFFFF_FFFF, 7), (3, 100, 0xFFFF_FFFF)] {
            let mut tail = vec![0u8; 16];
            tail.extend(end64_record(3, 100, 7, 0, 0));
            tail.extend(locator(1016));
            tail.extend(end_record(entries, len, start, 0, 0));
            assert_eq!(end(&tail, 1000), Some(End::Found(Directory { start: 7, len: 100, entries: 3, ends_at: 1016 })), "{entries} {len} {start}");
        }
        // Zip64's end record before the bytes read, or not wholly before its locator: it's fetched on its own.
        for record in [500, 1016 + 56 + 1] {
            let mut tail = vec![0u8; 16];
            tail.extend(end64_record(3, 100, 7, 0, 0));
            tail.extend(locator(record));
            tail.extend(end_record(0xFFFF, 100, 7, 0, 0));
            assert_eq!(end(&tail, 1000), Some(End::Zip64At(record)));
        }
    }

    #[test]
    fn a_zip_on_several_disks_has_no_end_read() {
        for (disk, dir_disk) in [(1, 0), (0, 1)] {
            let mut tail = vec![0u8; 30];
            tail.extend(end_record(3, 100, 7, disk, dir_disk));
            assert_eq!(end(&tail, 0), None);
        }
        let ok = end64_record(3, 100, 7, 0, 0);
        assert_eq!(end64(&ok, 5), Some(Directory { start: 7, len: 100, entries: 3, ends_at: 5 }));
        assert_eq!(end64(&end64_record(3, 100, 7, 1, 0), 5), None);
        assert_eq!(end64(&end64_record(3, 100, 7, 0, 1), 5), None);
        let mut other = ok.clone();
        other[0] = b'X';
        assert_eq!(end64(&other, 5), None);
    }

    #[test]
    fn names_are_utf8_only_when_the_record_says_so() {
        let mut cd = central(b"c\xE9", 0, 1, 1, 0, &[], &[]);
        cd.extend(central(b"c\xE9", 0x800, 1, 1, 40, &[], &[]));
        let names: Vec<String> = records(&cd).unwrap().into_iter().map(|r| r.name).collect();
        assert_eq!(names, ["c\u{e9}", "c\u{fffd}"]);
    }

    #[test]
    fn zip64s_values_are_read_past_other_extra_fields_and_a_comment_ends_the_record() {
        let mut extra = vec![0x55, 0x54, 5, 0, 1, 2, 3, 4, 5];
        extra.extend(zip64_extra(&[10, 20, 30]));
        let mut cd = central(b"a", 0, 0xFFFF_FFFF, 0xFFFF_FFFF, 0xFFFF_FFFF, &extra, b"note");
        let first = cd.len();
        cd.extend(central(b"b", 0, 1, 1, 40, &[], &[]));
        let r = records(&cd).unwrap();
        assert_eq!((r[0].size, r[0].packed, r[0].offset, r[0].offset_wide), (10, 20, 30, true));
        // The offset's place: after the name, the other field (9 bytes), zip64's header and the two sizes.
        assert_eq!(r[0].offset_at, 46 + 1 + 9 + 4 + 16);
        assert_eq!((r[0].len, r[1].at, r[1].name.as_str(), r[1].offset), (first, first, "b", 40));
    }

    #[test]
    fn a_record_too_short_for_its_packed_data_isnt_this_zips() {
        // A 30-byte header, a one-byte name and 10 bytes: 41 bytes from offset 100.
        let cd = central(b"a", 0, 10, 10, 100, &[], &[]);
        assert_eq!(files(&cd, 141).unwrap()[0].end, 141);
        assert_eq!(files(&cd, 140), None);
    }

    /// The smaller zip's directory records and its end: the records and what follows them.
    fn split(out: &[u8], records_len: usize) -> (Vec<Record>, &[u8]) {
        (records(&out[..records_len]).unwrap(), &out[records_len..])
    }

    #[test]
    fn a_small_rebuilt_zip_ends_with_the_plain_end_record() {
        let mut cd = central(b"a", 0, 10, 10, 100, &[], &[]);
        cd.extend(central(b"b", 0, 10, 10, 141, &[], &[]));
        let out = rebuild(&cd, &[(141, 182)]).unwrap();
        let (r, end) = split(&out, 47);
        assert_eq!((r.len(), r[0].name.as_str(), r[0].offset), (1, "b", 0));
        assert_eq!(end, end_record(1, 47, 41, 0, 0));
    }

    #[test]
    fn an_offset_in_zip64s_field_is_rewritten_there() {
        let cd = central(b"a", 0, 10, 10, 0xFFFF_FFFF, &zip64_extra(&[5000]), &[]);
        let out = rebuild(&cd, &[(4000, 4010), (5000, 5041)]).unwrap();
        let (r, _) = split(&out, cd.len());
        assert_eq!((r[0].offset, r[0].offset_wide), (10, true));
    }

    #[test]
    fn a_rebuilt_zip_too_big_for_the_end_record_gets_zip64s() {
        // Past 4 GB of records.
        let cd = central(b"a", 0, 10, 10, 0, &[], &[]);
        let total = 0x1_0000_0000u64;
        let out = rebuild(&cd, &[(0, total)]).unwrap();
        let (_, end) = split(&out, 47);
        let mut want = end64_record(1, 47, total, 0, 0);
        want.extend(locator(total + 47));
        want.extend(end_record(0xFFFF, 0xFFFF_FFFF, 0xFFFF_FFFF, 0, 0));
        assert_eq!(end, want);
        // 65,535 files.
        let mut cd = Vec::new();
        for i in 0..0xFFFFu32 {
            cd.extend(central(b"a", 0, 1, 1, i * 32, &[], &[]));
        }
        let out = rebuild(&cd, &[(0, 0xFFFF * 32)]).unwrap();
        assert_eq!(out[cd.len()..cd.len() + 56], end64_record(0xFFFF, cd.len() as u64, 0xFFFF * 32, 0, 0));
    }

    #[test]
    fn what_isnt_a_zip_has_no_end() {
        assert_eq!(end(b"just some text, not a zip at all", 0), None);
        assert_eq!(end(&[], 0), None);
        // A directory record cut short doesn't read.
        let zip = zip_of(&["a.txt"], 10, false);
        let tail_at = 0;
        let Some(End::Found(d)) = end(&zip, tail_at) else { panic!() };
        assert_eq!(records(&zip[d.start as usize..(d.start + d.len - 1) as usize]), None);
    }

    // Listing and fetching against a server of the test's own, which answers each request as told.

    /// How the server answers one request for a range.
    #[derive(Clone, Copy)]
    enum Answer {
        Part,
        /// 200 and the whole file.
        Whole,
        Fail,
        /// The part's headers, then only this many bytes of it.
        Cut(usize),
        /// The part, then this many bytes more.
        Over(usize),
    }

    struct Served {
        url: String,
        requests: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl Served {
        fn requests(&self) -> usize {
            self.requests.load(Ordering::SeqCst)
        }
    }

    /// Serves `data` with ranges and an ETag; request `n` (counted from 0) is answered `answer(n)`.
    fn serve(data: Vec<u8>, answer: impl Fn(usize) -> Answer + Send + Sync + 'static) -> Served {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a.zip", l.local_addr().unwrap());
        let requests = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (count, data, answer) = (requests.clone(), Arc::new(data), Arc::new(answer));
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let (count, data, answer) = (count.clone(), data.clone(), answer.clone());
                std::thread::spawn(move || {
                    let (mut head, mut b) = (Vec::new(), [0u8; 1]);
                    while !head.ends_with(b"\r\n\r\n") {
                        match s.read(&mut b) {
                            Ok(1) => head.push(b[0]),
                            _ => return,
                        }
                    }
                    let head = String::from_utf8_lossy(&head).to_lowercase();
                    let range = head.lines().find_map(|l| l.strip_prefix("range: bytes=")).unwrap_or("0-").trim().to_string();
                    let (a, z) = range.split_once('-').unwrap();
                    let start: usize = a.parse().unwrap();
                    let end = if z.is_empty() { data.len() } else { (z.parse::<usize>().unwrap() + 1).min(data.len()) };
                    let part = &data[start..end];
                    let ranged = |len: usize| format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{}/{}\r\nETag: \"v\"\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n", end - 1, data.len());
                    let (head, body): (String, Vec<u8>) = match answer(count.fetch_add(1, Ordering::SeqCst)) {
                        Answer::Part => (ranged(part.len()), part.to_vec()),
                        Answer::Whole => (format!("HTTP/1.1 200 OK\r\nETag: \"v\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", data.len()), data.to_vec()),
                        Answer::Fail => ("HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(), Vec::new()),
                        Answer::Cut(n) => (ranged(part.len()), part[..n].to_vec()),
                        Answer::Over(n) => (ranged(part.len() + n), [part, &vec![0xEE; n]].concat()),
                    };
                    let _ = s.write_all(head.as_bytes());
                    let _ = s.write_all(&body);
                });
            }
        });
        Served { url, requests }
    }

    fn source(url: &str) -> Source {
        Source { client: crate::http::client(), url: url.parse().unwrap(), vault: Arc::new(crate::vault::Vault::default()), dress: None }
    }

    async fn list_served(zip: &[u8], answer: impl Fn(usize) -> Answer + Send + Sync + 'static) -> (Result<Listing, Unlisted>, usize) {
        let s = serve(zip.to_vec(), answer);
        let listed = list(&source(&s.url), zip.len() as u64).await;
        (listed, s.requests())
    }

    /// A zip of one empty record "a" at 0 whose end says it has `entries` (through zip64's records), and a comment
    /// of `comment` bytes after its end record.
    fn zip64_of(entries: u64, comment: u16) -> Vec<u8> {
        let mut zip = vec![0u8; 31];
        let cd = central(b"a", 0, 0, 0, 0, &[], &[]);
        let at = (31 + cd.len()) as u64;
        zip.extend(&cd);
        zip.extend(end64_record(entries, cd.len() as u64, 31, 0, 0));
        zip.extend(locator(at));
        let mut end = end_record(0xFFFF, 0xFFFF_FFFF, 0xFFFF_FFFF, 0, 0);
        end[20..22].copy_from_slice(&comment.to_le_bytes());
        zip.extend(end);
        zip.extend(vec![0u8; comment as usize]);
        zip
    }

    /// A zip whose directory is `len` bytes: records of "a" at 0 made long by their comments.
    fn zip_with_directory(len: u64) -> Vec<u8> {
        let mut zip = vec![0u8; 31];
        let mut left = len as usize;
        while left > 0 {
            // The last record takes what's left; the one before leaves it at least a record's 47 bytes.
            let comment = if left - 47 <= 65_535 { left - 47 } else { (left - 94).min(65_535) };
            let r = central(b"a", 0, 0, 0, 0, &[], &vec![0u8; comment]);
            left -= r.len();
            zip.extend(r);
        }
        zip.extend(end_record(1, len as u32, 31, 0, 0));
        zip
    }

    #[tokio::test]
    async fn a_directory_inside_the_tail_is_read_from_it() {
        // Longer than the tail, so the tail starts after the zip's start.
        let zip = zip_of(&["a.txt", "b.txt", "c.txt"], 40_000, false);
        assert!(zip.len() as u64 > TAIL);
        let (listed, requests) = list_served(&zip, |_| Answer::Part).await;
        assert_eq!(listed.unwrap().files.len(), 3);
        assert_eq!(requests, 1, "the directory came with the tail");
    }

    #[tokio::test]
    async fn zip64s_end_record_before_the_tail_is_asked_for() {
        // The longest comment puts zip64's end record before the tail.
        let zip = zip64_of(1, 65_535);
        let (listed, requests) = list_served(&zip, |_| Answer::Part).await;
        let listed = listed.unwrap();
        assert_eq!((listed.directory, listed.files.len()), ((31, 78), 1));
        assert_eq!(requests, 3, "the tail, zip64's end record, the directory");
        // A server that sends the whole file for it has no ranges after all.
        let (listed, _) = list_served(&zip, |n| if n == 1 { Answer::Whole } else { Answer::Part }).await;
        assert_eq!(listed.unwrap_err(), Unlisted::WholeOnly);
        let (listed, _) = list_served(&zip, |n| if n == 2 { Answer::Whole } else { Answer::Part }).await;
        assert_eq!(listed.unwrap_err(), Unlisted::WholeOnly);
    }

    #[tokio::test]
    async fn a_zip_naming_too_many_or_no_entries_is_downloaded_whole() {
        assert!(list_served(&zip64_of(ENTRIES_MOST, 0), |_| Answer::Part).await.0.is_ok());
        assert_eq!(list_served(&zip64_of(ENTRIES_MOST + 1, 0), |_| Answer::Part).await.0.unwrap_err(), Unlisted::Unreadable);
        // A record there, and the end saying none.
        let mut zip = vec![0u8; 31];
        zip.extend(central(b"a", 0, 0, 0, 0, &[], &[]));
        zip.extend(end_record(0, 47, 31, 0, 0));
        assert_eq!(list_served(&zip, |_| Answer::Part).await.0.unwrap_err(), Unlisted::Unreadable);
    }

    #[tokio::test]
    async fn a_directory_longer_than_the_most_is_downloaded_whole() {
        let zip = zip_with_directory(DIRECTORY_MOST);
        let (listed, _) = list_served(&zip, |_| Answer::Part).await;
        assert_eq!(listed.unwrap().directory, (31, 31 + DIRECTORY_MOST));
        let zip = zip_with_directory(DIRECTORY_MOST + 1);
        let (listed, requests) = list_served(&zip, |_| Answer::Part).await;
        assert_eq!(listed.unwrap_err(), Unlisted::Unreadable);
        assert_eq!(requests, 1, "the directory isn't fetched");
    }

    /// Five files of 1,000 bytes, every other one stored, and the pick of the third and fifth: two stored records,
    /// neither at the zip's start.
    async fn picked() -> (Vec<u8>, Pick) {
        let zip = zip_of(&["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"], 1000, false);
        let listing = list_served(&zip, |_| Answer::Part).await.0.unwrap();
        let pick = listing.pick(&[2, 4]);
        assert_eq!(pick.ranges.len(), 2);
        assert!(pick.ranges[0].0 > 0);
        (zip, pick)
    }

    /// The smaller zip `pick` makes of `zip`.
    fn made(zip: &[u8], pick: &Pick) -> Vec<u8> {
        let mut out: Vec<u8> = pick.ranges.iter().flat_map(|&(s, e)| zip[s as usize..e as usize].to_vec()).collect();
        out.extend(rebuild(&zip[pick.directory.0 as usize..pick.directory.1 as usize], &pick.ranges).unwrap());
        out
    }

    struct Fetched {
        outcome: Outcome,
        file: Option<Vec<u8>>,
        requests: usize,
        downloaded: u64,
        took: Duration,
    }

    /// Fetches `pick` of `zip` into a folder of its own, its part holding `part` first, from a server answering
    /// request `n` (the directory is request 0) `answer(n)`.
    async fn fetch_served(zip: &[u8], pick: &Pick, part: &[u8], retries: u32, limits: &[Arc<crate::limit::Limiter>], control: &Control, answer: impl Fn(usize) -> Answer + Send + Sync + 'static) -> Fetched {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("hd-remote-fetch-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("a.zip");
        if !part.is_empty() {
            std::fs::write(transfer::part_path(&dest), part).unwrap();
        }
        let s = serve(zip.to_vec(), answer);
        let progress = Progress::new();
        let began = std::time::Instant::now();
        let outcome = tokio::time::timeout(Duration::from_secs(40), fetch(&source(&s.url), pick, &dest, limits, &progress, control, retries)).await.expect("the fetch gives up in time");
        let took = began.elapsed();
        let file = std::fs::read(&dest).ok();
        let _ = std::fs::remove_dir_all(&dir);
        Fetched { outcome, file, requests: s.requests(), downloaded: progress.downloaded.load(Ordering::SeqCst), took }
    }

    #[tokio::test]
    async fn a_pick_is_fetched_after_a_failure_at_each_step() {
        let (zip, pick) = picked().await;
        let control = transfer::control();
        // The directory fails, then the first record, then the second is cut short: one retry each is enough.
        let f = fetch_served(&zip, &pick, &[], 1, &[], &control, |n| match n {
            0 | 2 => Answer::Fail,
            4 => Answer::Cut(300),
            _ => Answer::Part,
        })
        .await;
        assert!(matches!(f.outcome, Outcome::Finished(_)), "{:?}", f.outcome);
        assert_eq!(f.file.unwrap(), made(&zip, &pick));
        assert_eq!(f.requests, 6);
        assert_eq!(f.downloaded, pick.bytes());
        // With no retries, nothing fails and nothing is asked twice.
        let f = fetch_served(&zip, &pick, &[], 0, &[], &control, |_| Answer::Part).await;
        assert!(matches!(f.outcome, Outcome::Finished(_)), "{:?}", f.outcome);
        assert_eq!(f.requests, 3);
    }

    #[tokio::test]
    async fn a_pick_that_keeps_failing_fails_after_its_retries() {
        let (zip, pick) = picked().await;
        let control = transfer::control();
        let f = fetch_served(&zip, &pick, &[], 1, &[], &control, |_| Answer::Fail).await;
        assert!(matches!(f.outcome, Outcome::Failed(_)), "{:?}", f.outcome);
        assert_eq!(f.requests, 2, "the directory, tried twice");
        let f = fetch_served(&zip, &pick, &[], 1, &[], &control, |n| if n == 0 { Answer::Part } else { Answer::Fail }).await;
        assert!(matches!(f.outcome, Outcome::Failed(_)), "{:?}", f.outcome);
        assert_eq!(f.requests, 3, "the first record, tried twice");
        let f = fetch_served(&zip, &pick, &[], 1, &[], &control, |n| if n == 0 { Answer::Part } else { Answer::Cut(100) }).await;
        assert_eq!(f.outcome, Outcome::Failed(text("zip.cutShort")));
        assert_eq!(f.requests, 3, "the first record, cut short twice");
    }

    #[tokio::test]
    async fn a_paused_pick_goes_on_from_its_part() {
        let (zip, pick) = picked().await;
        let whole = made(&zip, &pick);
        let control = transfer::control();
        let first = (pick.ranges[0].1 - pick.ranges[0].0) as usize;
        // Inside the first record, inside the second, and past both into the directory written once already.
        for have in [first / 2, first + 400, pick.records() as usize + 10] {
            let f = fetch_served(&zip, &pick, &whole[..have], 0, &[], &control, |_| Answer::Part).await;
            assert!(matches!(f.outcome, Outcome::Finished(_)), "{have}: {:?}", f.outcome);
            assert!(f.file.unwrap() == whole, "{have}: the zip made isn't the pick's");
            assert_eq!(f.downloaded, pick.bytes(), "{have}");
        }
    }

    #[tokio::test]
    async fn a_server_sending_past_a_record_is_cut_where_it_ends() {
        let (zip, pick) = picked().await;
        let f = fetch_served(&zip, &pick, &[], 0, &[], &transfer::control(), |n| if n == 0 { Answer::Part } else { Answer::Over(500) }).await;
        assert!(matches!(f.outcome, Outcome::Finished(_)), "{:?}", f.outcome);
        assert!(f.file.unwrap() == made(&zip, &pick));
    }

    #[tokio::test]
    async fn a_limited_pick_is_fetched_at_its_limit() {
        let zip = zip_of(&["a.txt", "b.txt", "c.txt"], 20_000, false);
        let pick = list_served(&zip, |_| Answer::Part).await.0.unwrap().pick(&[0, 2]);
        let limit = Arc::new(crate::limit::Limiter::new(Some(20_000)));
        let f = fetch_served(&zip, &pick, &[], 0, &[limit], &transfer::control(), |_| Answer::Part).await;
        assert!(matches!(f.outcome, Outcome::Finished(_)), "{:?}", f.outcome);
        assert!(f.took >= Duration::from_secs(1), "40 kB at 20 kB/s took {:?}", f.took);
    }

    #[tokio::test]
    async fn retries_wait_longer_each_time_and_a_pause_ends_the_wait() {
        let (zip, pick) = picked().await;
        // 1 s, then 2 s.
        let f = fetch_served(&zip, &pick, &[], 2, &[], &transfer::control(), |n| if n < 2 { Answer::Fail } else { Answer::Part }).await;
        assert!(matches!(f.outcome, Outcome::Finished(_)), "{:?}", f.outcome);
        assert!(f.took >= Duration::from_millis(2_900), "waited {:?}", f.took);
        let control = transfer::control();
        let pausing = control.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            pausing.pause();
        });
        let f = fetch_served(&zip, &pick, &[], 5, &[], &control, |_| Answer::Fail).await;
        assert_eq!(f.outcome, Outcome::Paused);
        assert_eq!(f.requests, 1, "paused in the first wait");
    }
}
