//! Downloading an HLS stream (SPECIFICATION.md §15): the playlist, its chosen quality and separate sound track, every
//! piece (several at once, within the speed limits, retried like a download's source), then one MP4 joined from them.
//! The pieces wait in `<name>.hdparts` beside the file, so a paused or interrupted stream continues where it was.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use reqwest::Url;

use super::hls::{self, Key, Playlist, Segment};
use super::join::{Joiner, Written, decrypt_aes128};
use super::JoinError;
use crate::http::Route;
use crate::limit::Limiter;
use crate::transfer::{self, Control, Outcome, Progress};

/// What a stream download needs.
#[derive(Clone)]
pub struct StreamRequest {
    pub url: String,
    /// Other links to the same stream (§7): tried in turn when this one's playlist or pieces fail. A stream's pieces
    /// come from one source at a time (each source cuts its own), so a mirror takes over the whole stream.
    pub mirrors: Vec<String>,
    pub folder: PathBuf,
    /// The file's name ("video.mp4").
    pub name: String,
    /// Pieces fetched at once.
    pub connections: u32,
    pub retries: u32,
    pub limits: Vec<Arc<Limiter>>,
    pub vault: Arc<crate::vault::Vault>,
    /// The quality and sound track to take from a master playlist.
    pub choice: super::StreamChoice,
    /// How the browser asked for it: its User-Agent and page, sent with every request (§13).
    pub dress: Option<transfer::Dress>,
    /// Its own proxy (Part II §9.2): the client given goes through it.
    pub proxy: crate::http::DownloadProxy,
}

/// The most pieces fetched at once: servers that stream rarely like more from one viewer.
const MAX_AT_ONCE: u32 = 6;

/// Whether a link is a stream's playlist or manifest, by its address (`.m3u8`, `.mpd`).
pub fn is_stream_link(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| {
        let path = u.path().to_ascii_lowercase();
        path.ends_with(".m3u8") || path.ends_with(".mpd")
    })
}

/// A stream's file name from its link: the playlist's name as `.mp4`, or the folder it's in when the playlist has a
/// generic name ("index", "master", "playlist"…), else the site's name.
pub fn stream_name(url: &str) -> String {
    let Ok(u) = Url::parse(url) else { return "video.mp4".into() };
    let segments: Vec<String> = u
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).map(|p| percent_decode(p)).collect())
        .unwrap_or_default();
    let generic = |s: &str| {
        let stem = s.rsplit_once('.').map(|(a, _)| a).unwrap_or(s).to_ascii_lowercase();
        ["index", "master", "playlist", "prog_index", "chunklist", "manifest", "video", "stream", "main", "media"]
            .iter()
            .any(|g| stem == *g || stem.starts_with(&format!("{g}_")) || stem.starts_with(&format!("{g}-")))
            || stem.chars().all(|c| c.is_ascii_digit() || c == 'p')
    };
    let stem_of = |s: &str| s.rsplit_once('.').map(|(a, _)| a.to_string()).unwrap_or_else(|| s.to_string());
    let pick = segments
        .iter()
        .rev()
        .map(|s| stem_of(s))
        .find(|s| !s.is_empty() && !generic(s) && s.len() <= 80)
        .unwrap_or_else(|| u.host_str().unwrap_or("video").trim_start_matches("www.").to_string());
    let clean: String = pick.chars().map(|c| if "/\\:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
    format!("{}.mp4", clean.trim())
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok())
            && let Ok(b) = u8::from_str_radix(hex, 16)
        {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What a JSON Web Token in a link's query says: when it expires (seconds since 1970) and whether it's tied to a
/// network address (`ip_cidr`, `ip`).
fn link_token(url: &Url) -> Option<(Option<i64>, bool)> {
    use base64::Engine;
    url.query_pairs().find_map(|(_, value)| {
        let mut parts = value.split('.');
        let (_, payload, _) = (parts.next()?, parts.next()?, parts.next()?);
        let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
        let claims: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        let exp = claims.get("exp").and_then(|e| e.as_i64());
        let tied = claims.get("ip_cidr").or(claims.get("ip")).is_some();
        (exp.is_some() || tied).then_some((exp, tied))
    })
}

/// When a link says it expires (seconds since 1970) outside a token: `exp=…` in its path or query, alone or among a
/// signature's parts (Vimeo's `/exp=1797184515~acl=…~hmac=…/`), or Vimeo's other server's first part of the path
/// (`/1797184515-0x…/`).
fn link_expiry(url: &Url) -> Option<i64> {
    // A time is ten digits until the year 2286; shorter numbers are something else.
    let time = |s: &str| {
        let digits = &s[..s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len())];
        (digits.len() == 10).then(|| digits.parse().ok()).flatten()
    };
    let part = |s: &str| s.split('~').find_map(|p| time(p.strip_prefix("exp=")?));
    let path = || url.path().split('/');
    let query = || url.query_pairs().find_map(|(name, value)| if name == "exp" { time(&value) } else { part(&value) });
    path().find_map(part).or_else(|| path().filter(|p| p.contains("-0x")).find_map(time)).or_else(query)
}

