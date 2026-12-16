//! The app's own Trash, for Android, which has no system Trash for files (design/android/layout.md, decision 2), and
//! Undo after Delete on every system that asks for it.
//!
//! Each deleted download is an item: a numbered folder in the Trash holding its files (the finished file, or the
//! `.hdpart` and `.hdparts` of an unfinished one) and `item.json` with its list entry, its resume state and where the
//! files came from. Restore moves the files back (under a free name when that name is taken now) and puts the
//! download back in the list; Undo does the same for the last Delete, whether or not its files went to the Trash.

use super::*;

/// One deleted download in the Trash, for its list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrashItem {
    pub id: u64,
    pub name: String,
    /// Bytes its files take.
    pub size: u64,
    /// The folder its files came from.
    pub folder: PathBuf,
    /// Seconds since 1970.
    pub deleted: u64,
}

/// `item.json` in an item's folder.
#[derive(Serialize, Deserialize)]
struct Item {
    /// None for a file that wasn't in the list (one New Download's Replace put away).
    #[serde(default)]
    entry: Option<Entry>,
    /// The resume state's file, as it was (an unfinished download goes on where it stopped).
    #[serde(default)]
    state: Option<String>,
    /// Where each file was; the item's folder holds them under these names.
    files: Vec<PathBuf>,
    deleted: u64,
}

/// What the last Delete removed, for Undo.
pub(super) struct Removed {
    entry: Entry,
    state: Option<String>,
    /// The Trash item its files went to.
    item: Option<u64>,
    /// Its run, which may still be finishing: an Undo then gives it back to the row. None for a torrent, which is
    /// added to the engine anew.
    run: Option<Arc<Running>>,
}

impl Manager {
    /// Gives deleted files to the app's own Trash, in this folder (Android), instead of the system's.
    pub fn use_app_trash(&self, dir: &Path) {
        tidy(dir);
        *self.inner.app_trash.lock().unwrap() = Some(dir.to_path_buf());
    }

    pub(super) fn app_trash(&self) -> Option<PathBuf> {
        self.inner.app_trash.lock().unwrap().clone()
    }

    /// Takes a removed download's resume state and, when its files are to go, moves them into a new Trash item.
    /// Returns what Undo needs, and the files that couldn't be moved.
    pub(super) fn put_away(&self, entry: &Entry, run: Option<Arc<Running>>, files: &[PathBuf], trash: &Path) -> (Removed, Vec<PathBuf>) {
        let mut removed = self.keep_for_undo(entry, run);
        if files.is_empty() {
            return (removed, Vec::new());
        }
        let (item, kept) = new_item(trash, Some(entry.clone()), removed.state.clone(), files);
        removed.item = item;
        (removed, kept)
    }

    /// Replace in New Download, for a file that isn't in the list: it goes to the Trash, so replacing can be undone
    /// (Restore puts the file back, without a download).
    pub fn trash_file(&self, file: &Path) -> std::io::Result<()> {
        let trash = self.app_trash().ok_or_else(|| std::io::Error::other(crate::language::text("trash.error.none")))?;
        match new_item(&trash, None, None, &[file.to_path_buf()]) {
            (Some(_), _) => Ok(()),
            _ => Err(std::io::Error::other(crate::language::text_with("trash.error.cantGo", &[("file", &file.display().to_string())]))),
        }
    }

    /// Takes a removed download's resume state, with its entry, for Undo (its files are dealt with apart).
    pub(super) fn keep_for_undo(&self, entry: &Entry, run: Option<Arc<Running>>) -> Removed {
        let state_file = self.state_file(entry.id);
        // Finished, it has nothing to resume from.
        let state = std::fs::read_to_string(&state_file).ok().filter(|_| entry.status != Status::Finished);
        let _ = std::fs::remove_file(&state_file);
        Removed { entry: entry.clone(), state, item: None, run }
    }

