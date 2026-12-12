//! Auto speed-up under a speed limit (bugs.d/bugs-w4-speedup-under-limit.md): a download held at its limit can't get
//! faster with more connections, so it keeps the four it starts with. It used to add one about every minute, as the
//! speed's ups and downs under a limit read as the tenth it wants.

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use hd_core::limit::Limiter;
use hd_core::transfer::{self, Request, Tuning};
use hd_mock::{MockFile, MockServer, pattern};

const KIB: usize = 1024;

#[tokio::test(flavor = "multi_thread")]
async fn under_a_speed_limit_auto_speed_up_adds_no_connection() {
    // The server answers as fast as the machine goes; the limit gives 400 KB/s. Periods of half a second, so the
    // limit's lumps (a quarter second saved up) swing the speed the way they do in the app.
    let server = MockServer::start().await.unwrap();
    let data = pattern(3 * 1024 * KIB, 60);
    server.put("/held.bin", MockFile::new(data.clone()));
    let dir = common::Scratch::new("speed-up-held");
    let limit = Arc::new(Limiter::new(Some(400 * KIB as u64)));
    let req = Request {
        url: server.url("/held.bin"),
        folder: dir.to_path_buf(),
        connections: 16,
        connections_per_server: 32,
        retries: 5,
        limits: vec![limit],
        ..Request::default()
    };
    let tuning = Tuning { tick: Duration::from_millis(100), speed_up_every: Some(Duration::from_millis(500)), ..Tuning::default() };
    let progress = transfer::Progress::new();
    let outcome = tokio::time::timeout(
        Duration::from_secs(60),
        transfer::download(&hd_core::http::client(), req, tuning, progress.clone(), transfer::control()),
    )
    .await
    .expect("the download should end");
    let transfer::Outcome::Finished(path) = outcome else { panic!("expected Finished, got {outcome:?}") };
    assert_eq!(std::fs::read(path).unwrap(), data);
    assert_eq!(progress.peak.load(Ordering::SeqCst), 4, "none added while the limit held it");
    assert_eq!(progress.using.load(Ordering::SeqCst), 4);
    // Its last period may read as not held (connections out of ranges as it ends wait less: Windows' runner, #444),
    // so only "not adding" is certain there.
    assert_ne!(progress.speed_up.load(Ordering::SeqCst), transfer::SPEED_UP_ADDING);
}

#[tokio::test(flavor = "multi_thread")]
async fn once_the_speed_limit_is_lifted_auto_speed_up_adds_connections_again() {
    // Each connection gets 256 KiB/s from the server; the limit, 400 KB/s, holds four back. Lifted after 3 s, each one
    // added makes it faster again.
    let server = MockServer::start().await.unwrap();
    let data = pattern(8 * 1024 * KIB, 61);
    let mut file = MockFile::new(data.clone());
    file.rate = Some(256 * KIB as u64);
    server.put("/lifted.bin", file);
    let dir = common::Scratch::new("speed-up-lifted");
    let limit = Arc::new(Limiter::new(Some(400 * KIB as u64)));
    let req = Request {
        url: server.url("/lifted.bin"),
        folder: dir.to_path_buf(),
        connections: 16,
        connections_per_server: 32,
        retries: 5,
        limits: vec![limit.clone()],
        ..Request::default()
    };
    let tuning = Tuning { tick: Duration::from_millis(100), speed_up_every: Some(Duration::from_millis(500)), ..Tuning::default() };
    let progress = transfer::Progress::new();
    let lift = tokio::spawn({
        let progress = progress.clone();
        async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let held = progress.peak.load(Ordering::SeqCst);
            limit.set_rate(None);
            held
        }
    });
    let outcome = tokio::time::timeout(
        Duration::from_secs(60),
        transfer::download(&hd_core::http::client(), req, tuning, progress.clone(), transfer::control()),
    )
    .await
    .expect("the download should end");
    let transfer::Outcome::Finished(path) = outcome else { panic!("expected Finished, got {outcome:?}") };
    assert_eq!(std::fs::read(path).unwrap(), data);
    assert_eq!(lift.await.unwrap(), 4, "none added while the limit held it");
    assert!(progress.peak.load(Ordering::SeqCst) > 4, "added once it was lifted");
}

#[tokio::test(flavor = "multi_thread")]
async fn with_no_limit_set_auto_speed_up_still_adds_connections() {
    // The app always hands a download both limits (all downloads' and its own), most often with no rate set. Each
    // connection gets 2 MiB/s from the server, so each one added makes it faster: passing through limits that hold
    // nothing must not read as being held. 2 MiB/s, not less: a fast line makes many chunks a second to pay.
    let server = MockServer::start().await.unwrap();
    let data = pattern(48 * 1024 * KIB, 62);
    let mut file = MockFile::new(data.clone());
    file.rate = Some(2 * 1024 * KIB as u64);
    server.put("/free.bin", file);
    let dir = common::Scratch::new("speed-up-free");
    let req = Request {
        url: server.url("/free.bin"),
        folder: dir.to_path_buf(),
        connections: 16,
        connections_per_server: 32,
        retries: 5,
        limits: vec![Arc::new(Limiter::new(None)), Arc::new(Limiter::new(None))],
        ..Request::default()
    };
    let tuning = Tuning { tick: Duration::from_millis(100), speed_up_every: Some(Duration::from_millis(500)), ..Tuning::default() };
    let progress = transfer::Progress::new();
    let outcome = tokio::time::timeout(
        Duration::from_secs(60),
        transfer::download(&hd_core::http::client(), req, tuning, progress.clone(), transfer::control()),
    )
    .await
    .expect("the download should end");
    let transfer::Outcome::Finished(path) = outcome else { panic!("expected Finished, got {outcome:?}") };
    assert_eq!(std::fs::read(path).unwrap(), data);
    assert!(progress.peak.load(Ordering::SeqCst) > 4, "added while each made it faster");
    assert_ne!(progress.speed_up.load(Ordering::SeqCst), transfer::SPEED_UP_LIMITED);
}
