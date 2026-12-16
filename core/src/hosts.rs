//! Remembered connection limits per server (enhancements.md): when a server turns away extra connections, the most it
//! accepted is kept, in `host-limits.json`, so later downloads start within it instead of each learning it again.
//! A limit is forgotten after a week, or from Settings.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::language::{plural, text};

const WEEK: u64 = 7 * 24 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limit {
    /// Connections the server accepted at once.
    pub connections: u32,
    /// Seconds since 1970 when it was learned.
    pub learned: u64,
}

#[derive(Debug)]
pub struct Learned {
    file: Option<PathBuf>,
    limits: Mutex<HashMap<String, Limit>>,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Learned {
    /// The limits kept in `dir`; `None` keeps them in memory only (tests).
    pub fn open(dir: Option<&Path>) -> Learned {
        let file = dir.map(|d| d.join("host-limits.json"));
        let limits = file
            .as_ref()
            .and_then(|f| std::fs::read(f).ok())
            .and_then(|b| serde_json::from_slice::<HashMap<String, Limit>>(&b).ok())
            .unwrap_or_default();
        let learned = Learned { file, limits: Mutex::new(limits) };
        learned.prune();
        learned
    }

    fn prune(&self) {
        let cutoff = now().saturating_sub(WEEK);
        self.limits.lock().unwrap().retain(|_, l| l.learned >= cutoff);
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let Ok(text) = serde_json::to_vec_pretty(&*self.limits.lock().unwrap()) else { return };
        let tmp = file.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(tmp, file);
        }
    }

    /// The connections `host` accepts, when known and less than a week old.
    pub fn get(&self, host: &str) -> Option<u32> {
        let cutoff = now().saturating_sub(WEEK);
        self.limits.lock().unwrap().get(host).filter(|l| l.learned >= cutoff).map(|l| l.connections)
    }

    /// A server turned away connections beyond `connections`.
    pub fn learn(&self, host: &str, connections: u32) {
        let changed = {
            let mut limits = self.limits.lock().unwrap();
            let new = Limit { connections: connections.max(1), learned: now() };
            limits.insert(host.to_string(), new) != Some(new)
        };
        if changed {
            self.save();
        }
    }

    /// Every remembered limit, by host.
    pub fn all(&self) -> Vec<(String, Limit)> {
        self.prune();
        let mut v: Vec<(String, Limit)> = self.limits.lock().unwrap().iter().map(|(h, l)| (h.clone(), *l)).collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }

    /// Settings ▸ Forget: every download learns again.
    pub fn forget(&self) {
        self.limits.lock().unwrap().clear();
        self.save();
    }
}

impl Default for Learned {
    fn default() -> Self {
        Learned::open(None)
    }
}

/// Settings' line for the remembered limits ("2 servers limit connections") and its hover text, one server a line.
pub fn describe(limits: &[(String, u32)]) -> (String, String) {
    let summary = match limits.len() {
        0 => text("hosts.none"),
        n => plural("hosts.summary", n as u64, &[]),
    };
    let detail = if limits.is_empty() {
        text("hosts.empty")
    } else {
        limits.iter().map(|(h, n)| plural("hosts.connections", *n as u64, &[("host", h)])).collect::<Vec<_>>().join("\n")
    };
    (summary, detail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_are_kept_between_runs_and_forgotten() {
        let dir = crate::scratch::Scratch::dir("hd-hosts");
        let a = Learned::open(Some(&dir));
        a.learn("example.com:443", 2);
        assert_eq!(Learned::open(Some(&dir)).get("example.com:443"), Some(2));
        a.forget();
        assert_eq!(Learned::open(Some(&dir)).get("example.com:443"), None);
    }

    #[test]
    fn a_limit_is_kept_for_a_week_then_forgotten() {
        let dir = crate::scratch::Scratch::dir("hd-hosts-week");
        let day = 24 * 60 * 60;
        let stored = format!(
            r#"{{"recent.example:443":{{"connections":3,"learned":{}}},"old.example:443":{{"connections":2,"learned":{}}}}}"#,
            now() - 6 * day,
            now() - 8 * day
        );
        std::fs::write(dir.join("host-limits.json"), stored).unwrap();
        let limits = Learned::open(Some(&dir));
        assert_eq!(limits.get("recent.example:443"), Some(3), "six days old is still within the week");
        assert_eq!(limits.get("old.example:443"), None, "eight days old is past the week");
        let hosts: Vec<String> = limits.all().into_iter().map(|(h, _)| h).collect();
        assert_eq!(hosts, ["recent.example:443"], "the list drops limits past the week");
    }

    #[test]
    fn a_limit_is_dated_when_learned() {
        let limits = Learned::default();
        let before = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        limits.learn("example.com:443", 0);
        let after = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let all = limits.all();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].1.connections, 1, "a server takes one connection at least");
        assert!((before..=after).contains(&all[0].1.learned), "learned at {}, not between {before} and {after}", all[0].1.learned);
    }
}