    /// A download Delete removed while its finishing steps ran ended with `file`: it goes as that Delete said, and
    /// the Delete's Undo brings the download back Finished with it. Returns the file when it couldn't go.
    pub(super) fn removed_finished(&self, last: &mut [Removed], running: &Arc<Running>, file: &Path, files: Files) -> Option<PathBuf> {
        let mut removed = last.iter_mut().find(|r| r.run.as_ref().is_some_and(|run| Arc::ptr_eq(run, running)));
        if let Some(r) = removed.as_deref_mut() {
            finished_entry(&mut r.entry, file.to_path_buf());
            r.state = None;
        }
        let went = match (files, self.app_trash()) {
            (Files::Keep, _) => true,
            (Files::Erase, _) => std::fs::remove_file(file).is_ok(),
            (Files::Trash, Some(trash)) => {
                // Finished, it has no state to resume from.
                let entry = removed.as_deref().map(|r| r.entry.clone());
                let (item, kept) = new_item(&trash, entry, None, &[file.to_path_buf()]);
                if let Some(r) = removed {
                    r.item = item;
                }
                kept.is_empty()
            }
            (Files::Trash, None) => self.trash(file).is_ok(),
        };
        (!went).then(|| file.to_path_buf())
    }

    /// Undo after Delete: puts the downloads the last Delete removed back in the list, and their files back from
    /// the Trash. One whose run hasn't ended (its finishing steps outlasted the Delete) gets its run back, and ends as
    /// if it had never been deleted. Returns how many came back; a second Undo does nothing.
    pub fn undo_remove(&self) -> usize {
        // Held until each is back in the list, so a finish that ends meanwhile finds its row.
        let mut last = self.inner.last_removed.lock().unwrap();
        let mut back = 0;
        for r in std::mem::take(&mut *last) {
            let run = r.run.clone().filter(|run| !run.gone.lock().unwrap().ended);
            let ok = match r.item {
                // With the state the Delete kept, never a newer one: the Trash may hold a copy of its part, made
                // before the run's last bytes (Android's Trash is on another disk than its downloads).
                Some(item) => self.restore_items(&[item], run.clone()).is_empty(),
                // Its run names its file itself.
                None if run.is_some() => {
                    self.put_back(r.entry, r.state, run.clone());
                    true
                }
                None => {
                    let newer = r.run.as_ref().and_then(|_| self.saved_since(&r.entry));
                    let (mut entry, mut state) = (r.entry, newer.or(r.state));
                    // Its files went to the system's Trash or were kept: only the list can hold its name now.
                    let dest = entry.dest.clone().or_else(|| entry.name.as_ref().map(|n| entry.folder.join(n)));
                    if let Some(dest) = dest
                        && let Some(free) = self.name_for_put_back(&dest, false)
                    {
                        rename_entry(&mut entry, &mut state, &dest, &free);
                    }
                    self.put_back(entry, state, None);
                    true
                }
            };
            // Back, its run ends as the row's own: what the Delete said no longer counts. One that couldn't come back
            // still goes as it said.
            if ok && let Some(run) = run {
                *run.gone.lock().unwrap() = Gone::default();
            }
            back += ok as usize;
        }
        back
    }

    /// The resume state the run of `entry` saved as it stopped, after its Delete had stopped waiting for it: newer than
    /// the one that Delete kept. Another download's, under a number used again, doesn't count, and nor does one whose
    /// part has left its place: a Trash on another disk holds a copy of it, which may lack the run's last bytes.
    fn saved_since(&self, entry: &Entry) -> Option<String> {
        if entry.status == Status::Finished || self.inner.slots.lock().unwrap().iter().any(|s| s.entry.id == entry.id) {
            return None;
        }
        let text = std::fs::read_to_string(self.state_file(entry.id)).ok()?;
        let state: ResumeState = serde_json::from_str(&text).ok()?;
        let its_own = entry.dest.as_ref().map_or(state.url == entry.url, |dest| *dest == state.dest);
        let in_place = transfer::part_path(&state.dest).exists();
        (its_own && in_place).then_some(text)
    }

