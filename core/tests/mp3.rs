//! MP3 made from a sound that isn't MP3 (SPECIFICATION.md §15.9), on real YouTube sound (`tests/media/mp3`, made by
//! `media/make-mp3.sh`). "Same quality as the source" is held two ways: this song's MP3 is at V0's rate for music
//! (well above the AAC's 128 kb/s; V0 follows the sound, so plain speech gets less, as ffmpeg's does), at the source's
//! sample rate and length; and where ffmpeg is installed (this Mac's Homebrew one; the
//! app never uses it), our MP3 is as close to the source as ffmpeg's own LAME V0 MP3 of it.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use hd_core::media::mp3;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

fn sample(name: &str) -> PathBuf {
    hd_core::test_crate_dir().join("tests/media/mp3").join(name)
}

fn ffmpeg() -> Option<PathBuf> {
    ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/usr/bin/ffmpeg"].iter().map(PathBuf::from).find(|p| p.exists())
}

/// An MP3 decoded with its LAME tag obeyed (the lead-in and padding dropped, as players do): rate, channels and the
/// left channel's samples.
fn played(path: &Path) -> (u32, usize, Vec<f32>) {
    let source = MediaSourceStream::new(Box::new(std::fs::File::open(path).unwrap()), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(&Hint::new(), source, FormatOptions::default(), MetadataOptions::default())
        .unwrap();
    let track = format.default_track(TrackType::Audio).unwrap();
    let id = track.id;
    let mut decoder = symphonia::default::get_codecs().make_audio_decoder(track.codec_params.as_ref().unwrap().audio().unwrap(), &AudioDecoderOptions::default()).unwrap();
    let (mut rate, mut channels, mut left, mut buf) = (0, 0, Vec::new(), Vec::new());
    while let Some(p) = format.next_packet().unwrap() {
        if p.track_id != id {
            continue;
        }
        let b = decoder.decode(&p).unwrap();
        (rate, channels) = (b.spec().rate(), b.spec().channels().count());
        buf.resize(b.samples_interleaved(), 0f32);
        b.copy_to_slice_interleaved(&mut buf);
        left.extend(buf.iter().step_by(channels));
    }
    (rate, channels, left)
}

/// How close `ours` is to `source`, in dB (signal over the difference); `ours` may start up to 3000 samples late.
/// The lag is found on 4,096 samples a quarter of the way in: a sound's start can be too quiet to tell.
fn snr(source: &[f32], ours: &[f32]) -> f64 {
    let error = |lag: usize, from: usize, n: usize| -> f64 { (from..from + n).map(|i| (source[i] - ours[i + lag]) as f64).map(|d| d * d).sum() };
    let quarter = source.len() / 4;
    let lag = (0..3000).min_by(|&a, &b| error(a, quarter, 4096).total_cmp(&error(b, quarter, 4096))).unwrap();
    let error = |lag: usize, n: usize| error(lag, 0, n);
    let n = source.len().min(ours.len() - lag);
    let signal: f64 = source[..n].iter().map(|&v| (v as f64) * (v as f64)).sum();
    10.0 * (signal / error(lag, n)).log10()
}

/// The source's left channel, decoded by ffmpeg (or, without it, by the app).
fn source_samples(ffmpeg: Option<&Path>, path: &Path) -> Vec<f32> {
    let Some(ffmpeg) = ffmpeg else { return mp3::decode(path).unwrap().channels.remove(0) };
    let out = Command::new(ffmpeg).args(["-hide_banner", "-loglevel", "error", "-i"]).arg(path).args(["-f", "f32le", "-"]).output().unwrap();
    assert!(out.status.success());
    out.stdout.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).step_by(2).collect()
}

