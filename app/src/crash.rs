//! Local crash reports: what happened, the version and the stack, in the app's own data folder. They
//! are never sent anywhere; the next start says where the report is.

use std::path::{Path, PathBuf};

/// From here on a crash leaves a report in this folder.
pub fn install(dir: PathBuf) {
    // Read now, not while panicking: "macOS 27.2, arm64".
    let system = system();
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // One the app catches and goes on from (the AAC decoder's, on a damaged sound) is no crash.
        if hd_core::media::mp3::panic_is_caught() {
            return before(info);
        }
        let what = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown".into());
        let place = info.location().map_or_else(|| "unknown place".to_string(), |l| format!("{}:{}", l.file(), l.line()));
        let _ = write(&dir, &system, &what, &place, &std::backtrace::Backtrace::force_capture().to_string());
        before(info);
    }));
}

fn write(dir: &Path, system: &str, what: &str, place: &str, stack: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let now = chrono::Local::now();
    // Named by its date and time, as the notice shows it: "crashes/2026-12-03 09-41-07.txt".
    let stamp = now.format("%Y-%m-%d %H-%M-%S").to_string();
    let mut path = dir.join(format!("{stamp}.txt"));
    for n in 2.. {
        if !path.exists() {
            break;
        }
        path = dir.join(format!("{stamp} ({n}).txt"));
    }
    let text = format!(
        "{} {} (core {}), {system}\n{}\npanicked at {place}:\n{what}\n{stack}\n",
        crate::APP_NAME,
        crate::VERSION,
        hd_core::version(),
        now.format("%Y-%m-%d %H:%M:%S %:z")
    );
    std::fs::write(&path, text)?;
    Ok(path)
}

/// The system, its version and the processor, as the report's first line ends.
pub fn system() -> String {
    let output = |cmd: &str, args: &[&str]| {
        std::process::Command::new(cmd).args(args).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
    };
    let (name, version) = match std::env::consts::OS {
        "macos" => ("macOS", output("/usr/bin/sw_vers", &["-productVersion"])),
        "linux" => ("Linux", output("uname", &["-r"])),
        "windows" => ("Windows", output("cmd", &["/c", "ver"]).map(|v| v.trim_start_matches("Microsoft Windows").trim().to_string())),
        other => (other, None),
    };
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        other => other,
    };
    match version {
        Some(v) => format!("{name} {v}, {arch}"),
        None => format!("{name}, {arch}"),
    }
}

/// The list of reports already shown, one name a line, beside them.
const SHOWN: &str = "shown";

/// The newest report not shown yet; it counts as shown from now on. The ten newest are kept.
pub fn last(dir: &Path) -> Option<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "txt")).collect();
    all.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
    for old in all.iter().take(all.len().saturating_sub(10)) {
        let _ = std::fs::remove_file(old);
    }
    let all: Vec<PathBuf> = all.into_iter().rev().take(10).rev().collect();
    let shown_file = dir.join(SHOWN);
    let shown = std::fs::read_to_string(&shown_file).unwrap_or_default();
    let names = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let new: Vec<&PathBuf> = all.iter().filter(|p| !shown.lines().any(|l| l == names(p))).collect();
    let newest = (*new.last()?).clone();
    let kept: Vec<String> = all.iter().map(names).collect();
    let _ = std::fs::write(&shown_file, kept.join("\n") + "\n");
    Some(newest)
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
        // A panic the AAC decoder's caller catches isn't a crash: the sound is refused as damaged and the app goes on.
        let caught = std::thread::spawn(|| {
            let inside = hd_core::media::mp3::catching(|| panic!("inside the decoder")).is_err();
            (inside, hd_core::media::mp3::panic_is_caught())
        });
        assert_eq!(caught.join().ok(), Some((true, false)), "caught, and nothing after it counts as caught");
        assert_eq!(last(&dir), None, "no report for a caught panic");
        let _ = std::thread::spawn(|| panic!("a forced crash")).join();
        std::panic::set_hook(hook);
        let report = last(&dir).expect("a report");
        let text = std::fs::read_to_string(&report).unwrap();
        assert!(text.contains("a forced crash") && text.contains(crate::VERSION) && text.contains("crash.rs"), "{text}");
        let first: Vec<&str> = text.lines().take(2).collect();
        assert!(first[0].ends_with(&system()) && system().split(',').next().unwrap().contains(' '), "the system and its version: {text}");
        assert!(first[1].contains('+') || first[1].contains('-') && first[1].len() > 19, "the time with its zone: {text}");
        assert_eq!(last(&dir), None, "shown once");
        assert!(report.exists(), "and kept");
    }
}
