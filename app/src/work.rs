//! Work the window hands to a thread (asking a server, scanning a page, stopping an early download), so a frame never
//! waits on the network. The window looks for the answer in each frame; the thread wakes it when the answer is in.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

pub struct Job<T>(Receiver<T>);

impl<T: Send + 'static> Job<T> {
    pub fn spawn(ctx: &egui::Context, work: impl FnOnce() -> T + Send + 'static) -> Job<T> {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
        Job(rx)
    }

    /// The answer, once; `None` while the work goes on.
    pub fn take(&self) -> Option<T> {
        self.look().ok()
    }

    /// The answer, once, or why there is none: `Empty` while the work goes on, `Disconnected` when its thread ended
    /// without one (it panicked). Looks once: a second look for the reason took an answer that had arrived since the
    /// first, and threw it away.
    pub fn look(&self) -> Result<T, TryRecvError> {
        self.0.try_recv()
    }
}

/// The answers that are in, each with its key, taking their jobs out of `asking`; a job whose thread ended without an
/// answer goes too, and one still working stays. Each job is looked at once a call: a second look, for whether its
/// thread was gone, took an answer that had arrived since the first and threw it away (Add Links' "Checking…" for good).
pub fn answers<K, T: Send + 'static>(asking: &mut Vec<(K, Job<T>)>) -> Vec<(K, T)> {
    let mut got = Vec::new();
    let mut waiting = Vec::with_capacity(asking.len());
    for (key, job) in asking.drain(..) {
        match job.look() {
            Ok(answer) => got.push((key, answer)),
            Err(TryRecvError::Empty) => waiting.push((key, job)),
            Err(TryRecvError::Disconnected) => {}
        }
    }
    *asking = waiting;
    got
}

/// Work whose answer nobody waits for.
pub fn background(work: impl FnOnce() + Send + 'static) {
    std::thread::spawn(work);
}

/// The last text this app put on the clipboard (Copy Link, a download's Copy, Copy Report), which Monitor the
/// clipboard leaves alone.
static OWN_COPY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Notes what this frame put on the clipboard; each window calls it after drawing.
pub fn note_own_copies(ctx: &egui::Context) {
    let copied = ctx.output(|o| {
        o.commands.iter().rev().find_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
    });
    if let Some(text) = copied {
        *OWN_COPY.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
    }
}

/// Whether a copy is the one this app last made; any other copy makes it forgotten, so copying the same text in
/// another app afterwards counts.
fn own_copy(text: &str) -> bool {
    let mut own = OWN_COPY.lock().unwrap_or_else(|e| e.into_inner());
    let ours = own.as_deref() == Some(text);
    if !ours {
        *own = None;
    }
    ours
}

/// What the clipboard holds: its text, and a copied web page's HTML (§5.4); either may be empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Copied {
    pub text: String,
    pub html: String,
}

impl Copied {
    /// What tells one copy from the next: the text, or the HTML when there is no text. A read whose HTML part
    /// failed for a moment is still the same copy.
    fn key(&self) -> &str {
        if self.text.is_empty() { &self.html } else { &self.text }
    }

    /// The text and the HTML together, for the window to find links in.
    fn joined(&self) -> String {
        [self.text.as_str(), self.html.as_str()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
    }
}

/// Monitor the clipboard (S16): a thread reads the clipboard every `every` and hands on each copy that differs from
/// the last; what it held when the watch began is left alone, and so are this app's own copies. Dropping the watch
/// stops its thread.
pub struct ClipboardWatch {
    copies: Receiver<String>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl ClipboardWatch {
    pub fn spawn(ctx: &egui::Context, read: std::sync::Arc<dyn Fn() -> Option<Copied> + Send + Sync>, every: std::time::Duration) -> ClipboardWatch {
        use std::sync::atomic::Ordering;
        let (tx, rx) = channel();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopped = stop.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut last = read().map(|c| c.key().to_string());
            loop {
                std::thread::sleep(every);
                if stopped.load(Ordering::Relaxed) {
                    return;
                }
                // A read that fails (another app holding the clipboard) keeps the last copy, so the same text
                // read again afterwards isn't taken for a new copy.
                let Some(now) = read().filter(|c| !c.key().is_empty()) else { continue };
                if last.as_deref() == Some(now.key()) {
                    continue;
                }
                last = Some(now.key().to_string());
                if own_copy(&now.text) {
                    continue;
                }
                if tx.send(now.joined()).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        ClipboardWatch { copies: rx, stop }
    }

    /// The copies made since the last look, oldest first.
    pub fn copies(&self) -> Vec<String> {
        self.copies.try_iter().collect()
    }
}

impl Drop for ClipboardWatch {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}
