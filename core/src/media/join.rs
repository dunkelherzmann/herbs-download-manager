//! Joins a stream's pieces into one MP4: MPEG-TS pieces, MP4 fragments or packed audio (bare AAC or MP3 frames
//! after an ID3 tag, HLS §3.4), from one playlist or two (a separate sound track), in order. Nothing is re-encoded.

use std::collections::BTreeMap;
use std::path::Path;

use super::mkv;
use super::mp4::{self, FragmentedTrack};
use super::ts::{Codec, Demuxer, Pes, Stream};
use super::{JoinError, Kind, Spool, Track};

/// One playlist's pieces.
enum Source {
    /// Not known until the first piece.
    Unknown,
    Ts { demuxer: Demuxer, streams: BTreeMap<u16, Stream> },
    /// Packed audio: each piece one run of sound frames, its time in the ID3 tag in front.
    Packed { streams: BTreeMap<u16, Stream> },
    Fragments { tracks: Vec<FragmentedTrack> },
    /// A whole MP4 file's tracks, their samples where they lie in it (the spool is the file).
    Whole { tracks: Vec<Track> },
}

pub struct Joiner {
    spool: Spool,
    sources: Vec<Source>,
    /// Only the sound is kept (the picture's tracks are left out of the file).
    sound_only: bool,
    /// AAC sound alone stays in MP4 (an `.m4a`) instead of ADTS (an `.aac`): for the MP3 made from it.
    sound_in_mp4: bool,
    /// Written as Matroska (`.mkv`) instead of MP4.
    mkv: bool,
    /// Only the first whole picture is kept: a still for a preview.
    still: bool,
    /// Subtitles written as their own tracks beside the picture and sound.
    subtitles: Vec<super::subtitles::Subtitles>,
}

/// What `finish` wrote.
#[derive(Debug, PartialEq, Eq)]
pub enum Written {
    Mp4,
    /// Sound only, in MP4 (`.m4a`): AAC that ADTS can't describe, or the sound an MP3 is made from.
    SoundMp4,
    /// Matroska: the same samples as the MP4 would hold.
    Mkv,
    /// Sound only, in MPEG audio (MP3): its frames one after the other, as the stream had them.
    Mp3,
    /// Sound only, in AAC: ADTS (`.aac`), each access unit behind its own header, as the stream had them.
    Aac,
}

/// A piece whose timestamps jumped by more than this from where the last one ended starts again (a new clip, an
/// advert's own clock): it's placed right after the previous one instead.
const JUMP_SECONDS: f64 = 10.0;

impl Joiner {
    /// The pieces' bytes wait in `spool_path` until `finish`.
    pub fn new(spool_path: &Path) -> Result<Joiner, JoinError> {
        Ok(Joiner { spool: Spool::create(spool_path)?, sources: Vec::new(), sound_only: false, sound_in_mp4: false, mkv: false, still: false, subtitles: Vec::new() })
    }

    /// A whole MP4 file (progressive, not a stream's pieces), read where it lies to be written again as Matroska or
    /// as its sound alone (the format choice): nothing is re-encoded. `Err` when it isn't an MP4 whose index is whole.
    pub fn whole(path: &Path) -> Result<Joiner, JoinError> {
        let tracks = mp4::read_whole(&mut std::fs::File::open(path)?)?;
        Ok(Joiner { spool: Spool::open(path)?, sources: vec![Source::Whole { tracks }], sound_only: false, sound_in_mp4: false, mkv: false, still: false, subtitles: Vec::new() })
    }

    /// Keeps only the sound: the file is an `.aac` (or `.mp3`), with no picture; MP4 (`.m4a`) when ADTS can't say
    /// what the sound is.
    pub fn sound_only(&mut self) {
        self.sound_only = true;
    }

    /// Keeps only the sound, AAC in MP4 (`.m4a`) rather than ADTS: what an MP3 is made from, whose decoder reads the
    /// MP4's own description of the sound.
    pub fn sound_in_mp4(&mut self) {
        self.sound_only = true;
        self.sound_in_mp4 = true;
    }

    /// Writes Matroska (`.mkv`) instead of MP4: the same samples, never re-encoded. Sound only stays `.aac` or `.mp3`.
    pub fn mkv(&mut self) {
        self.mkv = true;
    }

