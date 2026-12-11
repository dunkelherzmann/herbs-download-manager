//! How each kind of copy takes its checked update (docs/self-update.md, "How each kind of install replaces itself"):
//! the Mac `.app` and the portable programs (Windows `.exe`, Linux binary) unpack the new copy next to themselves,
//! check it, swap it in and open it once this copy has quit; an installed Windows copy runs the downloaded installer
//! silently once it has quit; the Flatpak, a translocated Mac copy and a copy in a folder the user can't write keep
//! the checked file in Downloads and say what to do.

use std::path::{Path, PathBuf};
use std::time::Duration;
use std::io::Read as _;
use std::process::Command;

use crate::text::fill;
use crate::update::text as t;

/// The Mac's own tools, at their fixed places (never from PATH).
#[cfg(target_os = "macos")]
const DITTO: &str = "/usr/bin/ditto";
#[cfg(target_os = "macos")]
const CODESIGN: &str = "/usr/bin/codesign";
#[cfg(target_os = "macos")]
const PLISTBUDDY: &str = "/usr/libexec/PlistBuddy";

/// The staging folder an update unpacks into, next to the copy it replaces (the same disk, so the swap is a rename).
pub const STAGING_PREFIX: &str = ".hdm-update-";
/// What a swapped-out portable program is renamed to until the next start removes it (Windows can rename a running
/// program but not delete it).
pub const OLD_SUFFIX: &str = ".old";

/// This copy's kind, from where it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Install {
    /// A Mac `.app` in a folder the user can write.
    Mac { app: PathBuf },
    /// Windows, installed by the installer; `all_users` under Program Files (`install-windows.ps1`'s), which asks for
    /// administrator rights.
    WindowsInstalled { exe: PathBuf, all_users: bool },
    /// The Windows `.exe` from the zip, or the Linux binary from its archive, in a folder the user can write.
    Portable { exe: PathBuf },
    /// The Flatpak: it can't install a file over itself from inside its sandbox.
    Flatpak,
    /// A Mac copy opened from where the browser saved it (translocated), or any copy in a folder the user can't write.
    CantReplace { at: PathBuf },
}

impl Install {
    /// This copy's kind.
    pub fn detect() -> Install {
        let exe = std::env::current_exe().unwrap_or_default();
        let flatpak = std::env::var_os("FLATPAK_ID").is_some() || Path::new("/.flatpak-info").exists();
        Install::detect_at(&exe, flatpak)
    }

    /// The kind of a copy whose program is `exe`.
    pub fn detect_at(exe: &Path, flatpak: bool) -> Install {
        if flatpak {
            return Install::Flatpak;
        }
        if cfg!(target_os = "macos") {
            let Some(app) = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")) else {
                // A bare program (cargo run): it has nothing of a release's to take.
                return Install::CantReplace { at: exe.to_path_buf() };
            };
            let translocated = app.to_string_lossy().contains("/AppTranslocation/");
            let folder = app.parent().unwrap_or(Path::new("/"));
            if translocated || !writable(folder) {
                return Install::CantReplace { at: app.to_path_buf() };
            }
            return Install::Mac { app: app.to_path_buf() };
        }
        let folder = exe.parent().unwrap_or(Path::new("/"));
        if cfg!(windows) && folder.join("unins000.exe").exists() {
            let under = |var: &str| std::env::var_os(var).is_some_and(|d| !d.is_empty() && exe.starts_with(d));
            return Install::WindowsInstalled { exe: exe.to_path_buf(), all_users: under("ProgramFiles") || under("ProgramW6432") };
        }
        if !writable(folder) {
            return Install::CantReplace { at: exe.to_path_buf() };
        }
        Install::Portable { exe: exe.to_path_buf() }
    }

    /// Whether it replaces itself (otherwise the checked file goes to Downloads).
    pub fn replaces_itself(&self) -> bool {
        !matches!(self, Install::Flatpak | Install::CantReplace { .. })
    }

    /// The release's file for this kind of copy.
    pub fn file_name(&self, version: &str) -> String {
        let base = format!("Herbs-Download-Manager-{version}");
        match self {
            Install::Flatpak => format!("{base}-Linux.flatpak"),
            Install::WindowsInstalled { .. } => format!("{base}-Windows-Setup.exe"),
            _ if cfg!(target_os = "macos") => format!("{base}-macOS.zip"),
            _ if cfg!(windows) => format!("{base}-Windows.zip"),
            _ => format!("{base}-Linux-{}.tar.gz", std::env::consts::ARCH),
        }
    }

    /// Where its download goes: next to the copy for one that replaces itself, Downloads for the others, the
    /// temporary folder for the Windows installer.
    pub fn download_folder(&self, version: &str) -> PathBuf {
        match self {
            Install::Mac { app } => staging(app, version),
            Install::Portable { exe } => staging(exe, version),
            Install::WindowsInstalled { .. } => std::env::temp_dir().join(format!("{}{version}", STAGING_PREFIX.trim_start_matches('.'))),
            Install::Flatpak | Install::CantReplace { .. } => crate::downloads_folder(),
        }
    }

    /// What the alert after a download-only update says to do.
    pub fn what_to_do(&self, version: &str) -> String {
        match self {
            Install::Flatpak => t::OPEN_FROM_DOWNLOADS.to_string(),
            _ if cfg!(target_os = "macos") => fill(t::MOVE_TO_APPLICATIONS, &[("version", version)]),
            _ => fill(t::PUT_IN_PLACE, &[("version", version)]),
        }
    }
}

