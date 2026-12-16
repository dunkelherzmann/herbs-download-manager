//! Pages out of sight on the Mac: WKWebView, each in a window nobody sees (as the old Mac app's PagePlayer.swift and
//! YouTubePage.swift did). WebKit lives on the main thread: the driver's commands go there through the main queue,
//! which AppKit's run loop drains whether or not the app's window is drawn.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};

use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSBackingStoreType, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSURL, NSURLRequest};
use objc2_web_kit::{
    WKAudiovisualMediaTypes, WKInactiveSchedulingPolicy, WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate,
    WKNavigationResponse, WKNavigationResponsePolicy, WKScriptMessage, WKScriptMessageHandler, WKUserContentController,
    WKUserScript, WKUserScriptInjectionTime, WKWebView, WKWebViewConfiguration, WKWebsiteDataStore,
};

use super::{Backend, Command, Event, Input, webkit};

/// The name the scripts post to (`webkit.messageHandlers.hdmPlayed`).
const HANDLER: &str = "hdmPlayed";
/// Named as Safari: a web view's own name leaves out "Version/… Safari/…", and sites such as Vimeo then send no
/// player at all.
const SAFARI: &str = "Version/18.0 Safari/605.1.15";

static EVENTS: OnceLock<Mutex<Sender<Input>>> = OnceLock::new();

fn event(e: Event) {
    if let Some(events) = EVENTS.get() {
        let _ = events.lock().unwrap_or_else(|e| e.into_inner()).send(Input::Event(e));
    }
}

pub struct Pages;

impl Pages {
    pub fn new(events: Sender<Input>) -> Pages {
        let _ = EVENTS.set(Mutex::new(events));
        Pages
    }
}

impl Backend for Pages {
    fn send(&mut self, command: Command) -> Result<(), String> {
        DispatchQueue::main().exec_async(move || {
            let mtm = MainThreadMarker::new().expect("the main queue runs on the main thread");
            run(command, mtm);
        });
        Ok(())
    }
}

struct Page {
    view: Retained<WKWebView>,
    window: Retained<NSWindow>,
    /// Kept for as long as the page: the view holds its delegate weakly.
    _handler: Retained<Handler>,
}

thread_local! {
    static PAGES: RefCell<HashMap<u64, Page>> = RefCell::default();
}

fn run(command: Command, mtm: MainThreadMarker) {
    match command {
        Command::Open { id, url, scripts, all_frames } => {
            let page = open(id, &url, &page_scripts(scripts), all_frames, mtm);
            PAGES.with(|p| p.borrow_mut().insert(id, page));
        }
        Command::Eval { id, js } => PAGES.with(|p| {
            if let Some(page) = p.borrow().get(&id) {
                unsafe { page.view.evaluateJavaScript_completionHandler(&NSString::from_str(&js), None) };
            }
        }),
        Command::Close { id } => {
            // Taken out first: closing can call back into the page's handlers.
            let page = PAGES.with(|p| p.borrow_mut().remove(&id));
            if let Some(page) = page {
                close(page);
            }
        }
    }
}

fn open(id: u64, url: &str, scripts: &[String], all_frames: bool, mtm: MainThreadMarker) -> Page {
    let handler = Handler::new(id, mtm);
    let view = unsafe {
        let config = WKWebViewConfiguration::new(mtm);
        // A view of its own that keeps nothing: no cookies or cache shared with anything.
        config.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(mtm));
        config.setMediaTypesRequiringUserActionForPlayback(WKAudiovisualMediaTypes::None);
        config.setApplicationNameForUserAgent(Some(&NSString::from_str(SAFARI)));
        // Out of sight it would be throttled, its timers slowed (macOS 14 and later can say not to).
        let preferences = config.preferences();
        let responds: bool = msg_send![&*preferences, respondsToSelector: objc2::sel!(setInactiveSchedulingPolicy:)];
        if responds {
            preferences.setInactiveSchedulingPolicy(WKInactiveSchedulingPolicy::None);
        }
        let content = config.userContentController();
        for script in scripts {
            let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                WKUserScript::alloc(mtm),
                &NSString::from_str(script),
                WKUserScriptInjectionTime::AtDocumentStart,
                !all_frames,
            );
            content.addUserScript(&script);
        }
        content.addScriptMessageHandler_name(ProtocolObject::from_ref(&*handler), &NSString::from_str(HANDLER));
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(960.0, 540.0));
        let view = WKWebView::initWithFrame_configuration(WKWebView::alloc(mtm), frame, &config);
        view.setNavigationDelegate(Some(ProtocolObject::from_ref(&*handler)));
        view
    };
    // In a window nobody sees: outside one, its player wouldn't really play.
    let window = hidden_window(&view, mtm);
    if let Some(address) = NSURL::URLWithString(&NSString::from_str(url)) {
        unsafe { view.loadRequest(&NSURLRequest::requestWithURL(&address)) };
    }
    Page { view, window, _handler: handler }
}

