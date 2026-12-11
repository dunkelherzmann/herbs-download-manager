//! The main window's words (design/desktop/layout.md: hover texts, the ☰ menu, the context menu, words per system).

// A hover text and its key: "Pause: stop the selected downloads, keeping what's downloaded (⌘.)".
pub const WITH_KEY: &str = "{hover} ({key})";
// A disabled control's hover text, then why it can't act.
pub const WITH_WHY: &str = "{hover}\n{why}";

// ── The header row and the commands behind it ───────────────────────────────────────────────────────────────
pub const NEW_DOWNLOAD: &str = "New Download";
pub const NEW_DOWNLOAD_MENU: &str = "New Download…";
pub const NEW_DOWNLOAD_HOVER: &str = "New Download: add a link to download";
pub const RESUME: &str = "Resume";
pub const RESUME_HOVER: &str = "Resume: continue the selected downloads, or with none selected start the waiting ones";
pub const PAUSE: &str = "Pause";
pub const PAUSE_HOVER: &str = "Pause: stop the selected downloads, keeping what's downloaded";
pub const START_QUEUE: &str = "Start Queue";
pub const START_QUEUE_HOVER: &str = "Start Queue: download waiting items one after another";
pub const STOP_QUEUE: &str = "Stop Queue";
pub const STOP_QUEUE_HOVER: &str = "Stop Queue: stop starting new items from the queue";
pub const STOP_ALL: &str = "Stop All";
pub const STOP_ALL_HOVER: &str = "Stop All: stop the queue and pause every running download";
pub const DELETE: &str = "Delete";
pub const DELETE_HOVER: &str = "Delete: remove the selected downloads from the list";
pub const SETTINGS: &str = "Settings";
pub const SETTINGS_MENU: &str = "Settings…";
pub const SETTINGS_HOVER: &str = "Settings: the folder, connections, queue, scheduler and the rest";
pub const SEARCH: &str = "Search";
pub const SEARCH_HOVER: &str = "Search: show only downloads whose name, link or description contains some text";
pub const KEEP_ON_TOP: &str = "Keep on Top";
pub const KEEP_ON_TOP_HOVER: &str = "Keep on Top: keep Herb's DM above every other app's windows";
// Keep on Top on GNOME, which needs a helper of the app's own (app/packaging/linux/gnome-extension).
pub const KEEP_ON_TOP_LOGIN: &str = "Log out and back in once to finish Keep on Top";
pub const KEEP_ON_TOP_LOGIN_BODY: &str = "GNOME doesn't let an app keep itself above other windows, so Herb's DM has added a small GNOME helper that does. GNOME starts it at your next login; Keep on Top stays on and works from then on.";
pub const KEEP_ON_TOP_NOT_GNOME: &str = "Keep on Top needs GNOME";
pub const KEEP_ON_TOP_NOT_GNOME_BODY: &str = "This desktop doesn't let an app keep itself above other windows. Its title bar's menu may have Always on Top.";
pub const KEEP_ON_TOP_FAILED: &str = "Keep on Top didn't turn on";
pub const KEEP_ON_TOP_ON_HOVER: &str = "Keep on Top is on: Herb's DM stays above other apps' windows. Click to turn it off";
pub const MAIN_MENU: &str = "Main Menu";
pub const MAIN_MENU_HOVER: &str = "Main Menu: every command, from File, Edit, Tasks, View, Window and Help to Settings and Quit";

