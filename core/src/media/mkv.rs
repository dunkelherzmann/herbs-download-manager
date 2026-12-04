//! Writes joined tracks as Matroska (`.mkv`) instead of MP4 (Herbert's format choice, 2026-12-04): the same samples,
//! byte for byte, in another container. Nothing is re-encoded. The layout: EBML header, then one Segment holding a
//! SeekHead, Info, Tracks, the Clusters (samples interleaved in decode order, a new cluster at each key frame of the
//! picture or every few seconds) and Cues (where each cluster starts, so players seek at once).

use std::io::Write;
use std::path::Path;

use super::mp4::{boxes, media_start_of, start_of};
use super::{JoinError, Kind, Spool, Track};

// Element IDs (Matroska's specification, RFC 9559).
const EBML: u32 = 0x1A45_DFA3;
const SEGMENT: u32 = 0x1853_8067;
const SEEK_HEAD: u32 = 0x114D_9B74;
const SEEK: u32 = 0x4DBB;
const SEEK_ID: u32 = 0x53AB;
const SEEK_POSITION: u32 = 0x53AC;
const INFO: u32 = 0x1549_A966;
const TRACKS: u32 = 0x1654_AE6B;
const TRACK_ENTRY: u32 = 0xAE;
const CLUSTER: u32 = 0x1F43_B675;
const CUES: u32 = 0x1C53_BB6B;
const SIMPLE_BLOCK: u32 = 0xA3;
const BLOCK_GROUP: u32 = 0xA0;
const BLOCK: u32 = 0xA1;
const BLOCK_DURATION: u32 = 0x9B;

/// Timestamps are in milliseconds (TimestampScale 1,000,000 ns).
const MS: f64 = 1000.0;
/// A cluster holds at most this much time; blocks' times are 16-bit offsets from the cluster's.
const CLUSTER_MS: i64 = 5000;

/// An element's ID: its bytes as they're written (the ID's length is in its value).
fn id_bytes(id: u32) -> Vec<u8> {
    let b = id.to_be_bytes();
    let skip = b.iter().position(|&x| x != 0).unwrap_or(3);
    b[skip..].to_vec()
}

/// A size as an EBML variable-length number, in as few bytes as it needs.
fn size_bytes(n: u64) -> Vec<u8> {
    let mut len = 1;
    // All ones is "unknown size", so a length of len bytes holds up to 2^(7*len) - 2.
    while len < 8 && n >= (1u64 << (7 * len)) - 1 {
        len += 1;
    }
    let mut out = n.to_be_bytes()[8 - len..].to_vec();
    out[0] |= 0x80 >> (len - 1);
    out
}

/// A size in exactly 8 bytes, for an element whose size is written before it's known exactly.
fn size8(n: u64) -> Vec<u8> {
    let mut out = n.to_be_bytes().to_vec();
    out[0] = 0x01;
    out
}

fn element(id: u32, body: &[u8]) -> Vec<u8> {
    let mut out = id_bytes(id);
    out.extend(size_bytes(body.len() as u64));
    out.extend(body);
    out
}

fn uint(id: u32, v: u64) -> Vec<u8> {
    let b = v.to_be_bytes();
    let skip = b.iter().position(|&x| x != 0).unwrap_or(7);
    element(id, &b[skip..])
}

/// An unsigned number in all 8 bytes, so its element's length doesn't depend on its value.
fn uint8(id: u32, v: u64) -> Vec<u8> {
    element(id, &v.to_be_bytes())
}

fn float(id: u32, v: f64) -> Vec<u8> {
    element(id, &v.to_be_bytes())
}

fn string(id: u32, v: &str) -> Vec<u8> {
    element(id, v.as_bytes())
}

/// The contents of the first child box `kind` of a sample entry, after the entry's own fields (`skip` bytes).
fn child<'a>(entry: &'a [u8], skip: usize, kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(entry.get(8 + skip..)?).into_iter().find(|(k, _)| k == kind).map(|(_, body)| body)
}

