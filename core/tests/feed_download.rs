//! Streams the browser fetches itself and hands over piece by piece (SPECIFICATION.md §15, YouTube's): a download
//! with an `hdm-feed:` link takes each track's start section and pieces as the extension sends them, then joins
//! them. Fed here with `tests/media/dash-ondemand`, whose files are laid out as YouTube's are (a start section and
//! its index, then fragments); where ffmpeg is installed, the joined file must decode as ffmpeg's join does.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use hd_core::manager::{Manager, NewDownload, Status};
use hd_core::media::feed;

fn fixtures() -> PathBuf {
    hd_core::test_crate_dir().join("tests/media")
}

/// A file's top-level boxes split as the browser receives them: its start section (everything before the first
/// fragment), then each fragment (`moof` with its `mdat`).
fn pieces(file: &[u8]) -> (Vec<u8>, Vec<Vec<u8>>) {
    let mut boxes = Vec::new();
    let mut i = 0;
    while i + 8 <= file.len() {
        let size = u32::from_be_bytes(file[i..i + 4].try_into().unwrap()) as usize;
        boxes.push((&file[i + 4..i + 8], &file[i..i + size]));
        i += size;
    }
    let first = boxes.iter().position(|(k, _)| *k == b"moof").unwrap();
    let init = boxes[..first].iter().flat_map(|(_, b)| b.to_vec()).collect();
    let mut out: Vec<Vec<u8>> = Vec::new();
    for (k, b) in &boxes[first..] {
        if *k == b"moof" {
            out.push(b.to_vec());
        } else {
            out.last_mut().unwrap().extend_from_slice(b);
        }
    }
    (init, out)
}

/// Hands a piece over as the extension does: again while the download hasn't started yet.
fn put(id: &str, track: usize, init: bool, data: &[u8]) {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        match feed::put(id, track, init, data) {
            Ok(()) => return,
            Err(e) if e == feed::WAITING && Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => panic!("piece refused: {e}"),
        }
    }
}

fn wait(m: &Manager, id: u64, until: impl Fn(&Status) -> bool) -> Status {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let status = m.rows().into_iter().find(|r| r.id == id).unwrap().status;
        if until(&status) {
            return status;
        }
        assert!(Instant::now() < deadline, "still {status:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn ffmpeg() -> Option<PathBuf> {
    ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/usr/bin/ffmpeg"].iter().map(PathBuf::from).find(|p| p.exists())
}

/// Each stream's decoded frames: (presentation seconds, size and checksum).
fn decoded(ffmpeg: &Path, input: &Path) -> Vec<Vec<(f64, String)>> {
    let out = Command::new(ffmpeg).args(["-hide_banner", "-loglevel", "error", "-i"]).arg(input)
        .args(["-map", "0:v?", "-map", "0:a?", "-f", "framemd5", "-"]).output().unwrap();
    assert!(out.status.success(), "ffmpeg: {}", String::from_utf8_lossy(&out.stderr));
    let (mut tb, mut streams): (Vec<f64>, Vec<Vec<(f64, String)>>) = (Vec::new(), Vec::new());
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if let Some(rest) = line.strip_prefix("#tb ") {
            let (n, d) = rest.split_once(": ").unwrap().1.split_once('/').unwrap();
            tb.push(n.parse::<f64>().unwrap() / d.parse::<f64>().unwrap());
            streams.push(Vec::new());
        } else if !line.starts_with('#') && !line.trim().is_empty() {
            let f: Vec<&str> = line.split(',').map(str::trim).collect();
            let s: usize = f[0].parse().unwrap();
            streams[s].push((f[2].parse::<f64>().unwrap() * tb[s], format!("{} {}", f[4], f[5])));
        }
    }
    streams
}