/// More words for a refusal (401, 403, 410) when the stream's links say why: they expired, or are tied to the
/// browser's network address.
fn refusal_hint(reason: &str, urls: &[Url]) -> String {
    if !["401", "403", "410"].iter().any(|code| reason.starts_with(code)) {
        return String::new();
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    for url in urls {
        let (exp, tied) = link_token(url).unwrap_or((None, false));
        if let Some(exp) = exp.or_else(|| link_expiry(url)).filter(|&e| e <= now) {
            let at = chrono::TimeZone::timestamp_opt(&chrono::Local, exp, 0).earliest().map(|t| t.format("%H:%M").to_string()).unwrap_or_default();
            return format!(". {}", crate::language::text_with("media.hint.expired", &[("time", &at)]));
        }
        if tied {
            return format!(". {}", crate::language::text("media.hint.tied"));
        }
    }
    String::new()
}

/// Where a stream's pieces wait while it downloads.
/// Pieces kept from another version of a track (a quality chosen differently since the stream was paused) are
/// removed, so they're never joined with this one's; `versions` (one line a track) is noted in `tracks` for next time.
fn set_aside_other_versions(parts: &Path, versions: &[String]) {
    let note = parts.join("tracks");
    let before = std::fs::read_to_string(&note).unwrap_or_default();
    let before: Vec<&str> = before.lines().collect();
    let changed: Vec<usize> = (0..versions.len()).filter(|&i| before.get(i).is_some_and(|b| *b != versions[i])).collect();
    // Kept pieces with no note (from before notes were kept) are trusted as they are.
    if !changed.is_empty()
        && let Ok(entries) = std::fs::read_dir(parts)
    {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let track = name.split('-').next().and_then(|t| t.parse::<usize>().ok());
            if track.is_some_and(|t| changed.contains(&t)) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let _ = std::fs::write(&note, versions.join("\n"));
}

pub fn parts_folder(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(".hdparts");
    dest.with_file_name(name)
}

/// One file to fetch: a piece, or an init section.
#[derive(Clone)]
struct Piece {
    url: Url,
    range: Option<(u64, u64)>,
    /// Its file in the parts folder.
    file: String,
}

enum Fetch {
    Done,
    Stopped(Outcome),
    Failed(String),
}

/// Downloads the stream into `req.folder/req.name`.
pub async fn download(client: &reqwest::Client, req: StreamRequest, progress: Arc<Progress>, control: Control) -> Outcome {
    // Every request of it goes through its own proxy (Part II §9.2).
    let client = &Route::new(client, &req.proxy);
    let stop = control.begin();
    *progress.name.lock().unwrap() = Some(req.name.clone());
    if let Some(outcome) = transfer::stop_outcome(&stop) {
        if super::feed::is_feed_link(&req.url) {
            // A fed download stopped before it began tells the browser to stop sending.
            super::feed::stop(&req.url);
        } else {
            // The pieces an earlier run kept are still there, and still count: the list doesn't drop to 0 bytes.
            progress.downloaded.store(count_parts(&parts_folder(&req.folder.join(&req.name))).1, Ordering::SeqCst);
        }
        return outcome;
    }
    // A stream the browser fetches and hands over piece by piece (YouTube's).
    if super::feed::is_feed_link(&req.url) {
        return super::feed::run(&req.url, &req.folder, &req.name, &req.choice, &progress, &stop).await;
    }
    // Pausing keeps the pieces already in (a live recording is saved), so Pause never warns of starting over.
    progress.resumable.store(true, Ordering::SeqCst);
    // The link first, then each mirror, until one gives the stream; the sources' states show in the Mirrors tab, and
    // the one that served it becomes the download's link when it stops (as for files).
    let mut sources: Vec<String> = vec![req.url.clone()];
    for m in &req.mirrors {
        if !sources.iter().any(|s| transfer::same_link(s, m)) {
            sources.push(m.clone());
        }
    }
    let show = |states: &[transfer::SourceStatus]| {
        *progress.sources.lock().unwrap() = sources
            .iter()
            .zip(states)
            .map(|(url, status)| transfer::SourceInfo { url: url.clone(), status: status.clone(), enabled: true, active: 0, speed: 0, bytes: 0 })
            .collect();
    };
    let mut states = vec![transfer::SourceStatus::Checking; sources.len()];
    show(&states);
    let mut first_failure = None;
    for (i, url) in sources.iter().enumerate() {
        let attempt = StreamRequest { url: url.clone(), ..req.clone() };
        progress.may_pass.store(false, Ordering::SeqCst);
        states[i] = transfer::SourceStatus::Working;
        show(&states);
        match run(client, &attempt, &progress, &stop).await {
            Ok(outcome) => {
                if let Some(s) = progress.sources.lock().unwrap().get_mut(i) {
                    s.bytes = progress.downloaded.load(Ordering::SeqCst);
                }
                return outcome;
            }
            Err(reason) => {
                if let Some(outcome) = transfer::stop_outcome(&stop) {
                    return outcome;
                }
                states[i] = transfer::SourceStatus::Failed(reason.clone());
                show(&states);
                first_failure.get_or_insert((reason, progress.may_pass.load(Ordering::SeqCst)));
                progress.downloaded.store(0, Ordering::SeqCst);
            }
        }
    }
    // The reason shown is the link's, and so is whether it may pass (§11.2).
    let (reason, passes) = first_failure.unwrap_or_else(|| (crate::language::text("error.noSource"), false));
    progress.may_pass.store(passes, Ordering::SeqCst);
    Outcome::Failed(if sources.len() > 1 { crate::language::text_with("error.allSourcesFailed", &[("reason", &reason)]) } else { reason })
}

async fn text(client: &Route, url: &Url, vault: &crate::vault::Vault, dress: Option<&transfer::Dress>) -> Result<String, String> {
    fetch_text(client, url, vault, dress).await.map_err(|(_, reason)| reason)
}

/// `text`, and on failure whether the reason may pass (§11.2): the network, or a busy server.
async fn fetch_text(client: &Route, url: &Url, vault: &crate::vault::Vault, dress: Option<&transfer::Dress>) -> Result<String, (bool, String)> {
    // A manifest the browser extension found in a page, saved by the app (§15).
    if url.scheme() == "file" {
        let path = url.to_file_path().map_err(|_| (false, crate::language::text("error.notValidLink")))?;
        return std::fs::read_to_string(&path).map_err(|e| (false, crate::language::text_with("error.cantReadPath", &[("file", &path.display().to_string()), ("error", &e.to_string())])));
    }
    let response = crate::http::send_via(client, &client.proxy, url, |c| transfer::signed_as(c.get(url.clone()), url, vault, dress))
        .await
        .map_err(|e| (true, transfer::error_text(&e)))?;
    let status = response.status();
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Err((false, transfer::login_needed()));
    }
    if !status.is_success() {
        let reason = format!("{} {}", status.as_u16(), status.canonical_reason().unwrap_or("")).trim().to_string();
        let hint = refusal_hint(&reason, std::slice::from_ref(url));
        return Err((transfer::status_may_pass(status), reason + &hint));
    }
    response.text().await.map_err(|e| (true, transfer::error_text(&e)))
}

/// A stream's preview for the browser extension's list (§15): one picture from its start, as a tiny MP4 a browser
/// shows, and its length when the playlist or manifest gives it (a live stream has none).
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub mp4: Vec<u8>,
    pub seconds: Option<f64>,
}

