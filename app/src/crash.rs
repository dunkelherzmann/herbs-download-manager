//! Local crash reports: what happened, the version and the stack, in the app's own data folder. They
//! are never sent anywhere; the next start says where the report is. A panic writes one through the panic hook; a
//! native crash the hook never sees (a bad memory access, an abort; on Windows an unhandled exception) writes a short
//! one from a signal handler or the exception filter (`native`): what, the version and the address.

use std::path::{Path, PathBuf};

/// From here on a crash leaves a report in this folder.
pub fn install(dir: PathBuf) {
    // Read now, not while panicking: "macOS 27.2, arm64".
    let system = system();
    native::install(&dir, &header(&system));
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // One the app catches and goes on from (the AAC decoder's, on a damaged sound) is no crash.
        if hd_core::media::mp3::panic_is_caught() {
            return before(info);
        }
        let what = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown".into());
        let place = info.location().map_or_else(|| "unknown place".to_string(), |l| format!("{}:{}", l.file(), l.line()));
        // A panic where it can't unwind panics again on the same thread ("panic in a function that cannot unwind"),
        // then aborts: the first report, with the stack that matters, is the one.
        thread_local!(static WROTE: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) });
        let again = WROTE.with(|w| w.get().is_some_and(|at| at.elapsed() < native::SAME_CRASH));
        if !again {
            native::panicked();
            let _ = write(&dir, &system, &what, &place, &std::backtrace::Backtrace::force_capture().to_string());
            // Again once written: the stack can take seconds to read, and the abort that follows is judged from here.
            native::panicked();
            WROTE.with(|w| w.set(Some(std::time::Instant::now())));
        }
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
    let text = format!("{}{}\npanicked at {place}:\n{what}\n{stack}\n", header(system), now.format("%Y-%m-%d %H:%M:%S %:z"));
    std::fs::write(&path, text)?;
    Ok(path)
}

