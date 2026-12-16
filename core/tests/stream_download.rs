//! Downloading streams from the list (SPECIFICATION.md §15): the test streams in `tests/media`, served by hd-mock, added
//! as links like any other download. The joined file must be exactly what joining the pieces directly gives.

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use hd_core::manager::{Manager, NewDownload, Status};
use hd_core::media::join::Joiner;
use hd_mock::{MockFile, MockServer};

fn fixtures() -> PathBuf {
    hd_core::test_crate_dir().join("tests/media")
}

/// The test's own folder (with `files` in it for downloads), removed when the test ends.
fn folder(name: &str) -> common::Scratch {
    let dir = common::Scratch::new(&format!("stream-{name}"));
    std::fs::create_dir_all(dir.join("files")).unwrap();
    dir
}

/// Serves every file of a fixture stream at `/<name>/<file>`, each at `rate` bytes a second if given.
fn serve(s: &MockServer, name: &str, rate: Option<u64>) {
    for entry in std::fs::read_dir(fixtures().join(name)).unwrap() {
        let path = entry.unwrap().path();
        let mut file = MockFile::new(std::fs::read(&path).unwrap());
        file.rate = rate;
        s.put(&format!("/{name}/{}", path.file_name().unwrap().to_string_lossy()), file);
    }
}

/// The MP4 the joiner makes from the fixture's own files: what the download must end up with.
fn joined_directly(name: &str, dir: &Path) -> Vec<u8> {
    let base = fixtures().join(name);
    let mut j = Joiner::new(&dir.join("direct-spool")).unwrap();
    let source = j.source();
    let mut n = 0;
    while base.join(format!("s{n}.ts")).exists() {
        j.piece(source, &std::fs::read(base.join(format!("s{n}.ts"))).unwrap(), false).unwrap();
        n += 1;
    }
    let out = dir.join("direct.mp4");
    j.finish(&out).unwrap();
    std::fs::read(out).unwrap()
}

/// The video pieces fully downloaded into a parts folder.
fn pieces_in(parts: &Path) -> usize {
    std::fs::read_dir(parts)
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("0-") && !n.ends_with(".tmp")).count())
        .unwrap_or(0)
}

fn status(m: &Manager, id: u64) -> Status {
    m.rows().into_iter().find(|r| r.id == id).unwrap().status
}

fn wait_for(m: &Manager, id: u64, what: &str, ok: impl Fn(&Status) -> bool) {
    let until = Instant::now() + Duration::from_secs(30);
    while !ok(&status(m, id)) {
        assert!(Instant::now() < until, "never {what}: {:?}", status(m, id));
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn add(m: &Manager, url: String, dir: &Path) -> u64 {
    m.add(NewDownload { url, folder: dir.join("files"), connections: 4, start: true, ..NewDownload::default() })
}

#[test]
fn a_stream_link_downloads_its_pieces_and_joins_them() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "h264-ts", None);
    let dir = folder("vod");
    let m = common::unsorted(&dir);
    let id = add(&m, s.url("/h264-ts/index.m3u8"), &dir);
    let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!(row.name, "h264-ts.mp4", "named after the playlist's folder, as MP4");
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    let path = dir.join("files/h264-ts.mp4");
    assert_eq!(std::fs::read(&path).unwrap(), joined_directly("h264-ts", &dir), "the same file as joining the pieces directly");
    assert!(!dir.join("files/h264-ts.mp4.hdparts").exists(), "the pieces are gone once joined");
    let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!(row.size, Some(std::fs::metadata(&path).unwrap().len()), "the list shows the file's size, not the pieces'");
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn a_stream_chosen_as_mkv_is_joined_into_matroska() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "h264-ts", None);
    let dir = folder("mkv");
    let m = common::unsorted(&dir);
    let mkv = Some(hd_core::media::StreamChoice { mkv: true, ..Default::default() });
    let id = m.add(NewDownload { url: s.url("/h264-ts/index.m3u8"), folder: dir.join("files"), name: Some("Rain.mp4".into()),
                                 connections: 4, start: true, choice: mkv, ..NewDownload::default() });
    let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!(row.name, "Rain.mkv", "named .mkv from the start");
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    let bytes = std::fs::read(dir.join("files/Rain.mkv")).unwrap();
    assert_eq!(&bytes[..4], &[0x1a, 0x45, 0xdf, 0xa3], "a Matroska file");
    assert!(!dir.join("files/Rain.mp4").exists());
    assert!(m.quit(Duration::from_secs(5)));
}

