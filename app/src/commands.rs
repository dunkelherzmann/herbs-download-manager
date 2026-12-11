//! Every command of the main window: its words, its key, and when it can act (SPECIFICATION.md §3: buttons that don't apply are dimmed, and their hover text says why).

use egui::KeyboardShortcut;
use hd_core::manager::{Row, Status};

use crate::list::Column;
use crate::system::{System, keys};
use crate::text::{fill, main_window as t};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewDownload,
    ImportLinks,
    AddFromClipboard,
    Batch,
    ExportLinks,
    CloseWindow,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Find,
    /// The header row's Search: opens the find bar, or closes it when open.
    ToggleSearch,
    Resume,
    Pause,
    StartQueue,
    StopQueue,
    StopAll,
    AddMirror,
    Properties,
    Rename,
    MoveTo,
    Note,
    DeleteSelected,
    DeleteFinished,
    DeleteUnfinished,
    DeleteMissing,
    DeleteAll,
    ToggleSidebar,
    KeepOnTop,
    ToggleColumn(Column),
    DownloadWindow,
    Minimize,
    Zoom,
    BringAllToFront,
    Help,
    /// ☰ ▸ Help ▸ Check for Updates… (and the Mac app menu's): asks GitHub at once (§18).
    CheckForUpdates,
    Settings,
    About,
    Hide,
    Quit,
    Open,
    OpenWith,
    /// The nth app Open With ▸ lists for the selected file.
    OpenWithApp(u8),
    ShowInFolder,
    Restart,
    AddConnection,
    RemoveConnection,
    CopyLink,
    /// A sharing torrent stops sending to others; its row then reads Finished · shared {ratio}×.
    StopSharing,
    /// Unpacks the selected finished archives into folders beside them (§20 of Part I), whatever S27 is. The row's
    /// menu shows it only for archives.
    Unpack,
}

/// The windows of later stages. Their commands are in place and open a note saying so, so none does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    NewDownload,
    AddLinks,
    Batch,
    Import,
    Export,
    AddMirror,
    Properties,
    Download,
    Rename,
    MoveTo,
    Note,
    Settings,
    About,
    OpenWith,
    Hide,
}

impl Window {
    pub fn title(self) -> &'static str {
        match self {
            Window::NewDownload => t::NEW_DOWNLOAD(),
            Window::AddLinks => t::WINDOW_ADD_LINKS(),
            Window::Batch => t::WINDOW_BATCH(),
            Window::Import => t::WINDOW_IMPORT(),
            Window::Export => t::WINDOW_EXPORT(),
            Window::AddMirror => t::WINDOW_ADD_MIRROR(),
            Window::Properties => t::WINDOW_PROPERTIES(),
            Window::Download => t::WINDOW_DOWNLOAD(),
            Window::Rename => t::WINDOW_RENAME(),
            Window::MoveTo => t::WINDOW_MOVE_TO(),
            Window::Note => t::WINDOW_NOTE(),
            Window::Settings => t::WINDOW_SETTINGS(),
            Window::About => t::WINDOW_ABOUT(),
            Window::OpenWith => t::WINDOW_OPEN_WITH(),
            Window::Hide => t::WINDOW_HIDE(),
        }
    }
}

/// What the rules look at.
pub struct Facts<'a> {
    pub selected: &'a [&'a Row],
    pub rows: &'a [Row],
    pub queue_running: bool,
    /// The search field has the keys (Delete and F2 are its own then, and Edit acts on it).
    pub typing: bool,
    /// The last Delete can be taken back.
    pub can_undo: bool,
}

pub fn can_resume(r: &Row) -> bool {
    matches!(r.status, Status::Waiting | Status::Paused | Status::Failed(_))
}

pub fn on_disk(r: &Row) -> bool {
    r.path.as_ref().is_some_and(|p| p.exists())
}

