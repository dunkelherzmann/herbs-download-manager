//! A whole file's download never writes over what isn't its own (bugs.d/H02-transfer-write-safety.md): a file saved
//! under its name while it ran, a running stream's pieces folder; and on Windows its large part file is sparse, so a
//! connection starting halfway doesn't make NTFS write zeros up to there first.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use hd_core::transfer::{self, Control, Outcome, Progress, Request, Tuning};
use hd_core::scratch::Scratch;
use hd_mock::{MockFile, MockServer, pattern};

const MIB: usize = 1024 * 1024;

fn fast() -> Tuning {
    Tuning {
        stall_timeout: Duration::from_secs(30),
        retry_delays: vec![Duration::from_millis(50)],
        tick: Duration::from_millis(100),
        ..Tuning::default()
    }
}

fn request(url: String, dir: &Path, connections: u32) -> Request {
    Request { url, folder: dir.to_path_buf(), connections, connections_per_server: 32, retries: 3, ..Request::default() }
}

fn spawn(req: Request) -> (Control, Arc<Progress>, tokio::task::JoinHandle<Outcome>) {
    let progress = Progress::new();
    let control = transfer::control();
    let task = tokio::spawn({
        let (progress, control) = (progress.clone(), control.clone());
        async move { transfer::download(&hd_core::http::client(), req, fast(), progress, control).await }
    });
    (control, progress, task)
}

async fn finished(task: tokio::task::JoinHandle<Outcome>) -> PathBuf {
    match tokio::time::timeout(Duration::from_secs(60), task).await.expect("the download should end").unwrap() {
        Outcome::Finished(p) => p,
        other => panic!("expected Finished, got {other:?}"),
    }
}

async fn wait_for_bytes(progress: &Progress, n: u64) {
    let until = std::time::Instant::now() + Duration::from_secs(30);
    while progress.downloaded.load(Ordering::SeqCst) < n {
        assert!(std::time::Instant::now() < until, "the download never reached {n} bytes");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn serve(data: &[u8], rate: Option<u64>, stall_after: Option<u64>) -> MockServer {
    let server = MockServer::start().await.unwrap();
    let mut file = MockFile::new(data.to_vec());
    file.rate = rate;
    file.stall_after = stall_after;
    server.put("/f.bin", file);
    server
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_saved_under_its_name_meanwhile_is_kept_and_the_download_is_numbered() {
    let dir = Scratch::dir("safety-appeared");
    let data = pattern(2 * MIB, 3);
    let server = serve(&data, Some(4 * MIB as u64), None).await;
    let (_control, progress, task) = spawn(request(server.url("/f.bin"), &dir, 1));
    wait_for_bytes(&progress, 64 * 1024).await;
    // Another program saves a file under the name the download will take.
    std::fs::write(dir.join("f.bin"), b"someone else's file").unwrap();
    let saved = finished(task).await;
    assert!(std::fs::read(dir.join("f.bin")).unwrap() == b"someone else's file", "the other file was written over");
    assert_eq!(saved, dir.join("f (2).bin"));
    assert!(std::fs::read(&saved).unwrap() == data, "the saved file differs from the server's");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_whole_file_never_takes_the_name_of_a_running_stream() {
    let dir = Scratch::dir("safety-stream");
    // A stream saving as f.bin keeps its pieces in f.bin.hdparts and joins them into f.bin.hdpart at its end.
    let pieces = dir.join("f.bin.hdparts");
    std::fs::create_dir_all(&pieces).unwrap();
    std::fs::write(pieces.join("0-1.part"), b"a piece").unwrap();
    let data = pattern(MIB, 5);
    let server = serve(&data, None, None).await;
    let (_control, _progress, task) = spawn(request(server.url("/f.bin"), &dir, 1));
    let saved = finished(task).await;
    assert_eq!(saved, dir.join("f (2).bin"), "the whole file took the stream's name");
    assert!(std::fs::read(&saved).unwrap() == data, "the saved file differs from the server's");
    assert!(std::fs::read(pieces.join("0-1.part")).unwrap() == b"a piece", "the stream's piece changed");
    assert!(!dir.join("f.bin.hdpart").exists());
}

#[cfg(windows)]
fn is_sparse(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_SPARSE_FILE: u32 = 0x200;
    std::fs::metadata(path).unwrap().file_attributes() & FILE_ATTRIBUTE_SPARSE_FILE != 0
}

#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
async fn windows_a_large_part_file_is_sparse_while_it_downloads() {
    let dir = Scratch::dir("safety-sparse");
    let data = pattern(64 * MIB, 7);
    let server = serve(&data, None, Some(MIB as u64)).await;
    let (control, progress, task) = spawn(request(server.url("/f.bin"), &dir, 1));
    wait_for_bytes(&progress, 256 * 1024).await;
    let part = dir.join("f.bin.hdpart");
    assert!(is_sparse(&part), "the part file isn't sparse");
    control.pause();
    let _ = tokio::time::timeout(Duration::from_secs(30), task).await;
}

#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
async fn windows_a_finished_file_is_not_sparse() {
    let dir = Scratch::dir("safety-unsparse");
    let data = pattern(64 * MIB, 9);
    let server = serve(&data, None, None).await;
    let (_control, _progress, task) = spawn(request(server.url("/f.bin"), &dir, 4));
    let saved = finished(task).await;
    assert!(!is_sparse(&saved), "the finished file is still marked sparse");
    assert!(std::fs::read(&saved).unwrap() == data, "the saved file differs from the server's");
}
