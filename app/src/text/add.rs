//! The words of the three ways to add (design/desktop/layout.md: New Download, Add Links, Batch Download), Import and
//! Export Links, and the question about a name in use (§5.6).

// ── Shared by the add windows ─────────────────────────────────────────────────────────────────────────────────
pub const CANCEL: &str = "Cancel";
pub const CANCEL_HOVER: &str = "Close without adding anything (Esc)";
pub const ADD: &str = "Add";
pub const DOWNLOAD: &str = "Download";
pub const ADD_IT_HOVER: &str = "Add: put it in the queue without starting it";
pub const DOWNLOAD_IT_HOVER: &str = "Download: start it now (Return)";
pub const ADD_THEM_HOVER: &str = "Add: put them in the queue without starting them";
pub const DOWNLOAD_THEM_HOVER: &str = "Download: start them now (Return)";
pub const SAVE_TO: &str = "Save to:";
pub const CHOOSE: &str = "Choose…";
pub const FOLDER_IT_HOVER: &str = "The folder the file is saved to; Choose… picks another";
pub const CHOOSE_IT_HOVER: &str = "Choose the folder the file is saved to";
pub const FOLDER_THEM_HOVER: &str = "The folder the files are saved to; Choose… picks another";
pub const CHOOSE_THEM_HOVER: &str = "Choose the folder the files are saved to";
pub const CHOOSE_TITLE: &str = "Save to";

// ── New Download ──────────────────────────────────────────────────────────────────────────────────────────────
pub const NEW_DOWNLOAD: &str = "New Download";
pub const LINK: &str = "Link:";
pub const LINK_HOVER: &str = "Link: the address of the file to download";
pub const LINK_HINT: &str = "https://example.com/file.zip";
pub const MIRRORS: &str = "Mirrors:";
pub const MIRRORS_HOVER: &str = "Mirrors: other servers with the same file, one address per line (optional)";
pub const MIRRORS_HINT: &str = "one address per line (optional)";
pub const NAME: &str = "Name:";
pub const NAME_HOVER: &str = "Name: the file name to save as";
pub const NAME_HINT: &str = "From the server";
pub const CONNECTIONS: &str = "Connections:";
pub const CONNECTIONS_HOVER: &str = "Connections: how many parts of the file download at once (1–32)";
pub const SIZE: &str = "Size:";
pub const STREAM: &str = "Stream:";
pub const SOUND_ONLY: &str = "Audio only";
pub const SOUND_ONLY_HOVER: &str = "For a streamed video: save just its audio (.m4a, or .mp3), as the site sends it";
pub const CHECKING: &str = "Checking…";
pub const A_PAGE: &str = "A web page: Download lists the files and media on it";
pub const RESUMABLE: &str = "{size}, resumable";
pub const NOT_RESUMABLE: &str = "{size}, can't resume";
pub const SIZE_UNKNOWN: &str = "size unknown, can't resume";
pub const WITH_PROBLEM: &str = "{text} — {problem}";
pub const DOWNLOADED_ALREADY: &str = "{text} · {got} downloaded already";
pub const ALL_DOWNLOADED_ALREADY: &str = "{text} · the whole file is already in the folder";
pub const ENTER_A_LINK: &str = "Enter a web link (http, https or ftp)";

