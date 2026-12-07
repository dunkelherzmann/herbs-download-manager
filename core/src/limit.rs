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
        // At most a quarter of a second's worth saved up, so the speed stays even.
        budget.0 = (budget.0 + now.duration_since(budget.1).as_secs_f64() * rate).min(rate / 4.0);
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
/// so lifting or raising a limit speeds up connections already waiting (Herbert's fix 9, 2026-12-07).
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
