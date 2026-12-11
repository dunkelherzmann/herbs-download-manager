//! Categories (SPECIFICATION.md Part I §21, S31 and S32): a download's category comes from its website first, then
//! its file type, else Other; a file type belongs to one category; and with S31 on a finished file moves into its
//! category's folder, unless its folder was chosen when it was added, it was moved by hand, or no category takes it.

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use hd_core::addflow::{AddSession, PendingLink, Step};
use hd_core::categories::{Builtin, Categories, Category, Id};
use hd_core::manager::{Manager, NewDownload, Row, Status};
use hd_core::transfer::Dress;
use hd_mock::{MockFile, MockServer};

fn courses() -> Categories {
    let mut c = Categories::default();
    c.list.push(Category { sites: vec!["learn.example.edu".into(), "www.Courses.example.org".into()], ..Category::own("Courses") });
    c.tidied()
}

#[test]
fn a_file_goes_by_its_type_the_longest_that_fits() {
    let c = Categories::default();
    assert_eq!(c.of_type("Song.MP3"), Id::Builtin(Builtin::Music));
    assert_eq!(c.of_type("movie.mkv"), Id::Builtin(Builtin::Videos));
    assert_eq!(c.of_type("Report.pdf"), Id::Builtin(Builtin::Documents));
    assert_eq!(c.of_type("ubuntu.iso"), Id::Builtin(Builtin::Programs));
    assert_eq!(c.of_type("linux.tar.gz"), Id::Builtin(Builtin::Archives));
    // A part of a split archive goes by the archive's type; numbers alone don't make one.
    assert_eq!(c.of_type("Film.7z.001"), Id::Builtin(Builtin::Archives));
    assert_eq!(c.of_type("data.001"), Id::Other);
    assert_eq!(c.of_type("download"), Id::Other);
    // A longer type of one's own wins over a shorter built-in one.
    let mut c = Categories::default();
    c.list.push(Category { types: vec!["tar.gz".into()], ..Category::own("Sources") });
    let c = c.tidied();
    assert_eq!(c.of_type("linux.tar.gz"), Id::Own("Sources".into()));
    assert_eq!(c.of_type("linux.gz"), Id::Builtin(Builtin::Archives));
}

#[test]
fn a_website_comes_before_the_type() {
    let c = courses();
    let pdf = "https://learn.example.edu/week1/notes.pdf";
    assert_eq!(c.of("notes.pdf", pdf, None), Id::Own("Courses".into()));
    // Its subdomains too, and the site kept without www. and in lower case.
    assert_eq!(c.of("talk.mp4", "https://cdn.courses.example.org/talk.mp4", None), Id::Own("Courses".into()));
    assert_eq!(c.of("talk.mp4", "https://www.courses.example.org/talk.mp4", None), Id::Own("Courses".into()));
    // The page the extension sent it from counts over the link's own site.
    assert_eq!(c.of("talk.mp4", "https://media.cdn.net/talk.mp4", Some("https://learn.example.edu/week1")), Id::Own("Courses".into()));
    assert_eq!(c.of("talk.mp4", "https://learn.example.edu/talk.mp4", Some("https://other.example.com/")), Id::Builtin(Builtin::Videos));
    // Another site's PDF is a document; a look-alike site isn't the site.
    assert_eq!(c.of("notes.pdf", "https://notlearn.example.edu/notes.pdf", None), Id::Builtin(Builtin::Documents));
}

#[test]
fn a_file_type_belongs_to_one_category() {
    let mut c = Categories::default();
    c.list.push(Category { types: vec!["mp3".into(), "m4b".into(), "M4A".into()], ..Category::own("Podcasts") });
    let index = c.list.len() - 1;
    let taken: Vec<(String, String)> = c.taken(index, &["mp3".into(), "m4b".into(), "m4a".into()]);
    assert_eq!(taken, [("mp3".to_string(), "Music".to_string()), ("m4a".to_string(), "Music".to_string())]);
    // Kept, the first category keeps a type both name.
    let c = c.tidied();
    assert_eq!(c.get(&Id::Own("Podcasts".into())).unwrap().types, ["m4b"]);
    assert!(c.get(&Id::Builtin(Builtin::Music)).unwrap().types.contains(&"m4a".to_string()));
}