#[test]
fn youtube_sound_becomes_an_mp3_as_good_as_ffmpeg_and_lame_make() {
    let dir = common::Scratch::new("mp3-youtube");
    let song = dir.join("Song.m4a");
    std::fs::copy(sample("youtube.m4a"), &song).unwrap();
    let made = mp3::finish(&song).unwrap();
    assert_eq!(made, dir.join("Song.mp3"));
    assert!(!song.exists(), "the AAC goes once its MP3 is there");
    assert!(mp3::is_mp3(&made));

    let source = mp3::decode(&sample("youtube.m4a")).unwrap();
    let (rate, channels, ours) = played(&made);
    assert_eq!((rate, channels), (44_100, 2), "the source's rate and channels");
    assert_eq!(ours.len(), source.channels[0].len(), "exactly as long as the source: LAME's lead-in and padding are marked");
    let seconds = ours.len() as f64 / 44_100.0;
    let kbps = std::fs::metadata(&made).unwrap().len() as f64 * 8.0 / seconds / 1000.0;
    assert!((192.0..=320.0).contains(&kbps), "{kbps:.0} kb/s: V0 on this song, as ffmpeg's LAME V0 (230), at most MP3's 320");

    let ffmpeg = ffmpeg();
    let reference = source_samples(ffmpeg.as_deref(), &sample("youtube.m4a"));
    // FDK AAC decodes YouTube's AAC as ffmpeg does, to within 16-bit rounding (fdk_aac_decodes_aac_lc_as_symphonia_did).
    assert!(snr(&reference, &source.channels[0]) > 60.0, "{:.1} dB", snr(&reference, &source.channels[0]));
    let ours_snr = snr(&reference, &ours);
    assert!(ours_snr > 25.0, "{ours_snr:.1} dB");
    let Some(ffmpeg) = ffmpeg else {
        eprintln!("no ffmpeg here: the MP3 checked, not held to ffmpeg's");
        return;
    };
    let theirs = dir.join("ffmpeg.mp3");
    let out = Command::new(&ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(sample("youtube.m4a"))
        .args(["-c:a", "libmp3lame", "-q:a", "0"])
        .arg(&theirs)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let (_, _, theirs_samples) = played(&theirs);
    let theirs_snr = snr(&reference, &theirs_samples);
    eprintln!("ours {ours_snr:.2} dB, ffmpeg+LAME V0 {theirs_snr:.2} dB");
    assert!(ours_snr >= theirs_snr - 0.5, "ours {ours_snr:.2} dB, ffmpeg+LAME V0 {theirs_snr:.2} dB");
    let their_kbps = std::fs::metadata(&theirs).unwrap().len() as f64 * 8.0 / seconds / 1000.0;
    eprintln!("ours {kbps:.0} kb/s, ffmpeg+LAME V0 {their_kbps:.0} kb/s");
    assert!(kbps >= their_kbps * 0.95, "ours {kbps:.0} kb/s, ffmpeg+LAME V0 {their_kbps:.0}");
}

/// Each audio frame's bitrate in kb/s (MPEG-1 Layer III, as the app makes at 32 kHz and above), LAME's tag frame
/// left out; from the first frame header, after an ID3v2 tag if there is one.
fn frame_rates(mp3: &[u8]) -> Vec<u32> {
    const KBPS: [u32; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
    const HZ: [u32; 3] = [44_100, 48_000, 32_000];
    let mut at = if mp3.starts_with(b"ID3") { 10 + mp3[6..10].iter().fold(0, |n, &b| (n << 7) | b as usize) } else { 0 };
    let mut rates = Vec::new();
    while at + 4 <= mp3.len() {
        let h = &mp3[at..at + 4];
        assert!(h[0] == 0xFF && h[1] & 0xFE == 0xFA, "an MPEG-1 Layer III frame at {at}");
        let (kbps, hz) = (KBPS[(h[2] >> 4) as usize], HZ[((h[2] >> 2) & 3) as usize]);
        rates.push(kbps);
        at += (144 * kbps * 1000 / hz) as usize + ((h[2] >> 1) & 1) as usize;
    }
    rates.remove(0);
    rates
}

/// dunkelherzmann, 2026-12-06: "MP3 should keep the quality of the original source". LAME's V0 follows the sound, so on a
/// plain tone it spends about 80 kb/s whatever the source spent; no frame may fall below the source's own bitrate
/// (this AAC's 225 kb/s, rounded up to MP3's 256), while music keeps V0's higher rates (the YouTube song above).
#[test]
fn no_frame_of_the_mp3_has_less_than_the_sources_bitrate() {
    let dir = common::Scratch::new("mp3-floor");
    let tone = dir.join("Tone.m4a");
    std::fs::copy(sample("256k.m4a"), &tone).unwrap();
    assert_eq!(mp3::source_kbps(&tone), Some(225), "the AAC's own bitrate");
    let made = std::fs::read(mp3::finish(&tone).unwrap()).unwrap();
    let rates = frame_rates(&made);
    assert!(rates.len() > 70, "{} frames", rates.len());
    assert!(rates.iter().all(|&r| r >= 256), "{rates:?}");
}

/// FDK AAC took over AAC-LC from Symphonia's decoder (2026-12-05) to decode HE-AAC too: on YouTube's AAC-LC the two
/// give the same sound, sample for sample to within rounding, on every machine (Symphonia's decoder is only in the
/// tests now).
#[test]
fn fdk_aac_decodes_aac_lc_as_symphonia_did() {
    let (rate, channels, theirs) = played(&sample("youtube.m4a"));
    let ours = mp3::decode(&sample("youtube.m4a")).unwrap();
    assert_eq!((rate, channels), (ours.rate, ours.channels.len()));
    assert_eq!(theirs.len(), ours.channels[0].len(), "as long");
    // Sample for sample, with no lag: FDK's own delay is taken out. Its samples are as precise as 16-bit ones (FDK
    // works in fixed point), so they differ from Symphonia's floats by 16-bit rounding, far below what MP3 keeps.
    let signal: f64 = theirs.iter().map(|&v| (v as f64).powi(2)).sum();
    let error: f64 = theirs.iter().zip(&ours.channels[0]).map(|(a, b)| ((a - b) as f64).powi(2)).sum();
    let close = 10.0 * (signal / error).log10();
    eprintln!("FDK AAC against Symphonia: {close:.1} dB");
    assert!(close > 60.0, "{close:.1} dB");
}

/// A reel's sound: HE-AAC with SBR signalled explicitly (object type 5, as Facebook sends it), which Symphonia
/// couldn't decode, becomes an MP3 at the full 44.1 kHz and as long as the source; where ffmpeg is installed, our
/// decode is held to its.
#[test]
fn he_aac_becomes_an_mp3_at_its_full_rate() {
    let dir = common::Scratch::new("mp3-he-aac");
    for name in ["explicit-sbr.m4a", "he-aac-v2.m4a"] {
        let reel = dir.join(name);
        std::fs::copy(sample(name), &reel).unwrap();
        let made = mp3::finish(&reel).unwrap();
        assert!(mp3::is_mp3(&made) && !reel.exists(), "{name}");
        let source = mp3::decode(&sample(name)).unwrap();
        let (rate, channels, ours) = played(&made);
        assert_eq!((rate, channels), (44_100, 2), "{name}");
        assert_eq!(ours.len(), source.channels[0].len(), "{name}");
        let Some(ffmpeg) = ffmpeg() else { continue };
        let reference = source_samples(Some(&ffmpeg), &sample(name));
        let close = snr(&reference, &source.channels[0]);
        assert!(close > 60.0, "{name}: {close:.1} dB from ffmpeg's decode");
    }
}

#[test]
fn mono_stays_mono_at_its_rate() {
    let dir = common::Scratch::new("mp3-mono");
    let file = dir.join("Voice.mp3");
    // A stream is joined under its final name: MP4 sound in a file already called .mp3 is converted in place.
    std::fs::copy(sample("mono.m4a"), &file).unwrap();
    assert_eq!(mp3::finish(&file).unwrap(), file);
    let (rate, channels, samples) = played(&file);
    assert_eq!((rate, channels), (44_100, 1));
    assert_eq!(samples.len(), mp3::decode(&sample("mono.m4a")).unwrap().channels[0].len());
    assert!(!dir.join("Voice.mp3.hdpart").exists());
}

#[test]
fn an_mp3_beside_it_is_never_replaced() {
    let dir = common::Scratch::new("mp3-beside");
    std::fs::write(dir.join("Song.mp3"), b"someone else's file").unwrap();
    std::fs::write(dir.join("Tune.mp3"), b"another one").unwrap();
    std::fs::copy(sample("mono.m4a"), dir.join("Song.m4a")).unwrap();
    std::fs::copy(sample("already.mp3"), dir.join("Tune.m4a")).unwrap();
    assert_eq!(mp3::finish(&dir.join("Song.m4a")).unwrap(), dir.join("Song (2).mp3"));
    assert_eq!(mp3::finish(&dir.join("Tune.m4a")).unwrap(), dir.join("Tune (2).mp3"));
    assert_eq!(std::fs::read(dir.join("Song.mp3")).unwrap(), b"someone else's file");
    assert_eq!(std::fs::read(dir.join("Tune.mp3")).unwrap(), b"another one");
}

#[test]
fn an_mp3_is_kept_as_it_came() {
    let dir = common::Scratch::new("mp3-kept");
    let file = dir.join("Tune.m4a");
    std::fs::copy(sample("already.mp3"), &file).unwrap();
    let kept = mp3::finish(&file).unwrap();
    assert_eq!(kept, dir.join("Tune.mp3"));
    assert_eq!(std::fs::read(&kept).unwrap(), std::fs::read(sample("already.mp3")).unwrap(), "not re-encoded");
}

#[test]
fn converting_as_it_goes_makes_the_same_mp3_as_converting_it_whole() {
    let dir = common::Scratch::new("mp3-same");
    let song = dir.join("Song.m4a");
    std::fs::copy(sample("youtube.m4a"), &song).unwrap();
    let whole = mp3::encode(&mp3::decode(&song).unwrap(), mp3::source_kbps(&song)).unwrap();
    assert_eq!(std::fs::read(mp3::finish(&song).unwrap()).unwrap(), whole);
}

/// Reviewer, 2026-12-05: a sound of hours held whole took 1.3 GB an hour and could stop the app. 15 minutes of
/// stereo AAC (made by ffmpeg, so on the Mac only) are converted with the process's peak memory rising far less than
/// the 320 MB the sound takes decoded.
#[cfg(unix)]
#[test]
fn a_long_sound_is_converted_in_little_memory() {
    let Some(ffmpeg) = ffmpeg() else { return };
    let dir = common::Scratch::new("mp3-long");
    let long = dir.join("Long.m4a");
    let made = Command::new(ffmpeg).args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=900",
                                          "-ac", "2", "-c:a", "aac", "-b:a", "128k"]).arg(&long).status().unwrap();
    assert!(made.success());
    let peak = || {
        let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
        unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
        // Bytes on the Mac, kilobytes on Linux.
        if cfg!(target_os = "macos") { usage.ru_maxrss as u64 } else { usage.ru_maxrss as u64 * 1024 }
    };
    let before = peak();
    let mp3 = mp3::finish(&long).unwrap();
    let rise = peak().saturating_sub(before);
    assert!(rise < 100 << 20, "peak memory rose {} MB", rise >> 20);
    assert!(std::fs::metadata(mp3).unwrap().len() > 1_000_000);
}

