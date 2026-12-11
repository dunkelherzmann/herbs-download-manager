//! Pages out of sight on Linux: WebKitGTK in `hdm-pages`, the helper program beside the app (in the Flatpak and the
//! portable archive), spoken to in lines of JSON (`app/pages/src/main.rs`). Where it is missing, or WebKitGTK isn't
//! installed, it doesn't start and each page says so; the app itself never needs WebKitGTK.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command as Process, Stdio};
use std::sync::mpsc::Sender;

use super::{Backend, Command, Event, Input};

pub struct Helper {
    child: Child,
    input: ChildStdin,
}

impl Helper {
    pub fn start(events: Sender<Input>, start: u64) -> Result<Helper, String> {
        let program = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("hdm-pages")));
        let no_engine = || hd_core::language::text("desktop.add.noEngine");
        let program = program.filter(|p| p.is_file()).ok_or_else(no_engine)?;
        let mut child = Process::new(&program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("{}: {e}", no_engine()))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return Err(no_engine()) };
        std::thread::Builder::new()
            .name("hdm-pages".into())
            .spawn(move || {
                for line in BufReader::new(output).lines() {
                    let Ok(line) = line else { break };
                    let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                    let Some(id) = v.get("id").and_then(|i| i.as_u64()) else { continue };
                    let event = match v.get("message").and_then(|m| m.as_str()) {
                        Some(message) => Event::Message(id, message.to_string()),
                        None => Event::Closed(id),
                    };
                    if events.send(Input::Event(event)).is_err() {
                        return;
                    }
                }
                // It ended (WebKitGTK missing, or it crashed): its pages with it.
                let _ = events.send(Input::Event(Event::Gone(start)));
            })
            .map_err(|e| e.to_string())?;
        Ok(Helper { child, input })
    }
}

impl Backend for Helper {
    fn send(&mut self, command: Command) -> Result<(), String> {
        let line = match command {
            Command::Open { id, url, scripts, all_frames } => serde_json::json!({ "open": id, "url": url, "scripts": scripts, "all_frames": all_frames }),
            Command::Eval { id, js } => serde_json::json!({ "eval": id, "js": js }),
            Command::Close { id } => serde_json::json!({ "close": id }),
        };
        writeln!(self.input, "{line}").and_then(|_| self.input.flush()).map_err(|e| e.to_string())
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        // Closing its input ends it; a helper that is stuck is stopped.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
