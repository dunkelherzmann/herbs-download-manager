//! Software Update's words (Part II §18; design/desktop/pelican-features/update-*.png), each control's hover text.

crate::texts! {
    TITLE = "desktop.update.title";

    // A newer version (update-available, update-flatpak).
    AVAILABLE = "desktop.update.available";
    YOU_HAVE = "desktop.update.youHave";
    YOU_HAVE_FLATPAK = "desktop.update.youHaveFlatpak";
    WHATS_NEW = "desktop.update.whatsNew";
    NO_NOTES = "desktop.update.noNotes";
    SKIP = "desktop.update.skip";
    SKIP_HOVER = "desktop.update.skip.hover";
    LATER = "desktop.update.later";
    LATER_HOVER = "desktop.update.later.hover";
    UPDATE = "desktop.update.update";
    UPDATE_HOVER = "desktop.update.update.hover";
    DOWNLOAD = "desktop.update.download";
    DOWNLOAD_HOVER = "desktop.update.download.hover";

    // Downloads running (update-pause).
    PAUSE_ASK = "desktop.update.pauseAsk";
    PAUSE_BODY = "desktop.update.pauseBody";
    CANCEL = "desktop.update.cancel";
    PAUSE_CANCEL_HOVER = "desktop.update.pauseCancel.hover";
    /// "{downloads}" in its hover: one running download, or several.
    ONE_RUNNING = "desktop.update.oneRunning";
    SOME_RUNNING = "desktop.update.someRunning";
    PAUSE_AND_UPDATE = "desktop.update.pauseAndUpdate";
    PAUSE_AND_UPDATE_HOVER = "desktop.update.pauseAndUpdate.hover";

    // Updating (update-progress).
    UPDATING = "desktop.update.updating";
    DOWNLOADING_TO = "desktop.update.downloadingTo";
    SIZE_OF = "desktop.update.sizeOf";
    STEP_DOWNLOADING = "desktop.update.stepDownloading";
    STEP_CHECKING = "desktop.update.stepChecking";
    STEP_REPLACING = "desktop.update.stepReplacing";
    STEP_RESTARTING = "desktop.update.stepRestarting";
    CANCEL_HOVER = "desktop.update.cancel.hover";

    // Nothing newer (update-none).
    NEWEST = "desktop.update.newest";
    CHECKED_NOW = "desktop.update.checkedNow";
    OK = "desktop.update.ok";
    OK_HOVER = "desktop.update.ok.hover";
    CHECKING = "desktop.update.checking";

    // Alerts.
    NOT_CHECKED = "desktop.update.notChecked";
    MISMATCH = "desktop.update.mismatch";
    DISAGREE = "desktop.update.disagree";
    NO_CHECKSUM = "desktop.update.noChecksum";
    NO_SIGNATURE = "desktop.update.noSignature";
    UNKNOWN_SIGNER = "desktop.update.unknownSigner";
    WRONG_SIGNATURE = "desktop.update.wrongSignature";
    NO_FILE = "desktop.update.noFile";
    NOT_DOWNLOADED = "desktop.update.notDownloaded";
    UNCHANGED = "desktop.update.unchanged";
    NOT_REPLACED = "desktop.update.notReplaced";
    NOT_RESTARTED = "desktop.update.notRestarted";
    OPEN_AGAIN = "desktop.update.openAgain";
    CANT_CHECK = "desktop.update.cantCheck";
    SHOW_PAGE = "desktop.update.showPage";
    SHOW_PAGE_HOVER = "desktop.update.showPage.hover";
    ALERT_OK_HOVER = "desktop.update.alertOk.hover";

    // Checked, but this copy can't replace itself (update-cant-replace).
    DOWNLOADED = "desktop.update.downloaded";
    OPEN_FROM_DOWNLOADS = "desktop.update.openFromDownloads";
    MOVE_TO_APPLICATIONS = "desktop.update.moveToApplications";
    PUT_IN_PLACE = "desktop.update.putInPlace";
    RUN_INSTALLER = "desktop.update.runInstaller";
    SHOW_HOVER = "desktop.update.show.hover";
    DONE_OK_HOVER = "desktop.update.doneOk.hover";

    // What went wrong, in the alerts' bodies.
    NO_ANSWER = "desktop.update.noAnswer";
    CANT_REACH = "desktop.update.cantReach";
    GITHUB_REFUSED = "desktop.update.githubRefused";
    NOT_SAME_APP = "desktop.update.notSameApp";
    BAD_SIGNATURE = "desktop.update.badSignature";
    BAD_ARCHIVE = "desktop.update.badArchive";
    SELF_CHECK_FAILED = "desktop.update.selfCheckFailed";
    SELF_CHECK_HUNG = "desktop.update.selfCheckHung";
    NOT_IN_ARCHIVE = "desktop.update.notInArchive";
}
