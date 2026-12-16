//! Torrents (Part I §19) between two engines on this computer, with no internet: one shares the fixture's files, the
//! other downloads them. `fixtures/torrent/test.torrent` is "TEST torrent" with three files, 16 KiB pieces, whose
//! bytes `content` makes (a.bin 300,000 bytes, Sub/b.bin 200,000, c.txt 5,000; byte i is (i × 31 + seed) mod 251).

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::Duration;

use hd_core::torrent::{Adding, AfterFinish, Config, Details, Engine, Source, State, Torrent};

const HASH: &str = "cc35ab29073482c16e55c3d3d13ee20e0b1d3e72";
const FILES: [(&str, usize, u32); 3] = [("a.bin", 300_000, 7), ("Sub/b.bin", 200_000, 13), ("c.txt", 5_000, 29)];

/// Free space is pretended for the whole process, so the tests take turns.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn content(len: usize, seed: u32) -> Vec<u8> {
    (0..len).map(|i| ((i as u64 * 31 + u64::from(seed)) % 251) as u8).collect()
}

fn torrent_file() -> Vec<u8> {
    std::fs::read(hd_core::test_crate_dir().join("tests/fixtures/torrent/test.torrent")).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hdm-torrent-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn config(folder: &Path) -> Config {
    Config {
        folder: folder.to_path_buf(),
        listen: SocketAddr::new(Ipv4Addr::LOCALHOST.into(), 0),
        upnp: false,
        dht: false,
        proxy: None,
        download_limit: None,
        upload_limit: None,
        dht_file: None,
    }
}

/// An engine sharing the fixture's files, and where peers reach it.
async fn seeder(name: &str) -> (Engine, Torrent, SocketAddr) {
    let folder = scratch(&format!("{name}-seed"));
    let engine = Engine::start(config(&folder)).await.unwrap();
    let details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    let into = details.folder_in(&folder);
    for (path, len, seed) in FILES {
        let file = into.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content(len, seed)).unwrap();
    }
    let torrent = engine.add(&details, &into, &all(&details), Adding::Existing, false, None).await.unwrap();
    wait_for(&engine, &torrent, "the seeder to check its files", |s| s.finished).await;
    let address = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), engine.port().unwrap());
    (engine, torrent, address)
}

fn all(details: &Details) -> Vec<usize> {
    details.files.iter().map(|f| f.index).collect()
}