// Why a button can't act now.
pub const WHY_SELECT_FIRST: &str = "Select a download first";
pub const WHY_QUEUE_RUNNING: &str = "The queue is already running";
pub const WHY_QUEUE_STOPPED: &str = "The queue isn't running";
pub const WHY_NOTHING_WAITING: &str = "Nothing is waiting in the queue";
pub const WHY_NONE_RESUMABLE: &str = "None of the selected downloads is waiting, paused or failed";
pub const WHY_NONE_RUNNING_SELECTED: &str = "None of the selected downloads is running";
pub const WHY_NOTHING_RUNNING: &str = "Nothing is running and the queue is stopped";
pub const WHY_TYPING: &str = "The search field has the keys";
pub const WHY_ONE: &str = "Select one download";
pub const WHY_ONE_FILE: &str = "Select one download whose file is on disk";
pub const WHY_ONE_FINISHED_FILE: &str = "Select one finished download whose file is on disk";
pub const WHY_ONE_UNFINISHED: &str = "Select one unfinished download";
pub const WHY_MOST_CONNECTIONS: &str = "It already has 32 connections, the most there can be";
pub const WHY_ONE_CONNECTION: &str = "It has one connection, the fewest there can be";
pub const WHY_LIST_EMPTY: &str = "The list is empty";
pub const WHY_NONE_FINISHED: &str = "No download is finished";
pub const WHY_ALL_FINISHED: &str = "Every download is finished";
pub const WHY_NONE_MISSING: &str = "Every finished download's file is still there";
pub const WHY_NOT_TYPING: &str = "Only for text in the search field";

// ── The ☰ Main Menu ──────────────────────────────────────────────────────────────────────────────────────────
pub const FILE: &str = "File";
pub const EDIT: &str = "Edit";
pub const TASKS: &str = "Tasks";
pub const VIEW: &str = "View";
pub const WINDOW: &str = "Window";
pub const HELP: &str = "Help";

pub const IMPORT_LINKS: &str = "Import Links…";
pub const IMPORT_LINKS_HOVER: &str = "Import Links: add the links in a text, web page or document file";
pub const ADD_FROM_CLIPBOARD: &str = "Add from Clipboard";
pub const ADD_FROM_CLIPBOARD_HOVER: &str = "Add the links on the clipboard";
pub const BATCH: &str = "Batch Download…";
pub const BATCH_HOVER: &str = "Batch Download: add a numbered series of links from one pattern";
pub const EXPORT_LINKS: &str = "Export Links…";
pub const EXPORT_LINKS_HOVER: &str = "Export Links: save the links of the selected downloads, or of all, to a text file";
pub const CLOSE_WINDOW: &str = "Close Window";
pub const CLOSE_WINDOW_HOVER: &str = "Close the window";

pub const UNDO: &str = "Undo";
pub const UNDO_HOVER: &str = "Undo: take back what was last typed in the search field";
pub const UNDO_REMOVED_ONE: &str = "Undo: put the download back in the list";
pub const UNDO_REMOVED_MANY: &str = "Undo: put the {n} downloads back in the list";
pub const NOTHING_TO_UNDO: &str = "Nothing to take back";
pub const REDO: &str = "Redo";
pub const REDO_HOVER: &str = "Redo: type again what Undo took back in the search field";
pub const CUT: &str = "Cut";
pub const CUT_HOVER: &str = "Cut the selected text in the search field";
pub const COPY: &str = "Copy";
pub const COPY_HOVER: &str = "Copy the selected text in the search field";
pub const PASTE: &str = "Paste";
pub const PASTE_HOVER: &str = "Paste: into the search field, or add the links on the clipboard";
pub const SELECT_ALL: &str = "Select All";
pub const SELECT_ALL_HOVER: &str = "Select every download shown, or all the text in the search field";
pub const FIND: &str = "Find";

