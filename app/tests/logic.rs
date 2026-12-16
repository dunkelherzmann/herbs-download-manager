//! The main window's rules, apart from drawing: what the list shows and in which order, the selection, when each
//! command can act and why not, the words and keys of each system, and what the window remembers.

mod common;

use common::{noon, row, sample};
use hd_core::categories::{Builtin, Categories, Id};
use hd_core::format::Filter;
use hd_core::manager::{Row, Status};
use hdm_app::commands::{Command, Facts};
use hdm_app::list::{self, Column, Layout, Selection, Sort};
use hdm_app::system::System;

fn names(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|r| r.name.as_str()).collect()
}

#[test]
fn the_list_shows_the_newest_first_and_a_title_click_sorts_then_reverses() {
    let rows = sample();
    let shown = list::shown(&rows, Filter::All, None, "", Sort::default());
    assert_eq!(shown[0].name, "ubuntu-24.04-desktop-amd64.iso");
    assert_eq!(shown[7].name, "archive-part2.rar");
    let by_name = Sort::default().clicked(Column::Name);
    assert_eq!(by_name, Sort { column: Column::Name, ascending: true });
    let shown = list::shown(&rows, Filter::All, None, "", by_name);
    assert_eq!(&names(&shown)[..3], ["archive-part2.rar", "Big Buck Bunny.mp4", "photos-2026.zip"], "A to Z, ignoring case");
    let shown = list::shown(&rows, Filter::All, None, "", by_name.clicked(Column::Name));
    assert_eq!(shown[0].name, "ubuntu-24.04-desktop-amd64.iso", "clicked again: Z to A");
    let by_size = list::shown(&rows, Filter::All, None, "", Sort { column: Column::Size, ascending: true });
    assert_eq!(by_size[0].name, "podcast-ep12.mp3", "an unknown size sorts first");
}

#[test]
fn a_failed_download_and_a_failed_unpack_have_their_status_in_red() {
    let finished = row(1, "broken.zip", Status::Finished);
    let mut unpack_failed = finished.clone();
    unpack_failed.unpack_failed = true;
    assert!(list::status_in_red(&row(2, "a.iso", Status::Failed("404 Not Found".into()))));
    assert!(list::status_in_red(&unpack_failed), "its unpack failed");
    assert!(!list::status_in_red(&finished), "finished, or its password asked for: no failure");
    assert!(!list::status_in_red(&row(3, "b.iso", Status::Downloading)));
}

#[test]
fn the_sidebar_filters_and_categories_and_the_search_narrow_the_list() {
    let rows = sample();
    let all = |f, k| list::shown(&rows, f, k, "", Sort::default()).len();
    assert_eq!(all(Filter::All, None), 8);
    assert_eq!(all(Filter::Downloading, None), 2);
    assert_eq!(all(Filter::Paused, None), 2, "paused and waiting");
    assert_eq!(all(Filter::Finished, None), 3);
    assert_eq!(all(Filter::Unfinished, None), 5);
    assert_eq!(all(Filter::All, Some(&Id::Builtin(Builtin::Archives))), 2);
    assert_eq!(all(Filter::Finished, Some(&Id::Builtin(Builtin::Documents))), 2);
    // The search looks in the name, the link and the note, ignoring case.
    assert_eq!(names(&list::shown(&rows, Filter::All, None, "UBUNTU", Sort::default())), ["ubuntu-24.04-desktop-amd64.iso"]);
    assert_eq!(names(&list::shown(&rows, Filter::All, None, "anna", Sort::default())), ["photos-2026.zip"]);
    assert_eq!(list::shown(&rows, Filter::All, None, "example.org/files", Sort::default()).len(), 8);
    let counts = list::counts(&rows, &Categories::default().ids());
    assert_eq!(counts[0].0, 8);
    assert_eq!(counts[0].1, [1, 1, 0, 2, 2, 2, 0], ".iso is a program; Music, Videos, Pictures, Documents, Programs, Archives, Other");
    assert_eq!(counts[3], (3, vec![0, 0, 0, 2, 0, 1, 0]));
}

