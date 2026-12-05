//! MP4: reading fragmented MP4 (HLS and DASH pieces) into samples, and writing tracks of samples into one MP4 file
//! with its index (`moov`) before the media, so it plays before it's read to the end.

use std::io::Write;
use std::path::Path;

use super::bits::Boxes;
use super::{JoinError, Kind, Sample, Spool, Track};

/// The boxes inside `data`: (type, body).
pub fn boxes(data: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 8 <= data.len() {
        let mut size = u32::from_be_bytes(data[i..i + 4].try_into().unwrap()) as u64;
        let kind: [u8; 4] = data[i + 4..i + 8].try_into().unwrap();
        let mut header = 8;
        if size == 1 && i + 16 <= data.len() {
            size = u64::from_be_bytes(data[i + 8..i + 16].try_into().unwrap());
            header = 16;
        } else if size == 0 {
            size = (data.len() - i) as u64;
        }
        if size < header as u64 || i as u64 + size > data.len() as u64 {
            break;
        }
        out.push((kind, &data[i + header..i + size as usize]));
        i += size as usize;
    }
    out
}

fn child<'a>(data: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(data).into_iter().find(|(k, _)| k == kind).map(|(_, b)| b)
}

fn be32(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn be64(d: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(d.get(at..at + 8)?.try_into().ok()?))
}

/// A track an init section describes, and the defaults its fragments lean on.
#[derive(Clone, Debug)]
pub struct FragmentedTrack {
    pub id: u32,
    pub track: Track,
    default_duration: u32,
    default_size: u32,
    default_flags: u32,
}

/// Reads an init section (`ftyp` + `moov`) into its tracks, with no samples yet.
pub fn read_init(data: &[u8]) -> Result<Vec<FragmentedTrack>, JoinError> {
    let bad = || JoinError::Damaged(crate::language::text("media.mp4.initUnreadable"));
    let moov = child(data, b"moov").ok_or_else(bad)?;
    let trex: Vec<&[u8]> = child(moov, b"mvex").map(|m| boxes(m).into_iter().filter(|(k, _)| k == b"trex").map(|(_, b)| b).collect()).unwrap_or_default();
    let mut tracks = Vec::new();
    for (id, mut track, _) in movie_tracks(moov)? {
        // A stream's length comes from its pieces, not its init section's edit list.
        track.shown = None;
        let defaults = trex.iter().find(|t| be32(t, 4) == Some(id));
        tracks.push(FragmentedTrack {
            id,
            track,
            default_duration: defaults.and_then(|t| be32(t, 12)).unwrap_or(0),
            default_size: defaults.and_then(|t| be32(t, 16)).unwrap_or(0),
            default_flags: defaults.and_then(|t| be32(t, 20)).unwrap_or(0),
        });
    }
    if tracks.is_empty() {
        return Err(bad());
    }
    Ok(tracks)
}

/// A full box's version (its first byte); `Err` for an empty box.
fn version(b: &[u8]) -> Result<u8, ()> {
    b.first().copied().ok_or(())
}

/// The picture and sound tracks a `moov` describes, with no samples: (track ID, the track, its sample table `stbl`),
/// each track's edit list read into `edit` and (for a whole file) the length it shows into `shown`.
/// Subtitle and metadata tracks are left out; `Err` when a box it needs is missing or cut short. Protected (DRM)
/// tracks are refused.
fn movie_tracks(moov: &[u8]) -> Result<Vec<(u32, Track, &[u8])>, JoinError> {
    let movie_timescale = child(moov, b"mvhd").and_then(|m| if version(m) == Ok(1) { be32(m, 20) } else { be32(m, 12) }).unwrap_or(1000).max(1);
    let mut tracks = Vec::new();
    for (kind, trak) in boxes(moov) {
        if &kind != b"trak" {
            continue;
        }
        let Some((id, track, stbl)) = movie_track(trak, movie_timescale)? else { continue };
        tracks.push((id, track, stbl));
    }
    Ok(tracks)
}

/// One `trak` of `movie_tracks`; `None` for a track that's neither picture nor sound.
fn movie_track(trak: &[u8], movie_timescale: u32) -> Result<Option<(u32, Track, &[u8])>, JoinError> {
    let bad = || JoinError::Damaged(crate::language::text("media.mp4.initUnreadable"));
    let tkhd = child(trak, b"tkhd").ok_or_else(bad)?;
    let id = if version(tkhd).map_err(|()| bad())? == 1 { be32(tkhd, 20) } else { be32(tkhd, 12) }.ok_or_else(bad)?;
    let wh_at = tkhd.len().saturating_sub(8);
    let (width, height) = (be32(tkhd, wh_at).unwrap_or(0) >> 16, be32(tkhd, wh_at + 4).unwrap_or(0) >> 16);
    let mdia = child(trak, b"mdia").ok_or_else(bad)?;
    let mdhd = child(mdia, b"mdhd").ok_or_else(bad)?;
    let (timescale, lang_at) = if version(mdhd).map_err(|()| bad())? == 1 { (be32(mdhd, 20), 32) } else { (be32(mdhd, 12), 20) };
    let language = mdhd.get(lang_at..lang_at + 2).map(|l| {
        let code = u16::from_be_bytes([l[0], l[1]]);
        (0..3).rev().map(|i| (((code >> (5 * i)) & 0x1f) as u8 + 0x60) as char).collect::<String>()
    });
    let handler = child(mdia, b"hdlr").and_then(|h| h.get(8..12)).ok_or_else(bad)?;
    let kind = match handler {
        b"vide" => Kind::Video,
        b"soun" => Kind::Audio,
        _ => return Ok(None), // subtitles, metadata
    };
    let stbl = child(mdia, b"minf").and_then(|m| child(m, b"stbl")).ok_or_else(bad)?;
    let stsd = child(stbl, b"stsd").ok_or_else(bad)?;
    // stsd: version and flags, a count, then the entries: the first is the one the samples use.
    let entries = stsd.get(8..).ok_or_else(bad)?;
    let first = be32(entries, 0).ok_or_else(bad)? as usize;
    let entry = entries.get(..first).ok_or_else(bad)?.to_vec();
    if entry.get(4..8).is_some_and(|k| k == b"encv" || k == b"enca") {
        return Err(JoinError::Unsupported(crate::language::text("media.unsupported.drmVideo")));
    }
    let edit = child(trak, b"edts").and_then(|e| child(e, b"elst")).and_then(|elst| read_elst(elst, movie_timescale));
    let timescale = timescale.filter(|&t| t > 0).ok_or_else(bad)?;
    let track = Track {
        kind,
        timescale,
        entry,
        width,
        height,
        language: language.filter(|l| l.chars().all(|c| c.is_ascii_lowercase())).unwrap_or_else(|| "und".into()),
        samples: Vec::new(),
        edit: edit.map(|(empty, start, _)| (empty, start)),
        // The edit's length in the movie's timescale, as the track's.
        shown: edit.and_then(|(_, _, length)| (length > 0).then(|| (length as u128 * timescale as u128 / movie_timescale as u128) as u64)),
    };
    Ok(Some((id, track, stbl)))
}

