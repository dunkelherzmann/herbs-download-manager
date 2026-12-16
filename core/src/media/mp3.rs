//! MP3 from a sound that isn't MP3 (SPECIFICATION.md §15.9): the one place the app re-encodes, and only when MP3 is
//! chosen (dunkelherzmann, 2026-12-04: "same-quality as source transcoder to download video/audio sources as .mp3"). The
//! saved sound (AAC in MP4 or ADTS: AAC-LC, as YouTube, YouTube Music and most streams send it, and HE-AAC v1 and v2,
//! as Facebook's reels do) is read with Symphonia, decoded with Fraunhofer FDK AAC (its Rust version, built into the
//! app from third-party/fdk-aac, 2026-12-05: "Yes, add it") and encoded with LAME, built into the app, at VBR V0 and
//! the source's own sample rate: LAME's best VBR setting, about 1.8 times a 128 kb/s AAC source's bitrate. V0 follows
//! the sound and spends little on a plain one, so no frame is given less than the source's own bitrate, rounded up to
//! an MP3 rate (at most MP3's 320 kb/s; dunkelherzmann, 2026-12-06: "MP3 should keep the quality of the original source").
//! HE-AAC is decoded at its full rate, the upper half SBR carries rebuilt. A sound that already is MP3 is kept as it came.
//!
//! Sounds it can't make as good as they came are refused with the reason, and the file stays as it was saved: more
//! than two channels (MP3 holds two), a rate or channel count that changes partway, and codecs it can't decode (Opus,
//! Vorbis, Apple Lossless…).

use std::io::Write;
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use mp3lame_encoder::{Builder, DualPcm, FlushGap, MonoPcm, Quality, VbrMode};
use fdk_aac::aac_dec::{AacDecoderError, AacDecoderInstance, LimiterMode, OutputInfo, Param, TransportType};
use symphonia::core::codecs::audio::well_known::CODEC_ID_AAC;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use crate::language::{text, text_with};

/// Samples per channel handed to LAME at a time.
const CHUNK: usize = 1152 * 64;

/// A decoded sound: its samples, channel by channel, from -1 to 1.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub rate: u32,
    pub channels: Vec<Vec<f32>>,
}

/// Whether `path` already is an MP3 file: an ID3v2 tag, or an MPEG audio layer III frame, at its start.
pub fn is_mp3(path: &Path) -> bool {
    let mut head = [0u8; 4];
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    if std::io::Read::read_exact(&mut f, &mut head).is_err() {
        return false;
    }
    &head[..3] == b"ID3" || (head[0] == 0xFF && head[1] & 0xE0 == 0xE0 && head[1] & 0x06 == 0x02)
}

/// Decodes the first sound track of `path` (MP4 or `.m4a` holding AAC-LC, or bare ADTS AAC) whole, into memory: for
/// tests and short sounds. `make` converts block by block instead, so a sound of hours takes no more memory.
pub fn decode(path: &Path) -> Result<Sound, String> {
    let mut sound: Option<Sound> = None;
    decode_with(path, |rate, block| {
        let s = sound.get_or_insert_with(|| Sound { rate, channels: vec![Vec::new(); block.len()] });
        for (all, more) in s.channels.iter_mut().zip(block) {
            all.extend_from_slice(more);
        }
        Ok(())
    })?;
    sound.ok_or_else(|| text("media.mp3.noSound"))
}

/// An AudioSpecificConfig for AAC-LC at `rate` with `channels` (a bare ADTS file's track has none): object type 2,
/// the rate's index, the channel configuration. HE-AAC in ADTS is signalled in the sound itself, which FDK finds.
fn lc_config(rate: u32, channels: usize) -> Option<[u8; 2]> {
    const RATES: [u32; 13] = [96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8_000, 7_350];
    let index = RATES.iter().position(|&r| r == rate)? as u16;
    let config = 2 << 11 | index << 7 | (channels as u16) << 3;
    Some(config.to_be_bytes())
}

/// Fraunhofer FDK AAC's decoder (its Rust version, built into the app from third-party/fdk-aac), fed one access unit
/// at a time. Its own delay is taken out: the samples it gives first are skipped and its filters are flushed at the
/// end, so the sound starts where it did and is exactly as long. A panic inside it (a bound it checks, on a damaged
/// file) is reported as damage and never takes the app down.
struct Aac {
    decoder: AacDecoderInstance,
    out: Vec<f32>,
    /// The decoder's delay in samples a channel, known with its first block.
    delay: Option<usize>,
    /// Samples a channel still to skip.
    skip: usize,
    /// Access units fed in, and those of them that couldn't be decoded.
    units: usize,
    failed: usize,
}

thread_local! {
    static CATCHING: Cell<bool> = const { Cell::new(false) };
}

/// Runs a call into the AAC decoder, catching a panic inside it, which the caller reports as damage.
pub fn catching<T>(call: impl FnOnce() -> T) -> std::thread::Result<T> {
    let before = CATCHING.replace(true);
    let result = catch_unwind(AssertUnwindSafe(call));
    CATCHING.set(before);
    result
}

/// Whether a panic on this thread now is one `catching` will catch: the app's panic hook, which runs first, writes no
/// crash report for it, since the app goes on.
pub fn panic_is_caught() -> bool {
    CATCHING.get()
}

