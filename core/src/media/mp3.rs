//! MP3 from a sound that isn't MP3 (SPECIFICATION.md §15.9): the one place the app re-encodes, and only when MP3 is
//! chosen (Herbert, 2026-12-04: "same-quality as source transcoder to download video/audio sources as .mp3"). The
//! saved sound (AAC-LC in MP4, as YouTube, YouTube Music and most streams send it) is decoded with Symphonia (pure
//! Rust) and encoded with LAME, built into the app, at VBR V0 and the source's own sample rate: LAME's best VBR
//! setting, about 1.8 times a 128 kb/s AAC source's bitrate. A sound that already is MP3 is kept as it came.
//!
//! Sounds it can't make as good as they came are refused with the reason, and the file stays as it was saved: HE-AAC
//! (Symphonia decodes only its half-rate core), more than two channels (MP3 holds two) and codecs it can't decode
//! (Opus, Vorbis…).

use std::io::Write;
use std::path::{Path, PathBuf};

use mp3lame_encoder::{Builder, DualPcm, FlushGap, MonoPcm, Quality, VbrMode};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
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

/// Decodes the first sound track of `path` (MP4 or `.m4a` holding AAC-LC, or bare ADTS AAC).
pub fn decode(path: &Path) -> Result<Sound, String> {
    let file = std::fs::File::open(path).map_err(|e| text_with("media.mp3.cantRead", &[("error", &e.to_string())]))?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(&Hint::new(), source, FormatOptions::default(), MetadataOptions::default())
        .map_err(|_| text("media.mp3.notDecodable"))?;
    let track = format.default_track(TrackType::Audio).ok_or_else(|| text("media.mp3.noSound"))?;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or_else(|| text("media.mp3.noSound"))?.clone();
    let id = track.id;
    let mut decoder = symphonia::default::get_codecs().make_audio_decoder(&params, &AudioDecoderOptions::default()).map_err(|e| match e {
        // Symphonia's AAC decoder refuses more than two channels as "too complex".
        Error::Unsupported(_) if params.channels.as_ref().is_some_and(|c| c.count() > 2) => text("media.mp3.tooManyChannels"),
        _ => text("media.mp3.notDecodable"),
    })?;
    let mut sound: Option<Sound> = None;
    let mut interleaved = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(e) => return Err(text_with("media.mp3.damaged", &[("error", &e.to_string())])),
        };
        if packet.track_id != id {
            continue;
        }
        let buf = match decoder.decode(&packet) {
            Ok(b) => b,
            // One bad block: left out, as players do.
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(text_with("media.mp3.damaged", &[("error", &e.to_string())])),
        };
        let (rate, count) = (buf.spec().rate(), buf.spec().channels().count());
        if count > 2 {
            return Err(text("media.mp3.tooManyChannels"));
        }
        // HE-AAC: the container says the full rate, but only the core at half of it decodes (no SBR in Symphonia).
        // An MP3 of that would lose the upper half of the sound.
        if params.sample_rate.is_some_and(|r| r > rate) {
            return Err(text("media.mp3.heAac"));
        }
        let s = sound.get_or_insert_with(|| Sound { rate, channels: vec![Vec::new(); count] });
        if s.rate != rate || s.channels.len() != count {
            return Err(text("media.mp3.changes"));
        }
        interleaved.resize(buf.samples_interleaved(), 0f32);
        buf.copy_to_slice_interleaved(&mut interleaved);
        for frame in interleaved.chunks_exact(count) {
            for (c, v) in frame.iter().enumerate() {
                s.channels[c].push(*v);
            }
        }
    }
    sound.filter(|s| !s.channels[0].is_empty()).ok_or_else(|| text("media.mp3.noSound"))
}