/// Makes a stream's preview: the smallest picture's first piece, fetched with the sign-ins in `vault` (the
/// browser's cookies), reduced to its first whole picture. Nothing is saved.
pub async fn preview(client: &reqwest::Client, url: &str, vault: &crate::vault::Vault) -> Result<Preview, String> {
    let client = &Route::new(client, &crate::http::DownloadProxy::System);
    let url = Url::parse(url).map_err(|_| crate::language::text("error.notValidLink"))?;
    let first = text(client, &url, vault, None).await?;
    let (pieces, seconds): (Vec<Segment>, Option<f64>) = if first.contains("<MPD") {
        let m = super::dash::parse(&first, &url)?;
        let rep = m.video.iter().min_by_key(|r| (r.width as u64 * r.height as u64, r.bandwidth)).ok_or_else(|| crate::language::text("media.noPicture"))?;
        if let super::dash::Addressing::Base { index: None, .. } = rep.addressing {
            // One whole file per quality with no index: its first picture isn't reachable without fetching it all.
            return Err(crate::language::text("media.noPreview"));
        }
        (dash_pieces(client, rep, vault, None).await?, m.duration.filter(|_| !m.live))
    } else {
        let playlist = match hls::parse(&first, &url)? {
            p @ Playlist::Master { .. } => {
                let Playlist::Master { variants, .. } = &p else { unreachable!() };
                let pool: Vec<&hls::Variant> = variants.iter().filter(|v| v.resolution.is_some()).collect();
                let smallest = pool
                    .iter()
                    .copied()
                    .min_by_key(|v| (v.resolution.map(|(w, h)| w as u64 * h as u64).unwrap_or(0), v.bandwidth))
                    .or_else(|| p.pick_variant(None))
                    .ok_or_else(|| crate::language::text("media.noQuality"))?;
                smallest.url.clone()
            }
            Playlist::Media { .. } => url.clone(),
        };
        let (segments, ended) = media_playlist(client, &playlist, vault, None).await?;
        let seconds = ended.then(|| segments.iter().map(|s| s.duration).sum::<f64>()).filter(|s| *s > 0.0);
        (segments, seconds)
    };
    let piece = pieces.into_iter().next().ok_or_else(|| crate::language::text("media.noPieces"))?;
    // Names of their own (Android's app makes several previews at once in one process), gone however this returns:
    // a failed fetch left its pieces in the temp folder.
    let (own, out) = (crate::scratch::Scratch::path("hdm-preview", ""), crate::scratch::Scratch::path("hdm-preview", ".mp4"));
    let mut joiner = Joiner::new(&own).map_err(|e| e.to_string())?;
    joiner.still();
    let source = joiner.source();
    if let Some((map_url, map_range)) = &piece.map {
        let init = fetch_bytes(client, map_url, *map_range, vault, None).await?;
        joiner.init(source, &init).map_err(|e| e.to_string())?;
    }
    let mut data = fetch_bytes(client, &piece.url, piece.range, vault, None).await?;
    if let Key::Aes128 { url: key_url, iv } = &piece.key {
        let key: [u8; 16] = fetch_bytes(client, key_url, None, vault, None).await?.as_slice().try_into().map_err(|_| crate::language::text("media.keyLength"))?;
        data = decrypt_aes128(&data, &key, &iv.unwrap_or_else(|| hls::sequence_iv(piece.sequence))).map_err(|e| e.to_string())?;
    }
    joiner.piece(source, &data, false).map_err(|e| e.to_string())?;
    joiner.finish(&out).map_err(|e| e.to_string())?;
    Ok(Preview { mp4: std::fs::read(&*out).map_err(|e| e.to_string())?, seconds })
}

/// Where a language's subtitles are: an HLS playlist of WebVTT pieces, or one WebVTT file (DASH).
enum SubtitleSource {
    Hls(Url),
    File(Url),
}

/// Reads one language's subtitles: every WebVTT piece, its cues one after another.
async fn fetch_subtitles(client: &Route, language: &str, source: &SubtitleSource, vault: &crate::vault::Vault, dress: Option<&transfer::Dress>) -> Result<super::subtitles::Subtitles, String> {
    let files = match source {
        SubtitleSource::File(u) => vec![u.clone()],
        SubtitleSource::Hls(list) => match hls::parse(&text(client, list, vault, dress).await?, list)? {
            Playlist::Media { segments, .. } => segments.into_iter().map(|s| s.url).collect(),
            Playlist::Master { .. } => return Err(crate::language::text("media.subtitlePlaylists")),
        },
    };
    let mut subs = super::subtitles::Subtitles { language: language.to_string(), cues: Vec::new(), offset: None };
    for file in files {
        let (cues, offset) = super::subtitles::parse_vtt(&text(client, &file, vault, dress).await?)?;
        subs.offset = subs.offset.or(offset);
        subs.cues.extend(cues);
    }
    // Pieces repeat a cue that runs across their edge.
    subs.cues.dedup();
    Ok(subs)
}

/// One track of a stream: an HLS playlist, or pieces listed by a DASH manifest.
enum Track {
    Hls(Url),
    Listed(Vec<Segment>),
}

/// A DASH manifest's best video and its best sound, as pieces like HLS's (an init section, then MP4 fragments).
async fn dash_tracks(client: &Route, url: &Url, text: &str, sound_only: bool, mp3: bool, vault: &crate::vault::Vault, dress: Option<&transfer::Dress>) -> Result<Vec<Track>, String> {
    let m = super::dash::parse(text, url)?;
    if m.live {
        return Err(crate::language::text("media.liveDash"));
    }
    let mut tracks = Vec::new();
    // Sound only: just the sound's pieces (the picture's too only when the manifest has no separate sound, and it's
    // left out when they're joined).
    let audio = if mp3 {
        m.audio_for_mp3()
    } else if sound_only {
        // Dolby can't be kept on its own (§15): the best other sound, when there is one.
        let dolby = |r: &&super::dash::Representation| r.codecs.split(',').any(|c| super::hls::DOLBY_CODECS.iter().any(|d| c.trim().eq_ignore_ascii_case(d)));
        m.audio.iter().filter(|r| !dolby(r)).max_by_key(|r| r.bandwidth).or_else(|| m.best_audio())
    } else {
        m.best_audio()
    };
    let wanted = match (sound_only, audio) {
        (true, Some(audio)) => vec![Some(audio)],
        _ => vec![m.best_video(), audio],
    };
    for rep in wanted.into_iter().flatten() {
        tracks.push(Track::Listed(dash_pieces(client, rep, vault, dress).await?));
    }
    if tracks.is_empty() {
        return Err(crate::language::text("media.drm"));
    }
    Ok(tracks)
}