/// A whole video file (progressive MP4) with a format chosen (dunkelherzmann's format choice, 2026-12-04): downloaded as it
/// comes, then saved as Matroska or as its sound, exactly as `Joiner::whole` writes it, and the MP4 removed. A file
/// that isn't an MP4 stays as it came.
#[test]
fn a_whole_mp4_file_chosen_as_mkv_or_its_sound_is_saved_so_once_downloaded() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "progressive", None);
    serve(&s, "h264-ts", None);
    let dir = folder("whole");
    let files = dir.join("files");
    let m = common::unsorted(&dir);
    let directly = |file: &str, mkv: bool, out: &str| {
        let mut j = Joiner::whole(&fixtures().join("progressive").join(file)).unwrap();
        if mkv { j.mkv() } else { j.sound_only() }
        j.finish(&dir.join(out)).unwrap();
        std::fs::read(dir.join(out)).unwrap()
    };
    let add = |url: &str, name: &str, choice: hd_core::media::StreamChoice| {
        let id = m.add(NewDownload { url: s.url(url), folder: files.clone(), name: Some(name.into()), connections: 4, start: true,
                                     choice: Some(choice), ..NewDownload::default() });
        wait_for(&m, id, "finished", |s| *s == Status::Finished);
        m.rows().into_iter().find(|r| r.id == id).unwrap()
    };
    let mkv = hd_core::media::StreamChoice { mkv: true, ..Default::default() };
    let sound = hd_core::media::StreamChoice { sound_only: true, ..Default::default() };

    // Its index last, as a camera writes it: as Matroska.
    let row = add("/progressive/moov-last.mp4", "Rain.mp4", mkv.clone());
    assert_eq!(row.name, "Rain.mkv");
    assert_eq!(row.path.as_deref(), Some(files.join("Rain.mkv").as_path()));
    assert_eq!(std::fs::read(files.join("Rain.mkv")).unwrap(), directly("moov-last.mp4", true, "rain.mkv"));
    assert_eq!(row.downloaded, std::fs::metadata(files.join("Rain.mkv")).unwrap().len(), "the saved file's own size");
    assert!(!files.join("Rain.mp4").exists(), "the MP4 it came as is gone");

    // Its sound: AAC as .aac (ADTS), MP3 as .mp3.
    let row = add("/progressive/h264-aac.mp4", "Talk.mp4", sound.clone());
    assert_eq!(row.name, "Talk.aac");
    assert_eq!(std::fs::read(files.join("Talk.aac")).unwrap(), directly("h264-aac.mp4", false, "talk.aac"));
    assert_eq!(&std::fs::read(files.join("Talk.aac")).unwrap()[..2], [0xFF, 0xF1], "ADTS");
    let row = add("/progressive/h264-mp3.mp4", "Song.mp4", sound);
    assert_eq!(row.name, "Song.mp3");
    assert_eq!(std::fs::read(files.join("Song.mp3")).unwrap(), directly("h264-mp3.mp4", false, "song.mp3"));
    assert!(["Song.mp4", "Song.m4a", "Song.aac"].iter().all(|n| !files.join(n).exists()));

    // MP3 chosen (§15): AAC sound taken out (in MP4), then converted; MP3 sound kept as it came. The MP4 and .m4a go.
    let mp3 = hd_core::media::StreamChoice { mp3: true, ..Default::default() };
    let row = add("/progressive/h264-aac.mp4", "Speech.mp4", mp3.clone());
    assert_eq!(row.name, "Speech.mp3");
    assert!(hd_core::media::mp3::is_mp3(&files.join("Speech.mp3")));
    assert!(!files.join("Speech.mp4").exists() && !files.join("Speech.m4a").exists());
    let row = add("/progressive/h264-mp3.mp4", "Tune.mp4", mp3);
    assert_eq!(row.name, "Tune.mp3");
    assert_eq!(std::fs::read(files.join("Tune.mp3")).unwrap(), directly("h264-mp3.mp4", false, "tune.mp3"), "not re-encoded");

    // A name in use is never replaced: the new file gets another.
    std::fs::write(files.join("Clip.mkv"), b"mine").unwrap();
    let row = add("/progressive/h264-aac.mp4", "Clip.mp4", mkv.clone());
    assert_ne!(row.name, "Clip.mkv");
    assert!(row.name.ends_with(".mkv"), "{}", row.name);
    assert_eq!(std::fs::read(files.join("Clip.mkv")).unwrap(), b"mine");
    assert_eq!(std::fs::read(files.join(&row.name)).unwrap(), directly("h264-aac.mp4", true, "clip.mkv"));

    // Not an MP4 (MPEG-TS): kept as it came, under its own name.
    let row = add("/h264-ts/s0.ts", "piece.ts", mkv);
    assert_eq!(row.name, "piece.ts");
    assert_eq!(std::fs::read(files.join("piece.ts")).unwrap(), std::fs::read(fixtures().join("h264-ts/s0.ts")).unwrap());
    // MP3 chosen for one (`hdm add --mp3` on any link): finished, kept as it came, with no sound taken out to convert.
    let row = add("/h264-ts/s1.ts", "other.ts", hd_core::media::StreamChoice { mp3: true, ..Default::default() });
    assert_eq!(row.name, "other.ts");
    assert_eq!(std::fs::read(files.join("other.ts")).unwrap(), std::fs::read(fixtures().join("h264-ts/s1.ts")).unwrap());
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn a_paused_stream_continues_with_the_pieces_it_has() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    // Slow pieces: about a second each, so it's paused part way.
    serve(&s, "h264-ts", Some(60_000));
    let dir = folder("pause");
    let m = common::unsorted(&dir);
    let id = add(&m, s.url("/h264-ts/index.m3u8"), &dir);
    let parts = dir.join("files/h264-ts.mp4.hdparts");
    let until = Instant::now() + Duration::from_secs(30);
    while std::fs::read_dir(&parts).map(|d| d.flatten().filter(|e| !e.file_name().to_string_lossy().ends_with(".tmp")).count()).unwrap_or(0) == 0 {
        assert!(Instant::now() < until, "no piece arrived");
        std::thread::sleep(Duration::from_millis(20));
    }
    // While its pieces come: the pieces fetched at once out of a stream's few, and its one source in use. Between two
    // pieces none may be in flight, so wait for one.
    let live = loop {
        let live = m.rows().into_iter().find(|r| r.id == id).unwrap();
        if live.active_connections >= 1 || Instant::now() >= until {
            break live;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // A stream never sets the connections auto speed-up uses: its number is the pieces it may fetch at once.
    assert!(live.active_connections >= 1 && (live.active_connections..=6).contains(&live.allowed_connections), "{}", live.connections_text);
    assert_eq!(live.connections_text, format!("{} / {}", live.active_connections, live.allowed_connections));
    assert_eq!(live.mirrors_text, "1 / 1");
    m.pause(&[id]);
    wait_for(&m, id, "paused", |s| *s == Status::Paused);
    let kept: Vec<String> = std::fs::read_dir(&parts).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.ends_with(".tmp")).collect();
    assert!(!kept.is_empty() && kept.len() < 3, "paused part way: {kept:?}");
    serve(&s, "h264-ts", None);
    m.resume(&[id]);
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    assert_eq!(std::fs::read(dir.join("files/h264-ts.mp4")).unwrap(), joined_directly("h264-ts", &dir));
    // Finished: what it used.
    let done = m.rows().into_iter().find(|r| r.id == id).unwrap();
    assert!(done.connections_text.parse::<u32>().is_ok_and(|n| (1..=6).contains(&n)), "{}", done.connections_text);
    assert_eq!(done.mirrors_text, "1 of 1");
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn a_live_stream_is_recorded_until_it_ends() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "h264-ts", None);
    // A live playlist: one piece, then two, then all three and the end.
    let playlist = |n: usize, end: bool| {
        let mut p = String::from("#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:0\n");
        for i in 0..n {
            p.push_str(&format!("#EXTINF:2.0,\ns{i}.ts\n"));
        }
        if end {
            p.push_str("#EXT-X-ENDLIST\n");
        }
        MockFile::new(p.into_bytes())
    };
    s.put("/h264-ts/live.m3u8", playlist(1, false));
    let dir = folder("live");
    let m = common::unsorted(&dir);
    let id = add(&m, s.url("/h264-ts/live.m3u8"), &dir);
    let parts = dir.join("files/live.mp4.hdparts");
    let pieces = |n: usize| pieces_in(&parts) >= n;
    let until = Instant::now() + Duration::from_secs(30);
    while !pieces(1) {
        assert!(Instant::now() < until, "the first piece never came");
        std::thread::sleep(Duration::from_millis(20));
    }
    s.put("/h264-ts/live.m3u8", playlist(2, false));
    while !pieces(2) {
        assert!(Instant::now() < until, "the second piece never came");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(status(&m, id).is_running(), "still recording");
    s.put("/h264-ts/live.m3u8", playlist(3, true));
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    assert_eq!(std::fs::read(dir.join("files/live.mp4")).unwrap(), joined_directly("h264-ts", &dir), "every piece, in order");
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn pausing_a_live_recording_saves_what_it_has() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "h264-ts", None);
    s.put("/h264-ts/live.m3u8", MockFile::new(b"#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:0\n#EXTINF:2.0,\ns0.ts\n#EXTINF:2.0,\ns1.ts\n".to_vec()));
    let dir = folder("live-pause");
    let m = common::unsorted(&dir);
    let id = add(&m, s.url("/h264-ts/live.m3u8"), &dir);
    let parts = dir.join("files/live.mp4.hdparts");
    let until = Instant::now() + Duration::from_secs(30);
    while pieces_in(&parts) < 2 {
        assert!(Instant::now() < until, "the pieces never came");
        std::thread::sleep(Duration::from_millis(20));
    }
    m.pause(&[id]);
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    let saved = std::fs::read(dir.join("files/live.mp4")).unwrap();
    assert!(saved.len() > 10_000 && &saved[4..8] == b"ftyp", "the recording so far is an MP4");
    assert!(m.quit(Duration::from_secs(5)));
}