#[test]
fn cells_say_what_the_mac_says() {
    let r = row(1, "a.iso", Status::Downloading);
    let home = std::path::Path::new("/Users/test");
    assert_eq!(list::cell_text(Column::Status, &r, noon(), None), "Downloading 47%");
    assert_eq!(list::cell_text(Column::Size, &r, noon(), None), "2.8 GB / 5.9 GB");
    assert_eq!(list::cell_text(Column::Speed, &r, noon(), None), "9.1 MB/s");
    assert_eq!(list::cell_text(Column::Location, &r, noon(), Some(home)), "~/Downloads");
    assert_eq!(list::cell_text(Column::Added, &r, noon(), None), "Today at 11:00");
    assert_eq!(list::date_text(Some((noon() - 20 * 3600) as u64), noon()), "Yesterday at 16:00");
    assert_eq!(list::date_text(Some((noon() - 3 * 86_400) as u64), noon()), "1 Dec 2026 at 12:00");
    assert_eq!(list::date_text(None, noon()), "");
    assert_eq!(list::bar_hover(&r), "47%: 2.8 GB of 5.9 GB");
    let finished = row(2, "b.pdf", Status::Finished);
    assert!(!list::shows_bar(&finished) && list::shows_bar(&r));
}

#[test]
fn click_shift_click_and_command_click_select_as_finder_does() {
    let shown = [10, 20, 30, 40, 50];
    let mut s = Selection::default();
    s.click(20, &shown, false, false);
    assert!(s.contains(20) && s.len() == 1);
    s.click(40, &shown, true, false);
    assert_eq!([20, 30, 40].map(|id| s.contains(id)), [true; 3]);
    assert_eq!(s.len(), 3);
    s.click(30, &shown, false, true);
    assert!(!s.contains(30) && s.len() == 2, "⌘-click takes one away");
    s.click(50, &shown, false, true);
    assert_eq!(s.len(), 3, "and adds one");
    s.click(10, &shown, false, false);
    assert_eq!(s.len(), 1);
    s.step(&shown, true, true);
    s.step(&shown, true, true);
    assert_eq!([10, 20, 30].map(|id| s.contains(id)), [true; 3], "Shift-↓ grows the range");
    s.step(&shown, false, false);
    assert!(s.contains(20) && s.len() == 1, "↑ alone moves to the row above");
    s.keep(&[10, 30]);
    assert!(s.is_empty(), "a row no longer shown isn't selected");
}

fn facts<'a>(selected: &'a [&'a Row], rows: &'a [Row], queue_running: bool) -> Facts<'a> {
    Facts { selected, rows, queue_running, typing: false, can_undo: false }
}