/// A DASH quality's pieces. One file per quality (`SegmentBase`) is read through its index (`sidx`): each
/// subsegment is a piece, after the init section.
async fn dash_pieces(client: &Route, rep: &super::dash::Representation, vault: &crate::vault::Vault, dress: Option<&transfer::Dress>) -> Result<Vec<Segment>, String> {
    use super::dash::Addressing;
    // DASH ranges are inclusive (first-last); HLS's are (length, offset).
    let hls_range = |r: (u64, u64)| (r.1 - r.0 + 1, r.0);
    let piece = |url: Url, range: Option<(u64, u64)>, map: Option<(Url, Option<(u64, u64)>)>, n: usize| Segment {
        url,
        duration: 0.0,
        range: range.map(hls_range),
        sequence: n as u64,
        key: Key::None,
        map,
        discontinuity: false,
    };
    match &rep.addressing {
        Addressing::Pieces { init, media } => {
            let map = init.clone().map(|(u, r)| (u, r.map(hls_range)));
            Ok(media.iter().enumerate().map(|(n, (u, r))| piece(u.clone(), *r, map.clone(), n)).collect())
        }
        Addressing::Base { url, init, index: Some((first, last)) } => {
            let bytes = fetch_bytes(client, url, Some((last - first + 1, *first)), vault, dress).await?;
            let subsegments = super::dash::sidx_ranges(&bytes, *first).ok_or_else(|| crate::language::text("media.indexUnreadable"))?;
            let init = init.unwrap_or((0, first.saturating_sub(1)));
            let map = Some((url.clone(), Some(hls_range(init))));
            Ok(subsegments.into_iter().enumerate().map(|(n, r)| piece(url.clone(), Some(r), map.clone(), n)).collect())
        }
        // No index: the whole file is one piece after its init section (the file itself when none is given).
        Addressing::Base { url, init, index: None } => {
            let map = Some((url.clone(), init.map(hls_range)));
            Ok(vec![piece(url.clone(), None, map, 0)])
        }
    }
}

/// A media playlist's pieces and whether it has ended (a live stream hasn't), after checking it can be downloaded.
async fn media_playlist(client: &Route, url: &Url, vault: &crate::vault::Vault, dress: Option<&transfer::Dress>) -> Result<(Vec<Segment>, bool), String> {
    match hls::parse(&text(client, url, vault, dress).await?, url)? {
        Playlist::Media { segments, ended } => {
            if segments.iter().any(|s| matches!(s.key, Key::Protected(_))) {
                return Err(crate::language::text("media.drm"));
            }
            Ok((segments, ended))
        }
        Playlist::Master { .. } => Err(crate::language::text("media.playlistsOnly")),
    }
}

/// A piece's file: its source and media sequence number, so a live playlist's moving window names each piece once.
fn piece_file(source: usize, sequence: u64) -> String {
    format!("{source}-{sequence:012}")
}

/// Waits `seconds`, or less when the download is told to stop.
async fn wait(seconds: f64, stop: &tokio::sync::watch::Receiver<u8>) {
    let mut stop = stop.clone();
    let _ = tokio::time::timeout(Duration::from_secs_f64(seconds.clamp(1.0, 10.0)), stop.changed()).await;
}

