//! Pages out of sight on Linux (Part II §15): the app's helper that opens pages in WebKitGTK, each in a window nobody
//! sees. A program of its own, so the app itself needs no WebKitGTK to start (its portable binary runs where it isn't
//! installed) and GTK's main loop has a thread of its own. It knows nothing of what a page is for: the app's driver
//! (`app/src/webview`) decides that. One line of JSON each way:
//!
//! - in: `{"open":ID,"url":…,"scripts":[…],"all_frames":B}`, `{"eval":ID,"js":…}`, `{"close":ID}`;
//! - out: `{"id":ID,"message":…}` for each line a page's scripts post to `hdmPlayed`, `{"id":ID,"closed":true}` when a
//!   page's web process ended on its own.
//!
//! It ends when the app closes its input (the app quit or crashed).

#[cfg(target_os = "linux")]
fn main() {
    linux::main();
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("hdm-pages is for Linux: the app runs the system's web view itself elsewhere.");
    std::process::exit(2);
}

#[cfg(target_os = "linux")]
mod linux {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::io::{BufRead, Write};

    use gtk::glib;
    use gtk::prelude::*;
    use webkit6::prelude::*;

    struct Page {
        view: webkit6::WebView,
        window: gtk::Window,
        content: webkit6::UserContentManager,
    }

    thread_local! {
        static PAGES: RefCell<HashMap<u64, Page>> = RefCell::default();
    }

    pub fn main() {
        if let Err(e) = gtk::init() {
            eprintln!("hdm-pages: GTK didn't start: {e}");
            std::process::exit(1);
        }
        // In the Flatpak, WebKit starts each page's web process sandboxed through the Flatpak portal, which refuses
        // it unless its name begins with the app's id: WebKit takes that id from the default GApplication and
        // otherwise makes one up ("org.webkit.app-…"), and the page never loads. The application is never
        // registered or run; it only names the process.
        if let Ok(app_id) = std::env::var("FLATPAK_ID") {
            let app = gtk::gio::Application::new(Some(&format!("{app_id}.Pages")), gtk::gio::ApplicationFlags::NON_UNIQUE);
            app.set_default();
            std::mem::forget(app);
        }
        let main_loop = glib::MainLoop::new(None, false);
        let context = glib::MainContext::default();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines() {
                let Ok(line) = line else { break };
                let Ok(command) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                context.invoke(move || run(&command));
            }
            // The app is gone: so is every page.
            std::process::exit(0);
        });
        main_loop.run();
    }

    fn say(value: serde_json::Value) {
        let mut out = std::io::stdout().lock();
        if writeln!(out, "{value}").and_then(|_| out.flush()).is_err() {
            std::process::exit(0);
        }
    }

    fn run(command: &serde_json::Value) {
        let id = |key: &str| command.get(key).and_then(|v| v.as_u64());
        if let Some(id) = id("open") {
            let url = command.get("url").and_then(|u| u.as_str()).unwrap_or("");
            let scripts: Vec<&str> = command.get("scripts").and_then(|s| s.as_array()).map(|a| a.iter().filter_map(|s| s.as_str()).collect()).unwrap_or_default();
            let all_frames = command.get("all_frames").and_then(|a| a.as_bool()).unwrap_or(false);
            let page = open(id, url, &scripts, all_frames);
            PAGES.with(|p| p.borrow_mut().insert(id, page));
        } else if let Some(id) = id("eval") {
            let js = command.get("js").and_then(|j| j.as_str()).unwrap_or("").to_string();
            PAGES.with(|p| {
                if let Some(page) = p.borrow().get(&id) {
                    page.view.evaluate_javascript(&js, None, None, None::<&gtk::gio::Cancellable>, |_| {});
                }
            });
        } else if let Some(id) = id("close") {
            // Taken out first: closing can call back into the page's handlers.
            let page = PAGES.with(|p| p.borrow_mut().remove(&id));
            if let Some(page) = page {
                page.view.stop_loading();
                page.content.unregister_script_message_handler("hdmPlayed", None);
                page.window.destroy();
            }
        }
    }

    fn open(id: u64, url: &str, scripts: &[&str], all_frames: bool) -> Page {
        let content = webkit6::UserContentManager::new();
        let frames = if all_frames { webkit6::UserContentInjectedFrames::AllFrames } else { webkit6::UserContentInjectedFrames::TopFrame };
        for script in scripts {
            // In the page's own world (youtube.js watches the player's requests), at each document's start.
            content.add_script(&webkit6::UserScript::new(script, frames, webkit6::UserScriptInjectionTime::Start, &[], &[]));
        }
        content.register_script_message_handler("hdmPlayed", None);
        content.connect_script_message_received(Some("hdmPlayed"), move |_, value| {
            say(serde_json::json!({ "id": id, "message": value.to_str().to_string() }));
        });
        let view = webkit6::WebView::builder()
            // A view of its own that keeps nothing: no cookies or cache shared with anything.
            .network_session(&webkit6::NetworkSession::new_ephemeral())
            .user_content_manager(&content)
            .build();
        if let Some(settings) = WebViewExt::settings(&view) {
            settings.set_media_playback_requires_user_gesture(false);
        }
        view.set_is_muted(true);
        view.set_size_request(960, 540);
        // The page can't download anything.
        view.connect_decide_policy(|_, decision, kind| {
            if kind == webkit6::PolicyDecisionType::Response
                && let Some(d) = decision.downcast_ref::<webkit6::ResponsePolicyDecision>()
                && !d.is_mime_type_supported()
            {
                decision.ignore();
                return true;
            }
            false
        });
        view.connect_web_process_terminated(move |_, _| {
            say(serde_json::json!({ "id": id, "closed": true }));
        });
        let window = hidden_window(&view);
        view.load_uri(url);
        Page { view, window, content }
    }

    /// A window nobody sees, holding `view`: a web view that isn't in a shown window doesn't play its video (YouTube's
    /// then gives no full token) and slows its timers. It is shown without a frame, fully transparent, never takes
    /// the keyboard, and lets every click through (an empty input region).
    fn hidden_window(view: &webkit6::WebView) -> gtk::Window {
        let window = gtk::Window::builder()
            .decorated(false)
            .resizable(false)
            .focusable(false)
            .can_focus(false)
            .can_target(false)
            .default_width(960)
            .default_height(540)
            .title("")
            .build();
        window.set_opacity(0.0);
        window.set_child(Some(view));
        let no_input = |w: &gtk::Window| {
            if let Some(surface) = w.surface() {
                surface.set_input_region(Some(&gtk::cairo::Region::create()));
            }
        };
        window.connect_realize(no_input);
        window.connect_map(no_input);
        window.present();
        window
    }
}
