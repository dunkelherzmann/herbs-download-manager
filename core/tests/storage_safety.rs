//! The list and settings on disk (SPECIFICATION.md §10): a damaged file never stops the app, is never overwritten,
//! and the last good copy comes back; one copy of the app holds a list at a time.

mod common;

use std::path::Path;

use hd_core::manager::{Manager, NewDownload};

fn folder(name: &str) -> common::Scratch {
    let dir = common::Scratch::new(&format!("storage-{name}"));
    std::fs::create_dir_all(dir.join("files")).unwrap();
    dir
}

/// A list of the given links, none started, saved as the app saves it.
fn list_of(dir: &Path, urls: &[&str]) {
    let m = Manager::open(dir).unwrap();
    for url in urls {
        m.add(NewDownload { url: url.to_string(), folder: dir.join("files"), start: false, ..Default::default() });
    }
    m.quit(std::time::Duration::from_secs(5));
}

fn names(m: &Manager) -> Vec<String> {
    let mut n: Vec<String> = m.rows().into_iter().map(|r| r.name).collect();
    n.sort();
    n
}

/// The files set aside in the folder, with what they held.
fn set_aside(dir: &Path, stem: &str) -> Vec<Vec<u8>> {
    std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with(&format!("{stem}.damaged-"))
        })
        .map(|e| std::fs::read(e.path()).unwrap())
        .collect()
}

#[test]
fn a_damaged_list_is_set_aside_and_the_last_good_copy_comes_back() {
    let dir = folder("damaged-list");
    list_of(&dir, &["http://example.com/a.zip", "http://example.com/b.zip"]);
    // One more save, so the copy before it is kept beside the list.
    list_of(&dir, &["http://example.com/c.zip"]);
    std::fs::write(dir.join("downloads.json"), b"[{\"id\": 1, \"url\": ").unwrap();

    let m = Manager::open(&dir).expect("a damaged list never stops the app");
    assert_eq!(names(&m), ["a.zip", "b.zip"], "the copy kept before the last save");
    let told = m.damaged();
    assert_eq!(told.len(), 1, "said once: {told:?}");
    assert_eq!(told[0].file, "downloads.json");
    assert!(told[0].from_backup);
    assert_eq!(set_aside(&dir, "downloads.json"), [b"[{\"id\": 1, \"url\": ".to_vec()], "the damaged list is kept");
    m.quit(std::time::Duration::from_secs(5));

    // Said once: the next start finds a good list.
    let again = Manager::open(&dir).unwrap();
    assert!(again.damaged().is_empty());
    assert_eq!(names(&again), ["a.zip", "b.zip"]);
}

#[test]
fn an_empty_list_with_no_copy_starts_empty_and_says_so() {
    let dir = folder("empty-list");
    std::fs::write(dir.join("downloads.json"), b"").unwrap();
    let m = Manager::open(&dir).expect("a zero-length list (a power cut) never stops the app");
    assert!(m.rows().is_empty());
    let told = m.damaged();
    assert_eq!(told.len(), 1);
    assert!(!told[0].from_backup);
    assert!(told[0].moved_to.exists());
}

#[test]
fn a_list_lost_between_the_two_renames_comes_back_from_its_copy() {
    let dir = folder("lost-list");
    list_of(&dir, &["http://example.com/a.zip"]);
    list_of(&dir, &["http://example.com/b.zip"]);
    std::fs::remove_file(dir.join("downloads.json")).unwrap();
    let m = Manager::open(&dir).unwrap();
    assert_eq!(names(&m), ["a.zip"]);
    assert!(m.damaged().is_empty(), "nothing was damaged: nothing to say");
}

#[test]
fn damaged_settings_are_set_aside_and_never_overwritten() {
    let dir = folder("damaged-settings");
    let m = Manager::open(&dir).unwrap();
    let mut s = m.settings();
    s.connections = 3;
    m.set_settings(s.clone());
    s.connections = 5;
    m.set_settings(s);
    m.quit(std::time::Duration::from_secs(5));
    std::fs::write(dir.join("settings.json"), b"{\"connections\": ").unwrap();

    let m = Manager::open(&dir).unwrap();
    assert_eq!(m.settings().connections, 3, "the copy kept before the last save");
    let told = m.damaged();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].file, "settings.json");
    assert!(told[0].from_backup);
    let mut s = m.settings();
    s.connections = 7;
    m.set_settings(s);
    assert_eq!(set_aside(&dir, "settings.json"), [b"{\"connections\": ".to_vec()], "a later save leaves it alone");
}

