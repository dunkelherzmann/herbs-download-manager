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
        self.detail(id).map(|d| d.segments).unwrap_or_default()
    }
}