    /// Subtitles to add as tracks, each labelled with its language (left out with sound only or a still).
    pub fn subtitles(&mut self, subtitles: Vec<super::subtitles::Subtitles>) {
        self.subtitles = subtitles;
    }

    /// Keeps only the first whole picture, with no sound: a still for a preview.
    pub fn still(&mut self) {
        self.still = true;
    }

    /// A new playlist (the video's, then a separate sound track's); returns its number.
    pub fn source(&mut self) -> usize {
        self.sources.push(Source::Unknown);
        self.sources.len() - 1
    }

    /// An MP4 init section (EXT-X-MAP) for the source's fragments.
    pub fn init(&mut self, source: usize, data: &[u8]) -> Result<(), JoinError> {
        let mut tracks = mp4::read_init(data)?;
        // A new init section (after a discontinuity) keeps the samples read so far.
        if let Source::Fragments { tracks: old } = &mut self.sources[source] {
            for t in &mut tracks {
                if let Some(o) = old.iter_mut().find(|o| o.id == t.id) {
                    t.track.samples = std::mem::take(&mut o.track.samples);
                }
            }
        }
        self.sources[source] = Source::Fragments { tracks };
        Ok(())
    }

    /// The next piece of `source`, in playlist order.
    pub fn piece(&mut self, source: usize, data: &[u8], discontinuity: bool) -> Result<(), JoinError> {
        if matches!(self.sources[source], Source::Unknown) {
            self.sources[source] = if data.first() == Some(&0x47) {
                Source::Ts { demuxer: Demuxer::default(), streams: BTreeMap::new() }
            } else if packed(data).is_some() {
                Source::Packed { streams: BTreeMap::new() }
            } else {
                return Err(JoinError::Damaged(crate::language::text("media.join.unknownPiece")));
            };
        }
        let spool = &mut self.spool;
        match &mut self.sources[source] {
            Source::Unknown => unreachable!(),
            // A whole file has no pieces to follow it.
            Source::Whole { .. } => return Err(JoinError::Damaged(crate::language::text("media.join.unknownPiece"))),
            Source::Fragments { tracks } => {
                let before: Vec<usize> = tracks.iter().map(|t| t.track.samples.len()).collect();
                mp4::read_fragments(data, tracks, spool)?;
                if discontinuity {
                    let mut views: Vec<&mut Track> = tracks.iter_mut().map(|t| &mut t.track).collect();
                    place_after(&mut views, &before);
                }
            }
            Source::Packed { streams } => {
                let Some((stream_type, pts, body)) = packed(data) else {
                    return Err(JoinError::Damaged(crate::language::text("media.join.unknownSound")));
                };
                if discontinuity {
                    streams.values_mut().for_each(Stream::restart_clock);
                }
                let before: BTreeMap<u16, usize> = streams.iter().map(|(&pid, s)| (pid, s.samples.len())).collect();
                let types = std::collections::HashMap::from([(PACKED, stream_type)]);
                let pes = Pes { pid: PACKED, stream_type, pts, dts: None, data: body.to_vec(), random_access: true };
                push(streams, &types, pes, spool)?;
                follow_on(streams, &before);
            }
            Source::Ts { demuxer, streams } => {
                let mut packets = Vec::new();
                demuxer.feed(data, &mut packets)?;
                demuxer.flush(&mut packets);
                if discontinuity {
                    streams.values_mut().for_each(Stream::restart_clock);
                }
                let before: BTreeMap<u16, usize> = streams.iter().map(|(&pid, s)| (pid, s.samples.len())).collect();
                for pes in packets {
                    push(streams, &demuxer.streams, pes, spool)?;
                }
                follow_on(streams, &before);
            }
        }
        Ok(())
    }