#[test]
fn every_save_keeps_the_copy_before_it() {
    let dir = folder("backup");
    list_of(&dir, &["http://example.com/a.zip"]);
    list_of(&dir, &["http://example.com/b.zip"]);
    let bak: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("downloads.json.bak")).unwrap()).unwrap();
    assert_eq!(bak.as_array().map(Vec::len), Some(1));
    assert!(!dir.join("downloads.json.tmp").exists());
}

#[test]
fn one_copy_holds_a_list_at_a_time() {
    let dir = folder("lock");
    let first = hd_core::manager::lock_list(&dir).unwrap().expect("the first launch holds the list");
    assert!(hd_core::manager::lock_list(&dir).unwrap().is_none(), "a second launch is refused while the first runs");
    drop(first);
    assert!(hd_core::manager::lock_list(&dir).unwrap().is_some(), "free again once the first has quit");
}

/// A test copy (its own data folder) never reaches the copy that holds another list, nor starts the app: its ping and
/// hand-over go to its own folder only, and with nothing serving it, hdm's open starts only the app beside it.
#[test]
fn a_copy_never_reaches_one_that_holds_another_list() {
    use hd_core::control::{FILE, Request, open_app, send};
    use std::io::Read;
    use std::net::TcpListener;
    let installed = folder("installed");
    let test_copy = folder("test-copy");
    // The installed copy, serving its list: its door names a port that counts every knock.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let door = format!(r#"{{"port":{},"token":"t"}}"#, listener.local_addr().unwrap().port());
    std::fs::write(installed.join(FILE), door).unwrap();
    let ping = Request { command: "list".into(), filter: Some("downloading".into()), ..Default::default() };
    assert!(send(&test_copy, &ping).is_err());
    assert!(send(&test_copy, &Request { command: "show".into(), ..Default::default() }).is_err());
    // No app beside the test program: nothing is started, by name, bundle or otherwise.
    assert!(open_app(&test_copy, std::time::Duration::from_millis(300), true).is_err());
    match listener.accept() {
        Ok((mut s, _)) => {
            let mut got = String::new();
            let _ = s.read_to_string(&mut got);
            panic!("the installed copy was reached: {got}");
        }
        Err(e) => assert_eq!(e.kind(), std::io::ErrorKind::WouldBlock),
    }
    // And the same request does reach it through its own folder (the check above can fail): it hangs up unanswered.
    let knocked = std::thread::spawn(move || {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < until {
            if listener.accept().is_ok() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    });
    assert!(send(&installed, &ping).is_err());
    assert!(knocked.join().unwrap());
}

/// A launch just after Quit: the old copy no longer answers but holds the list while it pauses its downloads. The new
/// one starts once the old one is gone, instead of waiting out the time and handing over to nobody.
#[test]
fn a_launch_just_after_quit_starts_once_the_old_copy_is_gone() {
    use hd_core::manager::{Claim, claim_list, lock_list};
    use std::time::{Duration, Instant};
    let dir = folder("claim-quit");
    let quitting = lock_list(&dir).unwrap().unwrap();
    let let_go = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        drop(quitting);
    });
    let started = Instant::now();
    let claim = claim_list(&dir, || false, Duration::from_secs(30));
    assert!(matches!(claim, Claim::Mine(_)), "the new launch starts");
    assert!(started.elapsed() < Duration::from_secs(5), "and doesn't wait out the time: {:?}", started.elapsed());
    let_go.join().unwrap();
}

/// A copy that answers gets the launch's request; one that holds the list silently past the wait gets it too.
#[test]
fn a_launch_hands_over_to_a_copy_that_answers() {
    use hd_core::manager::{Claim, claim_list, lock_list};
    use std::time::Duration;
    let dir = folder("claim-running");
    let _running = lock_list(&dir).unwrap().unwrap();
    assert!(matches!(claim_list(&dir, || true, Duration::from_secs(30)), Claim::Running));
    assert!(matches!(claim_list(&dir, || false, Duration::from_millis(300)), Claim::Running));
}

/// A damaged list in a folder that can't be written to (so it can't be set aside) still never stops the app.
#[cfg(unix)]
#[test]
fn a_damaged_list_that_cant_be_moved_still_starts() {
    use std::os::unix::fs::PermissionsExt;
    let dir = folder("read-only");
    list_of(&dir, &["https://example.com/a.zip"]);
    std::fs::copy(dir.join("downloads.json"), dir.join("downloads.json.bak")).unwrap();
    std::fs::write(dir.join("downloads.json"), b"[{\"id\": 1, \"url\": ").unwrap();
    std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let opened = Manager::open(&dir);
    std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let m = opened.expect("a damaged list never stops the app, even where it can't be set aside");
    assert_eq!(names(&m), ["a.zip"], "the last good copy comes back");
    assert_eq!(std::fs::read(dir.join("downloads.json")).unwrap(), b"[{\"id\": 1, \"url\": ", "and the damaged file is kept");
}