impl Command {
    /// Why it can't act now, or `None` when it can.
    pub fn why_not(self, f: &Facts) -> Option<&'static str> {
        use Command::*;
        let sel = f.selected;
        let rule = |ok: bool, why: &'static str| (!ok).then_some(why);
        let one_file = sel.len() == 1 && on_disk(sel[0]);
        match self {
            Resume if sel.is_empty() => {
                if f.queue_running {
                    Some(t::WHY_QUEUE_RUNNING())
                } else {
                    rule(f.rows.iter().any(|r| r.status == Status::Waiting), t::WHY_NOTHING_WAITING())
                }
            }
            Resume => rule(sel.iter().any(|r| can_resume(r)), t::WHY_NONE_RESUMABLE()),
            Pause if sel.is_empty() => Some(t::WHY_SELECT_FIRST()),
            Pause => rule(sel.iter().any(|r| r.status.is_running()), t::WHY_NONE_RUNNING_SELECTED()),
            Restart | CopyLink | Properties | DownloadWindow => rule(!sel.is_empty(), t::WHY_SELECT_FIRST()),
            StopAll => rule(f.queue_running || f.rows.iter().any(|r| r.status.is_running()), t::WHY_NOTHING_RUNNING()),
            StartQueue => rule(!f.queue_running, t::WHY_QUEUE_RUNNING()),
            StopQueue => rule(f.queue_running, t::WHY_QUEUE_STOPPED()),
            DeleteSelected if f.typing => Some(t::WHY_TYPING()),
            DeleteSelected => rule(!sel.is_empty(), t::WHY_SELECT_FIRST()),
            Open | OpenWith | OpenWithApp(_) => rule(one_file, t::WHY_ONE_FILE()),
            // A finished archive unpacked and sent to the Trash shows its folder (§20).
            ShowInFolder => rule(one_file || (sel.len() == 1 && sel[0].unpacked.as_ref().is_some_and(|p| p.exists())), t::WHY_ONE_FILE()),
            Rename if f.typing => Some(t::WHY_TYPING()),
            Rename | MoveTo => rule(one_file && sel[0].status == Status::Finished, t::WHY_ONE_FINISHED_FILE()),
            Note | AddMirror | StopSharing => rule(sel.len() == 1, t::WHY_ONE()),
            AddConnection | RemoveConnection if sel.len() != 1 || sel[0].status == Status::Finished => Some(t::WHY_ONE_UNFINISHED()),
            AddConnection => rule(sel[0].allowed_connections < 32, t::WHY_MOST_CONNECTIONS()),
            RemoveConnection => rule(sel[0].allowed_connections > 1, t::WHY_ONE_CONNECTION()),
            DeleteFinished => rule(f.rows.iter().any(|r| r.status == Status::Finished), t::WHY_NONE_FINISHED()),
            DeleteUnfinished => rule(f.rows.iter().any(|r| r.status != Status::Finished), t::WHY_ALL_FINISHED()),
            DeleteMissing => rule(f.rows.iter().any(|r| r.status == Status::Finished && !on_disk(r)), t::WHY_NONE_MISSING()),
            DeleteAll | ExportLinks => rule(!f.rows.is_empty(), t::WHY_LIST_EMPTY()),
            Undo => rule(f.typing || f.can_undo, t::NOTHING_TO_UNDO()),
            Redo | Cut | Copy => rule(f.typing, t::WHY_NOT_TYPING()),
            _ => None,
        }
    }

    pub fn enabled(self, f: &Facts) -> bool {
        self.why_not(f).is_none()
    }

    /// Its name in the menus (and the header row's accessible names).
    pub fn label(self, system: System) -> &'static str {
        use Command::*;
        match self {
            NewDownload => t::NEW_DOWNLOAD_MENU(),
            ImportLinks => t::IMPORT_LINKS(),
            AddFromClipboard => t::ADD_FROM_CLIPBOARD(),
            Batch => t::BATCH(),
            ExportLinks => t::EXPORT_LINKS(),
            CloseWindow => t::CLOSE_WINDOW(),
            Undo => t::UNDO(),
            Redo => t::REDO(),
            Cut => t::CUT(),
            Copy => t::COPY(),
            Paste => t::PASTE(),
            SelectAll => t::SELECT_ALL(),
            Find => t::FIND(),
            ToggleSearch => t::SEARCH(),
            Resume => t::RESUME(),
            Pause => t::PAUSE(),
            StartQueue => t::START_QUEUE(),
            StopQueue => t::STOP_QUEUE(),
            StopAll => t::STOP_ALL(),
            AddMirror => t::ADD_MIRROR(),
            Properties => t::PROPERTIES(),
            Rename => t::RENAME(),
            MoveTo => t::MOVE_TO(),
            Note => t::NOTE(),
            DeleteSelected => t::DELETE_SELECTED(),
            DeleteFinished => t::DELETE_FINISHED(),
            DeleteUnfinished => t::DELETE_UNFINISHED(),
            DeleteMissing => t::DELETE_MISSING(),
            DeleteAll => t::DELETE_ALL(),
            ToggleSidebar => t::HIDE_SIDEBAR(),
            KeepOnTop => t::KEEP_ON_TOP(),
            ToggleColumn(c) => c.title(),
            DownloadWindow => t::DOWNLOAD_WINDOW(),
            Minimize => t::MINIMIZE(),
            Zoom => t::ZOOM(),
            BringAllToFront => t::BRING_ALL_TO_FRONT(),
            Help => t::HELP_ITEM(),
            CheckForUpdates => t::CHECK_FOR_UPDATES(),
            Settings => t::SETTINGS_MENU(),
            About => t::ABOUT(),
            Hide => t::HIDE(),
            Quit => system.quit(),
            Open => t::OPEN(),
            OpenWith if system == System::Windows => t::CHOOSE_ANOTHER_APP(),
            OpenWith => t::CHOOSE_APP(),
            OpenWithApp(_) => t::OPEN_WITH(),
            ShowInFolder => system.show_in_folder(),
            Restart => t::RESTART(),
            AddConnection => t::ADD_CONNECTION(),
            RemoveConnection => t::REMOVE_CONNECTION(),
            CopyLink => t::COPY_LINK(),
            StopSharing => t::STOP_SHARING(),
            Unpack => t::UNPACK(),
        }
    }

    /// What it does, without its key.
    pub fn hover(self, system: System) -> String {
        use Command::*;
        let text = match self {
            NewDownload => t::NEW_DOWNLOAD_HOVER(),
            ImportLinks => t::IMPORT_LINKS_HOVER(),
            AddFromClipboard => t::ADD_FROM_CLIPBOARD_HOVER(),
            Batch => t::BATCH_HOVER(),
            ExportLinks => t::EXPORT_LINKS_HOVER(),
            CloseWindow => t::CLOSE_WINDOW_HOVER(),
            Undo => t::UNDO_HOVER(),
            Redo => t::REDO_HOVER(),
            Cut => t::CUT_HOVER(),
            Copy => t::COPY_HOVER(),
            Paste => t::PASTE_HOVER(),
            SelectAll => t::SELECT_ALL_HOVER(),
            Find | ToggleSearch => t::SEARCH_HOVER(),
            Resume => t::RESUME_HOVER(),
            Pause => t::PAUSE_HOVER(),
            StartQueue => t::START_QUEUE_HOVER(),
            StopQueue => t::STOP_QUEUE_HOVER(),
            StopAll => t::STOP_ALL_HOVER(),
            AddMirror => t::ADD_MIRROR_HOVER(),
            Properties => t::PROPERTIES_HOVER(),
            Rename => t::RENAME_HOVER(),
            MoveTo => t::MOVE_TO_HOVER(),
            Note => t::NOTE_HOVER(),
            DeleteSelected => t::DELETE_HOVER(),
            DeleteFinished => t::DELETE_FINISHED_HOVER(),
            DeleteUnfinished => t::DELETE_UNFINISHED_HOVER(),
            DeleteMissing => t::DELETE_MISSING_HOVER(),
            DeleteAll => t::DELETE_ALL_HOVER(),
            ToggleSidebar => t::SIDEBAR_HOVER(),
            KeepOnTop => t::KEEP_ON_TOP_HOVER(),
            ToggleColumn(c) => return fill(t::COLUMN_HOVER(), &[("column", c.title())]),
            DownloadWindow => t::DOWNLOAD_WINDOW_HOVER(),
            Minimize => t::MINIMIZE_HOVER(),
            Zoom => t::ZOOM_HOVER(),
            BringAllToFront => t::BRING_ALL_TO_FRONT_HOVER(),
            Help => t::HELP_HOVER(),
            CheckForUpdates => t::CHECK_FOR_UPDATES_HOVER(),
            Settings => t::SETTINGS_HOVER(),
            About => t::ABOUT_HOVER(),
            Hide => t::HIDE_HOVER(),
            Quit => t::QUIT_HOVER(),
            Open => t::OPEN_HOVER(),
            OpenWith => t::CHOOSE_APP_HOVER(),
            OpenWithApp(_) => t::OPEN_WITH_HOVER(),
            ShowInFolder => system.show_in_folder_hover(),
            Restart => t::RESTART_HOVER(),
            AddConnection => t::ADD_CONNECTION_HOVER(),
            RemoveConnection => t::REMOVE_CONNECTION_HOVER(),
            CopyLink => t::COPY_LINK_HOVER(),
            // The menu fills in the torrent's ratio (`context_menu`).
            StopSharing => t::STOP_SHARING_HOVER(),
            Unpack => t::UNPACK_HOVER(),
        };
        text.to_string()
    }

    /// Its key on this system, if it has one.
    pub fn key(self, system: System) -> Option<KeyboardShortcut> {
        use Command::*;
        match self {
            NewDownload => keys::new_download(system),
            ImportLinks => keys::import_links(system),
            AddFromClipboard => keys::add_from_clipboard(system),
            Batch => keys::batch(system),
            ExportLinks => keys::export_links(system),
            CloseWindow => keys::close_window(system),
            Undo => keys::undo(system),
            Redo => keys::redo(system),
            Cut => keys::cut(system),
            Copy => keys::copy(system),
            Paste => keys::paste(system),
            SelectAll => keys::select_all(system),
            Find | ToggleSearch => keys::find(system),
            Resume => keys::resume(system),
            Pause => keys::pause(system),
            StartQueue => keys::start_queue(system),
            StopAll => keys::stop_all(system),
            AddMirror => keys::add_mirror(system),
            Properties => keys::properties(system),
            Rename => keys::rename(system),
            DeleteSelected => keys::delete(system),
            ToggleSidebar => keys::sidebar(system),
            KeepOnTop => keys::keep_on_top(system),
            DownloadWindow => keys::download_window(system),
            Minimize => keys::minimize(system),
            Help => keys::help(system),
            Settings => keys::settings(system),
            Hide => keys::hide(system),
            Quit => keys::quit(system),
            _ => None,
        }
    }

    /// Its key as the menus show it, "" for none.
    pub fn key_text(self, system: System) -> String {
        self.key(system).map(|k| system.key_text(&k)).unwrap_or_default()
    }

    /// The hover text with its key: "Pause: stop … (⌘.)".
    pub fn hover_with_key(self, system: System) -> String {
        let hover = self.hover(system);
        match self.key(system) {
            Some(k) => fill(t::WITH_KEY(), &[("hover", &hover), ("key", &system.key_text(&k))]),
            None => hover,
        }
    }

    /// The commands the window's keys reach, those with more modifiers first: egui lets ⌘R take ⇧⌘R's key too.
    /// Cut, Copy and Select All are left to the search field while it has the keys (its own); Paste and Undo are
    /// read apart, as they depend on it.
    pub fn with_keys(system: System) -> Vec<Command> {
        use Command::*;
        let mut all: Vec<Command> = [
            NewDownload, ImportLinks, AddFromClipboard, Batch, ExportLinks, CloseWindow, Redo, Find, Resume, Pause,
            StartQueue, StopAll, AddMirror, Properties, Rename, DeleteSelected, ToggleSidebar, KeepOnTop,
            DownloadWindow, Minimize, Help, Settings, Hide, Quit,
        ]
        .into_iter()
        .filter(|c| c.key(system).is_some())
        .collect();
        let weight = |c: &Command| {
            let m = c.key(system).map(|k| k.modifiers).unwrap_or_default();
            m.shift as u8 + m.alt as u8 + m.ctrl as u8 + (m.command || m.mac_cmd) as u8
        };
        all.sort_by_key(|c| std::cmp::Reverse(weight(c)));
        all
    }

    /// The main window's keys that work from the app's other windows too (§3: every shortcut works from any of its
    /// windows). Close Window and Minimize act on the window in front; Quit's key each window answers itself; Delete,
    /// F2 and Redo stay its fields' own (with Cut, Copy, Paste, Select All and Undo, which aren't in `with_keys`).
    pub fn from_other_windows(system: System) -> Vec<Command> {
        use Command::*;
        Self::with_keys(system).into_iter().filter(|c| !matches!(c, DeleteSelected | Rename | Redo | Quit)).collect()
    }
}