    /// Writes the MP4 (or, sound only, the `.aac` or `.mp3`) to `path`. The spool file can go afterwards.
    pub fn finish(mut self, path: &Path) -> Result<Written, JoinError> {
        let sound_only = self.sound_only;
        let wanted = |kind: Kind| !sound_only || kind == Kind::Audio;
        // Each track, and whether its sound is MP3 (MPEG audio).
        let mut tracks = Vec::new();
        let in_mp4 = |t: Track| {
            let mp3 = mkv::is_mp3(&t.entry);
            (t, mp3)
        };
        for source in std::mem::take(&mut self.sources) {
            match source {
                Source::Unknown => {}
                Source::Fragments { tracks: t } => {
                    tracks.extend(t.into_iter().map(|t| t.track).filter(|t| !t.samples.is_empty() && wanted(t.kind)).map(in_mp4))
                }
                Source::Whole { tracks: t } => tracks.extend(t.into_iter().filter(|t| wanted(t.kind)).map(in_mp4)),
                Source::Ts { streams, .. } | Source::Packed { streams } => {
                    for s in streams.into_values().filter(|s| wanted(s.kind())) {
                        let mp3 = s.codec == Codec::Mpeg;
                        tracks.push((s.track()?, mp3));
                    }
                }
            }
        }
        if sound_only {
            // One sound track: the first (a separate sound playlist comes after the video's).
            tracks.truncate(1);
            match tracks.first() {
                None => return Err(JoinError::NoSound),
                // Dolby sound: refused as in MPEG-TS pieces, never kept alone in MP4.
                Some((track, _)) if matches!(track.entry.get(4..8), Some(b"ac-3" | b"ec-3")) => {
                    return Err(JoinError::Unsupported(crate::language::text("media.unsupported.ac3")));
                }
                Some((track, true)) => {
                    // MP3 frames carry their own headers: saved one after the other, as an .mp3 file.
                    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
                    let mut buf = Vec::new();
                    for sample in &track.samples {
                        buf.clear();
                        self.spool.read(sample.offset, sample.size, &mut buf)?;
                        std::io::Write::write_all(&mut out, &buf)?;
                    }
                    std::io::Write::flush(&mut out)?;
                    return Ok(Written::Mp3);
                }
                Some((track, false)) if !self.sound_in_mp4 => match super::adts::write(path, track, &mut self.spool) {
                    Ok(()) => return Ok(Written::Aac),
                    // Not AAC, or AAC that ADTS can't describe: kept in MP4, as an `.m4a`.
                    Err(JoinError::Unsupported(_)) => {}
                    Err(e) => return Err(e),
                },
                Some(_) => {}
            }
        }
        let mut tracks: Vec<Track> = tracks.into_iter().map(|(t, _)| t).collect();
        if self.still {
            // The first picture that stands on its own (a key frame), shown for a moment.
            let mut video = tracks.into_iter().find(|t| t.kind == Kind::Video).ok_or_else(|| JoinError::Damaged(crate::language::text("media.noPicture")))?;
            let first = *video.samples.iter().find(|s| s.sync).ok_or_else(|| JoinError::Damaged(crate::language::text("media.join.noWholePicture")))?;
            video.samples = vec![super::Sample { dts: 0, cts: 0, duration: video.timescale.max(1), ..first }];
            video.edit = None;
            tracks = vec![video];
        }
        // Durations still unknown at a piece's edge come from the next sample.
        for t in &mut tracks {
            for i in 1..t.samples.len() {
                if t.samples[i - 1].duration == 0 {
                    t.samples[i - 1].duration = (t.samples[i].dts - t.samples[i - 1].dts).clamp(1, u32::MAX as i64) as u32;
                }
            }
        }
        if !self.still && !self.sound_only && !self.subtitles.is_empty() && !tracks.is_empty() {
            // On the stream's own clock: from where the picture and sound start to where they end.
            let from = tracks.iter().map(mp4::start_of).fold(f64::INFINITY, f64::min);
            let to = tracks
                .iter()
                .map(|t| mp4::start_of(t) + t.samples.iter().map(|s| s.duration as f64).sum::<f64>() / t.timescale as f64)
                .fold(f64::NEG_INFINITY, f64::max);
            let size = tracks.iter().find(|t| t.kind == Kind::Video).map(|t| (t.width, t.height)).unwrap_or((0, 0));
            for subs in std::mem::take(&mut self.subtitles) {
                if let Some(track) = super::subtitles::track(&subs, from, from, to, size, &mut self.spool)? {
                    tracks.push(track);
                }
            }
        }
        if self.mkv && !self.sound_only && !self.still {
            mkv::write(path, &tracks, &mut self.spool)?;
            return Ok(Written::Mkv);
        }
        mp4::write(path, &tracks, &mut self.spool)?;
        Ok(if sound_only { Written::SoundMp4 } else { Written::Mp4 })
    }
}

