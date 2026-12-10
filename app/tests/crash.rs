//! A crash the panic hook never sees (a bad memory access, an abort) still leaves a report in the crashes folder, and
//! the process still ends as that crash ends it. Each case runs in a child process: this test binary run again, with
//! `HDM_CRASH_CHILD` naming the crash and `HDM_CRASH_DIR` the folder.

use std::path::Path;
use std::process::Command;

/// The child's side: installs the reports, then crashes as asked. Does nothing in a normal test run.
#[test]
fn child() {
    let (Some(how), Some(dir)) = (std::env::var_os("HDM_CRASH_CHILD"), std::env::var_os("HDM_CRASH_DIR")) else { return };
    hdm_app::crash::install(dir.into());
    // No Windows Error Reporting dialog holding the child on a desktop: the crash still ends it as before.
    #[cfg(windows)]
    {
        use windows::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode};
        // SAFETY: sets this process's own error mode.
        unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
    }
    match how.to_str() {
        // SAFETY: none: this child exists to crash.
        Some("memory") => unsafe { std::ptr::null_mut::<u8>().add(16).write_volatile(1) },
        Some("abort") => std::process::abort(),
        // Two threads reach a bad memory access at the same moment.
        Some("two") => {
            let both = std::sync::Arc::new(std::sync::Barrier::new(2));
            let other = both.clone();
            std::thread::spawn(move || {
                other.wait();
                // SAFETY: none: this child exists to crash.
                unsafe { std::ptr::null_mut::<u8>().add(16).write_volatile(1) }
            });
            both.wait();
            // SAFETY: as above.
            unsafe { std::ptr::null_mut::<u8>().add(16).write_volatile(1) }
        }
        // Runs past the thread's stack into its guard page.
        #[cfg(unix)]
        Some("overflow") => {
            #[allow(unconditional_recursion, reason = "it runs until the stack ends")]
            fn deeper(n: u64) -> u64 {
                let pad = std::hint::black_box([n; 64]);
                deeper(n + 1) + pad[0]
            }
            std::hint::black_box(deeper(0));
        }
        // Sent from outside, as `kill -SEGV` sends it: no fault comes back, so the handler sends it again. Another
        // process sends it (a forked child), so Linux records that process as the sender, not this one.
        #[cfg(unix)]
        Some("kill") => {
            // SAFETY: the forked child only calls kill and _exit, both safe after fork in a threaded process.
            unsafe {
                let me = libc::getpid();
                if libc::fork() == 0 {
                    libc::kill(me, libc::SIGSEGV);
                    libc::_exit(0);
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        // A panic where it can't unwind: Rust aborts straight after the panic hook.
        Some("panic in C") => {
            extern "C" fn callback() {
                panic!("a panic in a C callback");
            }
            callback();
        }
        _ => {}
    }
}

/// Runs the child crashing `how`; returns the only report it left.
fn crash(how: &str, dir: &Path) -> String {
    crash_said(how, dir).0
}

/// The same, with what the child wrote to stderr.
fn crash_said(how: &str, dir: &Path) -> (String, String) {
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child", "--nocapture", "--test-threads", "1"])
        .env("HDM_CRASH_CHILD", how)
        .env("HDM_CRASH_DIR", dir)
        .output()
        .unwrap();
    let status = output.status;
    assert!(!status.success(), "the child crashed ({how}): {status:?}");
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        let signal = match how {
            "memory" | "two" => [libc::SIGSEGV, libc::SIGBUS],
            "kill" => [libc::SIGSEGV, libc::SIGSEGV],
            // Rust's own check ends an overflow with an abort.
            "overflow" => [libc::SIGABRT, libc::SIGABRT],
            _ => [libc::SIGABRT, libc::SIGABRT],
        };
        assert!(status.signal().is_some_and(|s| signal.contains(&s)), "ended by the crash's own signal, as without the report: {status:?}");
    }
    let reports: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "txt")).collect();
    assert_eq!(reports.len(), 1, "one report: {reports:?}");
    let name = reports[0].file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.len() == "2026-12-03 09-41-07.txt".len() && name.as_bytes()[10] == b' ' && name.as_bytes()[13] == b'-', "named by its time: {name}");
    (std::fs::read_to_string(&reports[0]).unwrap(), String::from_utf8_lossy(&output.stderr).into_owned())
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("hdm-crash-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_bad_memory_access_leaves_a_report_with_the_version_and_the_address() {
    let dir = scratch("memory");
    let text = crash("memory", &dir);
    let first: Vec<&str> = text.lines().collect();
    assert!(first[0].starts_with(&format!("{} {}", hdm_app::APP_NAME, hdm_app::VERSION)) && first[0].ends_with(&hdm_app::crash::system()), "{text}");
    assert!(first[1].len() == "2026-12-03 09:41:07 +01:00".len() && first[1].as_bytes()[4] == b'-', "the time with its zone: {text}");
    assert!(text.contains("crashed: ") && text.contains("0x10"), "what and the address it touched: {text}");
    // The notice at the next start finds it as it finds a panic's.
    assert!(hdm_app::crash::last(&dir).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The panic's report, with its stack, is the one: the abort Rust follows it with adds none.
#[cfg(unix)]
#[test]
fn a_panic_that_cannot_unwind_leaves_one_report_with_its_stack() {
    let dir = scratch("panic-in-c");
    let text = crash("panic in C", &dir);
    assert!(text.contains("a panic in a C callback") && text.contains("panicked at"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Windows ends an abort without asking any handler (__fastfail), so this one is the Mac's and Linux's.
#[cfg(unix)]
#[test]
fn an_abort_leaves_a_report() {
    let dir = scratch("abort");
    let text = crash("abort", &dir);
    assert!(text.contains("crashed: SIGABRT"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `kill -SEGV` from outside leaves a report and still ends the app by that signal.
#[cfg(unix)]
#[test]
fn a_crash_signal_sent_from_outside_leaves_a_report_and_ends_the_app() {
    let dir = scratch("kill");
    let text = crash("kill", &dir);
    assert!(text.contains("crashed: SIGSEGV"), "{text}");
    // Linux fills a sent signal's address with the sender's pid and uid: the report says it was sent instead (the
    // Mac can't tell a sent signal from a fault, so it keeps the address).
    #[cfg(target_os = "linux")]
    assert!(text.contains("sent by another process") && !text.contains("at address"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A stack overflow leaves a report, and Rust's own message about it still shows.
#[cfg(unix)]
#[test]
fn a_stack_overflow_leaves_a_report_and_rusts_message() {
    let dir = scratch("overflow");
    let (text, said) = crash_said("overflow", &dir);
    assert!(text.contains("crashed: SIGSEGV") || text.contains("crashed: SIGBUS"), "{text}");
    assert!(said.contains("has overflowed its stack"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two threads crashing at once leave one whole report: the second waits for the first to finish writing.
#[test]
fn two_threads_crashing_at_once_leave_one_whole_report() {
    let dir = scratch("two");
    let text = crash("two", &dir);
    assert!(text.contains("crashed: ") && text.contains("0x10\n"), "whole: {text}");
    let _ = std::fs::remove_dir_all(&dir);
}