/// Reads a whole MP4 file (progressive, not fragments: its index `moov` before or after its media) into its picture
/// and sound tracks. Each sample's `offset` is where its bytes lie in the file itself, so the file serves as the
/// spool (`Spool::open`) and nothing is copied. `Err` when it isn't an MP4, or its index points past its end.
pub fn read_whole(file: &mut std::fs::File) -> Result<Vec<Track>, JoinError> {
    read_whole_within(file, MOST_SAMPLES)
}

/// The most samples a whole file's tracks hold together: 16.7 million is 77 hours of 60-frame video, or over 30 with
/// its sound, and takes about 600 MB. A count beyond it is made up (a fixed size of one byte, runs that say anything).
const MOST_SAMPLES: usize = 1 << 24;

/// `read_whole` with at most `most` samples in all its tracks.
fn read_whole_within(file: &mut std::fs::File, most: usize) -> Result<Vec<Track>, JoinError> {
    use std::io::{Read, Seek, SeekFrom};
    let bad = || JoinError::Damaged(crate::language::text("media.mp4.wholeUnreadable"));
    let len = file.metadata()?.len();
    // The top-level boxes, by their headers alone: the media can be gigabytes; the index is small.
    let mut at = 0u64;
    let mut moov = None;
    let mut first = true;
    while at + 8 <= len {
        let mut head = [0u8; 16];
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(&mut head[..8])?;
        let kind: [u8; 4] = head[4..8].try_into().unwrap();
        // An MP4 starts with its file type (or, in an older QuickTime file, another box whose name is letters).
        if first && !(kind == *b"ftyp" || kind.iter().all(u8::is_ascii_alphanumeric)) {
            return Err(bad());
        }
        first = false;
        let (size, header) = match u32::from_be_bytes(head[..4].try_into().unwrap()) {
            0 => (len - at, 8),
            1 => {
                file.read_exact(&mut head[8..16])?;
                (u64::from_be_bytes(head[8..16].try_into().unwrap()), 16)
            }
            n => (n as u64, 8),
        };
        // Compared with the rest of the file, not added to where it starts: a 64-bit size near the top wrapped round.
        if size < header || size > len - at {
            break;
        }
        if &kind == b"moov" {
            // A file's index is at most a few megabytes; more is a damaged size.
            let body = usize::try_from(size - header).ok().filter(|&n| n <= 512 << 20).ok_or_else(bad)?;
            let mut data = vec![0u8; body];
            file.read_exact(&mut data)?;
            moov = Some(data);
            break;
        }
        at += size;
    }
    let moov = moov.ok_or_else(bad)?;
    let mut tracks = Vec::new();
    let mut held = 0;
    let read = movie_tracks(&moov).map_err(|e| if matches!(e, JoinError::Damaged(_)) { bad() } else { e })?;
    for (_, mut track, stbl) in read {
        track.samples = sample_table(stbl, track.kind, len, most - held).ok_or_else(bad)?;
        held += track.samples.len();
        if !track.samples.is_empty() {
            tracks.push(track);
        }
    }
    if tracks.is_empty() {
        return Err(bad());
    }
    Ok(tracks)
}

/// A progressive MP4 track's samples from its sample table (`stbl`): their times (`stts`, `ctts`), key frames
/// (`stss`), sizes (`stsz`) and where they lie (`stsc` with `stco` or `co64`), checked against the file's length.
/// `None` for more than `most` samples, or tables that don't agree on how many there are.
fn sample_table(stbl: &[u8], kind: Kind, file_len: u64, most: usize) -> Option<Vec<Sample>> {
    let full = |k: &[u8; 4]| child(stbl, k);
    // Sizes: one for all, or one each.
    let stsz = full(b"stsz")?;
    let (fixed, count) = (be32(stsz, 4)?, be32(stsz, 8)? as usize);
    // Every sample takes at least a byte of the file, and a table of sizes lists every one: a count beyond either is
    // damage, not a long video (and would reserve gigabytes).
    let listed = if fixed != 0 { file_len / fixed as u64 } else { (stsz.len().saturating_sub(12) / 4) as u64 };
    if count as u64 > file_len.min(listed) || count > most {
        return None;
    }
    let size = |n: usize| if fixed != 0 { Some(fixed) } else { be32(stsz, 12 + 4 * n) };
    // Decode times: runs of (count, duration).
    let stts = full(b"stts")?;
    let times: Vec<(u32, u32)> = (0..be32(stts, 4)? as usize).map(|e| Some((be32(stts, 8 + 8 * e)?, be32(stts, 12 + 8 * e)?))).collect::<Option<_>>()?;
    // Chunks: where each starts, and how many samples each holds (runs from a first chunk on).
    let chunks: Vec<u64> = if let Some(stco) = full(b"stco") {
        (0..be32(stco, 4)? as usize).map(|c| be32(stco, 8 + 4 * c).map(u64::from)).collect::<Option<_>>()?
    } else {
        let co64 = full(b"co64")?;
        (0..be32(co64, 4)? as usize).map(|c| be64(co64, 8 + 8 * c)).collect::<Option<_>>()?
    };
    let stsc = full(b"stsc")?;
    let runs: Vec<(u32, u32)> = (0..be32(stsc, 4)? as usize).map(|e| Some((be32(stsc, 8 + 12 * e)?, be32(stsc, 12 + 12 * e)?))).collect::<Option<_>>()?;
    // Runs start at chunk 1 and go up, as the standard says: out of order, no walk could tell which a chunk takes.
    if runs.first().is_some_and(|&(first, _)| first != 1) || runs.windows(2).any(|w| w[1].0 <= w[0].0) {
        return None;
    }
    // Each chunk takes the last run from its number on, found in one walk (millions of chunks and runs were searched
    // run by run for each chunk, for hours).
    let mut run = 0;
    let mut per_chunk = Vec::with_capacity(chunks.len());
    for number in 1..=chunks.len() as u32 {
        while runs.get(run + 1).is_some_and(|&(first, _)| first <= number) {
            run += 1;
        }
        per_chunk.push(runs.get(run).filter(|&&(first, _)| first <= number)?.1);
    }
    // The times and the chunks each count the samples too: both must say as many as the sizes, or one is made up.
    let timed: u64 = times.iter().map(|&(n, _)| n as u64).sum();
    let chunked: u64 = per_chunk.iter().map(|&n| n as u64).sum();
    if timed != count as u64 || chunked != count as u64 {
        return None;
    }
    // Room as the samples come, beyond a million: a count can still be made up (a fixed size of one byte).
    let room = count.min(1 << 20);
    let mut durations = Vec::with_capacity(room);
    for &(n, d) in &times {
        durations.extend(std::iter::repeat_n(d, n as usize));
    }
    // Presentation offsets (B-frames): runs of (count, offset); version 1 signed, and version 0 read the same way.
    let mut offsets = Vec::new();
    if let Some(ctts) = full(b"ctts") {
        for e in 0..be32(ctts, 4)? as usize {
            let (n, o) = (be32(ctts, 8 + 8 * e)?, be32(ctts, 12 + 8 * e)? as i32);
            for _ in 0..n {
                if offsets.len() == count {
                    break;
                }
                offsets.push(o);
            }
        }
    }
    // Key frames by number (from 1); none listed means every sample is one.
    let sync: Option<std::collections::HashSet<u32>> =
        full(b"stss").map(|stss| (0..be32(stss, 4).unwrap_or(0) as usize).map_while(|e| be32(stss, 8 + 4 * e)).collect());
    let mut samples = Vec::with_capacity(room);
    let mut dts = 0i64;
    for (&start, &per_chunk) in chunks.iter().zip(&per_chunk) {
        let mut offset = start;
        for _ in 0..per_chunk {
            let n = samples.len();
            let size = size(n)?;
            if offset.checked_add(size as u64).is_none_or(|end| end > file_len) {
                return None;
            }
            let duration = *durations.get(n)?;
            samples.push(Sample {
                dts,
                cts: offsets.get(n).copied().unwrap_or(0),
                duration,
                sync: kind == Kind::Audio || sync.as_ref().is_none_or(|s| s.contains(&(n as u32 + 1))),
                offset,
                size,
            });
            dts += duration as i64;
            offset += size as u64;
        }
    }
    Some(samples)
}

