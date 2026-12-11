//! What the main window asks of the download engine. The app hands it `hd_core::manager::Manager`; the tests hand it
//! a list of their own, so they can draw a window full of downloads in every state without a network.

use std::path::PathBuf;

use hd_core::manager::{Manager, Row};

pub trait Engine {
    /// The list, newest first.
    fn rows(&self) -> Vec<Row>;
    fn queue_running(&self) -> bool;
    /// The footer's words for the queue (§11), none when there's nothing to say.
    fn queue_text(&self) -> Option<String>;
    fn any_running(&self) -> bool;
    /// Settings ▸ Show a notification when a download finishes (S9).
    fn notify_when_finished(&self) -> bool {
        true
    }
    /// Settings ▸ Monitor the clipboard for links (S16).
    fn watch_clipboard(&self) -> bool {
        false
    }
    /// Settings ▸ Show the download speed (S30).
    fn show_speed(&self) -> bool {
        true
    }
    /// The scheduler's "When the queue is done" (§11.1), once, when the queue has just finished.
    fn take_queue_done(&self) -> Option<hd_core::schedule::WhenDone> {
        None
    }
    /// The round of retries the queue waits for (§11.2): the footer offers Retry Now and Stop Retrying.
    fn retry_round(&self) -> Option<hd_core::manager::RetryRound> {
        None
    }
    /// A failed download's status hover while it waits for its round (§11.2).
    fn retry_hover(&self, _id: u64) -> Option<String> {
        None
    }
    fn retry_now(&self) {}
    fn stop_retrying(&self) {}
    fn resume(&self, ids: &[u64]);
    fn pause(&self, ids: &[u64]);
    fn pause_all(&self);
    fn restart(&self, ids: &[u64]);
    fn start_queue(&self);
    fn stop_queue(&self);
    /// Delete: returns the files that couldn't go to the Trash.
    fn remove(&self, ids: &[u64], delete_files: bool) -> Vec<PathBuf>;
    /// Delete Files for Good: removes them and erases their files, with nothing to undo; returns the files that
    /// couldn't be erased.
    fn remove_for_good(&self, ids: &[u64]) -> Vec<PathBuf>;
    /// Puts back what the last Delete removed; returns how many came back.
    fn undo_remove(&self) -> usize;
    fn set_connections(&self, id: u64, n: u32);
    /// A download's segments for its bar (§6); none when it has no saved or live ones.
    fn segments(&self, _id: u64) -> Vec<hd_core::segments::Segment> {
        Vec::new()
    }
    /// What the Download window shows (§6).
    fn detail(&self, _id: u64) -> Option<hd_core::manager::Detail> {
        None
    }
    fn set_speed_limit(&self, _id: u64, _limit: Option<u64>) {}
    /// A download's own proxy (the Options tab, Part II §9.2); a running one reconnects through it.
    fn set_proxy(&self, _id: u64, _proxy: hd_core::http::DownloadProxy) {}
    fn set_checksum(&self, _id: u64, _checksum: Option<hd_core::checksum::Checksum>) {}
    /// Add Mirror… (§7.1): returns how many were new.
    fn add_mirrors(&self, _id: u64, _urls: &[String]) -> usize {
        0
    }
    fn make_main(&self, _id: u64, _url: &str) -> bool {
        false
    }
    fn remove_source(&self, _id: u64, _url: &str) {}
    /// Note…: blank removes it.
    fn set_note(&self, _id: u64, _note: &str) {}
    /// Rename… and Move To… a finished download's file: its new path, or why it can't.
    fn rename_file(&self, _id: u64, _name: &str) -> Result<PathBuf, String> {
        Err("Not available".into())
    }
    fn move_file(&self, _id: u64, _target: &std::path::Path) -> Result<PathBuf, String> {
        Err("Not available".into())
    }
    fn set_source_enabled(&self, _id: u64, _url: &str, _on: bool) {}
    /// A login a server asked for (§9.1): kept until the app quits, then the downloads waiting for it start again.
    fn sign_in(&self, _host: &str, _user: &str, _password: &str) {}
    /// The user name given this session for a host, when its server refused it.
    fn signed_in_user(&self, _host: &str) -> Option<String> {
        None
    }
    /// A torrent as its window shows it (§19): its files, pieces, peers and trackers; `None` for other downloads.
    fn torrent(&self, _id: u64) -> Option<hd_core::manager::TorrentView> {
        None
    }
    /// The files a torrent downloads, also while it runs, or why not.
    fn choose_torrent_files(&self, _id: u64, _chosen: &[usize]) -> Result<(), String> {
        Ok(())
    }
    /// Stop Sharing: a finished torrent stops sending to others.
    fn stop_sharing(&self, _id: u64) {}
    /// Unpack (§20): whether a finished archive can be unpacked now, and unpacking it by hand.
    fn can_unpack(&self, _id: u64) -> bool {
        false
    }
    fn unpack(&self, _ids: &[u64]) {}
    /// The share of an archive read while it unpacks, for its row's bar.
    fn unpack_percent(&self, _id: u64) -> Option<u8> {
        None
    }
    /// The archives waiting for a password, oldest first; `None` answers Skip.
    fn password_asks(&self) -> Vec<hd_core::manager::PasswordAsk> {
        Vec::new()
    }
    fn answer_password(&self, _id: u64, _password: Option<String>) {}
}

