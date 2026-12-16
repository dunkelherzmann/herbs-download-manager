//! Pages out of sight on Linux: WebKitGTK in `hdm-pages`, the helper program beside the app (in the Flatpak and the
//! portable archive), spoken to in lines of JSON (`app/pages/src/main.rs`). Where it is missing, or WebKitGTK isn't
//! installed, it doesn't start and each page says so; the app itself never needs WebKitGTK.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command as Process, Stdio};
use std::sync::mpsc::Sender;

use super::{Backend, Command, Event, Input, webkit};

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
                    for event in heard(&line) {
                        if events.send(Input::Event(event)).is_err() {
                            return;
                        }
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
            Command::Open { id, url, scripts, all_frames } => serde_json::json!({ "open": id, "url": url, "scripts": webkit::with_bodies(scripts), "all_frames": all_frames }),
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

/// What one line of the helper's says: a script's message (`webkit::said`), or that the page closed.
fn heard(line: &str) -> Vec<Event> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { return Vec::new() };
    let Some(id) = v.get("id").and_then(|i| i.as_u64()) else { return Vec::new() };
    let Some(message) = v.get("message").and_then(|m| m.as_str()) else { return vec![Event::Closed(id)] };
    webkit::said(id, message)
}

#[cfg(test)]
mod tests {
    use hd_core::media::played;

    use super::*;

    #[test]
    fn a_body_line_becomes_its_playlists() {
        let message = serde_json::json!({ "hdmBody": "https://cdn.test/a/master.m3u8", "url": "https://player.test/config", "frame": "" }).to_string();
        let events = heard(&serde_json::json!({ "id": 7, "message": message }).to_string());
        assert_eq!(events.len(), 1);
        assert!(matches!(&events[0], Event::Message(7, m) if played::parse(m).unwrap().url == "https://cdn.test/a/master.m3u8"));
    }

    #[test]
    fn messages_and_closes_are_as_before() {
        assert_eq!(heard(r#"{"id":7,"message":"{\"url\":\"https://a.test/x.m3u8\"}"}"#), [Event::Message(7, r#"{"url":"https://a.test/x.m3u8"}"#.into())]);
        assert_eq!(heard(r#"{"id":7,"closed":true}"#), [Event::Closed(7)]);
        assert_eq!(heard("not json"), []);
    }
}