/// Ours against ffmpeg's join of `video` and `audio` (copying, no re-encoding).
fn same_as_ffmpeg(ours: &Path, video: &Path, audio: &Path) {
    let Some(ffmpeg) = ffmpeg() else {
        eprintln!("no ffmpeg here: {} joined but not compared", ours.display());
        return;
    };
    let reference = ours.with_file_name("ffmpeg.mp4");
    let made = Command::new(&ffmpeg).args(["-hide_banner", "-loglevel", "error", "-y", "-i"]).arg(video).arg("-i").arg(audio)
        .args(["-map", "0:v", "-map", "1:a", "-c", "copy"]).arg(&reference).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let (a, b) = (decoded(&ffmpeg, ours), decoded(&ffmpeg, &reference));
    assert_eq!(a.len(), 2, "picture and sound in one file");
    for s in 0..2 {
        let hashes = |v: &Vec<(f64, String)>| v.iter().map(|(_, h)| h.clone()).collect::<Vec<_>>();
        assert_eq!(hashes(&a[s]), hashes(&b[s]), "stream {s}'s frames differ from ffmpeg's join");
        for (i, ((ta, _), (tb, _))) in a[s].iter().zip(&b[s]).enumerate() {
            assert!(((ta - a[s][0].0) - (tb - b[s][0].0)).abs() < 0.001, "stream {s} frame {i}");
        }
    }
    // Sound against picture: as the source files place them, which is how a DASH player plays them. (ffmpeg's join
    // of two separate files starts each at zero instead: with a video whose first picture comes 0.08 s in (B-frames,
    // no edit list), that moves the sound 80 ms against it. Ours keeps the source's timing.)
    let start = |f: &Path| -> f64 {
        let out = Command::new(ffmpeg.with_file_name("ffprobe")).args(["-v", "error", "-show_entries", "stream=start_time", "-of", "csv=p=0"]).arg(f).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().parse().unwrap()
    };
    let source = start(audio) - start(video);
    let ours_offset = a[1][0].0 - a[0][0].0;
    assert!((ours_offset - source).abs() < 0.001, "sound moved against the picture: {ours_offset} s, the source's {source} s");
}

