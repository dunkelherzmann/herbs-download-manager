//! Streams the browser fetches itself and hands over piece by piece (SPECIFICATION.md §15): YouTube streams a video
//! only through its own player's protocol, so the browser extension downloads it in YouTube's page and sends each
//! piece here. Such a download's link is `hdm-feed:<id>?size=<bytes>`; while it runs, `put` stores each piece of
//! each track (0 the picture, 1 the sound) in its `.hdparts` folder, in order, and `end` says it's complete, after
//! which the tracks are joined into one MP4 like any stream's. A whole file a page holds (a video it decrypted itself,
//! as WhatsApp Web plays them) is fed the same way under an id starting with `WHOLE`: its pieces, all on track 0, are
//! the file as it is, saved without joining.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use super::join::{Joiner, Written};
use crate::transfer::{Outcome, Progress};

/// The scheme of a fed download's link.
pub const SCHEME: &str = "hdm-feed:";

/// How long a fed download waits for the browser's next piece before it fails: the tab was closed, or the browser
/// stopped (a resumed download, which only its page can feed again).
const SILENCE: Duration = Duration::from_secs(90);

/// The start of a fed download's id whose pieces are one whole file, kept as it is.
pub const WHOLE: &str = "file-";

/// The browser's answer when a piece can't be taken.
pub const STOPPED: &str = "stopped";
pub const WAITING: &str = "waiting";

struct Feed {
    parts: PathBuf,
    received: AtomicU64,
    /// What the download asked for (its sound only, the picture's most lines), for the app that feeds it itself.
    choice: super::StreamChoice,
    /// Whether the app took it to feed (`wanted`).
    claimed: std::sync::atomic::AtomicBool,
    /// The size the feeder expects, once it knows (0 when not told).
    expected: AtomicU64,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Each track's pieces' lengths, in order; its start section (init) apart.
    lengths: Vec<Vec<u64>>,
    has_init: Vec<bool>,
    ended: bool,
    failed: Option<String>,
    stopped: bool,
    last: Option<Instant>,
}

static FEEDS: LazyLock<Mutex<HashMap<String, Arc<Feed>>>> = LazyLock::new(Default::default);
/// Fed downloads paused or deleted before their engine began, so before they had a feed: the browser's pieces are told
/// to stop at once instead of to wait (it would keep offering them for a minute). Each leaves when its download runs.
static STOPPED_EARLY: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

/// A fed download was paused or deleted: if it has no feed yet, the browser's pieces are told to stop (one that runs
/// stops its own feed). Does nothing for other links.
pub fn stop(url: &str) {
    if !is_feed_link(url) {
        return;
    }
    let (id, _) = parse(url);
    if !FEEDS.lock().unwrap().contains_key(&id) {
        STOPPED_EARLY.lock().unwrap().insert(id);
    }
}

/// A fed download was started again: until its engine begins, the browser's pieces wait instead of stopping.
pub fn started(url: &str) {
    if is_feed_link(url) {
        STOPPED_EARLY.lock().unwrap().remove(&parse(url).0);
    }
}

/// Whether a link is a fed download's.
pub fn is_feed_link(url: &str) -> bool {
    url.starts_with(SCHEME)
}

/// A fed download's link for the browser's id and the size it expects.
pub fn link(id: &str, size: Option<u64>) -> String {
    let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(64).collect();
    match size {
        Some(s) => format!("{SCHEME}{id}?size={s}"),
        None => format!("{SCHEME}{id}"),
    }
}

fn parse(url: &str) -> (String, Option<u64>) {
    let rest = url.strip_prefix(SCHEME).unwrap_or(url);
    let (id, query) = rest.split_once('?').unwrap_or((rest, ""));
    let size = query.split('&').find_map(|p| p.strip_prefix("size=")).and_then(|s| s.parse().ok());
    (id.to_string(), size)
}

fn track_file(parts: &Path, track: usize, init: bool) -> PathBuf {
    parts.join(if init { format!("feed-{track}-init") } else { format!("feed-{track}") })
}

/// A fed download the app feeds itself: a video it opens out of sight (`super::youtube`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub feed: String,
    /// The page to open.
    pub page: String,
    pub sound_only: bool,
    /// The picture's most lines (0 for the best).
    pub lines: u32,
}

