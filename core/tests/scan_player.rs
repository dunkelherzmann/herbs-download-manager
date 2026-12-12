//! hdm's scan and add run pages out of sight as Add Links does (SPECIFICATION.md §15), through the player the app lends
//! the core at launch (`scan::lend_player`), and a page whose only stream is protected (DRM) says so. The app's real
//! player is a web engine; here a stand-in answers as it would, for pages served by hd-mock.

mod common;

use std::sync::OnceLock;

use hd_core::control::{Request, send, serve};
use hd_core::manager::Manager;
use hd_core::media::scan::{Player, lend_player};
use hd_mock::{MockFile, MockServer};

/// hd-mock's address, for the stand-in player (a plain `fn` can't hold it).
static BASE: OnceLock<String> = OnceLock::new();

const VIDEO: &str = "https://www.youtube.com/watch?v=TESTvideo01";

/// The page's player: `/player` fetches a stream whose address names no type, and nothing else plays anything.
fn played(url: &str) -> Vec<String> {
    let base = BASE.get().unwrap();
    if url.ends_with("/player") {
        vec![serde_json::json!({"url": format!("{base}/m3u8/77"), "mime": "", "frame": url}).to_string()]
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

const FAIRPLAY: &str = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://drm\",KEYFORMAT=\"com.apple.streamingkeydelivery\"\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:6.0,\n0.m4s\n#EXT-X-ENDLIST\n";

#[test]
fn hdm_runs_a_pages_player_and_a_youtube_link_is_its_video() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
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
    m.pause(&rows.iter().map(|r| r.id).collect::<Vec<_>>());
    assert!(m.quit(std::time::Duration::from_secs(5)));
}