#[test]
fn a_fed_stream_is_joined_from_the_pieces_the_browser_sends() {
    let dir = common::Scratch::new("feed-joined");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = Manager::open(&dir).unwrap();
    let base = fixtures().join("dash-ondemand");
    let (video, audio) = (std::fs::read(base.join("video.mp4")).unwrap(), std::fs::read(base.join("audio.mp4")).unwrap());
    let size = (video.len() + audio.len()) as u64;
    let id = m.add(NewDownload { url: feed::link("feed-test-1", Some(size)), folder: dir.join("files"), name: Some("A Video.mp4".into()), stream: true, start: true, ..NewDownload::default() });
    // As the browser receives them: the two tracks' pieces interleaved, each track in order.
    let (vi, vp) = pieces(&video);
    let (ai, ap) = pieces(&audio);
    put("feed-test-1", 0, true, &vi);
    put("feed-test-1", 1, true, &ai);
    for i in 0..vp.len().max(ap.len()) {
        if let Some(p) = vp.get(i) {
            put("feed-test-1", 0, false, p);
        }
        if let Some(p) = ap.get(i) {
            put("feed-test-1", 1, false, p);
        }
    }
    feed::end("feed-test-1", None).unwrap();
    match wait(&m, id, |s| matches!(s, Status::Finished | Status::Failed(_))) {
        Status::Finished => {}
        other => panic!("{other:?}"),
    }
    let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!((row.connections_text.as_str(), row.mirrors_text.as_str()), ("1", "1 of 1"), "the page's stream is its one connection");
    let path = row.path.unwrap();
    assert_eq!(path.file_name().unwrap(), "A Video.mp4");
    assert!(!path.with_file_name("A Video.mp4.hdparts").exists(), "the pieces go once joined");
    same_as_ffmpeg(&path, &base.join("video.mp4"), &base.join("audio.mp4"));
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn a_whole_file_from_a_page_is_kept_as_it_is() {
    // A video the page decrypted itself (WhatsApp Web): its bytes, in pieces, are the file; nothing is joined.
    let dir = common::Scratch::new("feed-whole");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = Manager::open(&dir).unwrap();
    let file: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
    let id = m.add(NewDownload { url: feed::link("file-test-1", Some(file.len() as u64)), folder: dir.join("files"), name: Some("Status.mp4".into()), stream: true, start: true, ..NewDownload::default() });
    for piece in file.chunks(1 << 20) {
        put("file-test-1", 0, false, piece);
    }
    feed::end("file-test-1", None).unwrap();
    match wait(&m, id, |s| matches!(s, Status::Finished | Status::Failed(_))) {
        Status::Finished => {}
        other => panic!("{other:?}"),
    }
    let path = m.rows().into_iter().find(|r| r.id == id).unwrap().path.unwrap();
    assert_eq!(path.file_name().unwrap(), "Status.mp4");
    assert!(std::fs::read(&path).unwrap() == file, "the file is the page's bytes, unchanged");
    assert!(!path.with_file_name("Status.mp4.hdparts").exists(), "the pieces' folder goes");
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn a_fed_stream_is_never_a_mirror_of_another_download() {
    let dir = common::Scratch::new("feed-own");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = Manager::open(&dir).unwrap();
    let new = |id: &str| NewDownload { url: feed::link(id, Some(10)), folder: dir.join("files"), name: Some("Same Name.mp4".into()), stream: true, ..NewDownload::default() };
    let first = m.add(new("feed-own-1"));
    match m.add_or_mirror(new("feed-own-2")) {
        hd_core::manager::Added::New(second) => assert_ne!(first, second),
        other => panic!("{other:?}"),
    }
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn a_fed_stream_fails_with_the_browsers_reason_and_stops_taking_pieces_when_paused() {
    let dir = common::Scratch::new("feed-stopped");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = Manager::open(&dir).unwrap();
    let failing = m.add(NewDownload { url: feed::link("feed-test-2", None), folder: dir.join("files"), name: Some("B.mp4".into()), stream: true, start: true, ..NewDownload::default() });
    put("feed-test-2", 0, false, b"not yet joined");
    feed::end("feed-test-2", Some("YouTube refused the stream (403).".into())).unwrap();
    match wait(&m, failing, |s| matches!(s, Status::Failed(_))) {
        Status::Failed(e) => assert!(e.contains("YouTube refused"), "{e}"),
        _ => unreachable!(),
    }
    let paused = m.add(NewDownload { url: feed::link("feed-test-3", None), folder: dir.join("files"), name: Some("C.mp4".into()), stream: true, start: true, ..NewDownload::default() });
    put("feed-test-3", 0, false, b"a piece");
    m.pause(&[paused]);
    wait(&m, paused, |s| matches!(s, Status::Paused));
    assert_eq!(feed::put("feed-test-3", 0, false, b"more"), Err(feed::STOPPED.into()), "the browser is told to stop sending");
    assert!(m.quit(Duration::from_secs(5)));
}

/// A fed stream of sound alone that turns out to be MP3 is saved as `.mp3`, and never over a file of that name.
#[test]
fn a_fed_mp3_sound_is_saved_as_mp3_beside_an_earlier_one() {
    let dir = common::Scratch::new("feed-mp3");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    std::fs::write(dir.join("files/Tone.mp3"), b"an earlier file").unwrap();
    let m = Manager::open(&dir).unwrap();
    let base = fixtures().join("mp3-fmp4");
    let id = m.add(NewDownload { url: feed::link("feed-mp3-1", None), folder: dir.join("files"), name: Some("Tone.m4a".into()), stream: true, start: true, ..NewDownload::default() });
    put("feed-mp3-1", 1, true, &std::fs::read(base.join("init.mp4")).unwrap());
    for n in 0..3 {
        put("feed-mp3-1", 1, false, &std::fs::read(base.join(format!("s{n}.m4s"))).unwrap());
    }
    feed::end("feed-mp3-1", None).unwrap();
    assert_eq!(wait(&m, id, |s| matches!(s, Status::Finished | Status::Failed(_))), Status::Finished);
    let path = m.rows().into_iter().find(|r| r.id == id).unwrap().path.unwrap();
    assert_eq!(path.file_name().unwrap(), "Tone (2).mp3");
    assert_eq!(std::fs::read(&path).unwrap()[0], 0xff, "bare MP3 frames");
    assert_eq!(std::fs::read(dir.join("files/Tone.mp3")).unwrap(), b"an earlier file");
    assert!(m.quit(Duration::from_secs(5)));
}

/// A fed AAC sound with MP3 chosen is made an MP3, as a stream the app fetches itself is (§15.9): YouTube's sound
/// on Android comes through the page, and was saved as AAC under the `.mp3` name (BrowseTest's "an MP3 at its start").
#[test]
fn a_fed_aac_sound_with_mp3_chosen_is_made_an_mp3() {
    let dir = common::Scratch::new("feed-aac-mp3");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = Manager::open(&dir).unwrap();
    let audio = std::fs::read(fixtures().join("dash-ondemand/audio.mp4")).unwrap();
    let choice = hd_core::media::StreamChoice { mp3: true, ..Default::default() };
    let id = m.add(NewDownload { url: feed::link("feed-aac-mp3-1", None), folder: dir.join("files"), name: Some("Song.m4a".into()), stream: true, start: true, choice: Some(choice), ..NewDownload::default() });
    let (init, ps) = pieces(&audio);
    put("feed-aac-mp3-1", 1, true, &init);
    for p in &ps {
        put("feed-aac-mp3-1", 1, false, p);
    }
    feed::end("feed-aac-mp3-1", None).unwrap();
    assert_eq!(wait(&m, id, |s| matches!(s, Status::Finished | Status::Failed(_))), Status::Finished);
    let path = m.rows().into_iter().find(|r| r.id == id).unwrap().path.unwrap();
    assert_eq!(path.file_name().unwrap(), "Song.mp3");
    assert!(hd_core::media::mp3::is_mp3(&path), "an MP3, not the AAC it came as: starts {:02x?}", &std::fs::read(&path).unwrap()[..8]);
    assert!(std::fs::read_dir(dir.join("files")).unwrap().flatten().all(|e| e.file_name() == "Song.mp3"), "nothing left beside it");
    assert!(m.quit(Duration::from_secs(5)));
}

/// Paused before its engine began, a fed download has no feed yet: the browser is told to stop at once, not to wait
/// (it would keep offering pieces for a minute).
#[tokio::test(flavor = "multi_thread")]
async fn a_fed_stream_paused_before_it_begins_tells_the_browser_to_stop() {
    let dir = common::Scratch::new("feed-paused-early");
    let control = hd_core::transfer::control();
    control.pause();
    let req = hd_core::media::download::StreamRequest { url: feed::link("feed-early-1", Some(10)), mirrors: Vec::new(), folder: dir.join("files"),
        name: "early.mp4".into(), connections: 1, retries: 1, limits: Vec::new(), vault: Default::default(), choice: Default::default(), dress: None };
    let outcome = hd_core::media::download::download(&hd_core::http::client(), req, hd_core::transfer::Progress::new(), control).await;
    assert_eq!(outcome, hd_core::transfer::Outcome::Paused);
    assert_eq!(feed::put("feed-early-1", 0, false, b"a piece"), Err(feed::STOPPED.into()), "the browser is told to stop sending");
    assert_eq!(feed::end("feed-early-1", None), Err(feed::STOPPED.into()));
    assert_eq!(feed::put("feed-never-stopped", 0, false, b"a piece"), Err(feed::WAITING.into()), "a feed not begun yet still waits");
}

/// Deleted before it began (waiting in the list), a fed download tells the browser to stop too.
#[test]
fn a_fed_stream_deleted_before_it_begins_tells_the_browser_to_stop() {
    let dir = common::Scratch::new("feed-deleted-early");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = Manager::open(&dir).unwrap();
    let id = m.add(NewDownload { url: feed::link("feed-early-2", None), folder: dir.join("files"), name: Some("D.mp4".into()), stream: true, ..NewDownload::default() });
    assert_eq!(feed::put("feed-early-2", 0, false, b"a piece"), Err(feed::WAITING.into()));
    m.remove(&[id], false);
    assert_eq!(feed::put("feed-early-2", 0, false, b"a piece"), Err(feed::STOPPED.into()), "the browser is told to stop sending");
    assert!(m.quit(Duration::from_secs(5)));
}

/// A fed download stopped early and then resumed takes the browser's pieces again.
#[test]
fn a_fed_stream_resumed_after_an_early_pause_takes_pieces_again() {
    let dir = common::Scratch::new("feed-resumed-early");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = Manager::open(&dir).unwrap();
    let id = m.add(NewDownload { url: feed::link("feed-early-3", None), folder: dir.join("files"), name: Some("E.mp4".into()), stream: true, ..NewDownload::default() });
    m.pause(&[id]);
    m.resume(&[id]);
    // At once, before its engine has begun: the piece waits, it isn't refused.
    assert_ne!(feed::put("feed-early-3", 0, false, b"a piece"), Err(feed::STOPPED.into()), "told to stop right after Resume");
    put("feed-early-3", 0, false, b"a piece");
    m.pause(&[id]);
    wait(&m, id, |s| matches!(s, Status::Paused));
    assert!(m.quit(Duration::from_secs(5)));
}

/// A fed download marked stopped and then started again waits for its pieces until its engine begins, as Resume does
/// (on a slow machine the browser's first piece came before the engine and was told to stop).
#[test]
fn a_fed_stream_started_again_waits_instead_of_stopping() {
    let link = feed::link("feed-early-4", None);
    feed::stop(&link);
    assert_eq!(feed::put("feed-early-4", 0, false, b"a piece"), Err(feed::STOPPED.into()));
    feed::started(&link);
    assert_eq!(feed::put("feed-early-4", 0, false, b"a piece"), Err(feed::WAITING.into()));
}