#[test]
fn buttons_are_dimmed_by_the_linux_apps_rules_and_say_why() {
    let rows = sample();
    let none: [&Row; 0] = [];
    let f = facts(&none, &rows, false);
    // Nothing selected: Resume starts the waiting ones, Pause and Delete need a selection.
    assert!(Command::Resume.enabled(&f));
    assert_eq!(Command::Pause.why_not(&f), Some("Select a download first"));
    assert_eq!(Command::DeleteSelected.why_not(&f), Some("Select a download first"));
    assert!(Command::StartQueue.enabled(&f) && !Command::StopQueue.enabled(&f));
    assert!(Command::StopAll.enabled(&f), "downloads are running");
    let running = facts(&none, &rows, true);
    assert_eq!(Command::StartQueue.why_not(&running), Some("The queue is already running"));
    assert_eq!(Command::Resume.why_not(&running), Some("The queue is already running"));

    let finished = [&rows[5]];
    let f = facts(&finished, &rows, false);
    assert_eq!(Command::Resume.why_not(&f), Some("None of the selected downloads is waiting, paused or failed"));
    assert_eq!(Command::Pause.why_not(&f), Some("None of the selected downloads is running"));
    assert_eq!(Command::Open.why_not(&f), Some("Select one download whose file is on disk"), "its file isn't on this disk");
    assert_eq!(Command::AddConnection.why_not(&f), Some("Select one unfinished download"));
    assert!(Command::Note.enabled(&f) && Command::CopyLink.enabled(&f) && Command::Restart.enabled(&f));
    let two = [&rows[0], &rows[2]];
    let f = facts(&two, &rows, false);
    assert!(Command::Resume.enabled(&f) && Command::Pause.enabled(&f), "one can be resumed, one paused");
    assert_eq!(Command::Note.why_not(&f), Some("Select one download"));
    assert_eq!(Command::DeleteMissing.why_not(&f), None, "finished downloads whose files are gone");

    let empty: Vec<Row> = Vec::new();
    let f = facts(&none, &empty, false);
    // The empty window (main-empty): only New Download, Start Queue, Settings, Search, 📌 and ☰ are live.
    for c in [Command::Resume, Command::Pause, Command::StopQueue, Command::StopAll, Command::DeleteSelected] {
        assert!(!c.enabled(&f), "{c:?}");
    }
    for c in [Command::NewDownload, Command::StartQueue, Command::Settings, Command::ToggleSearch, Command::KeepOnTop] {
        assert!(c.enabled(&f), "{c:?}");
    }
    // While the search field has the keys, Delete is its own and Edit acts on it.
    let typing = Facts { typing: true, ..facts(&finished, &rows, false) };
    assert!(!Command::DeleteSelected.enabled(&typing) && Command::Cut.enabled(&typing));
    assert!(!Command::Cut.enabled(&facts(&finished, &rows, false)));
    let undo = Facts { can_undo: true, ..facts(&none, &rows, false) };
    assert!(Command::Undo.enabled(&undo) && !Command::Undo.enabled(&facts(&none, &rows, false)));
}

#[test]
fn each_system_has_its_own_words_and_keys() {
    let (mac, linux, windows) = (System::Mac, System::Linux, System::Windows);
    assert_eq!([mac.quit(), linux.quit(), windows.quit()], ["Quit Herb's DM", "Quit", "Exit"]);
    assert_eq!([Command::Quit.key_text(mac), Command::Quit.key_text(linux), Command::Quit.key_text(windows)], ["⌘Q", "Ctrl+Q", ""]);
    assert_eq!([mac.hide(), linux.hide(), windows.hide()], [Some("Hide Herb's DM"), None, Some("Hide Herb's DM")]);
    assert_eq!(Command::Hide.key_text(windows), "Ctrl+H");
    assert_eq!([mac.show_in_folder(), linux.show_in_folder(), windows.show_in_folder()], ["Show in Finder", "Show in Folder", "Show in Folder"]);
    assert_eq!([mac.trash(), linux.trash(), windows.trash()], ["Trash", "Trash", "Recycle Bin"]);
    assert_eq!(Command::DeleteSelected.key_text(mac), "⌘⌫");
    assert_eq!(Command::DeleteSelected.key_text(linux), "Delete");
    assert_eq!([Command::Rename.key_text(mac), Command::Rename.key_text(linux)], ["", "F2"]);
    assert_eq!([Command::Help.key_text(mac), Command::Help.key_text(windows)], ["⌘?", "F1"]);
    assert_eq!([Command::KeepOnTop.key_text(mac), Command::KeepOnTop.key_text(linux), Command::KeepOnTop.key_text(windows)], ["⌃⌘T", "Ctrl+Super+T", "Ctrl+Alt+T"]);
    assert_eq!([Command::Redo.key_text(mac), Command::Redo.key_text(linux), Command::Redo.key_text(windows)], ["⇧⌘Z", "Ctrl+Shift+Z", "Ctrl+Y"]);
    assert_eq!([Command::StopAll.key_text(mac), Command::StopAll.key_text(linux)], ["⌥⌘.", "Ctrl+Alt+."]);
    assert_eq!(Command::StartQueue.key_text(mac), "⇧⌘R");
    assert_eq!(Command::Pause.hover_with_key(mac), "Pause: stop the selected downloads, keeping what's downloaded (⌘.)");
    assert_eq!(Command::StopQueue.hover_with_key(linux), "Stop Queue: stop starting new items from the queue", "no key, no brackets");
    assert_eq!(Command::ShowInFolder.label(linux), "Show in Folder");
}

