//! The main window's words (design/desktop/layout.md: hover texts, the ☰ menu, the context menu, words per system).

crate::texts! {
    // A hover text and its key: "Pause: stop the selected downloads, keeping what's downloaded (⌘.)".
    WITH_KEY = "desktop.main.withKey";
    // A disabled control's hover text, then why it can't act.
    WITH_WHY = "desktop.main.withWhy";

    // ── The header row and the commands behind it ───────────────────────────────────────────────────────────────
    NEW_DOWNLOAD = "desktop.main.newDownload";
    NEW_DOWNLOAD_MENU = "desktop.main.newDownloadMenu";
    NEW_DOWNLOAD_HOVER = "desktop.main.newDownload.hover";
    RESUME = "desktop.main.resume";
    RESUME_HOVER = "desktop.main.resume.hover";
    PAUSE = "desktop.main.pause";
    PAUSE_HOVER = "desktop.main.pause.hover";
    START_QUEUE = "desktop.main.startQueue";
    START_QUEUE_HOVER = "desktop.main.startQueue.hover";
    STOP_QUEUE = "desktop.main.stopQueue";
    STOP_QUEUE_HOVER = "desktop.main.stopQueue.hover";
    STOP_ALL = "desktop.main.stopAll";
    STOP_ALL_HOVER = "desktop.main.stopAll.hover";
    DELETE = "desktop.main.delete";
    DELETE_HOVER = "desktop.main.delete.hover";
    SETTINGS = "desktop.main.settings";
    SETTINGS_MENU = "desktop.main.settingsMenu";
    SETTINGS_HOVER = "desktop.main.settings.hover";
    SEARCH = "desktop.main.search";
    SEARCH_HOVER = "desktop.main.search.hover";
    KEEP_ON_TOP = "desktop.main.keepOnTop";
    KEEP_ON_TOP_HOVER = "desktop.main.keepOnTop.hover";
    // Keep on Top on GNOME, which needs a helper of the app's own (app/packaging/linux/gnome-extension).
    KEEP_ON_TOP_LOGIN = "desktop.main.keepOnTopLogin";
    KEEP_ON_TOP_LOGIN_BODY = "desktop.main.keepOnTopLoginBody";
    KEEP_ON_TOP_NOT_GNOME = "desktop.main.keepOnTopNotGnome";
    KEEP_ON_TOP_NOT_GNOME_BODY = "desktop.main.keepOnTopNotGnomeBody";
    KEEP_ON_TOP_FAILED = "desktop.main.keepOnTopFailed";
    KEEP_ON_TOP_ON_HOVER = "desktop.main.keepOnTopOn.hover";
    MAIN_MENU = "desktop.main.mainMenu";
    MAIN_MENU_HOVER = "desktop.main.mainMenu.hover";

    // Why a button can't act now.
    WHY_SELECT_FIRST = "desktop.main.whySelectFirst";
    WHY_QUEUE_RUNNING = "desktop.main.whyQueueRunning";
    WHY_QUEUE_STOPPED = "desktop.main.whyQueueStopped";
    WHY_NOTHING_WAITING = "desktop.main.whyNothingWaiting";
    WHY_NONE_RESUMABLE = "desktop.main.whyNoneResumable";
    WHY_NONE_RUNNING_SELECTED = "desktop.main.whyNoneRunningSelected";
    WHY_NOTHING_RUNNING = "desktop.main.whyNothingRunning";
    WHY_TYPING = "desktop.main.whyTyping";
    WHY_ONE = "desktop.main.whyOne";
    WHY_ONE_FILE = "desktop.main.whyOneFile";
    WHY_ONE_FINISHED_FILE = "desktop.main.whyOneFinishedFile";
    WHY_ONE_UNFINISHED = "desktop.main.whyOneUnfinished";
    WHY_MOST_CONNECTIONS = "desktop.main.whyMostConnections";
    WHY_ONE_CONNECTION = "desktop.main.whyOneConnection";
    WHY_LIST_EMPTY = "desktop.main.whyListEmpty";
    WHY_NONE_FINISHED = "desktop.main.whyNoneFinished";
    WHY_ALL_FINISHED = "desktop.main.whyAllFinished";
    WHY_NONE_MISSING = "desktop.main.whyNoneMissing";
    WHY_NOT_TYPING = "desktop.main.whyNotTyping";

    // ── The ☰ Main Menu ──────────────────────────────────────────────────────────────────────────────────────────
    FILE = "desktop.main.file";
    EDIT = "desktop.main.edit";
    TASKS = "desktop.main.tasks";
    VIEW = "desktop.main.view";
    WINDOW = "desktop.main.window";
    HELP = "desktop.main.help";

    IMPORT_LINKS = "desktop.main.importLinks";
    IMPORT_LINKS_HOVER = "desktop.main.importLinks.hover";
    ADD_FROM_CLIPBOARD = "desktop.main.addFromClipboard";
    ADD_FROM_CLIPBOARD_HOVER = "desktop.main.addFromClipboard.hover";
    BATCH = "desktop.main.batch";
    BATCH_HOVER = "desktop.main.batch.hover";
    EXPORT_LINKS = "desktop.main.exportLinks";
    EXPORT_LINKS_HOVER = "desktop.main.exportLinks.hover";
    CLOSE_WINDOW = "desktop.main.closeWindow";
    CLOSE_WINDOW_HOVER = "desktop.main.closeWindow.hover";

    UNDO = "desktop.main.undo";
    UNDO_HOVER = "desktop.main.undo.hover";
    UNDO_REMOVED_ONE = "desktop.main.undoRemovedOne";
    UNDO_REMOVED_MANY = "desktop.main.undoRemovedMany";
    NOTHING_TO_UNDO = "desktop.main.nothingToUndo";
    REDO = "desktop.main.redo";
    REDO_HOVER = "desktop.main.redo.hover";
    CUT = "desktop.main.cut";
    CUT_HOVER = "desktop.main.cut.hover";
    COPY = "desktop.main.copy";
    COPY_HOVER = "desktop.main.copy.hover";
    PASTE = "desktop.main.paste";
    PASTE_HOVER = "desktop.main.paste.hover";
    SELECT_ALL = "desktop.main.selectAll";
    SELECT_ALL_HOVER = "desktop.main.selectAll.hover";
    FIND = "desktop.main.find";

    ADD_MIRROR = "desktop.main.addMirror";
    ADD_MIRROR_HOVER = "desktop.main.addMirror.hover";
    PROPERTIES = "desktop.main.properties";
    PROPERTIES_HOVER = "desktop.main.properties.hover";
    RENAME = "desktop.main.rename";
    RENAME_HOVER = "desktop.main.rename.hover";
    MOVE_TO = "desktop.main.moveTo";
    MOVE_TO_HOVER = "desktop.main.moveTo.hover";
    NOTE = "desktop.main.note";
    NOTE_HOVER = "desktop.main.note.hover";
    STOP_SHARING = "desktop.main.stopSharing";
    STOP_SHARING_HOVER = "desktop.main.stopSharing.hover";
    UNPACK = "desktop.main.unpack";
    UNPACK_HOVER = "desktop.main.unpack.hover";
    /// The Status hover of a finished archive once unpacked (P20).
    UNPACKED_STATUS_HOVER = "desktop.main.unpackedStatus.hover";
    PASSWORD_BODY = "desktop.main.passwordBody";
    PASSWORD_FIELD_HOVER = "desktop.main.passwordField.hover";
    PASSWORD_WRONG = "desktop.main.passwordWrong";
    PASSWORD_WRONG_ONE = "desktop.main.passwordWrongOne";
    SKIP = "desktop.main.skip";
    SKIP_UNPACK_HOVER = "desktop.main.skipUnpack.hover";
    UNPACK_BUTTON_HOVER = "desktop.main.unpackButton.hover";
    /// A torrent row's Status hover: its status, then the core's one-line account of the transfer.
    TORRENT_STATUS_HOVER = "desktop.main.torrentStatus.hover";
    DELETE_SELECTED = "desktop.main.deleteSelected";
    DELETE_FINISHED = "desktop.main.deleteFinished";
    DELETE_FINISHED_HOVER = "desktop.main.deleteFinished.hover";
    DELETE_UNFINISHED = "desktop.main.deleteUnfinished";
    DELETE_UNFINISHED_HOVER = "desktop.main.deleteUnfinished.hover";
    DELETE_MISSING = "desktop.main.deleteMissing";
    DELETE_MISSING_HOVER = "desktop.main.deleteMissing.hover";
    DELETE_ALL = "desktop.main.deleteAll";
    DELETE_ALL_HOVER = "desktop.main.deleteAll.hover";
    DELETE_MENU_HOVER = "desktop.main.deleteMenu.hover";

    HIDE_SIDEBAR = "desktop.main.hideSidebar";
    SHOW_SIDEBAR = "desktop.main.showSidebar";
    SIDEBAR_HOVER = "desktop.main.sidebar.hover";
    COLUMNS = "desktop.main.columns";
    COLUMNS_HOVER = "desktop.main.columns.hover";
    COLUMN_HOVER = "desktop.main.column.hover";
    DOWNLOAD_WINDOW = "desktop.main.downloadWindow";
    DOWNLOAD_WINDOW_HOVER = "desktop.main.downloadWindow.hover";

    MINIMIZE = "desktop.main.minimize";
    MINIMIZE_HOVER = "desktop.main.minimize.hover";
    ZOOM = "desktop.main.zoom";
    ZOOM_HOVER = "desktop.main.zoom.hover";
    BRING_ALL_TO_FRONT = "desktop.main.bringAllToFront";
    BRING_ALL_TO_FRONT_HOVER = "desktop.main.bringAllToFront.hover";

    HELP_ITEM = "desktop.main.helpItem";
    HELP_HOVER = "desktop.main.help.hover";
    CHECK_FOR_UPDATES = "desktop.main.checkForUpdates";
    CHECK_FOR_UPDATES_HOVER = "desktop.main.checkForUpdates.hover";
    HELP_URL = "desktop.main.helpUrl";
    ABOUT = "desktop.main.about";
    ABOUT_HOVER = "desktop.main.about.hover";
    HIDE = "desktop.main.hide";
    HIDE_HOVER = "desktop.main.hide.hover";
    QUIT_MAC = "desktop.main.quitMac";
    QUIT_LINUX = "desktop.main.quitLinux";
    QUIT_WINDOWS = "desktop.main.quitWindows";
    QUIT_HOVER = "desktop.main.quit.hover";

    // ── The context menu of a download ───────────────────────────────────────────────────────────────────────────
    OPEN = "desktop.main.open";
    /// The notification when a download finishes (S9): this title, the file's name under it.
    FINISHED_TITLE = "desktop.main.finishedTitle";
    FAILED_TITLE = "desktop.main.failedTitle";
    /// One notice for downloads started together (S9): one of these titles, "2 downloaded, 1 failed" and the names under it.
    BATCH_FINISHED_TITLE = "desktop.main.batchFinishedTitle";
    BATCH_FAILED_TITLE = "desktop.main.batchFailedTitle";
    BATCH_SOME_FAILED_TITLE = "desktop.main.batchSomeFailedTitle";
    N_DOWNLOADED = "desktop.main.nDownloaded";
    N_FAILED = "desktop.main.nFailed";
    AND_N_MORE = "desktop.main.andNMore";
    OPEN_HOVER = "desktop.main.open.hover";
    OPEN_WITH = "desktop.main.openWith";
    OPEN_WITH_HOVER = "desktop.main.openWith.hover";
    NO_FILE_YET = "desktop.main.noFileYet";
    CHOOSE_APP = "desktop.main.chooseApp";
    /// Windows' last Open With item, its own "Open with" window.
    CHOOSE_ANOTHER_APP = "desktop.main.chooseAnotherApp";
    APP_DEFAULT = "desktop.main.appDefault";
    NO_APPS = "desktop.main.noApps";
    OPEN_WITH_APP_HOVER = "desktop.main.openWithApp.hover";
    CHOOSE_APP_HOVER = "desktop.main.chooseApp.hover";
    SHOW_IN_FINDER = "desktop.main.showInFinder";
    SHOW_IN_FOLDER = "desktop.main.showInFolder";
    /// The status area's (Linux) and notification area's (Windows) icon menu (§2).
    // The Mac's app menu in the menu bar (the system always shows one): nothing the ☰ menu doesn't have.
    APP_MENU = "desktop.main.appMenu";
    HIDE_OTHERS = "desktop.main.hideOthers";
    SHOW_ALL = "desktop.main.showAll";
    TRAY_SHOW = "desktop.main.trayShow";
    TRAY_QUIT_LINUX = "desktop.main.trayQuitLinux";
    TRAY_EXIT_WINDOWS = "desktop.main.trayExitWindows";
    SHOW_IN_FINDER_HOVER = "desktop.main.showInFinder.hover";
    SHOW_IN_FOLDER_HOVER = "desktop.main.showInFolder.hover";
    RESTART = "desktop.main.restart";
    RESTART_HOVER = "desktop.main.restart.hover";
    CONNECTIONS = "desktop.main.connections";
    CONNECTIONS_HOVER = "desktop.main.connections.hover";
    ADD_CONNECTION = "desktop.main.addConnection";
    ADD_CONNECTION_HOVER = "desktop.main.addConnection.hover";
    REMOVE_CONNECTION = "desktop.main.removeConnection";
    REMOVE_CONNECTION_HOVER = "desktop.main.removeConnection.hover";
    CONNECTIONS_IN_USE = "desktop.main.connectionsInUse";
    COPY_LINK = "desktop.main.copyLink";
    COPY_LINK_HOVER = "desktop.main.copyLink.hover";
    DELETE_ASK = "desktop.main.deleteAsk";
    DELETE_ASK_HOVER = "desktop.main.deleteAsk.hover";

    // ── The sidebar ──────────────────────────────────────────────────────────────────────────────────────────────
    FILTER_ALL_HOVER = "desktop.main.filterAll.hover";
    FILTER_DOWNLOADING_HOVER = "desktop.main.filterDownloading.hover";
    FILTER_PAUSED_HOVER = "desktop.main.filterPaused.hover";
    FILTER_FINISHED_HOVER = "desktop.main.filterFinished.hover";
    FILTER_UNFINISHED_HOVER = "desktop.main.filterUnfinished.hover";
    // The sidebar's categories (§2.1, Part I §21; gd3-features P12, P13): what each takes, and its menu.
    CATEGORY_SITES_AND_TYPES = "desktop.main.category.sitesAndTypes";
    CATEGORY_SITES = "desktop.main.category.sites";
    CATEGORY_TYPES = "desktop.main.category.types";
    CATEGORY_EMPTY = "desktop.main.category.empty";
    CATEGORY_OTHER = "desktop.main.category.otherFiles";
    CATEGORY_IN = "desktop.main.category.in";
    CATEGORY_AND = "desktop.main.category.and";
    CATEGORY_SHOW_HOVER = "desktop.main.category.show.hover";
    CATEGORY_SHOW_OFF = "desktop.main.category.show.off";
    CATEGORY_EDIT = "desktop.main.category.edit";
    CATEGORY_EDIT_HOVER = "desktop.main.category.edit.hover";
    CATEGORY_EDIT_OTHER = "desktop.main.category.edit.dimmed";
    CATEGORY_NEW = "desktop.main.category.new";
    CATEGORY_NEW_HOVER = "desktop.main.category.new.hover";
    GROUPS_HOVER = "desktop.main.groups.hover";
    COUNT_LABEL = "desktop.main.countLabel";

    // ── The list ─────────────────────────────────────────────────────────────────────────────────────────────────
    COLUMN_NAME = "desktop.main.columnName";
    COLUMN_NOTE = "desktop.main.columnNote";
    COLUMN_STATUS = "desktop.main.columnStatus";
    COLUMN_SIZE = "desktop.main.columnSize";
    COLUMN_SPEED = "desktop.main.columnSpeed";
    COLUMN_TIME_LEFT = "desktop.main.columnTimeLeft";
    COLUMN_CONNECTIONS = "desktop.main.columnConnections";
    COLUMN_MIRRORS = "desktop.main.columnMirrors";
    COLUMN_ADDED = "desktop.main.columnAdded";
    COLUMN_FINISHED = "desktop.main.columnFinished";
    COLUMN_LOCATION = "desktop.main.columnLocation";
    SORT_HOVER = "desktop.main.sort.hover";
    BAR_HOVER = "desktop.main.bar.hover";
    BAR_UNKNOWN_HOVER = "desktop.main.barUnknown.hover";
    PERCENT = "desktop.main.percent";
    ROW_LABEL = "desktop.main.rowLabel";
    NO_DOWNLOADS = "desktop.main.noDownloads";
    QUEUE_RUNNING = "desktop.main.queueRunning";
    QUEUE_STOPPED = "desktop.main.queueStopped";
    /// Over the window while files are dragged in.
    DROP_LINKS_HERE = "desktop.main.dropLinksHere";
    // Over an unfinished download's row: its links become that download's mirrors.
    DROP_AS_MIRRORS = "desktop.main.dropAsMirrors";
    NO_DOWNLOADS_HINT = "desktop.main.noDownloadsHint";
    NO_MATCH = "desktop.main.noMatch";
    NO_MATCH_HINT = "desktop.main.noMatchHint";

    // ── The find bar ─────────────────────────────────────────────────────────────────────────────────────────────
    FIND_FIELD = "desktop.main.findField";
    FIND_FIELD_HOVER = "desktop.main.findField.hover";
    SHOWN = "desktop.main.shown";
    DONE = "desktop.main.done";
    DONE_HOVER = "desktop.main.done.hover";

    // ── The footer ───────────────────────────────────────────────────────────────────────────────────────────────
    SEPARATOR = "desktop.main.separator";
    ACTIVE = "desktop.main.active";
    REMOVED = "desktop.main.removed";
    PUT_BACK = "desktop.main.putBack";
    UNDO_BUTTON = "desktop.main.undoButton";
    // The footer while the queue waits for a round of retries (§11.2, design/desktop/pelican-features main-retry).
    RETRY_NOW = "desktop.main.retryNow";
    RETRY_NOW_HOVER = "desktop.main.retryNow.hover";
    STOP_RETRYING = "desktop.main.stopRetrying";
    STOP_RETRYING_HOVER_ONE = "desktop.main.stopRetryingHoverOne";
    STOP_RETRYING_HOVER = "desktop.main.stopRetrying.hover";
    // The footer after Later in Software Update, until the app quits (§18, main-update).
    UPDATE_AVAILABLE = "desktop.main.updateAvailable";
    UPDATE_BUTTON = "desktop.main.updateButton";
    UPDATE_BUTTON_HOVER = "desktop.main.updateButton.hover";
    TRASH_KEPT_ONE = "desktop.main.trashKeptOne";
    TRASH_KEPT_MANY = "desktop.main.trashKeptMany";

    // ── Questions over the window ────────────────────────────────────────────────────────────────────────────────
    CANCEL = "desktop.main.cancel";
    OK = "desktop.main.ok";
    TRASH = "desktop.main.trash";
    RECYCLE_BIN = "desktop.main.recycleBin";
    DELETE_ONE = "desktop.main.deleteOne";
    DELETE_MANY = "desktop.main.deleteMany";
    DELETE_BODY_ONE = "desktop.main.deleteBodyOne";
    DELETE_BODY_MANY = "desktop.main.deleteBodyMany";
    DELETE_GONE_BODY = "desktop.main.deleteGoneBody";
    // The Delete alert's answers, one word each (his request, 2026-12-06); the hover text says what each does.
    REMOVE_FROM_LIST = "desktop.main.removeFromList";
    REMOVE_FROM_LIST_HOVER = "desktop.main.removeFromList.hover";
    REMOVE_FROM_LIST_HOVER_ONE = "desktop.main.removeFromListHoverOne";
    MOVE_TO_TRASH_TOO = "desktop.main.moveToTrashToo";
    MOVE_TO_TRASH_TOO_HOVER = "desktop.main.moveToTrashToo.hover";
    MOVE_TO_TRASH_TOO_HOVER_ONE = "desktop.main.moveToTrashTooHoverOne";
    DELETE_FOR_GOOD = "desktop.main.deleteForGood";
    DELETE_FOR_GOOD_HOVER = "desktop.main.deleteForGood.hover";
    DELETE_FOR_GOOD_HOVER_ONE = "desktop.main.deleteForGoodHoverOne";
    ERASED = "desktop.main.erased";
    ERASE_KEPT_ONE = "desktop.main.eraseKeptOne";
    ERASE_KEPT_MANY = "desktop.main.eraseKeptMany";
    CANCEL_HOVER = "desktop.main.cancel.hover";
    RESTART_ONE = "desktop.main.restartOne";
    RESTART_MANY = "desktop.main.restartMany";
    RESTART_BODY = "desktop.main.restartBody";
    RESTART_BUTTON = "desktop.main.restartButton";
    PAUSE_LOST_ONE = "desktop.main.pauseLostOne";
    PAUSE_LOST_NAMED = "desktop.main.pauseLostNamed";
    PAUSE_LOST_MANY = "desktop.main.pauseLostMany";
    PAUSE_LOST_BODY = "desktop.main.pauseLostBody";
    PAUSE_BUTTON = "desktop.main.pauseButton";
    QUIT_ASK = "desktop.main.quitAsk";
    QUIT_BODY = "desktop.main.quitBody";
    PAUSE_AND_QUIT = "desktop.main.pauseAndQuit";
    NOT_BUILT = "desktop.main.notBuilt";
    CRASHED = "desktop.main.crashed";
    CRASHED_BODY = "desktop.main.crashedBody";
    ANOTHER_COPY = "desktop.main.anotherCopy";
    /// A damaged list or settings set aside at the start (§10), said once.
    DAMAGED = "desktop.main.damaged";
    DAMAGED_LIST_KEPT = "desktop.main.damagedListKept";
    DAMAGED_LIST_EMPTY = "desktop.main.damagedListEmpty";
    DAMAGED_SETTINGS_KEPT = "desktop.main.damagedSettingsKept";
    DAMAGED_SETTINGS_EMPTY = "desktop.main.damagedSettingsEmpty";
    DAMAGED_WHERE = "desktop.main.damagedWhere";

    // The windows of later stages, named in their placeholder.
    WINDOW_ADD_LINKS = "desktop.main.windowAddLinks";
    WINDOW_BATCH = "desktop.main.windowBatch";
    WINDOW_IMPORT = "desktop.main.windowImport";
    WINDOW_EXPORT = "desktop.main.windowExport";
    WINDOW_ADD_MIRROR = "desktop.main.windowAddMirror";
    WINDOW_PROPERTIES = "desktop.main.windowProperties";
    WINDOW_DOWNLOAD = "desktop.main.windowDownload";
    WINDOW_RENAME = "desktop.main.windowRename";
    WINDOW_MOVE_TO = "desktop.main.windowMoveTo";
    WINDOW_NOTE = "desktop.main.windowNote";
    WINDOW_SETTINGS = "desktop.main.windowSettings";
    WINDOW_ABOUT = "desktop.main.windowAbout";
    WINDOW_OPEN_WITH = "desktop.main.windowOpenWith";
    WINDOW_HIDE = "desktop.main.windowHide";

    NOTE_HEADING = "desktop.main.noteHeading";
    NOTE_BODY = "desktop.main.noteBody";
    NOTE_FIELD = "desktop.main.noteField";
    NOTE_HINT = "desktop.main.noteHint";
    NOTE_FIELD_HOVER = "desktop.main.noteField.hover";
    SAVE = "desktop.main.save";
    RENAME_HEADING = "desktop.main.renameHeading";
    RENAME_BODY = "desktop.main.renameBody";
    RENAME_FIELD = "desktop.main.renameField";
    RENAME_FIELD_HOVER = "desktop.main.renameField.hover";
    RENAME_BUTTON = "desktop.main.renameButton";
    MOVE_TITLE = "desktop.main.moveTitle";
    MIRROR_HEADING = "desktop.main.mirrorHeading";
    MIRROR_BODY = "desktop.main.mirrorBody";
    MIRROR_FIELD = "desktop.main.mirrorField";
    MIRROR_FIELD_HOVER = "desktop.main.mirrorField.hover";
    MIRROR_ADD = "desktop.main.mirrorAdd";
    MIRRORS_ADDED_ONE = "desktop.main.mirrorsAddedOne";
    MIRRORS_ADDED = "desktop.main.mirrorsAdded";
    MIRRORS_ALREADY_ONE = "desktop.main.mirrorsAlreadyOne";
    MIRRORS_ALREADY = "desktop.main.mirrorsAlready";
    MIRRORS_NONE = "desktop.main.mirrorsNone";
    MIRRORS_NONE_BODY = "desktop.main.mirrorsNoneBody";
    CANT_RENAME = "desktop.main.cantRename";
    CANT_MOVE = "desktop.main.cantMove";

    ABOUT_NAME = "desktop.main.aboutName";
    ABOUT_VERSION = "desktop.main.aboutVersion";
    ABOUT_WHAT = "desktop.main.aboutWhat";
    ABOUT_BY = "desktop.main.aboutBy";
    ABOUT_LINK = "desktop.main.aboutLink";
    ABOUT_LINK_URL = "desktop.main.aboutLinkUrl";
    ABOUT_LINK_HOVER = "desktop.main.aboutLink.hover";
    ABOUT_OK_HOVER = "desktop.main.aboutOk.hover";
    CRASH_REPORT = "desktop.main.crashReport";
    COPY_REPORT = "desktop.main.copyReport";
    COPY_REPORT_HOVER = "desktop.main.copyReport.hover";
    SHOW_REPORT_HOVER = "desktop.main.showReport.hover";
    CRASH_OK_HOVER = "desktop.main.crashOk.hover";

    // The queue is done (§11.1).
    QUEUE_DONE = "desktop.main.queueDone";
    QUEUE_DONE_QUIT = "desktop.main.queueDoneQuit";
    QUEUE_DONE_SLEEP_MAC = "desktop.main.queueDoneSleepMac";
    QUEUE_DONE_SLEEP = "desktop.main.queueDoneSleep";
    QUEUE_DONE_SHUT_DOWN_MAC = "desktop.main.queueDoneShutDownMac";
    QUEUE_DONE_SHUT_DOWN = "desktop.main.queueDoneShutDown";
    QUEUE_DONE_SLEEP_WINDOWS = "desktop.main.queueDoneSleepWindows";
    QUEUE_DONE_SHUT_DOWN_WINDOWS = "desktop.main.queueDoneShutDownWindows";
    QUEUE_DONE_CANCEL_HOVER = "desktop.main.queueDoneCancel.hover";
    QUIT_NOW = "desktop.main.quitNow";
    QUIT_NOW_HOVER = "desktop.main.quitNow.hover";
    SLEEP_NOW = "desktop.main.sleepNow";
    SLEEP_NOW_HOVER = "desktop.main.sleepNow.hover";
    SHUT_DOWN_NOW = "desktop.main.shutDownNow";
    SHUT_DOWN_NOW_HOVER = "desktop.main.shutDownNow.hover";

    // A server that wants a login (§9.1): asked when a download meets one, kept until the app quits, never saved.
    SIGN_IN_HEADING = "desktop.main.signInHeading";
    SIGN_IN_BODY = "desktop.main.signInBody";
    SIGN_IN_BODY_MORE = "desktop.main.signInBodyMore";
    SIGN_IN_AGAIN = "desktop.main.signInAgain";
    USER_NAME_FIELD = "desktop.main.userNameField";
    USER_NAME_HOVER = "desktop.main.userName.hover";
    PASSWORD_FIELD = "desktop.main.passwordField";
    PASSWORD_HOVER = "desktop.main.password.hover";
    SIGN_IN = "desktop.main.signIn";
    SIGN_IN_HOVER = "desktop.main.signIn.hover";
}