    /// The Trash's items, most recently deleted first.
    pub fn trash_items(&self) -> Vec<TrashItem> {
        let Some(trash) = self.app_trash() else { return Vec::new() };
        let mut items: Vec<TrashItem> = std::fs::read_dir(&trash)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|d| {
                let id = d.file_name().to_str()?.parse::<u64>().ok()?;
                let item = read_item(&d.path())?;
                let file = item.entry.as_ref().and_then(|e| e.dest.clone()).or_else(|| item.files.first().cloned());
                // The download's name, else its first file's: an item is kept only with a file moved under its name.
                let named = |f: &PathBuf| f.file_name().map(|n| n.to_string_lossy().into_owned());
                let name = file.as_ref().and_then(named).or_else(|| item.files.first().and_then(named))?;
                let folder = match &item.entry {
                    Some(e) => e.folder.clone(),
                    None => file?.parent()?.to_path_buf(),
                };
                Some(TrashItem { id, name, size: disk_size(&d.path()), folder, deleted: item.deleted })
            })
            .collect();
        items.sort_by(|a, b| b.deleted.cmp(&a.deleted).then(b.id.cmp(&a.id)));
        items
    }

    /// Restore: moves each item's files back to their folder (under a free name when another file took the name
    /// meanwhile) and its download back into the list, paused if it was unfinished. Returns why an item couldn't
    /// come back, one line each.
    pub fn restore_from_trash(&self, ids: &[u64]) -> Vec<String> {
        self.restore_items(ids, None)
    }

    /// `restore_from_trash`; `run` is the one item's run, when an Undo found it still going.
    fn restore_items(&self, ids: &[u64], mut run: Option<Arc<Running>>) -> Vec<String> {
        let Some(trash) = self.app_trash() else { return vec![crate::language::text("trash.missing")] };
        let mut problems = Vec::new();
        for &id in ids {
            let dir = trash.join(id.to_string());
            let Some(mut item) = read_item(&dir) else {
                problems.push(crate::language::text_with("trash.itemGone", &[("id", &id.to_string())]));
                continue;
            };
            let originals = item.files.clone();
            // A name taken meanwhile, on the disk or by a download in the list: the download and its files take a
            // free one.
            let dest = item.entry.as_ref().and_then(|e| e.dest.clone()).or_else(|| originals.first().cloned());
            if let Some(dest) = dest {
                let on_disk = item.files.iter().any(|f| f.exists()) || dest.exists() || transfer::part_path(&dest).exists();
                if let Some(free) = self.name_for_put_back(&dest, on_disk) {
                    item.files = item.files.iter().map(|f| renamed(f, &dest, &free)).collect();
                    match item.entry.as_mut() {
                        Some(e) => {
                            rename_entry(e, &mut item.state, &dest, &free);
                            e.dest = Some(free);
                        }
                        None => item.state = item.state.map(|s| s.replace(&json_text(&dest), &json_text(&free))),
                    }
                }
            }
            let mut back: Vec<(PathBuf, PathBuf)> = Vec::new();
            for (file, original) in item.files.iter().zip(&originals) {
                let from = dir.join(original.file_name().unwrap_or_default());
                if let Some(parent) = file.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match move_with_retries(&from, file) {
                    Ok(()) => back.push((file.clone(), from)),
                    Err(e) => {
                        problems.push(crate::language::text_with("trash.cantPutBack", &[("file", &file.display().to_string()), ("error", &e.to_string())]));
                        break;
                    }
                }
            }
            if back.len() < item.files.len() {
                // All or nothing: what came back goes in again, so the item stays whole.
                for (file, from) in back {
                    let _ = move_with_retries(&file, &from);
                }
                continue;
            }
            let _ = std::fs::remove_dir_all(&dir);
            if let Some(entry) = item.entry {
                self.put_back(entry, item.state, run.take());
            }
        }
        problems
    }

    /// Delete Forever: erases these items' files for good.
    pub fn delete_forever(&self, ids: &[u64]) {
        let Some(trash) = self.app_trash() else { return };
        for id in ids {
            let _ = std::fs::remove_dir_all(trash.join(id.to_string()));
        }
        self.forget_trashed(ids);
    }

    /// Empty Trash: erases every item's files for good.
    pub fn empty_trash(&self) {
        let ids: Vec<u64> = self.trash_items().into_iter().map(|i| i.id).collect();
        self.delete_forever(&ids);
    }

    /// Undo can't bring back what was erased.
    fn forget_trashed(&self, ids: &[u64]) {
        self.inner.last_removed.lock().unwrap().retain(|r| !r.item.is_some_and(|i| ids.contains(&i)));
    }

    /// Where a download put back under `dest` goes instead, when that name is taken: on the disk (`on_disk`, as
    /// the caller found it), or by a download in the list, its file or the name it will be saved under, as adding
    /// asks (a stream added since holds its name before anything is on the disk; names that differ only in case are
    /// one place on most disks). None when the name is free. The free name, "name (2).ext" and on, is free of both.
    fn name_for_put_back(&self, dest: &Path, on_disk: bool) -> Option<PathBuf> {
        let slots = self.inner.slots.lock().unwrap();
        let in_list = |path: &Path| {
            slots.iter().any(|s| {
                let held = |other: &Path| crate::names::same_place(other, path);
                s.entry.dest.as_deref().is_some_and(held) || s.entry.name.as_ref().is_some_and(|n| held(&s.entry.folder.join(n)))
            })
        };
        if !on_disk && !in_list(dest) {
            return None;
        }
        let (folder, name) = (dest.parent()?, dest.file_name()?.to_string_lossy().into_owned());
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
            _ => (name.clone(), String::new()),
        };
        (2..).map(|i| folder.join(format!("{stem} ({i}){ext}"))).find(|p| !p.exists() && !transfer::part_path(p).exists() && !in_list(p))
    }

    /// Puts a removed download back in the list, under a new number when its own was taken meanwhile: stopped, or with
    /// the run it still has.
    fn put_back(&self, mut entry: Entry, state: Option<String>, run: Option<Arc<Running>>) {
        if run.is_none() {
            entry.moving = None;
            if entry.status.is_running() {
                entry.status = Status::Paused;
            }
        }
        {
            let mut slots = self.inner.slots.lock().unwrap();
            if slots.iter().any(|s| s.entry.id == entry.id) {
                entry.id = slots.iter().map(|s| s.entry.id).max().unwrap_or(0) + 1;
            }
            if let Some(text) = &state {
                let file = self.state_file(entry.id);
                // Never over the newer one a run that stopped since the Delete has saved.
                let written = match &run {
                    Some(_) => std::fs::File::create_new(&file).and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes())),
                    None => std::fs::write(&file, text),
                };
                if written.is_ok()
                    && let Ok(state) = ResumeState::load(&file)
                    && entry.status != Status::Finished
                {
                    entry.size = state.size.or(entry.size);
                    entry.dest = Some(state.dest);
                    if state.resumable {
                        entry.downloaded = state.segments.iter().map(|g| g.pos - g.start).sum();
                    }
                }
            }
            slots.push(Slot { entry, running: run, reconnect: false, go_on: false });
        }
        self.save();
        self.pump();
    }
}