/// Pausing a live recording ends it, and with MP3 chosen the pause that ends it doesn't stop its MP3 being made.
#[test]
fn pausing_a_live_recording_with_mp3_chosen_saves_an_mp3() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "h264-ts", None);
    s.put("/h264-ts/live.m3u8", MockFile::new(b"#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:0\n#EXTINF:2.0,\ns0.ts\n#EXTINF:2.0,\ns1.ts\n".to_vec()));
    let dir = folder("live-pause-mp3");
    let m = common::unsorted(&dir);
    let choice = Some(hd_core::media::StreamChoice { sound_only: true, mp3: true, ..Default::default() });
    let id = m.add(NewDownload { url: s.url("/h264-ts/live.m3u8"), folder: dir.join("files"), name: Some("TEST live.mp4".into()),
                                 connections: 4, start: true, choice, ..NewDownload::default() });
    let parts = dir.join("files/TEST live.mp3.hdparts");
    let until = Instant::now() + Duration::from_secs(30);
    while pieces_in(&parts) < 2 {
        assert!(Instant::now() < until, "the pieces never came");
        std::thread::sleep(Duration::from_millis(20));
    }
    m.pause(&[id]);
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    assert!(hd_core::media::mp3::is_mp3(&dir.join("files/TEST live.mp3")), "the recording so far is an MP3");
    assert!(!parts.exists());
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn a_protected_stream_is_refused() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    s.put("/drm/index.m3u8", MockFile::new(
        b"#EXTM3U\n#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://key\",KEYFORMAT=\"com.apple.streamingkeydelivery\"\n#EXTINF:4,\na.ts\n#EXT-X-ENDLIST\n".to_vec(),
    ));
    let dir = folder("drm");
    let m = common::unsorted(&dir);
    let id = add(&m, s.url("/drm/index.m3u8"), &dir);
    wait_for(&m, id, "failed", |s| matches!(s, Status::Failed(_)));
    let Status::Failed(reason) = status(&m, id) else { unreachable!() };
    assert!(reason.contains("protected (DRM)"), "{reason}");
    assert!(m.quit(Duration::from_secs(5)));
}

/// A stream whose link carries its expiry in its path (Vimeo's: `/exp=…~acl=…~hmac=…/`) says so once the server refuses
/// it, whether it refuses the playlist or only the pieces.
#[test]
fn an_expired_link_in_the_path_is_told_for_the_playlist_and_the_pieces() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let forbidden = || {
        let mut f = MockFile::new(Vec::new());
        f.forbids = vec!["user-agent".into()];
        f
    };
    let path = "/exp=1700000000~acl=%2Fv%2F%2A~hmac=0a1b";
    s.put(&format!("{path}/list/playlist.m3u8"), forbidden());
    s.put(&format!("{path}/pieces/playlist.m3u8"), MockFile::new(b"#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4,\na.ts\n#EXT-X-ENDLIST\n".to_vec()));
    s.put(&format!("{path}/pieces/a.ts"), forbidden());
    s.put("/plain/playlist.m3u8", forbidden());
    let dir = folder("expired");
    let m = common::unsorted(&dir);
    let failure = |path: &str| {
        let id = add(&m, s.url(path), &dir);
        wait_for(&m, id, "failed", |s| matches!(s, Status::Failed(_)));
        let Status::Failed(reason) = status(&m, id) else { unreachable!() };
        reason
    };
    for what in ["list", "pieces"] {
        let reason = failure(&format!("{path}/{what}/playlist.m3u8"));
        assert!(reason.contains("403 Forbidden") && reason.contains("The stream's link expired at"), "{what}: {reason}");
    }
    assert_eq!(failure("/plain/playlist.m3u8"), "403 Forbidden", "a link that gives no time gets the bare status");
    assert!(m.quit(Duration::from_secs(5)));
}

