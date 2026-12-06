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
