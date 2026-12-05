//! Work on a thread (`hdm_app::work`): an answer is never lost, whenever it arrives between the window's looks.

use hdm_app::work::Job;
use std::sync::mpsc::{TryRecvError, channel};
use std::time::{Duration, Instant};

/// Looks until the job has something to say.
fn settled<T: Send + 'static>(job: &Job<T>) -> Result<T, TryRecvError> {
    let start = Instant::now();
    loop {
        match job.look() {
            Err(TryRecvError::Empty) => {
                assert!(start.elapsed() < Duration::from_secs(10), "the job never ended");
                std::thread::sleep(Duration::from_millis(1));
            }
            other => return other,
        }
    }
}

/// Add Links looked twice in a frame, for the answer and then whether the thread was gone: an answer arriving between
/// the two was taken by the second look and thrown away, and its link said "Checking…" for good. One look tells
/// waiting, answered and lost apart.
#[test]
fn one_look_gives_the_answer_or_says_the_work_is_waiting_or_lost() {
    let ctx = egui::Context::default();
    let (release, held) = channel::<()>();
    let job = Job::spawn(&ctx, move || {
        held.recv().unwrap();
        7
    });
    assert_eq!(job.look(), Err(TryRecvError::Empty));
    release.send(()).unwrap();
    assert_eq!(settled(&job), Ok(7));

    let panicked: Job<u8> = Job::spawn(&ctx, || panic!("TEST: the work failed"));
    assert_eq!(settled(&panicked), Err(TryRecvError::Disconnected));
}