/// An edit list as (seconds of empty edits before it, the media time the first real edit starts at, how long that
/// edit is in the movie's timescale).
fn read_elst(elst: &[u8], movie_timescale: u32) -> Option<(f64, i64, u64)> {
    let version = *elst.first()?;
    let count = be32(elst, 4)?;
    let mut empty = 0u64;
    let mut at = 8;
    for _ in 0..count {
        let (duration, media_time) = if version == 1 {
            (be64(elst, at)?, be64(elst, at + 8)? as i64)
        } else {
            (be32(elst, at)? as u64, be32(elst, at + 4)? as i32 as i64)
        };
        at += if version == 1 { 20 } else { 12 };
        if media_time == -1 {
            empty += duration;
        } else {
            // A later real edit (a spliced file) plays more than this one: then no length, so nothing is cut short.
            let step = if version == 1 { 20 } else { 12 };
            let later = |at: usize| if version == 1 { be64(elst, at + 8).map(|t| t as i64) } else { be32(elst, at + 4).map(|t| t as i32 as i64) };
            let more = (at..elst.len()).step_by(step).map_while(later).any(|t| t != -1);
            return Some((empty as f64 / movie_timescale as f64, media_time, if more { 0 } else { duration }));
        }
    }
    None
}

/// Reads one piece's fragments (`moof` + `mdat`, any number) into its tracks' samples.
pub fn read_fragments(data: &[u8], tracks: &mut [FragmentedTrack], spool: &mut Spool) -> Result<(), JoinError> {
    let bad = || JoinError::Damaged(crate::language::text("media.mp4.pieceUnreadable"));
    let mut i = 0;
    while i + 8 <= data.len() {
        let size = be32(data, i).ok_or_else(bad)? as usize;
        let kind = &data[i + 4..i + 8];
        let size = if size == 1 { be64(data, i + 8).ok_or_else(bad)? as usize } else { size };
        if size < 8 || i + size > data.len() {
            break;
        }
        if kind == b"moof" {
            let moof_start = i;
            for (k, traf) in boxes(&data[i + 8..i + size]) {
                if &k != b"traf" {
                    continue;
                }
                read_traf(traf, moof_start, data, tracks, spool)?;
            }
        }
        i += size;
    }
    Ok(())
}

