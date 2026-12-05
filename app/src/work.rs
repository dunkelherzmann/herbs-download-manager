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

/// Work whose answer nobody waits for.
pub fn background(work: impl FnOnce() + Send + 'static) {
    std::thread::spawn(work);
}