pub const ADD_MIRROR: &str = "Add Mirror…";
pub const ADD_MIRROR_HOVER: &str = "Add Mirror: another server with the same file";
pub const PROPERTIES: &str = "Properties";
pub const PROPERTIES_HOVER: &str = "Properties: the selected download's link, folder, size and dates";
pub const RENAME: &str = "Rename…";
pub const RENAME_HOVER: &str = "Rename the finished file";
pub const MOVE_TO: &str = "Move To…";
pub const MOVE_TO_HOVER: &str = "Move the finished file to another folder";
pub const NOTE: &str = "Description…";
pub const NOTE_HOVER: &str = "Description: your own words on this download, shown in the Description column and found by the search";
pub const STOP_SHARING: &str = "Stop Sharing";
pub const STOP_SHARING_HOVER: &str = "Stop Sharing: stop sending this file to others; it reads Finished · shared {ratio}×";
pub const UNPACK: &str = "Unpack";
pub const UNPACK_HOVER: &str = "Unpack: unpack the archive into a folder beside it with its name";
/// The Status hover of a finished archive once unpacked (P20).
pub const UNPACKED_STATUS_HOVER: &str = "{status}: {show} (context menu) shows the folder";
pub const PASSWORD_BODY: &str = "Type it to unpack the archive. Skip leaves it packed.";
pub const PASSWORD_FIELD_HOVER: &str = "The archive's password";
pub const PASSWORD_WRONG: &str = "Wrong password: {n} tries left";
pub const PASSWORD_WRONG_ONE: &str = "Wrong password: 1 try left";
pub const SKIP: &str = "Skip";
pub const SKIP_UNPACK_HOVER: &str = "Skip: leave {name} packed; Unpack from its menu tries again (Esc)";
pub const UNPACK_BUTTON_HOVER: &str = "Unpack: try this password (Return)";
/// A torrent row's Status hover: its status, then the core's one-line account of the transfer.
pub const TORRENT_STATUS_HOVER: &str = "{status}: {line}";
pub const DELETE_SELECTED: &str = "Selected";
pub const DELETE_FINISHED: &str = "All Finished";
pub const DELETE_FINISHED_HOVER: &str = "Remove every finished download from the list, after asking";
pub const DELETE_UNFINISHED: &str = "All Unfinished";
pub const DELETE_UNFINISHED_HOVER: &str = "Remove every unfinished download from the list, after asking";
pub const DELETE_MISSING: &str = "All Missing Files";
pub const DELETE_MISSING_HOVER: &str = "Remove the finished downloads whose files are gone, after asking";
pub const DELETE_ALL: &str = "Entire List";
pub const DELETE_ALL_HOVER: &str = "Remove every download from the list, after asking";
pub const DELETE_MENU_HOVER: &str = "Remove downloads from the list: the selected ones, or a whole group";

pub const HIDE_SIDEBAR: &str = "Hide Sidebar";
pub const SHOW_SIDEBAR: &str = "Show Sidebar";
pub const SIDEBAR_HOVER: &str = "Show or hide the filters at the left";
pub const COLUMNS: &str = "Columns";
pub const COLUMNS_HOVER: &str = "Show or hide columns of the list";
pub const COLUMN_HOVER: &str = "Show or hide the {column} column";
pub const DOWNLOAD_WINDOW: &str = "Show Download Window";
pub const DOWNLOAD_WINDOW_HOVER: &str = "Open the selected downloads' own windows: progress, connections, mirrors and options";

pub const MINIMIZE: &str = "Minimize";
pub const MINIMIZE_HOVER: &str = "Minimize the window";
pub const ZOOM: &str = "Zoom";
pub const ZOOM_HOVER: &str = "Zoom: make the window fill the screen, or put it back";
pub const BRING_ALL_TO_FRONT: &str = "Bring All to Front";
pub const BRING_ALL_TO_FRONT_HOVER: &str = "Bring every window of Herb's DM to the front";

pub const HELP_ITEM: &str = "Herb's Download Manager Help";
pub const HELP_HOVER: &str = "Open the guide on the project's page";
pub const CHECK_FOR_UPDATES: &str = "Check for Updates…";
pub const CHECK_FOR_UPDATES_HOVER: &str = "Check for Updates: ask GitHub now whether a newer version is available";
pub const HELP_URL: &str = "https://github.com/dunkelherzmann/herbs-download-manager/blob/main/HELP.md";
pub const ABOUT: &str = "About Herb's Download Manager";
pub const ABOUT_HOVER: &str = "The version and the project's page";
pub const HIDE: &str = "Hide Herb's DM";
pub const HIDE_HOVER: &str = "Hide the window; downloads carry on";
pub const QUIT_MAC: &str = "Quit Herb's DM";
pub const QUIT_LINUX: &str = "Quit";
pub const QUIT_WINDOWS: &str = "Exit";
pub const QUIT_HOVER: &str = "Quit Herb's DM: running downloads pause and go on at the next start";

