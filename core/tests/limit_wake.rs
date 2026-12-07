//! Connections asleep under a speed limit wake when the limit changes (bugs.d/mdm-fixes.md): lifting or raising the
//! limit used to leave them sleeping out a wait worked out at the old rate. The clock is tokio's paused one, so the
//! times below are exact.

use hd_core::limit::{Limiter, pay};
use std::sync::Arc;
use tokio::time::{Duration, Instant, sleep};

/// Starts a connection that has just received `bytes` under `limits` and returns when it went back to receiving.
fn receive(limits: Vec<Arc<Limiter>>, bytes: usize) -> tokio::task::JoinHandle<Instant> {
    tokio::spawn(async move {
        pay(&limits, bytes).await;
        Instant::now()
    })
}

#[tokio::test(start_paused = true)]
async fn lifting_the_limit_wakes_a_sleeping_connection() {
    let limit = Arc::new(Limiter::new(Some(1000)));
    let start = Instant::now();
    let conn = receive(vec![limit.clone()], 10_000); // 10 s of waiting at 1 KB/s
    sleep(Duration::from_secs(1)).await;
    limit.set_rate(None);
    let back = conn.await.unwrap();
    assert_eq!(back - start, Duration::from_secs(1), "it slept on after the limit was lifted");
}

#[tokio::test(start_paused = true)]
async fn raising_the_limit_counts_the_rest_at_the_new_rate() {
    let limit = Arc::new(Limiter::new(Some(1000)));
    let start = Instant::now();
    let conn = receive(vec![limit.clone()], 10_000);
    sleep(Duration::from_secs(1)).await;
    // 9,000 bytes still owed; at 100 KB/s that is 90 ms, not the 9 s left at the old rate.
    limit.set_rate(Some(100_000));
    let back = conn.await.unwrap() - start;
    assert!(back >= Duration::from_millis(1089) && back <= Duration::from_millis(1091), "{back:?}");
}

#[tokio::test(start_paused = true)]
async fn many_sleeping_connections_owe_only_what_is_unpaid() {
    // Eight connections, 16 KB each, at 1 KB/s: the last would wait 128 s. Two seconds in, the limit goes to
    // 63 KB/s: 126 KB is still owed in all, so the last one is back about 2 s later, not 126 s.
    let limit = Arc::new(Limiter::new(Some(1000)));
    let start = Instant::now();
    let conns: Vec<_> = (0..8).map(|_| receive(vec![limit.clone()], 16_000)).collect();
    sleep(Duration::from_secs(2)).await;
    limit.set_rate(Some(63_000));
    let mut last = Duration::ZERO;
    for c in conns {
        last = last.max(c.await.unwrap() - start);
    }
    assert!(last >= Duration::from_millis(3900) && last <= Duration::from_millis(4100), "{last:?}");
}

#[tokio::test(start_paused = true)]
async fn a_change_to_one_limit_leaves_the_other_in_force() {
    // All downloads' limit and the download's own: lifting the first still leaves the second's wait.
    let all = Arc::new(Limiter::new(Some(1000)));
    let own = Arc::new(Limiter::new(Some(2000)));
    let start = Instant::now();
    let conn = receive(vec![all.clone(), own.clone()], 10_000); // 10 s under `all`, 5 s under `own`
    sleep(Duration::from_secs(1)).await;
    all.set_rate(None);
    let back = conn.await.unwrap() - start;
    assert_eq!(back, Duration::from_secs(5));
}

#[tokio::test(start_paused = true)]
async fn an_unchanged_limit_is_slept_out() {
    let limit = Arc::new(Limiter::new(Some(1000)));
    let start = Instant::now();
    let back = receive(vec![limit], 2000).await.unwrap() - start;
    assert_eq!(back, Duration::from_secs(2));
}
