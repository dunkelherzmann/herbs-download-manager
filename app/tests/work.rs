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

/// Add Links' poll loop (`work::answers`), looking while thousands of answers land: each comes out once, with its key,
/// and a job whose thread panicked goes without one. A second look per job, put back, loses answers here.
#[test]
fn the_poll_loop_loses_no_answer_while_they_arrive() {
    let ctx = egui::Context::default();
    const JOBS: usize = 3000;
    let mut asking: Vec<(usize, Job<usize>)> = Vec::new();
    let mut got = Vec::new();
    for round in 0..JOBS / 300 {
        // A round's threads wait for the loop below to start looking, then answer at once.
        let start = std::sync::Arc::new(std::sync::Barrier::new(301));
        for i in round * 300..(round + 1) * 300 {
            let start = start.clone();
            asking.push((i, Job::spawn(&ctx, move || {
                start.wait();
                if i == 7 { panic!("TEST: the work failed") }
                i
            })));
        }
        let begun = Instant::now();
        let looker = { let start = start.clone(); std::thread::spawn(move || { start.wait(); }) };
        while !asking.is_empty() {
            got.extend(hdm_app::work::answers(&mut asking));
            assert!(begun.elapsed() < Duration::from_secs(30), "jobs never ended: {}", asking.len());
        }
        looker.join().unwrap();
    }
    got.sort();
    let want: Vec<(usize, usize)> = (0..JOBS).filter(|&i| i != 7).map(|i| (i, i)).collect();
    assert_eq!(got.len(), want.len(), "answers lost: {}", want.len() - got.len());
    assert_eq!(got, want);
}

/// Monitor the clipboard's thread (S16): what the clipboard held when it began is left alone, each new copy comes out
/// once, a failed read (whole, or of the HTML alone) doesn't make the same copy count again, and this app's own copy is
/// left alone until something else is copied.
#[test]
fn the_clipboard_watch_hands_on_new_copies_only() {
    use hdm_app::work::{ClipboardWatch, Copied, note_own_copies};
    use std::sync::{Arc, Mutex};
    let text = |t: &str| Some(Copied { text: t.into(), html: String::new() });
    let ctx = egui::Context::default();
    let clip: Arc<Mutex<Option<Copied>>> = Arc::new(Mutex::new(text("TEST before https://example.com/before.zip")));
    let read = { let c = clip.clone(); Arc::new(move || c.lock().unwrap().clone()) };
    let watch = ClipboardWatch::spawn(&ctx, read, Duration::from_millis(5));
    let put = |c: Option<Copied>| {
        *clip.lock().unwrap() = c;
        std::thread::sleep(Duration::from_millis(60));
    };
    put(text("TEST before https://example.com/before.zip"));
    assert_eq!(watch.copies(), Vec::<String>::new(), "what was copied before is left alone");

    put(text("https://example.com/TEST-a.zip"));
    put(None);
    put(text("https://example.com/TEST-a.zip"));
    assert_eq!(watch.copies(), vec!["https://example.com/TEST-a.zip".to_string()]);

    // A copied web page: its text and HTML come out together; a read whose HTML failed is the same copy.
    let page = Some(Copied { text: "TEST page".into(), html: "<a href=\"https://example.com/TEST-b.zip\">b</a>".into() });
    put(page.clone());
    put(text("TEST page"));
    put(page);
    assert_eq!(watch.copies(), vec!["TEST page\n<a href=\"https://example.com/TEST-b.zip\">b</a>".to_string()]);

    // Copy Link in this app: egui puts it on the clipboard at the end of the frame, after the window noted it.
    let own = "https://example.com/TEST-own.zip";
    let mut out = ctx.run_ui(Default::default(), |ui| {
        ui.ctx().copy_text(own.into());
        note_own_copies(ui.ctx());
    });
    out.textures_delta.clear();
    put(text(own));
    assert_eq!(watch.copies(), Vec::<String>::new(), "this app's own copy is left alone");
    // The same link copied in another app after something else counts.
    put(text("TEST no links here"));
    put(text(own));
    assert_eq!(watch.copies(), vec!["TEST no links here".to_string(), own.to_string()], "the window decides what has links");
    drop(watch);
}