// ── The context menu of a download ───────────────────────────────────────────────────────────────────────────
pub const OPEN: &str = "Open";
/// The notification when a download finishes (S9): this title, the file's name under it.
pub const FINISHED_TITLE: &str = "Download finished";
pub const FAILED_TITLE: &str = "Download failed";
/// One notice for downloads started together (S9): one of these titles, "2 downloaded, 1 failed" and the names under it.
pub const BATCH_FINISHED_TITLE: &str = "Downloads finished";
pub const BATCH_FAILED_TITLE: &str = "Downloads failed";
pub const BATCH_SOME_FAILED_TITLE: &str = "Some downloads failed";
pub const N_DOWNLOADED: &str = "{n} downloaded";
pub const N_FAILED: &str = "{n} failed";
pub const AND_N_MORE: &str = "and {n} more";
pub const OPEN_HOVER: &str = "Open the file with its app";
pub const OPEN_WITH: &str = "Open With";
pub const OPEN_WITH_HOVER: &str = "Open the file with another app";
pub const NO_FILE_YET: &str = "No File Yet";
pub const CHOOSE_APP: &str = "Choose an App…";
/// Windows' last Open With item, its own "Open with" window.
pub const CHOOSE_ANOTHER_APP: &str = "Choose Another App…";
pub const APP_DEFAULT: &str = "{app} (default)";
pub const NO_APPS: &str = "No Apps";
pub const OPEN_WITH_APP_HOVER: &str = "Open the file with {app}";
pub const CHOOSE_APP_HOVER: &str = "Pick the app that opens the file";
pub const SHOW_IN_FINDER: &str = "Show in Finder";
pub const SHOW_IN_FOLDER: &str = "Show in Folder";
/// The status area's (Linux) and notification area's (Windows) icon menu (§2).
// The Mac's app menu in the menu bar (the system always shows one): nothing the ☰ menu doesn't have.
pub const APP_MENU: &str = "Herb's DM";
pub const HIDE_OTHERS: &str = "Hide Others";
pub const SHOW_ALL: &str = "Show All";
pub const TRAY_SHOW: &str = "Show Herb's Download Manager";
pub const TRAY_QUIT_LINUX: &str = "Quit Herb's DM";
pub const TRAY_EXIT_WINDOWS: &str = "Exit";
pub const SHOW_IN_FINDER_HOVER: &str = "Show the file in Finder";
pub const SHOW_IN_FOLDER_HOVER: &str = "Show the file in its folder";
pub const RESTART: &str = "Restart…";
pub const RESTART_HOVER: &str = "Restart: download it again from the beginning, after asking";
pub const CONNECTIONS: &str = "Connections";
pub const CONNECTIONS_HOVER: &str = "Add or remove this download's connections now";
pub const ADD_CONNECTION: &str = "Add Connection";
pub const ADD_CONNECTION_HOVER: &str = "Add a connection now";
pub const REMOVE_CONNECTION: &str = "Remove Connection";
pub const REMOVE_CONNECTION_HOVER: &str = "Remove a connection now";
pub const CONNECTIONS_IN_USE: &str = "{active} of {allowed} connections in use";
pub const COPY_LINK: &str = "Copy Link";
pub const COPY_LINK_HOVER: &str = "Copy the selected downloads' links";
pub const DELETE_ASK: &str = "Delete…";
pub const DELETE_ASK_HOVER: &str = "Delete: remove the selected downloads from the list, after asking";

