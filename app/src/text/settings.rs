//! Settings' words (§ Settings, layout.md "Settings"), each control's hover text as the Mac and Linux apps have it.

pub const TITLE: &str = "Settings";
pub const SCHEDULER: &str = "SCHEDULER";
pub const FAILED: &str = "FAILED DOWNLOADS";

// The pages (design/desktop/pelican-features P1), in the order of their segmented row, each with its hover text.
pub const PAGE_GENERAL: &str = "General";
pub const PAGE_GENERAL_HOVER: &str = "Opening at login, notifications, the clipboard and updates";
pub const PAGE_DOWNLOADS: &str = "Downloads";
pub const PAGE_DOWNLOADS_HOVER: &str = "Where downloads are saved, a file that exists, the server's date and checksum files";
pub const PAGE_CONNECTIONS: &str = "Connections";
pub const PAGE_CONNECTIONS_HOVER: &str = "Connections per download and per server, the speed limit, retries and server limits";
pub const PAGE_QUEUE: &str = "Queue";
pub const PAGE_QUEUE_HOVER: &str = "Simultaneous downloads, the scheduler and failed downloads";
pub const PAGE_STREAMS: &str = "Streamed Video";
pub const PAGE_STREAMS_HOVER: &str = "A streamed video's quality, audio language and subtitles";
pub const PAGE_BROWSER: &str = "Browser";
pub const PAGE_BROWSER_HOVER: &str = "Which sites' downloads are taken over, and the browser extension";

// General (P2, P3).
pub const START: &str = "Start:";
pub const OPEN_AT_LOGIN: &str = "Open at login";
#[cfg(target_os = "macos")]
pub const OPEN_AT_LOGIN_HOVER: &str = "Opens Herb's DM in the background when you log in, with its icon in the Dock";
#[cfg(target_os = "windows")]
pub const OPEN_AT_LOGIN_HOVER: &str = "Opens Herb's DM in the background when you log in, with its icon in the notification area";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub const OPEN_AT_LOGIN_HOVER: &str = "Opens Herb's DM in the background when you log in, with its icon in the status area, or minimized where the desktop shows no status icons";
pub const OPEN_AT_LOGIN_TEST_COPY: &str = "Opens Herb's DM in the background when you log in. Dimmed: a test copy can't open at login";
pub const OPEN_AT_LOGIN_FAILED: &str = "Open at login couldn't be changed";
pub const NOTIFICATIONS: &str = "Notifications:";
pub const CLIPBOARD: &str = "Clipboard:";
pub const UPDATES: &str = "Updates:";
pub const CHECK_UPDATES: &str = "Check for updates";
pub const CHECK_UPDATES_HOVER: &str = "Asks GitHub once a day whether a newer version is available; nothing else is sent";
pub const CHECK_NOW: &str = "Check Now";
pub const CHECK_NOW_HOVER: &str = "Check Now: ask GitHub at once whether a newer version is available";
pub const CHECKING: &str = "Checking…";
pub const NOT_CHECKED: &str = "Not checked yet";
pub const CHECKED_TODAY: &str = "Last checked today at {time}";
pub const CHECKED_YESTERDAY: &str = "Last checked yesterday at {time}";
pub const CHECKED_ON: &str = "Last checked on {date} at {time}";
pub const UP_TO_DATE: &str = "up to date ({version})";
pub const NEWER_AVAILABLE: &str = "{version} is available";

// Queue's failed downloads (P4).
pub const RETRY_FAILED: &str = "Retry failed downloads";
pub const RETRY_FAILED_HOVER: &str = "Retry failed downloads: when the queue is done, downloads that failed for a reason that may pass (the network, a busy server) go back in it, up to the number of times set below";
pub const RETRY_UP_TO: &str = "Retry up to:";
pub const RETRY_UP_TO_HOVER: &str = "Retry up to: how many times failed downloads go back in the queue (1–10)";
pub const TIMES: &str = "times";
pub const RETRY_WAIT: &str = "Wait between retries:";
pub const RETRY_WAIT_HOVER: &str = "Wait between retries: how long after the queue is done the failed downloads go back in it";
pub const RETRY_DIMMED: &str = "Dimmed: turn on Retry failed downloads first";
pub const MINUTE: &str = "1 minute";
pub const MINUTES: &str = "{n} minutes";

// Browser's sites list (P5).
pub const TAKE_OVER: &str = "Take over downloads from:";
pub const TAKE_OVER_HOVER: &str = "Take over downloads from: All sites except these sends the browser's downloads to Herb's DM from every site but the listed ones; Only these sites, from the listed ones only";
pub const ALL_EXCEPT: &str = "All sites except these";
pub const ONLY_THESE: &str = "Only these sites";
pub const SITES: &str = "Sites";
pub const NO_SITES_ALL: &str = "No sites yet: every site's downloads are taken over";
pub const NO_SITES_ONLY: &str = "No sites yet: no site's downloads are taken over";
pub const ADD_SITE: &str = "Add a site";
pub const ADD_SITE_HOVER: &str = "Add a site: example.com also covers its subdomains";
pub const REMOVE_SITE: &str = "Remove the selected site";
pub const REMOVE_SITE_HOVER: &str = "Remove the selected site. Dimmed: select a site first";
pub const SITE_FIELD: &str = "Site";
pub const SITE_HOVER: &str = "Double-click a site to edit it";
pub const SITES_HELP: &str = "example.com covers its subdomains; www. is ignored";
pub const NOT_A_SITE: &str = "Not a site: type a name like example.com";