/// Whether sound saved alone as `dest` is written as ADTS: only under an `.aac` name. Any other (the `.m4a` an MP3 is
/// made from, an older `.m4a` download, a video's name) keeps AAC in MP4.
pub fn wants_adts(dest: &Path) -> bool {
    dest.extension().is_some_and(|e| e.eq_ignore_ascii_case("aac"))
}

/// Where a file joined for `dest` goes once its sound is known: `.mp3` for MP3 sound, `.m4a` for AAC that ADTS
/// couldn't describe under an `.aac` name, else `dest` itself.
pub fn named_for(dest: &Path, written: &Written) -> std::path::PathBuf {
    match written {
        Written::Mp3 => dest.with_extension("mp3"),
        Written::SoundMp4 if dest.extension().is_some_and(|e| e.eq_ignore_ascii_case("aac")) => dest.with_extension("m4a"),
        _ => dest.to_path_buf(),
    }
}

/// A whole video file just downloaded, saved in the format chosen for it (`choice.mkv`, `choice.sound_only`): written
/// beside it under the name the format gives (`.mkv`; `.aac`, or `.mp3` for MP3 sound, `.m4a` for AAC ADTS can't hold), never over another file, and
/// the file it came as removed. Returns where it is now: `file` itself, kept as it came, when it isn't an MP4 or
/// can't be written so (a codec Matroska doesn't take, no sound), since nothing is lost that way.
pub fn save_whole_as(file: &Path, choice: &super::StreamChoice) -> std::path::PathBuf {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name().map(|n| n.to_string_lossy().into_owned())) else {
        return file.to_path_buf();
    };
    if !(choice.mkv || choice.sound_only) {
        return file.to_path_buf();
    }
    let wanted = if choice.sound_only { super::sound_only_name(&name) } else { super::mkv_name(&name) };
    let wanted = crate::names::fit(folder, &wanted);
    let saving = crate::transfer::unique_path(folder, &format!("{wanted}.hdjoin"));
    let attempt = || -> Result<Written, JoinError> {
        let mut joiner = Joiner::whole(file)?;
        if choice.sound_only && !choice.mp3 && wants_adts(Path::new(&wanted)) {
            joiner.sound_only();
        } else if choice.sound_only {
            // For an MP3, the sound in MP4: HE-AAC's description is in its config, which ADTS can't carry.
            joiner.sound_in_mp4();
        } else {
            joiner.mkv();
        }
        joiner.finish(&saving)
    };
    let written = match attempt() {
        Ok(w) => w,
        Err(_) => {
            let _ = std::fs::remove_file(&saving);
            return file.to_path_buf();
        }
    };
    // MP3 sound is kept as it came, under its own extension, and AAC ADTS can't hold stays MP4 (`.m4a`).
    let wanted = named_for(Path::new(&wanted), &written).to_string_lossy().into_owned();
    // A name in use gets a number ("Rain (2).mkv"): nothing is replaced.
    let dest = crate::transfer::unique_path(folder, &wanted);
    if std::fs::rename(&saving, &dest).is_err() {
        let _ = std::fs::remove_file(&saving);
        return file.to_path_buf();
    }
    let _ = std::fs::remove_file(file);
    dest
}

/// Timestamps that went back or jumped ahead: the piece just read (each stream's samples from `before` on) follows
/// the previous one.
fn follow_on(streams: &mut BTreeMap<u16, Stream>, before: &BTreeMap<u16, usize>) {
    let mut shift: Option<f64> = None;
    let (mut prev_end, mut new_start) = (f64::NEG_INFINITY, f64::INFINITY);
    for (pid, s) in streams.iter() {
        let from = before.get(pid).copied().unwrap_or(0);
        let ts = s.timescale() as f64;
        if let Some(last) = from.checked_sub(1).map(|i| s.samples[i]) {
            prev_end = prev_end.max((last.dts + last.duration.max(1) as i64) as f64 / ts);
        }
        if let Some(first) = s.samples.get(from) {
            new_start = new_start.min(first.dts as f64 / ts);
        }
    }
    if prev_end.is_finite() && new_start.is_finite() && (new_start < prev_end - 0.5 || new_start > prev_end + JUMP_SECONDS) {
        shift = Some(prev_end - new_start);
    }
    if let Some(shift) = shift {
        for (pid, s) in streams.iter_mut() {
            let from = before.get(pid).copied().unwrap_or(0);
            let by = (shift * s.timescale() as f64).round() as i64;
            for sample in &mut s.samples[from..] {
                sample.dts += by;
            }
        }
    }
}