/// Moves files into a new Trash item with its record. Returns the item (none when nothing could be moved) and
/// the files left where they were.
fn new_item(trash: &Path, entry: Option<Entry>, state: Option<String>, files: &[PathBuf]) -> (Option<u64>, Vec<PathBuf>) {
    let Ok((id, dir)) = new_item_dir(trash) else { return (None, files.to_vec()) };
    let mut moved = Vec::new();
    let mut kept = Vec::new();
    for file in files {
        match file.file_name().map(|n| dir.join(n)) {
            Some(to) if move_with_retries(file, &to).is_ok() => moved.push(file.clone()),
            _ => kept.push(file.clone()),
        }
    }
    let item = Item { entry, state, files: moved, deleted: now() };
    match serde_json::to_vec_pretty(&item).map(|text| std::fs::write(dir.join("item.json"), text)) {
        Ok(Ok(())) if !item.files.is_empty() => (Some(id), kept),
        // Without its record the item couldn't be listed: put the files back.
        _ => {
            for file in &item.files {
                let _ = move_with_retries(&dir.join(file.file_name().unwrap()), file);
                kept.push(file.clone());
            }
            let _ = std::fs::remove_dir_all(&dir);
            (None, kept)
        }
    }
}

/// A new numbered folder in the Trash: one more than the highest there.
fn new_item_dir(trash: &Path) -> std::io::Result<(u64, PathBuf)> {
    std::fs::create_dir_all(trash)?;
    let mut id = std::fs::read_dir(trash)?.flatten().filter_map(|d| d.file_name().to_str()?.parse::<u64>().ok()).max().unwrap_or(0);
    loop {
        id += 1;
        let dir = trash.join(id.to_string());
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok((id, dir)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

fn read_item(dir: &Path) -> Option<Item> {
    serde_json::from_slice(&std::fs::read(dir.join("item.json")).ok()?).ok()
}

/// Moves a file or folder. A running download may hold its file open for a moment after the pause (as
/// `Manager::trash` waits for). Across mounts (on Android the Trash is in the app's own storage, downloads on shared
/// storage) a rename can't work: it's copied, and the original removed only once the copy is whole.
fn move_with_retries(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut result = std::fs::rename(from, to);
    for _ in 0..20 {
        match &result {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => return copy_then_remove(from, to),
            Err(_) => {}
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        result = std::fs::rename(from, to);
    }
    result
}

/// The copy is written as `NAME.partial` and named only once whole, so a copy cut short (the app killed) is never
/// taken for the file; and if the original can't be removed, the copy goes, so the file is never left twice.
fn copy_then_remove(from: &Path, to: &Path) -> std::io::Result<()> {
    let partial = partial_of(to);
    let result = copy_all(from, &partial).and_then(|()| std::fs::rename(&partial, to));
    if let Err(e) = result {
        remove_any(&partial);
        return Err(e);
    }
    if let Err(e) = if from.is_dir() { std::fs::remove_dir_all(from) } else { std::fs::remove_file(from) } {
        // A folder may have lost some of its files already: put the copy back whole where it was.
        if from.is_dir() && from.exists() {
            let _ = copy_all(to, from);
        }
        remove_any(to);
        return Err(e);
    }
    Ok(())
}

fn partial_of(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".partial");
    path.with_file_name(name)
}

fn remove_any(path: &Path) {
    let _ = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
}

/// What a Trash folder may hold after the app was killed midway: item folders without their record and copies cut
/// short. Removed when the Trash is opened.
fn tidy(trash: &Path) {
    for d in std::fs::read_dir(trash).into_iter().flatten().flatten() {
        let path = d.path();
        if d.file_name().to_str().is_some_and(|n| n.parse::<u64>().is_ok()) && path.is_dir() {
            if !path.join("item.json").exists() {
                remove_any(&path);
                continue;
            }
            for f in std::fs::read_dir(&path).into_iter().flatten().flatten() {
                if f.file_name().to_string_lossy().ends_with(".partial") {
                    remove_any(&f.path());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> crate::scratch::Scratch {
        crate::scratch::Scratch::dir(&format!("hdm-app-trash-{name}"))
    }

    // A read-only folder keeps its files on Unix (Android, the Mac, Linux); Windows' read-only mark on a folder doesn't,
    // so there the original can't be made to stay (check.sh on Windows, #89).
    #[cfg(unix)]
    #[test]
    fn a_copy_whose_original_cant_be_removed_is_taken_back() {
        let dir = scratch("stuck");
        let locked = dir.join("locked");
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::write(locked.join("f.bin"), b"data").unwrap();
        let mut ro = std::fs::metadata(&locked).unwrap().permissions();
        ro.set_readonly(true);
        std::fs::set_permissions(&locked, ro.clone()).unwrap();
        let result = copy_then_remove(&locked.join("f.bin"), &dir.join("moved.bin"));
        #[allow(clippy::permissions_set_readonly_false)]
        ro.set_readonly(false);
        std::fs::set_permissions(&locked, ro).unwrap();
        assert!(result.is_err());
        assert!(!dir.join("moved.bin").exists() && !dir.join("moved.bin.partial").exists());
        assert_eq!(std::fs::read(locked.join("f.bin")).unwrap(), b"data");
    }

    #[test]
    fn a_copy_lands_whole_under_its_name() {
        let dir = scratch("whole");
        std::fs::create_dir_all(dir.join("parts")).unwrap();
        std::fs::write(dir.join("parts").join("1"), b"one").unwrap();
        copy_then_remove(&dir.join("parts"), &dir.join("moved")).unwrap();
        assert_eq!(std::fs::read(dir.join("moved").join("1")).unwrap(), b"one");
        assert!(!dir.join("parts").exists() && !dir.join("moved.partial").exists());
    }

    #[test]
    fn opening_the_trash_removes_what_a_killed_app_left() {
        let dir = scratch("tidy");
        std::fs::create_dir_all(dir.join("1")).unwrap();
        std::fs::write(dir.join("1").join("half.bin.partial"), b"x").unwrap();
        std::fs::create_dir_all(dir.join("2")).unwrap();
        std::fs::write(dir.join("2").join("item.json"), b"{}").unwrap();
        std::fs::write(dir.join("2").join("f.bin.partial"), b"x").unwrap();
        std::fs::write(dir.join("2").join("f.bin"), b"x").unwrap();
        tidy(&dir);
        assert!(!dir.join("1").exists());
        assert!(dir.join("2").join("f.bin").exists() && !dir.join("2").join("f.bin.partial").exists());
    }

    #[test]
    fn opening_the_trash_leaves_what_isnt_an_item() {
        let dir = scratch("foreign");
        std::fs::create_dir_all(dir.join("notes")).unwrap();
        std::fs::write(dir.join("7"), b"x").unwrap();
        tidy(&dir);
        assert!(dir.join("notes").exists() && dir.join("7").exists());
    }

    #[test]
    fn items_made_at_the_same_moment_get_their_own_numbers() {
        let dir = scratch("numbers");
        let start = std::sync::Barrier::new(8);
        let mut ids: Vec<u64> = std::thread::scope(|s| {
            let make = || {
                start.wait();
                (0..50).map(|_| new_item_dir(&dir).expect("a folder of its own").0).collect::<Vec<_>>()
            };
            let threads: Vec<_> = (0..8).map(|_| s.spawn(make)).collect();
            threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        ids.sort();
        assert_eq!(ids, (1..=400).collect::<Vec<_>>());
    }

    #[cfg(unix)]
    #[test]
    fn a_trash_that_cant_be_written_is_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("read-only");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
        let (send, receive) = std::sync::mpsc::channel();
        let trash = dir.clone();
        std::thread::spawn(move || send.send(new_item_dir(&trash).map_err(|e| e.kind())));
        let result = receive.recv_timeout(std::time::Duration::from_secs(5));
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(result.expect("it gave up"), Err(std::io::ErrorKind::PermissionDenied));
    }

    #[test]
    fn a_move_that_fails_for_a_moment_is_tried_again() {
        let dir = scratch("again");
        let (from, to) = (dir.join("late.bin"), dir.join("moved.bin"));
        let late = from.clone();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            std::fs::write(late, b"data").unwrap();
        });
        let result = move_with_retries(&from, &to);
        writer.join().unwrap();
        result.unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"data");
    }
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_all(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// The bytes a folder's files take (the item's own record left out).
fn disk_size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|d| d.file_name() != "item.json")
        .map(|d| match d.metadata() {
            Ok(m) if m.is_dir() => disk_size(&d.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// `file` (the download's file, or its `.hdpart` or `.hdparts`) as it is named when `dest` becomes `free`.
fn renamed(file: &Path, dest: &Path, free: &Path) -> PathBuf {
    let (file_s, dest_s) = (file.to_string_lossy(), dest.to_string_lossy());
    match file_s.strip_prefix(dest_s.as_ref()) {
        Some(suffix) => PathBuf::from(format!("{}{suffix}", free.to_string_lossy())),
        None => file.to_path_buf(),
    }
}

/// A download put back under `free` in place of `dest`: its name, its file and its resume state's file.
fn rename_entry(entry: &mut Entry, state: &mut Option<String>, dest: &Path, free: &Path) {
    entry.name = free.file_name().map(|n| n.to_string_lossy().into_owned());
    entry.dest = entry.dest.as_ref().map(|_| free.to_path_buf());
    *state = state.take().map(|s| s.replace(&json_text(dest), &json_text(free)));
}

/// A path as it is written inside a JSON string (the resume state names its file).
fn json_text(path: &Path) -> String {
    let quoted = serde_json::to_string(&path.to_string_lossy()).unwrap_or_default();
    quoted.trim_matches('"').to_string()
}
