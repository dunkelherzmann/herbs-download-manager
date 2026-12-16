//! Joining HLS pieces into MP4 (SPECIFICATION.md §15), on the streams in `tests/media` (made by `media/make.sh`).
//! Where ffmpeg is installed (this Mac's Homebrew one; the app never uses it), each MP4 is held to ffmpeg's own join of
//! the same stream (`-c copy`, no re-encoding): every decoded frame and sound block the same, at the same times. That proves nothing was
//! lost or changed, the "as good as ffmpeg" bar dunkelherzmann set (enhancements.md).

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use hd_core::media::hls::{self, Key, Playlist};
use hd_core::media::join::{Joiner, Written, decrypt_aes128};
use reqwest::Url;

fn fixtures() -> PathBuf {
    hd_core::test_crate_dir().join("tests/media")
}

/// The test's own folder, removed when the test ends.
fn scratch(name: &str) -> common::Scratch {
    common::Scratch::new(&format!("media-{name}"))
}

fn read(url: &Url) -> Vec<u8> {
    std::fs::read(url.to_file_path().unwrap()).unwrap()
}

/// Reads a media playlist into the joiner, as the download does once every piece is in.
fn add_playlist(joiner: &mut Joiner, url: &Url) {
    let text = String::from_utf8(read(url)).unwrap();
    let Playlist::Media { segments, ended } = hls::parse(&text, url).unwrap() else { panic!("a media playlist") };
    assert!(ended);
    let source = joiner.source();
    let mut map = None;
    for s in segments {
        if s.map.is_some() && s.map != map {
            joiner.init(source, &read(&s.map.as_ref().unwrap().0)).unwrap();
            map = s.map.clone();
        }
        let mut data = read(&s.url);
        if let Key::Aes128 { url, iv } = &s.key {
            let key: [u8; 16] = read(url).try_into().unwrap();
            data = decrypt_aes128(&data, &key, &iv.unwrap_or_else(|| hls::sequence_iv(s.sequence))).unwrap();
        }
        joiner.piece(source, &data, s.discontinuity).unwrap();
    }
}

/// Joins `name`'s playlist in a scratch folder of the test's own (`test`), so tests running at once never share one:
/// the folder (removed when it's dropped, so kept while the file is looked at) and the joined file in it.
fn join(test: &str, name: &str, playlist: &str) -> (common::Scratch, PathBuf) {
    let (dir, file, _) = join_as(test, name, playlist, false);
    (dir, file)
}

/// `join`, written as Matroska (`.mkv`) instead of MP4.
fn join_mkv(test: &str, name: &str, playlist: &str) -> (common::Scratch, PathBuf) {
    let (dir, file, written) = join_into(test, name, playlist, false, "joined.mkv");
    assert_eq!(written, Written::Mkv);
    (dir, file)
}

/// `join`, or with `sound_only` only the sound (from the separate sound playlist when there is one, as the download
/// does): the folder, the file and what was written.
fn join_as(test: &str, name: &str, playlist: &str, sound_only: bool) -> (common::Scratch, PathBuf, Written) {
    join_into(test, name, playlist, sound_only, "joined.mp4")
}

/// `join_as` into the file `file` of the test's folder: an `.mkv` name asks for Matroska.
fn join_into(test: &str, name: &str, playlist: &str, sound_only: bool, file: &str) -> (common::Scratch, PathBuf, Written) {
    let dir = scratch(test);
    let url = Url::from_file_path(fixtures().join(name).join(playlist)).unwrap();
    let mut joiner = Joiner::new(&dir.join("spool")).unwrap();
    if sound_only {
        joiner.sound_only();
    }
    if file.ends_with(".mkv") {
        joiner.mkv();
    }
    let text = String::from_utf8(read(&url)).unwrap();
    match hls::parse(&text, &url).unwrap() {
        p @ Playlist::Master { .. } => {
            let video = p.best_variant().unwrap().clone();
            let sound = p.audio_for(&video).and_then(|r| r.url.clone());
            if !(sound_only && sound.is_some()) {
                add_playlist(&mut joiner, &video.url);
            }
            if let Some(sound) = sound {
                add_playlist(&mut joiner, &sound);
            }
        }
        Playlist::Media { .. } => add_playlist(&mut joiner, &url),
    }
    let out = dir.join(file);
    let written = joiner.finish(&out).unwrap();
    (dir, out, written)
}

