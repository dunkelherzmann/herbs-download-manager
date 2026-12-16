//! Open With ▸ (§4.1): the apps the system suggests for a file, the default one first and marked "(default)". Each
//! system asks its own: the Mac's NSWorkspace, Linux's MIME caches (what GIO reads; inside the Flatpak the sandbox
//! sees none, and the desktop's own chooser is offered instead), Windows' recommended handlers, which end with
//! Choose Another App…, Windows' own "Open with" window.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// One app that can open the file.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    /// Its name as the system shows it.
    pub name: String,
    /// The one the system opens the file with.
    pub default: bool,
    /// How to start it: the .app (Mac), the .desktop file (Linux), the handler's place in the list (Windows).
    key: String,
}

impl App {
    /// The menu's words: "Preview (default)".
    pub fn label(&self) -> String {
        if self.default { crate::text::fill(crate::text::main_window::APP_DEFAULT(), &[("app", &self.name)]) } else { self.name.clone() }
    }
}

/// How long one look at the system's apps is kept (the menu is drawn every frame while open).
const KEPT: Duration = Duration::from_secs(10);

thread_local! {
    static SEEDED: RefCell<Option<Vec<(String, bool)>>> = const { RefCell::new(None) };
    static KEPT_APPS: RefCell<Option<(PathBuf, Instant, Vec<App>)>> = const { RefCell::new(None) };
}

/// The tests' apps, for this thread only, so pictures show the same list on every computer.
#[doc(hidden)]
pub fn seed_for_this_thread(apps: Option<Vec<(String, bool)>>) {
    SEEDED.with(|s| *s.borrow_mut() = apps);
}

/// The apps for `path`, the default first (at most 20).
pub fn apps(path: &Path) -> Vec<App> {
    if let Some(seeded) = SEEDED.with(|s| s.borrow().clone()) {
        return seeded.into_iter().map(|(name, default)| App { name, default, key: String::new() }).collect();
    }
    if let Some(apps) = KEPT_APPS.with(|k| k.borrow().as_ref().filter(|(p, at, _)| p == path && at.elapsed() < KEPT).map(|(_, _, a)| a.clone())) {
        return apps;
    }
    let mut apps = native::apps(path);
    // The default first, then the rest in the system's order.
    apps.sort_by_key(|a| !a.default);
    apps.truncate(20);
    KEPT_APPS.with(|k| *k.borrow_mut() = Some((path.to_path_buf(), Instant::now(), apps.clone())));
    apps
}

/// Opens `path` with the `n`th app `apps` gave.
pub fn open(n: usize, path: &Path) {
    if let Some(app) = apps(path).get(n).filter(|a| !a.key.is_empty()) {
        native::open(app, path);
    }
}

/// Whether the menu ends with the system's own chooser: always on Windows (Choose Another App…), and on Linux when
/// no app is listed (the Flatpak can't see the desktop's apps: Choose an App…).
pub fn has_chooser(apps: &[App]) -> bool {
    cfg!(windows) || (cfg!(all(unix, not(target_os = "macos"))) && apps.is_empty())
}