// ── The sidebar ──────────────────────────────────────────────────────────────────────────────────────────────
pub const FILTER_ALL_HOVER: &str = "Show every download";
pub const FILTER_DOWNLOADING_HOVER: &str = "Show only the downloads that are downloading now";
pub const FILTER_PAUSED_HOVER: &str = "Show only paused and waiting downloads";
pub const FILTER_FINISHED_HOVER: &str = "Show only finished downloads";
pub const FILTER_UNFINISHED_HOVER: &str = "Show only downloads that aren't finished";
pub const KIND_HOVER: &str = "Show only {kind} in {filter}";
pub const KIND_COMPRESSED: &str = "compressed files";
pub const KIND_DOCUMENTS: &str = "documents";
pub const KIND_MUSIC: &str = "music";
pub const KIND_PICTURES: &str = "pictures";
pub const KIND_VIDEO: &str = "video files";
pub const KIND_PROGRAMS: &str = "programs";
pub const KIND_OTHER: &str = "other files";
pub const GROUPS_HOVER: &str = "Show or hide the file types under {filter}";
pub const COUNT_LABEL: &str = "{title}, {count}";

// ── The list ─────────────────────────────────────────────────────────────────────────────────────────────────
pub const COLUMN_NAME: &str = "Name";
pub const COLUMN_NOTE: &str = "Description";
pub const COLUMN_STATUS: &str = "Status";
pub const COLUMN_SIZE: &str = "Size";
pub const COLUMN_SPEED: &str = "Speed";
pub const COLUMN_TIME_LEFT: &str = "Time Left";
pub const COLUMN_CONNECTIONS: &str = "Connections";
pub const COLUMN_MIRRORS: &str = "Mirrors";
pub const COLUMN_ADDED: &str = "Date Added";
pub const COLUMN_FINISHED: &str = "Date Finished";
pub const COLUMN_LOCATION: &str = "Location";
pub const SORT_HOVER: &str = "Sort by {column}; click again for the reverse order. Right-click to show or hide columns";
pub const BAR_HOVER: &str = "{percent}: {done} of {size}";
pub const BAR_UNKNOWN_HOVER: &str = "{done} so far; the size isn't known yet";
pub const PERCENT: &str = "{n}%";
pub const ROW_LABEL: &str = "{name}, {status}";
pub const NO_DOWNLOADS: &str = "No downloads yet";
pub const QUEUE_RUNNING: &str = "Queue running";
pub const QUEUE_STOPPED: &str = "Queue stopped";
/// Over the window while files are dragged in.
pub const DROP_LINKS_HERE: &str = "Drop links here";
// Over an unfinished download's row: its links become that download's mirrors.
pub const DROP_AS_MIRRORS: &str = "Drop to add as mirrors";
pub const NO_DOWNLOADS_HINT: &str = "Click New Download, paste a link ({key}) or drop links here; the browser extension hands over the browser's downloads";
pub const NO_MATCH: &str = "No downloads match";
pub const NO_MATCH_HINT: &str = "Nothing here matches the filter or the search";

// ── The find bar ─────────────────────────────────────────────────────────────────────────────────────────────
pub const FIND_FIELD: &str = "Search downloads";
pub const FIND_FIELD_HOVER: &str = "Show only downloads whose name, link or description contains this text";
pub const SHOWN: &str = "{shown} of {total} shown";
pub const DONE: &str = "Done";
pub const DONE_HOVER: &str = "Done: hide the search and show every download (Esc)";