/// Encodes `sound` as an MP3 at LAME's VBR V0, at its own sample rate (LAME brings one above 48 kHz, MP3's highest,
/// down to 48), with LAME's tag in front
/// (its length, and the encoder's lead-in and padding, so players drop them and the sound lasts exactly as long).
pub fn encode(sound: &Sound) -> Result<Vec<u8>, String> {
    let fail = |what: &dyn std::fmt::Debug| text_with("media.mp3.encoder", &[("error", &format!("{what:?}"))]);
    let mut b = Builder::new().ok_or_else(|| fail(&"no memory"))?;
    b.set_num_channels(sound.channels.len() as u8).map_err(|e| fail(&e))?;
    b.set_sample_rate(sound.rate).map_err(|e| fail(&e))?;
    b.set_vbr_mode(VbrMode::Mtrh).map_err(|e| fail(&e))?;
    b.set_vbr_quality(Quality::Best).map_err(|e| fail(&e))?;
    b.set_quality(Quality::NearBest).map_err(|e| fail(&e))?;
    b.set_to_write_vbr_tag(true).map_err(|e| fail(&e))?;
    let mut enc = b.build().map_err(|e| fail(&e))?;
    let mut out = Vec::new();
    let n = sound.channels[0].len();
    for start in (0..n).step_by(CHUNK) {
        let end = (start + CHUNK).min(n);
        // LAME takes a buffer of no size as one without limit: there is always room for the worst case.
        out.reserve(mp3lame_encoder::max_required_buffer_size(end - start));
        let written = match sound.channels.as_slice() {
            [mono] => enc.encode_to_vec(MonoPcm(&mono[start..end]), &mut out),
            [left, right] => enc.encode_to_vec(DualPcm { left: &left[start..end], right: &right[start..end] }, &mut out),
            _ => return Err(text("media.mp3.tooManyChannels")),
        };
        written.map_err(|e| fail(&e))?;
    }
    out.reserve(7200);
    enc.flush_to_vec::<FlushGap>(&mut out).map_err(|e| fail(&e))?;
    // LAME left room for its tag in the first frame; it's known only now.
    let mut tag = Vec::with_capacity(enc.lame_tag_size().max(1));
    if enc.lame_tag_encode_to_vec(&mut tag).is_some() && tag.len() <= out.len() {
        out[..tag.len()].copy_from_slice(&tag);
    }
    Ok(out)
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
    let sound = match decode(path) {
        Ok(sound) => sound,
        Err(e) => {
            keep_as_saved(path);
            return Err(e);
        }
    };
    let mp3 = encode(&sound)?;
    let mut part = dest.file_name().unwrap_or_default().to_os_string();
    part.push(".hdpart");
    let part = dest.with_file_name(part);
    let written = std::fs::File::create(&part).and_then(|mut f| f.write_all(&mp3).and_then(|_| f.sync_all()));
    if let Err(e) = written.and_then(|_| std::fs::rename(&part, &dest)) {
        let _ = std::fs::remove_file(&part);
        return Err(text_with("media.mp3.cantSave", &[("file", &dest.display().to_string()), ("error", &e.to_string())]));
    }
    if dest != path {
        let _ = std::fs::remove_file(path);
    }
    Ok(dest)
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

    fn sample(name: &str) -> PathBuf {
        crate::test_crate_dir().join("tests/media/mp3").join(name)
    }

    #[test]
    fn mp3_files_are_known_by_their_start() {
        assert!(is_mp3(&sample("already.mp3")));
        assert!(!is_mp3(&sample("youtube.m4a")));
        assert!(!is_mp3(&sample("missing.mp3")));
        let dir = std::env::temp_dir().join(format!("hd-mp3-start-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A bare MPEG-1 layer III frame header; layer II (0xFFFD) and a short file are not.
        for (bytes, mp3) in [(&[0xFF, 0xFB, 0x90, 0x00][..], true), (&[0xFF, 0xFD, 0x90, 0x00], false), (&[0xFF, 0xFB], false), (b"ID3\x04", true)] {
            std::fs::write(dir.join("x"), bytes).unwrap();
            assert_eq!(is_mp3(&dir.join("x")), mp3, "{bytes:02x?}");
        }
        let _ = std::fs::remove_dir_all(dir);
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
        assert_eq!(decode(&sample("he-aac.m4a")), Err(text("media.mp3.heAac")));
        assert_eq!(decode(&sample("surround.m4a")), Err(text("media.mp3.tooManyChannels")));
        assert_eq!(decode(&sample("opus.webm")), Err(text("media.mp3.notDecodable")));
        // A codec in MP4 that isn't AAC (Apple Lossless, two channels): not taken for too many channels.
        assert_eq!(decode(&sample("alac.m4a")), Err(text("media.mp3.notDecodable")));
    }

    #[test]
    fn a_refused_sound_named_mp3_is_kept_as_m4a() {
        let dir = std::env::temp_dir().join(format!("hd-mp3-refused-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(sample("surround.m4a"), dir.join("Show.mp3")).unwrap();
        assert_eq!(finish(&dir.join("Show.mp3")), Err(text("media.mp3.tooManyChannels")));
        assert!(!dir.join("Show.mp3").exists(), "no MP4 left under an .mp3 name");
        assert_eq!(std::fs::read(dir.join("Show.m4a")).unwrap(), std::fs::read(sample("surround.m4a")).unwrap());
        // Saved as .m4a (a whole file's sound), it stays so.
        std::fs::copy(sample("opus.webm"), dir.join("Song.m4a")).unwrap();
        assert!(finish(&dir.join("Song.m4a")).is_err());
        assert!(dir.join("Song.m4a").exists() && !dir.join("Song.mp3").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_rate_above_48_khz_is_encoded_at_48() {
        let s = decode(&sample("96k.m4a")).unwrap();
        assert_eq!(s.rate, 96_000);
        let mp3 = encode(&s).unwrap();
        // The first frame's header: MPEG-1 (0b11), layer III (0b01), sample rate index 1 = 48 kHz.
        let at = mp3.windows(2).position(|w| w[0] == 0xFF && w[1] & 0xE0 == 0xE0).unwrap();
        assert_eq!((mp3[at + 1] >> 3 & 3, mp3[at + 1] >> 1 & 3, mp3[at + 2] >> 2 & 3), (3, 1, 1));
    }

    #[test]
    fn three_channels_are_refused_by_the_encoder_too() {
        let s = Sound { rate: 44_100, channels: vec![vec![0.0; 10]; 3] };
        assert!(encode(&s).is_err());
    }
}