/// A master playlist over two fixtures: 1080p (the HEVC stream) and 360p (the H.264 one).
fn serve_master(s: &MockServer) {
    serve(s, "h264-ts", None);
    serve(s, "hevc-ts", None);
    s.put("/show/master.m3u8", MockFile::new(
        b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=5000000,RESOLUTION=1920x1080\n/hevc-ts/index.m3u8\n\
          #EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360\n/h264-ts/index.m3u8\n".to_vec(),
    ));
}

#[test]
fn a_stream_downloads_the_quality_chosen_for_it_or_in_settings() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve_master(&s);
    let dir = folder("quality");
    let m = common::unsorted(&dir);
    // Chosen for it (the extension's picker): the 360p version.
    let chosen = hd_core::media::StreamChoice { quality: Some(480), ..Default::default() };
    let id = m.add(NewDownload { url: s.url("/show/master.m3u8"), folder: dir.join("files"), name: Some("chosen.mp4".into()), connections: 4,
                                 start: true, stream: true, choice: Some(chosen), ..NewDownload::default() });
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    assert_eq!(std::fs::read(dir.join("files/chosen.mp4")).unwrap(), joined_directly("h264-ts", &dir), "the 360p version");

    // Settings' quality (S13), fixed when the download is added: changing it afterwards doesn't change the download.
    let mut settings = m.settings();
    settings.stream_quality = Some(360);
    m.set_settings(settings.clone());
    let id = m.add(NewDownload { url: s.url("/show/master.m3u8"), folder: dir.join("files"), name: Some("settings.mp4".into()), connections: 4,
                                 start: false, stream: true, ..NewDownload::default() });
    settings.stream_quality = None;
    m.set_settings(settings);
    m.resume(&[id]);
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    assert_eq!(std::fs::read(dir.join("files/settings.mp4")).unwrap(), joined_directly("h264-ts", &dir), "Settings' 360p at the time it was added");
    assert!(m.quit(Duration::from_secs(5)));
}

/// The sound alone, as the joiner makes it from the playlist's own pieces (`<prefix>s0.ts`…).
fn sound_directly(name: &str, prefix: &str, dir: &Path) -> Vec<u8> {
    let base = fixtures().join(name);
    let mut j = Joiner::new(&dir.join("direct-sound-spool")).unwrap();
    j.sound_only();
    let source = j.source();
    let mut n = 0;
    while base.join(format!("{prefix}s{n}.ts")).exists() {
        j.piece(source, &std::fs::read(base.join(format!("{prefix}s{n}.ts"))).unwrap(), false).unwrap();
        n += 1;
    }
    let out = dir.join("direct-sound");
    j.finish(&out).unwrap();
    std::fs::read(out).unwrap()
}

#[test]
fn sound_only_downloads_just_the_sound_track() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    // The picture's playlist is there but none of its pieces: fetching one would fail the download.
    for entry in std::fs::read_dir(fixtures().join("split")).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().to_string();
        if !file.starts_with("0_") {
            s.put(&format!("/split/{file}"), MockFile::new(std::fs::read(&path).unwrap()));
        }
    }
    serve(&s, "mp3-ts", None);
    let dir = folder("sound-only");
    let m = common::unsorted(&dir);
    let sound_only = Some(hd_core::media::StreamChoice { sound_only: true, ..Default::default() });

    // A separate sound track: only its pieces, saved as .aac under the stream's name.
    let id = m.add(NewDownload { url: s.url("/split/master.m3u8"), folder: dir.join("files"), connections: 4, start: true,
                                 choice: sound_only.clone(), ..NewDownload::default() });
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!(row.name, "split.aac");
    assert_eq!(std::fs::read(dir.join("files/split.aac")).unwrap(), sound_directly("split", "1_", &dir));

    // MP3 sound in the video's own pieces: its frames as an .mp3 file, whatever name it was added under.
    let id = m.add(NewDownload { url: s.url("/mp3-ts/index.m3u8"), folder: dir.join("files"), name: Some("song.mp4".into()),
                                 connections: 4, start: true, choice: sound_only, ..NewDownload::default() });
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!(row.path.as_deref(), Some(dir.join("files/song.mp3").as_path()));
    assert_eq!(row.name, "song.mp3");
    assert_eq!(std::fs::read(dir.join("files/song.mp3")).unwrap(), sound_directly("mp3-ts", "", &dir));
    assert!(!dir.join("files/song.m4a").exists() && !dir.join("files/song.aac").exists());
    assert!(m.quit(Duration::from_secs(5)));
}

/// Audio only on a stream that offers its sound as AAC and as Dolby AC-3 at a higher rate, as Apple's bipbop example
/// does: the stereo AAC, saved as `.aac`, never the Dolby track in MP4.
#[test]
fn sound_only_takes_the_aac_sound_over_dolby() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    for entry in std::fs::read_dir(fixtures().join("split")).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().to_string();
        if !file.starts_with("0_") {
            s.put(&format!("/split/{file}"), MockFile::new(std::fs::read(&path).unwrap()));
        }
    }
    serve(&s, "ac3-fmp4", None);
    s.put("/split/dolby.m3u8", MockFile::new(
        b"#EXTM3U\n#EXT-X-VERSION:7\n\
          #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aac\",NAME=\"Stereo\",DEFAULT=YES,LANGUAGE=\"en\",CHANNELS=\"2\",URI=\"1.m3u8\"\n\
          #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"ac3\",NAME=\"Surround\",DEFAULT=YES,LANGUAGE=\"en\",CHANNELS=\"6\",URI=\"/ac3-fmp4/index.m3u8\"\n\
          #EXT-X-STREAM-INF:BANDWIDTH=900000,RESOLUTION=160x90,CODECS=\"avc1.64000b,ac-3\",AUDIO=\"ac3\"\n0.m3u8\n\
          #EXT-X-STREAM-INF:BANDWIDTH=103024,RESOLUTION=160x90,CODECS=\"avc1.64000b,mp4a.40.2\",AUDIO=\"aac\"\n0.m3u8\n"
            .to_vec(),
    ));
    let dir = folder("sound-only-aac-over-dolby");
    let m = common::unsorted(&dir);
    let choice = Some(hd_core::media::StreamChoice { sound_only: true, ..Default::default() });
    let id = m.add(NewDownload { url: s.url("/split/dolby.m3u8"), folder: dir.join("files"), name: Some("TEST bipbop.mp4".into()),
                                 connections: 4, start: true, choice, ..NewDownload::default() });
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!(row.name, "TEST bipbop.aac");
    assert_eq!(std::fs::read(dir.join("files/TEST bipbop.aac")).unwrap(), sound_directly("split", "1_", &dir));
    assert!(!dir.join("files/TEST bipbop.m4a").exists());
    assert!(m.quit(Duration::from_secs(5)));
}

