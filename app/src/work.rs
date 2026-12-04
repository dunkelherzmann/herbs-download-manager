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
        self.0.try_recv().ok()
    }

    /// The thread ended without an answer (it panicked).
    pub fn lost(&self) -> bool {
        matches!(self.0.try_recv(), Err(TryRecvError::Disconnected))
    }
}

/// Work whose answer nobody waits for.
pub fn background(work: impl FnOnce() + Send + 'static) {
    std::thread::spawn(work);
}