// ── The footer ───────────────────────────────────────────────────────────────────────────────────────────────
pub const SEPARATOR: &str = " · ";
pub const SELECTED: &str = "{n} selected";
pub const ACTIVE: &str = "{n} active";
pub const REMOVED: &str = "{n} removed from the list";
pub const PUT_BACK: &str = "{n} put back in the list";
pub const UNDO_BUTTON: &str = "Undo";
// The footer while the queue waits for a round of retries (§11.2, design/desktop/pelican-features main-retry).
pub const RETRY_NOW: &str = "Retry Now";
pub const RETRY_NOW_HOVER: &str = "Retry Now: start retry {n} of {of} now instead of waiting";
pub const STOP_RETRYING: &str = "Stop Retrying";
pub const STOP_RETRYING_HOVER_ONE: &str = "Stop Retrying: no more retries; the download stays failed";
pub const STOP_RETRYING_HOVER: &str = "Stop Retrying: no more retries; the {n} downloads stay failed";
// The footer after Later in Software Update, until the app quits (§18, main-update).
pub const UPDATE_AVAILABLE: &str = "Version {version} is available";
pub const UPDATE_BUTTON: &str = "Update…";
pub const UPDATE_BUTTON_HOVER: &str = "Update: show what's new in {version} and update";
pub const TRASH_KEPT_ONE: &str = "“{name}” couldn't go to the {trash}, so it was left where it is";
pub const TRASH_KEPT_MANY: &str = "{n} files couldn't go to the {trash}, so they were left where they are";

// ── Questions over the window ────────────────────────────────────────────────────────────────────────────────
pub const CANCEL: &str = "Cancel";
pub const OK: &str = "OK";
pub const TRASH: &str = "Trash";
pub const RECYCLE_BIN: &str = "Recycle Bin";
pub const DELETE_ONE: &str = "Delete “{name}”?";
pub const DELETE_MANY: &str = "Delete {n} downloads?";
pub const DELETE_BODY_ONE: &str = "Remove takes it off the list and leaves its file. {trash} also moves the file to the {trash}, where it can be put back. Delete erases the file at once: that can't be undone.";
pub const DELETE_BODY_MANY: &str = "Remove takes them off the list and leaves their files. {trash} also moves the files to the {trash}, where they can be put back. Delete erases the files at once: that can't be undone.";
pub const DELETE_GONE_BODY: &str = "Their files are no longer on disk; only the list entries are removed.";
// The Delete alert's answers, one word each (his request, 2026-12-06); the hover text says what each does.
pub const REMOVE_FROM_LIST: &str = "Remove";
pub const REMOVE_FROM_LIST_HOVER: &str = "Off the list only: the files stay where they are; Undo brings them back (Return)";
pub const REMOVE_FROM_LIST_HOVER_ONE: &str = "Off the list only: the file stays where it is; Undo brings it back (Return)";
pub const MOVE_TO_TRASH_TOO: &str = "{trash}";
pub const MOVE_TO_TRASH_TOO_HOVER: &str = "Off the list, and the files go to the {trash}, where they can be put back";
pub const MOVE_TO_TRASH_TOO_HOVER_ONE: &str = "Off the list, and the file goes to the {trash}, where it can be put back";
pub const DELETE_FOR_GOOD: &str = "Delete";
pub const DELETE_FOR_GOOD_HOVER: &str = "Off the list, and the files are erased at once, without the {trash}: this can't be undone";
pub const DELETE_FOR_GOOD_HOVER_ONE: &str = "Off the list, and the file is erased at once, without the {trash}: this can't be undone";
pub const ERASED: &str = "{n} deleted for good";
pub const ERASE_KEPT_ONE: &str = "“{name}” couldn't be erased, so it was left where it is";
pub const ERASE_KEPT_MANY: &str = "{n} files couldn't be erased, so they were left where they are";
pub const CANCEL_HOVER: &str = "Close without changing anything (Esc)";
pub const RESTART_ONE: &str = "Restart “{name}”?";
pub const RESTART_MANY: &str = "Restart {n} downloads?";
pub const RESTART_BODY: &str = "What was downloaded is discarded and the download starts again from the beginning.";
pub const RESTART_BUTTON: &str = "Restart";
pub const PAUSE_LOST_ONE: &str = "This download can't be resumed and will start over.";
pub const PAUSE_LOST_NAMED: &str = "“{name}” can't be resumed and will start over.";
pub const PAUSE_LOST_MANY: &str = "{n} of these downloads can't be resumed and will start over.";
pub const PAUSE_LOST_BODY: &str = "Pause anyway?";
pub const PAUSE_BUTTON: &str = "Pause";
pub const QUIT_ASK: &str = "Downloads are running. Pause them and quit?";
pub const QUIT_BODY: &str = "They go on the next time you open Herb's Download Manager.";
pub const PAUSE_AND_QUIT: &str = "Pause and Quit";
pub const NOT_BUILT: &str = "Not built yet in the egui version.";
pub const CRASHED: &str = "Herb's DM closed by mistake last time";
pub const CRASHED_BODY: &str = "What happened is saved in {path} in the app's data folder. It stays on this computer and is sent nowhere. Your downloads were kept.";
pub const ANOTHER_COPY: &str = "Herb's Download Manager is already open with this list ({folder}).";
/// A damaged list or settings set aside at the start (§10), said once.
pub const DAMAGED: &str = "Herb's DM couldn't read its saved data";
pub const DAMAGED_LIST_KEPT: &str = "The download list was damaged, so the copy from before its last change was opened.";
pub const DAMAGED_LIST_EMPTY: &str = "The download list was damaged and no earlier copy was left, so the list starts empty.";
pub const DAMAGED_SETTINGS_KEPT: &str = "The settings were damaged, so the ones from before their last change are back.";
pub const DAMAGED_SETTINGS_EMPTY: &str = "The settings were damaged, so they are back to their defaults.";
pub const DAMAGED_WHERE: &str = "The damaged file is kept as {file} in the app's data folder.";