/// The staging folder for `version`, beside `copy` (the `.app` or the program).
pub fn staging(copy: &Path, version: &str) -> PathBuf {
    copy.parent().unwrap_or(Path::new(".")).join(format!("{STAGING_PREFIX}{version}"))
}

/// Whether the user can write in `folder` (tried, not guessed from its permissions).
pub fn writable(folder: &Path) -> bool {
    let probe = folder.join(format!(".hdm-write-test-{}", std::process::id()));
    match std::fs::File::create(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// A checked download made ready to take this copy's place: for the Mac, the new `.app`; for a portable copy, the
/// new programs by the name they replace; for the installer, the installer.
#[derive(Debug)]
pub enum Ready {
    App { new: PathBuf, old: PathBuf },
    Programs { pairs: Vec<(PathBuf, PathBuf)> },
    Installer { setup: PathBuf, exe: PathBuf, all_users: bool },
}

/// Unpacks and checks `file` for `install`. Nothing of this copy changes yet.
pub fn prepare(install: &Install, file: &Path) -> Result<Ready, String> {
    match install {
        Install::Mac { app } => prepare_app(app, file),
        Install::Portable { exe } => {
            let folder = file.parent().ok_or(t::BAD_ARCHIVE)?.join("new");
            let _ = std::fs::remove_dir_all(&folder);
            unpack(file, &folder)?;
            let names = program_names(exe);
            let mut pairs = Vec::new();
            for name in &names {
                match find_file(&folder, name) {
                    Some(new) => pairs.push((new, exe.with_file_name(name))),
                    None if name == &names[0] => return Err(fill(t::NOT_IN_ARCHIVE, &[("file", name)])),
                    None => {}
                }
            }
            check_runs(&pairs[0].0)?;
            Ok(Ready::Programs { pairs })
        }
        Install::WindowsInstalled { exe, all_users } => Ok(Ready::Installer { setup: file.to_path_buf(), exe: exe.clone(), all_users: *all_users }),
        Install::Flatpak | Install::CantReplace { .. } => Err(t::NOT_REPLACED.to_string()),
    }
}

/// The app's program and `hdm` beside it, by this system's names, and on Linux `hdm-pages` (pages out of sight, Part
/// II §15); the first is the app's own.
fn program_names(exe: &Path) -> Vec<String> {
    let own = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let hdm = if cfg!(windows) { "hdm.exe" } else { "hdm" };
    let mut names = vec![own, hdm.to_string()];
    if cfg!(target_os = "linux") {
        names.push("hdm-pages".to_string());
    }
    names
}

/// Finds `name` in `folder` or one level down (the Linux archive holds a folder named for its version).
fn find_file(folder: &Path, name: &str) -> Option<PathBuf> {
    let direct = folder.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path().join(name)).find(|p| p.is_file())
}

/// The new program starts and its engine answers (`--self-check`, as the build scripts check each build).
/// One that prints nothing (a Windows window program) is named by its exit code; one that hangs is stopped.
fn check_runs(program: &Path) -> Result<(), String> {
    use std::process::Stdio;
    // A program another thread starts just after the file was written holds it open for writing until that program
    // runs, and Linux refuses to run a file open for writing ("Text file busy"): that passes in a moment.
    let busy_until = std::time::Instant::now() + BUSY_TIME;
    let mut child = loop {
        match Command::new(program).arg("--self-check").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && std::time::Instant::now() < busy_until => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            spawned => break spawned.map_err(|e| fill(t::UNCHANGED, &[("error", &e.to_string())]))?,
        }
    };
    // Both outputs are read while it runs, so a program that says a lot never waits on a full pipe.
    let stdout = child.stdout.take().map(drain);
    let stderr = child.stderr.take().map(drain);
    let deadline = std::time::Instant::now() + SELF_CHECK_TIME;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(t::SELF_CHECK_HUNG.into());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    if status.success() {
        return Ok(());
    }
    // A program it started may keep an output open: what came within a second is enough to name the cause.
    let said = [stdout, stderr]
        .into_iter()
        .flatten()
        .filter_map(|got| got.recv_timeout(std::time::Duration::from_secs(1)).ok())
        .map(|b| String::from_utf8_lossy(&b).trim().to_string())
        .find(|s| !s.is_empty());
    let code = status.code().map_or_else(|| "none".to_string(), |c| c.to_string());
    Err(said.unwrap_or_else(|| fill(t::SELF_CHECK_FAILED, &[("code", &code)])))
}