#[test]
fn the_main_windows_keys_work_from_its_other_windows_except_their_fields_own() {
    for system in [System::Mac, System::Linux, System::Windows] {
        let keys = Command::from_other_windows(system);
        for c in [Command::NewDownload, Command::Settings, Command::Pause] {
            assert!(keys.contains(&c), "{c:?} from New Download on {system:?}");
        }
        for c in [Command::DeleteSelected, Command::Rename, Command::Redo, Command::Quit] {
            assert!(!keys.contains(&c), "{c:?} stays the window's own on {system:?}");
        }
        assert!(keys.iter().all(|c| Command::with_keys(system).contains(c)), "only commands with keys");
    }
}

#[test]
fn keys_with_more_modifiers_are_read_first() {
    for system in [System::Mac, System::Linux, System::Windows] {
        let order = Command::with_keys(system);
        let at = |c: Command| order.iter().position(|x| *x == c).unwrap();
        assert!(at(Command::StartQueue) < at(Command::Resume), "⇧⌘R before ⌘R on {system:?}");
        assert!(at(Command::StopAll) < at(Command::Pause), "⌥⌘. before ⌘. on {system:?}");
        assert!(at(Command::Batch) < at(Command::NewDownload));
        // No two commands share a key.
        let mut keys: Vec<String> = order.iter().map(|c| c.key_text(system)).collect();
        keys.sort();
        let n = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), n, "{system:?}");
    }
}

#[test]
fn the_layout_is_remembered_and_bad_lines_keep_the_defaults() {
    let mut l = Layout::default();
    assert!(!l.is_shown(Column::Finished) && !l.is_shown(Column::Location), "hidden at first, as on the Mac");
    assert_eq!(l.sort, Sort { column: Column::Added, ascending: false });
    l.sidebar_width = 250.0;
    l.sidebar_shown = false;
    l.open_groups = [false, true, false, false, true];
    l.filter = Filter::Finished;
    // A category of one's own may have spaces in its name.
    l.category = Some(Id::Own("My Courses".into()));
    l.set_shown(Column::Location, true);
    l.set_shown(Column::Note, false);
    l.set_shown(Column::Name, false);
    l.set_width(Column::Status, 180.0);
    l.sort = Sort { column: Column::Size, ascending: true };
    l.keep_on_top = true;
    // Size dragged before Status, Name to the end.
    l.move_column(Column::Size, Some(Column::Status));
    l.move_column(Column::Name, None);
    assert_eq!(&l.columns()[..3], &[Column::Size, Column::Status, Column::Speed]);
    assert_eq!(*l.columns().last().unwrap(), Column::Name);
    let back = Layout::from_text(&l.to_text());
    assert_eq!(back, l);
    // An older layout without some columns keeps those after the named ones.
    let old = Layout::from_text("column size 100 1\ncolumn name 220 1\n");
    assert_eq!(&old.order[..3], &[Column::Size, Column::Name, Column::Note]);
    assert!(back.is_shown(Column::Name), "Name can't be hidden");
    let odd = Layout::from_text("sidebar 9999 1\ncolumn status 5 1\nsort nothing 1\nfilter Nowhere -\nnonsense\n");
    assert_eq!(odd.sidebar_width, 360.0, "kept within 190–360");
    assert_eq!(odd.width(Column::Status), Column::Status.initial_width());
    assert_eq!((odd.sort, odd.filter), (Sort::default(), Filter::All));
}