/// A decoded block: its rate, its channel count and its samples, interleaved.
type Block<'a> = (u32, usize, &'a [f32]);

impl Aac {
    /// At most 4,096 samples a channel (USAC with SBR), in up to 8 channels.
    const ROOM: usize = 4096 * 8;

    fn new(config: &[u8]) -> Result<Aac, String> {
        let made = catching(|| -> Result<AacDecoderInstance, AacDecoderError> {
            let mut decoder = AacDecoderInstance::new(TransportType::Mp4Raw);
            decoder.config_raw(config)?;
            // The limiter guards whole-number samples against clipping; these are floats, and it would delay and
            // change the sound.
            decoder.set_param(Param::PcmLimiterEnable(LimiterMode::Off))?;
            // The sound keeps its level: FDK would otherwise bring one that carries loudness metadata (broadcast
            // streams, xHE-AAC) to -24 dB, and apply its dynamic range gains.
            decoder.set_param(Param::DrcReferenceLevel(-1))?;
            Ok(decoder)
        });
        let Ok(Ok(decoder)) = made else { return Err(text("media.mp3.notDecodable")) };
        Ok(Aac { decoder, out: vec![0f32; Aac::ROOM], delay: None, skip: 0, units: 0, failed: 0 })
    }

    /// One access unit decoded; no samples while the decoder's delay is skipped. A damaged unit gives the decoder's
    /// stand-in sound, as players do; before the first block there is none (it may not be at the sound's rate yet,
    /// with SBR or PS still unseen), and a unit the decoder gives nothing for is left out.
    fn decode(&mut self, unit: &[u8]) -> Result<Block<'_>, String> {
        self.units += 1;
        let started = self.delay.is_some();
        let (decoder, out, failed) = (&mut self.decoder, &mut self.out, &mut self.failed);
        let decoded = catching(|| -> Result<Option<OutputInfo>, AacDecoderError> {
            decoder.fill(unit, unit.len())?;
            match decoder.decode(out) {
                Ok(i) => Ok(Some(i.output_info)),
                Err((e, i)) if e.is_decode_error() => {
                    *failed += 1;
                    Ok(started.then_some(i.output_info))
                }
                Err((AacDecoderError::NotEnoughBits | AacDecoderError::Unknown, _)) => {
                    *failed += 1;
                    Ok(None)
                }
                Err((e, _)) => Err(e),
            }
        });
        let info = match decoded {
            Ok(Ok(info)) => info,
            Ok(Err(e)) => return Err(text_with("media.mp3.damaged", &[("error", &format!("FDK AAC: {e:?}"))])),
            Err(_) => return Err(text_with("media.mp3.damaged", &[("error", "FDK AAC stopped")])),
        };
        let Some((rate, channels, n)) = info.and_then(|i| self.shape(&i)) else { return Ok((0, 0, &[])) };
        if self.delay.is_none() {
            let delay = info.map_or(0, |i| i.output_delay as usize);
            (self.delay, self.skip) = (Some(delay), delay);
        }
        let skipped = self.skip.min(n);
        self.skip -= skipped;
        Ok((rate, channels, &self.out[skipped * channels..n * channels]))
    }

    /// Refuses a sound of which more than one unit in 20 couldn't be decoded: the stand-in sound would be most of
    /// what's heard, and the source would go.
    fn mostly_decoded(&self) -> Result<(), String> {
        if self.failed * 20 <= self.units {
            return Ok(());
        }
        let error = format!("FDK AAC: {} of {} blocks can't be decoded", self.failed, self.units);
        Err(text_with("media.mp3.damaged", &[("error", &error)]))
    }

    /// What the decoder still holds once the last unit is in: as many samples a channel as its delay.
    fn flush(&mut self) -> Vec<f32> {
        let mut held = Vec::new();
        let mut owed = self.delay.unwrap_or(0).saturating_sub(self.skip);
        while owed > 0 {
            let (decoder, out) = (&mut self.decoder, &mut self.out);
            let Ok(Ok(info)) = catching(|| decoder.drain(out)) else { break };
            let Some((_, channels, n)) = self.shape(&info) else { break };
            let take = n.min(owed);
            held.extend_from_slice(&self.out[..take * channels]);
            owed -= take;
        }
        held
    }

    /// A block's rate, channel count and samples a channel, if it has any that fit.
    fn shape(&self, info: &OutputInfo) -> Option<(u32, usize, usize)> {
        let (channels, n) = (usize::from(info.num_channels), usize::from(info.frame_size));
        (channels > 0 && n > 0 && n * channels <= self.out.len()).then_some((info.sampling_rate, channels, n))
    }
}