/// Reads `pipe` to its end on a thread of its own, keeping the first few kilobytes.
fn drain(mut pipe: impl std::io::Read + Send + 'static) -> std::sync::mpsc::Receiver<Vec<u8>> {
    const KEPT: usize = 4096;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        let mut buf = [0u8; 8192];
        while let Ok(n) = pipe.read(&mut buf) {
            if n == 0 {
                break;
            }
            let room = KEPT.saturating_sub(kept.len()).min(n);
            kept.extend_from_slice(&buf[..room]);
        }
        let _ = tx.send(kept);
    });
    rx
}

/// How long a new program may stay "busy" (open for writing in another process) before it is taken as failing.
const BUSY_TIME: std::time::Duration = std::time::Duration::from_secs(5);

/// How long a new program gets to answer `--self-check`.
const SELF_CHECK_TIME: std::time::Duration = std::time::Duration::from_secs(30);

#[cfg(target_os = "macos")]
fn prepare_app(app: &Path, zip: &Path) -> Result<Ready, String> {
    let folder = zip.parent().ok_or(t::BAD_ARCHIVE)?.join("new");
    let _ = std::fs::remove_dir_all(&folder);
    let unpacked = Command::new(DITTO).arg("-x").arg("-k").arg(zip).arg(&folder).status().map_err(|e| e.to_string())?;
    let new = std::fs::read_dir(&folder)
        .ok()
        .and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "app")))
        .filter(|_| unpacked.success())
        .ok_or(t::BAD_ARCHIVE)?;
    let signed = Command::new(CODESIGN).args(["--verify", "--strict"]).arg(&new).status().map_err(|e| e.to_string())?;
    if !signed.success() {
        return Err(t::BAD_SIGNATURE.to_string());
    }
    if bundle_id(&new).is_none() || bundle_id(&new) != bundle_id(app) {
        return Err(t::NOT_SAME_APP.to_string());
    }
    Ok(Ready::App { new, old: app.to_path_buf() })
}

#[cfg(not(target_os = "macos"))]
fn prepare_app(_app: &Path, _zip: &Path) -> Result<Ready, String> {
    Err(t::BAD_ARCHIVE.to_string())
}

#[cfg(target_os = "macos")]
fn bundle_id(app: &Path) -> Option<String> {
    let out = Command::new(PLISTBUDDY).args(["-c", "Print :CFBundleIdentifier"]).arg(app.join("Contents/Info.plist")).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

/// How long a move waits out a file held by something else (a virus scan of the file just downloaded).
const HELD_FOR: Duration = Duration::from_secs(10);

/// Runs `step` again every 100 ms while it fails with an error `held` calls a hold-up, for up to `wait`.
fn retry_while<T>(held: impl Fn(&std::io::Error) -> bool, wait: Duration, mut step: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let until = std::time::Instant::now() + wait;
    loop {
        match step() {
            Err(e) if held(&e) && std::time::Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
            done => return done,
        }
    }
}

/// Windows refuses to move a file another process has open: a sharing violation (32) or, from some virus scanners,
/// access denied (5). Both pass once the scan lets go (GitHub's Windows runner, #361).
fn held(e: &std::io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(32) | Some(5))
}

/// `std::fs::rename`, waiting out a file held for a moment.
fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> std::io::Result<()> {
    retry_while(held, HELD_FOR, || std::fs::rename(&from, &to))
}

