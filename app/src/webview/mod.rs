//! Pages out of sight (Part II §15): a page's player and YouTube's page, opened in the system's own web engine in a
//! window nobody sees. What each page is for lives here, once for every system: a page player's run notes what the
//! page fetched or played (`played`), a YouTube link's page says what video it plays (`describe`), and a fed
//! download's page streams its pieces (`feed::wanted`). Each system's backend only opens pages with scripts in them,
//! runs a line of script in one, closes one, and passes on what the scripts say: WKWebView on the Mac (`mac.rs`), and
//! WebKitGTK in a helper program on Linux (`linux.rs`), so the app itself starts where WebKitGTK isn't installed, and
//! WebView2 on a thread of its own on Windows (`windows.rs`).

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use hd_core::media::{feed, played, youtube};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod webkit;
#[cfg(windows)]
mod windows;

/// What the driver asks a backend to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Opens `url` out of sight, muted, keeping nothing, with `scripts` run at each document's start (in every frame,
    /// or only the top one), their messages passed on as `Event::Message`.
    Open { id: u64, url: String, scripts: Vec<String>, all_frames: bool },
    /// Runs a line of script in the page's top frame.
    Eval { id: u64, js: String },
    Close { id: u64 },
}

/// What a backend passes on to the driver.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// One line a page's script sent (through `hdmPlayed`).
    Message(u64, String),
    /// The page closed on its own (its web process ended).
    Closed(u64),
    /// The backend started as number N (`Make`'s second argument) stopped, Linux's helper ended: every page with it.
    Gone(u64),
}

/// A system's web engine, as the driver sees it.
pub trait Backend: Send {
    fn send(&mut self, command: Command) -> Result<(), String>;
}

/// Makes the system's backend, which sends its events through `events`; the number tells this start from earlier ones,
/// so a late `Gone` from a backend already replaced ends nothing.
type Make = Box<dyn Fn(Sender<Input>, u64) -> Result<Box<dyn Backend>, String> + Send>;

/// What the driver's thread waits on.
pub enum Input {
    Played(String, Sender<Vec<String>>),
    Describe(String, Sender<Option<String>>),
    Event(Event),
}

/// What the page at `url` fetched or played, one line of the catch script each: an empty list when nothing turned up
/// or the system has no web engine. Takes up to `played::WAIT_SECS`; read it with `crate::work::Job`.
pub fn played(url: &str) -> Receiver<Vec<String>> {
    let (tx, rx) = channel();
    send(Input::Played(url.to_string(), tx));
    rx
}

/// The bridge's line about the video a YouTube link names, or `None` when its page never streamed it. Takes up to
/// `youtube::WAIT_SECS`.
pub fn describe(url: &str) -> Receiver<Option<String>> {
    let (tx, rx) = channel();
    send(Input::Describe(url.to_string(), tx));
    rx
}

/// Starts the driver, which feeds each YouTube download the app made as soon as it starts, and lends the core its
/// pages out of sight, so `hdm scan` and `hdm add` run a page's player as Add Links does (called once, at launch).
pub fn start() {
    driver();
    hd_core::media::scan::lend_player(hd_core::media::scan::Player {
        played: |url| played(url).recv().unwrap_or_default(),
        describe: |url| describe(url).recv().ok().flatten(),
    });
}

fn send(input: Input) {
    let _ = driver().lock().unwrap_or_else(|e| e.into_inner()).send(input);
}

fn driver() -> &'static Mutex<Sender<Input>> {
    static DRIVER: OnceLock<Mutex<Sender<Input>>> = OnceLock::new();
    DRIVER.get_or_init(|| {
        let (tx, rx) = channel();
        let events = tx.clone();
        std::thread::Builder::new()
            .name("pages out of sight".into())
            .spawn(move || Driver::new(Box::new(system_backend), events).run(rx))
            .expect("the pages' thread");
        Mutex::new(tx)
    })
}