async fn run(client: &Route, req: &StreamRequest, progress: &Arc<Progress>, stop: &tokio::sync::watch::Receiver<u8>) -> Result<Outcome, String> {
    let url = Url::parse(&req.url).map_err(|_| crate::language::text("error.notValidLink"))?;
    // The tracks: HLS playlists (the chosen quality and its sound, read again each round, for live streams), or a DASH manifest's best video and its
    // sound, whose pieces are known at once.
    let first = fetch_text(client, &url, &req.vault, req.dress.as_ref()).await.map_err(|(passes, reason)| {
        progress.may_pass.store(passes, Ordering::SeqCst);
        reason
    })?;
    let mut playlists = Vec::new();
    // What each track is (its quality's codecs, size and rate; its sound's group and name), to tell kept pieces of
    // another version from this one's.
    let mut versions: Vec<String> = Vec::new();
    let sound_only = req.choice.sound_only;
    let mkv = req.choice.mkv;
    // S15's subtitles: (language, where they are).
    let mut subtitle_sources: Vec<(String, SubtitleSource)> = Vec::new();
    if first.contains("<MPD") {
        playlists = dash_tracks(client, &url, &first, sound_only, req.choice.mp3, &req.vault, req.dress.as_ref()).await?;
        if let Ok(m) = super::dash::parse(&first, &url) {
            let languages: Vec<String> = m.subtitles.iter().map(|(l, _)| l.clone()).collect();
            for i in super::subtitles::pick(&languages, &req.choice.subtitles) {
                subtitle_sources.push((m.subtitles[i].0.clone(), SubtitleSource::File(m.subtitles[i].1.clone())));
            }
        }
    } else {
        match hls::parse(&first, &url)? {
            p @ Playlist::Master { .. } => {
                // Sound alone leaves out Dolby, which can't be kept on its own, when something else is offered (§15).
                let p = if req.choice.mp3 {
                    p.for_mp3()
                } else if sound_only {
                    p.without_dolby()
                } else {
                    p
                };
                let video = p.pick_variant(req.choice.quality).ok_or_else(|| crate::language::text("media.noQualityToDownload"))?.clone();
                for r in p.subtitles_in(&video, &req.choice.subtitles) {
                    if let Some(list) = &r.url {
                        subtitle_sources.push((r.language.clone().unwrap_or_default(), SubtitleSource::Hls(list.clone())));
                    }
                }
                let rendition = p.audio_in(&video, &req.choice.sound).filter(|r| r.url.is_some());
                let sound = rendition.and_then(|r| r.url.clone());
                let of_variant = |v: &hls::Variant| format!("variant {:?} {:?} {}", v.codecs, v.resolution, v.bandwidth);
                let of_sound = rendition.map(|r| format!("sound {} {} {:?}", r.group, r.name, r.language)).unwrap_or_default();
                match (sound_only, sound) {
                    // Sound only, as its own playlist: the picture's isn't fetched at all.
                    (true, Some(sound)) => {
                        playlists.push(Track::Hls(sound));
                        versions.push(of_sound);
                    }
                    // Sound only, inside the variants' pieces: a sound-only variant when the stream lists one,
                    // else the chosen quality's pieces, whose picture is left out when they're joined.
                    (true, None) => {
                        let v = p.sound_variant().unwrap_or(&video);
                        playlists.push(Track::Hls(v.url.clone()));
                        versions.push(of_variant(v));
                    }
                    (false, sound) => {
                        playlists.push(Track::Hls(video.url.clone()));
                        versions.push(of_variant(&video));
                        if let Some(sound) = sound {
                            playlists.push(Track::Hls(sound));
                            versions.push(of_sound);
                        }
                    }
                }
            }
            Playlist::Media { .. } => playlists.push(Track::Hls(url.clone())),
        }
    }
    let dest = req.folder.join(&req.name);
    let parts = parts_folder(&dest);
    std::fs::create_dir_all(&parts).map_err(|e| crate::language::text_with("error.cantMakePath", &[("path", &parts.display().to_string()), ("error", &e.to_string())]))?;
    // A DASH track, or a lone playlist, is known by where its pieces come from (without the query, which changes).
    for track in &playlists[versions.len()..] {
        let url = match track {
            Track::Hls(u) => Some(u),
            Track::Listed(segments) => segments.first().map(|s| &s.url),
        };
        versions.push(url.map(|u| format!("from {}{}", u.host_str().unwrap_or(""), u.path())).unwrap_or_default());
    }
    set_aside_other_versions(&parts, &versions);

    // Every piece seen, per source, in order; a live playlist's window moves on, so new ones are added each round.
    let mut sources: Vec<Vec<Segment>> = vec![Vec::new(); playlists.len()];
    let mut inits: HashMap<(usize, Url, Option<(u64, u64)>), String> = HashMap::new();
    let mut keys: HashMap<Url, Option<[u8; 16]>> = HashMap::new();
    let mut recording = false;
    loop {
        let mut ended = true;
        let mut wanted = Vec::new();
        let mut round_seconds: f64 = 6.0;
        for (si, track) in playlists.iter().enumerate() {
            let (segments, done) = match track {
                Track::Hls(playlist) => media_playlist(client, playlist, &req.vault, req.dress.as_ref()).await?,
                Track::Listed(segments) => (segments.clone(), true),
            };
            // A section: only the pieces that cover it. Each piece's length is in an HLS playlist; a live stream has
            // no fixed start, and a DASH manifest's pieces aren't timed here yet.
            let segments = match req.choice.section {
                None => segments,
                Some(_) if !done => return Err(crate::language::text("media.sectionLive")),
                Some(_) if matches!(track, Track::Listed(_)) => return Err(crate::language::text("media.sectionHlsOnly")),
                Some(section) => {
                    let total: f64 = segments.iter().map(|s| s.duration).sum();
                    let kept = super::pieces_in_section(segments, |s| s.duration, section);
                    if kept.is_empty() {
                        return Err(crate::language::text_with("media.sectionAfterEnd", &[("length", &super::clock(total.round() as u32))]));
                    }
                    kept
                }
            };
            ended &= done;
            if let Some(last) = segments.last() {
                round_seconds = round_seconds.min(last.duration.max(1.0));
            }
            let seen = sources[si].last().map(|s| s.sequence);
            for s in segments.into_iter().filter(|s| seen.is_none_or(|n| s.sequence > n)) {
                if let Some((map_url, map_range)) = &s.map {
                    let n = inits.len();
                    inits.entry((si, map_url.clone(), *map_range)).or_insert_with(|| {
                        let file = format!("{si}-init-{n}");
                        wanted.push(Piece { url: map_url.clone(), range: *map_range, file: file.clone() });
                        file
                    });
                }
                if let Key::Aes128 { url, .. } = &s.key {
                    keys.entry(url.clone()).or_insert(None);
                }
                wanted.push(Piece { url: s.url.clone(), range: s.range, file: piece_file(si, s.sequence) });
                sources[si].push(s);
            }
        }
        recording |= !ended;
        for (key_url, key) in keys.iter_mut().filter(|(_, k)| k.is_none()) {
            let bytes = fetch_bytes(client, key_url, None, &req.vault, req.dress.as_ref()).await?;
            *key = Some(bytes.as_slice().try_into().map_err(|_| crate::language::text("media.keyLength"))?);
        }
        let total: usize = sources.iter().map(Vec::len).sum::<usize>() + inits.len();
        match fetch_all(client, req, progress, stop, &parts, wanted, total, recording).await {
            Ok(()) => {}
            // Pausing a live recording ends it: what was recorded is saved.
            Err(Halt::Stopped(Outcome::Paused)) if recording => break,
            Err(Halt::Stopped(outcome)) => return Ok(outcome),
            Err(Halt::Failed(reason)) => return Err(reason),
        }
        if ended {
            break;
        }
        // A live stream: look for new pieces about once a piece's length from now.
        wait(round_seconds, stop).await;
        match transfer::stop_outcome(stop) {
            None => {}
            Some(Outcome::Paused) => break,
            Some(other) => return Ok(other),
        }
    }

    // Every piece is in (or the recording ended): join them, with the subtitles (a stream's, not a recording's, and
    // never with sound only). A language whose subtitles can't be read is left out rather than failing the video.
    progress.finishing.store(true, Ordering::SeqCst);
    let mut subtitles = Vec::new();
    if !sound_only && !recording {
        for (language, source) in &subtitle_sources {
            if let Ok(s) = fetch_subtitles(client, language, source, &req.vault, req.dress.as_ref()).await {
                subtitles.push(s);
            }
        }
    }
    // MP3 chosen: the sound is joined and made an MP3 in the pieces folder, and only the MP3 is given the name, so a
    // quit or a crash before it's made leaves the pieces to finish from, and nothing under the name (§15.9).
    let mp3 = req.choice.mp3;
    let into = if mp3 { parts.join("sound.m4a") } else { dest.clone() };
    let parts2 = parts.clone();
    let joined = tokio::task::spawn_blocking(move || join_parts(&sources, &inits, &keys, &parts2, &into, sound_only, mkv, subtitles))
        .await
        .map_err(|e| crate::language::text_with("media.joinStopped", &[("error", &e.to_string())]))??;
    let joined = if mp3 {
        // The pause that ends a recording doesn't stop its MP3 being made; Quit and Delete still do.
        let ended_by_pause = recording && transfer::stop_outcome(stop) == Some(Outcome::Paused);
        match as_mp3(joined, &dest, &parts, stop, ended_by_pause).await? {
            Some(saved) => saved,
            None => return Ok(transfer::stop_outcome(stop).unwrap_or(Outcome::Paused)),
        }
    } else {
        joined
    };
    progress.size.store(std::fs::metadata(&joined).map(|m| m.len()).unwrap_or(0), Ordering::SeqCst);
    let _ = std::fs::remove_dir_all(&parts);
    Ok(Outcome::Finished(joined))
}

