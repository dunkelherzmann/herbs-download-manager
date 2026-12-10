//! What reaches the window from outside egui (§5.4): links and text dragged from a browser, which egui doesn't
//! take, and files handed to the app (Open With, a drop on its icon, or a second launch's). Each system's own code
//! (`drop_target`, `main`) hands them here from any thread; the window takes them in its next frame.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// One drop, or one launch's files.
#[derive(Clone, Debug, PartialEq)]
pub enum Handed {
    /// Files: their links are read as a dropped file's are (§5.7).
    Files(Vec<PathBuf>),
    /// Links or text, or a web page's HTML.
    Text(String),
}

/// One drop, and where it landed on the main window (its system's points from the top left; `None` on another
/// window or from outside one): links dropped on an unfinished download become its mirrors (§7.1).
#[derive(Clone, Debug, PartialEq)]
pub struct Dropped {
    pub what: Handed,
    pub at: Option<(f32, f32)>,
}

static INBOX: Mutex<Vec<Dropped>> = Mutex::new(Vec::new());
static HOVERING: AtomicBool = AtomicBool::new(false);
static POINT: Mutex<Option<(f32, f32)>> = Mutex::new(None);
static ACTIVATION: Mutex<Option<String>> = Mutex::new(None);
static SHOWN_DOWNLOAD: Mutex<Option<u64>> = Mutex::new(None);

/// A drop on the window, where the drag was last over the main window: taken in its next frame.
pub fn hand(what: Handed) {
    let at = POINT.lock().unwrap_or_else(|e| e.into_inner()).take();
    hand_at(what, at);
}

/// A drop at `at` on the main window (`None` elsewhere).
pub fn hand_at(what: Handed, at: Option<(f32, f32)>) {
    INBOX.lock().unwrap_or_else(|e| e.into_inner()).push(Dropped { what, at });
    crate::desktop::wake_window();
}

/// Where the drag is over the main window, in its system's points from the top left; `None` over another window or
/// once it left: the row under it is highlighted.
pub fn set_point(at: Option<(f32, f32)>) {
    let mut point = POINT.lock().unwrap_or_else(|e| e.into_inner());
    if *point != at {
        *point = at;
        crate::desktop::wake_window();
    }
}

pub fn point() -> Option<(f32, f32)> {
    *POINT.lock().unwrap_or_else(|e| e.into_inner())
}

/// Files handed to the app from outside the window (Open With, its icon, a second launch): the window comes back
/// to show their links, raised with the second launch's activation token where the compositor needs one (GNOME).
pub fn hand_and_show(files: Vec<PathBuf>, activation: Option<String>) {
    if !files.is_empty() {
        INBOX.lock().unwrap_or_else(|e| e.into_inner()).push(Dropped { what: Handed::Files(files), at: None });
    }
    if activation.is_some() {
        *ACTIVATION.lock().unwrap_or_else(|e| e.into_inner()) = activation;
    }
    crate::desktop::ask(crate::desktop::Asked::Show);
}

/// A click on a download in the browser extension's Downloads (§13.2): the window comes forward with it selected.
pub fn show_download(id: u64) {
    *SHOWN_DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
    crate::desktop::ask(crate::desktop::Asked::Show);
}