/// MPEG-4 descriptors in an `esds`: (object type, decoder-specific info).
fn esds_config(esds: &[u8]) -> Option<(u8, Vec<u8>)> {
    let mut i = 4; // version and flags
    let mut object = None;
    while i < esds.len() {
        let tag = esds[i];
        i += 1;
        let mut len = 0usize;
        for _ in 0..4 {
            let b = *esds.get(i)?;
            i += 1;
            len = (len << 7) | (b & 0x7f) as usize;
            if b & 0x80 == 0 {
                break;
            }
        }
        match tag {
            // ES descriptor: ID, flags (and what they add), then its own descriptors inside.
            3 => {
                let flags = *esds.get(i + 2)?;
                i += 3;
                if flags & 0x80 != 0 {
                    i += 2;
                }
                if flags & 0x40 != 0 {
                    i += 1 + *esds.get(i)? as usize;
                }
                if flags & 0x20 != 0 {
                    i += 2;
                }
            }
            // Decoder config: object type, then 12 bytes, then the decoder-specific info inside.
            4 => {
                object = Some(*esds.get(i)?);
                i += 13;
            }
            5 => return Some((object?, esds.get(i..i + len)?.to_vec())),
            _ => i += len,
        }
    }
    object.map(|o| (o, Vec::new()))
}

/// Matroska's codec ID and private data for a track, from its MP4 sample entry; also the sound's rate and channels.
struct Codec {
    id: &'static str,
    private: Option<Vec<u8>>,
    /// Opus: the encoder's lead-in, in nanoseconds.
    delay: Option<u64>,
}

fn codec(t: &Track) -> Result<Codec, JoinError> {
    let e = &t.entry;
    let kind: [u8; 4] = e.get(4..8).and_then(|k| k.try_into().ok()).ok_or_else(|| JoinError::Damaged("no sample entry".into()))?;
    // A visual sample entry's own fields take 78 bytes, a sound one's 28 (version 0) before its boxes.
    const VISUAL: usize = 78;
    const SOUND: usize = 28;
    let unsupported = || JoinError::Unsupported(format!("Matroska can't take {} here", String::from_utf8_lossy(&kind)));
    let with = |id: &'static str, private: Option<&[u8]>| Codec { id, private: private.map(<[u8]>::to_vec), delay: None };
    Ok(match &kind {
        b"avc1" | b"avc3" => with("V_MPEG4/ISO/AVC", Some(child(e, VISUAL, b"avcC").ok_or_else(unsupported)?)),
        b"hvc1" | b"hev1" => with("V_MPEGH/ISO/HEVC", Some(child(e, VISUAL, b"hvcC").ok_or_else(unsupported)?)),
        b"av01" => with("V_AV1", child(e, VISUAL, b"av1C")),
        b"vp09" => with("V_VP9", None),
        b"vp08" => with("V_VP8", None),
        b"mp4a" => {
            let (object, config) = child(e, SOUND, b"esds").and_then(esds_config).ok_or_else(unsupported)?;
            match object {
                0x40 | 0x66 | 0x67 | 0x68 => with("A_AAC", Some(&config)),
                0x69 | 0x6B => with("A_MPEG/L3", None),
                _ => return Err(unsupported()),
            }
        }
        b"Opus" => {
            // dOps (big-endian) becomes OpusHead (little-endian), as Matroska's Opus mapping keeps it.
            let d = child(e, SOUND, b"dOps").ok_or_else(unsupported)?;
            let (channels, pre_skip, rate, gain, family) = (
                *d.get(1).ok_or_else(unsupported)?,
                u16::from_be_bytes([d[2], d[3]]),
                u32::from_be_bytes(d.get(4..8).ok_or_else(unsupported)?.try_into().unwrap()),
                i16::from_be_bytes(d.get(8..10).ok_or_else(unsupported)?.try_into().unwrap()),
                *d.get(10).ok_or_else(unsupported)?,
            );
            let mut head = b"OpusHead".to_vec();
            head.extend([1, channels]);
            head.extend(pre_skip.to_le_bytes());
            head.extend(rate.to_le_bytes());
            head.extend(gain.to_le_bytes());
            head.push(family);
            head.extend(d.get(11..).unwrap_or_default());
            Codec { id: "A_OPUS", private: Some(head), delay: Some(pre_skip as u64 * 1_000_000_000 / 48_000) }
        }
        b"fLaC" => {
            // dfLa holds the metadata blocks; Matroska wants them after "fLaC".
            let d = child(e, SOUND, b"dfLa").ok_or_else(unsupported)?;
            let mut private = b"fLaC".to_vec();
            private.extend(d.get(4..).unwrap_or_default());
            with("A_FLAC", Some(&private))
        }
        b"ac-3" => with("A_AC3", None),
        b"ec-3" => with("A_EAC3", None),
        b"tx3g" => with("S_TEXT/UTF8", None),
        _ => return Err(unsupported()),
    })
}