/// The report's first line: "Herb's Download Manager 0.2.31 (core 0.9.4), macOS 27.2, arm64".
fn header(system: &str) -> String {
    format!("{} {} (core {}), {system}\n", crate::APP_NAME, crate::VERSION, hd_core::version())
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

/// Native crashes. The handler runs in a crashed process, so everything it needs (the first line, the folder) is made at
/// install and the time zone kept current; it only does arithmetic and the system's own file calls (async-signal-safe on
/// the Mac and Linux). It then hands the crash on as it came, so the process still ends as that crash ends it (and
/// Rust's own stack overflow message still shows). One report per crash: an overflow that Rust turns into an abort
/// gives the first.
mod native {
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicPtr, Ordering};

    /// What the handler writes with, made at install.
    struct Ready {
        header: Vec<u8>,
        /// The folder's path with a separator at its end.
        #[cfg(unix)]
        dir: Vec<u8>,
        #[cfg(windows)]
        dir: Vec<u16>,
    }

    static READY: AtomicPtr<Ready> = AtomicPtr::new(std::ptr::null_mut());
    static WRITTEN: AtomicBool = AtomicBool::new(false);
    /// The report is written: a crash on another thread at the same moment waits for it before it ends the process.
    static DONE: AtomicBool = AtomicBool::new(false);

    /// Waits up to a second for the report another thread is writing.
    fn wait_for_report() {
        for _ in 0..100 {
            if DONE.load(Ordering::SeqCst) {
                return;
            }
            #[cfg(unix)]
            // SAFETY: nanosleep is async-signal-safe; the time is ours.
            unsafe {
                let ten_ms = libc::timespec { tv_sec: 0, tv_nsec: 10_000_000 };
                libc::nanosleep(&ten_ms, std::ptr::null_mut());
            }
            #[cfg(not(unix))]
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    /// The local time's offset from UTC, in seconds, kept current while the app runs (a clock change, a new time
    /// zone): working it out in the handler isn't safe.
    static OFFSET: AtomicI64 = AtomicI64::new(0);

    /// A panic's report written this long before an abort is that abort's: Rust aborts straight after a panic where it
    /// can't unwind, and the panic's report has the stack.
    pub const SAME_CRASH: std::time::Duration = std::time::Duration::from_secs(2);
    /// When the panic hook last wrote a report, in seconds since 1970 (0: never).
    static PANICKED: AtomicI64 = AtomicI64::new(0);
    /// The thread it wrote it on: only that thread's abort is the panic's.
    #[cfg(unix)]
    static PANICKED_ON: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    pub fn panicked() {
        #[cfg(unix)]
        // SAFETY: pthread_self has no preconditions.
        PANICKED_ON.store(unsafe { libc::pthread_self() } as usize, Ordering::SeqCst);
        PANICKED.store(now(), Ordering::SeqCst);
    }

    /// Seconds since 1970, safe in a signal handler.
    fn now() -> i64 {
        #[cfg(unix)]
        // SAFETY: time() with no pointer is async-signal-safe.
        return unsafe { libc::time(std::ptr::null_mut()) } as i64;
        #[cfg(not(unix))]
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
    }

    fn refresh_zone() {
        OFFSET.store(i64::from(chrono::Local::now().offset().local_minus_utc()), Ordering::SeqCst);
    }

    pub fn install(dir: &Path, header: &str) {
        let _ = std::fs::create_dir_all(dir);
        refresh_zone();
        #[cfg(unix)]
        let dir = {
            use std::os::unix::ffi::OsStrExt;
            let mut d = dir.as_os_str().as_bytes().to_vec();
            d.push(b'/');
            d
        };
        #[cfg(windows)]
        let dir = {
            use std::os::windows::ffi::OsStrExt;
            let mut d: Vec<u16> = dir.as_os_str().encode_wide().collect();
            d.push(u16::from(b'\\'));
            d
        };
        #[cfg(not(any(unix, windows)))]
        let _ = dir;
        let ready = Box::new(Ready {
            header: header.as_bytes().to_vec(),
            #[cfg(any(unix, windows))]
            dir,
        });
        // A later install (a test's) points the handler at its own folder; the old one is left, as the handler may
        // be reading it.
        READY.store(Box::into_raw(ready), Ordering::SeqCst);
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            handle();
            let _ = std::thread::Builder::new().name("crash-zone".into()).spawn(|| loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                refresh_zone();
            });
        });
    }

    /// The handler's buffers, here and not on its stack: Rust gives each thread a small signal stack (on Linux too
    /// small for three of them in a debug build: the handler crashed in it), and only one handler ever writes
    /// (`WRITTEN`).
    struct Scratch {
        text: Text,
        name: Text,
        path: Text,
        #[cfg(windows)]
        wide: [u16; 1024],
    }
    struct Shared(std::cell::UnsafeCell<Scratch>);
    // SAFETY: only the one handler that won `WRITTEN` touches it.
    unsafe impl Sync for Shared {}
    static SCRATCH: Shared = Shared(std::cell::UnsafeCell::new(Scratch {
        text: Text::new(),
        name: Text::new(),
        path: Text::new(),
        #[cfg(windows)]
        wide: [0; 1024],
    }));

    /// A report in a fixed buffer: nothing in a crashed process allocates.
    struct Text {
        buf: [u8; 1024],
        len: usize,
    }

    impl Text {
        const fn new() -> Text {
            Text { buf: [0; 1024], len: 0 }
        }
        fn clear(&mut self) {
            self.len = 0;
        }
        fn push(&mut self, bytes: &[u8]) {
            let n = bytes.len().min(self.buf.len() - self.len);
            self.buf[self.len..self.len + n].copy_from_slice(&bytes[..n]);
            self.len += n;
        }
        /// `n` in decimal, at least `width` digits.
        fn num(&mut self, mut n: u64, width: usize) {
            let mut digits = [b'0'; 20];
            let mut i = digits.len();
            while n > 0 || digits.len() - i < width.max(1) {
                i -= 1;
                digits[i] = b'0' + (n % 10) as u8;
                n /= 10;
            }
            self.push(&digits[i..]);
        }
        fn hex(&mut self, mut n: u64) {
            let mut digits = [b'0'; 16];
            let mut i = digits.len();
            while n > 0 || i == digits.len() {
                i -= 1;
                digits[i] = b"0123456789abcdef"[(n % 16) as usize];
                n /= 16;
            }
            self.push(b"0x");
            self.push(&digits[i..]);
        }
        fn bytes(&self) -> &[u8] {
            &self.buf[..self.len]
        }
    }

    /// The time as the reports have it: (year, month, day, hour, minute, second).
    type Stamp = (u64, u64, u64, u64, u64, u64);

    /// The file's name: "2026-12-03 09-41-07.txt", or "… (2).txt" when that one is there.
    fn name(name: &mut Text, t: Stamp, n: u64) {
        name.clear();
        name.num(t.0, 4);
        name.push(b"-");
        name.num(t.1, 2);
        name.push(b"-");
        name.num(t.2, 2);
        name.push(b" ");
        name.num(t.3, 2);
        name.push(b"-");
        name.num(t.4, 2);
        name.push(b"-");
        name.num(t.5, 2);
        if n > 1 {
            name.push(b" (");
            name.num(n, 1);
            name.push(b")");
        }
        name.push(b".txt");
    }

    /// The report: the first line, the time, then "crashed: WHAT at address 0x10".
    fn report(text: &mut Text, ready: &Ready, t: Stamp, offset: i64, what: &[u8], address: Option<u64>) {
        text.clear();
        text.push(&ready.header);
        text.num(t.0, 4);
        text.push(b"-");
        text.num(t.1, 2);
        text.push(b"-");
        text.num(t.2, 2);
        text.push(b" ");
        text.num(t.3, 2);
        text.push(b":");
        text.num(t.4, 2);
        text.push(b":");
        text.num(t.5, 2);
        text.push(b" ");
        zone_text(text, offset);
        text.push(b"\ncrashed: ");
        text.push(what);
        if let Some(a) = address {
            text.push(b" at address ");
            text.hex(a);
        }
        text.push(b"\n");
    }

    /// "+01:00", "-05:30".
    fn zone_text(text: &mut Text, offset: i64) {
        text.push(if offset < 0 { b"-" } else { b"+" });
        let m = offset.unsigned_abs() / 60;
        text.num(m / 60, 2);
        text.push(b":");
        text.num(m % 60, 2);
    }

    /// The report's path, NUL-ended for open(), in `path`; false when it doesn't fit the buffer.
    #[cfg(unix)]
    fn path(path: &mut Text, name_buf: &mut Text, dir: &[u8], t: Stamp, n: u64) -> bool {
        name(name_buf, t, n);
        path.clear();
        if dir.len() + name_buf.len + 1 > path.buf.len() {
            return false;
        }
        path.push(dir);
        path.push(name_buf.bytes());
        path.push(b"\0");
        true
    }

    /// Days since 1970-01-01 to (year, month, day) (Howard Hinnant's civil_from_days).
    #[cfg(unix)]
    fn civil(days: i64) -> (u64, u64, u64) {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        (y as u64, m as u64, d as u64)
    }

    #[cfg(unix)]
    const SIGNALS: [libc::c_int; 4] = [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGABRT];

    /// Each signal's action before ours, handed the crash after the report.
    #[cfg(unix)]
    static BEFORE: std::sync::OnceLock<[libc::sigaction; 4]> = std::sync::OnceLock::new();

    #[cfg(unix)]
    fn handle() {
        // SAFETY: plain sigaction calls with zeroed, then filled, structs.
        unsafe {
            let mut before: [libc::sigaction; 4] = std::mem::zeroed();
            for (i, &sig) in SIGNALS.iter().enumerate() {
                libc::sigaction(sig, std::ptr::null(), &mut before[i]);
            }
            let _ = BEFORE.set(before);
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = crashed as *const () as usize;
            // On the thread's own signal stack where Rust gave it one, so a stack overflow can be written down too.
            action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            libc::sigemptyset(&mut action.sa_mask);
            for sig in SIGNALS {
                libc::sigaction(sig, &action, std::ptr::null_mut());
            }
        }
    }

    /// What the report says crashed, and the address it touched where there is one: none for an abort, nor for a
    /// signal another process sent (`kill -SEGV`), whose address field holds the sender's pid and uid on Linux.
    #[cfg(unix)]
    fn described(sig: libc::c_int, sent: bool, address: u64) -> (&'static [u8], Option<u64>) {
        let what: &[u8] = match (sig, sent) {
            (libc::SIGSEGV, false) => b"SIGSEGV (bad memory access)",
            (libc::SIGBUS, false) => b"SIGBUS (bad memory access)",
            (libc::SIGILL, false) => b"SIGILL (illegal instruction)",
            (libc::SIGSEGV, true) => b"SIGSEGV, sent by another process",
            (libc::SIGBUS, true) => b"SIGBUS, sent by another process",
            (libc::SIGILL, true) => b"SIGILL, sent by another process",
            (_, true) => b"SIGABRT, sent by another process",
            _ => b"SIGABRT (aborted)",
        };
        (what, (sig != libc::SIGABRT && !sent).then_some(address))
    }

    /// Whether another process sent the signal: on Linux a signal from kill, tkill or sigqueue has si_code 0 or
    /// below (a fault's is above), and the sender's pid, which is ours for our own abort. The Mac's si_code doesn't
    /// tell a sent signal from a fault, so there it's never taken as sent.
    #[cfg(unix)]
    unsafe fn sent(info: &libc::siginfo_t) -> bool {
        #[cfg(target_os = "linux")]
        {
            info.si_code <= 0 && unsafe { info.si_pid() } != unsafe { libc::getpid() }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = info;
            false
        }
    }

    #[cfg(unix)]
    extern "C" fn crashed(sig: libc::c_int, info: *mut libc::siginfo_t, context: *mut libc::c_void) {
        // SAFETY: async-signal-safe calls only (time, open, write, close, sigaction, raise); `info` and `context`
        // are the system's, handed on as they came; the old handler was a handler of this signal.
        unsafe {
            let ready = READY.load(Ordering::SeqCst);
            let a_panics = sig == libc::SIGABRT
                && PANICKED_ON.load(Ordering::SeqCst) == libc::pthread_self() as usize
                && now() - PANICKED.load(Ordering::SeqCst) <= SAME_CRASH.as_secs() as i64;
            if !ready.is_null() && !a_panics && !WRITTEN.swap(true, Ordering::SeqCst) {
                let (what, address) = described(sig, !info.is_null() && sent(&*info), if info.is_null() { 0 } else { (*info).si_addr() as u64 });
                write(&*ready, what, address);
                DONE.store(true, Ordering::SeqCst);
            } else if WRITTEN.load(Ordering::SeqCst) {
                wait_for_report();
            }
            // The old handler has its say (Rust's stack overflow message, which then aborts); then the signal ends the
            // process as it would without either. Raised again, not left to the fault coming back: a signal sent
            // from outside (kill -SEGV) comes back by no fault, and the Mac doesn't say which it was (si_code 2
            // either way).
            if let Some(before) = BEFORE.get() {
                // Ours is done: each signal goes back to its old action, so the abort that Rust's overflow message
                // ends with doesn't come back here, a second frame on a signal stack too small for it on Linux.
                for (i, &s) in SIGNALS.iter().enumerate() {
                    libc::sigaction(s, &before[i], std::ptr::null_mut());
                }
                let old = &before[SIGNALS.iter().position(|&s| s == sig).unwrap_or(0)];
                let h = old.sa_sigaction;
                if h != libc::SIG_DFL && h != libc::SIG_IGN && h != crashed as *const () as usize {
                    if old.sa_flags & libc::SA_SIGINFO != 0 {
                        let f: extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void) = std::mem::transmute(h);
                        f(sig, info, context);
                    } else {
                        let f: extern "C" fn(libc::c_int) = std::mem::transmute(h);
                        f(sig);
                    }
                }
            }
            let mut default: libc::sigaction = std::mem::zeroed();
            default.sa_sigaction = libc::SIG_DFL;
            libc::sigaction(sig, &default, std::ptr::null_mut());
            // Blocked until the handler returns, then ends the process by this signal.
            libc::raise(sig);
        }
    }

    #[cfg(unix)]
    unsafe fn write(ready: &Ready, what: &[u8], address: Option<u64>) {
        let offset = OFFSET.load(Ordering::SeqCst);
        let secs = unsafe { libc::time(std::ptr::null_mut()) } as i64 + offset;
        let (y, mo, d) = civil(secs.div_euclid(86_400));
        let s = secs.rem_euclid(86_400) as u64;
        let t = (y, mo, d, s / 3600, s / 60 % 60, s % 60);
        // SAFETY: this handler won `WRITTEN`, so the buffers are its own.
        let Scratch { text, name, path: file, .. } = unsafe { &mut *SCRATCH.0.get() };
        report(text, ready, t, offset, what, address);
        for n in 1..=20 {
            if !path(file, name, &ready.dir, t, n) {
                return;
            }
            let path = &*file;
            let fd = unsafe { libc::open(path.bytes().as_ptr().cast(), libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL, 0o644) };
            if fd >= 0 {
                let mut done = 0;
                while done < text.len {
                    let wrote = unsafe { libc::write(fd, text.bytes()[done..].as_ptr().cast(), text.len - done) };
                    if wrote <= 0 {
                        break;
                    }
                    done += wrote as usize;
                }
                unsafe { libc::close(fd) };
                return;
            }
        }
    }

    #[cfg(windows)]
    fn handle() {
        use windows::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter;
        // SAFETY: sets the process's filter to a function that lives as long as it.
        unsafe { SetUnhandledExceptionFilter(Some(crashed)) };
    }

    /// Windows asks this before it ends a process for an exception nothing caught; it then goes on as before
    /// (Windows Error Reporting, the exit code).
    #[cfg(windows)]
    unsafe extern "system" fn crashed(pointers: *const windows::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
        use windows::Win32::Foundation::EXCEPTION_ACCESS_VIOLATION;
        // EXCEPTION_CONTINUE_SEARCH: Windows ends the process as it would have.
        const ON: i32 = 0;
        let ready = READY.load(Ordering::SeqCst);
        if ready.is_null() || pointers.is_null() {
            return ON;
        }
        if WRITTEN.swap(true, Ordering::SeqCst) {
            wait_for_report();
            return ON;
        }
        // SAFETY: the record is the system's, valid during the call.
        let record = unsafe { &*(*pointers).ExceptionRecord };
        let code = record.ExceptionCode.0 as u32;
        // SAFETY: this filter won `WRITTEN`, so the buffers are its own; `path` holds what happened (Windows builds the
        // path in `wide`).
        let what = unsafe { &mut (*SCRATCH.0.get()).path };
        what.clear();
        what.push(b"exception ");
        what.hex(u64::from(code));
        // An access violation's second detail is the address it touched; otherwise the code's own address.
        let address = if record.ExceptionCode == EXCEPTION_ACCESS_VIOLATION && record.NumberParameters >= 2 {
            what.push(b" (bad memory access)");
            record.ExceptionInformation[1] as u64
        } else {
            record.ExceptionAddress as u64
        };
        unsafe { write(&*ready, Some(address)) };
        DONE.store(true, Ordering::SeqCst);
        ON
    }

    #[cfg(windows)]
    unsafe fn write(ready: &Ready, address: Option<u64>) {
        use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE};
        use windows::Win32::Storage::FileSystem::{CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_NONE, WriteFile};
        use windows::Win32::System::SystemInformation::GetLocalTime;
        let offset = OFFSET.load(Ordering::SeqCst);
        let now = unsafe { GetLocalTime() };
        let t = (now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond);
        let t = (u64::from(t.0), u64::from(t.1), u64::from(t.2), u64::from(t.3), u64::from(t.4), u64::from(t.5));
        // SAFETY: the caller won `WRITTEN`, so the buffers are its own.
        let Scratch { text, name: name_buf, path: what, wide: path } = unsafe { &mut *SCRATCH.0.get() };
        report(text, ready, t, offset, what.bytes(), address);
        for n in 1..=20 {
            name(name_buf, t, n);
            let len = ready.dir.len() + name_buf.len;
            if len + 1 > path.len() {
                return;
            }
            path[..ready.dir.len()].copy_from_slice(&ready.dir);
            for (i, &b) in name_buf.bytes().iter().enumerate() {
                path[ready.dir.len() + i] = u16::from(b);
            }
            path[len] = 0;
            let file = unsafe { CreateFileW(windows_core::PCWSTR(path.as_ptr()), GENERIC_WRITE.0, FILE_SHARE_NONE, None, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, None) };
            if let Ok(file) = file {
                let _ = unsafe { WriteFile(file, Some(text.bytes()), None, None) };
                let _ = unsafe { CloseHandle(file) };
                return;
            }
        }
    }

    #[cfg(not(any(unix, windows)))]
    fn handle() {}

    #[cfg(test)]
    mod tests {
        use super::*;

        #[cfg(unix)]
        #[test]
        fn a_signal_sent_from_outside_is_said_to_be_sent_with_no_address() {
            assert_eq!(described(libc::SIGSEGV, false, 0x10), (&b"SIGSEGV (bad memory access)"[..], Some(0x10)));
            assert_eq!(described(libc::SIGBUS, false, 0x20), (&b"SIGBUS (bad memory access)"[..], Some(0x20)));
            assert_eq!(described(libc::SIGILL, false, 0x30), (&b"SIGILL (illegal instruction)"[..], Some(0x30)));
            assert_eq!(described(libc::SIGABRT, false, 0x40), (&b"SIGABRT (aborted)"[..], None));
            assert_eq!(described(libc::SIGSEGV, true, 0x3e8001f1590), (&b"SIGSEGV, sent by another process"[..], None));
            assert_eq!(described(libc::SIGBUS, true, 1), (&b"SIGBUS, sent by another process"[..], None));
            assert_eq!(described(libc::SIGILL, true, 1), (&b"SIGILL, sent by another process"[..], None));
            assert_eq!(described(libc::SIGABRT, true, 1), (&b"SIGABRT, sent by another process"[..], None));
        }

        #[test]
        fn the_report_and_its_name_are_written_without_allocating() {
            let ready = Ready { header: b"HDM 0.2.9 (core 0.9.4), macOS 27.2, arm64\n".to_vec(), #[cfg(unix)] dir: b"/x/".to_vec(), #[cfg(windows)] dir: vec![] };
            let t = (2026, 12, 3, 9, 41, 7);
            let mut buf = Text::new();
            name(&mut buf, t, 1);
            assert_eq!(buf.bytes(), b"2026-12-03 09-41-07.txt");
            name(&mut buf, t, 2);
            assert_eq!(buf.bytes(), b"2026-12-03 09-41-07 (2).txt");
            report(&mut buf, &ready, t, 3600, b"SIGSEGV (bad memory access)", Some(0x10));
            assert_eq!(String::from_utf8_lossy(buf.bytes()), "HDM 0.2.9 (core 0.9.4), macOS 27.2, arm64\n2026-12-03 09:41:07 +01:00\ncrashed: SIGSEGV (bad memory access) at address 0x10\n");
            report(&mut buf, &ready, t, 3600, b"SIGABRT (aborted)", None);
            assert_eq!(String::from_utf8_lossy(buf.bytes()).lines().last(), Some("crashed: SIGABRT (aborted)"), "the buffer starts afresh");
            let mut zero = Text::new();
            zero.hex(0);
            zero.num(0, 1);
            assert_eq!(zero.bytes(), b"0x00");
        }

        #[test]
        fn the_zone_follows_a_clock_change_after_start() {
            // As if the app started before the clocks changed.
            OFFSET.store(-123_456, Ordering::SeqCst);
            refresh_zone();
            assert_eq!(OFFSET.load(Ordering::SeqCst), i64::from(chrono::Local::now().offset().local_minus_utc()));
            let mut zone = Text::new();
            zone_text(&mut zone, -5 * 3600 - 30 * 60);
            zone_text(&mut zone, 3600);
            zone_text(&mut zone, 0);
            assert_eq!(zone.bytes(), b"-05:30+01:00+00:00");
        }

        #[cfg(unix)]
        #[test]
        fn a_path_too_long_for_the_buffer_is_not_opened() {
            let t = (2026, 12, 3, 9, 41, 7);
            let long = vec![b'd'; 1010];
            let (mut file, mut name) = (Text::new(), Text::new());
            assert!(!path(&mut file, &mut name, &long, t, 1), "no NUL would fit");
            assert!(path(&mut file, &mut name, b"/x/", t, 1), "fits");
            assert_eq!(file.bytes(), b"/x/2026-12-03 09-41-07.txt\0");
        }

        #[cfg(unix)]
        #[test]
        fn days_become_dates_across_years_and_leap_days() {
            assert_eq!(civil(0), (1970, 1, 1));
            assert_eq!(civil(-1), (1969, 12, 31));
            assert_eq!(civil(19_782), (2024, 2, 29));
            assert_eq!(civil(20_605), (2026, 6, 1));
            assert_eq!(civil(11_016), (2000, 2, 29));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_leaves_a_report_that_is_shown_once() {
        let dir = hd_core::scratch::Scratch::path("hdm-crash", ""); // removed when the test ends, passed or failed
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