/// The stream number packed audio is kept under (it has no MPEG-TS PID of its own).
const PACKED: u16 = 0x1fff;

/// A packed-audio piece: its stream type (0x0F AAC, 0x03 MPEG audio), the time of its first frame from its ID3 tag
/// (Apple's `com.apple.streaming.transportStreamTimestamp`, 90 kHz), and its frames.
fn packed(data: &[u8]) -> Option<(u8, Option<u64>, &[u8])> {
    const OWNER: &[u8] = b"com.apple.streaming.transportStreamTimestamp\0";
    let (mut rest, mut pts) = (data, None);
    // One ID3 tag or more in front: a header of 10 bytes, its size in 7-bit bytes, and a footer when flagged.
    while rest.len() >= 10 && &rest[..3] == b"ID3" {
        let size = rest[6..10].iter().fold(0usize, |n, &b| n << 7 | (b & 0x7f) as usize);
        let end = (10 + size + if rest[5] & 0x10 != 0 { 10 } else { 0 }).min(rest.len());
        let tag = &rest[10..end];
        if let Some(at) = tag.windows(OWNER.len()).position(|w| w == OWNER)
            && let Some(t) = tag.get(at + OWNER.len()..at + OWNER.len() + 8)
        {
            pts = Some(u64::from_be_bytes(t.try_into().ok()?) & ((1 << 33) - 1));
        }
        rest = &rest[end..];
    }
    let stream_type = match rest {
        [0xff, b, ..] if b & 0xf6 == 0xf0 => 0x0f,
        [0xff, b, ..] if b & 0xe0 == 0xe0 => 0x03,
        // Dolby sound: refused as in MPEG-TS pieces.
        [0x0b, 0x77, ..] => 0x81,
        _ => return None,
    };
    Some((stream_type, pts, rest))
}

fn push(streams: &mut BTreeMap<u16, Stream>, types: &std::collections::HashMap<u16, u8>, pes: Pes, spool: &mut Spool) -> Result<(), JoinError> {
    if !streams.contains_key(&pes.pid) {
        let Some(codec) = Codec::of(*types.get(&pes.pid).unwrap_or(&0))? else { return Ok(()) };
        streams.insert(pes.pid, Stream::new(codec));
    }
    streams.get_mut(&pes.pid).unwrap().push(pes, spool)
}

/// MP4 fragments after a discontinuity: placed right after the previous ones when their times went back or jumped.
fn place_after(tracks: &mut [&mut Track], before: &[usize]) {
    let (mut prev_end, mut new_start) = (f64::NEG_INFINITY, f64::INFINITY);
    for (t, &from) in tracks.iter().zip(before) {
        let ts = t.timescale as f64;
        if let Some(last) = from.checked_sub(1).map(|i| t.samples[i]) {
            prev_end = prev_end.max((last.dts + last.duration as i64) as f64 / ts);
        }
        if let Some(first) = t.samples.get(from) {
            new_start = new_start.min(first.dts as f64 / ts);
        }
    }
    if !(prev_end.is_finite() && new_start.is_finite()) || (new_start >= prev_end - 0.5 && new_start <= prev_end + JUMP_SECONDS) {
        return;
    }
    let shift = prev_end - new_start;
    for (t, &from) in tracks.iter_mut().zip(before) {
        let by = (shift * t.timescale as f64).round() as i64;
        for s in &mut t.samples[from..] {
            s.dts += by;
        }
    }
}

/// Decrypts an AES-128 piece (CBC, PKCS#7 padding).
pub fn decrypt_aes128(data: &[u8], key: &[u8; 16], iv: &[u8; 16]) -> Result<Vec<u8>, JoinError> {
    use aes::cipher::{BlockDecryptMut, KeyIvInit, block_padding::Pkcs7};
    cbc::Decryptor::<aes::Aes128>::new(key.into(), iv.into())
        .decrypt_padded_vec_mut::<Pkcs7>(data)
        .map_err(|_| JoinError::Damaged(crate::language::text("media.join.cantDecrypt")))
}