/// A sound entry's sample rate and channels.
fn sound_format(entry: &[u8]) -> (f64, u64) {
    let channels = entry.get(24..26).map(|b| u16::from_be_bytes([b[0], b[1]])).unwrap_or(2);
    let rate = entry.get(32..36).map(|b| u32::from_be_bytes(b.try_into().unwrap()) >> 16).unwrap_or(0);
    (rate as f64, channels as u64)
}

fn track_entry(t: &Track, number: u64) -> Result<Vec<u8>, JoinError> {
    let c = codec(t)?;
    let mut body = Vec::new();
    body.extend(uint(0xD7, number));
    body.extend(uint(0x73C5, number));
    body.extend(uint(0x83, match t.kind {
        Kind::Video => 1,
        Kind::Audio => 2,
        Kind::Text => 0x11,
    }));
    body.extend(uint(0x9C, 0)); // no lacing
    body.extend(string(0x22B59C, if t.language.is_empty() { "und" } else { &t.language }));
    body.extend(string(0x86, c.id));
    if let Some(p) = &c.private {
        body.extend(element(0x63A2, p));
    }
    if let Some(delay) = c.delay {
        body.extend(uint(0x56AA, delay));
        body.extend(uint(0x56BB, 80_000_000)); // Opus' seek pre-roll: 80 ms
    }
    match t.kind {
        Kind::Video => body.extend(element(0xE0, &[uint(0xB0, t.width as u64), uint(0xBA, t.height as u64)].concat())),
        Kind::Audio => {
            let (rate, channels) = sound_format(&t.entry);
            body.extend(element(0xE1, &[float(0xB5, rate), uint(0x9F, channels)].concat()));
        }
        Kind::Text => {}
    }
    Ok(element(TRACK_ENTRY, &body))
}

/// One block: which track and sample, and its header (and, for subtitles, its group's ending).
struct Block {
    track: usize,
    sample: usize,
    /// The bytes before the sample's (the block's ID, size, track, time and flags), and after it (a subtitle's
    /// duration).
    head: Vec<u8>,
    tail: Vec<u8>,
}

struct Cluster {
    time: i64,
    blocks: Vec<Block>,
    /// The cluster's body size, and whether it starts at a key frame of the picture (a cue).
    size: u64,
    cue: Option<usize>,
}

/// A text sample's payload: tx3g's 16-bit length, then the text (empty between cues).
fn text_of(sample: &[u8]) -> &[u8] {
    let n = sample.get(..2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize).unwrap_or(0);
    sample.get(2..2 + n).unwrap_or_default()
}