fn read_traf(traf: &[u8], moof_start: usize, data: &[u8], tracks: &mut [FragmentedTrack], spool: &mut Spool) -> Result<(), JoinError> {
    let bad = || JoinError::Damaged(crate::language::text("media.mp4.pieceUnreadable"));
    let tfhd = child(traf, b"tfhd").ok_or_else(bad)?;
    let flags = be32(tfhd, 0).ok_or_else(bad)? & 0x00ff_ffff;
    let id = be32(tfhd, 4).ok_or_else(bad)?;
    let Some(t) = tracks.iter_mut().find(|t| t.id == id) else { return Ok(()) };
    let mut at = 8;
    let mut base = moof_start as u64;
    if flags & 0x01 != 0 {
        base = be64(tfhd, at).ok_or_else(bad)?;
        at += 8;
    }
    if flags & 0x02 != 0 {
        at += 4;
    }
    let mut default_duration = t.default_duration;
    let mut default_size = t.default_size;
    let mut default_flags = t.default_flags;
    if flags & 0x08 != 0 {
        default_duration = be32(tfhd, at).ok_or_else(bad)?;
        at += 4;
    }
    if flags & 0x10 != 0 {
        default_size = be32(tfhd, at).ok_or_else(bad)?;
        at += 4;
    }
    if flags & 0x20 != 0 {
        default_flags = be32(tfhd, at).ok_or_else(bad)?;
    }
    let mut dts = match child(traf, b"tfdt") {
        Some(tfdt) if tfdt.first() == Some(&1) => be64(tfdt, 4).ok_or_else(bad)? as i64,
        Some(tfdt) => be32(tfdt, 4).ok_or_else(bad)? as i64,
        None => t.track.samples.last().map(|s| s.dts + s.duration as i64).unwrap_or(0),
    };
    // The file's times come from the samples' durations, so the sample before this fragment lasts until the
    // fragment's own start: a stream that rounds its durations (33 ms for 33.37) and sets each fragment's start
    // exactly would otherwise drift a little with every fragment (a YouTube video was 45 ms off after ten minutes).
    // A far bigger gap (a discontinuity) is left to `place_after`.
    if let Some(prev) = t.track.samples.last_mut() {
        let gap = dts - prev.dts;
        if gap > 0 && gap <= 2 * prev.duration.max(1) as i64 {
            prev.duration = gap as u32;
        }
    }
    for (k, trun) in boxes(traf) {
        if &k != b"trun" {
            continue;
        }
        let version = *trun.first().ok_or_else(bad)?;
        let tf = be32(trun, 0).ok_or_else(bad)? & 0x00ff_ffff;
        let count = be32(trun, 4).ok_or_else(bad)?;
        let mut at = 8;
        let mut offset = base;
        if tf & 0x01 != 0 {
            offset = (base as i64 + be32(trun, at).ok_or_else(bad)? as i32 as i64) as u64;
            at += 4;
        }
        let mut first_flags = None;
        if tf & 0x04 != 0 {
            first_flags = Some(be32(trun, at).ok_or_else(bad)?);
            at += 4;
        }
        for n in 0..count {
            let mut field = |on: bool| -> Result<Option<u32>, JoinError> {
                if !on {
                    return Ok(None);
                }
                let v = be32(trun, at).ok_or_else(bad)?;
                at += 4;
                Ok(Some(v))
            };
            let duration = field(tf & 0x100 != 0)?.unwrap_or(default_duration);
            let size = field(tf & 0x200 != 0)?.unwrap_or(default_size);
            let flags = field(tf & 0x400 != 0)?.or(if n == 0 { first_flags } else { None }).unwrap_or(default_flags);
            let cts = field(tf & 0x800 != 0)?.map(|c| if version == 0 { c as i64 } else { c as i32 as i64 }).unwrap_or(0);
            let bytes = data.get(offset as usize..offset as usize + size as usize).ok_or_else(bad)?;
            let at_spool = spool.put(bytes)?;
            t.track.samples.push(Sample {
                dts,
                cts: cts as i32,
                duration,
                // sample_is_non_sync_sample; sound is always sync.
                sync: t.track.kind == Kind::Audio || flags & 0x0001_0000 == 0,
                offset: at_spool,
                size,
            });
            dts += duration as i64;
            offset += size as u64;
        }
    }
    Ok(())
}

/// Runs of equal values: (count, value).
fn runs<T: PartialEq + Copy>(values: impl Iterator<Item = T>) -> Vec<(u32, T)> {
    let mut out: Vec<(u32, T)> = Vec::new();
    for v in values {
        match out.last_mut() {
            Some((n, last)) if *last == v => *n += 1,
            _ => out.push((1, v)),
        }
    }
    out
}

const MOVIE_TIMESCALE: u64 = 1000;

/// The first presentation time in the track's media time.
fn first_pts(t: &Track) -> i64 {
    t.samples.iter().take(64).map(|s| s.dts + s.cts as i64).min().unwrap_or(0)
}

/// Where a track starts on the timeline, in seconds: its edit list's empty time, or its first presentation time.
pub(crate) fn start_of(t: &Track) -> f64 {
    match t.edit {
        Some((empty, _)) => empty,
        None => first_pts(t) as f64 / t.timescale as f64,
    }
}

/// The media time presentation starts at, counted from the first sample's decode time: the first picture (B-frames
/// decode earlier), or where the source's edit list starts (after a sound encoder's lead-in samples).
fn media_start(t: &Track) -> i64 {
    media_start_of(t)
}

/// `media_start`, for the Matroska writer.
pub(crate) fn media_start_of(t: &Track) -> i64 {
    let from = t.edit.map(|(_, m)| m).unwrap_or_else(|| first_pts(t));
    (from - t.samples[0].dts).max(0)
}

/// Writes `tracks` into one MP4 file at `path`, their bytes read from `spool`: `ftyp`, `moov`, then `mdat` with the
/// samples interleaved in time.
pub fn write(path: &Path, tracks: &[Track], spool: &mut Spool) -> Result<(), JoinError> {
    let tracks: Vec<&Track> = tracks.iter().filter(|t| !t.samples.is_empty()).collect();
    if tracks.is_empty() {
        return Err(JoinError::Damaged(crate::language::text("media.mp4.nothingToSave")));
    }
    let origin = tracks.iter().map(|t| start_of(t)).fold(f64::INFINITY, f64::min);
    // The order samples go into mdat: by decode time across tracks.
    let mut order: Vec<(f64, usize, usize)> = Vec::new();
    for (ti, t) in tracks.iter().enumerate() {
        for (si, s) in t.samples.iter().enumerate() {
            order.push((s.dts as f64 / t.timescale as f64, ti, si));
        }
    }
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mdat_len: u64 = order.iter().map(|&(_, ti, si)| tracks[ti].samples[si].size as u64).sum();
    let large = mdat_len + 16 > u32::MAX as u64;
    let ftyp = {
        let mut b = Boxes::default();
        b.begin(b"ftyp").bytes(b"isom").u32(0x200).bytes(b"isomiso2avc1mp41").end();
        b.out
    };
    let mdat_header = if large { 16 } else { 8 };
    // The moov's size doesn't depend on the offsets (64-bit ones throughout): build it once to measure, then for real.
    let mut offsets: Vec<Vec<u64>> = tracks.iter().map(|t| vec![0; t.samples.len()]).collect();
    let probe = moov(&tracks, &offsets, origin);
    let mut at = ftyp.len() as u64 + probe.len() as u64 + mdat_header;
    for &(_, ti, si) in &order {
        offsets[ti][si] = at;
        at += tracks[ti].samples[si].size as u64;
    }
    let moov = moov(&tracks, &offsets, origin);
    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
    out.write_all(&ftyp)?;
    out.write_all(&moov)?;
    if large {
        out.write_all(&1u32.to_be_bytes())?;
        out.write_all(b"mdat")?;
        out.write_all(&(mdat_len + 16).to_be_bytes())?;
    } else {
        out.write_all(&((mdat_len + 8) as u32).to_be_bytes())?;
        out.write_all(b"mdat")?;
    }
    let mut buf = Vec::new();
    for &(_, ti, si) in &order {
        let s = tracks[ti].samples[si];
        spool.read(s.offset, s.size, &mut buf)?;
        out.write_all(&buf)?;
    }
    out.flush()?;
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(())
}