async fn wait_for(engine: &Engine, torrent: &Torrent, what: &str, done: impl Fn(&hd_core::torrent::Status) -> bool) {
    let start = std::time::Instant::now();
    loop {
        let s = engine.status(torrent);
        if done(&s) {
            return;
        }
        if start.elapsed() > Duration::from_secs(60) {
            panic!("waited 60 s for {what}; last status {s:?}");
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn assert_file(folder: &Path, path: &str, len: usize, seed: u32) {
    let got = std::fs::read(folder.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert!(got == content(len, seed), "{path} differs from what was shared");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_magnet_link_gets_its_details_from_a_peer_and_finishes() {
    let _turn = TURN.lock().await;
    let (seed, _shared, at) = seeder("magnet").await;
    let folder = scratch("magnet");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let magnet = format!("magnet:?xt=urn:btih:{HASH}&x.pe={at}");
    let details = engine.details(&Source::Magnet(magnet), Duration::from_secs(20)).await.unwrap();
    assert_eq!(details.name, "TEST torrent");
    assert_eq!(details.hash, HASH);
    assert_eq!(details.size(), 505_000);
    assert_eq!(details.pieces, 31);
    let into = details.folder_in(&folder);
    assert_eq!(into, folder.join("TEST torrent"));
    // A limit of 0 is no limit, so taking it off later adds nothing anew.
    let mut torrent = engine.add(&details, &into, &all(&details), Adding::New, false, Some(0)).await.unwrap();
    wait_for(&engine, &torrent, "the download to finish", |s| s.finished).await;
    let status = engine.status(&torrent);
    assert_eq!((status.have, status.pieces_have, status.pieces), (505_000, 31, 31));
    assert_eq!(status.piece_map, vec![true; 31], "the bar has each piece");
    assert!(!engine.set_limit(&mut torrent, None).await.unwrap(), "0 was already no limit");
    for (path, len, s) in FILES {
        assert_file(&into, path, len, s);
    }
    engine.stop().await;
    seed.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_torrent_file_downloads_only_the_files_chosen() {
    let _turn = TURN.lock().await;
    let (seed, _shared, at) = seeder("chosen").await;
    let folder = scratch("chosen");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let mut details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    details.peers = vec![at];
    let into = details.folder_in(&folder);
    // c.txt only (the files' indexes follow the torrent: a.bin 0, Sub/b.bin 1, c.txt 2).
    let mut torrent = engine.add(&details, &into, &[2], Adding::New, false, None).await.unwrap();
    assert_eq!(torrent.size(), 5_000);
    wait_for(&engine, &torrent, "the chosen file", |s| s.finished).await;
    assert_file(&into, "c.txt", 5_000, 29);
    // Finished with only c.txt: it has c.txt's one piece, not all of them.
    let status = engine.status(&torrent);
    assert_eq!((status.pieces_have, status.pieces), (1, 31));
    assert_eq!(status.piece_map.iter().filter(|b| **b).count(), 1);
    assert!(!into.join("a.bin").exists(), "a.bin wasn't chosen but was written");
    // c.txt's first piece is shared with b.bin's end: that end waits in .hdparts, not in b.bin.
    assert!(!into.join("Sub").exists(), "Sub/b.bin wasn't chosen but was written");
    assert!(into.join(hd_core::torrent::PARTS).join("1").exists(), "the shared piece wasn't kept");

    // Ticked while it runs: b.bin is downloaded too, starting from the piece kept.
    assert!(!engine.choose(&mut torrent, &[1, 2]).await.unwrap(), "nothing to check again");
    assert_eq!(torrent.size(), 205_000);
    wait_for(&engine, &torrent, "the file ticked later", |s| s.finished && s.have == 205_000).await;
    assert_file(&into, "Sub/b.bin", 200_000, 13);
    assert!(!into.join("a.bin").exists());
    engine.stop().await;
    seed.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_resumes_from_the_pieces_on_the_disk() {
    let _turn = TURN.lock().await;
    let (seed, _shared, at) = seeder("resume").await;
    let folder = scratch("resume");
    let mut cfg = config(&folder);
    // Slow enough to stop it half way.
    cfg.download_limit = Some(100_000);
    let engine = Engine::start(cfg.clone()).await.unwrap();
    let mut details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    details.peers = vec![at];
    let into = details.folder_in(&folder);
    let torrent = engine.add(&details, &into, &all(&details), Adding::New, false, None).await.unwrap();
    wait_for(&engine, &torrent, "some pieces", |s| s.have >= 160_000).await;
    engine.stop().await;
    drop(engine);

    // The app opens again: the torrent is added again, paused, with no peer to ask.
    let engine = Engine::start(cfg).await.unwrap();
    details.peers.clear();
    let torrent = engine.add(&details, &into, &all(&details), Adding::Existing, true, None).await.unwrap();
    wait_for(&engine, &torrent, "the check of what's on the disk", |s| s.state != State::Checking).await;
    let kept = engine.status(&torrent).have;
    assert!((160_000..505_000).contains(&kept), "kept {kept} bytes");
    engine.stop().await;
    seed.stop().await;
}

/// A torrent's own limit (its Options) holds it back from the start, and lifting it while it runs lets it finish: librqbit
/// takes a torrent's limit only as it's added (the phone's Debian netinst ran at 66 MB/s under a 2 MB/s limit, PR #369).
/// Lifting a paused torrent's limit adds it anew, paused, and its pieces are checked again; Resume during that check
/// must still start it (librqbit's unpause does nothing while the check runs, and the check ends paused).
#[tokio::test(flavor = "multi_thread")]
async fn a_torrent_resumed_while_its_pieces_are_checked_still_starts() {
    let _turn = TURN.lock().await;
    let (seed, _shared, at) = seeder("resume-checking").await;
    let folder = scratch("resume-checking");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let mut details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    details.peers = vec![at];
    let into = details.folder_in(&folder);
    let mut torrent = engine.add(&details, &into, &all(&details), Adding::New, true, None).await.unwrap();
    engine.resume(&mut torrent).await.unwrap();
    wait_for(&engine, &torrent, "the whole torrent", |s| s.finished).await;
    engine.stop().await;
    seed.stop().await;
}

/// Resume never waits for that check (Pause, Remove and Quit stay quick), and a Pause during it keeps the torrent paused.
#[tokio::test(flavor = "multi_thread")]
async fn a_pause_during_the_check_after_resume_keeps_it_paused() {
    let _turn = TURN.lock().await;
    let (seed, _shared, at) = seeder("pause-checking").await;
    let folder = scratch("pause-checking");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let mut details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    details.peers = vec![at];
    let into = details.folder_in(&folder);
    let mut torrent = engine.add(&details, &into, &all(&details), Adding::New, true, None).await.unwrap();
    engine.resume(&mut torrent).await.unwrap();
    assert!(torrent.waiting_to_start(), "Resume during the check leaves its start waiting");
    engine.pause(&torrent).await.unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    let s = engine.status(&torrent);
    // librqbit leaves a check stopped by Pause in its checking state: held all the same, nothing fetched.
    assert!(s.state != State::Running && s.have == 0, "paused during its check, it stays held: {s:?}");
    // bugs.md "a torrent paused during its check keeps a task polling": the start Resume left waiting ends on Pause.
    assert!(!torrent.waiting_to_start(), "Pause left Resume's start waiting on the check");
    engine.resume(&mut torrent).await.unwrap();
    wait_for(&engine, &torrent, "the whole torrent", |s| s.finished).await;
    engine.stop().await;
    seed.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_torrents_own_limit_holds_it_back_and_lifting_it_lets_it_finish() {
    let _turn = TURN.lock().await;
    let (seed, _shared, at) = seeder("own-limit").await;
    let folder = scratch("own-limit");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let mut details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    details.peers = vec![at];
    let into = details.folder_in(&folder);
    let mut torrent = engine.add(&details, &into, &all(&details), Adding::New, false, Some(50_000)).await.unwrap();
    wait_for(&engine, &torrent, "a first piece", |s| s.have > 0).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let held = engine.status(&torrent).have;
    assert!(held < 300_000, "{held} bytes in about 2 s under 50 KB/s");
    assert!(engine.set_limit(&mut torrent, None).await.unwrap(), "added anew");
    wait_for(&engine, &torrent, "the whole torrent", |s| s.finished).await;
    assert!(!engine.set_limit(&mut torrent, None).await.unwrap(), "the same limit changes nothing");
    engine.stop().await;
    seed.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_torrent_added_anew_is_checking_not_failed_to_who_still_holds_the_old_one() {
    let _turn = TURN.lock().await;
    let (seed, _shared, at) = seeder("anew-old").await;
    let folder = scratch("anew-old");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let mut details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    details.peers = vec![at];
    let into = details.folder_in(&folder);
    let mut torrent = engine.add(&details, &into, &all(&details), Adding::New, false, Some(50_000)).await.unwrap();
    wait_for(&engine, &torrent, "a first piece", |s| s.have > 0).await;
    // The list's run loop reads the torrent it holds until the limit change hands it the new one.
    let old = torrent.clone();
    assert!(engine.set_limit(&mut torrent, None).await.unwrap(), "added anew");
    let s = engine.status(&old);
    assert_eq!(s.state, State::Checking, "the one taken out reads as being checked, not as failed");
    assert!(!s.finished);
    // It leads to the new one, also after that one was taken out in turn: the list's loop takes it from there when
    // the change gave up waiting, and Remove takes the one in the engine.
    assert!(engine.set_limit(&mut torrent, Some(50_000)).await.unwrap(), "added anew once more");
    let new = old.successor().expect("the one added in its place");
    wait_for(&engine, &new, "a piece of the new one", |s| s.state == State::Running && s.have > 0).await;
    engine.remove(old, false).await.unwrap();
    assert!(matches!(engine.status(&torrent).state, State::Failed(_)), "Remove on the old copy took the new one out");
    engine.stop().await;
    seed.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pause_while_it_is_taken_out_and_added_anew_pauses_the_new_one() {
    let _turn = TURN.lock().await;
    let (seed, shared, at) = seeder("anew-mid").await;
    let folder = scratch("anew-mid");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let mut details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    details.peers = vec![at];
    let into = details.folder_in(&folder);
    let mut torrent = engine.add(&details, &into, &all(&details), Adding::New, false, Some(20_000)).await.unwrap();
    wait_for(&engine, &torrent, "a first piece", |s| s.have > 0).await;
    // Pause reaches the copy the list still holds, after the limit change read "not paused" and before the new one
    // is in the engine.
    let old = torrent.clone();
    let (anew, _) = tokio::join!(engine.set_limit(&mut torrent, Some(40_000)), engine.pause(&old));
    assert!(anew.unwrap(), "added anew");
    // (A check stopped by Pause stays in its checking state: what the seeder sent is the ground truth.)
    let sent = seed.status(&shared).uploaded;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let (s, sent_now) = (engine.status(&torrent), seed.status(&shared).uploaded);
    assert!(s.state != State::Running && sent_now <= sent + 16_384, "it went on while paused: the seeder sent {sent} then {sent_now}; {s:?}");
    engine.resume(&mut torrent).await.unwrap();
    wait_for(&engine, &torrent, "the whole torrent", |s| s.finished).await;
    engine.stop().await;
    seed.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sharing_stops_at_ratio_one() {
    let _turn = TURN.lock().await;
    let (seed, shared, at) = seeder("ratio").await;
    assert!(!seed.stop_sharing_if_done(&shared, AfterFinish::ShareToRatio, 0).await, "nothing sent yet");
    let folder = scratch("ratio");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let mut details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    details.peers = vec![at];
    let torrent = engine.add(&details, &details.folder_in(&folder), &all(&details), Adding::New, false, None).await.unwrap();
    wait_for(&engine, &torrent, "the download to finish", |s| s.finished).await;
    let sent = seed.status(&shared).uploaded;
    assert!(sent >= 505_000, "the seeder sent {sent} bytes");
    assert!(!seed.stop_sharing_if_done(&shared, AfterFinish::ShareUntilStopped, sent).await);
    assert!(seed.stop_sharing_if_done(&shared, AfterFinish::ShareToRatio, sent).await);
    assert_eq!(seed.status(&shared).state, State::Paused);
    engine.stop().await;
    seed.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn not_enough_space_fails_before_starting() {
    let _turn = TURN.lock().await;
    let folder = scratch("space");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    let into = details.folder_in(&folder);
    hd_core::disk::pretend_free_space(Some(1_000));
    let added = engine.add(&details, &into, &all(&details), Adding::New, false, None).await;
    hd_core::disk::pretend_free_space(None);
    let Err(problem) = added else { panic!("added with 1,000 bytes free") };
    assert!(problem.contains("Not enough space"), "{problem}");
    assert!(!into.join("a.bin").exists());
    engine.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_torrent_file_says_so() {
    let engine = Engine::start(config(&scratch("damaged"))).await.unwrap();
    let mut bytes = torrent_file();
    bytes.truncate(bytes.len() / 2);
    let Err(problem) = engine.details(&Source::File(bytes), Duration::from_secs(5)).await else { panic!("read") };
    assert_eq!(problem, "The torrent file is damaged");
    engine.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_magnet_link_no_peer_answers_gives_up() {
    let engine = Engine::start(config(&scratch("nobody"))).await.unwrap();
    let magnet = Source::Magnet(format!("magnet:?xt=urn:btih:{HASH}"));
    let Err(problem) = engine.details(&magnet, Duration::from_secs(2)).await else { panic!("no peer, but details") };
    assert_eq!(problem, "No peer sent the torrent's details: try again later");
    engine.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_already_in_the_folder_is_never_overwritten() {
    let _turn = TURN.lock().await;
    let folder = scratch("in-use");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    let into = details.folder_in(&folder);
    std::fs::create_dir_all(&into).unwrap();
    std::fs::write(into.join("c.txt"), "TEST my own notes").unwrap();
    // Chosen or not: a file not chosen that is on the disk would be written in place.
    for chosen in [all(&details), vec![0]] {
        let added = engine.add(&details, &into, &chosen, Adding::New, false, None).await;
        let Err(problem) = added else { panic!("added over a file already there") };
        assert_eq!(details.in_use(&into), vec![into.join("c.txt")]);
        assert!(problem.contains("c.txt"), "{problem}");
        assert_eq!(std::fs::read_to_string(into.join("c.txt")).unwrap(), "TEST my own notes");
    }
    engine.stop().await;
}

/// A bencoded torrent with two files at these paths, five bytes each (the piece hash is never checked here).
fn torrent_with(paths: &[&[&str]]) -> Vec<u8> {
    let s = |t: &str| format!("{}:{t}", t.len());
    let files: String = paths
        .iter()
        .map(|p| format!("d6:lengthi5e4:pathl{}ee", p.iter().map(|c| s(c)).collect::<String>()))
        .collect();
    let mut out = format!("d4:infod5:filesl{files}e4:name{}12:piece lengthi16384e6:pieces20:", s("TEST odd names")).into_bytes();
    out.extend([0u8; 20]);
    out.extend(b"ee");
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_name_cannot_leave_the_torrents_folder() {
    let _turn = TURN.lock().await;
    let folder = scratch("odd-names");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let torrent = torrent_with(&[&["C:evil.txt"], &["Sub", "CON"], &["a:stream"]]);
    let details = engine.details(&Source::File(torrent), Duration::from_secs(5)).await.unwrap();
    let paths: Vec<Vec<String>> = details.files.iter().map(|f| f.path.clone()).collect();
    // As every file's name is fitted (§5.6): no drive, stream or device name reaches the disk.
    assert_eq!(paths, [vec!["C_evil.txt"], vec!["Sub", "CON_"], vec!["a_stream"]]);
    engine.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_longer_than_the_torrent_says_is_not_shared() {
    let _turn = TURN.lock().await;
    let folder = scratch("longer");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    let into = details.folder_in(&folder);
    std::fs::create_dir_all(&into).unwrap();
    std::fs::write(into.join("c.txt"), vec![b'x'; 6_000]).unwrap();
    let added = engine.add(&details, &into, &[2], Adding::Existing, false, None).await;
    let Err(problem) = added else { panic!("shared a file longer than the torrent's") };
    assert!(problem.contains("c.txt"), "{problem}");
    assert_eq!(std::fs::metadata(into.join("c.txt")).unwrap().len(), 6_000);
    engine.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_files_that_would_share_one_name_make_it_damaged() {
    let _turn = TURN.lock().await;
    let folder = scratch("same-name");
    let engine = Engine::start(config(&folder)).await.unwrap();
    // "a:b" is fitted to "a_b"; "Notes" and "notes" are one file on the Mac's and Windows' disks.
    // A file can't also be a folder of another.
    for paths in [&[&["a:b"][..], &["a_b"]][..], &[&["Notes"], &["notes"]], &[&["a"], &["a", "b"]]] {
        let details = engine.details(&Source::File(torrent_with(paths)), Duration::from_secs(5)).await;
        let Err(problem) = details else { panic!("{paths:?} gave details") };
        assert_eq!(problem, "The torrent file is damaged");
    }
    engine.stop().await;
}

/// bugs.md "Torrents: a part removed when its file appears from elsewhere": Sub/b.bin isn't chosen, so the end of it
/// that shares a piece with c.txt waits in `.hdparts`. Another program then puts a file of b.bin's size (all zeros) in
/// its place, and b.bin is chosen: the part goes, so the shared piece is checked again and fetched, and b.bin ends
/// with the torrent's bytes rather than the other program's zeros.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_put_in_place_by_another_program_is_checked_again_when_chosen() {
    let _turn = TURN.lock().await;
    let (seed, _shared, at) = seeder("elsewhere").await;
    let folder = scratch("elsewhere");
    let engine = Engine::start(config(&folder)).await.unwrap();
    let mut details = engine.details(&Source::File(torrent_file()), Duration::from_secs(5)).await.unwrap();
    details.peers = vec![at];
    let into = details.folder_in(&folder);
    let mut torrent = engine.add(&details, &into, &[2], Adding::New, false, None).await.unwrap();
    wait_for(&engine, &torrent, "c.txt", |s| s.finished).await;
    assert!(into.join(hd_core::torrent::PARTS).join("1").exists(), "the shared piece wasn't kept");
    std::fs::create_dir_all(into.join("Sub")).unwrap();
    std::fs::write(into.join("Sub/b.bin"), vec![0u8; 200_000]).unwrap();
    assert!(engine.choose(&mut torrent, &[1, 2]).await.unwrap(), "b.bin's part went, so it was checked again");
    wait_for(&engine, &torrent, "b.bin", |s| s.finished && s.have == 205_000).await;
    assert_file(&into, "Sub/b.bin", 200_000, 13);
    assert_file(&into, "c.txt", 5_000, 29);
    engine.stop().await;
    seed.stop().await;
}

#[test]
fn a_torrent_files_details_are_read_without_asking_anyone() {
    let details = Details::from_file(&torrent_file()).unwrap();
    assert_eq!((details.name.as_str(), details.hash.as_str()), ("TEST torrent", HASH));
    assert_eq!((details.size(), details.pieces, details.files.len()), (505_000, 31, 3));
    assert_eq!(details.files[1].path, ["Sub", "b.bin"]);
    assert!(Details::from_file(b"d8:announce3:abce").is_err());
}

// The download list (Part I §19): a torrent is a download like any other, run on the Manager's own engine.

use hd_core::manager::{Manager, NewDownload, Row, Status};

/// A list in `dir` whose engine listens on 127.0.0.1 only, with S5 and S25 as given.
fn list(dir: &Path, speed_limit: Option<u64>, after: AfterFinish) -> Manager {
    let m = Manager::open(&dir.join("data")).unwrap();
    m.torrents_local_only();
    let mut s = m.settings();
    s.speed_limit = speed_limit;
    s.torrents.after_finish = after;
    m.set_settings(s);
    m
}

fn add(m: &Manager, link: &str, folder: &Path) -> u64 {
    m.add(NewDownload { url: link.into(), folder: folder.to_path_buf(), connections: 1, connections_per_server: 1, start: true, ..Default::default() })
}

fn row(m: &Manager, id: u64) -> Row {
    m.rows().into_iter().find(|r| r.id == id).expect("its row")
}

fn wait_row(m: &Manager, id: u64, what: &str, done: impl Fn(&Row) -> bool) -> Row {
    let start = std::time::Instant::now();
    loop {
        let r = row(m, id);
        if done(&r) {
            return r;
        }
        if start.elapsed() > Duration::from_secs(60) {
            panic!("waited 60 s for {what}; last row {r:?}");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn a_magnet_link_in_the_list_finishes_pauses_and_shares() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _turn = rt.block_on(TURN.lock());
    let (seed, _shared, at) = rt.block_on(seeder("list"));
    let dir = scratch("list");
    let folder = dir.join("Downloads");
    let m = list(&dir, Some(100_000), AfterFinish::ShareUntilStopped);
    let id = add(&m, &format!("magnet:?xt=urn:btih:{HASH}&dn=TEST%20torrent&x.pe={at}"), &folder);
    assert_eq!(row(&m, id).name, "TEST torrent");
    let r = wait_row(&m, id, "some of it", |r| r.downloaded > 0);
    assert_eq!((r.size, r.mirrors_text.as_str()), (Some(505_000), ""));
    assert!(r.connections_text.starts_with("1 peer ("), "one seeder: {}", r.connections_text);
    m.pause(&[id]);
    let paused = wait_row(&m, id, "the pause", |r| r.status == Status::Paused);
    let view = m.torrent(id).expect("its torrent view");
    assert_eq!((view.hash.as_str(), view.pieces, view.files.len()), (HASH, 31, 3));
    std::thread::sleep(Duration::from_millis(600));
    assert!(row(&m, id).downloaded <= paused.downloaded + 16_384, "it went on while paused");
    let mut s = m.settings();
    s.speed_limit = None;
    m.set_settings(s);
    m.resume(&[id]);
    let done = wait_row(&m, id, "the finish", |r| r.status == Status::Finished);
    assert_eq!((done.downloaded, done.path.clone()), (505_000, Some(folder.join("TEST torrent"))));
    assert!(done.status_text.starts_with("Sharing"), "{}", done.status_text);
    for (path, len, s) in FILES {
        assert_file(&folder.join("TEST torrent"), path, len, s);
    }
    assert!(m.torrent(id).unwrap().sharing);
    m.stop_sharing(id);
    assert!(!m.torrent(id).unwrap().sharing);
    assert!(m.quit(Duration::from_secs(5)));
    rt.block_on(seed.stop());
}

/// bugs.md "Torrents: a Pause as a piece is checked loses that piece": librqbit takes a piece out of its in-flight
/// list before it checks it, and a Pause in between drops it from the queue (the download stops at 96% with no
/// peers), or a Pause just after it counts the piece as had but not in its file (Finished with 16 KB short). Slow
/// reads keep each piece's check long, so most Pauses here land in it; it still finishes with every byte counted.
#[test]
fn a_torrent_paused_as_its_pieces_are_checked_finishes_with_every_byte() {
    struct Fast;
    impl Drop for Fast {
        fn drop(&mut self) {
            hd_core::torrent::slow_reads(0);
        }
    }
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _turn = rt.block_on(TURN.lock());
    let _fast = Fast;
    let (seed, _shared, at) = rt.block_on(seeder("pauses"));
    let dir = scratch("pauses");
    let folder = dir.join("Downloads");
    let m = list(&dir, Some(100_000), AfterFinish::StopAtOnce);
    let id = add(&m, &format!("magnet:?xt=urn:btih:{HASH}&x.pe={at}"), &folder);
    let mut pauses = 0;
    for _ in 0..5 {
        let before = wait_row(&m, id, "more of it", |r| r.status == Status::Finished || (r.downloaded > 0 && r.status == Status::Downloading));
        if before.status == Status::Finished {
            break;
        }
        hd_core::torrent::slow_reads(400);
        std::thread::sleep(Duration::from_millis(700));
        m.pause(&[id]);
        let paused = wait_row(&m, id, "the pause", |r| matches!(r.status, Status::Paused | Status::Finished));
        hd_core::torrent::slow_reads(0);
        if paused.status == Status::Finished {
            break;
        }
        pauses += 1;
        m.resume(&[id]);
    }
    assert!(pauses >= 3, "it finished after {pauses} pauses, too soon to test them");
    let mut s = m.settings();
    s.speed_limit = None;
    m.set_settings(s);
    let done = wait_row(&m, id, "the finish", |r| r.status == Status::Finished);
    assert_eq!(done.downloaded, 505_000);
    for (path, len, s) in FILES {
        assert_file(&folder.join("TEST torrent"), path, len, s);
    }
    assert!(m.quit(Duration::from_secs(5)));
    rt.block_on(seed.stop());
}

#[test]
fn a_torrent_restarted_downloads_again_and_one_deleted_goes_to_the_trash() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _turn = rt.block_on(TURN.lock());
    let (seed, _shared, at) = rt.block_on(seeder("restart"));
    let dir = scratch("restart");
    let folder = dir.join("Downloads");
    let trash = dir.join("Trash");
    std::fs::create_dir_all(&trash).unwrap();
    let m = list(&dir, None, AfterFinish::StopAtOnce);
    m.use_trash_folder(&trash);
    let magnet = format!("magnet:?xt=urn:btih:{HASH}&x.pe={at}");
    let id = add(&m, &magnet, &folder);
    wait_row(&m, id, "the finish", |r| r.status == Status::Finished);
    // The same torrent added again is the one in the list.
    assert!(matches!(m.add_or_mirror(NewDownload { url: magnet.clone(), folder: folder.clone(), ..Default::default() }),
        hd_core::manager::Added::MirrorOf(i) if i == id));
    std::fs::write(folder.join("TEST torrent/c.txt"), b"spoilt").unwrap();
    m.restart(&[id]);
    wait_row(&m, id, "the finish after the restart", |r| r.status == Status::Finished && r.finished.is_some());
    assert_file(&folder.join("TEST torrent"), "c.txt", 5_000, 29);
    // Only some files: choosing another of a finished one downloads it.
    let kept = m.remove(&[id], true);
    assert!(kept.is_empty(), "left behind: {kept:?}");
    assert!(!folder.join("TEST torrent").exists());
    assert!(std::fs::read_dir(&trash).unwrap().count() > 0, "nothing went to the Trash");
    assert!(m.quit(Duration::from_secs(5)));
    rt.block_on(seed.stop());
}

#[test]
fn a_finished_torrent_given_another_file_downloads_it() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _turn = rt.block_on(TURN.lock());
    let (seed, _shared, at) = rt.block_on(seeder("choose"));
    let dir = scratch("choose");
    let folder = dir.join("Downloads");
    let m = list(&dir, None, AfterFinish::StopAtOnce);
    let details = m.torrent_details(&format!("magnet:?xt=urn:btih:{HASH}&x.pe={at}")).unwrap();
    let id = m.add_torrent(hd_core::manager::NewTorrent { details, folder: folder.clone(), chosen: Some(vec![2]), start: true, existing: false });
    let r = wait_row(&m, id, "c.txt", |r| r.status == Status::Finished);
    assert_eq!(r.downloaded, 5_000);
    assert!(!folder.join("TEST torrent/a.bin").exists());
    m.choose_torrent_files(id, &[0, 2]).unwrap();
    let r = wait_row(&m, id, "a.bin too", |r| r.status == Status::Finished);
    assert_eq!(r.downloaded, 305_000);
    assert_file(&folder.join("TEST torrent"), "a.bin", 300_000, 7);
    let view = m.torrent(id).unwrap();
    assert_eq!(view.files.iter().filter(|f| f.chosen).count(), 2);
    assert!(m.quit(Duration::from_secs(5)));
    rt.block_on(seed.stop());
}

/// A torrent added to share existing files sends them to a peer; choosing its files again doesn't count what it
/// sent twice, and Restart puts the original files in the Trash rather than deleting them.
#[test]
fn a_torrent_sharing_his_own_files_counts_what_it_sent_once_and_restart_trashes_them() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _turn = rt.block_on(TURN.lock());
    let leech_dir = scratch("own-leech");
    let leech = rt.block_on(Engine::start(config(&leech_dir))).unwrap();
    let leech_details = rt.block_on(leech.details(&Source::File(torrent_file()), Duration::from_secs(5))).unwrap();
    let leeching = rt
        .block_on(leech.add(&leech_details, &leech_details.folder_in(&leech_dir), &all(&leech_details), Adding::New, false, None))
        .unwrap();
    let at = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), leech.port().unwrap());
    let dir = scratch("own");
    let folder = dir.join("Downloads");
    for (path, len, seed) in FILES {
        let file = folder.join("TEST torrent").join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content(len, seed)).unwrap();
    }
    std::fs::write(dir.join("TEST.torrent"), torrent_file()).unwrap();
    let trash = dir.join("Trash");
    std::fs::create_dir_all(&trash).unwrap();
    let m = list(&dir, None, AfterFinish::ShareUntilStopped);
    m.use_trash_folder(&trash);
    let file = dir.join("TEST.torrent");
    let mut details = m.torrent_details(&format!("file://{}", file.display())).unwrap();
    assert_eq!(m.torrent_details(file.to_str().unwrap()).unwrap().hash, HASH);
    assert_eq!(m.torrent_details_read(HASH).map(|d| d.files.len()), Some(3));
    details.peers = vec![at];
    let id = m.add_torrent(hd_core::manager::NewTorrent { details, folder: folder.clone(), chosen: None, start: true, existing: true });
    rt.block_on(wait_for(&leech, &leeching, "the peer to get every file", |s| s.finished));
    let start = std::time::Instant::now();
    while m.torrent(id).unwrap().uploaded < 505_000 {
        assert!(start.elapsed() < Duration::from_secs(30), "sent only {}", m.torrent(id).unwrap().uploaded);
        std::thread::sleep(Duration::from_millis(100));
    }
    // Its sharing loop reads what it sent once a second.
    std::thread::sleep(Duration::from_millis(1500));
    let sent = m.torrent(id).unwrap().uploaded;
    m.choose_torrent_files(id, &[0, 1, 2]).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let view = m.torrent(id).unwrap();
    assert!(view.uploaded <= sent + 16_384, "sent {sent}, then {} with nothing more sent", view.uploaded);
    assert!(view.sharing, "choosing the same files stopped its sharing");
    assert!(view.ratio >= 1.0, "ratio {}", view.ratio);
    // What it sent is kept when the app quits sharing, and its window still reads from its .torrent file.
    assert!(m.quit(Duration::from_secs(5)));
    drop(m);
    let m = list(&dir, None, AfterFinish::ShareUntilStopped);
    m.use_trash_folder(&trash);
    let kept = m.torrent(id).expect("its window after the app is opened again");
    assert!(kept.uploaded >= sent && kept.uploaded <= sent + 16_384, "sent {sent}, kept {}", kept.uploaded);
    assert!(kept.files.iter().all(|f| f.chosen && f.have == f.size), "{:?}", kept.files);
    assert!(!kept.sharing);
    // A finished torrent out of the engine has every piece on the Download window's bar.
    assert_eq!(kept.piece_map, vec![true; 31], "the bar of a finished torrent not running");
    m.restart(&[id]);
    assert!(trash.join("TEST torrent").join("a.bin").exists(), "the original files didn't go to the Trash");
    assert!(m.quit(Duration::from_secs(5)));
    rt.block_on(leech.stop());
}

/// A list in a fresh folder that already holds the fixture's files, as my own, and its `.torrent` file.
fn his_files(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = scratch(name);
    let folder = dir.join("Downloads");
    for (path, len, seed) in FILES {
        let file = folder.join("TEST torrent").join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content(len, seed)).unwrap();
    }
    std::fs::write(dir.join("TEST.torrent"), torrent_file()).unwrap();
    let trash = dir.join("Trash");
    std::fs::create_dir_all(&trash).unwrap();
    (dir, folder, trash)
}

/// bugs.md "Delete for Good erases files that existed before the torrent was added": a torrent added to share
/// the original files sends its files to the Trash, as on Restart; other torrents' files are still erased.
#[test]
fn delete_for_good_sends_files_he_had_before_the_torrent_to_the_trash() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _turn = rt.block_on(TURN.lock());
    let (dir, folder, trash) = his_files("good-his");
    let m = list(&dir, None, AfterFinish::StopAtOnce);
    m.use_trash_folder(&trash);
    let details = m.torrent_details(dir.join("TEST.torrent").to_str().unwrap()).unwrap();
    let id = m.add_torrent(hd_core::manager::NewTorrent { details, folder: folder.clone(), chosen: None, start: false, existing: true });
    assert!(m.torrent(id).unwrap().piece_map.is_empty(), "an unfinished torrent out of the engine has no bar");
    m.resume(&[id]);
    wait_row(&m, id, "the check of the original files", |r| r.status == Status::Finished);
    let kept = m.remove_for_good(&[id]);
    assert!(kept.is_empty(), "left behind: {kept:?}");
    assert!(!folder.join("TEST torrent").exists(), "the original files stayed in the folder");
    assert_file(&trash.join("TEST torrent"), "a.bin", 300_000, 7);
    assert!(m.quit(Duration::from_secs(5)));
}

/// A peer at a new address that passes everything on to `to` once `gate` is open, holding each connection until then.
async fn gated(to: SocketAddr, gate: tokio::sync::watch::Receiver<bool>) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let at = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut inbound, _)) = listener.accept().await {
            let mut gate = gate.clone();
            tokio::spawn(async move {
                let _ = gate.wait_for(|open| *open).await;
                if let Ok(mut outbound) = tokio::net::TcpStream::connect(to).await {
                    let _ = tokio::io::copy_bidirectional(&mut inbound, &mut outbound).await;
                }
            });
        }
    });
    at
}

/// bugs.md "files chosen while a magnet link waits for its details are forgotten": the run writes back only what it
/// owns, so a choice made while it asked a peer for the details holds.
#[test]
fn files_chosen_while_a_magnet_link_waits_for_its_details_are_kept() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _turn = rt.block_on(TURN.lock());
    let (seed, _shared, seeding) = rt.block_on(seeder("waits"));
    // The peer answers only once the gate opens: until then the run waits for the details.
    let (open, gate) = tokio::sync::watch::channel(false);
    let at = rt.block_on(gated(seeding, gate));
    let dir = scratch("waits");
    let folder = dir.join("Downloads");
    let m = list(&dir, None, AfterFinish::StopAtOnce);
    let id = add(&m, &format!("magnet:?xt=urn:btih:{HASH}&x.pe={at}"), &folder);
    std::thread::sleep(Duration::from_millis(500));
    assert!(m.torrent(id).is_none(), "its details came through a closed gate");
    m.choose_torrent_files(id, &[2]).unwrap();
    open.send_replace(true);
    let done = wait_row(&m, id, "c.txt alone", |r| r.status == Status::Finished);
    assert_eq!(done.downloaded, 5_000, "the files chosen while it waited were forgotten");
    assert!(!folder.join("TEST torrent/a.bin").exists());
    assert!(m.quit(Duration::from_secs(5)));
    rt.block_on(seed.stop());
}

/// bugs.md "Pause right after a file choice can pause the old torrent": a change that adds it to the engine anew (its
/// own limit here, as a file choice can) and a Pause at once pause the torrent now in the engine.
#[test]
fn a_pause_right_after_it_is_added_anew_pauses_the_new_torrent() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _turn = rt.block_on(TURN.lock());
    let (seed, shared, at) = rt.block_on(seeder("anew-pause"));
    let dir = scratch("anew-pause");
    let folder = dir.join("Downloads");
    let m = list(&dir, Some(60_000), AfterFinish::StopAtOnce);
    let id = add(&m, &format!("magnet:?xt=urn:btih:{HASH}&x.pe={at}"), &folder);
    wait_row(&m, id, "some of it", |r| r.downloaded > 0 && r.status == Status::Downloading);
    let have = |m: &Manager| m.torrent(id).map_or(0, |v| v.files.iter().map(|f| f.have).sum::<u64>());
    for limit in [50_000, 40_000, 30_000] {
        m.set_speed_limit(id, Some(limit));
        m.pause(&[id]);
        wait_row(&m, id, "the pause", |r| r.status == Status::Paused);
        let (paused, sent) = (have(&m), seed.status(&shared).uploaded);
        std::thread::sleep(Duration::from_millis(1500));
        // What the seeder sent is the ground truth: `have` also grows when a check counts the pieces on disk (a
        // Pause during the new torrent's check reads 0 and then all it had: 1 of 200 runs under load).
        let (now, sent_now) = (have(&m), seed.status(&shared).uploaded);
        assert!(sent_now <= sent + 16_384, "it went on while paused (limit {limit}): has {paused} then {now}, the seeder sent {sent} then {sent_now}");
        m.resume(&[id]);
        wait_row(&m, id, "the resume", |r| r.status == Status::Downloading);
    }
    assert!(m.quit(Duration::from_secs(5)));
    rt.block_on(seed.stop());
}