/// Decodes the first sound track of `path` block by block, handing each block (its rate, and its samples channel by
/// channel, from -1 to 1) to `each`. Refuses what can't be made as good as it came before the first block is handed.
/// Symphonia reads the file (MP4, `.m4a` or bare ADTS) and Fraunhofer FDK AAC decodes its AAC, whatever the kind:
/// AAC-LC, and HE-AAC v1 and v2 at their full rate (SBR's upper half, and PS's stereo, rebuilt).
fn decode_with(path: &Path, mut each: impl FnMut(u32, &[Vec<f32>]) -> Result<(), String>) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| text_with("media.mp3.cantRead", &[("error", &e.to_string())]))?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(&Hint::new(), source, FormatOptions::default(), MetadataOptions::default())
        .map_err(|_| text("media.mp3.notDecodable"))?;
    let track = format.default_track(TrackType::Audio).ok_or_else(|| text("media.mp3.noSound"))?;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or_else(|| text("media.mp3.noSound"))?.clone();
    let id = track.id;
    if params.codec != CODEC_ID_AAC {
        return Err(text("media.mp3.notDecodable"));
    }
    if params.channels.as_ref().is_some_and(|c| c.count() > 2) {
        return Err(text("media.mp3.tooManyChannels"));
    }
    let config: Vec<u8> = match (&params.extra_data, params.sample_rate, &params.channels) {
        (Some(c), _, _) => c.to_vec(),
        (None, Some(rate), Some(channels)) => lc_config(rate, channels.count()).ok_or_else(|| text("media.mp3.notDecodable"))?.to_vec(),
        _ => return Err(text("media.mp3.notDecodable")),
    };
    let mut aac = Aac::new(&config)?;
    let mut shape: Option<(u32, usize)> = None;
    let mut block: Vec<Vec<f32>> = Vec::new();
    let mut any = false;
    let mut hand = |rate: u32, count: usize, samples: &[f32], shape: &mut Option<(u32, usize)>| -> Result<(), String> {
        if samples.is_empty() {
            return Ok(());
        }
        if count > 2 {
            return Err(text("media.mp3.tooManyChannels"));
        }
        if *shape.get_or_insert((rate, count)) != (rate, count) {
            return Err(text("media.mp3.changes"));
        }
        block.resize_with(count, Vec::new);
        for channel in block.iter_mut() {
            channel.clear();
        }
        for frame in samples.chunks_exact(count) {
            for (c, v) in frame.iter().enumerate() {
                block[c].push(*v);
            }
        }
        any = true;
        each(rate, &block)
    };
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(e) => return Err(text_with("media.mp3.damaged", &[("error", &e.to_string())])),
        };
        if packet.track_id != id || packet.data.is_empty() {
            continue;
        }
        let (rate, count, samples) = aac.decode(&packet.data)?;
        hand(rate, count, samples, &mut shape)?;
    }
    aac.mostly_decoded()?;
    if let Some((rate, count)) = shape {
        hand(rate, count, &aac.flush(), &mut shape)?;
    }
    if any { Ok(()) } else { Err(text("media.mp3.noSound")) }
}

/// The bitrate in kb/s of the first sound track of `path`, as it was sent (its packets' bytes over their length);
/// `None` when it can't be read or has no length.
pub fn source_kbps(path: &Path) -> Option<u32> {
    let source = MediaSourceStream::new(Box::new(std::fs::File::open(path).ok()?), Default::default());
    let mut format = symphonia::default::get_probe().probe(&Hint::new(), source, FormatOptions::default(), MetadataOptions::default()).ok()?;
    let track = format.default_track(TrackType::Audio)?;
    let (id, base) = (track.id, track.time_base?);
    let (mut bytes, mut ticks) = (0u64, 0u64);
    while let Ok(Some(p)) = format.next_packet() {
        if p.track_id == id {
            bytes += p.data.len() as u64;
            ticks += p.dur.get();
        }
    }
    let seconds = ticks as f64 * f64::from(base.numer.get()) / f64::from(base.denom.get());
    (seconds > 0.0).then(|| (bytes as f64 * 8.0 / seconds / 1000.0).round() as u32)
}