/// The sound joined in the pieces folder, saved as the MP3 `dest`: moved there as it is when it's MP3 already, else
/// made one there. `None` when stopping came first (a pause too, unless `pause_ends_it`): the joined sound goes, and
/// the pieces stay to join again. A sound the encoder refuses is saved as it is (`.m4a`) and the reason given; its
/// pieces go. Each name is taken just before the file is given it, never over another file.
pub(super) async fn as_mp3(sound: PathBuf, dest: &Path, parts: &Path, stop: &tokio::sync::watch::Receiver<u8>, pause_ends_it: bool) -> Result<Option<PathBuf>, String> {
    let cant_name = |file: &Path, e: std::io::Error| crate::language::text_with("error.cantNameFile", &[("file", &file.display().to_string()), ("error", &e.to_string())]);
    if super::mp3::is_mp3(&sound) {
        let saved = crate::transfer::free_for(dest.to_path_buf(), dest);
        std::fs::rename(&sound, &saved).map_err(|e| cant_name(&saved, e))?;
        return Ok(Some(saved));
    }
    let made = parts.join("sound.mp3");
    let (from, to, watch) = (sound.clone(), made.clone(), stop.clone());
    let result = tokio::task::spawn_blocking(move || super::mp3::make(&from, &to, || {
        transfer::stop_outcome(&watch).is_some_and(|o| !(pause_ends_it && o == Outcome::Paused))
    }))
        .await
        .unwrap_or_else(|e| Err(crate::language::text_with("media.mp3.encoder", &[("error", &e.to_string())])));
    match result {
        Ok(true) => {
            let saved = crate::transfer::free_for(dest.to_path_buf(), dest);
            std::fs::rename(&made, &saved).map_err(|e| cant_name(&saved, e))?;
            Ok(Some(saved))
        }
        Ok(false) => {
            let _ = std::fs::remove_file(&sound);
            Ok(None)
        }
        Err(e) => {
            let kept = crate::transfer::free_for(dest.with_extension("m4a"), dest);
            if std::fs::rename(&sound, &kept).is_ok() {
                let _ = std::fs::remove_dir_all(parts);
            }
            Err(e)
        }
    }
}

/// Why fetching the pieces stopped early.
enum Halt {
    Stopped(Outcome),
    Failed(String),
}

/// The pieces in the parts folder: how many, and their bytes.
fn count_parts(parts: &Path) -> (usize, u64) {
    std::fs::read_dir(parts)
        .map(|d| {
            d.flatten()
                // Not the pieces: a piece still coming, the spool, the tracks, and the sound joined for an MP3.
                .filter(|e| !e.file_name().to_string_lossy().ends_with(".tmp") && !["spool", "tracks", "sound.m4a", "sound.mp3"].iter().any(|n| e.file_name() == *n))
                .filter_map(|e| e.metadata().ok())
                .fold((0, 0), |(n, b), m| (n + 1, b + m.len()))
        })
        .unwrap_or((0, 0))
}

/// Fetches the pieces not already in the parts folder, several at once.
#[allow(clippy::too_many_arguments)]
async fn fetch_all(
    client: &Route,
    req: &StreamRequest,
    progress: &Arc<Progress>,
    stop: &tokio::sync::watch::Receiver<u8>,
    parts: &Path,
    wanted: Vec<Piece>,
    total: usize,
    recording: bool,
) -> Result<(), Halt> {
    // What's already here from an earlier run counts as downloaded.
    let (here, missing): (Vec<Piece>, Vec<Piece>) = wanted.into_iter().partition(|p| parts.join(&p.file).is_file());
    let have: u64 = here.iter().filter_map(|p| std::fs::metadata(parts.join(&p.file)).ok()).map(|m| m.len()).sum();
    progress.downloaded.fetch_add(have, Ordering::SeqCst);
    let at_once = req.connections.clamp(1, MAX_AT_ONCE) as usize;
    // A stream fetches at most MAX_AT_ONCE pieces at once, whatever the download's connections say: the list shows that.
    progress.allowed.store(at_once, Ordering::SeqCst);
    let semaphore = Arc::new(tokio::sync::Semaphore::new(at_once));
    let mut tasks = tokio::task::JoinSet::new();
    for piece in missing {
        let (client, req, progress, stop, parts, semaphore) = (client.clone(), req.clone(), progress.clone(), stop.clone(), parts.to_path_buf(), semaphore.clone());
        tasks.spawn(async move {
            let _slot = semaphore.acquire_owned().await;
            let now = progress.active.fetch_add(1, Ordering::SeqCst) + 1;
            progress.peak.fetch_max(now, Ordering::SeqCst);
            let result = fetch_piece(&client, &piece, &req, &progress, &stop, &parts).await;
            progress.active.fetch_sub(1, Ordering::SeqCst);
            result
        });
    }
    let mut failure = None;
    // Every few seconds, and before the first piece: stop before the disk is full; the pieces in are kept.
    let mut checked: Option<std::time::Instant> = None;
    let full = |checked: &mut Option<std::time::Instant>| {
        if checked.is_some_and(|c| c.elapsed() < Duration::from_secs(5)) {
            return None;
        }
        *checked = Some(std::time::Instant::now());
        crate::disk::nearly_full(parts)
    };
    if let Some(msg) = full(&mut checked) {
        tasks.abort_all();
        return Err(Halt::Failed(msg));
    }
    while let Some(result) = tasks.join_next().await {
        if let Some(msg) = full(&mut checked) {
            tasks.abort_all();
            return Err(Halt::Failed(msg));
        }
        match result {
            Ok(Fetch::Done) => {
                // The size, estimated from the pieces so far (a live recording's keeps growing: none).
                if !recording {
                    let (n, bytes) = count_parts(parts);
                    if n > 0 {
                        progress.size.store(bytes.saturating_mul(total as u64) / n as u64, Ordering::SeqCst);
                    }
                }
            }
            Ok(Fetch::Stopped(outcome)) => {
                tasks.abort_all();
                while tasks.join_next().await.is_some() {}
                return Err(Halt::Stopped(outcome));
            }
            Ok(Fetch::Failed(reason)) => {
                failure.get_or_insert(reason);
                tasks.abort_all();
            }
            Err(_) => {}
        }
    }
    if let Some(outcome) = transfer::stop_outcome(stop) {
        return Err(Halt::Stopped(outcome));
    }
    match failure {
        Some(reason) => Err(Halt::Failed(reason)),
        None => Ok(()),
    }
}

async fn fetch_bytes(client: &Route, url: &Url, range: Option<(u64, u64)>, vault: &crate::vault::Vault, dress: Option<&transfer::Dress>) -> Result<Vec<u8>, String> {
    let response = crate::http::send_via(client, &client.proxy, url, |c| {
        let rb = transfer::signed_as(c.get(url.clone()), url, vault, dress);
        match range {
            Some((len, off)) => rb.header(reqwest::header::RANGE, format!("bytes={off}-{}", off + len.max(1) - 1)),
            None => rb,
        }
    })
    .await
    .map_err(|e| transfer::error_text(&e))?;
    if !response.status().is_success() {
        return Err(format!("{} {}", response.status().as_u16(), response.status().canonical_reason().unwrap_or("")).trim().to_string());
    }
    response.bytes().await.map(|b| b.to_vec()).map_err(|e| transfer::error_text(&e))
}