/// Dolby sound can't be kept on its own here: Audio only on a stream whose only sound is AC-3 (in MP4 segments) fails
/// saying so, and leaves no file.
#[test]
fn sound_only_refuses_dolby_sound() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "ac3-fmp4", None);
    let dir = folder("sound-only-dolby");
    let m = common::unsorted(&dir);
    let choice = Some(hd_core::media::StreamChoice { sound_only: true, ..Default::default() });
    let id = m.add(NewDownload { url: s.url("/ac3-fmp4/index.m3u8"), folder: dir.join("files"), name: Some("TEST dolby.mp4".into()),
                                 connections: 4, start: true, choice, ..NewDownload::default() });
    wait_for(&m, id, "failed", |s| matches!(s, Status::Failed(_)));
    let Status::Failed(reason) = status(&m, id) else { unreachable!() };
    assert!(reason.contains("Dolby (AC-3)"), "{reason}");
    for name in ["TEST dolby.m4a", "TEST dolby.aac", "TEST dolby.mp4"] {
        assert!(!dir.join("files").join(name).exists(), "{name}");
    }
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn mp3_chosen_converts_aac_sound_and_keeps_mp3_sound_as_it_came() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "h264-ts", None);
    serve(&s, "mp3-ts", None);
    let dir = folder("mp3-chosen");
    let m = common::unsorted(&dir);
    let mp3 = Some(hd_core::media::StreamChoice { sound_only: true, mp3: true, ..Default::default() });

    // AAC sound (§15.9): named .mp3 from the start, and an MP3 once it's finished; no .m4a left beside it.
    let id = m.add(NewDownload { url: s.url("/h264-ts/index.m3u8"), folder: dir.join("files"), name: Some("Tone.mp4".into()),
                                 connections: 4, start: true, choice: mp3.clone(), ..NewDownload::default() });
    assert_eq!(m.rows().into_iter().find(|r| r.id == id).unwrap().name, "Tone.mp3", "named as it will be saved");
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!(row.path.as_deref(), Some(dir.join("files/Tone.mp3").as_path()));
    assert!(hd_core::media::mp3::is_mp3(&dir.join("files/Tone.mp3")));
    assert_eq!(row.size, Some(std::fs::metadata(dir.join("files/Tone.mp3")).unwrap().len()), "the MP3's own size");
    let names: Vec<_> = std::fs::read_dir(dir.join("files")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert_eq!(names, ["Tone.mp3"]);

    // MP3 sound: kept as the stream had it, not re-encoded.
    let id = m.add(NewDownload { url: s.url("/mp3-ts/index.m3u8"), folder: dir.join("files"), name: Some("song.mp4".into()),
                                 connections: 4, start: true, choice: mp3, ..NewDownload::default() });
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    assert_eq!(std::fs::read(dir.join("files/song.mp3")).unwrap(), sound_directly("mp3-ts", "", &dir));
    assert!(m.quit(Duration::from_secs(5)));
}

/// Quitting while a stream's sound is being made an MP3 (bugs.md, "Quitting while a stream is converted to MP3"):
/// nothing but an MP3 is ever under its `.mp3` name, its pieces stay, and the next launch finishes it under that
/// same name, not beside a leftover as "(2)".
#[test]
fn quitting_while_a_stream_becomes_an_mp3_keeps_its_pieces_and_the_next_launch_finishes_it() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    // A long sound (the test stream over and over), so making its MP3 takes a while.
    let base = fixtures().join("h264-ts");
    let count = (0..).take_while(|n| base.join(format!("s{n}.ts")).exists()).count();
    let mut list = String::from("#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-PLAYLIST-TYPE:VOD\n");
    for round in 0..100 {
        if round > 0 {
            list.push_str("#EXT-X-DISCONTINUITY\n");
        }
        for n in 0..count {
            list.push_str(&format!("#EXTINF:2.000000,\nr{round}-s{n}.ts\n"));
            s.put(&format!("/long/r{round}-s{n}.ts"), MockFile::new(std::fs::read(base.join(format!("s{n}.ts"))).unwrap()));
        }
    }
    list.push_str("#EXT-X-ENDLIST\n");
    s.put("/long/index.m3u8", MockFile::new(list.into_bytes()));
    let dir = folder("mp3-quit");
    let files = dir.join("files");
    let (mp3, parts) = (files.join("TEST quit.mp3"), files.join("TEST quit.mp3.hdparts"));
    let m = common::unsorted(&dir);
    let choice = Some(hd_core::media::StreamChoice { sound_only: true, mp3: true, ..Default::default() });
    let id = m.add(NewDownload { url: s.url("/long/index.m3u8"), folder: files.clone(), name: Some("TEST quit.mp4".into()),
                                 connections: 4, start: true, choice, ..NewDownload::default() });
    // Joined and being converted: its sound is under its name, or the pieces are gone, or the encoder's unfinished
    // MP3 is in the pieces folder.
    let converting = || {
        mp3.exists() || !parts.exists() || std::fs::read_dir(&parts).is_ok_and(|e| e.flatten().any(|e| e.file_name().to_string_lossy().ends_with(".mp3.hdpart")))
    };
    let until = Instant::now() + Duration::from_secs(60);
    while pieces_in(&parts) == 0 {
        assert!(Instant::now() < until, "no pieces fetched: {:?}", status(&m, id));
        std::thread::sleep(Duration::from_millis(1));
    }
    while !converting() {
        assert!(Instant::now() < until && status(&m, id) != Status::Finished, "never seen converting: {:?}", status(&m, id));
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!mp3.exists() || hd_core::media::mp3::is_mp3(&mp3), "the unconverted sound is under the .mp3 name");
    assert!(pieces_in(&parts) > 0, "the pieces are kept until the MP3 is made");

    // Quit mid-conversion: it stops at once, and leaves the pieces and nothing under the name.
    assert!(m.quit(Duration::from_secs(5)));
    assert!(!mp3.exists(), "nothing under the .mp3 name after quitting");
    assert!(pieces_in(&parts) > 0, "the pieces stay for the next launch");
    drop(m);

    // The next launch finishes it, under its own name.
    let m = common::unsorted(&dir);
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    assert_eq!(m.rows().into_iter().find(|r| r.id == id).unwrap().path.as_deref(), Some(mp3.as_path()));
    assert!(hd_core::media::mp3::is_mp3(&mp3));
    let names: Vec<_> = std::fs::read_dir(&files).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert_eq!(names, ["TEST quit.mp3"], "one MP3, its pieces gone");
    assert!(m.quit(Duration::from_secs(5)));
}