/// The download the extension asked to show, once.
pub fn take_shown_download() -> Option<u64> {
    SHOWN_DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// What the browser extension's Downloads asks of the window (§13.2): open a file, show it in its folder, show a row.
pub fn window_ask(ask: hd_core::control::WindowAsk) {
    match ask {
        hd_core::control::WindowAsk::Open(path) => crate::main_window::open_path(&path),
        hd_core::control::WindowAsk::Reveal(path) => crate::main_window::reveal(&path),
        hd_core::control::WindowAsk::Show(id) => show_download(id),
    }
}

/// The activation token the last second launch handed over, once.
pub fn take_activation() -> Option<String> {
    ACTIVATION.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// What was handed since the last frame, once.
pub fn take() -> Vec<Dropped> {
    std::mem::take(&mut *INBOX.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Links are being dragged over the window (the system's own drop target saw them): it dims and says so.
pub fn set_hovering(on: bool) {
    if HOVERING.swap(on, Ordering::SeqCst) != on {
        crate::desktop::wake_window();
    }
}

pub fn hovering() -> bool {
    HOVERING.load(Ordering::SeqCst)
}

/// The number of the drag now over a window, where whether it holds links is read off the window's thread (Wayland):
/// an answer that comes after the drag left or was dropped must not dim the window again.
static DRAG: Mutex<u64> = Mutex::new(0);

/// A drag came over a window: its number, for `hover_if_current`.
pub fn drag_entered() -> u64 {
    let mut drag = DRAG.lock().unwrap_or_else(|e| e.into_inner());
    *drag += 1;
    *drag
}

/// The drag left or was dropped: the window stops dimming, and a late answer about it changes nothing.
pub fn drag_ended() {
    let mut drag = DRAG.lock().unwrap_or_else(|e| e.into_inner());
    *drag += 1;
    set_hovering(false);
    set_point(None);
}

/// Whether drag `n` holds links, once read; ignored when that drag is over.
pub fn hover_if_current(n: u64, on: bool) {
    let drag = DRAG.lock().unwrap_or_else(|e| e.into_inner());
    if *drag == n {
        set_hovering(on);
    }
}

/// The files a launch was handed: every argument after `--open` (Linux's Open With, `--open %F`), or all of them
/// when the first isn't an option (Windows' Open With and a drop on the `.exe` or its shortcut give bare paths).
/// Only files that exist count, each made whole against this launch's folder: a copy already running reads them
/// against its own.
pub fn file_args(args: &[String]) -> Vec<PathBuf> {
    file_args_in(args, &std::env::current_dir().unwrap_or_default())
}

/// `file_args` for a launch started in `folder`.
fn file_args_in(args: &[String], folder: &std::path::Path) -> Vec<PathBuf> {
    let rest = args.get(1..).unwrap_or_default();
    let given: &[String] = match rest.iter().position(|a| a == "--open") {
        Some(at) => &rest[at + 1..],
        None if rest.first().is_some_and(|a| !a.starts_with('-')) => rest,
        None => &[],
    };
    given.iter().take_while(|a| !a.starts_with("--")).map(|a| folder.join(a)).filter(|p| p.is_file()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_answer_about_a_drag_that_left_does_not_dim_the_window() {
        let drag = drag_entered();
        drag_ended();
        hover_if_current(drag, true);
        assert!(!hovering(), "the drag left before its links were read");
        let drag = drag_entered();
        hover_if_current(drag, true);
        assert!(hovering(), "the drag still over the window");
        drag_ended();
        assert!(!hovering());
    }

    #[test]
    fn a_launch_takes_the_files_it_was_handed_and_nothing_else() {
        let dir = hd_core::scratch::Scratch::dir("hdm-file-args");
        let (a, b) = (dir.join("links one.txt"), dir.join("page.html"));
        std::fs::write(&a, "https://example.com/a.zip").unwrap();
        std::fs::write(&b, "<a href=\"https://example.com/b.zip\">b</a>").unwrap();
        let args = |rest: &[&str]| std::iter::once("hdm").chain(rest.iter().copied()).map(String::from).collect::<Vec<_>>();
        let (sa, sb) = (a.to_string_lossy(), b.to_string_lossy());
        assert_eq!(file_args(&args(&["--open", &sa, &sb])), [a.clone(), b.clone()], "Linux: --open %F");
        assert_eq!(file_args(&args(&[&sa])), [a.clone()], "Windows: Open With gives the path alone");
        assert_eq!(file_args(&args(&["--background", "--open", &sa])), [a.clone()]);
        assert_eq!(file_args(&args(&["--open"])), Vec::<PathBuf>::new(), "Open With with no file");
        let gone = dir.join("gone.txt");
        assert_eq!(file_args(&args(&[&gone.to_string_lossy(), &sb])), [b.clone()], "a file that isn't there is skipped");
        assert!(file_args(&args(&[])).is_empty());
        assert!(file_args(&args(&["--add", "https://example.com/x.zip"])).is_empty(), "options and their values aren't files");
        assert!(file_args(&args(&["--features", &sa, "/tmp/out"])).is_empty(), "the feature tests' script isn't handed");
    }

    #[test]
    fn a_relative_path_is_handed_on_whole() {
        let dir = hd_core::scratch::Scratch::dir("hdm-file-args-relative");
        std::fs::write(dir.join("links.txt"), "https://example.com/a.zip").unwrap();
        let args: Vec<String> = ["hdm", "links.txt"].map(String::from).to_vec();
        let got = file_args_in(&args, &dir);
        assert_eq!(got, [dir.join("links.txt")], "typed in a terminal in the file's folder");
        assert!(got[0].is_absolute(), "the copy already running reads it against its own folder");
        assert!(file_args_in(&args, &std::env::temp_dir().join("hdm-no-such-folder")).is_empty(), "not there from this folder");
    }
}