/// The app's own fed downloads that have started and that nothing feeds yet, each handed out once per start.
pub fn wanted() -> Vec<Wanted> {
    let feeds = FEEDS.lock().unwrap();
    let mut out = Vec::new();
    for (id, feed) in feeds.iter() {
        let Some(video) = super::youtube::video_of_feed(id) else { continue };
        if feed.claimed.swap(true, Ordering::SeqCst) {
            continue;
        }
        out.push(Wanted { feed: id.clone(), page: super::youtube::watch_url(&video), sound_only: feed.choice.sound_only, lines: feed.choice.quality.unwrap_or(0) });
    }
    out
}

/// The size the feeder will send in all, once it knows (a sound-only download is smaller than the size listed).
pub fn expect(id: &str, size: u64) {
    if let Some(feed) = FEEDS.lock().unwrap().get(id) {
        feed.expected.store(size, Ordering::SeqCst);
    }
}

/// Stores one piece of a running fed download. Errors: `STOPPED` (paused, cancelled or gone: the browser stops),
/// `WAITING` (not started yet: the browser asks again shortly), or what went wrong.
pub fn put(id: &str, track: usize, init: bool, data: &[u8]) -> Result<(), String> {
    if track > 3 {
        return Err(crate::language::text("media.feed.noTrack"));
    }
    let Some(feed) = FEEDS.lock().unwrap().get(id).cloned() else {
        return Err(if STOPPED_EARLY.lock().unwrap().contains(id) { STOPPED } else { WAITING }.into());
    };
    let mut state = feed.state.lock().unwrap();
    if state.stopped || state.failed.is_some() {
        return Err(STOPPED.into());
    }
    if state.lengths.len() <= track {
        state.lengths.resize(track + 1, Vec::new());
        state.has_init.resize(track + 1, false);
    }
    let path = track_file(&feed.parts, track, init);
    let mut file = std::fs::OpenOptions::new().create(true).append(!init).write(true).truncate(init).open(&path).map_err(|e| crate::language::text_with("media.feed.cantKeep", &[("error", &e.to_string())]))?;
    file.write_all(data).map_err(|e| crate::language::text_with("media.feed.cantKeep", &[("error", &e.to_string())]))?;
    if init {
        state.has_init[track] = true;
    } else {
        state.lengths[track].push(data.len() as u64);
    }
    state.last = Some(Instant::now());
    feed.received.fetch_add(data.len() as u64, Ordering::SeqCst);
    Ok(())
}

/// `put` with the piece in base64, as a page sends it.
pub fn put_base64(id: &str, track: usize, init: bool, data: &str) -> Result<(), String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(data.as_bytes()).map_err(|e| crate::language::text_with("media.feed.broken", &[("error", &e.to_string())]))?;
    put(id, track, init, &bytes)
}

/// The browser has sent every piece (`failed`: it couldn't, and why).
pub fn end(id: &str, failed: Option<String>) -> Result<(), String> {
    let Some(feed) = FEEDS.lock().unwrap().get(id).cloned() else { return Err(STOPPED.into()) };
    let mut state = feed.state.lock().unwrap();
    if state.stopped {
        return Err(STOPPED.into());
    }
    match failed {
        Some(reason) => state.failed = Some(reason),
        None => state.ended = true,
    }
    Ok(())
}