/// The language of each subtitle track (`sbtl` handler) in an MP4, as ffprobe would list them.
fn subtitle_languages(mp4: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = mp4[at..].windows(4).position(|w| w == b"sbtl").map(|i| i + at) {
        // mdhd comes before hdlr in mdia: its language is the 2 bytes after the version-1 duration.
        let mdhd = mp4[..i].windows(4).rposition(|w| w == b"mdhd").unwrap();
        let packed = u16::from_be_bytes([mp4[mdhd + 4 + 4 + 28], mp4[mdhd + 4 + 4 + 29]]);
        out.push((0..3).rev().map(|k| (((packed >> (5 * k)) & 0x1f) as u8 + 0x60) as char).collect());
        at = i + 4;
    }
    out
}

#[test]
fn a_stream_keeps_the_subtitles_chosen_for_it() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "split", None);
    serve(&s, "subs", None);
    let dir = folder("subtitles");
    let m = common::unsorted(&dir);
    let add = |name: &str, subtitles: &[&str]| {
        let choice = hd_core::media::StreamChoice { subtitles: subtitles.iter().map(|l| l.to_string()).collect(), ..Default::default() };
        let id = m.add(NewDownload { url: s.url("/subs/master.m3u8"), folder: dir.join("files"), name: Some(name.into()), connections: 4,
                                     start: true, stream: true, choice: Some(choice), ..NewDownload::default() });
        wait_for(&m, id, "finished", |s| *s == Status::Finished);
        std::fs::read(dir.join("files").join(name)).unwrap()
    };
    assert_eq!(subtitle_languages(&add("none.mp4", &[])), Vec::<String>::new(), "S15's default: none");
    assert_eq!(subtitle_languages(&add("en.mp4", &["en"])), ["eng"]);
    assert_eq!(subtitle_languages(&add("all.mp4", &["*"])), ["eng", "deu"], "all, forced ones left out");
    assert!(m.quit(Duration::from_secs(5)));
}

/// A section of a long video (dunkelherzmann, 2026-11-11): only the pieces that cover it are downloaded and joined, and the
/// file is named after the part it holds.
#[test]
fn a_section_downloads_only_the_pieces_that_cover_it() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "h264-ts", None);
    let dir = folder("section");
    let m = common::unsorted(&dir);
    // Pieces of 2 s each: 0:02–0:04 is the second one alone.
    let choice = hd_core::media::StreamChoice { section: Some((2, 4)), ..Default::default() };
    let id = m.add(NewDownload { url: s.url("/h264-ts/index.m3u8"), folder: dir.join("files"), connections: 4, start: true, choice: Some(choice), ..NewDownload::default() });
    assert_eq!(m.rows().into_iter().find(|r| r.id == id).unwrap().name, "h264-ts (0m02s–0m04s).mp4");
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    assert_eq!((s.stats("/h264-ts/s0.ts").requests, s.stats("/h264-ts/s1.ts").requests, s.stats("/h264-ts/s2.ts").requests), (0, 1, 0), "only the piece that covers the section");
    // The same file as joining that one piece directly.
    let mut j = Joiner::new(&dir.join("direct-spool")).unwrap();
    let source = j.source();
    j.piece(source, &std::fs::read(fixtures().join("h264-ts/s1.ts")).unwrap(), false).unwrap();
    j.finish(&dir.join("direct.mp4")).unwrap();
    assert_eq!(std::fs::read(dir.join("files/h264-ts (0m02s–0m04s).mp4")).unwrap(), std::fs::read(dir.join("direct.mp4")).unwrap());
    // A section past the end says how long the stream is.
    let late = hd_core::media::StreamChoice { section: Some((60, 70)), ..Default::default() };
    let id = m.add(NewDownload { url: s.url("/h264-ts/index.m3u8"), folder: dir.join("files"), connections: 4, start: true, choice: Some(late), ..NewDownload::default() });
    wait_for(&m, id, "failed", |s| matches!(s, Status::Failed(r) if r.contains("after the stream ends (0m06s long)")));
    assert!(m.quit(Duration::from_secs(5)));
}