fn ffmpeg() -> Option<PathBuf> {
    ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/usr/bin/ffmpeg"].iter().map(PathBuf::from).find(|p| p.exists())
}

/// Every decoded frame and sound block: (stream, presentation time in seconds, size, checksum), per stream.
fn decoded(ffmpeg: &Path, input: &Path) -> Vec<Vec<(f64, String)>> {
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if input.extension().is_some_and(|e| e == "m3u8") {
        cmd.args(["-allowed_extensions", "ALL", "-protocol_whitelist", "file,crypto,data"]);
    }
    let out = cmd
        .arg("-i")
        .arg(input)
        .args(["-map", "0:v?", "-map", "0:a?", "-f", "framemd5", "-"])
        .output()
        .unwrap();
    assert!(out.status.success(), "ffmpeg: {}", String::from_utf8_lossy(&out.stderr));
    let mut tb: Vec<f64> = Vec::new();
    let mut streams: Vec<Vec<(f64, String)>> = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if let Some(rest) = line.strip_prefix("#tb ") {
            let (_, frac) = rest.split_once(": ").unwrap();
            let (n, d) = frac.split_once('/').unwrap();
            tb.push(n.parse::<f64>().unwrap() / d.parse::<f64>().unwrap());
            streams.push(Vec::new());
            continue;
        }
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split(',').map(str::trim).collect();
        let s: usize = f[0].parse().unwrap();
        let pts: f64 = f[2].parse::<f64>().unwrap() * tb[s];
        streams[s].push((pts, format!("{} {}", f[4], f[5])));
    }
    streams
}

/// ffmpeg's options for reading `input`: a playlist's pieces may be anything and come from files or keys.
fn input_args(input: &Path) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = Vec::new();
    if input.extension().is_some_and(|e| e == "m3u8") {
        args.extend(["-allowed_extensions", "ALL", "-protocol_whitelist", "file,crypto,data"].map(Into::into));
    }
    args.push("-i".into());
    args.push(input.into());
    args
}

/// Ours against ffmpeg's reading of the original: the same frames in the same order, the same spacing in time.
fn same_as_ffmpeg(name: &str, playlist: &str) {
    let (_dir, joined) = join(name, name, playlist);
    compare_with_ffmpeg(name, playlist, &joined);
}

