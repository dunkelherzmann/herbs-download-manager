//! hdm's scan and add run pages out of sight as Add Links does (SPECIFICATION.md §15), through the player the app lends
//! the core at launch (`scan::lend_player`), and a page whose only stream is protected (DRM) says so. The app's real
//! player is a web engine; here a stand-in answers as it would, for pages served by hd-mock.

mod common;

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use hd_core::control::{Request, send, serve};
use hd_core::manager::Manager;
use hd_core::media::scan::{Player, lend_player};
use hd_mock::{MockFile, MockServer};

/// hd-mock and its address, for the stand-in player (a plain `fn` can't hold them).
static SERVER: OnceLock<MockServer> = OnceLock::new();
static BASE: OnceLock<String> = OnceLock::new();
/// How many times a page was run in the player.
static RUNS: AtomicUsize = AtomicUsize::new(0);

const VIDEO: &str = "https://www.youtube.com/watch?v=TESTvideo01";

/// The page's player: `/player` and `/clear` fetch a stream whose address names no type; `/flip` fetches a text file,
/// and its page drops its protected stream meanwhile; nothing else plays anything.
fn played(url: &str) -> Vec<String> {
    RUNS.fetch_add(1, Ordering::SeqCst);
    let base = BASE.get().unwrap();
    let line = |to: &str| vec![serde_json::json!({"url": format!("{base}{to}"), "mime": "", "frame": url}).to_string()];
    if url.ends_with("/player") || url.ends_with("/clear") {
        line("/m3u8/77")
    } else if url.ends_with("/flip") {
        SERVER.get().unwrap().change("/flip", b"<title>Flip</title><p>nothing now".to_vec());
        line("/notes.txt")
    } else {
        Vec::new()
    }
}

/// YouTube's page, as the bridge describes its video.
fn describe(url: &str) -> Option<String> {
    (url == VIDEO).then(|| {
        serde_json::json!({"hdm": "video", "video": {"id": "TESTvideo01", "title": "TEST reel", "live": false,
            "qualities": [{"lines": 720, "size": 3_000_000}], "sound": 500_000}})
        .to_string()
    })
}

fn typed(data: &[u8], kind: &str) -> MockFile {
    let mut f = MockFile::new(data.to_vec());
    f.headers = vec![format!("Content-Type: {kind}")];
    f
}

const PROTECTED: &str = r#"<?xml version="1.0"?><MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT10S"><Period><AdaptationSet mimeType="video/mp4"><ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"/><Representation id="v" bandwidth="1000" width="640" height="360"><SegmentTemplate media="v$Number$.m4s" initialization="v-init.mp4" duration="2" startNumber="1"/></Representation></AdaptationSet></Period></MPD>"#;

/// One track protected, one clear.
const PARTIAL: &str = r#"<?xml version="1.0"?><MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT10S"><Period><AdaptationSet mimeType="video/mp4"><ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"/><Representation id="v" bandwidth="1000" width="640" height="360"><SegmentTemplate media="v$Number$.m4s" initialization="v-init.mp4" duration="2" startNumber="1"/></Representation></AdaptationSet><AdaptationSet mimeType="audio/mp4"><Representation id="a" bandwidth="128" ><SegmentTemplate media="a$Number$.m4s" initialization="a-init.mp4" duration="2" startNumber="1"/></Representation></AdaptationSet></Period></MPD>"#;

const FAIRPLAY: &str = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://drm\",KEYFORMAT=\"com.apple.streamingkeydelivery\"\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:6.0,\n0.m4s\n#EXT-X-ENDLIST\n";