/// Fetches one piece into the parts folder (a temporary name, then its own), retrying like a download's source.
async fn fetch_piece(client: &Route, piece: &Piece, req: &StreamRequest, progress: &Progress, stop: &tokio::sync::watch::Receiver<u8>, parts: &Path) -> Fetch {
    let mut tries = 0;
    loop {
        if let Some(outcome) = transfer::stop_outcome(stop) {
            return Fetch::Stopped(outcome);
        }
        let mut got = 0u64;
        let attempt: Result<Vec<u8>, (bool, String)> = async {
            let build = |c: &reqwest::Client| {
                let rb = transfer::signed_as(c.get(piece.url.clone()), &piece.url, &req.vault, req.dress.as_ref());
                match piece.range {
                    Some((len, off)) => rb.header(reqwest::header::RANGE, format!("bytes={off}-{}", off + len.max(1) - 1)),
                    None => rb,
                }
            };
            let mut response = tokio::time::timeout(Duration::from_secs(30), crate::http::send_via(client, &client.proxy, &piece.url, build))
                .await
                .map_err(|_| (true, crate::language::text("error.noAnswer")))?
                .map_err(|e| (true, transfer::error_text(&e)))?;
            let status = response.status();
            if !status.is_success() {
                let retry = status.is_server_error() || status.as_u16() == 408 || status.as_u16() == 429;
                return Err((retry, format!("{} {}", status.as_u16(), status.canonical_reason().unwrap_or("")).trim().to_string()));
            }
            let mut body = Vec::new();
            loop {
                if transfer::stop_outcome(stop).is_some() {
                    return Err((false, "stopped".into()));
                }
                let chunk = tokio::time::timeout(Duration::from_secs(30), response.chunk())
                    .await
                    .map_err(|_| (true, crate::language::text("media.stoppedSending")))?
                    .map_err(|e| (true, transfer::error_text(&e)))?;
                let Some(chunk) = chunk else { break };
                body.extend_from_slice(&chunk);
                got += chunk.len() as u64;
                progress.downloaded.fetch_add(chunk.len() as u64, Ordering::SeqCst);
                // Woken early when a limit is lifted or raised.
                crate::limit::pay(&req.limits, chunk.len()).await;
            }
            Ok(body)
        }
        .await;
        match attempt {
            Ok(body) => {
                let tmp = parts.join(format!("{}.tmp", piece.file));
                let written = std::fs::write(&tmp, &body).and_then(|_| std::fs::rename(&tmp, parts.join(&piece.file)));
                return match written {
                    Ok(()) => Fetch::Done,
                    Err(e) => Fetch::Failed(crate::language::text_with("media.cantSavePiece", &[("folder", &parts.display().to_string()), ("error", &e.to_string())])),
                };
            }
            Err((retry, reason)) => {
                progress.downloaded.fetch_sub(got, Ordering::SeqCst);
                if let Some(outcome) = transfer::stop_outcome(stop) {
                    return Fetch::Stopped(outcome);
                }
                tries += 1;
                if !retry || tries > req.retries {
                    // The network, or a busy server, may pass by a later round (§11.2).
                    progress.may_pass.store(transfer::reason_may_pass(&reason), Ordering::SeqCst);
                    let hint = refusal_hint(&reason, &std::iter::once(piece.url.clone()).chain(Url::parse(&req.url).ok()).collect::<Vec<_>>());
                    return Fetch::Failed(crate::language::text_with("media.pieceFailed", &[("reason", &reason), ("hint", &hint)]));
                }
                tokio::time::sleep(Duration::from_secs((1u64 << tries.min(4)).min(10))).await;
            }
        }
    }
}