/// Puts the new copy in place of this one. A failed swap puts the old one back.
pub fn swap(ready: &Ready) -> Result<(), String> {
    let error = |e: std::io::Error| fill(t::UNCHANGED, &[("error", &e.to_string())]);
    match ready {
        Ready::App { new, old } => {
            let aside = new.parent().unwrap_or(Path::new(".")).join("old.app");
            let _ = std::fs::remove_dir_all(&aside);
            rename(old, &aside).map_err(error)?;
            if let Err(e) = rename(new, old) {
                let _ = rename(&aside, old);
                return Err(error(e));
            }
            // The old copy goes to the Trash, so it can still be put back by hand; with no Trash it stays beside the
            // new one as "… (old).app", out of the staging folder the next start removes.
            if hd_core::trash::to_system_trash(&aside).is_err() {
                let stem = old.file_stem().unwrap_or_default().to_string_lossy().to_string();
                let kept = old.with_file_name(format!("{stem} (old).app"));
                if !kept.exists() {
                    let _ = rename(&aside, &kept);
                }
            }
            Ok(())
        }
        Ready::Programs { pairs } => {
            let mut done: Vec<&PathBuf> = Vec::new();
            for (new, place) in pairs {
                let aside = aside_of(place);
                let _ = std::fs::remove_file(&aside);
                let had = place.exists();
                let moved = (if had { rename(place, &aside) } else { Ok(()) }).and_then(|()| rename(new, place));
                if let Err(e) = moved {
                    if had && !place.exists() {
                        let _ = rename(&aside, place);
                    }
                    for put in done {
                        let _ = std::fs::remove_file(put);
                        let _ = rename(aside_of(put), put);
                    }
                    return Err(error(e));
                }
                done.push(place);
            }
            Ok(())
        }
        Ready::Installer { .. } => Ok(()),
    }
}

/// Where a swapped-out program waits for the next start.
pub fn aside_of(place: &Path) -> PathBuf {
    let mut name = place.file_name().unwrap_or_default().to_os_string();
    name.push(OLD_SUFFIX);
    place.with_file_name(name)
}

/// What an update left beside this copy, removed at its next start: swapped-out programs and staging folders.
pub fn clean_up(install: &Install) {
    let (folder, names) = match install {
        Install::Mac { app } => (app.parent().map(Path::to_path_buf), Vec::new()),
        Install::Portable { exe } => (exe.parent().map(Path::to_path_buf), program_names(exe)),
        _ => (None, Vec::new()),
    };
    let Some(folder) = folder else { return };
    for name in names {
        let _ = std::fs::remove_file(aside_of(&folder.join(name)));
    }
    if let Ok(entries) = std::fs::read_dir(&folder) {
        for e in entries.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(STAGING_PREFIX)) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Opens the new copy once this one (process `pid`) has quit, running the installer first for an installed Windows
/// copy. The app quits right after.
pub fn restart_after_quit(ready: &Ready, pid: u32) -> Result<(), String> {
    let spawned = match ready {
        #[cfg(windows)]
        Ready::Installer { setup, exe, all_users } => {
            let mut args = vec!["'/VERYSILENT'", "'/SUPPRESSMSGBOXES'", "'/NORESTART'"];
            if *all_users {
                args.push("'/ALLUSERS'");
            }
            let elevate = if *all_users { " -Verb RunAs" } else { "" };
            let script = format!(
                "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Start-Process -Wait -FilePath {}{elevate} -ArgumentList {}; Remove-Item -LiteralPath {} -ErrorAction SilentlyContinue; Start-Process -FilePath {}",
                quoted(setup),
                args.join(","),
                quoted(setup),
                quoted(exe)
            );
            powershell(&script)
        }
        #[cfg(windows)]
        Ready::Programs { pairs } => {
            let exe = &pairs[0].1;
            powershell(&format!("Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Start-Process -FilePath {}", quoted(exe)))
        }
        #[cfg(unix)]
        Ready::App { old: app, .. } => {
            // The app's own program, opened directly: a test copy keeps its HD_DATA_DIR.
            let own = std::env::current_exe().ok().and_then(|e| e.file_name().map(|n| n.to_os_string())).unwrap_or_default();
            wait_then_run(pid, &app.join("Contents/MacOS").join(own))
        }
        #[cfg(unix)]
        Ready::Programs { pairs } => wait_then_run(pid, &pairs[0].1),
        #[allow(unreachable_patterns)]
        _ => return Err(t::NOT_REPLACED.to_string()),
    };
    // The plain error: the new version is already in place, so the alert says so itself.
    spawned.map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(unix)]
fn wait_then_run(pid: u32, program: &Path) -> std::io::Result<std::process::Child> {
    Command::new("/bin/sh")
        .arg("-c")
        .arg("while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec \"$2\" </dev/null >/dev/null 2>&1")
        .arg("sh")
        .arg(pid.to_string())
        .arg(program)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
}

#[cfg(windows)]
fn quoted(path: &Path) -> String {
    // PowerShell ends a single-quoted string at ' and at the typographic quotes too: each is doubled.
    let mut out = String::from("'");
    for c in path.display().to_string().chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    out
}

#[cfg(windows)]
fn powershell(script: &str) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    Command::new(root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
}

/// For a copy that can't replace itself on the Mac: the checked `.app` unpacked in Downloads, to move by hand. It is
/// unpacked into a folder of its own first and never over an app already there (ditto would merge into it): a free
/// name is "Herb's DM.app", then "Herb's DM <version>.app"; with both taken the checked zip stays. Elsewhere the
/// checked file itself.
pub fn hand_over(file: &Path, version: &str) -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    if file.extension().is_some_and(|e| e == "zip") {
        let folder = file.parent().ok_or(t::BAD_ARCHIVE)?;
        let unpacked = folder.join(format!(".hdm-unpack-{version}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&unpacked);
        std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
        let ok = Command::new(DITTO).arg("-x").arg("-k").arg(file).arg(&unpacked).status().is_ok_and(|s| s.success());
        let app = std::fs::read_dir(&unpacked).ok().and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "app")));
        let placed = match (ok, app) {
            (true, Some(app)) => {
                let name = app.file_name().unwrap_or_default().to_owned();
                let stem = app.file_stem().unwrap_or_default().to_string_lossy().to_string();
                [folder.join(&name), folder.join(format!("{stem} {version}.app"))]
                    .into_iter()
                    .find(|to| !to.exists() && std::fs::rename(&app, to).is_ok())
            }
            _ => None,
        };
        let _ = std::fs::remove_dir_all(&unpacked);
        return Ok(match placed {
            Some(app) => {
                let _ = std::fs::remove_file(file);
                app
            }
            None => file.to_path_buf(),
        });
    }
    let _ = version;
    Ok(file.to_path_buf())
}

