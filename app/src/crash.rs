//! Local crash reports: what happened, the version and the stack, in the app's own data folder. They
//! are never sent anywhere; the next start says where the report is.

use std::path::{Path, PathBuf};

/// From here on a crash leaves a report in this folder.
pub fn install(dir: PathBuf) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let what = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown".into());
        let place = info.location().map_or_else(|| "unknown place".to_string(), |l| format!("{}:{}", l.file(), l.line()));
        let _ = write(&dir, &what, &place, &std::backtrace::Backtrace::force_capture().to_string());
        before(info);
    }));
}

fn write(dir: &Path, what: &str, place: &str, stack: &str) -> std::io::Result<PathBuf> {
    let millis = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("crash-{millis:015}.txt"));
    std::fs::write(&path, format!("{} {}\n{} {}\n\n{what}\nat {place}\n\n{stack}\n", crate::APP_NAME, crate::VERSION, std::env::consts::OS, std::env::consts::ARCH))?;
    Ok(path)
}

/// The newest report not shown yet; it counts as shown from now on. The ten newest are kept.
pub fn last(dir: &Path) -> Option<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("crash-"))).collect();
    all.sort();
    for old in all.iter().take(all.len().saturating_sub(10)) {
        let _ = std::fs::remove_file(old);
    }
    let new: Vec<PathBuf> = all.into_iter().filter(|p| !p.to_string_lossy().ends_with("-shown.txt")).collect();
    let mut shown = None;
    for path in new {
        let name = path.file_stem()?.to_string_lossy().into_owned();
        let to = path.with_file_name(format!("{name}-shown.txt"));
        shown = Some(if std::fs::rename(&path, &to).is_ok() { to } else { path });
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_leaves_a_report_that_is_shown_once() {
        let dir = std::env::temp_dir().join(format!("hdm-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // Removed when the test ends, passed or failed.
        struct Gone(std::path::PathBuf);
        impl Drop for Gone {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _gone = Gone(dir.clone());
        assert_eq!(last(&dir), None);
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        install(dir.clone());
        let _ = std::thread::spawn(|| panic!("a forced crash")).join();
        std::panic::set_hook(hook);
        let report = last(&dir).expect("a report");
        let text = std::fs::read_to_string(&report).unwrap();
        assert!(text.contains("a forced crash") && text.contains(crate::VERSION) && text.contains("crash.rs"), "{text}");
        assert_eq!(last(&dir), None, "shown once");
        assert!(report.exists(), "and kept");
    }
}
