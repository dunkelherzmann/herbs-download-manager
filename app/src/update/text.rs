//! Software Update's words (Part II §18; design/desktop/pelican-features/update-*.png), each control's hover text.

pub const TITLE: &str = "Software Update";

// A newer version (update-available, update-flatpak).
pub const AVAILABLE: &str = "Herb\u{2019}s DM {version} is available";
pub const YOU_HAVE: &str = "You have {version}.";
pub const YOU_HAVE_FLATPAK: &str = "You have {version}. Download saves the checked .flatpak to Downloads.";
pub const WHATS_NEW: &str = "WHAT\u{2019}S NEW";
pub const NO_NOTES: &str = "The release page tells what\u{2019}s new.";
pub const SKIP: &str = "Skip This Version";
pub const SKIP_HOVER: &str = "Skip This Version: don\u{2019}t tell me about {version} again; a later version is still offered";
pub const LATER: &str = "Later";
pub const LATER_HOVER: &str = "Later: close; the footer keeps a reminder until Herb\u{2019}s DM quits";
pub const UPDATE: &str = "Update";
pub const UPDATE_HOVER: &str = "Update: download {version} from GitHub, check it against the SHA-256 GitHub publishes, replace this copy and restart (Return)";
pub const DOWNLOAD: &str = "Download";
pub const DOWNLOAD_HOVER: &str = "Download: save the checked .flatpak of {version} to Downloads and show it (Return)";

// Downloads running (update-pause).
pub const PAUSE_ASK: &str = "Downloads are running. Pause them and update?";
pub const PAUSE_BODY: &str = "They go on after Herb\u{2019}s DM restarts.";
pub const CANCEL: &str = "Cancel";
pub const PAUSE_CANCEL_HOVER: &str = "Cancel: don\u{2019}t update now; the downloads go on (Return)";
/// "{downloads}" in its hover: one running download, or several.
pub const ONE_RUNNING: &str = "running download";
pub const SOME_RUNNING: &str = "{count} running downloads";
pub const PAUSE_AND_UPDATE: &str = "Pause and Update";
pub const PAUSE_AND_UPDATE_HOVER: &str = "Pause and Update: pause the {downloads}, update and restart; they go on after it";

// Updating (update-progress).
pub const UPDATING: &str = "Updating Herb\u{2019}s DM to {version}";
pub const DOWNLOADING_TO: &str = "Downloading Herb\u{2019}s DM {version}";
pub const SIZE_OF: &str = "{done} of {total}";
pub const STEP_DOWNLOADING: &str = "Downloading";
pub const STEP_CHECKING: &str = "Checking SHA-256";
pub const STEP_REPLACING: &str = "Replacing";
pub const STEP_RESTARTING: &str = "Restarting";
pub const CANCEL_HOVER: &str = "Cancel: stop updating; this copy stays as it is (Esc)";

// Nothing newer (update-none).
pub const NEWEST: &str = "Herb\u{2019}s DM {version} is the newest version";
pub const CHECKED_NOW: &str = "Checked just now on GitHub.";
pub const OK: &str = "OK";
pub const OK_HOVER: &str = "OK: close this window (Return)";
pub const CHECKING: &str = "Checking GitHub for a newer version\u{2026}";

// Alerts.
pub const NOT_CHECKED: &str = "The update couldn\u{2019}t be checked";
pub const MISMATCH: &str = "The downloaded file\u{2019}s SHA-256 doesn\u{2019}t match the one GitHub publishes, so it was thrown away and this copy is unchanged.";
pub const DISAGREE: &str = "GitHub\u{2019}s SHA-256 for {file} and the one in the release\u{2019}s SHA256SUMS.txt disagree, so nothing was downloaded and this copy is unchanged.";
pub const NO_CHECKSUM: &str = "GitHub publishes no SHA-256 for {file}, so it wasn\u{2019}t used and this copy is unchanged.";
pub const NO_FILE: &str = "The release has no {file} for this copy, so nothing was downloaded and this copy is unchanged.";
pub const NOT_DOWNLOADED: &str = "The update couldn\u{2019}t be downloaded";
pub const UNCHANGED: &str = "{error}. This copy is unchanged.";
pub const NOT_REPLACED: &str = "Herb\u{2019}s DM couldn\u{2019}t replace itself";
pub const NOT_RESTARTED: &str = "Herb\u{2019}s DM is updated but couldn\u{2019}t open itself again";
pub const OPEN_AGAIN: &str = "{error}. Quit Herb\u{2019}s DM and open it to use the new version.";
pub const CANT_CHECK: &str = "Herb\u{2019}s DM couldn\u{2019}t check for updates";
pub const SHOW_PAGE: &str = "Show Release Page";
pub const SHOW_PAGE_HOVER: &str = "Show Release Page: open the {version} page on GitHub in the browser";
pub const ALERT_OK_HOVER: &str = "OK: close this alert (Return)";

// Checked, but this copy can't replace itself (update-cant-replace).
pub const DOWNLOADED: &str = "Herb\u{2019}s DM {version} was downloaded and checked";
pub const OPEN_FROM_DOWNLOADS: &str = "Open it from Downloads to install it over this copy.";
pub const MOVE_TO_APPLICATIONS: &str = "Move the checked {version} from Downloads to Applications, in place of this copy, and open it.";
pub const PUT_IN_PLACE: &str = "Put the checked {version} from Downloads in place of this copy, and open it.";
pub const RUN_INSTALLER: &str = "Open the checked {version} installer from Downloads to install it, then use the installed copy in place of this one.";
pub const SHOW_HOVER: &str = "{button}: show the checked {version} in Downloads (Return)";
pub const DONE_OK_HOVER: &str = "OK: close this alert; the checked file stays in Downloads";

// What went wrong, in the alerts' bodies.
pub const NO_ANSWER: &str = "GitHub didn\u{2019}t answer";
pub const CANT_REACH: &str = "GitHub can\u{2019}t be reached ({error})";
pub const GITHUB_REFUSED: &str = "GitHub answered {status}";
pub const NOT_SAME_APP: &str = "The downloaded app isn\u{2019}t Herb\u{2019}s DM";
pub const BAD_SIGNATURE: &str = "The downloaded app\u{2019}s signature isn\u{2019}t whole";
pub const BAD_ARCHIVE: &str = "The downloaded archive can\u{2019}t be opened";
pub const SELF_CHECK_FAILED: &str = "The downloaded program didn\u{2019}t start (exit code {code})";
pub const SELF_CHECK_HUNG: &str = "The downloaded program didn\u{2019}t answer its self-check";
pub const NOT_IN_ARCHIVE: &str = "The downloaded archive has no {file}";