/// Runs a fed download into `folder/name`: waits for the browser's pieces, then joins them.
pub async fn run(url: &str, folder: &Path, name: &str, choice: &super::StreamChoice, progress: &Progress, stop: &tokio::sync::watch::Receiver<u8>) -> Outcome {
    let (id, size) = parse(url);
    let dest = folder.join(name);
    let parts = super::download::parts_folder(&dest);
    // A fed download can't continue where it stopped: its pieces come from the page, which starts again.
    let _ = std::fs::remove_dir_all(&parts);
    if let Err(e) = std::fs::create_dir_all(&parts) {
        return Outcome::Failed(crate::language::text_with("error.cantMakePath", &[("path", &parts.display().to_string()), ("error", &e.to_string())]));
    }
    progress.resumable.store(false, Ordering::SeqCst);
    // The page streams it to the app as one connection.
    progress.allowed.store(1, Ordering::SeqCst);
    if let Some(s) = size {
        progress.size.store(s, Ordering::SeqCst);
    }
    let feed = Arc::new(Feed {
        parts: parts.clone(),
        received: AtomicU64::new(0),
        choice: choice.clone(),
        claimed: Default::default(),
        expected: AtomicU64::new(0),
        state: Mutex::new(State { last: Some(Instant::now()), ..Default::default() }) });
    FEEDS.lock().unwrap().insert(id.clone(), feed.clone());
    STOPPED_EARLY.lock().unwrap().remove(&id);
    let forget = || {
        FEEDS.lock().unwrap().remove(&id);
    };
    loop {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let received = feed.received.load(Ordering::SeqCst);
        if received > 0 && progress.active.swap(1, Ordering::SeqCst) == 0 {
            progress.peak.fetch_max(1, Ordering::SeqCst);
        }
        progress.downloaded.store(received, Ordering::SeqCst);
        let expected = feed.expected.load(Ordering::SeqCst);
        if expected > 0 {
            progress.size.store(expected, Ordering::SeqCst);
        }
        // Paused or cancelled: the feed stays known as stopped, so the browser's next piece is told to stop.
        if let Some(outcome) = crate::transfer::stop_outcome(stop) {
            feed.state.lock().unwrap().stopped = true;
            let _ = std::fs::remove_dir_all(&parts);
            return outcome;
        }
        let state = feed.state.lock().unwrap();
        if let Some(reason) = &state.failed {
            let reason = reason.clone();
            drop(state);
            forget();
            let _ = std::fs::remove_dir_all(&parts);
            return Outcome::Failed(reason);
        }
        if state.ended {
            break;
        }
        if state.last.is_some_and(|t| t.elapsed() > SILENCE) {
            drop(state);
            feed.state.lock().unwrap().stopped = true;
            let _ = std::fs::remove_dir_all(&parts);
            return Outcome::Failed(crate::language::text("media.feed.browserStopped"));
        }
    }
    forget();
    progress.active.store(0, Ordering::SeqCst);
    progress.finishing.store(true, Ordering::SeqCst);
    let (lengths, has_init) = {
        let s = feed.state.lock().unwrap();
        (s.lengths.clone(), s.has_init.clone())
    };
    let whole = id.starts_with(WHOLE);
    let mkv = choice.mkv;
    // MP3 chosen: the sound is joined in the pieces folder and made an MP3 there, as for a stream the app fetches
    // itself (download.rs), so only the MP3 is given the name.
    let mp3 = choice.mp3 && !whole;
    let into = if mp3 { parts.join("sound.m4a") } else { dest.clone() };
    let parts2 = parts.clone();
    let joined = tokio::task::spawn_blocking(move || if whole { keep_whole(&parts2, &into, &lengths) } else { join(&parts2, &into, &lengths, &has_init, mkv, mp3) }).await;
    let joined = match joined {
        Ok(Ok(path)) => path,
        Ok(Err(e)) => return Outcome::Failed(e),
        Err(e) => return Outcome::Failed(crate::language::text_with("media.piecesNotJoined", &[("error", &e.to_string())])),
    };
    if !mp3 {
        return Outcome::Finished(joined);
    }
    match super::download::as_mp3(joined, &dest.with_extension("mp3"), &parts, stop, false).await {
        Ok(Some(saved)) => {
            let _ = std::fs::remove_dir_all(&parts);
            Outcome::Finished(saved)
        }
        // Stopped while it was made: a fed download starts again from the page, so its pieces go too.
        Ok(None) => {
            let _ = std::fs::remove_dir_all(&parts);
            crate::transfer::stop_outcome(stop).unwrap_or(Outcome::Paused)
        }
        Err(e) => Outcome::Failed(e),
    }
}

/// Keeps a whole file's pieces (track 0, already stored in order) as `dest`, then removes the pieces' folder.
fn keep_whole(parts: &Path, dest: &Path, lengths: &[Vec<u64>]) -> Result<PathBuf, String> {
    if lengths.len() != 1 || lengths[0].is_empty() {
        return Err(crate::language::text("media.feed.nothing"));
    }
    let dest = crate::transfer::free_for(dest.to_path_buf(), dest);
    std::fs::rename(track_file(parts, 0, false), &dest).map_err(|e| crate::language::text_with("error.cantNameFile", &[("file", &dest.display().to_string()), ("error", &e.to_string())]))?;
    let _ = std::fs::remove_dir_all(parts);
    Ok(dest)
}