pub const SAVE_TO: &str = "Save downloads to:";
pub const SAVE_TO_HOVER: &str = "The folder new downloads are saved to";
pub const CHOOSE: &str = "Choose…";
pub const CHOOSE_HOVER: &str = "Choose the folder new downloads are saved to";
pub const USE_DOWNLOADS: &str = "Use Downloads";
pub const USE_DOWNLOADS_HOVER: &str = "Save new downloads to your Downloads folder";
pub const WHEN_EXISTS: &str = "When a file exists:";
pub const WHEN_EXISTS_HOVER: &str = "What happens when a different file already has a new download's name";
pub const EXISTS_ASK: &str = "Ask";
pub const EXISTS_KEEP_BOTH: &str = "Keep both";
pub const EXISTS_SKIP: &str = "Skip the new link";
pub const EXISTS_REPLACE: &str = "Replace the existing file";
pub const NOTIFY: &str = "Show a notification when a download finishes";
pub const NOTIFY_HOVER: &str = "Show a notification each time a download finishes or fails";
pub const SERVER_DATE: &str = "Keep the server's date for finished files";
pub const SERVER_DATE_HOVER: &str = "A finished file gets the date the server gives it (Last-Modified) instead of the time it finished downloading";
pub const CHECKSUM_FILES: &str = "Look for checksum files next to the link";
pub const CHECKSUM_FILES_HOVER: &str = "With no checksum set, check the file with the site's file.sha256 (or .sha512, .sha1, .md5)";
pub const WATCH_CLIPBOARD: &str = "Monitor the clipboard for links";
pub const WATCH_CLIPBOARD_HOVER: &str = "Monitor the clipboard: links copied in other apps open Add Links (what was copied before this was on is left alone)";

pub const PER_DOWNLOAD: &str = "Connections per download:";
pub const PER_DOWNLOAD_HOVER: &str = "Connections a new download uses at most (1–32); New Download can choose another number";
pub const PER_SERVER: &str = "Connections per server:";
pub const PER_SERVER_HOVER: &str = "Connections a download opens to any one server (1–32), from its next start";
pub const AT_ONCE: &str = "Simultaneous downloads:";
pub const AT_ONCE_HOVER: &str = "Downloads the queue runs at the same time (1–10)";
pub const SPEED_LIMIT: &str = "Speed limit:";
pub const LIMIT_TO: &str = "Limit to";
pub const LIMIT_TO_HOVER: &str = "Limit the speed of all downloads together";
pub const LIMIT_FIELD: &str = "Speed limit";
pub const LIMIT_FIELD_HOVER: &str = "The most all downloads together may download each second";
pub const LIMIT_UNIT: &str = "Speed limit unit";
pub const LIMIT_UNIT_HOVER: &str = "Kilobytes or megabytes a second";
pub const KB: &str = "KB/s";
pub const MB: &str = "MB/s";
pub const RETRIES: &str = "Retries per source:";
pub const RETRIES_HOVER: &str = "Times a link or mirror is tried again after failing before it counts as failed (0–20)";
pub const SERVER_LIMITS: &str = "Server limits:";
pub const FORGET: &str = "Forget";
pub const FORGET_HOVER: &str = "Forget every server's remembered limit; downloads learn them again";
pub const FORGET_WHY: &str = "No server limits connections";

pub const START_AT: &str = "Start the queue at";
pub const START_HOVER: &str = "Start the queue at this time on the days chosen below";
pub const STOP_AT: &str = "Stop the queue at";
pub const STOP_HOVER: &str = "Stop the queue at this time; downloads still running pause and wait in the queue for the next start. A time before the start time is the next morning's";
pub const START_TIME: &str = "Start time";
pub const STOP_TIME: &str = "Stop time";
pub const TIME_HOVER: &str = "Hours and minutes, as 07:30";
pub const ON: &str = "On:";
pub const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
pub const DAYS_FULL: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
pub const DAY_HOVER: &str = "Start the queue on {day}s";
pub const WHEN_DONE: &str = "When the queue is done:";
pub const WHEN_DONE_HOVER: &str = "Once the running queue has nothing left to download: quit the app, or put the computer to sleep or shut it down, after a minute's countdown you can cancel";
pub const DONE_NOTHING: &str = "Do nothing";
pub const DONE_QUIT: &str = "Quit";
pub const DONE_SLEEP: &str = "Sleep";
pub const DONE_SHUT_DOWN: &str = "Shut down";

pub const QUALITY: &str = "Video stream quality:";
pub const QUALITY_HOVER: &str = "The quality a streamed video is downloaded in: the best one up to this size, or the smallest when every one is bigger";
pub const HIGHEST: &str = "Highest";
pub const SOUND: &str = "Audio language:";
pub const SOUND_HOVER: &str = "For a stream with audio in several languages: the one to download. When the stream doesn't have it, its own audio is taken";
pub const STREAMS_OWN: &str = "The stream's own";
pub const SUBTITLES: &str = "Subtitles:";
pub const SUBTITLES_HOVER: &str = "Subtitles a streamed video's file keeps, as tracks a player can turn on: none, every language the stream has, or one language";
pub const SUBTITLES_NONE: &str = "None";
pub const SUBTITLES_ALL: &str = "All";

pub const EXTENSION: &str = "Browser extension:";
pub const SHOW_EXTENSION: &str = "Show Extension Folder";
pub const SHOW_EXTENSION_HOVER: &str = "Show the extension that hands Chrome's, Edge's, Brave's, Vivaldi's and Firefox's downloads to the app";
pub const EXTENSION_HELP: &str = "Chrome, Edge, Brave and Vivaldi load it unpacked;\nFirefox as a temporary add-on.";
pub const EXTENSION_FAILED: &str = "The extension can't be written to the app's folder";