/// Unpacks a release archive (`.zip`, `.tar.gz`) into `folder`.
pub fn unpack(archive: &Path, folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let name = archive.file_name().unwrap_or_default().to_string_lossy().to_string();
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    if name.ends_with(".tar.gz") {
        untar(flate2::read::GzDecoder::new(std::io::BufReader::new(file)), folder)
    } else if name.ends_with(".zip") {
        let mut zip = zip::ZipArchive::new(file).map_err(|_| t::BAD_ARCHIVE.to_string())?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|_| t::BAD_ARCHIVE.to_string())?;
            let Some(inside) = entry.enclosed_name() else { return Err(t::BAD_ARCHIVE.into()) };
            let path = folder.join(inside);
            if entry.is_dir() {
                std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
                continue;
            }
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = std::fs::File::create(&path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|_| t::BAD_ARCHIVE.to_string())?;
            #[cfg(unix)]
            if let Some(mode) = entry.unix_mode() {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode & 0o777));
            }
        }
        Ok(())
    } else {
        Err(t::BAD_ARCHIVE.to_string())
    }
}

/// Reads a tar stream's files and folders (ustar, as GNU tar writes them) into `folder`; a name leaving the folder
/// spoils the whole archive.
fn untar(mut stream: impl std::io::Read, folder: &Path) -> Result<(), String> {
    let bad = || t::BAD_ARCHIVE.to_string();
    let mut header = [0u8; 512];
    let mut long_name: Option<String> = None;
    loop {
        if stream.read_exact(&mut header).is_err() {
            return Err(bad());
        }
        if header.iter().all(|&b| b == 0) {
            return Ok(());
        }
        let field = |range: std::ops::Range<usize>| {
            let bytes = &header[range];
            let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
            String::from_utf8_lossy(&bytes[..end]).to_string()
        };
        let octal = |range: std::ops::Range<usize>| u64::from_str_radix(field(range).trim(), 8).map_err(|_| bad());
        let size = octal(124..136)?;
        let mode = octal(100..108).unwrap_or(0o644) as u32;
        let kind = header[156];
        let mut name = field(0..100);
        let prefix = field(345..500);
        if &header[257..262] == b"ustar" && !prefix.is_empty() {
            name = format!("{prefix}/{name}");
        }
        if let Some(long) = long_name.take() {
            name = long;
        }
        let inside = Path::new(&name);
        if inside.is_absolute() || inside.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
            return Err(bad());
        }
        let path = folder.join(inside);
        // The body is read as it comes, never held whole on the header's word.
        let mut body = (&mut stream).take(size);
        match kind {
            b'L' => {
                if size > LONG_NAME_MOST {
                    return Err(bad());
                }
                let mut long = Vec::new();
                body.read_to_end(&mut long).map_err(|_| bad())?;
                if long.len() as u64 != size {
                    return Err(bad());
                }
                long_name = Some(String::from_utf8_lossy(&long).trim_end_matches('\0').to_string());
            }
            b'5' => std::fs::create_dir_all(&path).map_err(|e| e.to_string())?,
            b'0' | 0 => {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
                let written = std::io::copy(&mut body, &mut file);
                drop(file);
                if !matches!(written, Ok(n) if n == size) {
                    let _ = std::fs::remove_file(&path);
                    return Err(match written {
                        Err(e) if e.kind() != std::io::ErrorKind::UnexpectedEof => e.to_string(),
                        _ => bad(),
                    });
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode & 0o777));
                }
                #[cfg(not(unix))]
                let _ = mode;
            }
            // Links, extended headers and the rest: a release's archive has none worth taking.
            _ => {}
        }
        // What an entry left unread, then the padding to its 512-byte block.
        let padding = (512 - size % 512) % 512;
        let rest = body.limit() + padding;
        if std::io::copy(&mut (&mut stream).take(rest), &mut std::io::sink()).map_err(|_| bad())? != rest {
            return Err(bad());
        }
    }
}

