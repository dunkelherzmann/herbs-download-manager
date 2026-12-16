//! A Vimeo player's settings (§15): the JSON its page gets (`player.vimeo.com/video/ID/config`) or its embed writes as
//! `window.playerConfig`. They name one video's stream many times over (HLS and DASH, each from every CDN, each in
//! several codec choices), and a Vimeo page can also run a muted background player of another video. Read here so a
//! scan lists the page's own video once.

use reqwest::Url;
use serde_json::Value;

/// One player's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub video: u64,
    stream: String,
    /// Every playlist they name, the stream's own among them.
    pub playlists: Vec<String>,
}

impl Settings {
    /// A player's settings from its JSON; `None` for any other JSON, or when they name no playlist to list.
    pub fn read(json: &Value) -> Option<Settings> {
        let video = json.get("video")?.get("id")?.as_u64()?;
        let files = json.get("request")?.get("files")?;
        let stream = ["hls", "dash"].iter().find_map(|kind| widest(files.get(kind)?))?;
        Some(Settings { video, stream, playlists: super::played::playlists_named(files) })
    }

    /// The stream to list for the page at `page`: its CDN is the settings' own choice, its codecs the widest. `None`
    /// when the page is another video's.
    pub fn stream_for(&self, page: &str) -> Option<&str> {
        let named = videos_named(page);
        (named.is_empty() || named.contains(&self.video)).then_some(self.stream.as_str())
    }
}

/// The address of one kind's playlist from its default CDN, else from the first that has one. A CDN's `url` leaves out
/// the fewest codecs; `avc_url`, `av1_url` and `fallback_url` beside it are the same stream with fewer.
fn widest(files: &Value) -> Option<String> {
    let cdns = files.get("cdns")?.as_object()?;
    let default = files.get("default_cdn").and_then(Value::as_str).and_then(|name| cdns.get(name));
    default.into_iter().chain(cdns.values()).filter_map(|cdn| cdn.get("url")?.as_str()).find(|url| super::played::is_playlist(url, "")).map(str::to_string)
}

/// The videos a vimeo.com address names (`/ID`, `/channels/NAME/ID`, `player.vimeo.com/video/ID`…): none for a page
/// that isn't Vimeo's or isn't one video's.
fn videos_named(page: &str) -> Vec<u64> {
    /// What numbers right after these are: a collection's, not a video's.
    const COLLECTIONS: &[&str] = &["showcase", "album", "event", "channels", "groups", "folder"];
    let Ok(url) = Url::parse(page) else { return Vec::new() };
    if !url.host_str().is_some_and(|h| h == "vimeo.com" || h.ends_with(".vimeo.com")) {
        return Vec::new();
    }
    let parts: Vec<&str> = url.path().split('/').filter(|p| !p.is_empty()).collect();
    parts.iter().enumerate().filter(|(i, _)| *i == 0 || !COLLECTIONS.contains(&parts[i - 1])).filter_map(|(_, p)| p.parse().ok()).collect()
}

/// The settings a page's own text holds (`window.playerConfig = {…}`, as Vimeo's embeds write them).
pub fn settings_in(html: &str) -> Vec<Settings> {
    html.match_indices("playerConfig")
        .filter_map(|(at, name)| {
            let json = html[at + name.len()..].trim_start().strip_prefix('=')?.trim_start();
            let value = serde_json::Deserializer::from_str(json).into_iter::<Value>().next()?.ok()?;
            Settings::read(&value)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings in the shape Vimeo sent on 2026-12-14, for video `id`.
    fn config(id: u64) -> Value {
        let cdn = |host: &str, ext: &str| {
            let at = |omit: &str| format!("https://{host}.test/{id}/playlist.{ext}?omit={omit}");
            serde_json::json!({"av1_url": at("h264-hevc-opus"), "avc_url": at("av1-hevc-opus"), "captions": at("opus"), "origin": "gcs", "url": at("opus")})
        };
        let kind = |ext: &str| serde_json::json!({"cdns": {"another": cdn("another", ext), "main": cdn("main", ext)}, "default_cdn": "main", "separate_av": true});
        serde_json::json!({"request": {"files": {"dash": kind("json"), "hls": kind("m3u8")}}, "video": {"id": id, "title": "TEST"}})
    }

    #[test]
    fn the_stream_is_the_default_cdns_widest() {
        let s = Settings::read(&config(7)).unwrap();
        assert_eq!(s.stream_for("https://vimeo.com/7"), Some("https://main.test/7/playlist.m3u8?omit=opus"));
        assert_eq!(s.playlists.len(), 6, "two CDNs, three codec choices: {:?}", s.playlists);
    }

    #[test]
    fn without_a_usable_default_the_first_cdn_is_taken_and_without_hls_the_manifest() {
        let mut c = config(7);
        c["request"]["files"]["hls"]["default_cdn"] = "gone".into();
        assert_eq!(Settings::read(&c).unwrap().stream, "https://another.test/7/playlist.m3u8?omit=opus");
        c["request"]["files"]["hls"] = serde_json::json!({"cdns": {}});
        assert_eq!(Settings::read(&c), None, "Vimeo's playlist.json isn't one the app reads");
        c["request"]["files"]["dash"]["cdns"]["main"]["url"] = "https://main.test/7/playlist.mpd".into();
        assert_eq!(Settings::read(&c).unwrap().stream, "https://main.test/7/playlist.mpd");
    }

    #[test]
    fn other_json_is_no_settings() {
        for json in [r#"{"video":{"id":7}}"#, r#"{"request":{"files":{}},"video":{"id":7}}"#, "[]", "7"] {
            assert_eq!(Settings::read(&serde_json::from_str(json).unwrap()), None, "{json}");
        }
    }

    #[test]
    fn settings_of_another_video_than_the_pages_give_nothing() {
        let s = Settings::read(&config(90878238)).unwrap();
        for page in ["https://vimeo.com/1253348279", "https://vimeo.com/channels/staffpicks/1253348279", "https://player.vimeo.com/video/1253348279?h=1", "https://vimeo.com/showcase/90878238/video/1253348279"] {
            assert_eq!(s.stream_for(page), None, "{page}");
        }
        for page in [
            "https://vimeo.com/90878238",
            "https://vimeo.com/90878238/1234567890",
            "https://player.vimeo.com/video/90878238",
            // No one video's page, or another site's: whatever plays there is the page's.
            "https://vimeo.com/showcase/1253348279",
            "https://vimeo.com/staffpicks",
            "https://notvimeo.com/1253348279",
            "",
        ] {
            assert!(s.stream_for(page).is_some(), "{page}");
        }
    }

    #[test]
    fn an_embeds_text_holds_its_settings() {
        let html = format!("<script>window.playerConfig = {}; go(window.playerConfig.video.id)</script>", config(7).to_string().replace('&', "\\u0026"));
        assert_eq!(settings_in(&html), [Settings::read(&config(7)).unwrap()]);
        assert_eq!(settings_in("<script>window.playerConfig = {\"cut"), []);
    }
}
