//! Speed limits (S5 for all downloads, and the Options tab's limit for one): a shared budget of bytes per second
//! that every connection under it draws from.

use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant; // tokio's, so the tests can pause the clock; the same as std's outside them

/// A budget of bytes per second. A connection that has received a chunk takes its size from the budget and
/// sleeps off any debt, so all connections under one limit share it, whatever their number. Zero is no limit.
#[derive(Debug)]
pub struct Limiter {
    rate: AtomicU64,
    /// Bytes that may still pass now (negative: owed), and when it was last topped up.
    budget: Mutex<(f64, Instant)>,
    /// Counts the rate's changes, so connections asleep under the old rate wake and count their wait again.
    changes: watch::Sender<u64>,
}

impl Default for Limiter {
    fn default() -> Self {
        Limiter::new(None)
    }
}

impl Limiter {
    pub fn new(rate: Option<u64>) -> Limiter {
        Limiter {
            rate: AtomicU64::new(rate.unwrap_or(0)),
            budget: Mutex::new((0.0, Instant::now())),
            changes: watch::Sender::new(0),
        }
    }

    /// Bytes per second, or `None` for no limit.
    pub fn rate(&self) -> Option<u64> {
        Some(self.rate.load(Ordering::SeqCst)).filter(|&r| r > 0)
    }

    pub fn set_rate(&self, rate: Option<u64>) {
        // The rate and the budget change together under the lock, so `charge` never sees one without the other.
        {
            let mut budget = self.budget.lock().unwrap();
            self.rate.store(rate.unwrap_or(0), Ordering::SeqCst);
            *budget = (0.0, Instant::now());
        }
        self.changes.send_modify(|n| *n += 1);
    }

    /// Takes `bytes` from the budget and returns how long to wait before receiving more.
    pub fn take(&self, bytes: usize) -> Duration {
        self.charge(bytes).1
    }

    /// `take`, and the rate the bytes were charged at (zero: no limit).
    fn charge(&self, bytes: usize) -> (f64, Duration) {
        let mut budget = self.budget.lock().unwrap();
        let rate = self.rate.load(Ordering::SeqCst);
        if rate == 0 {
            return (0.0, Duration::ZERO);
        }
        let rate = rate as f64;
        let now = Instant::now();
        // At most a quarter of a second's worth saved up, so the speed stays even, and only while in use: a limit left
        // idle (S5 lives as long as the app) gave a new download a quarter second on top of its first second's rate,
        // which read as 3.6 MB/s under 3 MB/s (bugs.md, 2026-12-12). Idle is counted from when what was owed was
        // paid off, not from the last charge: a connection's next chunk arriving after a long wait still counts.
        let since = now.duration_since(budget.1).as_secs_f64();
        let free = since - (-budget.0).max(0.0) / rate;
        let most = if free <= 0.25 { rate / 4.0 } else { 0.0 };
        budget.0 = (budget.0 + since * rate).min(most);
        budget.1 = now;
        budget.0 -= bytes as f64;
        let wait = if budget.0 >= 0.0 { Duration::ZERO } else { Duration::from_secs_f64(-budget.0 / rate) };
        (rate, wait)
    }
}

/// One limit's part of a chunk's wait: the bytes the chunk still owes it, at which rate, and until when.
struct Debt {
    bytes: f64,
    rate: f64,
    until: Instant,
    change: u64,
}

type Changed<'a> = Pin<Box<dyn Future<Output = Result<(), watch::error::RecvError>> + Send + 'a>>;