impl Engine for Manager {
    fn rows(&self) -> Vec<Row> {
        Manager::rows(self)
    }
    fn queue_running(&self) -> bool {
        Manager::queue_running(self)
    }
    fn queue_text(&self) -> Option<String> {
        Manager::queue_text(self)
    }
    fn any_running(&self) -> bool {
        Manager::any_running(self)
    }
    fn take_queue_done(&self) -> Option<hd_core::schedule::WhenDone> {
        Manager::take_queue_done(self)
    }
    fn notify_when_finished(&self) -> bool {
        self.settings().notify_when_finished
    }
    fn watch_clipboard(&self) -> bool {
        self.settings().watch_clipboard
    }
    fn show_speed(&self) -> bool {
        self.settings().show_speed
    }
    fn retry_round(&self) -> Option<hd_core::manager::RetryRound> {
        Manager::retry_round(self)
    }
    fn retry_hover(&self, id: u64) -> Option<String> {
        Manager::retry_hover(self, id)
    }
    fn retry_now(&self) {
        Manager::retry_now(self)
    }
    fn stop_retrying(&self) {
        Manager::stop_retrying(self)
    }
    fn resume(&self, ids: &[u64]) {
        Manager::resume(self, ids)
    }
    fn pause(&self, ids: &[u64]) {
        Manager::pause(self, ids)
    }
    fn pause_all(&self) {
        Manager::pause_all(self)
    }
    fn restart(&self, ids: &[u64]) {
        Manager::restart(self, ids)
    }
    fn start_queue(&self) {
        Manager::start_queue(self)
    }
    fn stop_queue(&self) {
        Manager::stop_queue(self)
    }
    fn remove(&self, ids: &[u64], delete_files: bool) -> Vec<PathBuf> {
        Manager::remove(self, ids, delete_files)
    }
    fn remove_for_good(&self, ids: &[u64]) -> Vec<PathBuf> {
        Manager::remove_for_good(self, ids)
    }
    fn undo_remove(&self) -> usize {
        Manager::undo_remove(self)
    }
    fn set_connections(&self, id: u64, n: u32) {
        Manager::set_connections(self, id, n)
    }
    fn segments(&self, id: u64) -> Vec<hd_core::segments::Segment> {
        Manager::detail(self, id).map(|d| d.segments).unwrap_or_default()
    }
    fn detail(&self, id: u64) -> Option<hd_core::manager::Detail> {
        Manager::detail(self, id)
    }
    fn set_speed_limit(&self, id: u64, limit: Option<u64>) {
        Manager::set_speed_limit(self, id, limit)
    }
    fn set_proxy(&self, id: u64, proxy: hd_core::http::DownloadProxy) {
        Manager::set_proxy(self, id, proxy)
    }
    fn set_checksum(&self, id: u64, checksum: Option<hd_core::checksum::Checksum>) {
        Manager::set_checksum(self, id, checksum)
    }
    fn add_mirrors(&self, id: u64, urls: &[String]) -> usize {
        Manager::add_mirrors(self, id, urls)
    }
    fn make_main(&self, id: u64, url: &str) -> bool {
        Manager::make_main(self, id, url)
    }
    fn set_note(&self, id: u64, note: &str) {
        Manager::set_note(self, id, note)
    }
    fn rename_file(&self, id: u64, name: &str) -> Result<PathBuf, String> {
        Manager::rename_file(self, id, name)
    }
    fn move_file(&self, id: u64, target: &std::path::Path) -> Result<PathBuf, String> {
        Manager::move_file(self, id, target)
    }
    fn remove_source(&self, id: u64, url: &str) {
        Manager::remove_source(self, id, url)
    }
    fn set_source_enabled(&self, id: u64, url: &str, on: bool) {
        Manager::set_source_enabled(self, id, url, on)
    }
    fn can_unpack(&self, id: u64) -> bool {
        Manager::can_unpack(self, id)
    }
    fn unpack(&self, ids: &[u64]) {
        Manager::unpack(self, ids)
    }
    fn unpack_percent(&self, id: u64) -> Option<u8> {
        Manager::unpack_percent(self, id)
    }
    fn password_asks(&self) -> Vec<hd_core::manager::PasswordAsk> {
        Manager::password_asks(self)
    }
    fn answer_password(&self, id: u64, password: Option<String>) {
        Manager::answer_password(self, id, password)
    }
    fn sign_in(&self, host: &str, user: &str, password: &str) {
        let site = hd_core::vault::site_of(host);
        let sign_in = hd_core::vault::SignIn { site: site.clone(), user: user.into(), password: password.into(), ..Default::default() };
        self.vault().remember_for_session(sign_in);
        let waiting = self.waiting_for_login(&site);
        Manager::resume(self, &waiting);
    }
    fn signed_in_user(&self, host: &str) -> Option<String> {
        match self.vault().for_host(host) {
            hd_core::vault::Lookup::Found(s) => Some(s.user),
            _ => None,
        }
    }
    fn torrent(&self, id: u64) -> Option<hd_core::manager::TorrentView> {
        Manager::torrent(self, id)
    }
    fn choose_torrent_files(&self, id: u64, chosen: &[usize]) -> Result<(), String> {
        Manager::choose_torrent_files(self, id, chosen)
    }
    fn stop_sharing(&self, id: u64) {
        Manager::stop_sharing(self, id)
    }
}
