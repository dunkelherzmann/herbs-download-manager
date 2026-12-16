//! A page that embeds a Vimeo player (SPECIFICATION.md §15): the player's settings name its stream once per CDN and
//! codec choice, and the scan lists it once, from the settings' default CDN in its widest codec choice.

mod common;

use hd_core::manager::Manager;
use hd_core::media::scan::Kind;
use hd_mock::{MockFile, MockServer};

#[test]
fn an_embedded_vimeo_players_stream_is_listed_once() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let typed = |data: Vec<u8>, kind: &str| {
        let mut f = MockFile::new(data);
        f.headers = vec![format!("Content-Type: {kind}")];
        f
    };
    let playlist = std::fs::read(hd_core::test_crate_dir().join("tests/media/split/0.m3u8")).unwrap();
    // The embed, and the same one under the address it names itself by, whose links are signed anew.
    for (path, signed, also) in [("/video/7", "one", "<script type=\"application/ld+json\">{\"embedUrl\":\"/video/7b\"}</script>"), ("/video/7b", "two", "")] {
        let mut cdns = serde_json::Map::new();
        for cdn in ["another", "main"] {
            for codecs in ["v", "avc", "av1"] {
                s.put(&format!("/{cdn}/{signed}/{codecs}/playlist.m3u8"), typed(playlist.clone(), "application/vnd.apple.mpegurl"));
            }
            let at = |codecs: &str| s.url(&format!("/{cdn}/{signed}/{codecs}/playlist.m3u8?locale=en&sf=fmp4"));
            cdns.insert(cdn.into(), serde_json::json!({"av1_url": at("av1"), "avc_url": at("avc"), "captions": at("v"), "origin": "gcs", "url": at("v")}));
        }
        let config = serde_json::json!({"request": {"files": {"hls": {"cdns": cdns, "default_cdn": "main"}}}, "video": {"id": 7, "title": "TEST"}});
        let embed = format!("<title>TEST on Vimeo</title>{also}<script>window.playerConfig = {}</script>", config.to_string().replace('&', "\\u0026"));
        s.put(path, typed(embed.into_bytes(), "text/html"));
    }
    s.put("/post", typed(b"<title>A post</title><iframe src=\"/video/7\"></iframe>".to_vec(), "text/html"));
    let dir = common::Scratch::new("vimeo-scan");
    let m = Manager::open(&dir).unwrap();
    let found = m.scan_page(&s.url("/post")).unwrap().found;
    assert_eq!(
        found.iter().map(|f| (f.name.as_str(), f.url.as_str(), f.kind)).collect::<Vec<_>>(),
        [("A post.mp4", s.url("/main/one/v/playlist.m3u8?locale=en&sf=fmp4").as_str(), Kind::Stream)]
    );
    assert!(m.quit(std::time::Duration::from_secs(5)));
}