#[test]
fn a_sound_named_mp3_that_cant_be_saved_is_kept_as_m4a() {
    let dir = common::Scratch::new("mp3-cant-save");
    let file = dir.join("Show.mp3");
    std::fs::copy(sample("youtube.m4a"), &file).unwrap();
    // Its .hdpart can't be made (a folder holds the name): the MP4 isn't left under an .mp3 name.
    std::fs::create_dir(dir.join("Show.mp3.hdpart")).unwrap();
    assert!(mp3::finish(&file).is_err());
    assert!(!file.exists());
    assert_eq!(std::fs::read(dir.join("Show.m4a")).unwrap(), std::fs::read(sample("youtube.m4a")).unwrap());
}

#[test]
fn a_refused_sound_stays_as_it_was_saved() {
    let dir = common::Scratch::new("mp3-refused");
    for name in ["surround.m4a", "opus.webm", "alac.m4a"] {
        let file = dir.join(name);
        std::fs::copy(sample(name), &file).unwrap();
        assert!(mp3::finish(&file).is_err(), "{name}");
        assert_eq!(std::fs::read(&file).unwrap(), std::fs::read(sample(name)).unwrap(), "{name} untouched");
        assert!(!file.with_extension("mp3").exists() && !dir.join(format!("{}.mp3.hdpart", name.split('.').next().unwrap())).exists());
    }
}