/// Writes `tracks` into one Matroska file at `path`, their bytes read from `spool`.
pub fn write(path: &Path, tracks: &[Track], spool: &mut Spool) -> Result<(), JoinError> {
    let tracks: Vec<&Track> = tracks.iter().filter(|t| !t.samples.is_empty()).collect();
    if tracks.is_empty() {
        return Err(JoinError::Damaged(crate::language::text("media.mp4.nothingToSave")));
    }
    let entries: Vec<Vec<u8>> = tracks.iter().enumerate().map(|(i, t)| track_entry(t, i as u64 + 1)).collect::<Result<_, _>>()?;
    // Each sample's presentation time on the file's timeline, in ms: as in the MP4, a track that starts later keeps its
    // pause, and its edit list's start is time 0 of its own (samples before it, a sound encoder's lead-in, come before).
    let origin = tracks.iter().map(|t| start_of(t)).fold(f64::INFINITY, f64::min);
    let time = |t: &Track, s: &super::Sample| -> i64 {
        let from = t.samples[0].dts + media_start_of(t);
        ((start_of(t) - origin) * MS + (s.dts + s.cts as i64 - from) as f64 * MS / t.timescale as f64).round() as i64
    };
    // Subtitle samples: their text, read now (they're small), and empty ones left out.
    let mut texts: Vec<Vec<Option<Vec<u8>>>> = Vec::new();
    for t in &tracks {
        let mut v = Vec::new();
        if t.kind == Kind::Text {
            let mut buf = Vec::new();
            for s in &t.samples {
                spool.read(s.offset, s.size, &mut buf)?;
                let text = text_of(&buf);
                v.push((!text.is_empty()).then(|| text.to_vec()));
            }
        }
        texts.push(v);
    }
    // In decode order across tracks, as the MP4's mdat.
    let mut order: Vec<(f64, usize, usize)> = Vec::new();
    for (ti, t) in tracks.iter().enumerate() {
        for (si, s) in t.samples.iter().enumerate() {
            if t.kind == Kind::Text && texts[ti][si].is_none() {
                continue;
            }
            order.push((s.dts as f64 / t.timescale as f64, ti, si));
        }
    }
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    // Times before 0 (a lead-in) move everything later by as much: Matroska's times start at 0.
    let shift = order.iter().map(|&(_, ti, si)| time(tracks[ti], &tracks[ti].samples[si])).min().unwrap_or(0).min(0);
    let video = tracks.iter().position(|t| t.kind == Kind::Video);
    let mut clusters: Vec<Cluster> = Vec::new();
    for &(_, ti, si) in &order {
        let t = tracks[ti];
        let s = &t.samples[si];
        let at = time(t, s) - shift;
        let key = s.sync;
        let starts = match clusters.last() {
            None => true,
            Some(c) => {
                let span = at - c.time;
                (Some(ti) == video && key && span >= 1000) || !(-32768..=32767).contains(&span) || span >= CLUSTER_MS
            }
        };
        if starts {
            clusters.push(Cluster { time: at.max(0), blocks: Vec::new(), size: 0, cue: None });
            if Some(ti) == video && key {
                clusters.last_mut().unwrap().cue = Some(ti);
            }
        }
        let c = clusters.last_mut().unwrap();
        let relative = ((at - c.time) as i16).to_be_bytes();
        let text = t.kind == Kind::Text;
        let data_len = if text { texts[ti][si].as_ref().map_or(0, Vec::len) } else { s.size as usize } as u64;
        let (head, tail) = if text {
            // A subtitle shows for its sample's duration: a BlockGroup with a Block and its BlockDuration.
            let duration = (s.duration as f64 * MS / t.timescale as f64).round() as u64;
            let block_body = 4 + data_len;
            let tail = uint(BLOCK_DURATION, duration);
            let mut block = id_bytes(BLOCK);
            block.extend(size_bytes(block_body));
            block.extend([0x80 | (ti as u8 + 1), relative[0], relative[1], 0]);
            let group_body = block.len() as u64 + data_len + tail.len() as u64;
            let mut head = id_bytes(BLOCK_GROUP);
            head.extend(size_bytes(group_body));
            head.extend(block);
            (head, tail)
        } else {
            let mut head = id_bytes(SIMPLE_BLOCK);
            head.extend(size_bytes(4 + data_len));
            head.extend([0x80 | (ti as u8 + 1), relative[0], relative[1], if key { 0x80 } else { 0 }]);
            (head, Vec::new())
        };
        c.size += head.len() as u64 + data_len + tail.len() as u64;
        c.blocks.push(Block { track: ti, sample: si, head, tail });
    }
    for c in &mut clusters {
        c.size += uint(0xE7, c.time as u64).len() as u64;
    }
    let duration = tracks
        .iter()
        .map(|t| {
            let last = t.samples.last().unwrap();
            time(t, last) - shift + (last.duration as f64 * MS / t.timescale as f64).round() as i64
        })
        .max()
        .unwrap_or(0);

    let mut info = Vec::new();
    info.extend(uint(0x2AD7B1, 1_000_000));
    info.extend(string(0x4D80, "Herb's Download Manager"));
    info.extend(string(0x5741, "Herb's Download Manager"));
    info.extend(float(0x4489, duration.max(0) as f64));
    let info = element(INFO, &info);
    let tracks_el = element(TRACKS, &entries.concat());
    // The seek head's positions are 8-byte numbers, so its size is known before them.
    let seek = |id: u32, at: u64| element(SEEK, &[element(SEEK_ID, &id_bytes(id)), uint8(SEEK_POSITION, at)].concat());
    let seek_head_len = element(SEEK_HEAD, &[seek(INFO, 0), seek(TRACKS, 0), seek(CUES, 0)].concat()).len() as u64;
    let info_at = seek_head_len;
    let tracks_at = info_at + info.len() as u64;
    let mut at = tracks_at + tracks_el.len() as u64;
    let mut cluster_at = Vec::new();
    for c in &clusters {
        cluster_at.push(at);
        at += (id_bytes(CLUSTER).len() + size_bytes(c.size).len()) as u64 + c.size;
    }
    let cues_at = at;
    let mut cues = Vec::new();
    for (c, &pos) in clusters.iter().zip(&cluster_at) {
        if let Some(ti) = c.cue {
            let positions = element(0xB7, &[uint(0xF7, ti as u64 + 1), uint(0xF1, pos)].concat());
            cues.extend(element(0xBB, &[uint(0xB3, c.time as u64), positions].concat()));
        }
    }
    let cues = if cues.is_empty() { Vec::new() } else { element(CUES, &cues) };
    let seek_head = element(
        SEEK_HEAD,
        &[seek(INFO, info_at), seek(TRACKS, tracks_at), if cues.is_empty() { seek(CUES, 0) } else { seek(CUES, cues_at) }].concat(),
    );
    let segment_len = cues_at + cues.len() as u64;

    let header = element(
        EBML,
        &[uint(0x4286, 1), uint(0x42F7, 1), uint(0x42F2, 4), uint(0x42F3, 8), string(0x4282, "matroska"), uint(0x4287, 4), uint(0x4285, 2)].concat(),
    );
    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
    out.write_all(&header)?;
    out.write_all(&id_bytes(SEGMENT))?;
    out.write_all(&size8(segment_len))?;
    out.write_all(&seek_head)?;
    out.write_all(&info)?;
    out.write_all(&tracks_el)?;
    let mut buf = Vec::new();
    for c in &clusters {
        out.write_all(&id_bytes(CLUSTER))?;
        out.write_all(&size_bytes(c.size))?;
        out.write_all(&uint(0xE7, c.time as u64))?;
        for b in &c.blocks {
            out.write_all(&b.head)?;
            if let Some(Some(text)) = texts[b.track].get(b.sample) {
                out.write_all(text)?;
            } else {
                let s = tracks[b.track].samples[b.sample];
                spool.read(s.offset, s.size, &mut buf)?;
                out.write_all(&buf)?;
            }
            out.write_all(&b.tail)?;
        }
    }
    out.write_all(&cues)?;
    out.flush()?;
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ebml_numbers() {
        assert_eq!(size_bytes(0), [0x80]);
        assert_eq!(size_bytes(126), [0xFE]);
        // 127 in one byte would be "unknown size".
        assert_eq!(size_bytes(127), [0x40, 0x7F]);
        assert_eq!(size_bytes(16_382), [0x7F, 0xFE]);
        assert_eq!(size_bytes(16_383), [0x20, 0x3F, 0xFF]);
        assert_eq!(id_bytes(SEGMENT), [0x18, 0x53, 0x80, 0x67]);
        assert_eq!(id_bytes(0xA3), [0xA3]);
        assert_eq!(uint(0xD7, 1), [0xD7, 0x81, 1]);
        assert_eq!(uint(0xE7, 0), [0xE7, 0x81, 0]);
        assert_eq!(size8(5), [1, 0, 0, 0, 0, 0, 0, 5]);
    }

    #[test]
    fn aac_config_from_esds() {
        // ES descriptor (ID 0, no flags) > decoder config (AAC) > specific info 0x12 0x10.
        let esds = [0, 0, 0, 0, 3, 25, 0, 0, 0, 4, 17, 0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 2, 0x12, 0x10, 6, 1, 2];
        assert_eq!(esds_config(&esds), Some((0x40, vec![0x12, 0x10])));
    }
}