/// Pays a received chunk of `bytes` to every limit and sleeps until the slowest has been paid. A limit changed during
/// the sleep wakes it: what the chunk still owes that limit is counted again at the new rate (nothing once lifted),
/// so lifting or raising a limit speeds up connections already waiting (dunkelherzmann's fix 9, 2026-12-07).
pub async fn pay(limits: &[Arc<Limiter>], bytes: usize) {
    let mut seen: Vec<watch::Receiver<u64>> = limits.iter().map(|l| l.changes.subscribe()).collect();
    let mut debts: Vec<Debt> = limits
        .iter()
        .zip(&mut seen)
        .map(|(l, rx)| {
            // The change count first: a change after it wakes the sleep below, whatever rate `charge` saw.
            let change = *rx.borrow_and_update();
            let (rate, wait) = l.charge(bytes);
            Debt { bytes: bytes as f64, rate, change, until: Instant::now() + wait }
        })
        .collect();
    loop {
        let Some(until) = debts.iter().map(|d| d.until).max().filter(|&u| u > Instant::now()) else {
            return;
        };
        let mut waits: Vec<Changed> = seen.iter_mut().map(|rx| Box::pin(rx.changed()) as Changed).collect();
        let changed = poll_fn(|cx| {
            for w in &mut waits {
                if let Poll::Ready(r) = w.as_mut().poll(cx) {
                    return Poll::Ready(r.is_ok());
                }
            }
            Poll::Pending
        });
        let woke = tokio::select! {
            _ = tokio::time::sleep_until(until) => false,
            ok = changed => ok,
        };
        drop(waits);
        if !woke {
            return;
        }
        let now = Instant::now();
        for ((l, rx), d) in limits.iter().zip(&mut seen).zip(&mut debts) {
            let change = *rx.borrow_and_update();
            if change == d.change {
                continue;
            }
            // Connections under one limit queue behind each other, so the time left covers this chunk and those
            // ahead of it: only the part not yet paid, at most the chunk itself, is still this chunk's.
            let left = d.until.saturating_duration_since(now).as_secs_f64() * d.rate;
            d.bytes = d.bytes.min(left);
            d.change = change;
            // Nothing owed is nothing to charge: a charge of 0 would still wait behind the others' debt.
            let (rate, wait) = if d.bytes > 0.0 {
                l.charge(d.bytes.ceil() as usize)
            } else {
                (l.rate.load(Ordering::SeqCst) as f64, Duration::ZERO)
            };
            d.rate = rate;
            d.until = now + wait;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_limit_never_waits() {
        let l = Limiter::new(None);
        assert_eq!(l.take(10_000_000), Duration::ZERO);
    }

    /// What `conns` connections taking `chunk`-byte chunks as fast as `limit` lets them get through in each of their
    /// first `secs` seconds (tokio's clock, stopped by the caller).
    async fn first_seconds(limit: &Arc<Limiter>, conns: usize, chunk: usize, secs: u64) -> Vec<u64> {
        let through = Arc::new(Mutex::new(vec![0u64; secs as usize]));
        let start = Instant::now();
        let tasks: Vec<_> = (0..conns)
            .map(|_| {
                let (limit, through) = (limit.clone(), through.clone());
                tokio::spawn(async move {
                    loop {
                        crate::limit::pay(std::slice::from_ref(&limit), chunk).await;
                        let second = start.elapsed().as_secs() as usize;
                        match through.lock().unwrap().get_mut(second) {
                            Some(n) => *n += chunk as u64,
                            None => return,
                        }
                    }
                })
            })
            .collect();
        for t in tasks {
            t.await.unwrap();
        }
        through.lock().unwrap().clone()
    }

    #[tokio::test(start_paused = true)]
    async fn a_download_started_under_an_idle_limit_gets_no_more_than_the_limit_in_its_first_second() {
        // W1's Windows check (bugs.md, 2026-12-12): with S5 at 3,000,000 B/s, a 1 GB download read 3.6 MB/s a few seconds
        // in, then 3.0. S5's limiter lives as long as the app: idle before the download, it had saved up a quarter
        // second, which came in on top of the first second's 3 MB.
        let limit = Arc::new(Limiter::new(Some(3_000_000)));
        tokio::time::sleep(Duration::from_secs(60)).await;
        let chunk = 16 * 1024;
        let seconds = first_seconds(&limit, 4, chunk, 5).await;
        for (second, &n) in seconds.iter().enumerate() {
            // Each connection's chunk is charged as it is let through, so one chunk each may run ahead of the rate.
            assert!(n <= 3_000_000 + 4 * chunk as u64, "second {second}: {n} bytes ({seconds:?})");
            assert!(n >= 3_000_000 - 4 * chunk as u64, "second {second}: {n} bytes ({seconds:?})");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn one_connection_whose_chunks_wait_long_still_gets_the_whole_limit() {
        // One connection at 100 KB/s with 64 KB chunks waits 640 ms after each; the 50 ms its next chunk takes to
        // arrive is time the limit was free, which it must still make up for, or the download runs 7% under the limit.
        let limit = Arc::new(Limiter::new(Some(100_000)));
        let start = Instant::now();
        let mut through = 0u64;
        while start.elapsed() < Duration::from_secs(20) {
            tokio::time::sleep(Duration::from_millis(50)).await;
            pay(std::slice::from_ref(&limit), 64 * 1024).await;
            through += 64 * 1024;
        }
        let rate = through as f64 / start.elapsed().as_secs_f64();
        assert!(rate >= 98_000.0, "{rate:.0} B/s under 100 KB/s");
    }

    #[tokio::test(start_paused = true)]
    async fn connections_in_use_keep_a_quarter_second_saved_up() {
        // The saved-up quarter second evens out connections under one limit while they are taking from it; a pause
        // shorter than a quarter second is still made up for.
        let l = Limiter::new(Some(1000));
        assert_eq!(l.take(0), Duration::ZERO);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(l.take(200), Duration::ZERO, "the 200 ms it waited are saved up");
        // No more than a quarter second: 200 ms and 200 ms more save 250 bytes, so 500 bytes wait 250 ms.
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(l.take(0), Duration::ZERO);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(l.take(500), Duration::from_millis(250));
    }

    #[tokio::test(start_paused = true)]
    async fn a_limit_left_idle_once_its_debt_is_paid_saves_nothing() {
        // 1,500 bytes owe 1.5 s; idle 10 s past that, the next 1,000 bytes wait their whole second.
        let l = Limiter::new(Some(1000));
        assert_eq!(l.take(1500), Duration::from_millis(1500));
        tokio::time::sleep(Duration::from_millis(11_500)).await;
        assert_eq!(l.take(1000), Duration::from_secs(1));
    }

    #[test]
    fn debt_is_paid_at_the_rate() {
        let l = Limiter::new(Some(1000));
        let wait = l.take(2000);
        assert!(
            wait > Duration::from_millis(1900) && wait <= Duration::from_millis(2000),
            "{wait:?}"
        );
        // A second connection under the same limit waits behind the first.
        assert!(l.take(1000) > Duration::from_millis(2900));
        l.set_rate(None);
        assert_eq!(l.take(1000), Duration::ZERO);
    }
}
