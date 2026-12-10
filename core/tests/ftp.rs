//! FTP downloads (SPECIFICATION.md §8.1): an ftp:// link downloads over one connection, signs in as anonymous or
//! with the link's or the session's user name, continues by REST after a pause or a dropped connection, and asks for
//! a sign-in when the server refuses the login. A small FTP server here serves them; nothing goes to the internet.

mod common;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use hd_core::transfer::{self, Outcome, Progress, Request, Tuning};
use hd_mock::ftp::{Config, FtpFile, FtpServer};
use hd_mock::pattern;

fn request(url: String, dir: &std::path::Path) -> Request {
    Request { url, folder: dir.to_path_buf(), name: None, connections: 8, connections_per_server: 8, retries: 2, ..Request::default() }
}

fn fast() -> Tuning {
    Tuning { stall_timeout: Duration::from_millis(800), retry_delays: vec![Duration::from_millis(50)], save_interval: Duration::from_millis(50), ..Tuning::default() }
}

async fn run(req: Request, progress: Arc<Progress>) -> Outcome {
    tokio::time::timeout(Duration::from_secs(30), transfer::download(&hd_core::http::client(), req, fast(), progress, transfer::control()))
        .await
        .expect("the download should end")
}

fn one_file(path: &str, data: Vec<u8>) -> Config {
    Config { files: HashMap::from([(path.to_string(), FtpFile { data: Arc::new(data), mdtm: Some("20240102030405") })]), ..Config::default() }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ftp_link_downloads_as_anonymous_with_the_servers_date() {
    let data = pattern(700 * 1024, 3);
    let s = FtpServer::start(one_file("/pub/Read me.bin", data.clone()));
    let dir = common::Scratch::new("ftp-anonymous");
    let progress = Progress::new();
    let req = Request { keep_server_date: true, ..request(s.url("/pub/Read%20me.bin"), &dir) };
    match run(req, progress.clone()).await {
        Outcome::Finished(path) => {
            assert_eq!(path.file_name().unwrap(), "Read me.bin");
            assert_eq!(std::fs::read(&path).unwrap(), data);
            let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
            // 2024-01-02 03:04:05 UTC.
            assert_eq!(modified.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs(), 1_704_164_645);
        }
        other => panic!("expected Finished, got {other:?}"),
    }
    assert_eq!(s.commands("USER"), ["USER anonymous"]);
    assert_eq!(s.commands("TYPE"), ["TYPE I"], "binary, so nothing is changed on the way");
    assert_eq!(progress.size(), Some(data.len() as u64));
    assert!(progress.resumable.load(Ordering::SeqCst));
    assert_eq!(progress.downloaded.load(Ordering::SeqCst), data.len() as u64);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_paused_ftp_download_continues_where_it_stopped() {
    let data = pattern(2 * 1024 * 1024, 9);
    let mut config = one_file("/big.bin", data.clone());
    config.rate = Some(1024 * 1024);
    let s = FtpServer::start(config);
    let dir = common::Scratch::new("ftp-resume");
    let req = Request { state_file: Some(dir.join("state.json")), ..request(s.url("/big.bin"), &dir) };
    let (control, progress) = (transfer::control(), Progress::new());
    let (r, p, c) = (req.clone(), progress.clone(), control.clone());
    let task = tokio::spawn(async move { transfer::download(&hd_core::http::client(), r, fast(), p, c).await });
    let until = std::time::Instant::now() + Duration::from_secs(20);
    while progress.downloaded.load(Ordering::SeqCst) < 400 * 1024 {
        assert!(std::time::Instant::now() < until, "only {} bytes came in 20 s", progress.downloaded.load(Ordering::SeqCst));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    control.pause();
    assert_eq!(task.await.unwrap(), Outcome::Paused);
    let kept = progress.downloaded.load(Ordering::SeqCst);
    assert!(dir.join("big.bin.hdpart").exists() || std::fs::read_dir(&*dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".hdpart")));

    s.config.lock().unwrap().rate = None;
    match run(req, Progress::new()).await {
        Outcome::Finished(path) => assert_eq!(std::fs::read(&path).unwrap(), data),
        other => panic!("expected Finished, got {other:?}"),
    }
    let rests = s.commands("REST");
    let offset: u64 = rests.last().expect("the second run asks for the rest").trim_start_matches("REST ").parse().unwrap();
    assert!(offset > 0 && offset <= kept, "continued from {offset}, {kept} were in");
    assert!(!dir.join("state.json").exists(), "the resume state goes once the file is named");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_ftp_connection_continues_by_rest_in_the_same_run() {
    let data = pattern(1024 * 1024, 21);
    let mut config = one_file("/f.bin", data.clone());
    config.drop_after = Some(300 * 1024);
    let s = FtpServer::start(config);
    let dir = common::Scratch::new("ftp-dropped");
    match run(request(s.url("/f.bin"), &dir), Progress::new()).await {
        Outcome::Finished(path) => assert_eq!(std::fs::read(&path).unwrap(), data),
        other => panic!("expected Finished, got {other:?}"),
    }
    assert_eq!(s.retrs.load(Ordering::SeqCst), 2);
    let offset: u64 = s.commands("REST").last().expect("the second try continues").trim_start_matches("REST ").parse().unwrap();
    assert!(offset > 0 && offset <= 300 * 1024, "continued from {offset}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_ftp_login_asks_for_a_sign_in_and_one_given_is_used() {
    let data = pattern(64 * 1024, 5);
    let mut config = one_file("/private/f.bin", data.clone());
    config.login = Some(("herb".to_string(), "s3cret".to_string()));
    let s = FtpServer::start(config);
    let dir = common::Scratch::new("ftp-login");
    let progress = Progress::new();
    match run(request(s.url("/private/f.bin"), &dir), progress.clone()).await {
        Outcome::Failed(msg) => assert!(transfer::is_login_needed(&msg), "{msg}"),
        other => panic!("expected Failed, got {other:?}"),
    }
    assert_eq!(progress.needs_login.lock().unwrap().as_deref(), Some("127.0.0.1"));
    assert_eq!(s.commands("PASS").len(), 1, "a refused login isn't tried again and again");

    // The sign-in the app asked for, kept for the session.
    let vault = Arc::new(hd_core::vault::Vault::default());
    vault.remember_for_session(hd_core::vault::SignIn { site: "127.0.0.1".into(), user: "herb".into(), password: "s3cret".into(), ..Default::default() });
    match run(Request { vault, ..request(s.url("/private/f.bin"), &dir) }, Progress::new()).await {
        Outcome::Finished(path) => assert_eq!(std::fs::read(&path).unwrap(), data),
        other => panic!("expected Finished, got {other:?}"),
    }

    // A user name and password in the link itself.
    let link = format!("ftp://herb:s3cret@127.0.0.1:{}/private/f.bin", s.port);
    let dir2 = common::Scratch::new("ftp-login-link");
    assert!(matches!(run(request(link, &dir2), Progress::new()).await, Outcome::Finished(_)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_ftp_file_fails_with_the_servers_answer_and_isnt_retried() {
    let s = FtpServer::start(one_file("/there.bin", vec![1, 2, 3]));
    let dir = common::Scratch::new("ftp-missing");
    match run(request(s.url("/gone.bin"), &dir), Progress::new()).await {
        Outcome::Failed(msg) => assert!(msg.contains("550"), "{msg}"),
        other => panic!("expected Failed, got {other:?}"),
    }
    assert_eq!(s.commands("USER").len(), 1, "a missing file isn't tried again");
    assert_eq!(std::fs::read_dir(&*dir).unwrap().count(), 0, "nothing is left in the folder");
}

#[tokio::test(flavor = "multi_thread")]
async fn adding_an_ftp_link_shows_its_name_and_size() {
    let s = FtpServer::start(one_file("/a/b%c.iso", pattern(5000, 1)));
    let vault = hd_core::vault::Vault::default();
    let probe = hd_core::ftp::probe(&s.url("/a/b%25c.iso"), &vault).await.unwrap();
    assert_eq!((probe.name.as_str(), probe.size, probe.resumable, probe.page), ("b%c.iso", Some(5000), true, false));
    let err = hd_core::ftp::probe(&s.url("/a/none.iso"), &vault).await.unwrap_err();
    assert!(err.contains("550"), "{err}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_silent_after_the_login_fails_in_time_and_pauses_at_once() {
    let mut config = one_file("/f.bin", pattern(1000, 1));
    config.silent_after_login = true;
    let s = FtpServer::start(config);
    let dir = common::Scratch::new("ftp-silent");
    let tuning = Tuning { first_answer_timeout: Duration::from_millis(400), ..fast() };
    let req = Request { retries: 1, ..request(s.url("/f.bin"), &dir) };
    let outcome = tokio::time::timeout(Duration::from_secs(10), transfer::download(&hd_core::http::client(), req.clone(), tuning.clone(), Progress::new(), transfer::control()))
        .await
        .expect("a silent server doesn't hold the download");
    assert!(matches!(&outcome, Outcome::Failed(m) if m.contains("answer")), "{outcome:?}");

    let control = transfer::control();
    let c = control.clone();
    let task = tokio::spawn(async move { transfer::download(&hd_core::http::client(), req, Tuning { first_answer_timeout: Duration::from_secs(60), ..fast() }, Progress::new(), c).await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    control.pause();
    let paused = tokio::time::timeout(Duration::from_secs(3), task).await.expect("Pause stops it at once").unwrap();
    assert_eq!(paused, Outcome::Paused);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_whole_file_whose_226_never_comes_finishes() {
    let data = pattern(200 * 1024, 4);
    let mut config = one_file("/f.bin", data.clone());
    config.no_226 = true;
    let s = FtpServer::start(config);
    let dir = common::Scratch::new("ftp-no-226");
    match run(request(s.url("/f.bin"), &dir), Progress::new()).await {
        Outcome::Finished(path) => assert_eq!(std::fs::read(&path).unwrap(), data),
        other => panic!("expected Finished, got {other:?}"),
    }
    assert_eq!(s.retrs.load(Ordering::SeqCst), 1, "not asked for again");
}