/// Joins the downloaded pieces into `dest` (MP4); a stream MP4 can't hold (AC-3 sound) becomes one `.ts` file.
fn join_parts(
    sources: &[Vec<Segment>],
    inits: &HashMap<(usize, Url, Option<(u64, u64)>), String>,
    keys: &HashMap<Url, Option<[u8; 16]>>,
    parts: &Path,
    dest: &Path,
    sound_only: bool,
    mkv: bool,
    subtitles: Vec<super::subtitles::Subtitles>,
) -> Result<PathBuf, String> {
    let read = |file: &str| std::fs::read(parts.join(file)).map_err(|e| crate::language::text_with("media.pieceMissing", &[("error", &e.to_string())]));
    let decrypted = |s: &Segment, data: Vec<u8>| -> Result<Vec<u8>, String> {
        match &s.key {
            Key::Aes128 { url, iv } => {
                let key = keys.get(url).copied().flatten().ok_or_else(|| crate::language::text("media.keyMissing"))?;
                decrypt_aes128(&data, &key, &iv.unwrap_or_else(|| hls::sequence_iv(s.sequence))).map_err(|e| e.to_string())
            }
            _ => Ok(data),
        }
    };
    let hdpart = {
        let mut n = dest.file_name().unwrap_or_default().to_os_string();
        n.push(".hdpart");
        dest.with_file_name(n)
    };
    let attempt = || -> Result<Written, JoinError> {
        let mut joiner = Joiner::new(&parts.join("spool"))?;
        if sound_only && super::join::wants_adts(dest) {
            joiner.sound_only();
        } else if sound_only {
            joiner.sound_in_mp4();
        }
        if mkv {
            joiner.mkv();
        }
        joiner.subtitles(subtitles.clone());
        for (si, segments) in sources.iter().enumerate() {
            let source = joiner.source();
            let mut current_map = None;
            for s in segments {
                if let Some((u, r)) = &s.map
                    && current_map != Some((u.clone(), *r))
                {
                    let file = inits.get(&(si, u.clone(), *r)).ok_or_else(|| JoinError::Damaged(crate::language::text("media.initMissing")))?;
                    joiner.init(source, &read(file).map_err(JoinError::Damaged)?)?;
                    current_map = Some((u.clone(), *r));
                }
                let data = decrypted(s, read(&piece_file(si, s.sequence)).map_err(JoinError::Damaged)?).map_err(JoinError::Damaged)?;
                joiner.piece(source, &data, s.discontinuity)?;
            }
        }
        joiner.finish(&hdpart)
    };
    match attempt() {
        Ok(written) => {
            // MP3 sound is saved as it came, under its own extension; AAC that ADTS can't hold stays in MP4.
            let named = super::join::named_for(dest, &written);
            let dest = crate::transfer::free_for(named, dest);
            std::fs::rename(&hdpart, &dest).map_err(|e| crate::language::text_with("error.cantNameFile", &[("file", &dest.display().to_string()), ("error", &e.to_string())]))?;
            Ok(dest)
        }
        Err(JoinError::Unsupported(what)) if sound_only => {
            let _ = std::fs::remove_file(&hdpart);
            Err(crate::language::text_with("media.soundAlone", &[("what", &what)]))
        }
        Err(JoinError::Unsupported(what)) => {
            // MP4 can't hold it: the video playlist's pieces, decrypted, one after the other, as MPEG-TS.
            let _ = std::fs::remove_file(&hdpart);
            let ts = crate::transfer::free_for(dest.with_extension("ts"), dest);
            let mut out = Vec::new();
            for s in &sources[0] {
                out.extend(decrypted(s, read(&piece_file(0, s.sequence))?)?);
            }
            std::fs::write(&ts, out).map_err(|e| crate::language::text_with("media.cantSaveTs", &[("file", &ts.display().to_string()), ("error", &e.to_string()), ("what", &what)]))?;
            Ok(ts)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&hdpart);
            Err(crate::language::text_with("media.piecesNotJoined", &[("error", &e.to_string())]))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_says_when_the_link_expired_or_is_tied_to_an_address() {
        use base64::Engine;
        let token = |claims: &str| format!("e30.{}.sig", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(claims));
        let expired = Url::parse(&format!("https://x/pl/master.m3u8?token={}", token(r#"{"exp":1000,"ip_cidr":"2a0c::/64"}"#))).unwrap();
        assert!(refusal_hint("403 Forbidden", &[expired.clone()]).contains("expired at"));
        let tied = Url::parse(&format!("https://x/a.ts?t={}", token(r#"{"exp":99999999999,"ip_cidr":"2a0c::/64"}"#))).unwrap();
        assert!(refusal_hint("403 Forbidden", &[tied]).contains("network address"));
        assert_eq!(refusal_hint("404 Not Found", &[expired]), "", "only refusals");
        assert_eq!(refusal_hint("403 Forbidden", &[Url::parse("https://x/a.ts").unwrap()]), "");
    }

    #[test]
    fn a_refusal_says_when_a_link_with_its_expiry_in_its_path_or_query_expired() {
        let hint = |status: &str, link: &str| refusal_hint(status, &[Url::parse(link).unwrap()]);
        for link in [
            "https://vod.x/exp=1700000000~acl=%2Fbf35%2F%2A~hmac=3f70/bf35/v2/playlist.m3u8?omit=opus",
            "https://vod.x/st=1600000000~exp=1700000000~hmac=3f70/a.m3u8",
            "https://sky.x/1700000000-0xa2032d6a/bf35/v2/playlist.m3u8",
            "https://sky.x/a-0xb/1700000000-0xa2032d6a/v2/playlist.m3u8",
            "https://x/a.m3u8?exp=1700000000&sig=1",
            "https://x/a.m3u8?hdnts=exp=1700000000~acl=/*~hmac=3f70",
        ] {
            for status in ["403 Forbidden", "410 Gone"] {
                assert!(hint(status, link).contains("expired at"), "{status} {link}");
            }
            assert_eq!(hint("404 Not Found", link), "", "{link}");
            assert_eq!(hint("403 Forbidden", &link.replace("1700000000", "9999999999")), "", "not expired yet: {link}");
        }
        for link in ["https://x/exp=12/a.m3u8", "https://x/a.m3u8?exp=3", "https://x/a.m3u8?rexp=1700000000", "https://x/1700000000/a.m3u8"] {
            assert_eq!(hint("403 Forbidden", link), "", "no expiry: {link}");
        }
    }

    #[test]
    fn the_sound_joined_for_an_mp3_is_not_counted_as_a_piece() {
        let parts = std::env::temp_dir().join(format!("hd-count-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&parts);
        std::fs::create_dir_all(parts.join("tracks")).unwrap();
        for (name, len) in [("0-0", 3), ("0-1", 4), ("sound.m4a", 100), ("sound.mp3", 200), ("0-2.tmp", 9), ("spool", 7)] {
            std::fs::write(parts.join(name), vec![0u8; len]).unwrap();
        }
        assert_eq!(count_parts(&parts), (2, 7), "only the pieces");
        let _ = std::fs::remove_dir_all(&parts);
    }

    #[test]
    fn stream_links_and_their_names() {
        assert!(is_stream_link("https://cdn.example.com/v/Big%20Trip/master.m3u8?token=1"));
        assert!(!is_stream_link("https://cdn.example.com/v/clip.mp4"));
        assert_eq!(stream_name("https://cdn.example.com/v/Big%20Trip/master.m3u8"), "Big Trip.mp4");
        assert_eq!(stream_name("https://cdn.example.com/shows/episode-4.m3u8"), "episode-4.mp4");
        assert_eq!(stream_name("https://www.example.com/hls/720p/index.m3u8"), "hls.mp4");
        assert_eq!(stream_name("https://www.example.com/index.m3u8"), "example.com.mp4");
        assert_eq!(parts_folder(Path::new("/d/Trip.mp4")), Path::new("/d/Trip.mp4.hdparts"));
    }

    #[test]
    fn pieces_of_another_quality_are_set_aside() {
        let parts = crate::scratch::Scratch::path("hd-versions", ".hdparts");
        std::fs::create_dir_all(&parts).unwrap();
        for f in ["0-init-0", "0-000000000000", "1-000000000000", "spool"] {
            std::fs::write(parts.join(f), b"x").unwrap();
        }
        let left = || {
            let mut v: Vec<String> = std::fs::read_dir(&parts).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            v.sort();
            v
        };
        // Pieces kept before notes were: trusted.
        set_aside_other_versions(&parts, &["variant vp9".into(), "sound en".into()]);
        assert_eq!(left(), ["0-000000000000", "0-init-0", "1-000000000000", "spool", "tracks"]);
        // The same versions: kept.
        set_aside_other_versions(&parts, &["variant vp9".into(), "sound en".into()]);
        assert_eq!(left().len(), 5);
        // Another quality: its track's pieces go, the sound's stay.
        set_aside_other_versions(&parts, &["variant h264".into(), "sound en".into()]);
        assert_eq!(left(), ["1-000000000000", "spool", "tracks"]);
        assert_eq!(std::fs::read_to_string(parts.join("tracks")).unwrap(), "variant h264\nsound en");
    }
}