#[allow(unused_variables)]
fn system_backend(events: Sender<Input>, start: u64) -> Result<Box<dyn Backend>, String> {
    #[cfg(target_os = "macos")]
    return Ok(Box::new(mac::Pages::new(events)));
    #[cfg(target_os = "linux")]
    return linux::Helper::start(events, start).map(|h| Box::new(h) as Box<dyn Backend>);
    #[cfg(windows)]
    return self::windows::Pages::start(events, start).map(|p| Box::new(p) as Box<dyn Backend>);
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    return Err(hd_core::language::text("desktop.add.noEngine"));
}

/// What a page is open for.
enum Purpose {
    Played { seen: Vec<String>, answer: Sender<Vec<String>> },
    Describe { answer: Sender<Option<String>> },
    Feed { want: feed::Wanted, streaming: bool },
}

struct Page {
    purpose: Purpose,
    /// When it is closed, if it hasn't finished by then.
    end: Option<Instant>,
}

/// How often the driver asks the core for fed downloads that need their page.
const FEED_LOOK: Duration = Duration::from_millis(500);

pub struct Driver {
    make: Make,
    events: Sender<Input>,
    backend: Option<Box<dyn Backend>>,
    pages: HashMap<u64, Page>,
    next: u64,
    /// How many backends were started: the current one's number.
    started: u64,
}

impl Driver {
    pub fn new(make: Make, events: Sender<Input>) -> Driver {
        Driver { make, events, backend: None, pages: HashMap::new(), next: 1, started: 0 }
    }