/// A borderless window far off every screen, fully transparent and ignoring the mouse, holding `view`. It's ordered
/// behind every window, never made key, and doesn't show in the Window menu or Mission Control.
fn hidden_window(view: &WKWebView, mtm: MainThreadMarker) -> Retained<NSWindow> {
    let frame = NSRect::new(NSPoint::new(-30000.0, -30000.0), NSSize::new(960.0, 540.0));
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), frame, NSWindowStyleMask::Borderless, NSBackingStoreType::Buffered, false)
    };
    unsafe { window.setReleasedWhenClosed(false) };
    window.setAlphaValue(0.0);
    window.setIgnoresMouseEvents(true);
    window.setExcludedFromWindowsMenu(true);
    window.setCollectionBehavior(NSWindowCollectionBehavior::Transient | NSWindowCollectionBehavior::IgnoresCycle | NSWindowCollectionBehavior::Stationary);
    window.setContentView(Some(view));
    window.orderBack(None);
    window
}

fn close(page: Page) {
    unsafe {
        page.view.stopLoading();
        page.view.setNavigationDelegate(None);
        let content = page.view.configuration().userContentController();
        content.removeScriptMessageHandlerForName(&NSString::from_str(HANDLER));
        content.removeAllUserScripts();
    }
    page.window.setContentView(None);
    page.window.orderOut(None);
}

pub struct Ivars {
    id: u64,
}

define_class!(
    /// One page's ears: what its scripts post, and whether it may go somewhere.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HDMHiddenPage"]
    #[ivars = Ivars]
    struct Handler;

    unsafe impl NSObjectProtocol for Handler {}

    unsafe impl WKScriptMessageHandler for Handler {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn did_receive(&self, _: &WKUserContentController, message: &WKScriptMessage) {
            let body = unsafe { message.body() };
            if let Ok(line) = body.downcast::<NSString>() {
                heard(self.ivars().id, &line.to_string()).into_iter().for_each(event);
            }
        }
    }

    unsafe impl WKNavigationDelegate for Handler {
        /// The page can't download anything.
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide_action(&self, _: &WKWebView, action: &WKNavigationAction, decide: &block2::DynBlock<dyn Fn(WKNavigationActionPolicy)>) {
            let download = unsafe { action.shouldPerformDownload() };
            decide.call((if download { WKNavigationActionPolicy::Cancel } else { WKNavigationActionPolicy::Allow },));
        }

        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        fn decide_response(&self, _: &WKWebView, response: &WKNavigationResponse, decide: &block2::DynBlock<dyn Fn(WKNavigationResponsePolicy)>) {
            let shown = unsafe { response.canShowMIMEType() };
            decide.call((if shown { WKNavigationResponsePolicy::Allow } else { WKNavigationResponsePolicy::Cancel },));
        }

        /// Its web process ended (it crashed, or the system took its memory back).
        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn ended(&self, _: &WKWebView) {
            event(Event::Closed(self.ivars().id));
        }
    }
);

/// The scripts a page opens with: a player's run also reads the bodies the page gets, as on Linux (Vimeo's player
/// gets its settings and never fetches the playlist they name).
fn page_scripts(scripts: Vec<String>) -> Vec<String> {
    webkit::with_bodies(scripts)
}

/// What the driver hears from a message a page's script posted.
fn heard(id: u64, message: &str) -> Vec<Event> {
    webkit::said(id, message)
}

impl Handler {
    fn new(id: u64, mtm: MainThreadMarker) -> Retained<Handler> {
        let this = Handler::alloc(mtm).set_ivars(Ivars { id });
        unsafe { msg_send![super(this), init] }
    }
}

#[cfg(test)]
mod tests {
    use hd_core::media::played;

    use super::*;

    #[test]
    fn a_player_run_reads_the_bodies_the_page_gets_as_on_linux() {
        // Vimeo's player on the Mac gets its settings and never fetches the playlist they name (vimeo.com/1253348279).
        assert_eq!(page_scripts(vec![played::CATCH_SCRIPT.into()]), [played::CATCH_SCRIPT, webkit::BODIES_SCRIPT]);
        assert_eq!(page_scripts(vec!["youtube".into()]), ["youtube"]);
    }

    #[test]
    fn a_body_the_page_got_becomes_the_playlists_it_names() {
        let settings = r#"{"request":{"files":{"hls":{"cdns":{"a":{"url":"https://cdn.test/v/playlist.m3u8?exp=1"}}}}}}"#;
        let message = serde_json::json!({ "hdmBody": settings, "url": "https://player.test/config", "frame": "https://site.test/1" }).to_string();
        let events = heard(4, &message);
        assert_eq!(events.len(), 1, "{events:?}");
        let Event::Message(4, line) = &events[0] else { panic!("{events:?}") };
        let seen = played::parse(line).expect("a catch line");
        assert_eq!((seen.url.as_str(), seen.frame.as_str()), ("https://cdn.test/v/playlist.m3u8?exp=1", "https://site.test/1"));
        assert_eq!(heard(4, r#"{"url":"https://a.test/x.m3u8"}"#), [Event::Message(4, r#"{"url":"https://a.test/x.m3u8"}"#.into())]);
    }
}