/// A stream with a mirror (dunkelherzmann, 2026-11-11: a working mirror didn't help a failed stream): when the link's
/// playlist fails, the mirror's stream is downloaded instead, and the mirror becomes the download's link.
#[test]
fn a_stream_whose_link_fails_comes_from_its_mirror() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let good = rt.block_on(MockServer::start()).unwrap();
    let bad = rt.block_on(MockServer::start()).unwrap();
    serve(&good, "h264-ts", None);
    // The link's server refuses every piece (403), as a guarded stream does.
    serve(&bad, "h264-ts", None);
    for piece in ["s0.ts", "s1.ts", "s2.ts"] {
        bad.update(&format!("/h264-ts/{piece}"), |f| f.requires = vec![("authorization".into(), "Basic nobody".into())]);
    }
    let dir = folder("stream-mirror");
    let m = common::unsorted(&dir);
    let (link, mirror) = (bad.url("/h264-ts/index.m3u8"), good.url("/h264-ts/index.m3u8"));
    let id = m.add(NewDownload { url: link.clone(), mirrors: vec![mirror.clone()], folder: dir.join("files"), connections: 4, start: true, stream: true, ..NewDownload::default() });
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    assert_eq!(std::fs::read(dir.join("files/h264-ts.mp4")).unwrap(), joined_directly("h264-ts", &dir));
    let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!(row.url, mirror, "the mirror that served it is the link now");
    // Make Main Link works for a stream too.
    assert!(m.make_main(id, &link));
    assert_eq!(m.rows().into_iter().find(|r| r.id == id).unwrap().url, link);
    assert!(m.quit(Duration::from_secs(5)));
}

/// A stream is never joined over a file already there, whether it has the name asked for in its format (MKV, from a
/// name ending `.mp4`) or the one the sound turns out to need (MP3 sound saved alone: `.m4a` becomes `.mp3`).
#[test]
fn a_stream_never_replaces_a_file_under_the_name_it_ends_up_with() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "h264-ts", None);
    serve(&s, "mp3-fmp4", None);
    let dir = folder("names");
    let files = dir.join("files");
    for name in ["Rain.mkv", "Tone.mp3"] {
        std::fs::write(files.join(name), b"an earlier file").unwrap();
    }
    let m = common::unsorted(&dir);
    let add = |url: &str, name: &str, choice: hd_core::media::StreamChoice| {
        m.add(NewDownload { url: s.url(url), folder: files.clone(), name: Some(name.into()), connections: 4, start: true,
                            choice: Some(choice), ..NewDownload::default() })
    };
    let mkv = || hd_core::media::StreamChoice { mkv: true, ..Default::default() };
    let sound = hd_core::media::StreamChoice { sound_only: true, ..Default::default() };
    let rain = add("/h264-ts/index.m3u8", "Rain.mp4", mkv());
    let tone = add("/mp3-fmp4/index.m3u8", "Tone.mp4", sound);
    wait_for(&m, rain, "finished", |s| *s == Status::Finished);
    wait_for(&m, tone, "finished", |s| *s == Status::Finished);
    for name in ["Rain.mkv", "Tone.mp3"] {
        assert_eq!(std::fs::read(files.join(name)).unwrap(), b"an earlier file", "{name} is left alone");
    }
    let row = |id| m.rows().into_iter().find(|r| r.id == id).unwrap().name;
    assert_eq!(row(rain), "Rain 2.mkv");
    assert_eq!(row(tone), "Tone (2).mp3");
    assert!(files.join("Rain 2.mkv").exists() && files.join("Tone (2).mp3").exists());
    assert!(m.quit(Duration::from_secs(5)));
}

/// Two streams added under one name at once get a file and a folder of pieces each.
#[test]
fn two_streams_under_one_name_at_once_make_two_files() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "h264-ts", Some(40_000));
    serve(&s, "mp3-ts", Some(40_000));
    let dir = folder("twins");
    let m = common::unsorted(&dir);
    let add = |url: &str| {
        m.add(NewDownload { url: s.url(url), folder: dir.join("files"), name: Some("Show.mp4".into()), connections: 4, start: true,
                            choice: Some(hd_core::media::StreamChoice { mkv: true, ..Default::default() }), ..NewDownload::default() })
    };
    let (a, b) = (add("/h264-ts/index.m3u8"), add("/mp3-ts/index.m3u8"));
    wait_for(&m, a, "finished", |s| *s == Status::Finished);
    wait_for(&m, b, "finished", |s| *s == Status::Finished);
    assert!(dir.join("files/Show.mkv").exists() && dir.join("files/Show 2.mkv").exists());
    assert!(m.quit(Duration::from_secs(5)));
}

/// The same for a stream: its engine keeps a pause that came before it began.
#[tokio::test(flavor = "multi_thread")]
async fn a_stream_paused_before_it_begins_doesnt_run() {
    let s = MockServer::start().await.unwrap();
    serve(&s, "h264-ts", None);
    let dir = folder("paused-before");
    let control = hd_core::transfer::control();
    control.pause();
    let req = hd_core::media::download::StreamRequest { url: s.url("/h264-ts/index.m3u8"), mirrors: Vec::new(), folder: dir.join("files"),
        name: "early.mp4".into(), connections: 1, retries: 1, limits: Vec::new(), vault: Default::default(), choice: Default::default(), dress: None, proxy: Default::default() };
    let outcome = hd_core::media::download::download(&hd_core::http::client(), req, hd_core::transfer::Progress::new(), control).await;
    assert_eq!(outcome, hd_core::transfer::Outcome::Paused);
    assert_eq!(s.stats("/h264-ts/index.m3u8").requests, 0);
}

/// Paused before its engine began, a partly fetched stream lists the pieces it keeps, not 0 bytes.
#[tokio::test(flavor = "multi_thread")]
async fn a_stream_paused_before_it_begins_counts_the_pieces_it_keeps() {
    let s = MockServer::start().await.unwrap();
    serve(&s, "h264-ts", None);
    let dir = folder("paused-before-kept");
    let parts = dir.join("files/kept.mp4.hdparts");
    std::fs::create_dir_all(&parts).unwrap();
    std::fs::write(parts.join("0-0.ts"), vec![0u8; 1000]).unwrap();
    std::fs::write(parts.join("0-1.ts"), vec![0u8; 500]).unwrap();
    // A piece still coming in, the joiner's spool and the tracks' note aren't pieces.
    std::fs::write(parts.join("0-2.ts.tmp"), vec![0u8; 300]).unwrap();
    std::fs::write(parts.join("spool"), vec![0u8; 70]).unwrap();
    std::fs::write(parts.join("tracks"), "1").unwrap();
    let control = hd_core::transfer::control();
    control.pause();
    let req = hd_core::media::download::StreamRequest { url: s.url("/h264-ts/index.m3u8"), mirrors: Vec::new(), folder: dir.join("files"),
        name: "kept.mp4".into(), connections: 1, retries: 1, limits: Vec::new(), vault: Default::default(), choice: Default::default(), dress: None, proxy: Default::default() };
    let progress = hd_core::transfer::Progress::new();
    let outcome = hd_core::media::download::download(&hd_core::http::client(), req, progress.clone(), control).await;
    assert_eq!(outcome, hd_core::transfer::Outcome::Paused);
    assert_eq!(progress.downloaded.load(std::sync::atomic::Ordering::SeqCst), 1500, "the two pieces kept");
    assert_eq!(s.stats("/h264-ts/index.m3u8").requests, 0);
}

