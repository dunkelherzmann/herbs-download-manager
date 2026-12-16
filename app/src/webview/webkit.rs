//! What the WebKit backends share (the Mac's WKWebView and Linux's WebKitGTK): a page player's run also reads the
//! JSON and text bodies the page gets (`bodies.js`), since a player can be given its stream's address and never fetch
//! it (Vimeo's, in both), and WebKit keeps no body the app could read for most fetches. WebView2 on Windows watches its
//! network instead.

use hd_core::media::{played, vimeo};

use super::Event;

/// Put beside the catch script in WebKit (the Mac and Linux): passes on the JSON and plain text bodies the page gets that name a playlist.
pub(super) const BODIES_SCRIPT: &str = include_str!("bodies.js");

/// A page's player run also reads the JSON and text the page gets, as WebView2 watches its network on Windows.
pub(super) fn with_bodies(mut scripts: Vec<String>) -> Vec<String> {
    if scripts.iter().any(|s| s == played::CATCH_SCRIPT) {
        scripts.push(BODIES_SCRIPT.to_string());
    }
    scripts
}

/// What a page's script said, as the driver hears it: a body `BODIES_SCRIPT` passed on becomes the playlists it
/// names, in the catch script's words; any other message is passed on as it is.
pub(super) fn said(id: u64, message: &str) -> Vec<Event> {
    let passed = message.contains("\"hdmBody\"").then(|| serde_json::from_str::<serde_json::Value>(message).ok()).flatten();
    let Some(body) = passed.as_ref().and_then(|p| p.get("hdmBody")?.as_str()) else {
        return vec![Event::Message(id, message.to_string())];
    };
    let frame = passed.as_ref().and_then(|p| p.get("frame")?.as_str()).unwrap_or("");
    playlists_in(body, frame)
        .into_iter()
        .map(|url| Event::Message(id, serde_json::json!({ "url": url, "mime": "", "frame": frame }).to_string()))
        .collect()
}

/// The playlist addresses (.m3u8, .mpd) a JSON or plain text body names, each once: a JSON string that is one, or a
/// word of plain text. A Vimeo player's settings give their video's one stream, or nothing when the page (`frame`) is
/// another video's.
fn playlists_in(body: &str, frame: &str) -> Vec<String> {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(body) else {
        return played::playlists_among(body.split(|c: char| c.is_whitespace() || "\"'<>()[]{},".contains(c)));
    };
    match vimeo::Settings::read(&json) {
        Some(settings) => settings.stream_for(frame).map(str::to_string).into_iter().collect(),
        None => played::playlists_named(&json),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The message for a body the page's script passed on.
    fn line(body: &str, frame: &str) -> String {
        serde_json::json!({ "hdmBody": body, "url": "https://player.test/config", "frame": frame }).to_string()
    }

    fn heard(message: &str) -> Vec<Event> {
        said(7, message)
    }

    /// The addresses the events give, sorted (a JSON object's keys come in any order).
    fn urls(events: &[Event]) -> Vec<String> {
        let mut urls: Vec<String> = events
            .iter()
            .map(|e| match e {
                Event::Message(7, m) => played::parse(m).expect("a catch line").url,
                other => panic!("not a message of page 7: {other:?}"),
            })
            .collect();
        urls.sort();
        urls
    }

    fn first_line(events: &[Event]) -> String {
        let Event::Message(_, m) = &events[0] else { unreachable!() };
        m.clone()
    }

    /// A player's settings that aren't Vimeo's.
    const SETTINGS: &str = r#"{"files":{"hls":{"a":{"url":"https:\/\/cdn.test\/v\/playlist.m3u8?exp=1&sig=x","origin":"gcs"},"b":{"url":"https://cdn2.test/v/playlist.m3u8?exp=1"}},"dash":{"a":{"url":"https://cdn.test/v/playlist.mpd"}}},"thumb":"https://i.test/1.jpg"}"#;

    /// Vimeo's settings for video `id` (its player never fetches the stream in WebKitGTK): two CDNs, each with more
    /// than one codec choice.
    fn vimeo(id: u64) -> String {
        let cdn = |host: &str| format!(r#"{{"avc_url":"https://{host}.test/{id}.m3u8?omit=av1-hevc-opus","origin":"gcs","url":"https://{host}.test/{id}.m3u8?omit=opus"}}"#);
        format!(r#"{{"request":{{"files":{{"hls":{{"cdns":{{"b":{},"a":{}}},"default_cdn":"a"}}}}}},"video":{{"id":{id}}}}}"#, cdn("b"), cdn("a"))
    }

    #[test]
    fn a_json_body_gives_each_playlist_it_names() {
        let events = heard(&line(SETTINGS, "https://site.test/1"));
        assert_eq!(urls(&events), ["https://cdn.test/v/playlist.m3u8?exp=1&sig=x", "https://cdn.test/v/playlist.mpd", "https://cdn2.test/v/playlist.m3u8?exp=1"]);
        let Event::Message(_, first) = &events[0] else { unreachable!() };
        let first = played::parse(first).unwrap();
        assert_eq!(first.frame, "https://site.test/1", "checked with the page as its Referer");
        assert!(super::super::is_playlist(&first_line(&events)), "the driver takes it as a playlist");
    }

    #[test]
    fn of_two_vimeo_players_on_a_page_only_the_pages_video_is_said_once() {
        let page = "https://vimeo.com/1253348279";
        assert_eq!(urls(&heard(&line(&vimeo(1253348279), page))), ["https://a.test/1253348279.m3u8?omit=opus"]);
        assert_eq!(heard(&line(&vimeo(90878238), page)), [], "its muted background player");
    }

    #[test]
    fn a_plain_text_body_gives_its_playlist_words() {
        let body = "#EXTM3U\nsee https://cdn.test/a/master.m3u8 and \"https://cdn.test/b.mpd?x=1\", not https://cdn.test/a/seg1.ts";
        let events = heard(&line(body, ""));
        assert_eq!(urls(&events), ["https://cdn.test/a/master.m3u8", "https://cdn.test/b.mpd?x=1"]);
    }

    #[test]
    fn a_body_with_no_playlist_says_nothing_and_does_not_close_the_page() {
        for body in [r#"{"likes":3,"link":"https://site.test/v/1","poster":"https://i.test/p.jpg"}"#, "ok", ""] {
            assert_eq!(heard(&line(body, "https://site.test")), []);
        }
    }

    #[test]
    fn a_player_run_gets_the_bodies_script_and_other_runs_do_not() {
        assert_eq!(with_bodies(vec![played::CATCH_SCRIPT.into()]), [played::CATCH_SCRIPT, BODIES_SCRIPT]);
        assert_eq!(with_bodies(vec!["youtube".into()]), ["youtube"]);
    }

    #[test]
    fn other_messages_are_passed_on_as_they_are() {
        for m in [r#"{"url":"https://a.test/x.m3u8"}"#, "not json", r#"{"hdmBody":3}"#] {
            assert_eq!(heard(m), [Event::Message(7, m.into())]);
        }
    }
}