// The windows of later stages, named in their placeholder.
pub const WINDOW_ADD_LINKS: &str = "Add Links";
pub const WINDOW_BATCH: &str = "Batch Download";
pub const WINDOW_IMPORT: &str = "Import Links";
pub const WINDOW_EXPORT: &str = "Export Links";
pub const WINDOW_ADD_MIRROR: &str = "Add Mirror";
pub const WINDOW_PROPERTIES: &str = "Properties";
pub const WINDOW_DOWNLOAD: &str = "Download window";
pub const WINDOW_RENAME: &str = "Rename";
pub const WINDOW_MOVE_TO: &str = "Move To";
pub const WINDOW_NOTE: &str = "Description";
pub const WINDOW_SETTINGS: &str = "Settings";
pub const WINDOW_ABOUT: &str = "About Herb's Download Manager";
pub const WINDOW_OPEN_WITH: &str = "Open With";
pub const WINDOW_HIDE: &str = "Hide Herb's DM";

pub const NOTE_HEADING: &str = "Description of “{name}”";
pub const NOTE_BODY: &str = "Shown in the Description column and found by the search. Leave it blank to remove it.";
pub const NOTE_FIELD: &str = "Description";
pub const NOTE_HINT: &str = "What it's for, where it came from…";
pub const NOTE_FIELD_HOVER: &str = "Your description of this download";
pub const SAVE: &str = "Save";
pub const RENAME_HEADING: &str = "Rename “{name}”";
pub const RENAME_BODY: &str = "The file keeps its folder and stays in the list.";
pub const RENAME_FIELD: &str = "New name";
pub const RENAME_FIELD_HOVER: &str = "The file's new name";
pub const RENAME_BUTTON: &str = "Rename";
pub const MOVE_TITLE: &str = "Choose where “{name}” goes";
pub const MIRROR_HEADING: &str = "Add Mirror";
pub const MIRROR_BODY: &str = "Other servers with the same file, one address per line. A running download starts using them at once.";
pub const MIRROR_FIELD: &str = "Mirror addresses";
pub const MIRROR_FIELD_HOVER: &str = "Addresses of the same file on other servers, one per line";
pub const MIRROR_ADD: &str = "Add";
pub const MIRRORS_ADDED_ONE: &str = "Added 1 mirror to “{name}”";
pub const MIRRORS_ADDED: &str = "Added {n} mirrors to “{name}”";
pub const MIRRORS_ALREADY_ONE: &str = "“{name}” already uses that link";
pub const MIRRORS_ALREADY: &str = "“{name}” already uses those links";
pub const MIRRORS_NONE: &str = "No links in what was typed";
pub const MIRRORS_NONE_BODY: &str = "Type or paste web addresses (http, https or ftp), one per line.";
pub const CANT_RENAME: &str = "“{name}” can't be renamed";
pub const CANT_MOVE: &str = "“{name}” can't be moved";

