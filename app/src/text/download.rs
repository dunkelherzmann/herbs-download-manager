//! The Download window's words (§6, layout.md "Download window"), and Add Mirror's (§7.1).

pub const BAR: &str = "Downloaded parts of the file";
pub const BAR_HOVER: &str = "The file's ranges: filled parts are downloaded, gaps are still to fetch";
pub const PAUSE: &str = "Pause";
pub const RESUME: &str = "Resume";
pub const PAUSE_HOVER: &str = "Pause: stop, keeping what's downloaded ({key})";
pub const RESUME_HOVER: &str = "Resume: continue ({key})";
pub const FINISHED_WHY: &str = "The download is finished";
pub const CLOSE: &str = "Close";
pub const CLOSE_HOVER: &str = "Close this window; the download keeps going";
pub const LEFT: &str = "{time} left";
pub const SEPARATOR: &str = " · ";

pub const INFO: &str = "Info";
pub const CONNECTIONS: &str = "Connections";
pub const MIRRORS: &str = "Mirrors";
pub const OPTIONS: &str = "Options";
pub const INFO_HOVER: &str = "The download's link, folder, size and dates";
pub const CONNECTIONS_HOVER: &str = "Each connection: its source, range, bytes and speed";
pub const MIRRORS_HOVER: &str = "The servers this file comes from";
pub const OPTIONS_HOVER: &str = "Connections, speed limit and checksum for this download";

// Info.
pub const LINK: &str = "Link:";
pub const FOLDER: &str = "Folder:";
pub const SIZE: &str = "Size:";
pub const RESUMABLE: &str = "Resumable:";
pub const ADDED: &str = "Date Added:";
pub const FINISHED: &str = "Date Finished:";
pub const CHECKSUM: &str = "Checksum:";
pub const SIZE_BYTES: &str = "{size} ({bytes} bytes)";
pub const UNKNOWN: &str = "Unknown";
pub const YES: &str = "Yes";
pub const NO_RESUME: &str = "No: pausing starts it over";
pub const NOT_YET: &str = "Not yet";
pub const NO_CHECKSUM: &str = "None";
pub const CHECKSUM_SET: &str = "{kind} set: checked once every byte is in";

// Connections.
pub const SOURCE: &str = "Source";
pub const RANGE: &str = "Range";
pub const DOWNLOADED: &str = "Downloaded";
pub const SPEED: &str = "Speed";
pub const STATE: &str = "State";
pub const ADD_CONNECTION: &str = "Add a connection now";
pub const REMOVE_CONNECTION: &str = "Remove a connection now";
pub const AT_MOST: &str = "It has the most connections, 32";
pub const AT_LEAST: &str = "It has one connection, the fewest";
pub const IN_USE: &str = "{n} of {total} connections in use";
pub const NO_CONNECTIONS: &str = "No connections while it isn't downloading";

// Mirrors.
pub const ADDRESS: &str = "Address";
pub const SERVED: &str = "Served";
pub const ADD_MIRROR: &str = "Add Mirror…";
pub const ADD_MIRROR_HOVER: &str = "Add Mirror: another server with the same file ({key})";
pub const COPY_LINK: &str = "Copy Link";
pub const COPY_LINK_HOVER: &str = "Copy the selected source's address ({key})";
pub const MAKE_MAIN: &str = "Make Main Link";
pub const MAKE_MAIN_HOVER: &str = "Make Main Link: the selected mirror becomes the download's link, and the link becomes a mirror. What was downloaded is kept";
pub const REMOVE: &str = "Remove";
pub const REMOVE_HOVER: &str = "Remove the selected mirror; the original link can only be turned off";
pub const NONE_SELECTED: &str = "No source is selected";
pub const IS_MAIN: &str = "the selected source is already the main link";
pub const DIMMED: &str = "{hover}. Dimmed: {why}";
pub const SOURCE_ON_HOVER: &str = "Turn this source off; its connections move to the others";
pub const SOURCE_OFF_HOVER: &str = "Turn this source on";
pub const MAIN_LINK: &str = " (main link)";
pub const SOURCE_ON: &str = "Use {url}";

// Options.
pub const CONNECTIONS_LABEL: &str = "Connections:";
pub const CONNECTIONS_FIELD_HOVER: &str = "Connections for this download (1–32), applied at once";
pub const SPEED_LIMIT: &str = "Speed limit:";
pub const LIMIT_TO: &str = "Limit to";
pub const LIMIT_TO_HOVER: &str = "Limit the download speed of this download";
pub const LIMIT_FIELD: &str = "Speed limit";
pub const LIMIT_FIELD_HOVER: &str = "The most this download may download each second";
pub const LIMIT_UNIT: &str = "Speed limit unit";
pub const LIMIT_UNIT_HOVER: &str = "Kilobytes or megabytes a second";
pub const KB: &str = "KB/s";
pub const MB: &str = "MB/s";
pub const CHECKSUM_KIND: &str = "Checksum kind";
pub const CHECKSUM_KIND_HOVER: &str = "The kind of checksum: MD5, SHA-1, SHA-256 or SHA-512";
pub const CHECKSUM_VALUE: &str = "Checksum value";
pub const CHECKSUM_VALUE_HINT: &str = "Paste the expected value";
pub const CHECKSUM_VALUE_HOVER: &str = "The value the site publishes for this file; it's checked once every byte is in";
pub const CHECKSUM_NOTE: &str = "Checked once every byte is in, before the file gets its name";

// Add Mirror (§7.1 M2, M3).
pub const ADD_MIRROR_TITLE: &str = "Add Mirror";
pub const ADD_MIRROR_BODY: &str = "Other servers with the same file, one address per line. A running download starts using them at once.";
pub const ADD_MIRROR_FIELD: &str = "Mirror addresses";
pub const ADD: &str = "Add";
pub const CANCEL: &str = "Cancel";
pub const MIRRORS_ADDED_ONE: &str = "Added 1 mirror to “{name}”";
pub const MIRRORS_ADDED: &str = "Added {n} mirrors to “{name}”";
pub const MIRRORS_KNOWN_ONE: &str = "“{name}” already uses that link";
pub const MIRRORS_KNOWN: &str = "“{name}” already uses those links";