/// The least bitrate an MP3 frame of a sound at `rate` Hz may have for a source of `source_kbps`: the MP3 rate at or
/// above it, at most the highest there is (320 kb/s; 160 below 32 kHz, MPEG-2's). 0 (none) when it isn't known.
fn floor_kbps(source_kbps: Option<u32>, rate: u32) -> u32 {
    const MPEG1: [u32; 14] = [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
    const MPEG2: [u32; 14] = [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let Some(kbps) = source_kbps.filter(|&k| k > 0) else { return 0 };
    let rates = if rate >= 32_000 { &MPEG1 } else { &MPEG2 };
    rates.iter().copied().find(|&r| r >= kbps).unwrap_or(rates[rates.len() - 1])
}

/// Encodes `sound` as an MP3 at LAME's VBR V0, at its own sample rate (LAME brings one above 48 kHz, MP3's highest,
/// down to 48), no frame below the source's bitrate `source_kbps` (`floor_kbps`), with LAME's tag in front
/// (its length, and the encoder's lead-in and padding, so players drop them and the sound lasts exactly as long).
pub fn encode(sound: &Sound, source_kbps: Option<u32>) -> Result<Vec<u8>, String> {
    let mut w = Writer::new(sound.rate, sound.channels.len(), source_kbps, std::io::Cursor::new(Vec::new()))?;
    let n = sound.channels[0].len();
    for start in (0..n).step_by(CHUNK) {
        let end = (start + CHUNK).min(n);
        let block: Vec<Vec<f32>> = sound.channels.iter().map(|c| c[start..end].to_vec()).collect();
        w.push(&block)?;
    }
    Ok(w.end()?.into_inner())
}

fn encoder_failed(what: &dyn std::fmt::Debug) -> String {
    text_with("media.mp3.encoder", &[("error", &format!("{what:?}"))])
}

/// LAME at VBR V0 with the source's floor, writing each block's MP3 frames to `out` as they come (`encode`'s settings).
struct Writer<W: Write + std::io::Seek> {
    enc: mp3lame_encoder::Encoder,
    out: W,
    frames: Vec<u8>,
    written: usize,
}

impl<W: Write + std::io::Seek> Writer<W> {
    fn new(rate: u32, channels: usize, source_kbps: Option<u32>, out: W) -> Result<Self, String> {
        if channels > 2 {
            return Err(text("media.mp3.tooManyChannels"));
        }
        let mut b = Builder::new().ok_or_else(|| encoder_failed(&"no memory"))?;
        b.set_num_channels(channels as u8).map_err(|e| encoder_failed(&e))?;
        b.set_sample_rate(rate).map_err(|e| encoder_failed(&e))?;
        b.set_vbr_mode(VbrMode::Mtrh).map_err(|e| encoder_failed(&e))?;
        b.set_vbr_quality(Quality::Best).map_err(|e| encoder_failed(&e))?;
        b.set_quality(Quality::NearBest).map_err(|e| encoder_failed(&e))?;
        b.set_to_write_vbr_tag(true).map_err(|e| encoder_failed(&e))?;
        let floor = floor_kbps(source_kbps, rate);
        if floor > 0 {
            // A hard floor: LAME gives no frame less, even one of silence (mp3lame-encoder has no setter for it).
            // SAFETY: the builder's own LAME settings, before it's built; both calls only store a number.
            let set = unsafe {
                let flags = b.as_ptr();
                (mp3lame_encoder::ffi::lame_set_VBR_min_bitrate_kbps(flags, floor as i32), mp3lame_encoder::ffi::lame_set_VBR_hard_min(flags, 1))
            };
            if set != (0, 0) {
                return Err(encoder_failed(&set));
            }
        }
        Ok(Writer { enc: b.build().map_err(|e| encoder_failed(&e))?, out, frames: Vec::new(), written: 0 })
    }

    fn put(&mut self) -> Result<(), String> {
        self.out.write_all(&self.frames).map_err(|e| encoder_failed(&e.to_string()))?;
        self.written += self.frames.len();
        self.frames.clear();
        Ok(())
    }

    /// One block, channel by channel (as many channels as `new` was given).
    fn push(&mut self, block: &[Vec<f32>]) -> Result<(), String> {
        // LAME takes a buffer of no size as one without limit (it wrote past it): there is always room for the worst case.
        self.frames.reserve(mp3lame_encoder::max_required_buffer_size(block[0].len()));
        let done = match block {
            [mono] => self.enc.encode_to_vec(MonoPcm(mono), &mut self.frames),
            [left, right] => self.enc.encode_to_vec(DualPcm { left, right }, &mut self.frames),
            _ => return Err(text("media.mp3.tooManyChannels")),
        };
        done.map_err(|e| encoder_failed(&e))?;
        self.put()
    }

    /// The last frames (FlushGap: FlushNoGap left out the sound's last 1,361 samples), then LAME's tag over the room
    /// it left at the start, known only now. Returns `out`.
    fn end(mut self) -> Result<W, String> {
        self.frames.reserve(7200);
        self.enc.flush_to_vec::<FlushGap>(&mut self.frames).map_err(|e| encoder_failed(&e))?;
        self.put()?;
        let mut tag = Vec::with_capacity(self.enc.lame_tag_size().max(1));
        if self.enc.lame_tag_encode_to_vec(&mut tag).is_some() && tag.len() <= self.written {
            let at = |e: std::io::Error| encoder_failed(&e.to_string());
            self.out.seek(std::io::SeekFrom::Start(0)).map_err(at)?;
            self.out.write_all(&tag).map_err(at)?;
        }
        Ok(self.out)
    }
}

/// The finished file `path`, as an MP3: kept as it is when it already is one, else its sound converted into
/// `path` with the `.mp3` extension (the source removed afterwards). A file of that name already there is never
/// replaced: the MP3 gets a number ("Song (2).mp3"). On a refusal `path` stays as it was.
pub fn finish(path: &Path) -> Result<PathBuf, String> {
    let dest = path.with_extension("mp3");
    let dest = match (dest != path, dest.parent(), dest.file_name()) {
        (true, Some(folder), Some(name)) => crate::transfer::unique_path(folder, &name.to_string_lossy()),
        _ => dest,
    };
    if is_mp3(path) {
        if dest != path {
            std::fs::rename(path, &dest).map_err(|e| text_with("error.cantNameFile", &[("file", &dest.display().to_string()), ("error", &e.to_string())]))?;
        }
        return Ok(dest);
    }
    if let Err(e) = make(path, &dest, || false) {
        keep_as_saved(path);
        return Err(e);
    }
    if dest != path {
        let _ = std::fs::remove_file(path);
    }
    Ok(dest)
}

/// Makes an MP3 of the AAC sound at `sound` and saves it as `dest` (written as `dest.hdpart`, then renamed). Block by
/// block: decoded, encoded and written as it goes, so a sound of hours takes no more memory than a song. `stopped` is
/// asked before each block: once it says so, the unfinished MP3 is removed and `Ok(false)` says nothing was made.
pub fn make(sound: &Path, dest: &Path, stopped: impl Fn() -> bool) -> Result<bool, String> {
    let part = crate::transfer::part_path(dest);
    let cant_save = |e: &dyn std::fmt::Display| text_with("media.mp3.cantSave", &[("file", &dest.display().to_string()), ("error", &e.to_string())]);
    let mut halted = false;
    let made = (|| -> Result<(), String> {
        let mut file = Some(std::io::BufWriter::new(std::fs::File::create(&part).map_err(|e| cant_save(&e))?));
        let mut writer: Option<Writer<std::io::BufWriter<std::fs::File>>> = None;
        let kbps = source_kbps(sound);
        decode_with(sound, |rate, block| {
            if stopped() {
                halted = true;
                return Err(String::new());
            }
            let w = match writer.as_mut() {
                Some(w) => w,
                None => writer.insert(Writer::new(rate, block.len(), kbps, file.take().expect("one file"))?),
            };
            w.push(block)
        })?;
        let file = writer.ok_or_else(|| text("media.mp3.noSound"))?.end()?.into_inner().map_err(|e| cant_save(&e.error()))?;
        file.sync_all().and_then(|_| std::fs::rename(&part, dest)).map_err(|e| cant_save(&e))
    })();
    match made {
        Ok(()) => Ok(true),
        Err(_) if halted => {
            let _ = std::fs::remove_file(&part);
            Ok(false)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

/// A refused sound named `.mp3` from the start (a stream's, §15.9) isn't an MP3: it gets the name sound only gives it
/// (`.m4a`), so no player is handed an MP4 as an MP3. Any other name stays.
fn keep_as_saved(path: &Path) {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp3")) {
        return;
    }
    if let (Some(folder), Some(stem)) = (path.parent(), path.file_stem()) {
        let _ = std::fs::rename(path, crate::transfer::unique_path(folder, &format!("{}.m4a", stem.to_string_lossy())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_counts_as_caught_only_inside_catching() {
        assert!(!panic_is_caught());
        // Inside, and still after a call of its own within.
        let inside = catching(|| (panic_is_caught(), catching(|| ()).is_ok(), panic_is_caught()));
        assert_eq!(inside.ok(), Some((true, true, true)));
        assert!(catching(|| panic!("a forced panic")).is_err());
        assert!(!panic_is_caught(), "nor after a caught one");
    }

    #[test]
    fn the_sources_bitrate_is_read_from_an_m4a_and_a_bare_adts_file() {
        // ffprobe's packets: 225.3 kb/s and 130.4 kb/s. A bare ADTS file (an HLS stream's sound) has a floor too:
        // without a time base `source_kbps` would give none (the Reviewer of #178).
        let near = |k: Option<u32>, want: f64| k.is_some_and(|k| (f64::from(k) - want).abs() < want * 0.03);
        let m4a = source_kbps(&sample("256k.m4a"));
        assert!(near(m4a, 225.3), "{m4a:?}");
        let adts = source_kbps(&sample("adts.aac"));
        assert!(near(adts, 130.4), "{adts:?}");
    }

    fn sample(name: &str) -> PathBuf {
        crate::test_crate_dir().join("tests/media/mp3").join(name)
    }

    #[test]
    fn the_floor_is_the_mp3_rate_at_or_above_the_sources_at_most_mp3s_highest() {
        assert_eq!(floor_kbps(Some(128), 44_100), 128, "a rate MP3 has stays");
        assert_eq!(floor_kbps(Some(129), 44_100), 160, "rounded up");
        assert_eq!(floor_kbps(Some(225), 48_000), 256);
        assert_eq!(floor_kbps(Some(500), 44_100), 320, "at most MP3's 320");
        assert_eq!(floor_kbps(Some(20), 32_000), 32, "MPEG-1's least");
        assert_eq!(floor_kbps(Some(130), 24_000), 144, "MPEG-2's rates below 32 kHz");
        assert_eq!(floor_kbps(Some(500), 22_050), 160, "at most MPEG-2's 160");
        assert_eq!((floor_kbps(None, 44_100), floor_kbps(Some(0), 44_100)), (0, 0), "no floor when it isn't known");
    }

    #[test]
    fn mp3_files_are_known_by_their_start() {
        assert!(is_mp3(&sample("already.mp3")));
        assert!(!is_mp3(&sample("youtube.m4a")));
        assert!(!is_mp3(&sample("missing.mp3")));
        let dir = crate::scratch::Scratch::dir("hd-mp3-start");
        // A bare MPEG-1 layer III frame header; layer II (0xFFFD) and a short file are not.
        for (bytes, mp3) in [(&[0xFF, 0xFB, 0x90, 0x00][..], true), (&[0xFF, 0xFD, 0x90, 0x00], false), (&[0xFF, 0xFB], false), (b"ID3\x04", true)] {
            std::fs::write(dir.join("x"), bytes).unwrap();
            assert_eq!(is_mp3(&dir.join("x")), mp3, "{bytes:02x?}");
        }
    }

    #[test]
    fn decoding_keeps_the_rate_channels_and_length() {
        let s = decode(&sample("youtube.m4a")).unwrap();
        assert_eq!((s.rate, s.channels.len()), (44_100, 2));
        // 20 s cut without re-encoding: whole AAC blocks of 1024 samples, less the lead-in the MP4 says to drop.
        assert!((s.channels[0].len() as f64 / 44_100.0 - 20.0).abs() < 0.1, "{} samples", s.channels[0].len());
        assert_eq!(s.channels[0].len(), s.channels[1].len());
        let m = decode(&sample("mono.m4a")).unwrap();
        assert_eq!((m.rate, m.channels.len()), (44_100, 1));
    }

    #[test]
    fn what_cant_be_made_as_good_is_refused_with_its_reason() {
        assert_eq!(decode(&sample("surround.m4a")), Err(text("media.mp3.tooManyChannels")));
        assert_eq!(decode(&sample("opus.webm")), Err(text("media.mp3.notDecodable")));
        // A codec in MP4 that isn't AAC (Apple Lossless, two channels): not taken for too many channels.
        assert_eq!(decode(&sample("alac.m4a")), Err(text("media.mp3.notDecodable")));
    }

    /// The share of `samples`' power above a quarter of `rate`: the upper half of the band, which a decode of HE-AAC's
    /// core alone (at half the rate) can't hold. A plain DFT of 4,096 samples, Hann-windowed.
    fn upper_share(samples: &[f32], rate: u32) -> f64 {
        const N: usize = 4096;
        let x: Vec<f64> = (0..N).map(|i| samples[i] as f64 * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / N as f64).cos())).collect();
        let (mut upper, mut all) = (0f64, 0f64);
        for k in 1..N / 2 {
            let w = 2.0 * std::f64::consts::PI * k as f64 / N as f64;
            let (re, im) = x.iter().enumerate().fold((0f64, 0f64), |(re, im), (i, v)| (re + v * (w * i as f64).cos(), im - v * (w * i as f64).sin()));
            let power = re * re + im * im;
            all += power;
            if k as f64 * rate as f64 / N as f64 > rate as f64 / 4.0 {
                upper += power;
            }
        }
        upper / all
    }

    /// The first MP3 frame header's sample rate.
    fn mp3_rate(mp3: &[u8]) -> u32 {
        let at = mp3.windows(2).position(|w| w[0] == 0xFF && w[1] & 0xE0 == 0xE0).unwrap();
        let (version, index) = (mp3[at + 1] >> 3 & 3, mp3[at + 2] >> 2 & 3);
        let base = [44_100, 48_000, 32_000][index as usize];
        match version { 3 => base, 2 => base / 2, _ => base / 4 }
    }

    #[test]
    fn he_aac_is_decoded_at_its_full_rate() {
        // SBR signalled backward-compatibly (object type 2 with a sync extension) and explicitly (object type 5 first,
        // as Facebook's reels are), and HE-AAC v2 (SBR and PS): all at 44.1 kHz, two channels, the whole 2 s (and the
        // encoder's lead-in, which the samples keep, as AAC-LC's are kept: whole blocks of 2,048).
        for name in ["he-aac.m4a", "explicit-sbr.m4a", "he-aac-v2.m4a"] {
            let s = decode(&sample(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((s.rate, s.channels.len()), (44_100, 2), "{name}");
            let n = s.channels[0].len();
            assert!(n.is_multiple_of(2048) && (88_200..88_200 + 4 * 2048).contains(&n), "{name}: {n} samples");
            let mp3 = encode(&s, None).unwrap();
            assert_eq!(mp3_rate(&mp3), 44_100, "{name}");
        }
        // The upper half is there: their 12 kHz tone, above the 11 kHz a half-rate core can hold, comes through
        // (rebuilt by SBR near 12 kHz, not exactly at it).
        for name in ["explicit-sbr.m4a", "he-aac-v2.m4a"] {
            let s = decode(&sample(name)).unwrap();
            let share = upper_share(&s.channels[0][44_100..], s.rate);
            eprintln!("{name}: {share:.3}");
            assert!(share > 0.1, "{name}: {share:.3} of the sound above 11 kHz");
        }
    }

    #[test]
    fn bare_adts_is_decoded_too() {
        // Its track has no AudioSpecificConfig: one is made from the rate and channels the ADTS headers give.
        let s = decode(&sample("adts.aac")).unwrap();
        assert_eq!((s.rate, s.channels.len()), (44_100, 2));
        let whole = decode(&sample("youtube.m4a")).unwrap();
        assert_eq!(s.channels[0][..44_100], whole.channels[0][..44_100], "the same sound as the MP4 it was cut from");
        // HE-AAC's ADTS headers say only its 22.05 kHz core: FDK finds SBR in the sound and gives 44.1 kHz.
        let he = decode(&sample("he-aac.aac")).unwrap();
        assert_eq!((he.rate, he.channels.len()), (44_100, 2));
        // HE-AAC v2's ADTS headers say a mono core: FDK finds PS in the sound too and gives stereo.
        let v2 = decode(&sample("he-aac-v2.aac")).unwrap();
        assert_eq!((v2.rate, v2.channels.len(), v2.channels[0].len()), (44_100, 2, 46 * 2048));
        let explicit = decode(&sample("explicit-sbr.m4a")).unwrap();
        // ffmpeg's copy to ADTS left out the MP4's last block (46 blocks of 2,048 samples where Symphonia reads 47).
        assert_eq!((he.channels[0].len(), explicit.channels[0].len()), (46 * 2048, 47 * 2048));
        let (a, b) = (&he.channels[0][..], &explicit.channels[0][..he.channels[0].len()]);
        let signal: f64 = b.iter().map(|&v| (v as f64).powi(2)).sum();
        let error: f64 = a.iter().zip(b).map(|(x, y)| ((x - y) as f64).powi(2)).sum();
        let close = 10.0 * (signal / error).log10();
        assert!(close > 60.0, "{close:.1} dB: the same sound");
        assert_eq!(lc_config(44_100, 2), Some([0x12, 0x10]));
        assert_eq!(lc_config(22_050, 1), Some([0x13, 0x88]));
        assert_eq!(lc_config(44_000, 2), None);
    }

    #[test]
    fn a_refused_sound_named_mp3_is_kept_as_m4a() {
        let dir = crate::scratch::Scratch::dir("hd-mp3-refused");
        std::fs::copy(sample("surround.m4a"), dir.join("Show.mp3")).unwrap();
        assert_eq!(finish(&dir.join("Show.mp3")), Err(text("media.mp3.tooManyChannels")));
        assert!(!dir.join("Show.mp3").exists(), "no MP4 left under an .mp3 name");
        assert_eq!(std::fs::read(dir.join("Show.m4a")).unwrap(), std::fs::read(sample("surround.m4a")).unwrap());
        // Saved as .m4a (a whole file's sound), it stays so.
        std::fs::copy(sample("opus.webm"), dir.join("Song.m4a")).unwrap();
        assert!(finish(&dir.join("Song.m4a")).is_err());
        assert!(dir.join("Song.m4a").exists() && !dir.join("Song.mp3").exists());
    }

    #[test]
    fn a_rate_above_48_khz_is_encoded_at_48() {
        let s = decode(&sample("96k.m4a")).unwrap();
        assert_eq!(s.rate, 96_000);
        let mp3 = encode(&s, None).unwrap();
        // The first frame's header: MPEG-1 (0b11), layer III (0b01), sample rate index 1 = 48 kHz.
        let at = mp3.windows(2).position(|w| w[0] == 0xFF && w[1] & 0xE0 == 0xE0).unwrap();
        assert_eq!((mp3[at + 1] >> 3 & 3, mp3[at + 1] >> 1 & 3, mp3[at + 2] >> 2 & 3), (3, 1, 1));
    }

    #[test]
    fn three_channels_are_refused_by_the_encoder_too() {
        let s = Sound { rate: 44_100, channels: vec![vec![0.0; 10]; 3] };
        assert!(encode(&s, None).is_err());
    }

    /// The first `n` access units of a sample, with its AudioSpecificConfig.
    fn units(name: &str, n: usize) -> (Vec<u8>, Vec<Vec<u8>>) {
        let source = MediaSourceStream::new(Box::new(std::fs::File::open(sample(name)).unwrap()), Default::default());
        let mut format = symphonia::default::get_probe().probe(&Hint::new(), source, FormatOptions::default(), MetadataOptions::default()).unwrap();
        let track = format.default_track(TrackType::Audio).unwrap();
        let config = track.codec_params.as_ref().unwrap().audio().unwrap().extra_data.clone().unwrap().to_vec();
        let units = std::iter::from_fn(|| format.next_packet().unwrap()).take(n).map(|p| p.data.to_vec()).collect();
        (config, units)
    }

    /// An error FDK can't conceal (here no room for the block) is reported, not passed on as a sound with nothing in it.
    #[test]
    fn an_error_that_cant_be_concealed_stops_the_conversion() {
        let (config, units) = units("youtube.m4a", 2);
        let mut aac = Aac::new(&config).unwrap();
        aac.out = vec![0.0; 10];
        let refused = aac.decode(&units[0]).map(|(_, _, samples)| samples.len());
        assert_eq!(refused, Err(text_with("media.mp3.damaged", &[("error", "FDK AAC: OutputBufferTooSmall")])));
    }

    /// A damaged unit FDK can conceal doesn't stop the conversion: it gives a whole block of stand-in sound.
    #[test]
    fn a_damaged_unit_gives_the_decoders_stand_in_sound() {
        let (config, units) = units("youtube.m4a", 9);
        let mut aac = Aac::new(&config).unwrap();
        for unit in &units[..8] {
            aac.decode(unit).unwrap();
        }
        // Cut to a third: FDK reports a parse error.
        let damaged = &units[8][..units[8].len() / 3];
        assert_eq!(aac.decode(damaged).map(|(_, channels, samples)| (channels, samples.len())), Ok((2, 2 * 1024)));
    }

    #[test]
    fn only_a_block_with_samples_that_fit_is_taken() {
        let aac = Aac::new(&units("youtube.m4a", 0).0).unwrap();
        let shape = |channels: u8, n: u16| {
            let info = OutputInfo { sampling_rate: 44_100, num_channels: channels, frame_size: n, ..Default::default() };
            aac.shape(&info)
        };
        assert_eq!(shape(2, 1024), Some((44_100, 2, 1024)));
        assert_eq!(shape(8, 4096), Some((44_100, 8, 4096)), "the largest block there is room for");
        assert_eq!(shape(8, 4097), None, "more than there is room for");
        for (channels, n) in [(0, 1024), (2, 0), (0, 0)] {
            assert_eq!(shape(channels, n), None, "{channels} channels of {n} samples");
        }
    }

    /// An access unit with MPEG-4 dynamic range metadata saying the programme's level is `level` quarters of a dB
    /// below full scale: a fill element put in front of the unit's own elements.
    fn with_programme_level(unit: &[u8], level: u8) -> Vec<u8> {
        let mut bits: Vec<u8> = Vec::new();
        let mut put = |value: u32, n: u32| bits.extend((0..n).rev().map(|i| (value >> i & 1) as u8));
        put(0b110, 3); // a fill element
        put(3, 4); // of 3 bytes:
        put(0b1011, 4); // dynamic range information,
        put(0b0001, 4); // with only the programme reference level
        put(u32::from(level), 7);
        put(0, 1);
        put(0, 8); // one band, no gain of its own
        for b in unit {
            put(u32::from(*b), 8);
        }
        bits.chunks(8).map(|c| c.iter().enumerate().fold(0, |byte, (i, b)| byte | b << (7 - i))).collect()
    }

    /// The MP3 keeps the source's level: loudness metadata (broadcast HLS carries it) doesn't make it quieter or louder.
    #[test]
    fn loudness_metadata_leaves_the_level_as_it_came() {
        let (config, units) = units("youtube.m4a", 60);
        let power = |units: &[Vec<u8>]| {
            let mut aac = Aac::new(&config).unwrap();
            units.iter().map(|u| aac.decode(u).unwrap().2.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>()).sum::<f64>()
        };
        let plain = power(&units);
        // 16 dB below full scale (a loud programme) and 31 dB (a quiet one).
        for level in [64, 124] {
            let marked: Vec<Vec<u8>> = units.iter().map(|u| with_programme_level(u, level)).collect();
            let change = 10.0 * (power(&marked) / plain).log10();
            assert!(change.abs() < 0.1, "level {level}: {change:.2} dB");
        }
    }

    /// A file whose sound is mostly damaged is refused and kept, never turned into a mostly silent MP3.
    #[test]
    fn a_mostly_damaged_sound_is_refused_and_kept() {
        let dir = crate::scratch::Scratch::dir("hd-mp3-scrambled");
        // After 10 good ADTS frames, every one keeps its header and the first two bytes of its sound; the rest is zeros.
        let mut bytes = std::fs::read(sample("adts.aac")).unwrap();
        let (mut at, mut frame) = (0, 0);
        while at + 7 <= bytes.len() {
            let n = usize::from(bytes[at + 3] & 3) << 11 | usize::from(bytes[at + 4]) << 3 | usize::from(bytes[at + 5] >> 5);
            if frame >= 10 {
                bytes[at + 9..at + n].fill(0);
            }
            (at, frame) = (at + n, frame + 1);
        }
        let path = dir.join("TEST scrambled.aac");
        std::fs::write(&path, &bytes).unwrap();
        let made = finish(&path);
        let refused = made.expect_err("a mostly damaged sound");
        assert!(refused.contains("78 of 88 blocks can't be decoded"), "{refused}");
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "the source is kept");
        assert!(!dir.join("TEST scrambled.mp3").exists());
    }

    /// A unit with too few bits gives no sound, and counts as one that couldn't be decoded.
    #[test]
    fn a_unit_with_too_few_bits_is_counted_as_undecoded() {
        let (config, units) = units("youtube.m4a", 2);
        let mut aac = Aac::new(&config).unwrap();
        for unit in &units {
            aac.decode(unit).unwrap();
        }
        assert_eq!((aac.units, aac.failed), (2, 0));
        assert_eq!(aac.decode(&[]).map(|(_, _, samples)| samples.len()), Ok(0));
        assert_eq!((aac.units, aac.failed), (3, 1));
    }

    #[test]
    fn up_to_one_unit_in_20_may_be_damaged() {
        let mut aac = Aac::new(&units("youtube.m4a", 0).0).unwrap();
        for (units, failed, taken) in [(0, 0, true), (20, 1, true), (20, 2, false), (860, 43, true), (860, 44, false)] {
            (aac.units, aac.failed) = (units, failed);
            assert_eq!(aac.mostly_decoded().is_ok(), taken, "{failed} of {units}");
        }
    }

    /// A first unit that can't be decoded doesn't refuse an HE-AAC sound: its stand-in block, made before FDK has
    /// seen SBR or PS, may not be at the sound's rate or channels.
    #[test]
    fn a_damaged_first_unit_doesnt_refuse_he_aac() {
        let dir = crate::scratch::Scratch::dir("hd-mp3-first");
        for name in ["he-aac.aac", "he-aac-v2.aac"] {
            for fill in [0u8, 0xFF] {
                let mut bytes = std::fs::read(sample(name)).unwrap();
                let n = usize::from(bytes[3] & 3) << 11 | usize::from(bytes[4]) << 3 | usize::from(bytes[5] >> 5);
                bytes[9..n].fill(fill);
                let path = dir.join(name);
                std::fs::write(&path, &bytes).unwrap();
                let s = decode(&path).map(|s| (s.rate, s.channels.len()));
                eprintln!("{name} {fill}: {s:?}");
                assert_eq!(s, Ok((44_100, 2)), "{name} filled with {fill}");
            }
        }
    }

    /// A reel's MP4 holds its video too, in front of the sound: only the sound's packets reach the decoder.
    #[test]
    fn a_videos_sound_is_decoded_without_its_picture() {
        assert_eq!(decode(&sample("with-video.mp4")).unwrap(), decode(&sample("mono.m4a")).unwrap());
    }
}
