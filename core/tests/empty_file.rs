//! Empty files and ranges the server can't serve (SPECIFICATION.md §10): a 0-byte file answers every range with 416
//! (S3 does), so the first request asks again without one; a 416 on a resumed range means the file changed.

mod common;

use std::time::Duration;

use hd_core::transfer::{self, Outcome, Progress, Request, Tuning};
use hd_mock::{MockFile, MockServer, pattern};

fn request(url: String, dir: &std::path::Path, connections: u32) -> Request {
    Request { url, folder: dir.to_path_buf(), name: None, connections, connections_per_server: 32, retries: 1, ..Request::default() }
}

fn fast() -> Tuning {
    Tuning { stall_timeout: Duration::from_millis(500), retry_delays: vec![Duration::from_millis(50)], ..Tuning::default() }
}

async fn run(req: Request) -> Outcome {
    tokio::time::timeout(Duration::from_secs(30), transfer::download(&hd_core::http::client(), req, fast(), Progress::new(), transfer::control()))
        .await
        .expect("the download should end")
}

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_file_downloads() {
    let s = MockServer::start().await.unwrap();
    s.put("/empty.txt", MockFile::new(Vec::new()));
    let dir = common::Scratch::new("empty-file");
    match run(request(s.url("/empty.txt"), &dir, 4)).await {
        Outcome::Finished(path) => {
            assert_eq!(path.file_name().unwrap(), "empty.txt");
            assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        }
        other => panic!("expected Finished, got {other:?}"),
    }
    // Asked with a range first, then once without.
    assert_eq!(s.ranges("/empty.txt"), vec![Some("bytes=0-".to_string()), None]);
}

/// A 416 for a range of a file the download already knows: the file is shorter now, so it changed on the server.
#[tokio::test(flavor = "multi_thread")]
async fn a_416_on_a_resumed_range_reads_file_changed() {
    let s = MockServer::start().await.unwrap();
    let data = pattern(4 * 1024 * 1024, 5);
    let mut f = MockFile::new(data);
    f.rate = Some(1024 * 1024);
    s.put("/shrinks.bin", f);
    let dir = common::Scratch::new("empty-file-416");
    let state = dir.join("state.json");
    let req = Request { state_file: Some(state.clone()), ..request(s.url("/shrinks.bin"), &dir, 1) };
    let control = transfer::control();
    let progress = Progress::new();
    let (r, p, c) = (req.clone(), progress.clone(), control.clone());
    let task = tokio::spawn(async move { transfer::download(&hd_core::http::client(), r, fast(), p, c).await });
    while progress.downloaded.load(std::sync::atomic::Ordering::SeqCst) < 512 * 1024 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    control.pause();
    assert!(matches!(task.await.unwrap(), Outcome::Paused));
    // Now the file is a few bytes long and the server kept its ETag (as some do): If-Range still matches, and the
    // range the download goes on from is past the file's end.
    s.update("/shrinks.bin", |f| {
        f.data = std::sync::Arc::new(b"tiny".to_vec());
        f.rate = None;
    });
    match run(req).await {
        Outcome::Failed(msg) => assert!(msg.contains("changed on the server"), "{msg}"),
        other => panic!("expected Failed, got {other:?}"),
    }
}