    fn run(mut self, inputs: Receiver<Input>) {
        let mut looked = Instant::now() - FEED_LOOK;
        loop {
            let wait = self.pages.values().filter_map(|p| p.end).min().map(|e| e.saturating_duration_since(Instant::now()));
            let wait = wait.unwrap_or(FEED_LOOK).min(FEED_LOOK);
            match inputs.recv_timeout(wait) {
                Ok(input) => self.handle(input),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.tick(Instant::now());
            if looked.elapsed() >= FEED_LOOK {
                looked = Instant::now();
                for want in feed::wanted() {
                    self.feed(want);
                }
            }
        }
    }

    pub fn handle(&mut self, input: Input) {
        match input {
            Input::Played(url, answer) => {
                let scripts = vec![played::CATCH_SCRIPT.to_string()];
                let end = Instant::now() + Duration::from_secs(played::WAIT_SECS);
                if self.open(&url, scripts, true, Page { purpose: Purpose::Played { seen: Vec::new(), answer: answer.clone() }, end: Some(end) }).is_err() {
                    let _ = answer.send(Vec::new());
                }
            }
            Input::Describe(url, answer) => {
                let Some(video) = youtube::video_id(&url) else {
                    let _ = answer.send(None);
                    return;
                };
                let page = Page { purpose: Purpose::Describe { answer: answer.clone() }, end: Some(youtube_end()) };
                if self.open(&youtube::watch_url(&video), youtube_scripts(), false, page).is_err() {
                    let _ = answer.send(None);
                }
            }
            Input::Event(Event::Message(id, line)) => self.message(id, &line),
            // Its web process ended, but the backend still holds its window and view: closed too.
            Input::Event(Event::Closed(id)) => self.finish(id, Some(hd_core::language::text("youtube.playerNoStart")), true),
            Input::Event(Event::Gone(start)) => {
                if start == self.started {
                    self.lost();
                }
            }
        }
    }

    /// Opens a page for a fed download that has just started (`feed::wanted` hands each out once per start).
    pub fn feed(&mut self, want: feed::Wanted) {
        let address = want.page.clone();
        let id = want.feed.clone();
        let page = Page { purpose: Purpose::Feed { want, streaming: false }, end: Some(youtube_end()) };
        if let Err(e) = self.open(&address, youtube_scripts(), false, page) {
            let _ = feed::end(&id, Some(e));
        }
    }

    /// Closes the pages whose time is up: a page player's run gives what it saw, a YouTube page that never started
    /// its video says so.
    pub fn tick(&mut self, now: Instant) {
        let due: Vec<u64> = self.pages.iter().filter(|(_, p)| p.end.is_some_and(|e| e <= now)).map(|(id, _)| *id).collect();
        for id in due {
            self.finish(id, Some(hd_core::language::text("youtube.playerNoStart")), true);
        }
    }

    pub fn open_pages(&self) -> usize {
        self.pages.len()
    }

    fn open(&mut self, url: &str, scripts: Vec<String>, all_frames: bool, page: Page) -> Result<(), String> {
        if self.backend.is_none() {
            self.started += 1;
            match (self.make)(self.events.clone(), self.started) {
                Ok(b) => self.backend = Some(b),
                Err(e) => {
                    eprintln!("Pages out of sight: {e}");
                    return Err(e);
                }
            }
        }
        let id = self.next;
        self.next += 1;
        self.command(Command::Open { id, url: url.to_string(), scripts, all_frames })?;
        self.pages.insert(id, page);
        Ok(())
    }

    fn command(&mut self, command: Command) -> Result<(), String> {
        let Some(backend) = self.backend.as_mut() else { return Err(hd_core::language::text("desktop.add.noEngine")) };
        let sent = backend.send(command);
        if sent.is_err() {
            self.lost();
        }
        sent
    }

    /// The backend stopped: every page it had ends, and the next page starts a new one.
    fn lost(&mut self) {
        self.backend = None;
        let ids: Vec<u64> = self.pages.keys().copied().collect();
        for id in ids {
            self.finish(id, Some(hd_core::language::text("youtube.playerNoStart")), false);
        }
    }

    fn message(&mut self, id: u64, line: &str) {
        let Some(page) = self.pages.get_mut(&id) else { return };
        match &mut page.purpose {
            Purpose::Played { seen, .. } => {
                if seen.iter().any(|s| s == line) {
                    return;
                }
                let first = !seen.iter().any(|s| is_playlist(s));
                seen.push(line.to_string());
                // Once a playlist turned up, its other qualities and sound follow within moments.
                if first && is_playlist(line) {
                    let soon = Instant::now() + Duration::from_millis(played::AFTER_PLAYLIST_MS);
                    page.end = Some(page.end.map_or(soon, |e| e.min(soon)));
                }
            }
            Purpose::Describe { answer } => {
                if kind(line).as_deref() == Some("video") {
                    let _ = answer.send(Some(line.to_string()));
                    self.close(id);
                }
            }
            Purpose::Feed { want, streaming } => {
                let want = want.clone();
                let Ok(json) = serde_json::from_str::<serde_json::Value>(line) else { return };
                match json.get("hdm").and_then(|k| k.as_str()) {
                    Some("video") if !*streaming => {
                        *streaming = true;
                        // The pieces' own pace: the core fails a feed that sends nothing for 90 seconds.
                        page.end = None;
                        if let Some(size) = youtube::size(line, want.sound_only, want.lines) {
                            feed::expect(&want.feed, size);
                        }
                        let _ = self.command(Command::Eval { id, js: format!("__hdmYouTube.download({}, {})", want.sound_only, want.lines) });
                    }
                    Some("piece") => {
                        let (Some(ack), Some(data)) = (json.get("ack").and_then(|a| a.as_str()), json.get("data").and_then(|d| d.as_str())) else {
                            return;
                        };
                        let track = json.get("track").and_then(|t| t.as_u64()).unwrap_or(0) as usize;
                        let init = json.get("init").and_then(|i| i.as_bool()).unwrap_or(false);
                        let put = feed::put_base64(&want.feed, track, init, data);
                        let quoted = serde_json::to_string(ack).unwrap_or_else(|_| "\"\"".into());
                        let _ = self.command(Command::Eval { id, js: format!("__hdmYouTube.ack({quoted}, {})", put.is_ok()) });
                        // The page stops at a refused piece. Paused, cancelled or gone, the download needs nothing
                        // more; otherwise (its file couldn't be written) it fails now, saying why.
                        if let Err(e) = put {
                            if let Some(reason) = piece_failure(&e) {
                                let _ = feed::end(&want.feed, Some(reason));
                            }
                            self.close(id);
                        }
                    }
                    Some("done") => {
                        let error = json.get("error").and_then(|e| e.as_str()).filter(|e| !e.is_empty()).map(str::to_string);
                        let stopped = json.get("stopped").and_then(|s| s.as_bool()).unwrap_or(false);
                        match error {
                            Some(e) => {
                                let _ = feed::end(&want.feed, Some(e));
                            }
                            None if !stopped => {
                                let _ = feed::end(&want.feed, None);
                            }
                            None => {}
                        }
                        self.close(id);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Ends a page that didn't finish: a page player's run gives what it saw, Add Links hears the video didn't play,
    /// a fed download is told why (`failed`). `close`: the backend still has the page open.
    fn finish(&mut self, id: u64, failed: Option<String>, close: bool) {
        let Some(page) = self.pages.remove(&id) else { return };
        match page.purpose {
            Purpose::Played { seen, answer } => {
                eprintln!("Pages out of sight: page {id} (a page's player) saw {} addresses", seen.len());
                let _ = answer.send(seen);
            }
            Purpose::Describe { answer } => {
                eprintln!("Pages out of sight: page {id} (a YouTube link) didn't play its video");
                let _ = answer.send(None);
            }
            Purpose::Feed { want, .. } => {
                eprintln!("Pages out of sight: page {id} (feeding {}) ended: {failed:?}", want.feed);
                if let Some(failed) = failed {
                    let _ = feed::end(&want.feed, Some(failed));
                }
            }
        }
        if close {
            let _ = self.command(Command::Close { id });
        }
    }

    /// Closes a page that has done its work.
    fn close(&mut self, id: u64) {
        if let Some(page) = self.pages.remove(&id) {
            let what = match page.purpose {
                Purpose::Played { .. } => "a page's player",
                Purpose::Describe { .. } => "a YouTube link: its video is listed",
                Purpose::Feed { .. } => "feeding a download: done",
            };
            eprintln!("Pages out of sight: page {id} ({what})");
            let _ = self.command(Command::Close { id });
        }
    }
}

/// Why a fed download fails when its piece was refused: `None` when it was paused, cancelled or gone (or hasn't
/// started), which needs nothing more.
fn piece_failure(error: &str) -> Option<String> {
    (error != feed::STOPPED && error != feed::WAITING).then(|| error.to_string())
}

fn youtube_scripts() -> Vec<String> {
    vec![youtube::SCRIPT.to_string(), youtube::BRIDGE.to_string()]
}

fn youtube_end() -> Instant {
    Instant::now() + Duration::from_secs(youtube::WAIT_SECS)
}

fn is_playlist(line: &str) -> bool {
    played::parse(line).is_some_and(|s| played::is_playlist(&s.url, &s.mime))
}

fn kind(line: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    Some(v.get("hdm")?.as_str()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// A backend that notes what it was asked.
    struct Fake(Arc<Mutex<Vec<Command>>>);
    impl Backend for Fake {
        fn send(&mut self, command: Command) -> Result<(), String> {
            self.0.lock().unwrap().push(command);
            Ok(())
        }
    }

    fn driver() -> (Driver, Arc<Mutex<Vec<Command>>>) {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let s = sent.clone();
        let (events, _) = channel();
        (Driver::new(Box::new(move |_, _| Ok(Box::new(Fake(s.clone())) as Box<dyn Backend>)), events), sent)
    }

    fn line(url: &str, mime: &str) -> String {
        format!(r#"{{"url":"{url}","mime":"{mime}","frame":"https://player.example.com/1"}}"#)
    }

    #[test]
    fn a_page_players_run_gives_what_it_saw_once_and_ends_soon_after_a_playlist() {
        let (mut d, sent) = driver();
        let (tx, rx) = channel();
        d.handle(Input::Played("https://vimeo.com/1".into(), tx));
        assert!(matches!(&sent.lock().unwrap()[0], Command::Open { id: 1, url, all_frames: true, scripts } if url == "https://vimeo.com/1" && scripts[0] == played::CATCH_SCRIPT));
        let clip = line("https://cdn.example.com/a.mp4", "element");
        let list = line("https://cdn.example.com/master.m3u8", "application/vnd.apple.mpegurl");
        for l in [&clip, &clip, &list] {
            d.handle(Input::Event(Event::Message(1, l.clone())));
        }
        // Not yet: 1.5 s after the playlist, not 15 s.
        d.tick(Instant::now());
        assert!(rx.try_recv().is_err());
        d.tick(Instant::now() + Duration::from_millis(played::AFTER_PLAYLIST_MS + 50));
        assert_eq!(rx.try_recv().unwrap(), vec![clip, list]);
        assert_eq!(sent.lock().unwrap().last(), Some(&Command::Close { id: 1 }));
        assert_eq!(d.open_pages(), 0);
    }

    #[test]
    fn a_youtube_link_opens_its_watch_page_and_answers_with_the_bridges_video() {
        let (mut d, sent) = driver();
        let (tx, rx) = channel();
        d.handle(Input::Describe("https://youtu.be/aqz-KE-bpKQ?t=3".into(), tx));
        assert!(matches!(&sent.lock().unwrap()[0], Command::Open { url, all_frames: false, scripts, .. } if url == "https://www.youtube.com/watch?v=aqz-KE-bpKQ" && scripts.len() == 2));
        d.handle(Input::Event(Event::Message(1, r#"{"hdm":"piece"}"#.into())));
        assert!(rx.try_recv().is_err());
        let video = r#"{"hdm":"video","hls":"","video":{"id":"aqz-KE-bpKQ"}}"#;
        d.handle(Input::Event(Event::Message(1, video.into())));
        assert_eq!(rx.try_recv().unwrap().as_deref(), Some(video));
        assert_eq!(sent.lock().unwrap().last(), Some(&Command::Close { id: 1 }));
    }

    #[test]
    fn a_youtube_page_that_never_plays_or_closes_answers_none() {
        let (mut d, _) = driver();
        let (tx, rx) = channel();
        d.handle(Input::Describe("https://www.youtube.com/watch?v=aqz-KE-bpKQ".into(), tx));
        d.tick(Instant::now() + Duration::from_secs(youtube::WAIT_SECS + 1));
        assert_eq!(rx.try_recv().unwrap(), None);
        let (tx, rx) = channel();
        d.handle(Input::Describe("https://www.youtube.com/watch?v=aqz-KE-bpKQ".into(), tx));
        d.handle(Input::Event(Event::Gone(1)));
        assert_eq!(rx.try_recv().unwrap(), None);
        let (tx, rx) = channel();
        d.handle(Input::Describe("https://example.com/not-youtube".into(), tx));
        assert_eq!(rx.try_recv().unwrap(), None);
    }

    #[test]
    fn without_a_web_engine_every_question_still_gets_its_answer() {
        let (events, _) = channel();
        let mut d = Driver::new(Box::new(|_, _| Err("no engine".into())), events);
        let (tx, rx) = channel();
        d.handle(Input::Played("https://vimeo.com/1".into(), tx));
        assert_eq!(rx.try_recv().unwrap(), Vec::<String>::new());
        let (tx, rx) = channel();
        d.handle(Input::Describe("https://youtu.be/aqz-KE-bpKQ".into(), tx));
        assert_eq!(rx.try_recv().unwrap(), None);
        assert_eq!(d.open_pages(), 0);
    }

    #[test]
    fn a_fed_downloads_page_starts_the_download_and_acks_each_piece() {
        let (mut d, sent) = driver();
        let want = feed::Wanted { feed: youtube::feed_id("aqz-KE-bpKQ"), page: youtube::watch_url("aqz-KE-bpKQ"), sound_only: true, lines: 720 };
        d.feed(want);
        d.handle(Input::Event(Event::Message(1, r#"{"hdm":"video","hls":"","video":{"id":"aqz-KE-bpKQ","sound":30}}"#.into())));
        assert_eq!(sent.lock().unwrap().last(), Some(&Command::Eval { id: 1, js: "__hdmYouTube.download(true, 720)".into() }));
        // Streaming: no 45-second limit any more.
        d.tick(Instant::now() + Duration::from_secs(youtube::WAIT_SECS + 1));
        assert_eq!(d.open_pages(), 1);
        // A piece for a feed the core doesn't know (nothing started it here) is refused: the page stops.
        d.handle(Input::Event(Event::Message(1, r#"{"hdm":"piece","ack":"a\"1","track":0,"init":true,"data":"AAAA"}"#.into())));
        let sent = sent.lock().unwrap();
        assert_eq!(sent[sent.len() - 2], Command::Eval { id: 1, js: r#"__hdmYouTube.ack("a\"1", false)"#.into() });
        assert_eq!(sent.last(), Some(&Command::Close { id: 1 }));
        assert_eq!(d.open_pages(), 0);
    }

    #[test]
    fn a_refused_piece_fails_its_download_only_when_something_went_wrong() {
        assert_eq!(piece_failure(feed::STOPPED), None);
        assert_eq!(piece_failure(feed::WAITING), None);
        assert_eq!(piece_failure("No room left on the disk").as_deref(), Some("No room left on the disk"));
    }

    #[test]
    fn a_page_whose_web_process_ended_is_closed_in_the_backend_too() {
        let (mut d, sent) = driver();
        let (tx, rx) = channel();
        d.handle(Input::Describe("https://www.youtube.com/watch?v=aqz-KE-bpKQ".into(), tx));
        d.handle(Input::Event(Event::Closed(1)));
        assert_eq!(rx.try_recv().unwrap(), None);
        assert_eq!(sent.lock().unwrap().last(), Some(&Command::Close { id: 1 }));
        assert_eq!(d.open_pages(), 0);
    }

    #[test]
    fn a_late_gone_from_a_replaced_backend_ends_nothing() {
        let starts = Arc::new(Mutex::new(Vec::new()));
        let s = starts.clone();
        let (events, _) = channel();
        // The first backend refuses its second command (it died); the next one works.
        let mut d = Driver::new(
            Box::new(move |_, n| {
                s.lock().unwrap().push(n);
                Ok(Box::new(Dying(n == 1, 0)) as Box<dyn Backend>)
            }),
            events,
        );
        let (tx, _rx1) = channel();
        d.handle(Input::Describe("https://youtu.be/aqz-KE-bpKQ".into(), tx));
        let (tx, _rx2) = channel();
        d.handle(Input::Describe("https://youtu.be/aqz-KE-bpKQ".into(), tx));
        let (tx, rx3) = channel();
        d.handle(Input::Describe("https://youtu.be/aqz-KE-bpKQ".into(), tx));
        assert_eq!(*starts.lock().unwrap(), vec![1, 2]);
        let open = d.open_pages();
        d.handle(Input::Event(Event::Gone(1)));
        assert_eq!(d.open_pages(), open);
        assert!(rx3.try_recv().is_err());
        d.handle(Input::Event(Event::Gone(2)));
        assert_eq!(d.open_pages(), 0);
        assert_eq!(rx3.try_recv().unwrap(), None);
    }

    #[test]
    fn a_streaming_page_ends_when_its_backend_refuses_a_command() {
        let (events, _) = channel();
        let mut d = Driver::new(Box::new(|_, n| Ok(Box::new(Dying(n == 1, 0)) as Box<dyn Backend>)), events);
        d.feed(feed::Wanted { feed: youtube::feed_id("aqz-KE-bpKQ"), page: youtube::watch_url("aqz-KE-bpKQ"), sound_only: false, lines: 0 });
        assert_eq!(d.open_pages(), 1);
        // Its video turns up, and the backend refuses the download's start: the page has no time limit any more,
        // so only the refusal can end it.
        d.handle(Input::Event(Event::Message(1, r#"{"hdm":"video","hls":"","video":{"id":"aqz-KE-bpKQ"}}"#.into())));
        assert_eq!(d.open_pages(), 0);
    }

    /// A backend that, when `dies`, refuses everything after its first command.
    struct Dying(bool, usize);
    impl Backend for Dying {
        fn send(&mut self, _: Command) -> Result<(), String> {
            self.1 += 1;
            if self.0 && self.1 > 1 { Err("gone".into()) } else { Ok(()) }
        }
    }
}
