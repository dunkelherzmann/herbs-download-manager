//! Smithay Clipboard
//!
//! Provides access to the Wayland clipboard for gui applications. The user
//! should have surface around.
//!
//! Herb's Download Manager's copy (PATCH.md): every `Clipboard` on one display shares one worker, so the app has one
//! data device, and drags over its windows go to the handler `set_drop_handler` puts in.

#![deny(clippy::all, clippy::if_not_else, clippy::enum_glob_use)]
use std::ffi::c_void;
use std::io::Result;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use std::sync::{Arc, Mutex, OnceLock};

use sctk::data_device_manager::data_offer::DragOffer;
use sctk::reexports::calloop::channel::{self, Sender};
use sctk::reexports::client::Connection;
use sctk::reexports::client::backend::Backend;

pub use sctk;

mod mime;
mod state;
mod worker;

/// Takes drags over the app's windows. Its calls come on the clipboard's thread: anything slow (reading the offer)
/// belongs on a thread of its own.
pub trait DropHandler: Send + Sync {
    /// A drag came over one of the app's windows.
    fn enter(&self, connection: &Connection, offer: DragOffer);
    /// The drag's source said which actions it allows.
    fn source_actions(&self, offer: &mut DragOffer);
    /// The drag moved over the window it entered, to `x`, `y` (surface points from its top left).
    fn motion(&self, _x: f64, _y: f64) {}
    /// The drag left the app's windows.
    fn leave(&self);
    /// The drag was dropped on one of the app's windows.
    fn drop_performed(&self, connection: &Connection, offer: DragOffer);
}

static DROP_HANDLER: OnceLock<Box<dyn DropHandler>> = OnceLock::new();

/// Puts in the handler drags go to; the first one stays.
pub fn set_drop_handler(handler: Box<dyn DropHandler>) {
    let _ = DROP_HANDLER.set(handler);
}

pub(crate) fn drop_handler() -> Option<&'static dyn DropHandler> {
    DROP_HANDLER.get().map(|h| &**h)
}

/// One display's worker, shared by every `Clipboard` on it.
struct Worker {
    request_sender: Sender<worker::Command>,
    request_receiver: Mutex<Receiver<(u64, Result<String>)>>,
    /// The number the next load goes with (HDM).
    next_id: AtomicU64,
    clipboard_thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

/// The longest a load waits for the worker's reply, the whole read included: past the worker's own limit on a silent
/// owner, and short, as the window waits on it (HDM).
const ASK_LIMIT: Duration = Duration::from_secs(3);

/// Waits up to `limit` for the reply to load `id`, passing over late replies to loads given up on before (HDM).
#[doc(hidden)]
pub fn wait_for_reply(receiver: &Receiver<(u64, Result<String>)>, id: u64, limit: Duration) -> Result<String> {
    let deadline = Instant::now() + limit;
    loop {
        match receiver.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok((got, reply)) if got == id => return reply,
            Ok(_) => continue,
            Err(RecvTimeoutError::Timeout) => {
                return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "the clipboard didn't answer"));
            },
            // The clipboard thread is dead, however we shouldn't crash downstream, so propagating an error.
            Err(RecvTimeoutError::Disconnected) => return Err(std::io::Error::other("clipboard is dead.")),
        }
    }
}

/// The pipe reader with its limit, for tests (HDM).
#[doc(hidden)]
pub use state::{READ_LIMIT, read_all};

/// The workers by display. A worker lives while any window of its display has a clipboard: the compositor keeps one
/// data device per client and unlinks the older one when another is made, so a worker of each window's own would
/// take the others' drags and pastes away. It ends with the last one, before its display closes, so a display opened
/// later (the window closed and opened again) gets a worker of its own even at the same address.
static WORKERS: Mutex<Vec<(usize, Arc<Worker>)>> = Mutex::new(Vec::new());

/// Access to a Wayland clipboard.
pub struct Clipboard {
    worker: Arc<Worker>,
}

impl Clipboard {
    /// Creates new clipboard which will be running on its own thread with its
    /// own event queue to handle clipboard requests.
    ///
    /// # Safety
    ///
    /// `display` must be a valid `*mut wl_display` pointer, and it must remain
    /// valid for as long as `Clipboard` object is alive.
    pub unsafe fn new(display: *mut c_void) -> Self {
        let mut workers = WORKERS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, worker)) = workers.iter().find(|(d, _)| *d == display as usize) {
            return Self { worker: worker.clone() };
        }
        let backend = unsafe { Backend::from_foreign_display(display.cast()) };
        let connection = Connection::from_backend(backend);

        // Create channel to send data to clipboard thread.
        let (request_sender, rx_chan) = channel::channel();
        // Create channel to get data from the clipboard thread.
        let (clipboard_reply_sender, request_receiver) = mpsc::channel();

        let name = String::from("smithay-clipboard");
        let clipboard_thread = worker::spawn(name, connection, rx_chan, clipboard_reply_sender);

        let worker = Arc::new(Worker {
            request_sender,
            request_receiver: Mutex::new(request_receiver),
            next_id: AtomicU64::new(0),
            clipboard_thread: Mutex::new(clipboard_thread),
        });
        workers.push((display as usize, worker.clone()));
        Self { worker }
    }

    /// Sends a load request and waits for its reply, one request at a time. The worker gives up on a silent owner
    /// after `state::READ_LIMIT`; this side waits a little longer, then gives up too (HDM).
    fn ask(&self, request: impl FnOnce(u64) -> worker::Command) -> Result<String> {
        let receiver = self.worker.request_receiver.lock().unwrap_or_else(|e| e.into_inner());
        let id = self.worker.next_id.fetch_add(1, Ordering::Relaxed);
        let _ = self.worker.request_sender.send(request(id));
        wait_for_reply(&receiver, id, ASK_LIMIT)
    }

    /// Load clipboard data.
    ///
    /// Loads content from a clipboard on a last observed seat.
    pub fn load(&self) -> Result<String> {
        self.ask(worker::Command::Load)
    }

    /// Load the clipboard's data of one kind (`text/html`, `chromium/x-source-url`…) as text, UTF-8 or UTF-16 (HDM).
    pub fn load_kind(&self, kind: &str) -> Result<String> {
        self.ask(|id| worker::Command::LoadKind(id, kind.to_string()))
    }

    /// Store to a clipboard.
    ///
    /// Stores to a clipboard on a last observed seat.
    pub fn store<T: Into<String>>(&self, text: T) {
        let request = worker::Command::Store(text.into());
        let _ = self.worker.request_sender.send(request);
    }

    /// Load primary clipboard data.
    ///
    /// Loads content from a  primary clipboard on a last observed seat.
    pub fn load_primary(&self) -> Result<String> {
        self.ask(worker::Command::LoadPrimary)
    }

    /// Store to a primary clipboard.
    ///
    /// Stores to a primary clipboard on a last observed seat.
    pub fn store_primary<T: Into<String>>(&self, text: T) {
        let request = worker::Command::StorePrimary(text.into());
        let _ = self.worker.request_sender.send(request);
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        let mut workers = WORKERS.lock().unwrap_or_else(|e| e.into_inner());
        // The list's copy and this one: no other window uses the worker, so it ends.
        if Arc::strong_count(&self.worker) > 2 {
            return;
        }
        workers.retain(|(_, w)| !Arc::ptr_eq(w, &self.worker));
        drop(workers);
        let _ = self.worker.request_sender.send(worker::Command::Exit);
        let thread = self.worker.clipboard_thread.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }
}