pub const ABOUT_NAME: &str = "Herb's Download Manager";
pub const ABOUT_VERSION: &str = "Version {version} (core {core})";
pub const ABOUT_WHAT: &str = "A download manager · Many connections · Mirrors · Streams";
pub const ABOUT_BY: &str = "By dunkelherzmann";
pub const ABOUT_LINK: &str = "github.com/dunkelherzmann/herbs-download-manager";
pub const ABOUT_LINK_URL: &str = "https://github.com/dunkelherzmann/herbs-download-manager";
pub const ABOUT_LINK_HOVER: &str = "Open the project's page in your browser";
pub const ABOUT_OK_HOVER: &str = "Close this window (Esc)";
pub const CRASH_REPORT: &str = "The crash report";
pub const COPY_REPORT: &str = "Copy Report";
pub const COPY_REPORT_HOVER: &str = "Copy Report: put the whole report on the clipboard, to paste for an agent";
pub const SHOW_REPORT_HOVER: &str = "{show}: show the report file in its folder";
pub const CRASH_OK_HOVER: &str = "OK: close this; the report stays in the folder";

// The queue is done (§11.1).
pub const QUEUE_DONE: &str = "The queue is done";
pub const QUEUE_DONE_QUIT: &str = "Herb's Download Manager will quit in {n} seconds.";
pub const QUEUE_DONE_SLEEP_MAC: &str = "Your Mac will go to sleep in {n} seconds.";
pub const QUEUE_DONE_SLEEP: &str = "The computer will go to sleep in {n} seconds.";
pub const QUEUE_DONE_SHUT_DOWN_MAC: &str = "Your Mac will shut down in {n} seconds.";
pub const QUEUE_DONE_SHUT_DOWN: &str = "The computer will shut down in {n} seconds.";
pub const QUEUE_DONE_SLEEP_WINDOWS: &str = "The PC will go to sleep in {n} seconds.";
pub const QUEUE_DONE_SHUT_DOWN_WINDOWS: &str = "The PC will shut down in {n} seconds.";
pub const QUEUE_DONE_CANCEL_HOVER: &str = "Stay as you are: nothing quits, sleeps or shuts down";
pub const QUIT_NOW: &str = "Quit Now";
pub const QUIT_NOW_HOVER: &str = "Quit the app now, without waiting";
pub const SLEEP_NOW: &str = "Sleep Now";
pub const SLEEP_NOW_HOVER: &str = "Put the computer to sleep now, without waiting";
pub const SHUT_DOWN_NOW: &str = "Shut Down Now";
pub const SHUT_DOWN_NOW_HOVER: &str = "Shut the computer down now, without waiting";

// A server that wants a login (§9.1): asked when a download meets one, kept until the app quits, never saved.
pub const SIGN_IN_HEADING: &str = "{host} asks for a user name and password";
pub const SIGN_IN_BODY: &str = "Sign in to download “{name}”. The app keeps this sign-in until it quits and never saves it.";
pub const SIGN_IN_BODY_MORE: &str = "Sign in to download “{name}” and {more} more from this site. The app keeps this sign-in until it quits and never saves it.";
pub const SIGN_IN_AGAIN: &str = "That user name and password weren't accepted. Sign in again.";
pub const USER_NAME_FIELD: &str = "User name";
pub const USER_NAME_HOVER: &str = "Your user name on this site";
pub const PASSWORD_FIELD: &str = "Password";
pub const PASSWORD_HOVER: &str = "Your password on this site";
pub const SIGN_IN: &str = "Sign In";
pub const SIGN_IN_HOVER: &str = "Start the download again with this user name and password (Return)";