/// A restarted stream still holds its name until it's joined again.
#[test]
fn a_restarted_streams_name_is_still_its_own() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "h264-ts", Some(20_000));
    let dir = folder("restarted");
    let m = common::unsorted(&dir);
    let add = || {
        m.add(NewDownload { url: s.url("/h264-ts/index.m3u8"), folder: dir.join("files"), name: Some("Show.mp4".into()), connections: 1, start: true,
                            choice: Some(hd_core::media::StreamChoice { mkv: true, ..Default::default() }), ..NewDownload::default() })
    };
    let first = add();
    wait_for(&m, first, "running", |s| s.is_running());
    m.pause(&[first]);
    wait_for(&m, first, "paused", |s| *s == Status::Paused);
    m.restart(&[first]);
    let second = add();
    let name = |id| m.rows().into_iter().find(|r| r.id == id).unwrap().name;
    assert_eq!(name(second), "Show 2.mkv");
    // However it's spelled.
    let third = m.add(NewDownload { url: s.url("/h264-ts/index.m3u8"), folder: dir.join("files"), name: Some("SHOW.mp4".into()), connections: 1,
                                    choice: Some(hd_core::media::StreamChoice { mkv: true, ..Default::default() }), ..NewDownload::default() });
    assert_eq!(name(third), "SHOW 3.mkv");
    assert!(m.quit(Duration::from_secs(5)));
}

/// Only a stream takes its number as it's added: a whole file keeps the name it was asked under, for the download
/// itself to settle.
#[test]
fn a_whole_file_added_under_a_name_in_use_keeps_it_until_it_downloads() {
    let dir = folder("whole-name");
    std::fs::write(dir.join("files/f.bin"), b"an earlier file").unwrap();
    let m = common::unsorted(&dir);
    let id = m.add(NewDownload { url: "http://127.0.0.1:9/f.bin".into(), folder: dir.join("files"), name: Some("f.bin".into()), start: false,
                                 ..NewDownload::default() });
    assert_eq!(m.rows().into_iter().find(|r| r.id == id).unwrap().name, "f.bin");
    assert!(m.quit(Duration::from_secs(5)));
}

/// Names differing only in case are one name on the Mac's and Windows' disks: the second gets a number (on every
/// system), also against a numbered name and in a folder spelled differently, so no two streams share a folder of
/// pieces.
#[test]
fn streams_whose_names_differ_only_in_case_get_names_of_their_own() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "h264-ts", Some(40_000));
    serve(&s, "mp3-ts", Some(40_000));
    let dir = folder("case-twins");
    let m = common::unsorted(&dir);
    let add = |url: &str, folder: &str, name: &str, start: bool| {
        m.add(NewDownload { url: s.url(url), folder: dir.join(folder), name: Some(name.into()), connections: 4, start,
                            choice: Some(hd_core::media::StreamChoice { mkv: true, ..Default::default() }), ..NewDownload::default() })
    };
    let name = |id| m.rows().into_iter().find(|r| r.id == id).unwrap().name;
    let a = add("/h264-ts/index.m3u8", "files", "Show.mp4", true);
    let b = add("/mp3-ts/index.m3u8", "files", "show.mp4", true);
    assert_eq!((name(a), name(b)), ("Show.mkv".to_string(), "show 2.mkv".to_string()));
    wait_for(&m, a, "finished", |s| *s == Status::Finished);
    wait_for(&m, b, "finished", |s| *s == Status::Finished);
    assert!(dir.join("files/Show.mkv").exists() && dir.join("files/show 2.mkv").exists());

    // Not started, so only the list holds these names.
    add("/h264-ts/index.m3u8", "files", "Été 2.mp4", false);
    add("/h264-ts/index.m3u8", "files", "Été.mp4", false);
    assert_eq!(name(add("/h264-ts/index.m3u8", "files", "ÉTÉ.mp4", false)), "ÉTÉ 3.mkv", "a numbered name is held too");
    assert_eq!(name(add("/h264-ts/index.m3u8", "FILES", "été.mp4", false)), "été 4.mkv", "the same folder spelled otherwise");
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn lifting_a_stream_s_speed_limit_wakes_its_pieces() {
    // About 100 KB of pieces at 1 KB/s would take well over a minute; lifting the limit a second in must not leave
    // the pieces sleeping out waits worked out at the old rate (bugs.d/mdm-fixes.md, fix 9).
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    serve(&s, "h264-ts", None);
    let dir = folder("limit-lifted");
    let m = common::unsorted(&dir);
    let id = m.add(NewDownload { url: s.url("/h264-ts/index.m3u8"), folder: dir.join("files"), connections: 4, start: false, ..NewDownload::default() });
    m.set_speed_limit(id, Some(1000));
    m.resume(&[id]);
    std::thread::sleep(Duration::from_secs(1));
    assert_ne!(status(&m, id), Status::Finished, "the limit held at first");
    let lifted = Instant::now();
    m.set_speed_limit(id, None);
    wait_for(&m, id, "finished", |s| *s == Status::Finished);
    assert!(lifted.elapsed() < Duration::from_secs(10), "took {:?} after the limit was lifted", lifted.elapsed());
    assert!(m.quit(Duration::from_secs(5)));
}
