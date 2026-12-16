//! Feature tests (tests/features.scenario, run by core/src/scenario.rs): every step runs in the window's own frame
//! through the code its buttons, menus and alerts run. `--features SCRIPT OUT NAME=VALUE…` runs the scenario on a
//! background thread, writes the report to OUT and quits with 0 when every feature passed.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A step for the window: the command's name, the downloads it's for, its words, and where its answer goes.
pub struct Request {
    pub name: String,
    pub ids: Vec<u64>,
    pub args: Vec<String>,
    pub reply: Sender<Result<(), String>>,
}

/// The window's end: the steps waiting for its next frame, whether an add is still under way, and the frames drawn.
pub struct Bridge {
    pub requests: Receiver<Request>,
    pub adding: Arc<AtomicBool>,
    pub frames: Arc<AtomicU64>,
}

/// The scenario's end, on its own thread.
pub struct Host {
    requests: Mutex<Sender<Request>>,
    ctx: egui::Context,
    adding: Arc<AtomicBool>,
    frames: Arc<AtomicU64>,
}

/// A connected pair; `ctx` wakes the window for each step.
pub fn pair(ctx: egui::Context) -> (Host, Bridge) {
    let (tx, rx) = channel();
    let adding = Arc::new(AtomicBool::new(false));
    let frames = Arc::new(AtomicU64::new(0));
    (Host { requests: Mutex::new(tx), ctx, adding: adding.clone(), frames: frames.clone() }, Bridge { requests: rx, adding, frames })
}

impl hd_core::scenario::Host for Host {
    fn command(&self, name: &str, ids: &[u64], args: &[String]) -> Result<(), String> {
        let (reply, answer) = channel();
        let request = Request { name: name.to_string(), ids: ids.to_vec(), args: args.to_vec(), reply };
        self.requests.lock().unwrap().send(request).map_err(|_| "the app stopped".to_string())?;
        self.ctx.request_repaint();
        let result = answer.recv().map_err(|_| "the app stopped".to_string())?;
        // Adds go on over the next frames (asking about names in use); the step is done once they are.
        while self.adding.load(Ordering::SeqCst) {
            self.ctx.request_repaint();
            std::thread::sleep(Duration::from_millis(20));
        }
        result
    }

    fn frames(&self) -> Option<u64> {
        Some(self.frames.load(Ordering::SeqCst))
    }
}

/// The parts of `--features SCRIPT OUT NAME=VALUE…`, when given: the script's text, the report's path, the names.
pub fn asked() -> Option<(String, std::path::PathBuf, Vec<(String, String)>)> {
    let args: Vec<String> = std::env::args().collect();
    let i = args.iter().position(|a| a == "--features")?;
    let script = std::fs::read_to_string(args.get(i + 1)?).ok()?;
    let out = std::path::PathBuf::from(args.get(i + 2)?);
    let vars = args[i + 3..].iter().filter_map(|p| p.split_once('=').map(|(k, v)| (k.to_string(), v.to_string()))).collect();
    Some((script, out, vars))
}

/// Runs the scenario on its own thread, then writes the report and quits.
pub fn start(manager: hd_core::manager::Manager, host: Host, script: String, out: std::path::PathBuf, vars: Vec<(String, String)>) {
    std::thread::spawn(move || {
        let results = hd_core::scenario::run(&manager, &host, &script, &vars);
        let _ = std::fs::write(&out, hd_core::scenario::report(&results));
        manager.quit(Duration::from_secs(5));
        std::process::exit(if results.iter().all(|r| r.passed) { 0 } else { 1 });
    });
}