#[test]
fn hdm_runs_a_pages_player_and_a_youtube_link_is_its_video() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    assert!(SERVER.set(rt.block_on(MockServer::start()).unwrap()).is_ok());
    let s = SERVER.get().unwrap();
    BASE.set(s.url("").trim_end_matches('/').to_string()).unwrap();
    lend_player(Player { played, describe });
    let split = hd_core::test_crate_dir().join("tests/media/split");
    s.put("/m3u8/77", typed(&std::fs::read(split.join("0.m3u8")).unwrap(), "application/vnd.apple.mpegurl"));
    s.put("/player", typed(b"<title>Trip</title><div id=player></div><img src=/thumb.jpg>", "text/html"));
    s.put("/drm", typed(b"<title>Locked</title><video data-src=/locked.mpd></video>", "text/html"));
    s.put("/locked.mpd", typed(PROTECTED.as_bytes(), "application/dash+xml"));
    let dir = common::Scratch::new("scan-player");
    let m = Manager::open(&dir).unwrap();
    serve(&m, dir.join("files")).unwrap();
    let scan = |url: &str| send(&dir, &Request { command: "scan".into(), urls: vec![url.into()], ..Default::default() }).unwrap();

    // A page whose text names no media: its player is run, and the stream it fetched is listed.
    let page = scan(&s.url("/player"));
    let found = page.found.unwrap_or_default();
    assert_eq!(found.iter().map(|f| (f.kind.as_str(), f.url.as_str())).collect::<Vec<_>>(), [("Video stream", s.url("/m3u8/77").as_str())], "{:?}", page.error);
    assert_eq!(found[0].name, "Trip.mp4");

    // A YouTube link is its video, not its watch page, in hdm scan and in hdm add.
    let video = scan(VIDEO);
    let found = video.found.unwrap_or_default();
    assert_eq!(found.len(), 1, "{:?}", video.error);
    assert!(found[0].stream && found[0].url.starts_with("hdm-feed:") && found[0].name == "TEST reel.mp4", "{:?}", found[0]);
    assert_eq!(found[0].size, Some(3_500_000));
    let (add, _) = hd_core::cli::parse(&["add".into(), VIDEO.into(), "--queue".into()]).unwrap();
    let added = send(&dir, &add).unwrap();
    assert!(added.ok, "{:?}", added.error);
    let rows = m.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "TEST reel.mp4", "never watch.html");
    assert!(rows[0].url.starts_with("hdm-feed:"), "{}", rows[0].url);

    // A page whose only stream is protected says so, in hdm and in Add Links' scan; and so does a link to it.
    let drm = scan(&s.url("/drm"));
    assert_eq!(drm.error.as_deref(), Some(hd_core::language::text("media.drm").as_str()), "{:?}", drm.found);
    // Beside a file that can be saved, the protected stream is just left out.
    s.put("/clip.mp4", typed(&[7u8; 120_000], "video/mp4"));
    s.put("/mixed", typed(b"<title>Mixed</title><video data-src=/locked.mpd></video><a href=/clip.mp4>clip</a>", "text/html"));
    let mixed = scan(&s.url("/mixed"));
    assert_eq!(mixed.found.unwrap_or_default().iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["clip.mp4"], "{:?}", mixed.error);
    let direct = m.scan_page(&s.url("/drm")).unwrap();
    assert!(direct.found.is_empty() && direct.protected, "{direct:?}");
    assert_eq!(m.scan_page(&s.url("/locked.mpd")), Err(hd_core::language::text("media.drm")));
    // A master playlist whose qualities are FairPlay's (Vimeo's to WebKit): protected too, though the master names no key.
    s.put("/fp/master.m3u8", typed(b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=3000000,RESOLUTION=1280x720\nv.m3u8\n", "application/vnd.apple.mpegurl"));
    s.put("/fp/v.m3u8", typed(FAIRPLAY.as_bytes(), "application/vnd.apple.mpegurl"));
    s.put("/fairplay", typed(b"<title>Locked too</title><video src=/fp/master.m3u8></video>", "text/html"));
    let fairplay = m.scan_page(&s.url("/fairplay")).unwrap();
    assert!(fairplay.found.is_empty() && fairplay.protected, "{fairplay:?}");
    // A page with nothing on it at all isn't called protected.
    s.put("/empty", typed(b"<title>Empty</title><p>nothing", "text/html"));
    assert!(!m.scan_page(&s.url("/empty")).unwrap().protected);
    // A manifest with one protected track beside a clear one is protected too.
    s.put("/partial.mpd", typed(PARTIAL.as_bytes(), "application/dash+xml"));
    assert_eq!(m.scan_page(&s.url("/partial.mpd")), Err(hd_core::language::text("media.drm")));
    // A link to something neither a file nor a stream has nothing, and isn't called protected.
    s.put("/notes.txt", typed(b"just some notes", "text/plain"));
    assert_eq!(m.scan_page(&s.url("/notes.txt")), Err(hd_core::language::text("media.scan.nothing")));
    // A link to a file is named as the server names it; one to a stream, by its address.
    s.put("/get", {
        let mut f = typed(&[7u8; 120_000], "video/mp4");
        f.headers.push("Content-Disposition: attachment; filename=\"holiday.mp4\"".into());
        f
    });
    let file = m.scan_page(&s.url("/get")).unwrap();
    assert_eq!(file.found.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["holiday.mp4"], "{file:?}");
    let stream = m.scan_page(&s.url("/m3u8/77")).unwrap();
    assert_eq!(stream.found.iter().map(|f| f.name.clone()).collect::<Vec<_>>(), [hd_core::media::download::stream_name(&s.url("/m3u8/77"))], "{stream:?}");

    // A page whose text already names a video isn't run in the player.
    s.put("/clear", typed(b"<title>Clear</title><a href=/clip.mp4>clip</a>", "text/html"));
    let runs = RUNS.load(Ordering::SeqCst);
    let clear = scan(&s.url("/clear"));
    assert_eq!(clear.found.unwrap_or_default().iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["clip.mp4"], "{:?}", clear.error);
    assert_eq!(RUNS.load(Ordering::SeqCst), runs, "the player ran");
    // A page from the browser (its resources handed over, no page) is never run again in the player.
    let given = send(&dir, &Request { command: "scan".into(), urls: vec![s.url("/player")], resources: vec![s.url("/thumb.jpg")], ..Default::default() }).unwrap();
    assert!(given.found.unwrap_or_default().iter().all(|f| !f.stream), "{:?}", given.error);
    assert_eq!(RUNS.load(Ordering::SeqCst), runs, "the player ran");
    // A page whose protected stream is gone by the time its player has run still says it was protected.
    s.put("/flip", typed(b"<title>Flip</title><video data-src=/locked.mpd></video>", "text/html"));
    let flip = scan(&s.url("/flip"));
    assert_eq!(RUNS.load(Ordering::SeqCst), runs + 1, "the player didn't run");
    assert_eq!(flip.error.as_deref(), Some(hd_core::language::text("media.drm").as_str()), "{:?}", flip.found);
    m.pause(&rows.iter().map(|r| r.id).collect::<Vec<_>>());
    assert!(m.quit(std::time::Duration::from_secs(5)));
}