#[test]
fn the_list_is_kept_in_settings_and_a_missing_built_in_one_comes_back() {
    let dir = common::Scratch::new("categories-kept");
    let m = Manager::open(&dir).unwrap();
    let mut s = m.settings();
    assert!(s.categories.move_finished, "S31 starts on");
    s.categories.list.retain(|c| c.builtin != Some(Builtin::Pictures));
    s.categories.list.push(Category { folder: Some("/tmp/c".into()), sites: vec!["https://www.Learn.example.edu/x".into()], ..Category::own("Courses") });
    m.set_settings(s);
    drop(m);
    let s = Manager::open(&dir).unwrap().settings();
    let ids: Vec<String> = s.categories.ids().iter().map(Id::key).collect();
    assert_eq!(ids, ["music", "videos", "pictures", "documents", "programs", "archives", "own:Courses", "other"]);
    let own = s.categories.get(&Id::Own("Courses".into())).unwrap();
    assert_eq!((own.folder.as_deref(), own.sites.as_slice()), (Some("/tmp/c"), ["learn.example.edu".to_string()].as_slice()));
}

// What the list does with a finished file.

fn server(files: &[(&str, &[u8])]) -> (tokio::runtime::Runtime, MockServer) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    for (name, body) in files {
        s.put(&format!("/{name}"), MockFile::new(body.to_vec()));
    }
    (rt, s)
}

fn open(dir: &Path, change: impl FnOnce(&mut Categories)) -> Manager {
    let m = Manager::open(&dir.join("data")).unwrap();
    m.use_trash_folder(&dir.join("Trash"));
    let mut s = m.settings();
    change(&mut s.categories);
    m.set_settings(s);
    m
}

fn new(url: String, folder: &Path) -> NewDownload {
    std::fs::create_dir_all(folder).unwrap();
    NewDownload { url, folder: folder.to_path_buf(), connections: 2, connections_per_server: 32, retries: 2, start: true, ..Default::default() }
}

fn row(m: &Manager, id: u64) -> Row {
    m.rows().into_iter().find(|r| r.id == id).unwrap()
}

