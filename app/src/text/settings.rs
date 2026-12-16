//! Settings' words (§ Settings, layout.md "Settings"), each control's hover text as the Mac and Linux apps have it.

crate::texts! {
    TITLE = "desktop.settings.title";
    SCHEDULER = "desktop.settings.scheduler";
    FAILED = "desktop.settings.failed";

    // The pages (design/desktop/pelican-features P1), in the order of their segmented row, each with its hover text.
    PAGE_GENERAL = "desktop.settings.pageGeneral";
    PAGE_GENERAL_HOVER = "desktop.settings.pageGeneral.hover";
    PAGE_DOWNLOADS = "desktop.settings.pageDownloads";
    PAGE_DOWNLOADS_HOVER = "desktop.settings.pageDownloads.hover";
    PAGE_CATEGORIES = "desktop.settings.pageCategories";
    PAGE_CATEGORIES_HOVER = "desktop.settings.pageCategories.hover";
    PAGE_CONNECTIONS = "desktop.settings.pageConnections";
    PAGE_CONNECTIONS_HOVER = "desktop.settings.pageConnections.hover";
    PAGE_QUEUE = "desktop.settings.pageQueue";
    PAGE_QUEUE_HOVER = "desktop.settings.pageQueue.hover";
    PAGE_STREAMS = "desktop.settings.pageStreams";
    PAGE_STREAMS_HOVER = "desktop.settings.pageStreams.hover";
    PAGE_BROWSER = "desktop.settings.pageBrowser";
    PAGE_BROWSER_HOVER = "desktop.settings.pageBrowser.hover";
    PAGE_TORRENTS = "desktop.settings.pageTorrents";
    PAGE_TORRENTS_HOVER = "desktop.settings.pageTorrents.hover";

    // Categories (gd3-features P8 to P11): the rest of its words are read by key in `windows/settings/categories.rs`.
    CATEGORIES_FOLDERS = "desktop.settings.categories.folders";

    // General (P2, P3).
    START = "desktop.settings.start";
    OPEN_AT_LOGIN = "desktop.settings.openAtLogin";
    #[cfg(target_os = "macos")]
    OPEN_AT_LOGIN_HOVER = "desktop.settings.openAtLogin.hover.mac";
    #[cfg(target_os = "windows")]
    OPEN_AT_LOGIN_HOVER = "desktop.settings.openAtLogin.hover.windows";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    OPEN_AT_LOGIN_HOVER = "desktop.settings.openAtLogin.hover.linux";
    OPEN_AT_LOGIN_TEST_COPY = "desktop.settings.openAtLoginTestCopy";
    OPEN_AT_LOGIN_FAILED = "desktop.settings.openAtLoginFailed";
    NOTIFICATIONS = "desktop.settings.notifications";
    CLIPBOARD = "desktop.settings.clipboard";
    #[cfg(target_os = "macos")]
    SPEED_PLACE = "desktop.settings.speedPlace.mac";
    #[cfg(target_os = "windows")]
    SPEED_PLACE = "desktop.settings.speedPlace.windows";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    SPEED_PLACE = "desktop.settings.speedPlace.linux";
    UPDATES = "desktop.settings.updates";
    CHECK_UPDATES = "desktop.settings.checkUpdates";
    CHECK_UPDATES_HOVER = "desktop.settings.checkUpdates.hover";
    CHECK_NOW = "desktop.settings.checkNow";
    CHECK_NOW_HOVER = "desktop.settings.checkNow.hover";
    CHECKING = "desktop.settings.checking";
    NOT_CHECKED = "desktop.settings.notChecked";
    CHECKED_TODAY = "desktop.settings.checkedToday";
    CHECKED_YESTERDAY = "desktop.settings.checkedYesterday";
    CHECKED_ON = "desktop.settings.checkedOn";
    UP_TO_DATE = "desktop.settings.upToDate";
    NEWER_AVAILABLE = "desktop.settings.newerAvailable";

    // Queue's failed downloads (P4).
    RETRY_FAILED = "desktop.settings.retryFailed";
    RETRY_FAILED_HOVER = "desktop.settings.retryFailed.hover";
    RETRY_UP_TO = "desktop.settings.retryUpTo";
    RETRY_UP_TO_HOVER = "desktop.settings.retryUpTo.hover";
    TIMES = "desktop.settings.times";
    RETRY_WAIT = "desktop.settings.retryWait";
    RETRY_WAIT_HOVER = "desktop.settings.retryWait.hover";
    RETRY_DIMMED = "desktop.settings.retryDimmed";
    MINUTE = "desktop.settings.minute";
    MINUTES = "desktop.settings.minutes";

    // Browser's Take over downloads group: the sites list (P5 of the five features), file types and browsers (P1–P3).
    TAKE_OVER_HEADING = "desktop.settings.takeOverHeading";
    TAKE_OVER = "desktop.settings.takeOver";
    TAKE_OVER_HOVER = "desktop.settings.takeOver.hover";
    ALL_EXCEPT = "desktop.settings.allExcept";
    ONLY_THESE = "desktop.settings.onlyThese";
    SITES = "desktop.settings.sites";
    NO_SITES_ALL = "desktop.settings.noSitesAll";
    NO_SITES_ONLY = "desktop.settings.noSitesOnly";
    ADD_SITE = "desktop.settings.addSite";
    ADD_SITE_HOVER = "desktop.settings.addSite.hover";
    REMOVE_SITE = "desktop.settings.removeSite";
    REMOVE_SITE_HOVER = "desktop.settings.removeSite.hover";
    SITE_FIELD = "desktop.settings.siteField";
    SITE_HOVER = "desktop.settings.site.hover";
    SITES_HELP = "desktop.settings.sitesHelp";
    NOT_A_SITE = "desktop.settings.notASite";
    FILE_TYPES = "desktop.settings.fileTypes";
    FILE_TYPES_HOVER = "desktop.settings.fileTypes.hover";
    ALL_TYPES_EXCEPT = "desktop.settings.allTypesExcept";
    ONLY_THESE_TYPES = "desktop.settings.onlyTheseTypes";
    NO_TYPES_ALL = "desktop.settings.noTypesAll";
    NO_TYPES_ONLY = "desktop.settings.noTypesOnly";
    ADD_TYPE = "desktop.settings.addType";
    ADD_TYPE_HOVER = "desktop.settings.addType.hover";
    REMOVE_TYPE = "desktop.settings.removeType";
    REMOVE_TYPE_HOVER = "desktop.settings.removeType.hover";
    TYPE_FIELD = "desktop.settings.typeField";
    TYPE_HOVER = "desktop.settings.type.hover";
    TYPES_HELP = "desktop.settings.typesHelp";
    NOT_A_TYPE = "desktop.settings.notAType";
    FROM_BROWSERS = "desktop.settings.fromBrowsers";
    BROWSERS_HELP = "desktop.settings.browsersHelp";
    NO_BROWSERS = "desktop.settings.noBrowsers";
    BROWSER_HOVER = "desktop.settings.browser.hover";

    SAVE_TO = "desktop.settings.saveTo";
    SAVE_TO_HOVER = "desktop.settings.saveTo.hover";
    CHOOSE = "desktop.settings.choose";
    CHOOSE_HOVER = "desktop.settings.choose.hover";
    USE_DOWNLOADS = "desktop.settings.useDownloads";
    USE_DOWNLOADS_HOVER = "desktop.settings.useDownloads.hover";
    WHEN_EXISTS = "desktop.settings.whenExists";
    WHEN_EXISTS_HOVER = "desktop.settings.whenExists.hover";
    EXISTS_ASK = "desktop.settings.existsAsk";
    EXISTS_KEEP_BOTH = "desktop.settings.existsKeepBoth";
    EXISTS_SKIP = "desktop.settings.existsSkip";
    EXISTS_REPLACE = "desktop.settings.existsReplace";
    NOTIFY = "desktop.settings.notify";
    NOTIFY_HOVER = "desktop.settings.notify.hover";
    SERVER_DATE = "desktop.settings.serverDate";
    SERVER_DATE_HOVER = "desktop.settings.serverDate.hover";
    CHECKSUM_FILES = "desktop.settings.checksumFiles";
    CHECKSUM_FILES_HOVER = "desktop.settings.checksumFiles.hover";
    WATCH_CLIPBOARD = "desktop.settings.watchClipboard";
    WATCH_CLIPBOARD_HOVER = "desktop.settings.watchClipboard.hover";
    SHOW_SPEED = "desktop.settings.showSpeed";
    #[cfg(target_os = "macos")]
    SHOW_SPEED_HOVER = "desktop.settings.showSpeed.hover.mac";
    #[cfg(target_os = "windows")]
    SHOW_SPEED_HOVER = "desktop.settings.showSpeed.hover.windows";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    SHOW_SPEED_HOVER = "desktop.settings.showSpeed.hover.linux";

    PER_DOWNLOAD = "desktop.settings.perDownload";
    PER_DOWNLOAD_HOVER = "desktop.settings.perDownload.hover";
    PER_SERVER = "desktop.settings.perServer";
    PER_SERVER_HOVER = "desktop.settings.perServer.hover";
    AT_ONCE = "desktop.settings.atOnce";
    AT_ONCE_HOVER = "desktop.settings.atOnce.hover";
    SPEED_LIMIT = "desktop.settings.speedLimit";
    LIMIT_TO = "desktop.settings.limitTo";
    LIMIT_TO_HOVER = "desktop.settings.limitTo.hover";
    LIMIT_FIELD = "desktop.settings.limitField";
    LIMIT_FIELD_HOVER = "desktop.settings.limitField.hover";
    LIMIT_UNIT = "desktop.settings.limitUnit";
    LIMIT_UNIT_HOVER = "desktop.settings.limitUnit.hover";
    KB = "desktop.settings.kb";
    MB = "desktop.settings.mb";
    RETRIES = "desktop.settings.retries";
    RETRIES_HOVER = "desktop.settings.retries.hover";
    SERVER_LIMITS = "desktop.settings.serverLimits";
    FORGET = "desktop.settings.forget";
    FORGET_HOVER = "desktop.settings.forget.hover";
    FORGET_WHY = "desktop.settings.forgetWhy";
    SECURE_DNS = "desktop.settings.secureDns";
    SECURE_DNS_HOVER = "desktop.settings.secureDns.hover";
    DNS_OFF = "desktop.settings.dnsOff";
    DNS_OFF_HOVER = "desktop.settings.dnsOff.hover";
    DNS_CLOUDFLARE = "desktop.settings.dnsCloudflare";
    DNS_GOOGLE = "desktop.settings.dnsGoogle";
    DNS_QUAD9 = "desktop.settings.dnsQuad9";
    DNS_PROVIDER_HOVER = "desktop.settings.dnsProvider.hover";
    DNS_CUSTOM = "desktop.settings.dnsCustom";
    DNS_CUSTOM_HOVER = "desktop.settings.dnsCustom.hover";
    DNS_ADDRESS = "desktop.settings.dnsAddress";
    DNS_ADDRESS_HINT = "desktop.settings.dnsAddressHint";
    DNS_ADDRESS_HOVER = "desktop.settings.dnsAddress.hover";
    DNS_CHECKING = "desktop.settings.dnsChecking";

    // aria2 compatibility on Connections (gd3-features P22 to P26).
    ARIA2_HEADING = "desktop.settings.aria2.heading";
    ARIA2_ACCEPT = "desktop.settings.aria2.accept";
    ARIA2_ACCEPT_HOVER = "desktop.settings.aria2.accept.hover";
    ARIA2_DIMMED = "desktop.settings.aria2.dimmed";
    ARIA2_PORT = "desktop.settings.aria2.port";
    ARIA2_PORT_HOVER = "desktop.settings.aria2.port.hover";
    ARIA2_PORT_IN_USE = "desktop.settings.aria2.portInUse";
    ARIA2_PORT_RANGE = "desktop.settings.aria2.portRange";
    ARIA2_PORT_FAILED = "desktop.settings.aria2.portFailed";
    ARIA2_ADDRESS = "desktop.settings.aria2.address";
    ARIA2_ADDRESS_HOVER = "desktop.settings.aria2.address.hover";
    ARIA2_COPY = "desktop.settings.aria2.copy";
    ARIA2_COPY_ADDRESS_HOVER = "desktop.settings.aria2.copyAddress.hover";
    ARIA2_TOKEN = "desktop.settings.aria2.token";
    ARIA2_TOKEN_HOVER = "desktop.settings.aria2.token.hover";
    ARIA2_COPY_TOKEN_HOVER = "desktop.settings.aria2.copyToken.hover";
    ARIA2_NEW_TOKEN = "desktop.settings.aria2.newToken";
    ARIA2_NEW_TOKEN_HOVER = "desktop.settings.aria2.newToken.hover";
    ARIA2_NOTE = "desktop.settings.aria2.note";
    ARIA2_NEW_TOKEN_TITLE = "desktop.settings.aria2.newToken.title";
    ARIA2_NEW_TOKEN_BODY = "desktop.settings.aria2.newToken.body";
    ARIA2_CANCEL = "desktop.settings.aria2.cancel";
    ARIA2_CANCEL_HOVER = "desktop.settings.aria2.cancel.hover";

    START_AT = "desktop.settings.startAt";
    START_HOVER = "desktop.settings.start.hover";
    STOP_AT = "desktop.settings.stopAt";
    STOP_HOVER = "desktop.settings.stop.hover";
    START_TIME = "desktop.settings.startTime";
    STOP_TIME = "desktop.settings.stopTime";
    TIME_HOVER = "desktop.settings.time.hover";
    ON = "desktop.settings.on";
    DAY_HOVER = "desktop.settings.day.hover";
    WHEN_DONE = "desktop.settings.whenDone";
    WHEN_DONE_HOVER = "desktop.settings.whenDone.hover";
    DONE_NOTHING = "desktop.settings.doneNothing";
    DONE_QUIT = "desktop.settings.doneQuit";
    DONE_SLEEP = "desktop.settings.doneSleep";
    DONE_SHUT_DOWN = "desktop.settings.doneShutDown";

    QUALITY = "desktop.settings.quality";
    QUALITY_HOVER = "desktop.settings.quality.hover";
    HIGHEST = "desktop.settings.highest";
    SOUND = "desktop.settings.sound";
    SOUND_HOVER = "desktop.settings.sound.hover";
    STREAMS_OWN = "desktop.settings.streamsOwn";
    SUBTITLES = "desktop.settings.subtitles";
    SUBTITLES_HOVER = "desktop.settings.subtitles.hover";
    SUBTITLES_NONE = "desktop.settings.subtitlesNone";
    SUBTITLES_ALL = "desktop.settings.subtitlesAll";

    EXTENSION = "desktop.settings.extension";
    SHOW_EXTENSION = "desktop.settings.showExtension";
    SHOW_EXTENSION_HOVER = "desktop.settings.showExtension.hover";
    EXTENSION_HELP = "desktop.settings.extensionHelp";
    EXTENSION_FAILED = "desktop.settings.extensionFailed";

    // Torrents (S25, S26; P21).
    AFTER_FINISH = "desktop.settings.afterFinish";
    AFTER_FINISH_HOVER = "desktop.settings.afterFinish.hover";
    AFTER_STOP = "desktop.settings.afterStop";
    AFTER_STOP_HOVER = "desktop.settings.afterStop.hover";
    AFTER_SHARE_RATIO = "desktop.settings.afterShareRatio";
    AFTER_SHARE_RATIO_HOVER = "desktop.settings.afterShareRatio.hover";
    AFTER_UNTIL_STOPPED = "desktop.settings.afterUntilStopped";
    AFTER_UNTIL_STOPPED_HOVER = "desktop.settings.afterUntilStopped.hover";
    UPLOAD_LIMIT = "desktop.settings.uploadLimit";
    UPLOAD_LIMIT_HOVER = "desktop.settings.uploadLimit.hover";
    UPLOAD_LIMIT_FIELD = "desktop.settings.uploadLimitField";
    UPLOAD_LIMIT_UNIT = "desktop.settings.uploadLimitUnit";
    UPLOAD_LIMIT_HELP = "desktop.settings.uploadLimitHelp";
    ARCHIVES = "desktop.settings.archives";
    UNPACK_ARCHIVES = "desktop.settings.unpackArchives";
    UNPACK_ARCHIVES_HOVER = "desktop.settings.unpackArchives.hover";
    THEN_ARCHIVE = "desktop.settings.thenArchive";
    THEN_ARCHIVE_HOVER = "desktop.settings.thenArchive.hover";
    THEN_ARCHIVE_DIMMED = "desktop.settings.thenArchiveDimmed";
    ARCHIVE_STAYS = "desktop.settings.archiveStays";
    ARCHIVE_STAYS_HOVER = "desktop.settings.archiveStays.hover";
    ARCHIVE_TRASH = "desktop.settings.archiveTrash";
    ARCHIVE_TRASH_HOVER = "desktop.settings.archiveTrash.hover";
}

/// The week's days, Monday first: short for the scheduler's buttons, full for their hover texts.
#[allow(non_snake_case)]
pub fn DAYS() -> [&'static str; 7] {
    [crate::text::interned("desktop.settings.day.mon"), crate::text::interned("desktop.settings.day.tue"), crate::text::interned("desktop.settings.day.wed"), crate::text::interned("desktop.settings.day.thu"), crate::text::interned("desktop.settings.day.fri"), crate::text::interned("desktop.settings.day.sat"), crate::text::interned("desktop.settings.day.sun")]
}

#[allow(non_snake_case)]
pub fn DAYS_FULL() -> [&'static str; 7] {
    [crate::text::interned("desktop.settings.day.mon.full"), crate::text::interned("desktop.settings.day.tue.full"), crate::text::interned("desktop.settings.day.wed.full"), crate::text::interned("desktop.settings.day.thu.full"), crate::text::interned("desktop.settings.day.fri.full"), crate::text::interned("desktop.settings.day.sat.full"), crate::text::interned("desktop.settings.day.sun.full")]
}