// ── Add Links ─────────────────────────────────────────────────────────────────────────────────────────────────
pub const ADD_ONE_LINK: &str = "Add 1 Link";
pub const ADD_LINKS: &str = "Add {n} Links";
pub const FILTER_HINT: &str = "Filter";
pub const FILTER_HOVER: &str = "Filter: show links whose name or address contains the text";
pub const CHECK_ALL: &str = "Check All";
pub const CHECK_ALL_HOVER: &str = "Tick every link shown";
pub const UNCHECK_ALL: &str = "Uncheck All";
pub const UNCHECK_ALL_HOVER: &str = "Untick every link shown";
pub const COLUMN_NAME: &str = "Name";
pub const COLUMN_SIZE: &str = "Size";
pub const COLUMN_FOLDER: &str = "Folder";
pub const COLUMN_LINK: &str = "Link";
pub const SORT_HOVER: &str = "Sort by {column}; click again for the reverse order";
pub const TICK_HOVER: &str = "Download this link";
pub const TICK_NAME: &str = "Download {name}";
pub const AS_MIRRORS: &str = "Treat as mirrors of one file";
pub const AS_MIRRORS_HOVER: &str = "Combine the checked links into one download that uses each of them as a source";
pub const SOUND_OF_STREAMS: &str = "Audio only, for streamed videos";
pub const SOUND_OF_STREAMS_HOVER: &str = "Save just the audio of each checked stream (.m4a, or .mp3), as the site sends it";
pub const SUMMARY_HOVER: &str = "Links to the same file (same name and size) are added as one download and its mirrors";
pub const ONE_FROM_SOURCES: &str = "1 download from {n} sources";
pub const ONE_CHECKED: &str = "1 link checked";
pub const NONE_CHECKED: &str = "No links checked";
pub const CHECKED: &str = "{n} links checked";
pub const CHECKED_OF: &str = "{n} of {m} links checked";
pub const WITH_MIRRORS_ONE: &str = "1 download with mirrors";
pub const WITH_MIRRORS: &str = "{files} downloads with mirrors";
pub const OFFLINE: &str = "; {k} offline";
pub const UNKNOWN_SIZE: &str = "Unknown";
pub const SCANNING: &str = "Scanning page…";
pub const NOTHING_ON_PAGE: &str = "Web page: no files found";
pub const PAGE_ERROR: &str = "Web page: {error}";
pub const FOUND_SIZE: &str = "{size}, {kind}";
pub const YOUTUBE_VIDEO: &str = "YouTube video";
pub const LOOKING_AT_VIDEO: &str = "Looking at the video…";
pub const DROP_LINKS: &str = "Drop links to add them";

// ── Batch Download ────────────────────────────────────────────────────────────────────────────────────────────
pub const BATCH: &str = "Batch Download";
pub const BATCH_HINT: &str = "https://example.com/img^(###1-100).jpg";
pub const BATCH_NAME: &str = "Batch link";
pub const BATCH_HOVER: &str = "Batch link: a link with a range placeholder";
pub const BATCH_HELP: &str = "Put a range where the number or letters change: ^(###1-100) pads to 3 digits, ^(0-ffH) counts in \
                              hexadecimal, ^(a-z) or ^(AA-BZ) in letters. Separate several ranges with commas.";
pub const BATCH_ONE: &str = "1 link";
pub const BATCH_MANY: &str = "{n} links";
/// Between the first link and the last.
pub const BATCH_BETWEEN: &str = "…";
pub const CONTINUE: &str = "Continue…";
pub const CONTINUE_HOVER: &str = "Show the links in the Add Links window";

// ── Import, Export, the clipboard and drops ───────────────────────────────────────────────────────────────────
pub const IMPORT_TITLE: &str = "Import Links";
pub const IMPORT_FILES: &str = "Files with links: plain text with or without an extension, Markdown, rich text, HTML…";
pub const NO_LINKS_IN: &str = "“{name}” has no links.";
pub const NO_LINKS_IN_THESE: &str = "These files have no links.";
pub const NO_LINKS_IN_BODY: &str = "Import Links reads text files (with or without an extension), Markdown, rich text and \
                                    HTML, and finds the web addresses (http, https or ftp) in them.";
pub const EXPORT_TITLE: &str = "Export Links";
pub const EXPORT_NAME: &str = "Herb's DM links {date}.txt";
pub const NOT_SAVED: &str = "The links couldn't be saved.";
pub const CLIPBOARD_NO_LINKS: &str = "The clipboard has no links.";
pub const CLIPBOARD_NO_LINKS_BODY: &str = "Copy one or more web addresses (http, https or ftp), then try again.";
pub const DROP_NO_LINKS: &str = "No links found in what was dropped";
pub const DROP_TEXT_NO_LINKS_BODY: &str = "Drag one or more web addresses (http, https or ftp), or text that contains them, then try again.";
pub const NO_LINKS: &str = "No links found";

// ── A name in use (§5.6) ──────────────────────────────────────────────────────────────────────────────────────
pub const SKIP: &str = "Skip";
pub const SKIP_HOVER: &str = "Leave the new link out";
pub const REPLACE: &str = "Replace";
pub const REPLACE_HOVER: &str = "Put the new one in place of the one there, which goes to the {trash}";
pub const KEEP_BOTH: &str = "Keep Both";
pub const KEEP_BOTH_HOVER: &str = "Add the new one under another name (Return)";
pub const SAME_FOR_REST: &str = "Do the same for the rest";