/// The longest name a long-name entry may give.
const LONG_NAME_MOST: u64 = 64 * 1024;


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_held_up_for_a_moment_is_tried_again_and_a_lasting_error_is_not() {
        let held = || std::io::Error::other("held");
        let mut tries = 0;
        let moved = retry_while(|_| true, Duration::from_secs(5), || {
            tries += 1;
            if tries < 3 { Err(held()) } else { Ok(()) }
        });
        assert!(moved.is_ok() && tries == 3, "{tries} tries");
        let mut tries = 0;
        assert!(retry_while(|_| false, Duration::from_secs(5), || { tries += 1; Err::<(), _>(held()) }).is_err());
        assert_eq!(tries, 1, "an error that isn't a hold-up fails at once");
        let started = std::time::Instant::now();
        assert!(retry_while(|_| true, Duration::from_millis(300), || Err::<(), _>(held())).is_err());
        assert!(started.elapsed() < Duration::from_secs(2), "it gives up after its time");
    }

    #[cfg(windows)]
    #[test]
    fn a_powershell_path_doubles_every_kind_of_single_quote() {
        let path = Path::new("C:\\Tools\\Herb\u{2019}s DM\\it's\u{2018}\u{201A}\u{201B}.exe");
        assert_eq!(quoted(path), "'C:\\Tools\\Herb\u{2019}\u{2019}s DM\\it''s\u{2018}\u{2018}\u{201A}\u{201A}\u{201B}\u{201B}.exe'");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_fails_its_self_check_silently_is_named_by_its_exit_code() {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("selfcheck");
        let program = d.join("silent");
        std::fs::write(&program, "#!/bin/sh\nexit 3\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(check_runs(&program).unwrap_err(), "The downloaded program didn\u{2019}t start (exit code 3)");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_says_a_lot_during_its_self_check_isnt_taken_for_hung() {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("selfcheck-talks");
        let program = d.join("talks");
        // More than a pipe holds (64 KB), on both outputs.
        std::fs::write(&program, "#!/bin/sh\nhead -c 300000 /dev/zero\nhead -c 300000 /dev/zero >&2\nexit 0\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let began = std::time::Instant::now();
        assert_eq!(check_runs(&program), Ok(()));
        assert!(began.elapsed() < std::time::Duration::from_secs(10));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_program_another_process_still_holds_open_for_writing_is_waited_for() {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("selfcheck-busy");
        let program = d.join("busy");
        std::fs::write(&program, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        // A program another thread starts just then holds the file open for writing a moment (Linux then refuses to
        // run it: "Text file busy"); here one holds it for a second.
        let writer = std::fs::OpenOptions::new().write(true).open(&program).unwrap();
        let mut holder = Command::new("sleep").arg("1").stdin(writer).spawn().unwrap();
        assert_eq!(check_runs(&program), Ok(()));
        let _ = holder.wait();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_checked_app_is_never_unpacked_over_one_already_in_downloads() {
        let downloads = scratch("handover");
        let made = scratch("handover-made");
        std::fs::create_dir_all(made.join("X.app/Contents")).unwrap();
        std::fs::write(made.join("X.app/Contents/new"), "new").unwrap();
        let zip = |name: &str| {
            let zip = downloads.join(name);
            assert!(Command::new(DITTO).args(["-c", "-k", "--keepParent"]).arg(made.join("X.app")).arg(&zip).status().unwrap().success());
            zip
        };
        std::fs::create_dir_all(downloads.join("X.app/Contents")).unwrap();
        std::fs::write(downloads.join("X.app/Contents/old"), "old").unwrap();

        // The name taken: the new app goes beside it under its version, the zip is removed.
        let first = zip("X-0.2.40-macOS.zip");
        assert_eq!(hand_over(&first, "0.2.40").unwrap(), downloads.join("X 0.2.40.app"));
        assert!(downloads.join("X 0.2.40.app/Contents/new").exists());
        assert!(!first.exists());
        // Both names taken: the checked zip stays.
        let second = zip("X-0.2.40-macOS-again.zip");
        assert_eq!(hand_over(&second, "0.2.40").unwrap(), second);
        // The app that was there is untouched, and nothing is left half unpacked.
        assert!(downloads.join("X.app/Contents/old").exists());
        assert!(!downloads.join("X.app/Contents/new").exists(), "nothing merged into the app already there");
        let left: Vec<_> = std::fs::read_dir(&downloads).unwrap().flatten().map(|e| e.file_name()).filter(|n| n.to_string_lossy().starts_with(".hdm-unpack")).collect();
        assert!(left.is_empty(), "{left:?}");
        let _ = std::fs::remove_dir_all(&downloads);
        let _ = std::fs::remove_dir_all(&made);
    }

    /// A tar entry as GNU tar writes it.
    fn entry(name: &str, body: &[u8], kind: u8) -> Vec<u8> {
        let mut h = [0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[100..107].copy_from_slice(b"0000755");
        h[124..135].copy_from_slice(format!("{:011o}", body.len()).as_bytes());
        h[156] = kind;
        h[257..263].copy_from_slice(b"ustar ");
        let mut out = h.to_vec();
        out.extend_from_slice(body);
        out.resize(out.len() + (512 - body.len() % 512) % 512, 0);
        out
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hdm-replace-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_tar_gives_its_files_with_their_mode_and_refuses_names_leaving_its_folder() {
        let d = scratch("tar");
        let mut tar = entry("herbs-download-manager-0.2.40/", b"", b'5');
        tar.extend(entry("herbs-download-manager-0.2.40/hdm", b"#!/bin/sh\necho hi\n", b'0'));
        tar.extend([0u8; 1024]);
        untar(&tar[..], &d).unwrap();
        let hdm = d.join("herbs-download-manager-0.2.40/hdm");
        assert_eq!(std::fs::read(&hdm).unwrap(), b"#!/bin/sh\necho hi\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&hdm).unwrap().permissions().mode() & 0o777, 0o755);
        }
        assert_eq!(find_file(&d, "hdm"), Some(hdm));
        let mut evil = entry("../escaped", b"x", b'0');
        evil.extend([0u8; 1024]);
        assert!(untar(&evil[..], &d).is_err());
        assert!(!d.parent().unwrap().join("escaped").exists());
        assert!(untar(&tar[..600], &d).is_err(), "a cut-off archive is refused");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Gives `data`, noting the most it was ever asked to fill at once.
    struct Asked<'a> {
        data: &'a [u8],
        most: usize,
    }

    impl std::io::Read for Asked<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.most = self.most.max(buf.len());
            self.data.read(buf)
        }
    }

    #[test]
    fn a_tar_header_claiming_a_huge_size_is_read_as_it_comes_and_refused_when_cut_off() {
        let d = scratch("tar-huge");
        let mut tar = entry("hdm", b"", b'0');
        tar[124..135].copy_from_slice(format!("{:011o}", 1u64 << 30).as_bytes());
        tar.extend_from_slice(b"only this");
        let mut stream = Asked { data: &tar, most: 0 };
        assert!(untar(&mut stream, &d).is_err());
        assert!(stream.most <= 1 << 20, "asked for {} bytes at once", stream.most);
        assert!(!d.join("hdm").exists(), "nothing half written is left");
        // A long name is a name: one claiming a gigabyte is refused before it's read.
        let mut long = entry("././@LongLink", b"", b'L');
        long[124..135].copy_from_slice(format!("{:011o}", 1u64 << 30).as_bytes());
        let mut stream = Asked { data: &long, most: 0 };
        assert!(untar(&mut stream, &d).is_err());
        assert!(stream.most <= 1 << 20, "asked for {} bytes at once", stream.most);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_swap_puts_the_new_programs_in_place_and_keeps_the_old_aside_until_the_next_start() {
        let d = scratch("swap");
        let exe = d.join(if cfg!(windows) { "HerbsDownloadManager.exe" } else { "herbs-download-manager" });
        let hdm = d.join(if cfg!(windows) { "hdm.exe" } else { "hdm" });
        std::fs::write(&exe, "old app").unwrap();
        std::fs::write(&hdm, "old hdm").unwrap();
        let new = d.join(".hdm-update-0.2.40/new");
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("a"), "new app").unwrap();
        std::fs::write(new.join("b"), "new hdm").unwrap();
        let ready = Ready::Programs { pairs: vec![(new.join("a"), exe.clone()), (new.join("b"), hdm.clone())] };
        swap(&ready).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new app");
        assert_eq!(std::fs::read_to_string(&hdm).unwrap(), "new hdm");
        assert_eq!(std::fs::read_to_string(aside_of(&exe)).unwrap(), "old app");
        clean_up(&Install::Portable { exe: exe.clone() });
        assert!(!aside_of(&exe).exists() && !aside_of(&hdm).exists(), "the next start removes the old ones");
        assert!(!d.join(".hdm-update-0.2.40").exists(), "and the staging folder");
        assert!(exe.exists() && hdm.exists());

        // A failed swap puts back what it had moved.
        let missing = Ready::Programs { pairs: vec![(d.join("gone-a"), exe.clone())] };
        assert!(swap(&missing).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new app", "the program in place is kept");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_portable_update_swaps_every_program_the_archive_holds() {
        let names = program_names(Path::new("/opt/hdm/herbs-download-manager"));
        let expected: &[&str] = if cfg!(windows) {
            &["herbs-download-manager", "hdm.exe"]
        } else if cfg!(target_os = "linux") {
            &["herbs-download-manager", "hdm", "hdm-pages"]
        } else {
            &["herbs-download-manager", "hdm"]
        };
        assert_eq!(names, expected);
    }

    #[test]
    fn each_kind_of_copy_takes_its_own_file() {
        assert_eq!(Install::Flatpak.file_name("0.2.40"), "Herbs-Download-Manager-0.2.40-Linux.flatpak");
        let installed = Install::WindowsInstalled { exe: PathBuf::from("x"), all_users: false };
        assert_eq!(installed.file_name("0.2.40"), "Herbs-Download-Manager-0.2.40-Windows-Setup.exe");
        let own = Install::Portable { exe: PathBuf::from("x") }.file_name("0.2.40");
        let expected = if cfg!(target_os = "macos") {
            "Herbs-Download-Manager-0.2.40-macOS.zip"
        } else if cfg!(windows) {
            "Herbs-Download-Manager-0.2.40-Windows.zip"
        } else {
            "Herbs-Download-Manager-0.2.40-Linux-x86_64.tar.gz"
        };
        if cfg!(target_arch = "x86_64") || !cfg!(target_os = "linux") {
            assert_eq!(own, expected);
        }
        assert_eq!(Install::Flatpak.download_folder("1"), crate::downloads_folder(), "the Flatpak's file goes to Downloads");
        assert!(!Install::Flatpak.replaces_itself());
        assert!(!Install::CantReplace { at: PathBuf::new() }.replaces_itself());
    }

    #[test]
    fn a_copy_in_a_folder_it_can_write_replaces_itself_and_one_elsewhere_hands_over() {
        let d = scratch("detect");
        let exe = if cfg!(target_os = "macos") { d.join("Herb’s DM.app/Contents/MacOS/herbs-download-manager") } else { d.join("herbs-download-manager") };
        assert_eq!(Install::detect_at(&exe, true), Install::Flatpak);
        let kind = Install::detect_at(&exe, false);
        assert!(kind.replaces_itself(), "{kind:?}");
        if cfg!(target_os = "macos") {
            let moved = PathBuf::from("/private/var/folders/x/AppTranslocation/ABC/d/Herb’s DM.app/Contents/MacOS/herbs-download-manager");
            assert!(matches!(Install::detect_at(&moved, false), Install::CantReplace { .. }), "a translocated copy hands over");
        }
        let nowhere = PathBuf::from(if cfg!(windows) { r"Z:\no\such\folder\HerbsDownloadManager.exe" } else { "/no/such/folder/herbs-download-manager.app/Contents/MacOS/x" });
        assert!(!Install::detect_at(&nowhere, false).replaces_itself(), "a folder it can't write hands over");
        let _ = std::fs::remove_dir_all(&d);
    }
}
