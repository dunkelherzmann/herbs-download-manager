//! A server that turns a request away with 429 or 503 and says when to come back (Retry-After, in seconds or as a
//! date) is asked again then, not after the fixed wait (bugs.d/mdm-fixes.md). The server here is a small one of
//! its own: each request gets the answer its number says, and the time it came is kept.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use hd_core::scratch::Scratch;
use hd_core::transfer::{self, Outcome, Progress, Request, Tuning};
use hd_mock::pattern;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// How the server answers one request.
#[derive(Clone)]
enum Answer {
    /// Turned away with this status line and Retry-After value.
    Refuse(&'static str, String),
    /// The range asked for (or the whole file), cut after this many bytes.
    Cut(usize),
    /// The range asked for, in full.
    Serve,
}

struct Server {
    url: String,
    times: Arc<Mutex<Vec<Instant>>>,
}

/// Answers request N with `answers[N]`, and every later one with the last.
async fn server(data: Arc<Vec<u8>>, answers: Vec<Answer>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/f.bin", listener.local_addr().unwrap());
    let times = Arc::new(Mutex::new(Vec::new()));
    let kept = times.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else { return };
            let n = {
                let mut t = kept.lock().unwrap();
                t.push(Instant::now());
                t.len() - 1
            };
            let answer = answers[n.min(answers.len() - 1)].clone();
            let data = data.clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let mut chunk = [0u8; 1024];
                while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut chunk).await {
                        Ok(0) | Err(_) => return,
                        Ok(k) => buf.extend_from_slice(&chunk[..k]),
                    }
                }
                let head = String::from_utf8_lossy(&buf).to_ascii_lowercase();
                let len = data.len();
                let from = head
                    .lines()
                    .find_map(|l| l.strip_prefix("range: bytes="))
                    .and_then(|r| r.split('-').next())
                    .and_then(|a| a.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                let body = &data[from..];
                let send = match answer {
                    Answer::Refuse(status, after) => {
                        let reply = format!("HTTP/1.1 {status}\r\nRetry-After: {after}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        let _ = stream.write_all(reply.as_bytes()).await;
                        return;
                    }
                    Answer::Cut(n) => n.min(body.len()),
                    Answer::Serve => body.len(),
                };
                let reply = format!(
                    "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nETag: \"one\"\r\nContent-Range: bytes {from}-{}/{len}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    len - 1,
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes()).await;
                let _ = stream.write_all(&body[..send]).await;
            });
        }
    });
    Server { url, times }
}

/// Downloads with waits far longer than the test's: only a Retry-After can bring the next request in time.
async fn download(url: String, dir: &std::path::Path) -> Outcome {
    let tuning = Tuning {
        retry_delays: vec![Duration::from_secs(120)],
        refusal_wait: Duration::from_secs(120),
        tick: Duration::from_millis(100),
        ..Tuning::default()
    };
    let req = Request { url, folder: dir.to_path_buf(), connections: 1, connections_per_server: 1, retries: 5, ..Request::default() };
    let client = hd_core::http::client();
    let task = transfer::download(&client, req, tuning, Progress::new(), transfer::control());
    tokio::time::timeout(Duration::from_secs(20), task).await.expect("the server's Retry-After was not followed")
}

fn http_date(t: SystemTime) -> String {
    let secs = t.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // Civil date from days since 1970 (Howard Hinnant's civil_from_days).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let names = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let weekday = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][(days % 7) as usize];
    format!("{weekday}, {day:02} {} {year} {:02}:{:02}:{:02} GMT", names[month as usize - 1], rest / 3600, rest / 60 % 60, rest % 60)
}

fn gap(server: &Server, a: usize, b: usize) -> Duration {
    let t = server.times.lock().unwrap();
    t[b] - t[a]
}

#[tokio::test(flavor = "multi_thread")]
async fn a_first_answer_of_503_with_retry_after_in_seconds_is_asked_again_then() {
    let dir = Scratch::dir("retry-after-first");
    let data = Arc::new(pattern(256 * 1024, 1));
    let server = server(data.clone(), vec![Answer::Refuse("503 Service Unavailable", "1".into()), Answer::Serve]).await;
    let outcome = download(server.url.clone(), &dir).await;
    assert!(matches!(&outcome, Outcome::Finished(p) if std::fs::read(p).unwrap() == *data), "{outcome:?}");
    let waited = gap(&server, 0, 1);
    assert!(waited >= Duration::from_millis(900), "asked again after {waited:?}, before the server's second was up");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_429_with_retry_after_as_a_date_is_asked_again_at_that_time() {
    let dir = Scratch::dir("retry-after-date");
    let data = Arc::new(pattern(256 * 1024, 2));
    let at = http_date(SystemTime::now() + Duration::from_secs(3));
    let server = server(data.clone(), vec![Answer::Refuse("429 Too Many Requests", at), Answer::Serve]).await;
    let outcome = download(server.url.clone(), &dir).await;
    assert!(matches!(&outcome, Outcome::Finished(p) if std::fs::read(p).unwrap() == *data), "{outcome:?}");
    // The date has whole seconds: the wait is between one and three of them.
    let waited = gap(&server, 0, 1);
    assert!(waited >= Duration::from_millis(900), "asked again after {waited:?}, before the server's date");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_turned_away_midway_comes_back_when_the_server_says() {
    let dir = Scratch::dir("retry-after-midway");
    let data = Arc::new(pattern(1024 * 1024, 3));
    // The first answer is cut short; asked for the rest, the server says to come back in a second.
    let server = server(
        data.clone(),
        vec![Answer::Cut(64 * 1024), Answer::Refuse("503 Service Unavailable", "1".into()), Answer::Serve],
    )
    .await;
    // Retries after a cut connection come at once here; the refusal is what the test is about.
    let tuning = Tuning {
        retry_delays: vec![Duration::from_millis(50)],
        refusal_wait: Duration::from_secs(120),
        tick: Duration::from_millis(100),
        ..Tuning::default()
    };
    let req = Request { url: server.url.clone(), folder: dir.to_path_buf(), connections: 1, connections_per_server: 1, retries: 5, ..Request::default() };
    let client = hd_core::http::client();
    let task = transfer::download(&client, req, tuning, Progress::new(), transfer::control());
    let outcome = tokio::time::timeout(Duration::from_secs(20), task).await.expect("the server's Retry-After was not followed");
    assert!(matches!(&outcome, Outcome::Finished(p) if std::fs::read(p).unwrap() == *data), "{outcome:?}");
    let waited = gap(&server, 1, 2);
    assert!(waited >= Duration::from_millis(900), "asked again after {waited:?}, before the server's second was up");
}