/// Ours (`joined`, MP4 or Matroska by its name) against ffmpeg's own join of the same stream into the same container.
fn compare_with_ffmpeg(name: &str, playlist: &str, joined: &Path) {
    let Some(ffmpeg) = ffmpeg() else {
        eprintln!("no ffmpeg here: {name} joined but not compared");
        return;
    };
    let ours = decoded(&ffmpeg, joined);
    // ffmpeg's own join, copying without re-encoding: the alternative to ours.
    let reference = joined.with_file_name(format!("ffmpeg.{}", joined.extension().unwrap().to_string_lossy()));
    let made = Command::new(&ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(input_args(&fixtures().join(name).join(playlist)))
        .args(["-map", "0:v?", "-map", "0:a?", "-c", "copy"])
        .arg(&reference)
        .output()
        .unwrap();
    assert!(made.status.success(), "ffmpeg's join: {}", String::from_utf8_lossy(&made.stderr));
    let theirs = decoded(&ffmpeg, &reference);
    same_frames(name, &ours, &theirs);
}

/// The same frames in the same order and the same spacing in time, and the streams starting together as they did.
fn same_frames(name: &str, ours: &[Vec<(f64, String)>], theirs: &[Vec<(f64, String)>]) {
    assert_eq!(ours.len(), theirs.len(), "{name}: as many streams");
    for (s, (a, b)) in ours.iter().zip(theirs).enumerate() {
        assert_eq!(a.len(), b.len(), "{name}: stream {s} has {} frames, ffmpeg's {}", a.len(), b.len());
        let hashes = |v: &Vec<(f64, String)>| v.iter().map(|(_, h)| h.clone()).collect::<Vec<_>>();
        let (ha, hb) = (hashes(a), hashes(b));
        if let Some(i) = ha.iter().zip(&hb).position(|(x, y)| x != y) {
            let same_elsewhere = ha.iter().filter(|h| hb.contains(h)).count();
            panic!("{name}: stream {s}'s frame {i} of {} differs ({} vs ffmpeg's {}); {same_elsewhere} of ours appear in ffmpeg's",
                   ha.len(), ha[i], hb[i]);
        }
        // Times relative to the stream's start, within a millisecond.
        let (a0, b0) = (a[0].0, b[0].0);
        for (i, ((ta, _), (tb, _))) in a.iter().zip(b).enumerate() {
            assert!(((ta - a0) - (tb - b0)).abs() < 0.001, "{name}: stream {s} frame {i} at {} s, ffmpeg's at {} s", ta - a0, tb - b0);
        }
    }
    // And the streams start together as they did (sound against picture).
    if ours.len() == 2 {
        let offset = |v: &[Vec<(f64, String)>]| v[1][0].0 - v[0][0].0;
        assert!((offset(ours) - offset(theirs)).abs() < 0.001, "{name}: sound moved against the picture: {} s, ffmpeg {} s", offset(ours), offset(theirs));
    }
}

#[test]
fn h264_and_aac_in_ts_pieces() {
    same_as_ffmpeg("h264-ts", "index.m3u8");
}

#[test]
fn h264_and_aac_in_mp4_fragments() {
    same_as_ffmpeg("h264-fmp4", "index.m3u8");
}

#[test]
fn hevc_in_ts_pieces() {
    same_as_ffmpeg("hevc-ts", "index.m3u8");
}

#[test]
fn mp3_sound_in_ts_pieces() {
    same_as_ffmpeg("mp3-ts", "index.m3u8");
}

#[test]
fn a_separate_sound_track_joins_the_video() {
    same_as_ffmpeg("split", "master.m3u8");
}

#[test]
fn aes_128_encrypted_pieces() {
    same_as_ffmpeg("aes", "index.m3u8");
}

/// Matroska (dunkelherzmann's format choice, 2026-12-04): the same samples as the MP4, in an `.mkv`, held to ffmpeg's own
/// `-c copy` into Matroska.
fn mkv_same_as_ffmpeg(name: &str, playlist: &str) {
    let (_dir, joined) = join_mkv(&format!("{name}-mkv"), name, playlist);
    let bytes = std::fs::read(&joined).unwrap();
    assert_eq!(&bytes[..4], &[0x1a, 0x45, 0xdf, 0xa3], "{name}: an EBML file");
    compare_with_ffmpeg(name, playlist, &joined);
}

#[test]
fn mkv_of_h264_and_aac_in_ts_pieces() {
    mkv_same_as_ffmpeg("h264-ts", "index.m3u8");
}

#[test]
fn mkv_of_h264_and_aac_in_mp4_fragments() {
    mkv_same_as_ffmpeg("h264-fmp4", "index.m3u8");
}

#[test]
fn mkv_of_hevc_in_ts_pieces() {
    mkv_same_as_ffmpeg("hevc-ts", "index.m3u8");
}

#[test]
fn mkv_of_mp3_sound_in_ts_pieces() {
    mkv_same_as_ffmpeg("mp3-ts", "index.m3u8");
}

#[test]
fn mkv_of_a_separate_sound_track() {
    mkv_same_as_ffmpeg("split", "master.m3u8");
}

#[test]
fn mkv_of_packed_audio() {
    mkv_same_as_ffmpeg("packed", "master.m3u8");
}

#[test]
fn the_joined_file_starts_with_its_index() {
    let (_dir, joined) = join("index-first", "h264-ts", "index.m3u8");
    let bytes = std::fs::read(&joined).unwrap();
    let kinds: Vec<[u8; 4]> = hd_core::media::mp4::boxes(&bytes).into_iter().map(|(k, _)| k).collect();
    assert_eq!(kinds, [*b"ftyp", *b"moov", *b"mdat"], "moov before mdat: it plays before it's read to the end");
}

/// Sound only: ours holds just the sound, frame for frame what ffmpeg copies out of the stream with `-vn -c copy`
/// (MP3 sound as an .mp3 file, AAC as an .aac file: ADTS).
fn sound_only_same_as_ffmpeg(name: &str, playlist: &str, expected: Written) {
    let (_dir, joined, written) = join_as(&format!("{name}-sound"), name, playlist, true);
    sound_same_as_ffmpeg(name, playlist, &joined, written, expected, false);
}

/// `joined`, the sound alone written as `written`, against ffmpeg's `-vn -c copy` of `name/playlist`; `edited_end`: the
/// original's edit list leaves out the encoder's padding at its end.
fn sound_same_as_ffmpeg(name: &str, playlist: &str, joined: &Path, written: Written, expected: Written, edited_end: bool) {
    assert_eq!(written, expected, "{name}: written as");
    let Some(ffmpeg) = ffmpeg() else {
        eprintln!("no ffmpeg here: {name}'s sound saved but not compared");
        return;
    };
    let ours = decoded(&ffmpeg, joined);
    let reference = joined.with_file_name(match expected {
        Written::Mp3 => "ffmpeg.mp3",
        Written::Aac => "ffmpeg.aac",
        _ => "ffmpeg.m4a",
    });
    let made = Command::new(&ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(input_args(&fixtures().join(name).join(playlist)))
        .args(["-map", "0:a:0", "-vn", "-c", "copy"])
        .arg(&reference)
        .output()
        .unwrap();
    assert!(made.status.success(), "ffmpeg's copy: {}", String::from_utf8_lossy(&made.stderr));
    let theirs = decoded(&ffmpeg, &reference);
    assert_eq!(ours.len(), 1, "{name}: one stream, the sound");
    assert_eq!(theirs.len(), 1);
    let hashes = |v: &Vec<(f64, String)>| v.iter().map(|(_, h)| h.clone()).collect::<Vec<_>>();
    let (a, b) = (hashes(&ours[0]), hashes(&theirs[0]));
    assert_eq!(a.len(), b.len(), "{name}: as many sound blocks");
    // ffmpeg's .mp3 marks the encoder's lead-in to be skipped, so its first block decodes shorter; every other is
    // the same. (Counted, not listed: a list of hundreds of checksums is unreadable in a failure.)
    let skip = usize::from(expected == Written::Mp3);
    // And an MP3 from a file whose edit list ends before its last block's end: ffmpeg's .mp3 keeps that in its LAME tag,
    // so its last block decodes shorter too. Ours is the frames as they were (the padding is silence).
    let end = a.len() - usize::from(expected == Written::Mp3 && edited_end);
    let differ: Vec<usize> = a[..end].iter().zip(&b).enumerate().skip(skip).filter(|(_, (x, y))| x != y).map(|(i, _)| i).collect();
    assert!(differ.is_empty(), "{name}: {} of {} sound blocks differ, the first {:?}", differ.len(), a.len(), differ.first());
    if expected == Written::Aac {
        // ADTS has one way to write each frame's header: ours is ffmpeg's file, byte for byte.
        assert!(std::fs::read(joined).unwrap() == std::fs::read(&reference).unwrap(), "{name}: the .aac is ffmpeg's, byte for byte");
    }
}

#[test]
fn sound_only_from_ts_pieces_is_an_aac_file() {
    sound_only_same_as_ffmpeg("h264-ts", "index.m3u8", Written::Aac);
}

#[test]
fn sound_only_from_mp4_fragments() {
    sound_only_same_as_ffmpeg("h264-fmp4", "index.m3u8", Written::Aac);
}

#[test]
fn sound_only_in_mp3_is_an_mp3_file() {
    sound_only_same_as_ffmpeg("mp3-ts", "index.m3u8", Written::Mp3);
}

/// MP3 sound in MP4 segments is saved as the MP3 it is, as MPEG-TS pieces' is (it was written as MP4, which the MP3
/// converter then refused: bugs.md, 2026-12-05).
#[test]
fn sound_only_in_mp3_from_mp4_fragments_is_an_mp3_file() {
    sound_only_same_as_ffmpeg("mp3-fmp4", "index.m3u8", Written::Mp3);
}

#[test]
fn mp3_sound_in_mp4_fragments_joins_the_video() {
    same_as_ffmpeg("mp3-fmp4", "index.m3u8");
}

#[test]
fn sound_only_takes_the_separate_sound_track() {
    sound_only_same_as_ffmpeg("split", "master.m3u8", Written::Aac);
}

/// Packed audio (bare AAC frames behind an ID3 timestamp, as YouTube's sound came) joins the picture where it
/// belongs: "A piece is neither MPEG-TS nor MP4 with an init section" before (bugs.md, 2026-11-10).
#[test]
fn packed_audio_joins_the_video() {
    same_as_ffmpeg("packed", "master.m3u8");
}

#[test]
fn sound_only_takes_packed_audio() {
    sound_only_same_as_ffmpeg("packed", "master.m3u8", Written::Aac);
}

#[test]
fn sound_only_of_a_stream_with_no_sound_says_so() {
    let dir = scratch("no-sound");
    let url = Url::from_file_path(fixtures().join("split/0.m3u8")).unwrap();
    let mut joiner = Joiner::new(&dir.join("spool")).unwrap();
    joiner.sound_only();
    add_playlist(&mut joiner, &url);
    let err = joiner.finish(&dir.join("out.m4a")).unwrap_err();
    assert_eq!(err.to_string(), "This stream has no audio to save");
}

/// The subtitles a master offers for `languages`, read from their WebVTT files, as the download does.
fn subtitles_of(url: &Url, languages: &[&str]) -> Vec<hd_core::media::subtitles::Subtitles> {
    let text = String::from_utf8(read(url)).unwrap();
    let p = hls::parse(&text, url).unwrap();
    let video = p.best_variant().unwrap().clone();
    let languages: Vec<String> = languages.iter().map(|l| l.to_string()).collect();
    p.subtitles_in(&video, &languages)
        .into_iter()
        .map(|r| {
            let list = r.url.clone().unwrap();
            let Playlist::Media { segments, .. } = hls::parse(&String::from_utf8(read(&list)).unwrap(), &list).unwrap() else { panic!() };
            let mut subs = hd_core::media::subtitles::Subtitles { language: r.language.clone().unwrap_or_default(), cues: Vec::new(), offset: None };
            for s in segments {
                let (cues, offset) = hd_core::media::subtitles::parse_vtt(&String::from_utf8(read(&s.url)).unwrap()).unwrap();
                subs.cues.extend(cues);
                subs.offset = subs.offset.or(offset);
            }
            subs
        })
        .collect()
}

/// A subtitle track of `file` as SRT, by ffmpeg.
fn srt(ffmpeg: &Path, file: &Path, index: usize) -> String {
    let out = Command::new(ffmpeg).args(["-hide_banner", "-loglevel", "error", "-i"]).arg(file)
        .args(["-map", &format!("0:s:{index}"), "-f", "srt", "-"]).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn subtitles_join_the_video_as_labelled_tracks() {
    subtitles_in("joined.mp4", ["h264,und", "aac,und", "mov_text,deu", "mov_text,eng"]);
}

#[test]
fn subtitles_join_an_mkv_as_labelled_tracks() {
    // (ffprobe shows no language for Matroska's "und".)
    subtitles_in("joined.mkv", ["h264", "aac", "subrip,deu", "subrip,eng"]);
}

/// The subtitles fixture joined into `file` (MP4 or Matroska by its name), its streams as ffprobe lists them.
fn subtitles_in(file: &str, expected: [&str; 4]) {
    let dir = scratch(&format!("subs-{file}"));
    let master = Url::from_file_path(fixtures().join("subs/master.m3u8")).unwrap();
    let mut joiner = Joiner::new(&dir.join("spool")).unwrap();
    let text = String::from_utf8(read(&master)).unwrap();
    let p = hls::parse(&text, &master).unwrap();
    let video = p.best_variant().unwrap().clone();
    add_playlist(&mut joiner, &video.url);
    add_playlist(&mut joiner, p.audio_for(&video).unwrap().url.as_ref().unwrap());
    let subs = subtitles_of(&master, &["de", "en"]);
    assert_eq!(subs.iter().map(|s| s.language.as_str()).collect::<Vec<_>>(), ["de", "en"], "in S15's order; forced left out");
    joiner.subtitles(subs);
    if file.ends_with(".mkv") {
        joiner.mkv();
    }
    let out = dir.join(file);
    joiner.finish(&out).unwrap();
    let Some(ffmpeg) = ffmpeg() else {
        eprintln!("no ffmpeg here: subtitles joined but not compared");
        return;
    };
    let probe = Command::new(ffmpeg.with_file_name("ffprobe")).args(["-v", "error", "-show_entries", "stream=codec_name:stream_tags=language", "-of", "csv=p=0"])
        .arg(&out).output().unwrap();
    let streams = String::from_utf8_lossy(&probe.stdout).to_string();
    assert_eq!(streams.lines().collect::<Vec<_>>(), expected, "{streams}");
    // English carries X-TIMESTAMP-MAP (MPEGTS 133200 is the picture's first time): cue 0.5 s shows 0.5 s into the
    // picture, which starts 23 ms into the file, after the sound. (ffmpeg's own HLS reader isn't the reference here:
    // it drops the first WebVTT piece and mistimes the second.)
    let english = srt(&ffmpeg, &out, 1);
    assert_eq!(english, "1\n00:00:00,523 --> 00:00:02,023\nHello, world\n\n2\n00:00:03,023 --> 00:00:05,023\nSecond line & more\n\n");
    // German has no map: its times count from the stream's start.
    assert_eq!(srt(&ffmpeg, &out, 0), "1\n00:00:01,000 --> 00:00:04,000\nHallo, Welt\n\n");
}

/// A whole video file (progressive MP4, its index first or last) as the format choice saves it (dunkelherzmann, 2026-12-04):
/// `Joiner::whole` reads its samples where they lie in the file, then writes them as Matroska or keeps the sound.
fn whole_into(test: &str, file: &str, out: &str, sound_only: bool) -> (common::Scratch, PathBuf, Written) {
    let dir = scratch(test);
    let mut joiner = Joiner::whole(&fixtures().join("progressive").join(file)).unwrap();
    if sound_only {
        joiner.sound_only();
    }
    if out.ends_with(".mkv") {
        joiner.mkv();
    }
    let path = dir.join(out);
    let written = joiner.finish(&path).unwrap();
    (dir, path, written)
}

#[test]
fn a_whole_mp4_file_saved_as_mkv() {
    for file in ["h264-aac.mp4", "moov-last.mp4", "h264-mp3.mp4"] {
        let (_dir, mkv, written) = whole_into(&format!("whole-mkv-{file}"), file, "whole.mkv", false);
        assert_eq!(written, Written::Mkv, "{file}");
        assert_eq!(&std::fs::read(&mkv).unwrap()[..4], &[0x1a, 0x45, 0xdf, 0xa3], "{file}: an EBML file");
        // Against ffmpeg's reading of the file itself, which drops the sound's lead-in as its edit list says. Not
        // against ffmpeg's own MKV of it: ffmpeg 8 (Linux) drops the end's padding there, one sound frame too many.
        let Some(ffmpeg) = ffmpeg() else {
            eprintln!("no ffmpeg here: {file} saved as MKV but not compared");
            continue;
        };
        let original = fixtures().join("progressive").join(file);
        let (mut ours, mut theirs) = (decoded(&ffmpeg, &mkv), decoded(&ffmpeg, &original));
        // The sound's last frame: ffmpeg 9 cuts the end's padding from both; ffmpeg 8 only from ours (DiscardPadding),
        // not from the MP4 it reads. So ours is that frame or its beginning, and the rest must match exactly.
        for (a, b) in ours.iter_mut().zip(theirs.iter_mut()).skip(1) {
            let size = |f: &(f64, String)| f.1.split_whitespace().next().unwrap().parse::<usize>().unwrap();
            let (last, full) = (a.pop().unwrap(), b.pop().unwrap());
            assert!(size(&last) <= size(&full) && size(&last) > 0, "{file}: the sound's last frame, {} vs ffmpeg's {}", last.1, full.1);
        }
        same_frames(file, &ours, &theirs);
    }
}

#[test]
fn a_whole_mp4_files_sound_saved_alone() {
    let (_dir, aac, written) = whole_into("whole-aac", "h264-aac.mp4", "whole.aac", true);
    sound_same_as_ffmpeg("progressive", "h264-aac.mp4", &aac, written, Written::Aac, true);
    let (_dir, aac, written) = whole_into("whole-aac-last", "moov-last.mp4", "whole.aac", true);
    sound_same_as_ffmpeg("progressive", "moov-last.mp4", &aac, written, Written::Aac, true);
    // MP3 sound comes out as the .mp3 it was, never re-encoded.
    let (_dir, mp3, written) = whole_into("whole-mp3", "h264-mp3.mp4", "whole.m4a", true);
    sound_same_as_ffmpeg("progressive", "h264-mp3.mp4", &mp3, written, Written::Mp3, true);
}

#[test]
fn a_whole_he_aac_file_chosen_as_mp3_keeps_its_sound_in_mp4() {
    // HE-AAC's own description (SBR, PS) is in the MP4's config, which ADTS can't carry: the MP3 is made from the MP4.
    for name in ["explicit-sbr.m4a", "he-aac-v2.m4a"] {
        let dir = scratch(&format!("whole-he-mp3-{name}"));
        let file = dir.join("Song.mp4");
        std::fs::copy(fixtures().join("mp3").join(name), &file).unwrap();
        let choice = hd_core::media::StreamChoice { sound_only: true, mp3: true, ..Default::default() };
        let saved = hd_core::media::join::save_whole_as(&file, &choice);
        assert_eq!(saved, dir.join("Song.m4a"), "{name}");
        let bytes = std::fs::read(&saved).unwrap();
        assert_eq!(hd_core::media::mp4::boxes(&bytes).first().map(|(k, _)| *k), Some(*b"ftyp"), "{name}: an MP4");
    }
}

#[test]
fn sound_alone_is_named_for_what_was_written() {
    use hd_core::media::join::named_for;
    let dest = Path::new("/x/Song.aac");
    assert_eq!(named_for(dest, &Written::Aac), Path::new("/x/Song.aac"));
    assert_eq!(named_for(dest, &Written::Mp3), Path::new("/x/Song.mp3"));
    assert_eq!(named_for(dest, &Written::SoundMp4), Path::new("/x/Song.m4a"), "AAC ADTS can't hold stays MP4");
    assert_eq!(named_for(dest, &Written::Mp4), Path::new("/x/Song.aac"), "a video is never renamed .m4a");
    assert_eq!(named_for(Path::new("/x/Old.mp4"), &Written::SoundMp4), Path::new("/x/Old.mp4"), "only an .aac name changes");
    assert_eq!(named_for(Path::new("/x/Clip.mp4"), &Written::Mp4), Path::new("/x/Clip.mp4"));
    assert_eq!(hd_core::media::sound_only_name("Rain.mp4"), "Rain.aac");
    assert_eq!(hd_core::media::sound_only_name("Rain.M4A"), "Rain.aac");
    assert_eq!(hd_core::media::sound_only_name("Rain.ts"), "Rain.aac");
    assert_eq!(hd_core::media::sound_only_name("Rain"), "Rain.aac");
    assert_eq!(hd_core::media::sound_only_name("Tune.mp3"), "Tune.mp3", "an .mp3 name stays");
    assert_eq!(hd_core::media::sound_only_name("Show.mkv"), "Show.mkv");
}

#[test]
fn sound_kept_in_mp4_for_an_mp3() {
    // What an MP3 is made from: the AAC sound in MP4, as ffmpeg's `-vn -c copy` into an .m4a.
    let dir = scratch("sound-in-mp4");
    let mut joiner = Joiner::new(&dir.join("spool")).unwrap();
    joiner.sound_in_mp4();
    add_playlist(&mut joiner, &Url::from_file_path(fixtures().join("h264-ts/index.m3u8")).unwrap());
    let m4a = dir.join("sound.m4a");
    let written = joiner.finish(&m4a).unwrap();
    sound_same_as_ffmpeg("h264-ts", "index.m3u8", &m4a, written, Written::SoundMp4, false);
    let bytes = std::fs::read(&m4a).unwrap();
    assert_eq!(hd_core::media::mp4::boxes(&bytes).first().map(|(k, _)| *k), Some(*b"ftyp"), "an MP4");
}

#[test]
fn a_file_that_isnt_mp4_is_not_a_whole_mp4() {
    let dir = scratch("whole-not-mp4");
    let ts = fixtures().join("h264-ts/s0.ts");
    assert!(Joiner::whole(&ts).is_err(), "MPEG-TS");
    let cut = dir.join("cut.mp4");
    let bytes = std::fs::read(fixtures().join("progressive/h264-aac.mp4")).unwrap();
    std::fs::write(&cut, &bytes[..bytes.len() / 2]).unwrap();
    assert!(Joiner::whole(&cut).is_err(), "its samples run past its end");
}
