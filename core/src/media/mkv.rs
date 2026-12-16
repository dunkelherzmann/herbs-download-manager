//! Writes joined tracks as Matroska (`.mkv`) instead of MP4 (dunkelherzmann's format choice, 2026-12-04): the same samples,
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
const CODEC_DELAY: u32 = 0x56AA;
const DISCARD_PADDING: u32 = 0x75A2;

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

/// A signed number in as few bytes as it needs (its top bit the sign).
fn int(id: u32, v: i64) -> Vec<u8> {
    let b = v.to_be_bytes();
    let mut skip = 0;
    while skip < 7 && ((b[skip] == 0 && b[skip + 1] & 0x80 == 0) || (b[skip] == 0xFF && b[skip + 1] & 0x80 != 0)) {
        skip += 1;
    }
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

/// The AudioSpecificConfig of an `mp4a` sample entry whose sound is AAC (MPEG-4 audio, or MPEG-2 AAC Main, LC or SSR).
pub(crate) fn aac_config(entry: &[u8]) -> Option<Vec<u8>> {
    if entry.get(4..8) != Some(b"mp4a") || is_mp3(entry) {
        return None;
    }
    let (object, config) = child(entry, SOUND, b"esds").and_then(esds_config)?;
    (matches!(object, 0x40 | 0x66 | 0x67 | 0x68) && !config.is_empty()).then_some(config)
}

/// Whether a sound sample entry holds MP3 (MPEG audio): `.mp3`, or `mp4a` whose object type says so: MPEG audio's own,
/// or MPEG-4 audio whose configuration says layer III (`mp4a.40.34`: the escape 31, then 34 − 32 in six bits).
pub(crate) fn is_mp3(entry: &[u8]) -> bool {
    match entry.get(4..8) {
        Some(b".mp3") => true,
        Some(b"mp4a") => child(entry, SOUND, b"esds").and_then(esds_config).is_some_and(|(object, config)| {
            matches!(object, 0x69 | 0x6B) || object == 0x40 && matches!(config[..], [0xF8, b, ..] if b & 0xE0 == 0x40)
        }),
        _ => false,
    }
}

/// A visual sample entry's own fields take 78 bytes, a sound one's 28 (version 0) before its boxes.
const VISUAL: usize = 78;
const SOUND: usize = 28;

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
                _ if is_mp3(e) => with("A_MPEG/L3", None),
                0x40 | 0x66 | 0x67 | 0x68 => with("A_AAC", Some(&config)),
                _ => return Err(unsupported()),
            }
        }
        b"Opus" => {
            // dOps (big-endian) becomes OpusHead (little-endian), as Matroska's Opus mapping keeps it.
            let d = child(e, SOUND, b"dOps").ok_or_else(unsupported)?;
            let (channels, pre_skip, rate, gain, family) = (
                *d.get(1).ok_or_else(unsupported)?,
                u16::from_be_bytes(d.get(2..4).ok_or_else(unsupported)?.try_into().unwrap()),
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
        b".mp3" => with("A_MPEG/L3", None),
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

/// A sound track's lead-in, in its own timescale: the samples its edit list starts after (an AAC encoder's priming),
/// which Matroska keeps as the track's CodecDelay for players to decode and drop, as an MP4's edit list has them do.
/// Opus has its own (its pre-skip).
fn lead_in(t: &Track) -> i64 {
    if t.kind != Kind::Audio || t.edit.is_none() || t.entry.get(4..8) == Some(b"Opus") {
        return 0;
    }
    media_start_of(t)
}

/// A sound track's padding after its end, in its own timescale: what the edit list leaves out of its last sample.
fn padding(t: &Track) -> u64 {
    let Some(shown) = t.shown.filter(|_| t.kind == Kind::Audio) else { return 0 };
    let total: u64 = t.samples.iter().map(|s| s.duration as u64).sum();
    let last = t.samples.last().map_or(0, |s| s.duration as u64);
    // Only within the last sample: more would be a damaged edit list, not padding.
    (total.saturating_sub(lead_in(t) as u64)).saturating_sub(shown).min(last)
}

/// Nanoseconds of `samples` at `timescale`.
fn nanoseconds(samples: u64, timescale: u32) -> u64 {
    (samples as u128 * 1_000_000_000 / timescale.max(1) as u128) as u64
}

fn track_entry(t: &Track, number: u64) -> Result<Vec<u8>, JoinError> {
    let mut c = codec(t)?;
    if lead_in(t) > 0 {
        c.delay = Some(nanoseconds(lead_in(t) as u64, t.timescale));
    }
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
        body.extend(uint(CODEC_DELAY, delay));
        if c.id == "A_OPUS" {
            body.extend(uint(0x56BB, 80_000_000)); // Opus' seek pre-roll: 80 ms
        }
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
    // A sound's lead-in stays before its start: its CodecDelay moves its blocks that much later, and players move
    // them back and drop it.
    let time = |t: &Track, s: &super::Sample| -> i64 {
        let from = t.samples[0].dts + media_start_of(t) - lead_in(t);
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
    // In decode order across tracks, each track's decode times on the file's timeline (a sound's lead-in where its
    // CodecDelay puts it, beside the video it leads into).
    let mut order: Vec<(f64, usize, usize)> = Vec::new();
    for (ti, t) in tracks.iter().enumerate() {
        let from = t.samples.first().map_or(0, |s| s.dts) + media_start_of(t) - lead_in(t);
        for (si, s) in t.samples.iter().enumerate() {
            if t.kind == Kind::Text && texts[ti][si].is_none() {
                continue;
            }
            order.push((start_of(t) - origin + (s.dts - from) as f64 / t.timescale as f64, ti, si));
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
        // A subtitle shows for its sample's duration, and a sound's last block says how much of it is padding: each a
        // BlockGroup with a Block and that after it.
        let pad = if t.kind == Kind::Audio && si + 1 == t.samples.len() { padding(t) } else { 0 };
        let (head, tail) = if text || pad > 0 {
            let tail = if text {
                uint(BLOCK_DURATION, (s.duration as f64 * MS / t.timescale as f64).round() as u64)
            } else {
                int(DISCARD_PADDING, nanoseconds(pad, t.timescale) as i64)
            };
            let block_body = 4 + data_len;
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
            // Where it ends as it plays: less its lead-in (its CodecDelay) and its padding.
            let last = t.samples.last().unwrap();
            let end = last.dts + last.duration as i64 - lead_in(t) - padding(t) as i64;
            time(t, last) - shift + ((end - last.dts) as f64 * MS / t.timescale as f64).round() as i64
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
        assert_eq!(int(0x75A2, 0), [0x75, 0xA2, 0x81, 0]);
        assert_eq!(int(0x75A2, 127), [0x75, 0xA2, 0x81, 0x7F]);
        assert_eq!(int(0x75A2, 128), [0x75, 0xA2, 0x82, 0, 0x80], "a 0 in front keeps it positive");
        assert_eq!(int(0x75A2, -1), [0x75, 0xA2, 0x81, 0xFF]);
        assert_eq!(int(0x75A2, -129), [0x75, 0xA2, 0x82, 0xFF, 0x7F]);
        assert_eq!(nanoseconds(1024, 48_000), 21_333_333);
        assert_eq!(size8(5), [1, 0, 0, 0, 0, 0, 0, 5]);
    }

    use super::super::bits::Boxes;
    use super::super::Sample;

    /// An element as read back: its ID, and its body's place in the file.
    #[derive(Debug, Clone, Copy)]
    struct El {
        id: u32,
        at: usize,
        body: usize,
        end: usize,
    }

    fn vint(d: &[u8], at: usize, keep_marker: bool) -> (u64, usize) {
        let len = d[at].leading_zeros() as usize + 1;
        let mut v = if keep_marker { d[at] as u64 } else { (d[at] as u64) & (0xFFu64 >> len) };
        for i in 1..len {
            v = (v << 8) | d[at + i] as u64;
        }
        (v, len)
    }

    /// The elements in `d[from..to]`, one level.
    fn children(d: &[u8], from: usize, to: usize) -> Vec<El> {
        let mut out = Vec::new();
        let mut at = from;
        while at < to {
            let (id, il) = vint(d, at, true);
            let (size, sl) = vint(d, at + il, false);
            let body = at + il + sl;
            out.push(El { id: id as u32, at, body, end: body + size as usize });
            at = body + size as usize;
        }
        assert_eq!(at, to, "the elements fill their parent exactly");
        out
    }

    fn one(d: &[u8], parent: El, id: u32) -> El {
        let found: Vec<El> = children(d, parent.body, parent.end).into_iter().filter(|e| e.id == id).collect();
        assert_eq!(found.len(), 1, "one {id:x}");
        found[0]
    }

    fn uint_of(d: &[u8], e: El) -> u64 {
        d[e.body..e.end].iter().fold(0, |v, b| (v << 8) | *b as u64)
    }

    fn float_of(d: &[u8], e: El) -> f64 {
        f64::from_be_bytes(d[e.body..e.end].try_into().unwrap())
    }

    fn spool(name: &str) -> (crate::scratch::Scratch, Spool) {
        let dir = crate::scratch::Scratch::dir(&format!("hd-mkv-{name}"));
        let s = Spool::create(&dir.join("spool")).unwrap();
        (dir, s)
    }

    fn avc_entry() -> Vec<u8> {
        let mut b = Boxes::default();
        b.begin(b"avc1").zeros(6).u16(1).zeros(16).u16(640).u16(360).u32(0x0048_0000).u32(0x0048_0000);
        b.u32(0).u16(1).zeros(32).u16(0x18).u16(0xffff);
        b.begin(b"avcC").bytes(&[1, 0x64, 0, 0x1f, 0xff, 0xe0, 0]).end();
        b.end();
        b.out
    }

    /// A sound sample entry `kind` at `rate` with `channels`, holding `child`'s box.
    fn sound_entry(kind: &[u8; 4], channels: u16, rate: u32, child: Option<(&[u8; 4], &[u8])>) -> Vec<u8> {
        let mut b = Boxes::default();
        b.begin(kind).zeros(6).u16(1).zeros(8).u16(channels).u16(16).zeros(4).u32(rate << 16);
        if let Some((k, body)) = child {
            b.begin(k).bytes(body).end();
        }
        b.end();
        b.out
    }

    const ESDS_AAC: [u8; 31] = [0, 0, 0, 0, 3, 25, 0, 0, 0, 4, 17, 0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 2, 0x11, 0x90, 6, 1, 2];

    fn track(kind: Kind, timescale: u32, entry: Vec<u8>, samples: Vec<Sample>) -> Track {
        Track { kind, timescale, entry, width: 640, height: 360, language: "eng".into(), samples, edit: None, shown: None }
    }

    /// A file's structure, read back: the segment's size, the seek head's targets, the tracks, every block's track,
    /// time and key flag per cluster, and the cues.
    #[test]
    fn a_written_file_holds_what_players_read_it_by() {
        let (dir, mut sp) = spool("layout");
        // Video: 3 s at 30 fps (timescale 90,000), a key frame each second, B-frames' offsets on the others.
        let mut video = Vec::new();
        for i in 0..90i64 {
            let at = sp.put(&[i as u8; 7]).unwrap();
            video.push(Sample { dts: i * 3000, cts: if i % 30 == 0 { 0 } else { 6000 }, duration: 3000, sync: i % 30 == 0, offset: at, size: 7 });
        }
        // Sound: 48 kHz AAC, 1,024 per block, from 0.
        let mut sound = Vec::new();
        for i in 0..141i64 {
            let at = sp.put(&[0xA0, i as u8]).unwrap();
            sound.push(Sample { dts: i * 1024, cts: 0, duration: 1024, sync: true, offset: at, size: 2 });
        }
        // Subtitles (ms): "Hi" 0.5–2 s, nothing 2–2.5 s, "Yo" 2.5–3 s.
        let mut text = Vec::new();
        for (dts, words, dur) in [(0i64, "", 500u32), (500, "Hi", 1500), (2000, "", 500), (2500, "Yo", 500)] {
            let mut b = (words.len() as u16).to_be_bytes().to_vec();
            b.extend(words.as_bytes());
            let at = sp.put(&b).unwrap();
            text.push(Sample { dts, cts: 0, duration: dur, sync: true, offset: at, size: b.len() as u32 });
        }
        let tracks = vec![
            track(Kind::Video, 90_000, avc_entry(), video),
            track(Kind::Audio, 48_000, sound_entry(b"mp4a", 2, 48_000, Some((b"esds", &ESDS_AAC))), sound),
            track(Kind::Text, 1000, b"\0\0\0\x08tx3g".to_vec(), text),
        ];
        let path = dir.join("out.mkv");
        write(&path, &tracks, &mut sp).unwrap();
        let d = std::fs::read(&path).unwrap();
        let top = children(&d, 0, d.len());
        assert_eq!(top.iter().map(|e| e.id).collect::<Vec<_>>(), [EBML, SEGMENT]);
        let (ebml, seg) = (top[0], top[1]);
        assert_eq!(&d[one(&d, ebml, 0x4282).body..one(&d, ebml, 0x4282).end], b"matroska");
        assert_eq!(seg.end, d.len(), "the segment's size is the rest of the file");
        let parts = children(&d, seg.body, seg.end);
        let ids: Vec<u32> = parts.iter().map(|e| e.id).collect();
        assert_eq!(ids[..3], [SEEK_HEAD, INFO, TRACKS]);
        assert_eq!(*ids.last().unwrap(), CUES);
        // Each seek points at its element, counted from the segment's body.
        for seek in children(&d, parts[0].body, parts[0].end) {
            let id = uint_of(&d, one(&d, seek, SEEK_ID)) as u32;
            let pos = uint_of(&d, one(&d, seek, SEEK_POSITION)) as usize;
            let target = parts.iter().find(|e| e.at == seg.body + pos).unwrap_or_else(|| panic!("seek {id:x} at {pos} points at nothing"));
            assert_eq!(target.id, id);
        }
        let info = parts[1];
        assert_eq!(uint_of(&d, one(&d, info, 0x2AD7B1)), 1_000_000);
        // The longest track: the video's last frame shown at 3,033.3 ms (rounded) and lasting 33.3 (rounded).
        assert_eq!(float_of(&d, one(&d, info, 0x4489)), 3033.0 + 33.0);
        let entries = children(&d, parts[2].body, parts[2].end);
        assert_eq!(entries.len(), 3);
        let codec = |e: El| String::from_utf8(d[one(&d, e, 0x86).body..one(&d, e, 0x86).end].to_vec()).unwrap();
        assert_eq!([codec(entries[0]), codec(entries[1]), codec(entries[2])], ["V_MPEG4/ISO/AVC", "A_AAC", "S_TEXT/UTF8"]);
        assert_eq!(&d[one(&d, entries[0], 0x63A2).body..one(&d, entries[0], 0x63A2).end], &[1, 0x64, 0, 0x1f, 0xff, 0xe0, 0], "the avcC as it was");
        assert_eq!(&d[one(&d, entries[1], 0x63A2).body..one(&d, entries[1], 0x63A2).end], &[0x11, 0x90], "the AAC configuration");
        let picture = one(&d, entries[0], 0xE0);
        assert_eq!((uint_of(&d, one(&d, picture, 0xB0)), uint_of(&d, one(&d, picture, 0xBA))), (640, 360));
        let audio = one(&d, entries[1], 0xE1);
        assert_eq!((float_of(&d, one(&d, audio, 0xB5)), uint_of(&d, one(&d, audio, 0x9F))), (48_000.0, 2));
        assert_eq!(uint_of(&d, one(&d, entries[2], 0x83)), 0x11, "a subtitle track");
        assert_eq!(&d[one(&d, entries[1], 0x22B59C).body..one(&d, entries[1], 0x22B59C).end], b"eng");

        // Clusters: a new one at each key frame a second on; every block where its sample was, at its time.
        let clusters: Vec<El> = parts.iter().copied().filter(|e| e.id == CLUSTER).collect();
        assert_eq!(clusters.len(), 3, "one per key frame");
        let mut blocks: Vec<(u8, i64, bool, Vec<u8>, Option<u64>)> = Vec::new();
        let mut starts = Vec::new();
        for c in &clusters {
            let time = uint_of(&d, one(&d, *c, 0xE7)) as i64;
            starts.push(time);
            for e in children(&d, c.body, c.end) {
                let (block, duration) = match e.id {
                    SIMPLE_BLOCK => (e, None),
                    BLOCK_GROUP => (one(&d, e, BLOCK), Some(uint_of(&d, one(&d, e, BLOCK_DURATION)))),
                    _ => continue,
                };
                let b = &d[block.body..block.end];
                let rel = i16::from_be_bytes([b[1], b[2]]) as i64;
                blocks.push((b[0] & 0x7f, time + rel, b[3] & 0x80 != 0, b[4..].to_vec(), duration));
            }
        }
        assert_eq!(starts, [0, 1000, 2000], "clusters start at the key frames' times");
        let of = |t: u8| blocks.iter().filter(|b| b.0 == t).cloned().collect::<Vec<_>>();
        let (v, a, s) = (of(1), of(2), of(3));
        assert_eq!(v.len(), 90);
        for (i, b) in v.iter().enumerate() {
            let pts = (i as f64 * 3000.0 + if i % 30 == 0 { 0.0 } else { 6000.0 }) / 90.0;
            assert_eq!(b.1, pts.round() as i64, "frame {i}'s time");
            assert_eq!(b.2, i % 30 == 0, "frame {i}'s key flag");
            assert_eq!(b.3, vec![i as u8; 7], "frame {i}'s bytes");
        }
        assert_eq!(a.len(), 141);
        assert_eq!(a[3].1, (3.0 * 1024.0 / 48.0_f64).round() as i64);
        assert!(a.iter().all(|b| b.2), "every sound block is a key");
        assert_eq!(s.iter().map(|b| (b.1, String::from_utf8(b.3.clone()).unwrap(), b.4)).collect::<Vec<_>>(),
                   [(500, "Hi".to_string(), Some(1500)), (2500, "Yo".to_string(), Some(500))], "the texts, without the empty ones, each for its time");
        // Cues: each cluster's start, pointing at it.
        let cues = parts.last().unwrap();
        let points = children(&d, cues.body, cues.end);
        assert_eq!(points.len(), 3);
        for (p, c) in points.iter().zip(&clusters) {
            let positions = one(&d, *p, 0xB7);
            assert_eq!(uint_of(&d, one(&d, positions, 0xF7)), 1, "on the picture's track");
            assert_eq!(seg.body + uint_of(&d, one(&d, positions, 0xF1)) as usize, c.at, "pointing at its cluster");
            assert_eq!(uint_of(&d, one(&d, *p, 0xB3)), uint_of(&d, one(&d, *c, 0xE7)));
        }
    }

    /// Without key frames for a while, a cluster still ends every 5 s; a sound track that starts with a lead-in
    /// (its edit list starting 2,048 in) keeps it as its CodecDelay, its blocks that much later, from 0.
    #[test]
    fn long_runs_split_and_a_lead_in_is_the_codec_delay() {
        let (dir, mut sp) = spool("split");
        let mut sound = Vec::new();
        for i in 0..600i64 {
            let at = sp.put(&[1]).unwrap();
            sound.push(Sample { dts: i * 1024, cts: 0, duration: 1024, sync: true, offset: at, size: 1 });
        }
        let mut t = track(Kind::Audio, 48_000, sound_entry(b"mp4a", 2, 48_000, Some((b"esds", &ESDS_AAC))), sound);
        t.edit = Some((0.0, 2048));
        let path = dir.join("out.mkv");
        write(&path, &[t], &mut sp).unwrap();
        let d = std::fs::read(&path).unwrap();
        let seg = children(&d, 0, d.len())[1];
        let parts = children(&d, seg.body, seg.end);
        let clusters: Vec<El> = parts.iter().copied().filter(|e| e.id == CLUSTER).collect();
        let starts: Vec<u64> = clusters.iter().map(|c| uint_of(&d, one(&d, *c, 0xE7))).collect();
        // 600 blocks of 21.33 ms = 12.8 s: a new cluster at the first block 5 s or more after the last's start.
        assert_eq!(starts.len(), 3, "{starts:?}");
        assert_eq!(starts[0], 0, "the first block (lead-in) at 0");
        for w in starts.windows(2) {
            assert!(w[1] >= w[0] + 5000 && w[1] < w[0] + 5022, "{starts:?}");
        }
        let first = children(&d, clusters[0].body, clusters[0].end).into_iter().filter(|e| e.id == SIMPLE_BLOCK).nth(2).unwrap();
        let rel = i16::from_be_bytes([d[first.body + 1], d[first.body + 2]]);
        assert_eq!(rel, 43, "the third block, where presentation starts, 42.7 ms after the lead-in's first");
        let entry = children(&d, one(&d, parts.iter().copied().find(|e| e.id == TRACKS).unwrap(), TRACK_ENTRY).body, d.len());
        let delay = entry.iter().copied().find(|e| e.id == CODEC_DELAY).expect("a CodecDelay");
        assert_eq!(uint_of(&d, delay), 42_666_666, "2,048 of 48,000 in ns");
        assert!(entry.iter().all(|e| e.id != 0x56BB), "no seek pre-roll: that's Opus'");
        // No cues without a picture: the seek head points at none.
        assert!(parts.iter().all(|e| e.id != CUES));
    }

    #[test]
    fn blocks_come_in_time_order_and_a_lead_in_stays_before_the_others_start() {
        let (dir, mut sp) = spool("order");
        // Video at 30 fps (timescale 90,000) from 0; sound (48 kHz) with an encoder lead-in of 2,048 before its
        // presentation starts, at the video's 0.
        let mut video = Vec::new();
        for i in 0..30i64 {
            let at = sp.put(&[i as u8; 3]).unwrap();
            video.push(Sample { dts: i * 3000, cts: 0, duration: 3000, sync: i == 0, offset: at, size: 3 });
        }
        let mut sound = Vec::new();
        for i in 0..49i64 {
            let at = sp.put(&[0xA0, i as u8]).unwrap();
            sound.push(Sample { dts: i * 1024, cts: 0, duration: 1024, sync: true, offset: at, size: 2 });
        }
        let mut s = track(Kind::Audio, 48_000, sound_entry(b"mp4a", 2, 48_000, Some((b"esds", &ESDS_AAC))), sound);
        s.edit = Some((0.0, 2048));
        let path = dir.join("out.mkv");
        write(&path, &[track(Kind::Video, 90_000, avc_entry(), video), s], &mut sp).unwrap();
        let d = std::fs::read(&path).unwrap();
        let seg = children(&d, 0, d.len())[1];
        let parts = children(&d, seg.body, seg.end);
        let cluster = parts.iter().copied().find(|e| e.id == CLUSTER).unwrap();
        // (track, time in ms) of each block, as written.
        let blocks: Vec<(u8, i16)> = children(&d, cluster.body, cluster.end)
            .into_iter()
            .filter(|e| e.id == SIMPLE_BLOCK)
            .map(|b| (d[b.body] & 0x7f, i16::from_be_bytes([d[b.body + 1], d[b.body + 2]])))
            .collect();
        assert!(blocks.windows(2).all(|w| w[0].1 <= w[1].1), "blocks in time order, the tracks interleaved: {blocks:?}");
        // The sound's blocks 42.7 ms later than it plays (its CodecDelay, which players take off), so its lead-in is at
        // 0 with the video's first frame, and its presentation at 43 as written: at 0 once the delay is taken off.
        let first = |track: u8, n: usize| blocks.iter().filter(|b| b.0 == track).nth(n).unwrap().1;
        assert_eq!(first(2, 0), 0);
        assert_eq!(first(2, 2), 43);
        assert_eq!(first(1, 0), 0, "{blocks:?}");
        // The duration: the sound's end as it plays (49 blocks of 21.3 ms less the lead-in), past the video's (1 s).
        let info = parts.iter().copied().find(|e| e.id == INFO).unwrap();
        assert_eq!(float_of(&d, one(&d, info, 0x4489)), 1003.0);
    }

    /// A whole file's edit list that ends inside its sound's last block (the encoder's padding): that block goes in a
    /// BlockGroup whose DiscardPadding says how much of it players drop, as ffmpeg writes it.
    #[test]
    fn the_padding_after_a_sounds_end_is_its_last_blocks_discard_padding() {
        let (dir, mut sp) = spool("padding");
        let mut sound = Vec::new();
        for i in 0..10i64 {
            let at = sp.put(&[0xA0, i as u8]).unwrap();
            sound.push(Sample { dts: i * 1024, cts: 0, duration: 1024, sync: true, offset: at, size: 2 });
        }
        let mut s = track(Kind::Audio, 48_000, sound_entry(b"mp4a", 2, 48_000, Some((b"esds", &ESDS_AAC))), sound);
        // From 1,024 in (a block of lead-in), 8,000 shown: of the 9,216 after it, the last 1,216 aren't, which is more
        // than a block, so only the last block's 1,024 are dropped.
        s.edit = Some((0.0, 1024));
        s.shown = Some(8000);
        assert_eq!(padding(&s), 1024);
        s.shown = Some(8800);
        assert_eq!(padding(&s), 416);
        let path = dir.join("out.mkv");
        write(&path, &[s], &mut sp).unwrap();
        let d = std::fs::read(&path).unwrap();
        let seg = children(&d, 0, d.len())[1];
        let parts = children(&d, seg.body, seg.end);
        let cluster = parts.iter().copied().find(|e| e.id == CLUSTER).unwrap();
        let blocks = children(&d, cluster.body, cluster.end);
        assert_eq!(blocks.iter().filter(|e| e.id == SIMPLE_BLOCK).count(), 9, "the others as they were");
        let group = *blocks.last().unwrap();
        assert_eq!(group.id, BLOCK_GROUP, "the last block in a group");
        let block = one(&d, group, BLOCK);
        assert_eq!(&d[block.body + 4..block.end], &[0xA0, 9], "the last sample's bytes");
        let pad = one(&d, group, DISCARD_PADDING);
        assert_eq!(&d[pad.body..pad.end], &[0, 0x84, 0x3E, 0x2A], "416 of 48,000 = 8,666,666 ns, signed (a 0 in front)");
        // The duration: 10 blocks less the lead-in and the padding = 8,800 of 48,000.
        let info = parts.iter().copied().find(|e| e.id == INFO).unwrap();
        assert_eq!(float_of(&d, one(&d, info, 0x4489)), 183.0);
        // No edit list: nothing dropped.
        let mut plain = track(Kind::Audio, 48_000, Vec::new(), vec![Sample { dts: 0, cts: 0, duration: 1024, sync: true, offset: 0, size: 1 }]);
        plain.shown = Some(10);
        assert_eq!((lead_in(&plain), padding(&plain)), (0, 1014), "an edit's length counts from the first sample without a start");
        plain.shown = None;
        assert_eq!(padding(&plain), 0);
    }

    #[test]
    fn a_stream_that_starts_late_starts_at_0_and_keeps_the_gap_between_its_tracks() {
        // As a stream joined from the middle of a live one: the video's first frame at 10 s, the sound's at 10.5 s.
        let (dir, mut sp) = spool("late");
        let mut video = Vec::new();
        for i in 0..30i64 {
            let at = sp.put(&[i as u8; 3]).unwrap();
            video.push(Sample { dts: 900_000 + i * 3000, cts: 0, duration: 3000, sync: i == 0, offset: at, size: 3 });
        }
        let mut sound = Vec::new();
        for i in 0..10i64 {
            let at = sp.put(&[0xA0, i as u8]).unwrap();
            sound.push(Sample { dts: 504_000 + i * 1024, cts: 0, duration: 1024, sync: true, offset: at, size: 2 });
        }
        let tracks = [
            track(Kind::Video, 90_000, avc_entry(), video),
            track(Kind::Audio, 48_000, sound_entry(b"mp4a", 2, 48_000, Some((b"esds", &ESDS_AAC))), sound),
        ];
        let path = dir.join("out.mkv");
        write(&path, &tracks, &mut sp).unwrap();
        let d = std::fs::read(&path).unwrap();
        let seg = children(&d, 0, d.len())[1];
        let parts = children(&d, seg.body, seg.end);
        let cluster = parts.iter().copied().find(|e| e.id == CLUSTER).unwrap();
        assert_eq!(uint_of(&d, one(&d, cluster, 0xE7)), 0);
        let blocks: Vec<(u8, i16)> = children(&d, cluster.body, cluster.end)
            .into_iter()
            .filter(|e| e.id == SIMPLE_BLOCK)
            .map(|b| (d[b.body] & 0x7f, i16::from_be_bytes([d[b.body + 1], d[b.body + 2]])))
            .collect();
        assert_eq!(blocks[0], (1, 0), "the video first, at 0: {blocks:?}");
        assert_eq!(blocks.iter().find(|b| b.0 == 2), Some(&(2, 500)), "the sound half a second later: {blocks:?}");
        assert!(blocks.windows(2).all(|w| w[0].1 <= w[1].1), "{blocks:?}");
        let info = parts.iter().copied().find(|e| e.id == INFO).unwrap();
        assert_eq!(float_of(&d, one(&d, info, 0x4489)), 1000.0, "the video's 1 s, the sound ending before it");
    }

    #[test]
    fn each_codec_has_its_matroska_name_and_private_data() {
        let t = |entry: Vec<u8>, kind: Kind| track(kind, 48_000, entry, Vec::new());
        let visual = |kind: &[u8; 4], child: Option<(&[u8; 4], &[u8])>| {
            let mut b = Boxes::default();
            b.begin(kind).zeros(78);
            if let Some((k, body)) = child {
                b.begin(k).bytes(body).end();
            }
            b.end();
            b.out
        };
        let c = |entry: Vec<u8>, kind: Kind| codec(&t(entry, kind)).map(|c| (c.id, c.private, c.delay));
        assert_eq!(c(visual(b"av01", Some((b"av1C", &[0x81, 1, 2]))), Kind::Video).unwrap(), ("V_AV1", Some(vec![0x81, 1, 2]), None));
        assert_eq!(c(visual(b"vp09", None), Kind::Video).unwrap(), ("V_VP9", None, None));
        assert_eq!(c(visual(b"vp08", None), Kind::Video).unwrap(), ("V_VP8", None, None));
        assert_eq!(c(visual(b"hev1", Some((b"hvcC", &[1, 2]))), Kind::Video).unwrap(), ("V_MPEGH/ISO/HEVC", Some(vec![1, 2]), None));
        assert_eq!(c(visual(b"avc3", Some((b"avcC", &[9]))), Kind::Video).unwrap(), ("V_MPEG4/ISO/AVC", Some(vec![9]), None));
        assert!(c(visual(b"avc1", None), Kind::Video).is_err(), "H.264 without its configuration");
        // Opus: dOps (version 0, 2 channels, pre-skip 312, 48 kHz, gain -3, family 0) as OpusHead.
        let dops = [0, 2, 0x01, 0x38, 0, 0, 0xBB, 0x80, 0xFF, 0xFD, 0];
        let head = [b"OpusHead".as_slice(), &[1, 2, 0x38, 0x01, 0x80, 0xBB, 0, 0, 0xFD, 0xFF, 0]].concat();
        assert_eq!(c(sound_entry(b"Opus", 2, 48_000, Some((b"dOps", &dops))), Kind::Audio).unwrap(), ("A_OPUS", Some(head), Some(6_500_000)));
        // A dOps cut short is refused as Matroska can't take it, never a panic (it read d[2] and d[3] unchecked).
        for short in [&dops[..1], &dops[..2], &dops[..3], &dops[..9]] {
            assert!(matches!(codec(&t(sound_entry(b"Opus", 2, 48_000, Some((b"dOps", short))), Kind::Audio)), Err(JoinError::Unsupported(_))), "{short:?}");
        }
        // FLAC: dfLa's blocks after "fLaC".
        assert_eq!(c(sound_entry(b"fLaC", 2, 44_100, Some((b"dfLa", &[0, 0, 0, 0, 0x80, 0, 0, 1, 7]))), Kind::Audio).unwrap(),
                   ("A_FLAC", Some(b"fLaC\x80\0\0\x01\x07".to_vec()), None));
        assert_eq!(c(sound_entry(b"ac-3", 6, 48_000, None), Kind::Audio).unwrap(), ("A_AC3", None, None));
        assert_eq!(c(sound_entry(b"ec-3", 6, 48_000, None), Kind::Audio).unwrap(), ("A_EAC3", None, None));
        let mut mp3 = ESDS_AAC;
        mp3[11] = 0x6B;
        assert_eq!(c(sound_entry(b"mp4a", 2, 44_100, Some((b"esds", &mp3))), Kind::Audio).unwrap().0, "A_MPEG/L3");
        mp3[11] = 0x69;
        assert_eq!(c(sound_entry(b"mp4a", 2, 44_100, Some((b"esds", &mp3))), Kind::Audio).unwrap().0, "A_MPEG/L3");
        assert!(is_mp3(&sound_entry(b"mp4a", 2, 44_100, Some((b"esds", &mp3)))));
        assert!(is_mp3(&sound_entry(b".mp3", 2, 44_100, None)));
        assert_eq!(c(sound_entry(b".mp3", 2, 44_100, None), Kind::Audio).unwrap().0, "A_MPEG/L3");
        assert!(!is_mp3(&sound_entry(b"mp4a", 2, 44_100, Some((b"esds", &ESDS_AAC)))));
        assert!(!is_mp3(&sound_entry(b"Opus", 2, 48_000, Some((b"dOps", &dops)))));
        // MPEG-4 audio whose AudioSpecificConfig says layer III (object type 34: `mp4a.40.34`).
        let mut layer3 = ESDS_AAC.to_vec();
        let asc = layer3.windows(2).position(|w| w == [0x11, 0x90]).unwrap();
        layer3[asc..asc + 2].copy_from_slice(&[0xF8, 0x40]);
        assert!(is_mp3(&sound_entry(b"mp4a", 2, 44_100, Some((b"esds", &layer3)))));
        assert_eq!(c(sound_entry(b"mp4a", 2, 44_100, Some((b"esds", &layer3))), Kind::Audio).unwrap().0, "A_MPEG/L3");
        mp3[11] = 0x20;
        assert!(c(sound_entry(b"mp4a", 2, 44_100, Some((b"esds", &mp3))), Kind::Audio).is_err(), "MPEG-4 video in a sound entry");
        assert!(matches!(codec(&t(visual(b"mp4v", None), Kind::Video)), Err(JoinError::Unsupported(_))));
        assert_eq!(sound_format(&sound_entry(b"mp4a", 6, 44_100, None)), (44_100.0, 6));
    }

    #[test]
    fn aac_config_from_esds() {
        // ES descriptor (ID 0, no flags) > decoder config (AAC) > specific info 0x12 0x10.
        let esds = [0, 0, 0, 0, 3, 25, 0, 0, 0, 4, 17, 0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 2, 0x12, 0x10, 6, 1, 2];
        assert_eq!(esds_config(&esds), Some((0x40, vec![0x12, 0x10])));
        // An ES descriptor with every optional field (stream dependence, a URL, OCR), and lengths in 4 bytes.
        let full = [0, 0, 0, 0, 3, 0x80, 0x80, 0x80, 35, 0, 1, 0xE0, 0, 7, 3, b'a', b'b', b'c', 0, 9,
                    4, 0x80, 0x80, 0x80, 17, 0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 0x80, 0x80, 0x80, 2, 0x12, 0x08];
        assert_eq!(esds_config(&full), Some((0x40, vec![0x12, 0x08])));
        // An unknown descriptor before the decoder config is stepped over by its length.
        let other = [0, 0, 0, 0, 7, 3, 1, 2, 3, 4, 13, 0x6B, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(esds_config(&other), Some((0x6B, Vec::new())));
        // A length over 127 takes two bytes (0x81 0x02: 130), and the decoder config is found after it (the skipped bytes
        // not zeros, which would read as empty descriptors and hide a wrong length).
        let long = [&[0u8, 0, 0, 0, 7, 0x81, 0x02][..], &[0x09; 130], &[4, 13, 0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 2, 0x11, 0x90]].concat();
        assert_eq!(esds_config(&long), Some((0x40, vec![0x11, 0x90])));
    }
}