fn moov(tracks: &[&Track], offsets: &[Vec<u64>], origin: f64) -> Vec<u8> {
    let mut b = Boxes::default();
    let movie_duration = |t: &Track| -> u64 {
        let media: u64 = t.samples.iter().map(|s| s.duration as u64).sum::<u64>().saturating_sub(media_start(t) as u64);
        let delay = ((start_of(t) - origin) * MOVIE_TIMESCALE as f64).round() as u64;
        delay + (media * MOVIE_TIMESCALE).div_ceil(t.timescale as u64)
    };
    let total = tracks.iter().map(|t| movie_duration(t)).max().unwrap_or(0);
    b.begin(b"moov");
    b.begin_full(b"mvhd", 1, 0).u64(0).u64(0).u32(MOVIE_TIMESCALE as u32).u64(total);
    b.u32(0x0001_0000).u16(0x0100).zeros(10);
    matrix(&mut b);
    b.zeros(24).u32(tracks.len() as u32 + 1).end();
    for (i, t) in tracks.iter().enumerate() {
        trak(&mut b, t, i as u32 + 1, &offsets[i], origin, movie_duration(t));
    }
    b.end();
    b.out
}

fn matrix(b: &mut Boxes) {
    for v in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
        b.u32(v);
    }
}

fn trak(b: &mut Boxes, t: &Track, id: u32, offsets: &[u64], origin: f64, duration: u64) {
    let media_duration: u64 = t.samples.iter().map(|s| s.duration as u64).sum();
    let video = t.kind == Kind::Video;
    let text = t.kind == Kind::Text;
    b.begin(b"trak");
    b.begin_full(b"tkhd", 1, 3).u64(0).u64(0).u32(id).u32(0).u64(duration).zeros(8);
    // Layer, alternate group (subtitle tracks are alternatives to each other), volume.
    b.u16(0).u16(if text { 2 } else { 0 }).u16(if video || text { 0 } else { 0x0100 }).u16(0);
    matrix(b);
    b.u32(t.width << 16).u32(t.height << 16).end();
    // The edit list: a pause before a track that starts later, then the track from its first presentation time (the
    // decode time of a video's first frame comes before it when B-frames reorder pictures).
    let delay = ((start_of(t) - origin) * MOVIE_TIMESCALE as f64).round() as u64;
    let media_start = media_start(t);
    // Presentation runs to the last sample's end: as long as the decode times, less anything the edit list skips
    // beyond the first picture (a lead-in). Rounded up: rounded down, the player cuts the last few sound samples.
    let skipped = (media_start - (first_pts(t) - t.samples[0].dts).max(0)).max(0) as u64;
    let length = (media_duration - skipped.min(media_duration)).min(t.shown.unwrap_or(u64::MAX));
    let shown = (length * MOVIE_TIMESCALE).div_ceil(t.timescale as u64);
    b.begin(b"edts").begin_full(b"elst", 1, 0).u32(if delay > 0 { 2 } else { 1 });
    if delay > 0 {
        b.u64(delay).u64(u64::MAX).u32(0x0001_0000);
    }
    b.u64(shown).u64(media_start as u64).u32(0x0001_0000).end().end();
    b.begin(b"mdia");
    let lang = t.language.bytes().chain(std::iter::repeat(b'a')).take(3).fold(0u16, |acc, c| (acc << 5) | ((c.wrapping_sub(0x60)) as u16 & 0x1f));
    b.begin_full(b"mdhd", 1, 0).u64(0).u64(0).u32(t.timescale).u64(media_duration).u16(lang).u16(0).end();
    let (handler, name): (&[u8; 4], &[u8]) = match t.kind {
        Kind::Video => (b"vide", b"VideoHandler\0"),
        Kind::Audio => (b"soun", b"SoundHandler\0"),
        Kind::Text => (b"sbtl", b"SubtitleHandler\0"),
    };
    b.begin_full(b"hdlr", 0, 0).u32(0).bytes(handler).zeros(12).bytes(name).end();
    b.begin(b"minf");
    match t.kind {
        Kind::Video => b.begin_full(b"vmhd", 0, 1).zeros(8).end(),
        Kind::Audio => b.begin_full(b"smhd", 0, 0).u32(0).end(),
        Kind::Text => b.begin_full(b"nmhd", 0, 0).end(),
    };
    b.begin(b"dinf").begin_full(b"dref", 0, 0).u32(1).begin_full(b"url ", 0, 1).end().end().end();
    b.begin(b"stbl");
    b.begin_full(b"stsd", 0, 0).u32(1).bytes(&t.entry).end();
    let stts = runs(t.samples.iter().map(|s| s.duration));
    b.begin_full(b"stts", 0, 0).u32(stts.len() as u32);
    for (n, d) in stts {
        b.u32(n).u32(d);
    }
    b.end();
    if t.samples.iter().any(|s| s.cts != 0) {
        let ctts = runs(t.samples.iter().map(|s| s.cts));
        let version = if ctts.iter().any(|&(_, c)| c < 0) { 1 } else { 0 };
        b.begin_full(b"ctts", version, 0).u32(ctts.len() as u32);
        for (n, c) in ctts {
            b.u32(n).u32(c as u32);
        }
        b.end();
    }
    if t.samples.iter().any(|s| !s.sync) {
        let sync: Vec<u32> = t.samples.iter().enumerate().filter(|(_, s)| s.sync).map(|(i, _)| i as u32 + 1).collect();
        b.begin_full(b"stss", 0, 0).u32(sync.len() as u32);
        for n in sync {
            b.u32(n);
        }
        b.end();
    }
    // One sample per chunk: samples of different tracks are interleaved in time.
    b.begin_full(b"stsc", 0, 0).u32(1).u32(1).u32(1).u32(1).end();
    b.begin_full(b"stsz", 0, 0).u32(0).u32(t.samples.len() as u32);
    for s in &t.samples {
        b.u32(s.size);
    }
    b.end();
    b.begin_full(b"co64", 0, 0).u32(offsets.len() as u32);
    for &o in offsets {
        b.u64(o);
    }
    b.end();
    b.end().end().end().end();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box: its size, its type and its contents.
    fn mp4_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut b = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        b.extend_from_slice(kind);
        b.extend_from_slice(body);
        b
    }

    /// A fragment of `count` samples of 10 bytes, each said to last `duration`, starting at `start` (tfdt).
    fn fragment(id: u32, start: u64, count: u32, duration: u32) -> Vec<u8> {
        // tfhd: default-base-is-moof, a default duration and size.
        let tfhd = [&0x0002_0018u32.to_be_bytes()[..], &id.to_be_bytes(), &duration.to_be_bytes(), &10u32.to_be_bytes()].concat();
        let tfdt = [&[1, 0, 0, 0][..], &start.to_be_bytes()].concat();
        let trun_len = 8 + 12;
        let traf_len = 8 + (8 + tfhd.len()) + (8 + tfdt.len()) + trun_len;
        let moof_len = 8 + 16 + traf_len;
        // trun: a data offset, from the moof's start to the mdat's contents.
        let trun = [&0x0000_0001u32.to_be_bytes()[..], &count.to_be_bytes(), &((moof_len + 8) as u32).to_be_bytes()].concat();
        let traf = [mp4_box(b"tfhd", &tfhd), mp4_box(b"tfdt", &tfdt), mp4_box(b"trun", &trun)].concat();
        let moof = mp4_box(b"moof", &[mp4_box(b"mfhd", &[0; 8]), mp4_box(b"traf", &traf)].concat());
        assert_eq!(moof.len(), moof_len);
        [moof, mp4_box(b"mdat", &vec![0; 10 * count as usize])].concat()
    }

    /// A sample table of two 10-byte samples in one chunk at `offset` (co64), the sizes listed one by one in an stsz
    /// that says it lists `count`.
    fn two_samples(count: u32, offset: u64) -> Vec<u8> {
        let stsz = [&[0u8; 4][..], &0u32.to_be_bytes(), &count.to_be_bytes(), &10u32.to_be_bytes(), &10u32.to_be_bytes()].concat();
        let stts = [&[0u8; 4][..], &1u32.to_be_bytes(), &2u32.to_be_bytes(), &1024u32.to_be_bytes()].concat();
        let stsc = [&[0u8; 4][..], &1u32.to_be_bytes(), &1u32.to_be_bytes(), &2u32.to_be_bytes(), &1u32.to_be_bytes()].concat();
        let co64 = [&[0u8; 4][..], &1u32.to_be_bytes(), &offset.to_be_bytes()].concat();
        // stss saying it lists four thousand million key frames, with one there.
        let stss = [&[0u8; 4][..], &u32::MAX.to_be_bytes(), &1u32.to_be_bytes()].concat();
        [mp4_box(b"stsz", &stsz), mp4_box(b"stts", &stts), mp4_box(b"stsc", &stsc), mp4_box(b"co64", &co64), mp4_box(b"stss", &stss)].concat()
    }

    #[test]
    fn a_sample_table_that_claims_more_than_it_holds_is_refused_without_reserving_it() {
        let file_len = 100_000_000;
        let good = sample_table(&two_samples(2, 100), Kind::Video, file_len, MOST_SAMPLES).expect("two samples");
        assert_eq!(good.iter().map(|s| (s.offset, s.size, s.sync)).collect::<Vec<_>>(), [(100, 10, true), (110, 10, false)]);
        // Fifty million sizes said, two listed: damage, refused before any room is made for them.
        assert!(sample_table(&two_samples(50_000_000, 100), Kind::Video, file_len, MOST_SAMPLES).is_none());
        // A chunk said to start near the end of all numbers: past the file, not wrapped round to its start.
        assert!(sample_table(&two_samples(2, u64::MAX - 5), Kind::Video, file_len, MOST_SAMPLES).is_none());
        assert!(sample_table(&two_samples(2, file_len - 15), Kind::Video, file_len, MOST_SAMPLES).is_none(), "the second sample runs past the end");
    }

    /// A sample table with one size for all (`stsz`), one run of times saying `timed` samples (`stts`), and one chunk
    /// at the file's start holding `per_chunk` (`stsc`, `stco`).
    fn fixed_samples(size: u32, count: u32, timed: u32, per_chunk: u32) -> Vec<u8> {
        let stsz = [&[0u8; 4][..], &size.to_be_bytes(), &count.to_be_bytes()].concat();
        let stts = [&[0u8; 4][..], &1u32.to_be_bytes(), &timed.to_be_bytes(), &1024u32.to_be_bytes()].concat();
        let stsc = [&[0u8; 4][..], &1u32.to_be_bytes(), &1u32.to_be_bytes(), &per_chunk.to_be_bytes(), &1u32.to_be_bytes()].concat();
        let stco = [&[0u8; 4][..], &1u32.to_be_bytes(), &0u32.to_be_bytes()].concat();
        [mp4_box(b"stsz", &stsz), mp4_box(b"stts", &stts), mp4_box(b"stsc", &stsc), mp4_box(b"stco", &stco)].concat()
    }

    #[test]
    fn a_sample_count_the_times_and_chunks_dont_hold_is_refused_without_building_it() {
        // One byte each, as many as the file has bytes, with one run of times and a chunk said to hold four thousand
        // million: hundreds of millions of samples (gigabytes) were built from this.
        let file_len = 100_000_000u32;
        let started = std::time::Instant::now();
        assert!(sample_table(&fixed_samples(1, file_len, file_len, u32::MAX), Kind::Audio, file_len as u64, MOST_SAMPLES).is_none());
        // Every table agreeing still makes more samples than any real file holds.
        assert!(sample_table(&fixed_samples(1, file_len, file_len, file_len), Kind::Audio, file_len as u64, MOST_SAMPLES).is_none());
        assert!(started.elapsed() < std::time::Duration::from_secs(2), "refused before the samples are made");
        // Small tables: the times or the chunks saying one more than the sizes is a mismatch too.
        let small = |timed, per_chunk, most| sample_table(&fixed_samples(10, 2, timed, per_chunk), Kind::Audio, 1000, most).map(|s| s.len());
        assert_eq!(small(2, 2, MOST_SAMPLES), Some(2));
        assert_eq!(small(3, 2, MOST_SAMPLES), None);
        assert_eq!(small(2, 3, MOST_SAMPLES), None);
        assert_eq!((small(2, 2, 1), small(2, 2, 2)), (None, Some(2)), "at most `most`");
        // Two million chunks, each its own run: refused in one walk, not searched run by run for each chunk.
        let many = 2_000_000u32;
        let stsc: Vec<u8> = (1..=many).flat_map(|c| [c, 1, 1]).flat_map(u32::to_be_bytes).collect();
        let stco: Vec<u8> = (0..many).flat_map(|c| c.to_be_bytes()).collect();
        let table = [
            mp4_box(b"stsz", &[&[0u8; 4][..], &10u32.to_be_bytes(), &2u32.to_be_bytes()].concat()),
            mp4_box(b"stts", &[&[0u8; 4][..], &1u32.to_be_bytes(), &2u32.to_be_bytes(), &1024u32.to_be_bytes()].concat()),
            mp4_box(b"stsc", &[&[0u8; 4][..], &many.to_be_bytes(), &stsc].concat()),
            mp4_box(b"stco", &[&[0u8; 4][..], &many.to_be_bytes(), &stco].concat()),
        ]
        .concat();
        let started = std::time::Instant::now();
        assert!(sample_table(&table, Kind::Audio, 100_000_000, MOST_SAMPLES).is_none());
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
        // Runs from chunk 1 and from chunk 3 over three chunks; a first run starting after chunk 1 is damage.
        let runs = |r: &[(u32, u32)], chunks: u32| {
            let stsc: Vec<u8> = r.iter().flat_map(|&(f, n)| [f, n, 1]).flat_map(u32::to_be_bytes).collect();
            let stco: Vec<u8> = (0..chunks).flat_map(|c| (c * 100).to_be_bytes()).collect();
            let count: u32 = r.iter().map(|&(f, n)| n * (r.iter().map(|&(g, _)| g).find(|&g| g > f).unwrap_or(chunks + 1) - f)).sum();
            let table = [
                mp4_box(b"stsz", &[&[0u8; 4][..], &10u32.to_be_bytes(), &count.to_be_bytes()].concat()),
                mp4_box(b"stts", &[&[0u8; 4][..], &1u32.to_be_bytes(), &count.to_be_bytes(), &1024u32.to_be_bytes()].concat()),
                mp4_box(b"stsc", &[&[0u8; 4][..], &(r.len() as u32).to_be_bytes(), &stsc].concat()),
                mp4_box(b"stco", &[&[0u8; 4][..], &chunks.to_be_bytes(), &stco].concat()),
            ]
            .concat();
            sample_table(&table, Kind::Audio, 1000, MOST_SAMPLES).map(|s| s.iter().map(|s| s.offset).collect::<Vec<_>>())
        };
        assert_eq!(runs(&[(1, 2), (3, 1)], 3), Some(vec![0, 10, 100, 110, 200]));
        assert_eq!(runs(&[(2, 2)], 3), None);
        // Times in two runs, and chunks at 64-bit places: each run's and each chunk's own numbers.
        let stsz = [&[0u8; 4][..], &0u32.to_be_bytes(), &3u32.to_be_bytes(), &10u32.to_be_bytes(), &20u32.to_be_bytes(), &30u32.to_be_bytes()].concat();
        let stts = [&[0u8; 4][..], &2u32.to_be_bytes(), &1u32.to_be_bytes(), &512u32.to_be_bytes(), &2u32.to_be_bytes(), &1024u32.to_be_bytes()].concat();
        let stsc = [&[0u8; 4][..], &1u32.to_be_bytes(), &1u32.to_be_bytes(), &1u32.to_be_bytes(), &1u32.to_be_bytes()].concat();
        let co64 = [&[0u8; 4][..], &3u32.to_be_bytes(), &100u64.to_be_bytes(), &200u64.to_be_bytes(), &300u64.to_be_bytes()].concat();
        let table = [mp4_box(b"stsz", &stsz), mp4_box(b"stts", &stts), mp4_box(b"stsc", &stsc), mp4_box(b"co64", &co64)].concat();
        let samples = sample_table(&table, Kind::Audio, 1000, MOST_SAMPLES).expect("three samples");
        assert_eq!(samples.iter().map(|s| (s.dts, s.duration, s.offset, s.size)).collect::<Vec<_>>(), [(0, 512, 100, 10), (512, 1024, 200, 20), (1536, 1024, 300, 30)]);
        // Runs starting at chunk 1 but then out of order, with a count a walk would agree with: refused all the same.
        let stsc = [&[0u8; 4][..], &3u32.to_be_bytes(), &[1u32, 1, 1, 3, 1, 1, 2, 1, 1].iter().flat_map(|n| n.to_be_bytes()).collect::<Vec<_>>()].concat();
        let stts = [&[0u8; 4][..], &1u32.to_be_bytes(), &3u32.to_be_bytes(), &1024u32.to_be_bytes()].concat();
        let table = [mp4_box(b"stsz", &stsz), mp4_box(b"stts", &stts), mp4_box(b"stsc", &stsc), mp4_box(b"co64", &co64)].concat();
        assert!(sample_table(&table, Kind::Audio, 1000, MOST_SAMPLES).is_none());
        // Out of order, or the same chunk twice: damage, whichever run a lookup would pick.
        assert_eq!(runs(&[(1, 1), (3, 1), (2, 1)], 3), None);
        assert_eq!(runs(&[(1, 1), (1, 2)], 3), None);
        // A whole file's tracks together: its two samples are refused within one, read within two.
        let path = std::env::temp_dir().join(format!("hdm-whole-most-{}.mp4", std::process::id()));
        std::fs::write(&path, whole_file(b"ftyp")).unwrap();
        assert!(read_whole_within(&mut std::fs::File::open(&path).unwrap(), 1).is_err());
        assert_eq!(read_whole_within(&mut std::fs::File::open(&path).unwrap(), 2).unwrap()[0].samples.len(), 2);
        // Two tracks of two: within four, not three (the second gets what the first left).
        std::fs::write(&path, whole_file_of(b"ftyp", 2)).unwrap();
        assert!(read_whole_within(&mut std::fs::File::open(&path).unwrap(), 3).is_err());
        assert_eq!(read_whole_within(&mut std::fs::File::open(&path).unwrap(), 4).unwrap().len(), 2);
        std::fs::remove_file(&path).ok();
    }

    /// A whole file by hand: its file type, its media in a box with a 64-bit size, and its index last, sized "to the
    /// end" (0), with version-1 headers (64-bit times) for the movie, the track and its media.
    fn whole_file(first: &[u8; 4]) -> Vec<u8> {
        whole_file_of(first, 1)
    }

    /// `whole_file` with its track `traks` times over (the same samples each time).
    fn whole_file_of(first: &[u8; 4], traks: usize) -> Vec<u8> {
        let v1 = |kind: &[u8; 4], body: &[u8]| mp4_box(kind, &[&[1u8, 0, 0, 0][..], body].concat());
        let mvhd = v1(b"mvhd", &[&[0u8; 16][..], &600u32.to_be_bytes(), &[0u8; 88]].concat());
        let tkhd = v1(b"tkhd", &[&[0u8; 16][..], &7u32.to_be_bytes(), &[0u8; 64], &(160u32 << 16).to_be_bytes(), &(90u32 << 16).to_be_bytes()].concat());
        let eng: u16 = (((b'e' - 0x60) as u16) << 10) | (((b'n' - 0x60) as u16) << 5) | (b'g' - 0x60) as u16;
        let mdhd = v1(b"mdhd", &[&[0u8; 16][..], &90_000u32.to_be_bytes(), &[0u8; 8], &eng.to_be_bytes(), &[0u8; 2]].concat());
        let hdlr = mp4_box(b"hdlr", &[&[0u8; 8][..], b"vide", &[0u8; 13]].concat());
        let stsd = mp4_box(b"stsd", &[&[0u8; 4][..], &1u32.to_be_bytes(), &16u32.to_be_bytes(), b"avc1", &[0u8; 8]].concat());
        // The samples start after the file type (16) and the media box's 16-byte head.
        let stbl = mp4_box(b"stbl", &[stsd, two_samples(2, 32)].concat());
        let mdia = mp4_box(b"mdia", &[mdhd, hdlr, mp4_box(b"minf", &stbl)].concat());
        let elst = mp4_box(b"elst", &[&[0u8; 4][..], &1u32.to_be_bytes(), &1200u32.to_be_bytes(), &0u32.to_be_bytes(), &[0, 1, 0, 0]].concat());
        let trak = mp4_box(b"trak", &[tkhd, mp4_box(b"edts", &elst), mdia].concat());
        let mut moov = mp4_box(b"moov", &[mvhd, trak.repeat(traks)].concat());
        moov[..4].copy_from_slice(&0u32.to_be_bytes());
        let mdat = [&1u32.to_be_bytes()[..], b"mdat", &36u64.to_be_bytes(), &[0u8; 20]].concat();
        [mp4_box(first, b"isom\0\0\0\0"), mdat, moov].concat()
    }

    #[test]
    fn a_whole_files_index_is_read_with_64_bit_sizes_and_times() {
        let path = std::env::temp_dir().join(format!("hdm-whole-{}.mp4", std::process::id()));
        std::fs::write(&path, whole_file(b"ftyp")).unwrap();
        let tracks = read_whole(&mut std::fs::File::open(&path).unwrap()).expect("the file's index");
        assert_eq!(tracks.len(), 1);
        let t = &tracks[0];
        assert_eq!((t.kind, t.timescale, t.width, t.height, t.language.as_str()), (Kind::Video, 90_000, 160, 90, "eng"));
        assert_eq!(&t.entry[4..8], b"avc1");
        assert_eq!(t.samples.iter().map(|s| (s.offset, s.size, s.dts)).collect::<Vec<_>>(), [(32, 10, 0), (42, 10, 1024)]);
        // 1200 in the movie's 600ths of a second: two seconds, in the media's 90000ths.
        assert_eq!((t.edit, t.shown), (Some((0.0, 0)), Some(180_000)));
        // A file that doesn't start with a box named in letters isn't an MP4.
        std::fs::write(&path, whole_file(b"\0\x01\x02\x03")).unwrap();
        assert!(read_whole(&mut std::fs::File::open(&path).unwrap()).is_err());
        // A box after the file type whose 64-bit size runs to the top of all numbers: refused, not walked round to the
        // start again (it looped for ever).
        let huge = [mp4_box(b"ftyp", b"isom\0\0\0\0"), 1u32.to_be_bytes().to_vec(), b"free".to_vec(), (u64::MAX - 15).to_be_bytes().to_vec()].concat();
        std::fs::write(&path, huge).unwrap();
        assert!(read_whole(&mut std::fs::File::open(&path).unwrap()).is_err());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn an_edit_lists_length_is_kept_only_when_one_edit_plays() {
        let elst = |edits: &[(u32, i32)]| {
            let mut b = [&[0u8; 4][..], &(edits.len() as u32).to_be_bytes()].concat();
            for &(duration, time) in edits {
                b.extend([&duration.to_be_bytes()[..], &time.to_be_bytes(), &[0, 1, 0, 0]].concat());
            }
            b
        };
        assert_eq!(read_elst(&elst(&[(500, -1), (6000, 1024)]), 1000), Some((0.5, 1024, 6000)));
        // Spliced: a second real edit plays after the first, so no length to cut the sound at.
        assert_eq!(read_elst(&elst(&[(3000, 1024), (3000, 90_000)]), 1000), Some((0.0, 1024, 0)));
        assert_eq!(read_elst(&elst(&[(3000, 1024), (500, -1)]), 1000), Some((0.0, 1024, 3000)), "an empty edit after it");
    }

    #[test]
    fn each_fragment_starts_where_it_says() {
        let init = include_bytes!("../../tests/media/h264-fmp4/init.mp4");
        let mut tracks = read_init(init).unwrap();
        let id = tracks[0].id;
        let dir = std::env::temp_dir().join(format!("hd-mp4-fragments-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut spool = Spool::create(&dir.join("spool")).unwrap();
        // Three samples said to last 33 each, but the next fragment starts at 100 (33.33 rounded down, as YouTube's).
        read_fragments(&fragment(id, 0, 3, 33), &mut tracks, &mut spool).unwrap();
        read_fragments(&fragment(id, 100, 3, 33), &mut tracks, &mut spool).unwrap();
        // A discontinuity far ahead is left alone (placed later, by the joiner).
        read_fragments(&fragment(id, 10_000, 1, 33), &mut tracks, &mut spool).unwrap();
        let samples = &tracks[0].track.samples;
        let durations: Vec<u32> = samples.iter().map(|s| s.duration).collect();
        assert_eq!(durations, [33, 33, 34, 33, 33, 33, 33], "the last before a fragment lasts until it starts");
        let mut at = 0;
        for s in samples.iter().take(6) {
            assert_eq!(s.dts, at, "the durations add up to the fragments' own starts");
            at += s.duration as i64;
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