#[cfg(target_os = "macos")]
mod native {
    use super::App;
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSURL};
    use std::path::Path;

    pub fn apps(path: &Path) -> Vec<App> {
        let workspace = NSWorkspace::sharedWorkspace();
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let default = workspace.URLForApplicationToOpenURL(&url).and_then(|u| u.path()).map(|p| p.to_string());
        let mut out: Vec<App> = Vec::new();
        for app in workspace.URLsForApplicationsToOpenURL(&url).iter() {
            let Some(p) = app.path().map(|p| p.to_string()) else { continue };
            if out.iter().any(|a| a.key == p) {
                continue;
            }
            let name = Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            out.push(App { name, default: default.as_deref() == Some(p.as_str()), key: p });
        }
        out
    }

    pub fn open(app: &App, path: &Path) {
        let _ = std::process::Command::new("/usr/bin/open").arg("-a").arg(&app.key).arg(path).spawn();
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod native {
    use super::App;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn output(cmd: &str, args: &[&str]) -> Option<String> {
        let out = Command::new(cmd).args(args).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
    }

    /// Where .desktop files live, the user's own first (XDG_DATA_HOME, then XDG_DATA_DIRS).
    fn app_dirs() -> Vec<PathBuf> {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
        let dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
        std::iter::once(data_home).chain(dirs.split(':').filter(|d| !d.is_empty()).map(PathBuf::from)).map(|d| d.join("applications")).collect()
    }

    /// A desktop id's file: "org.gnome.Foo.desktop", or "kde-foo.desktop" in a kde/ subfolder.
    fn desktop_file(dirs: &[PathBuf], id: &str) -> Option<PathBuf> {
        dirs.iter().find_map(|d| {
            let plain = d.join(id);
            if plain.is_file() {
                return Some(plain);
            }
            let (first, rest) = id.split_once('-')?;
            let nested = d.join(first).join(rest);
            nested.is_file().then_some(nested)
        })
    }

    /// The entry's own Name (not a translation), unless it's hidden.
    fn name_of(file: &Path) -> Option<String> {
        let text = std::fs::read_to_string(file).ok()?;
        let mut in_entry = false;
        let mut name = None;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                in_entry = line == "[Desktop Entry]";
                continue;
            }
            if !in_entry {
                continue;
            }
            if line == "Hidden=true" {
                return None;
            }
            if let Some(n) = line.strip_prefix("Name=")
                && name.is_none()
            {
                name = Some(n.to_string());
            }
        }
        name
    }

    pub fn apps(path: &Path) -> Vec<App> {
        // Inside the Flatpak the desktop's apps aren't there to see.
        if Path::new("/.flatpak-info").exists() {
            return Vec::new();
        }
        let Some(mime) = output("xdg-mime", &["query", "filetype", &path.to_string_lossy()]) else { return Vec::new() };
        let default = output("xdg-mime", &["query", "default", &mime]);
        let dirs = app_dirs();
        // The user's added associations, then every mimeinfo.cache, as GIO lists them.
        let mut ids: Vec<String> = default.iter().cloned().collect();
        let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
        let lists = std::iter::once(config.join("mimeapps.list")).chain(dirs.iter().map(|d| d.join("mimeinfo.cache")));
        let key = format!("{mime}=");
        for list in lists {
            let Ok(text) = std::fs::read_to_string(&list) else { continue };
            for line in text.lines().filter_map(|l| l.strip_prefix(&key)) {
                ids.extend(line.split(';').filter(|s| !s.is_empty()).map(String::from));
            }
        }
        let mut out: Vec<App> = Vec::new();
        for id in ids {
            let Some(file) = desktop_file(&dirs, &id) else { continue };
            let key = file.to_string_lossy().into_owned();
            if out.iter().any(|a| a.key == key) {
                continue;
            }
            let Some(name) = name_of(&file) else { continue };
            out.push(App { name, default: default.as_deref() == Some(id.as_str()), key });
        }
        out
    }

    pub fn open(app: &App, path: &Path) {
        let _ = Command::new("gio").arg("launch").arg(&app.key).arg(path).spawn();
    }
}

#[cfg(windows)]
mod native {
    use super::App;
    use std::path::Path;
    use windows::Win32::System::Com::{CoTaskMemFree, IDataObject};
    use windows::Win32::UI::Shell::*;
    use windows::core::{HSTRING, PWSTR};

    /// The recommended handlers for the file's type, each with its name; the default one marked.
    fn handlers(path: &Path) -> Vec<(String, bool, IAssocHandler)> {
        let Some(ext) = path.extension().map(|e| format!(".{}", e.to_string_lossy())) else { return Vec::new() };
        let ext = HSTRING::from(ext.as_str());
        let mut out = Vec::new();
        unsafe {
            let default = {
                let mut buffer = [0u16; 260];
                let mut n = buffer.len() as u32;
                AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, &ext, None, Some(PWSTR(buffer.as_mut_ptr())), &mut n)
                    .is_ok()
                    .then(|| String::from_utf16_lossy(&buffer[..(n as usize).saturating_sub(1)]))
            };
            let Ok(list) = SHAssocEnumHandlers(&ext, ASSOC_FILTER_RECOMMENDED) else { return out };
            loop {
                let mut item: [Option<IAssocHandler>; 1] = [None];
                let mut fetched = 0u32;
                if list.Next(&mut item, Some(&mut fetched)).is_err() || fetched == 0 {
                    break;
                }
                let Some(handler) = item[0].take() else { break };
                let Ok(name) = handler.GetUIName() else { continue };
                let text = name.to_string().unwrap_or_default();
                CoTaskMemFree(Some(name.0 as *const _));
                let is_default = default.as_deref() == Some(text.as_str());
                out.push((text, is_default, handler));
                if out.len() >= 30 {
                    break;
                }
            }
        }
        out
    }

    pub fn apps(path: &Path) -> Vec<App> {
        handlers(path).into_iter().enumerate().map(|(i, (name, default, _))| App { name, default, key: i.to_string() }).collect()
    }

    pub fn open(app: &App, path: &Path) {
        let Ok(n) = app.key.parse::<usize>() else { return };
        let Some((_, _, handler)) = handlers(path).into_iter().nth(n) else { return };
        unsafe {
            let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(path.as_os_str()), None) else { return };
            let Ok(data) = item.BindToHandler::<_, IDataObject>(None, &BHID_DataObject) else { return };
            let _ = handler.Invoke(&data);
        }
    }
}
