//! The scheduler's "When the queue is done" (SPECIFICATION.md §11.1): a minute's countdown with Cancel first, then
//! the app quits or the computer sleeps or shuts down. The alert is the main window's (`Dialog::QueueDone`); this is
//! its words and what each system does. A test copy (HD_DATA_DIR set) never sleeps or shuts the computer down: it
//! only says it would. Ported from QueueDone.swift, linux/src/queuedone.rs and windows/src/queuedone.rs.

use hd_core::schedule::WhenDone;

use crate::system::System;
use crate::text::main_window as t;

/// How long the countdown runs.
pub const SECONDS: i64 = 60;

/// "Herb's Download Manager will quit in 42 seconds." The computer is "Your Mac" on the Mac.
pub fn sentence(action: WhenDone, system: System, seconds: i64) -> String {
    let n = seconds.to_string();
    let text = match (action, system) {
        (WhenDone::Quit, _) => t::QUEUE_DONE_QUIT,
        (WhenDone::Sleep, System::Mac) => t::QUEUE_DONE_SLEEP_MAC,
        (WhenDone::Sleep, System::Windows) => t::QUEUE_DONE_SLEEP_WINDOWS,
        (WhenDone::Sleep, _) => t::QUEUE_DONE_SLEEP,
        (WhenDone::ShutDown, System::Mac) => t::QUEUE_DONE_SHUT_DOWN_MAC,
        (WhenDone::ShutDown, System::Windows) => t::QUEUE_DONE_SHUT_DOWN_WINDOWS,
        (WhenDone::ShutDown, _) => t::QUEUE_DONE_SHUT_DOWN,
        (WhenDone::Nothing, _) => return String::new(),
    };
    crate::text::fill(text, &[("n", &n)])
}

pub fn now_button(action: WhenDone) -> &'static str {
    match action {
        WhenDone::Sleep => t::SLEEP_NOW,
        WhenDone::ShutDown => t::SHUT_DOWN_NOW,
        _ => t::QUIT_NOW,
    }
}

pub fn now_hover(action: WhenDone) -> &'static str {
    match action {
        WhenDone::Sleep => t::SLEEP_NOW_HOVER,
        WhenDone::ShutDown => t::SHUT_DOWN_NOW_HOVER,
        _ => t::QUIT_NOW_HOVER,
    }
}

/// Sleeps or shuts the computer down (Quit is the window's own: it closes).
pub fn perform(action: WhenDone) {
    if action == WhenDone::Nothing || action == WhenDone::Quit {
        return;
    }
    if std::env::var_os("HD_DATA_DIR").is_some() {
        eprintln!("Test copy: the queue is done; the computer would {} now", action.word());
        return;
    }
    if let Err(e) = system_action(action) {
        eprintln!("Couldn't {} the computer: {e}", action.word());
    }
}

#[cfg(target_os = "macos")]
fn system_action(action: WhenDone) -> Result<(), String> {
    let (tool, args): (&str, &[&str]) = if action == WhenDone::Sleep {
        ("/usr/bin/pmset", &["sleepnow"])
    } else {
        // As the Apple menu's Shut Down does, asking open apps to quit first.
        ("/usr/bin/osascript", &["-e", "tell application \"loginwindow\" to «event aevtrsdn»"])
    };
    std::process::Command::new(tool).args(args).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn system_action(action: WhenDone) -> Result<(), String> {
    // systemd-logind, allowed in the Flatpak's manifest; `false`: don't ask for a password.
    let method = if action == WhenDone::Sleep { "Suspend" } else { "PowerOff" };
    let bus = zbus::blocking::Connection::system().map_err(|e| e.to_string())?;
    bus.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1", Some("org.freedesktop.login1.Manager"), method, &(false,))
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
#[link(name = "powrprof")]
unsafe extern "system" {
    fn SetSuspendState(hibernate: u8, force: u8, wake_events_disabled: u8) -> u8;
}

#[cfg(windows)]
fn system_action(action: WhenDone) -> Result<(), String> {
    if action == WhenDone::Sleep {
        // SAFETY: no pointers; sleep (not hibernate), letting apps object, wake events kept.
        unsafe { SetSuspendState(0, 0, 0) };
        Ok(())
    } else {
        use std::os::windows::process::CommandExt;
        // shutdown.exe asks Windows to shut down as the Start menu does; CREATE_NO_WINDOW keeps a console away.
        std::process::Command::new("shutdown").args(["/s", "/t", "0"]).creation_flags(0x0800_0000).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}