/// Waits until it's finished and no longer unpacking; then a moment more, for a move that would follow.
fn finished(m: &Manager, id: u64) -> Row {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let r = row(m, id);
        if r.status == Status::Finished && !m.unpacking() && !r.status_text.starts_with("Unpacking") {
            std::thread::sleep(Duration::from_millis(200));
            return row(m, id);
        }
        assert!(Instant::now() < until, "still {:?}", r.status);
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Waits until its file is at `path` (it moves just after it finishes), and no longer unpacking.
fn at(m: &Manager, id: u64, path: &Path) -> Row {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let r = row(m, id);
        if r.status == Status::Finished && r.path.as_deref() == Some(path) && !m.unpacking() && !r.status_text.starts_with("Unpacking") {
            return r;
        }
        assert!(Instant::now() < until, "{:?}, at {:?}, not {}", r.status, r.path, path.display());
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Waits until it's unpacked: the folder it went into.
fn unpacked(m: &Manager, id: u64) -> std::path::PathBuf {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(folder) = row(m, id).unpacked {
            return folder;
        }
        assert!(Instant::now() < until, "never unpacked: {:?}", row(m, id).status_text);
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn s31_moves_a_finished_file_into_its_categorys_folder() {
    let dir = common::Scratch::new("categories-move");
    let (_rt, s) = server(&[("song.mp3", b"la la la"), ("notes.pdf", b"%PDF notes"), ("blob.xyz", b"???")]);
    let files = dir.join("Downloads");
    let m = open(&dir, |c| c.list.push(Category { sites: vec!["127.0.0.1".into()], types: vec!["pdf2".into()], folder: None, ..Category::own("Local") }));
    // 127.0.0.1 is Local's site: everything from it goes there, whatever its type.
    let id = m.add(new(s.url("/notes.pdf"), &files));
    let r = at(&m, id, &files.join("Local/notes.pdf"));
    assert_eq!(r.category, Id::Own("Local".into()));
    assert_eq!(r.folder, files.join("Local"), "the row's Location follows the file");
    assert!(!files.join("notes.pdf").exists());
    drop(m);

    // Without the site rule: by type, a name in use there numbered as Keep Both numbers it.
    let m = open(&dir, |c| c.list.retain(|c| c.builtin.is_some()));
    std::fs::create_dir_all(files.join("Music")).unwrap();
    std::fs::write(files.join("Music/song.mp3"), b"older").unwrap();
    let id = m.add(new(s.url("/song.mp3"), &files));
    let r = at(&m, id, &files.join("Music/song 2.mp3"));
    assert_eq!(r.category, Id::Builtin(Builtin::Music));
    assert_eq!(std::fs::read(files.join("Music/song.mp3")).unwrap(), b"older");
    assert_eq!(std::fs::read(files.join("Music/song 2.mp3")).unwrap(), b"la la la");

    // Restarted, it downloads where it now is and isn't moved a second time (no Music/Music).
    m.restart(&[id]);
    let r = finished(&m, id);
    assert_eq!(r.path.as_deref().and_then(Path::parent), Some(files.join("Music").as_path()));

    // A file no category takes (Other) stays where it was saved.
    let other = m.add(new(s.url("/blob.xyz"), &files));
    let r = finished(&m, other);
    assert_eq!((r.category, r.path.as_deref()), (Id::Other, Some(files.join("blob.xyz").as_path())));
}

#[test]
fn a_chosen_folder_a_file_moved_by_hand_and_s31_off_stay_where_they_are() {
    let dir = common::Scratch::new("categories-stay");
    let (_rt, s) = server(&[("a.mp3", b"a"), ("b.mp3", b"b"), ("c.mp3", b"c"), ("d.mp3", b"d")]);
    let files = dir.join("Downloads");
    let m = open(&dir, |_| {});
    // Its folder chosen in New Download or Add Links: it stays there.
    let chosen = dir.join("Chosen");
    std::fs::create_dir_all(&chosen).unwrap();
    let mut add = AddSession::new(&m, vec![PendingLink { url: s.url("/a.mp3"), ..Default::default() }], &chosen, 2, true);
    add.stays = true;
    assert!(matches!(add.step(&m), Step::Done(_)));
    let id = m.rows()[0].id;
    assert_eq!(finished(&m, id).path.as_deref(), Some(chosen.join("a.mp3").as_path()));
    let id = m.add(NewDownload { stays: true, ..new(s.url("/b.mp3"), &files) });
    assert_eq!(finished(&m, id).path.as_deref(), Some(files.join("b.mp3").as_path()));

    // Moved by hand (Move To…), then restarted: it stays where it was put.
    let id = m.add(new(s.url("/c.mp3"), &files));
    at(&m, id, &files.join("Music/c.mp3"));
    std::fs::create_dir_all(dir.join("Mine")).unwrap();
    m.move_file(id, &dir.join("Mine/c.mp3")).unwrap();
    m.restart(&[id]);
    assert_eq!(finished(&m, id).path.as_deref(), Some(dir.join("Mine/c.mp3").as_path()));
    drop(m);

    // S31 off: categories only group the list.
    let m = open(&dir, |c| c.move_finished = false);
    let id = m.add(new(s.url("/d.mp3"), &files));
    let r = finished(&m, id);
    assert_eq!((r.category, r.path.as_deref()), (Id::Builtin(Builtin::Music), Some(files.join("d.mp3").as_path())));
}

#[test]
fn the_page_a_download_came_from_decides_its_category() {
    let dir = common::Scratch::new("categories-page");
    let (_rt, s) = server(&[("talk.mp4", b"video")]);
    let files = dir.join("Downloads");
    let m = open(&dir, |c| c.list.push(Category { sites: vec!["learn.example.edu".into()], ..Category::own("Courses") }));
    let dress = Dress { referer: Some("https://learn.example.edu/week1".into()), ..Dress::default() };
    let id = m.add(NewDownload { dress: Some(dress), ..new(s.url("/talk.mp4"), &files) });
    at(&m, id, &files.join("Courses/talk.mp4"));
}

#[test]
fn an_archive_moves_first_and_unpacks_in_its_categorys_folder() {
    let dir = common::Scratch::new("categories-unpack");
    let fixture = |n: &str| std::fs::read(hd_core::test_crate_dir().join("tests/fixtures/unpack").join(n)).unwrap();
    let (zip, p1, p2, p3) = (fixture("album.zip"), fixture("big.7z.001"), fixture("big.7z.002"), fixture("big.7z.003"));
    let (_rt, s) = server(&[("album.zip", &zip), ("big.7z.001", &p1), ("big.7z.002", &p2), ("big.7z.003", &p3)]);
    let files = dir.join("Downloads");
    let m = open(&dir, |_| {});
    let mut st = m.settings();
    st.unpack.on = true;
    m.set_settings(st);
    let id = m.add(new(s.url("/album.zip"), &files));
    at(&m, id, &files.join("Archives/album.zip"));
    assert_eq!(unpacked(&m, id), files.join("Archives/Album"));

    // A split archive's parts each move there as they finish, and the set waits there for the parts still in the
    // list; it unpacks once, when the last one is in.
    let three = m.add(NewDownload { start: false, ..new(s.url("/big.7z.003"), &files) });
    let two = m.add(NewDownload { start: false, ..new(s.url("/big.7z.002"), &files) });
    let first = m.add(new(s.url("/big.7z.001"), &files));
    at(&m, first, &files.join("Archives/big.7z.001"));
    let until = Instant::now() + Duration::from_secs(30);
    while row(&m, first).status_text != "Waiting for parts 2 and 3" {
        assert!(Instant::now() < until, "part 1 says {:?}", row(&m, first).status_text);
        std::thread::sleep(Duration::from_millis(20));
    }
    m.resume(&[two, three]);
    let into = unpacked(&m, first);
    for n in ["big.7z.001", "big.7z.002", "big.7z.003"] {
        assert!(files.join("Archives").join(n).exists(), "{n} isn't in Archives");
    }
    assert!(into.starts_with(files.join("Archives")), "unpacked into {}", into.display());
}

#[test]
fn a_part_that_finished_before_s31_was_on_doesnt_keep_the_set_waiting() {
    // Part 1 finishes with S31 off and stays in Downloads; S31 goes on, and parts 2 and 3 are kept there by their
    // chosen folder. Part 1 never moves now, so the set unpacks in Downloads, not waiting for part 1 to "arrive".
    let dir = common::Scratch::new("categories-unpack-before");
    let fixture = |n: &str| std::fs::read(hd_core::test_crate_dir().join("tests/fixtures/unpack").join(n)).unwrap();
    let (p1, p2, p3) = (fixture("big.7z.001"), fixture("big.7z.002"), fixture("big.7z.003"));
    let (_rt, s) = server(&[("big.7z.001", &p1), ("big.7z.002", &p2), ("big.7z.003", &p3)]);
    let files = dir.join("Downloads");
    let m = open(&dir, |c| c.move_finished = false);
    let mut st = m.settings();
    st.unpack.on = true;
    m.set_settings(st);
    let first = m.add(new(s.url("/big.7z.001"), &files));
    at(&m, first, &files.join("big.7z.001"));
    // Its finish has run to the end (S31 was asked, then its unpack tried it alone) before S31 goes on: a switch in
    // between moves it after all (the Mac's stand-in, loaded, did that for #425).
    let until = Instant::now() + Duration::from_secs(30);
    while !row(&m, first).unpack_failed || m.unpacking() {
        assert!(Instant::now() < until, "part 1 alone: {:?}", row(&m, first).status_text);
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut st = m.settings();
    st.categories.move_finished = true;
    m.set_settings(st);
    let two = m.add(NewDownload { stays: true, ..new(s.url("/big.7z.002"), &files) });
    at(&m, two, &files.join("big.7z.002"));
    let three = m.add(NewDownload { stays: true, ..new(s.url("/big.7z.003"), &files) });
    at(&m, three, &files.join("big.7z.003"));
    assert_eq!(unpacked(&m, three).parent(), Some(files.as_path()), "{:?}", row(&m, three).status_text);
}

#[test]
fn a_split_archive_whose_parts_lie_apart_unpacks_beside_its_first_part() {
    // Part 1 finishes with S31 off and stays in Downloads; S31 goes on and parts 2 and 3 move to Archives. The set
    // never waits for part 1, already finished elsewhere: it is read where each part lies, beside part 1 (§20).
    let dir = common::Scratch::new("categories-unpack-apart");
    let fixture = |n: &str| std::fs::read(hd_core::test_crate_dir().join("tests/fixtures/unpack").join(n)).unwrap();
    let (p1, p2, p3) = (fixture("big.7z.001"), fixture("big.7z.002"), fixture("big.7z.003"));
    let (_rt, s) = server(&[("big.7z.001", &p1), ("big.7z.002", &p2), ("big.7z.003", &p3)]);
    let files = dir.join("Downloads");
    let m = open(&dir, |c| c.move_finished = false);
    let mut st = m.settings();
    st.unpack.on = true;
    m.set_settings(st);
    let first = m.add(new(s.url("/big.7z.001"), &files));
    at(&m, first, &files.join("big.7z.001"));
    let until = Instant::now() + Duration::from_secs(30);
    while !row(&m, first).unpack_failed || m.unpacking() {
        assert!(Instant::now() < until, "part 1 alone: {:?}", row(&m, first).status_text);
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut st = m.settings();
    st.categories.move_finished = true;
    m.set_settings(st);
    let three = m.add(NewDownload { start: false, ..new(s.url("/big.7z.003"), &files) });
    let two = m.add(new(s.url("/big.7z.002"), &files));
    at(&m, two, &files.join("Archives/big.7z.002"));
    let until = Instant::now() + Duration::from_secs(30);
    while row(&m, two).status_text != "Waiting for part 3" {
        assert!(Instant::now() < until, "part 2 says {:?}", row(&m, two).status_text);
        std::thread::sleep(Duration::from_millis(20));
    }
    m.resume(&[three]);
    at(&m, three, &files.join("Archives/big.7z.003"));
    let into = unpacked(&m, three);
    assert_eq!(into.parent(), Some(files.as_path()), "{:?}", row(&m, three).status_text);
    assert_eq!(std::fs::metadata(into.join("noise.bin")).unwrap().len(), 300_000);
    assert_eq!(row(&m, first).path.as_deref(), Some(files.join("big.7z.001").as_path()), "part 1 never moved");
}

#[test]
fn two_whole_sets_of_one_name_in_two_folders_stay_apart() {
    // A set beside its first part is never mixed with a same-named set elsewhere in the list (§20), nor held back by
    // a same-named part that waits in another folder.
    let dir = common::Scratch::new("categories-unpack-two-sets");
    let fixture = |n: &str| std::fs::read(hd_core::test_crate_dir().join("tests/fixtures/unpack").join(n)).unwrap();
    let (p1, p2, p3) = (fixture("big.7z.001"), fixture("big.7z.002"), fixture("big.7z.003"));
    let (_rt, s) = server(&[("big.7z.001", &p1), ("big.7z.002", &p2), ("big.7z.003", &p3)]);
    let m = open(&dir, |c| c.move_finished = false);
    let mut st = m.settings();
    st.unpack.on = true;
    m.set_settings(st);
    let held = m.add(NewDownload { start: false, ..new(s.url("/big.7z.001"), &dir.join("C")) });
    let mut sets = Vec::new();
    for folder in [dir.join("A"), dir.join("B")] {
        let three = m.add(NewDownload { start: false, ..new(s.url("/big.7z.003"), &folder) });
        let two = m.add(NewDownload { start: false, ..new(s.url("/big.7z.002"), &folder) });
        let first = m.add(new(s.url("/big.7z.001"), &folder));
        at(&m, first, &folder.join("big.7z.001"));
        let until = Instant::now() + Duration::from_secs(30);
        while row(&m, first).status_text != "Waiting for parts 2 and 3" {
            assert!(Instant::now() < until, "part 1 in {} says {:?}", folder.display(), row(&m, first).status_text);
            std::thread::sleep(Duration::from_millis(20));
        }
        m.resume(&[two, three]);
        let into = unpacked(&m, first);
        assert_eq!(into.parent(), Some(folder.as_path()), "{:?}", row(&m, first).status_text);
        sets.push(into);
    }
    assert_ne!(sets[0], sets[1]);
    assert_eq!(row(&m, held).status, Status::Waiting);
}

#[test]
fn a_set_waits_for_a_part_still_moving_away_and_not_for_one_whose_file_is_gone() {
    // Parts 2 and 3 stay in Downloads (their folder was chosen); part 1 is sorted into Archives. In the instant part 1
    // is marked Finished its file is still in Downloads, moving away: Unpack on part 3 waits for it rather than read
    // it from where it is about to leave. Once it has moved, the set unpacks beside part 1, in Archives.
    let dir = common::Scratch::new("categories-unpack-moving");
    let fixture = |n: &str| std::fs::read(hd_core::test_crate_dir().join("tests/fixtures/unpack").join(n)).unwrap();
    let (p1, p2, p3) = (fixture("big.7z.001"), fixture("big.7z.002"), fixture("big.7z.003"));
    let (_rt, s) = server(&[("big.7z.001", &p1), ("big.7z.002", &p2), ("big.7z.003", &p3)]);
    let files = dir.join("Downloads");
    let m = open(&dir, |_| {});
    let two = m.add(NewDownload { stays: true, ..new(s.url("/big.7z.002"), &files) });
    let three = m.add(NewDownload { stays: true, ..new(s.url("/big.7z.003"), &files) });
    finished(&m, two);
    finished(&m, three);
    let seen = std::sync::Arc::new(std::sync::Mutex::new(None));
    let (look, said) = (m.clone(), seen.clone());
    m.on_marked_finished(move |_| {
        look.unpack(&[three]);
        *said.lock().unwrap() = look.rows().into_iter().find(|r| r.id == three).map(|r| r.status_text);
    });
    let first = m.add(new(s.url("/big.7z.001"), &files));
    at(&m, first, &files.join("Archives/big.7z.001"));
    // Its row shows the new place a moment before its move is done.
    finished(&m, first);
    assert_eq!(seen.lock().unwrap().as_deref(), Some("Waiting for part 1"));
    m.unpack(&[three]);
    assert_eq!(unpacked(&m, three).parent(), Some(files.join("Archives").as_path()));

    // A finished part elsewhere whose file is gone is no part: the set waits for it.
    std::fs::remove_file(files.join("Archives/big.7z.001")).unwrap();
    m.unpack(&[three]);
    assert_eq!(row(&m, three).status_text, "Waiting for part 1");
}

#[test]
fn an_early_download_adopted_once_finished_moves_into_its_category() {
    // New Download's early download finished before Download was pressed: S31 moves it then (§21).
    let dir = common::Scratch::new("categories-early");
    let (_rt, s) = server(&[("song.mp3", b"la la la")]);
    let files = dir.join("Downloads");
    std::fs::create_dir_all(&files).unwrap();
    let m = open(&dir, |_| {});
    let token = m.start_early(&s.url("/song.mp3"), &[], &files, Some("song.mp3"));
    let until = Instant::now() + Duration::from_secs(20);
    while !files.join("song.mp3").exists() {
        assert!(Instant::now() < until, "the early download never finished");
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(200));
    let id = m.add(NewDownload { early: Some(token), ..new(s.url("/song.mp3"), &files) });
    at(&m, id, &files.join("Music/song.mp3"));
}

#[test]
fn whether_a_download_moves_is_decided_the_moment_it_finishes() {
    // It finishes with S31 off; S31 goes on in the instant after, before its move would run: it stays (§21).
    let dir = common::Scratch::new("categories-decided-at-finish");
    let (_rt, s) = server(&[("song.mp3", b"la la la")]);
    let files = dir.join("Downloads");
    let m = open(&dir, |c| c.move_finished = false);
    let flip = m.clone();
    m.on_marked_finished(move |_| {
        let mut st = flip.settings();
        st.categories.move_finished = true;
        flip.set_settings(st);
    });
    let id = m.add(new(s.url("/song.mp3"), &files));
    let r = finished(&m, id);
    assert!(m.settings().categories.move_finished, "the hook ran");
    assert_eq!(r.path.as_deref(), Some(files.join("song.mp3").as_path()));
    assert!(!files.join("Music/song.mp3").exists());
}

#[test]
fn a_chosen_folder_is_kept_and_a_blank_one_means_the_usual_folder() {
    let save_to = Path::new("/downloads");
    let chosen = Category { folder: Some("/elsewhere/Plans".into()), ..Category::own("Plans") };
    assert_eq!(chosen.folder(save_to), Path::new("/elsewhere/Plans"));
    let blank = Category { folder: Some("  ".into()), ..Category::own("Plans") };
    assert_eq!(blank.folder(save_to), save_to.join("Plans"));
}

#[test]
fn ones_own_category_is_kept_under_its_trimmed_name() {
    let mut c = Categories::default();
    c.list.push(Category { name: "  Plans ".into(), ..Category::default() });
    let c = c.tidied();
    assert!(c.list.iter().any(|x| x.name == "Plans"), "{:?}", c.list.iter().map(|x| &x.name).collect::<Vec<_>>());
}

#[test]
fn a_name_another_download_holds_in_the_categorys_folder_gets_a_number() {
    let dir = common::Scratch::new("categories-clash");
    let (_rt, s) = server(&[("p.mp3", b"p"), ("q.mp3", b"q")]);
    let files = dir.join("Downloads");
    let music = files.join("Music");
    let m = open(&dir, |_| {});
    // A file still downloading there (its .hdpart) holds the name.
    std::fs::create_dir_all(&music).unwrap();
    std::fs::write(music.join("p.mp3.hdpart"), b"half").unwrap();
    let id = m.add(new(s.url("/p.mp3"), &files));
    at(&m, id, &music.join("p 2.mp3"));
    assert_eq!(std::fs::read(music.join("p.mp3.hdpart")).unwrap(), b"half");

    // So does a download in the list aimed at that name, though it hasn't started (no file, no destination yet).
    let queued = m.add(NewDownload { name: Some("q.mp3".into()), start: false, ..new(s.url("/later.mp3"), &music) });
    let id = m.add(new(s.url("/q.mp3"), &files));
    at(&m, id, &music.join("q 2.mp3"));
    assert!(!music.join("q.mp3").exists());
    assert_eq!(row(&m, queued).status, Status::Waiting);
}

#[test]
fn a_scenario_step_that_fails_fails_its_feature() {
    let dir = common::Scratch::new("categories-scenario");
    let m = open(&dir, |_| {});
    let vars = vec![("DL".to_string(), dir.join("files").display().to_string())];
    let script = "feature Sorted\nsetting move-finished off\nexpect-file nowhere.bin absent\nfeature Missing\nexpect-file nowhere.bin exists\n";
    let results = hd_core::scenario::run(&m, &hd_core::scenario::DirectHost(m.clone()), script, &vars);
    let got: Vec<(&str, bool)> = results.iter().map(|r| (r.name.as_str(), r.passed)).collect();
    assert_eq!(got, [("Sorted", true), ("Missing", false)], "{}", hd_core::scenario::report(&results));
    assert!(!m.settings().categories.move_finished, "the setting step ran");
}

#[test]
fn a_move_never_replaces_a_file_that_came_since_the_check() {
    // Two same-named files sorted at one moment: the second move finds the first one's file and fails, leaving both.
    let dir = common::Scratch::new("categories-no-replace");
    let (a, b, to) = (dir.join("one/a.jpg"), dir.join("two/a.jpg"), dir.join("Pictures/a.jpg"));
    for (p, body) in [(&a, b"first".as_slice()), (&b, b"second".as_slice())] {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    hd_core::names::move_new(&a, &to).unwrap();
    assert!(!a.exists());
    let e = hd_core::names::move_new(&b, &to).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(&to).unwrap(), b"first");
    assert_eq!(std::fs::read(&b).unwrap(), b"second");
}

#[test]
fn ones_own_categorys_folder_stays_inside_the_downloads_folder() {
    let save_to = Path::new("/downloads");
    for name in ["..", "a/b", "/x", "c:\\d"] {
        let folder = Category::own(name).folder(save_to);
        assert_eq!(folder.parent(), Some(save_to), "{name} → {}", folder.display());
    }
}