/// Joins the stored tracks into `dest` (an `.aac` when there's only sound, an `.m4a` when `dest` asks for MP4 sound; Matroska with `mkv`), then removes the
/// pieces, unless `keep` (the sound is joined inside them, to be made an MP3).
fn join(parts: &Path, dest: &Path, lengths: &[Vec<u64>], has_init: &[bool], mkv: bool, keep: bool) -> Result<PathBuf, String> {
    use std::io::Read;
    let hdpart = {
        let mut n = dest.file_name().unwrap_or_default().to_os_string();
        n.push(".hdpart");
        dest.with_file_name(n)
    };
    let attempt = || -> Result<Written, String> {
        let mut joiner = Joiner::new(&parts.join("spool")).map_err(|e| e.to_string())?;
        let tracks: Vec<usize> = (0..lengths.len()).filter(|&t| !lengths[t].is_empty()).collect();
        if tracks.is_empty() {
            return Err(crate::language::text("media.feed.nothing"));
        }
        if tracks == [1] && super::join::wants_mp4_sound(dest) {
            joiner.sound_in_mp4();
        } else if tracks == [1] {
            joiner.sound_only();
        }
        if mkv {
            joiner.mkv();
        }
        for &t in &tracks {
            let source = joiner.source();
            if has_init.get(t).copied().unwrap_or(false) {
                let init = std::fs::read(track_file(parts, t, true)).map_err(|e| crate::language::text_with("media.feed.startMissing", &[("error", &e.to_string())]))?;
                joiner.init(source, &init).map_err(|e| e.to_string())?;
            }
            let mut file = std::fs::File::open(track_file(parts, t, false)).map_err(|e| crate::language::text_with("media.feed.piecesMissing", &[("error", &e.to_string())]))?;
            for &len in &lengths[t] {
                let mut piece = vec![0u8; len as usize];
                file.read_exact(&mut piece).map_err(|e| crate::language::text_with("media.pieceMissing", &[("error", &e.to_string())]))?;
                joiner.piece(source, &piece, false).map_err(|e| e.to_string())?;
            }
        }
        joiner.finish(&hdpart).map_err(|e| e.to_string())
    };
    match attempt() {
        Ok(written) => {
            // MP3 sound is saved as it came, under its own extension; AAC that ADTS can't hold stays in MP4.
            let named = super::join::named_for(dest, &written);
            let dest = crate::transfer::free_for(named, dest);
            std::fs::rename(&hdpart, &dest).map_err(|e| crate::language::text_with("error.cantNameFile", &[("file", &dest.display().to_string()), ("error", &e.to_string())]))?;
            if !keep {
                let _ = std::fs::remove_dir_all(parts);
            }
            Ok(dest)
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
    fn links_carry_the_id_and_size() {
        assert_eq!(link("ab-1_2", Some(42)), "hdm-feed:ab-1_2?size=42");
        assert_eq!(link("a/b?c", None), "hdm-feed:abc");
        assert_eq!(parse("hdm-feed:ab?size=42"), ("ab".to_string(), Some(42)));
        assert!(is_feed_link("hdm-feed:x") && !is_feed_link("https://x"));
    }

    #[test]
    fn a_whole_file_with_nothing_received_fails() {
        let dir = std::env::temp_dir().join(format!("hd-feed-whole-{}", std::process::id()));
        let dest = dir.join("Nothing.mp4");
        assert_eq!(keep_whole(&dir, &dest, &[]), Err("Nothing was received".into()));
        assert_eq!(keep_whole(&dir, &dest, &[vec![]]), Err("Nothing was received".into()), "a track with no pieces");
        assert!(!dest.exists());
    }

    #[test]
    fn a_piece_for_a_download_not_running_waits() {
        assert_eq!(put("nobody", 0, false, b"x"), Err(WAITING.into()));
        assert_eq!(end("nobody", None), Err(STOPPED.into()));
    }
}
