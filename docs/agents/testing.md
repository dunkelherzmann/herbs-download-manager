# Feature tests and writing tests

Part of this project's agent notes (`CLAUDE.md` points here); these rules are as binding as that file.

## Feature tests

`tests/features.scenario` is run by each app through its own command code (`core/src/scenario.rs` has the language,
and `DirectHost`, which runs it against the core alone in `cargo test`: a new `do` command needs it too):
`app/scripts/features.sh` on the Mac (part of `scripts/test.sh`) and on Linux, and `powershell -ExecutionPolicy Bypass
-File windows\scripts\features.ps1` on Windows. A new feature gets
its steps there; each feature downloads into its own folder, and waits for its downloads to finish, because a link to a
file another unfinished download fetches becomes its mirror. A host step refreshes the list before selecting rows: the list is
refreshed only twice a second, and a command acts on the rows as the list last saw them (Resume once skipped a row it
still thought was running).
On Linux, "the app wrote no report" with nothing in the session log but KWin's lines means another copy of the app is
running in the session (one a test Edge's `hdm` opened): the new one hands over to it and quits. Stop that test copy first.
`scripts/start-to-window.sh APP` (`.ps1 -App APP` on Windows) runs a one-step scenario the same way: a quick proof that
the built app opens its window. build.yml runs it on Linux under `xvfb-run` and on Windows for a release.
On Linux, "the app wrote no report" with "unable to lock lockfile …/hdm-features.lock" in
`~/.cache/hdm-features/session.log` means another session's feature run holds the test compositor: wait for it, then
reinstall your build (theirs may have replaced it) and run again.


## Writing tests (learned the hard way)

- **A red test must fail, not hang.** Give every wait loop in a test its own deadline, and run a new test under
  `timeout 300 cargo test ...`: a red test that spun on a condition that never came held a worker 95 minutes
  (C1, 2026-12-12). In `transfer.rs` tests, streaming needs a live `Control` (`job_with`): `job()` and
  `job_limited()` drop theirs, which the stream reads as Stopped at once.
- `hd-mock` servers that fake a dying or changed file must also cut responses already under way; otherwise "source
  dies midway" tests pass or fail by timing and never exercise recovery (#7).
- A test that acts once a download reaches N bytes must pick N well before the event it races with: progress counts
  only bytes written in `write_buffer` pieces, so the counter can reach N just as the event fires.
- Don't judge "nothing is fetched twice" by the bytes a server sent: data already in flight to a connection that was
  cut short counts as sent, and on a busy Windows machine that reached 1 MiB per split connection (8 MB over an 8 MiB
  file with 32 connections). Check the requests instead (`MockServer::ranges`: a fresh start asks for `bytes=0-`),
  and make sure the check fails with the feature switched off. `HD_MOCK_TRACE=1` prints each response's range and
  bytes sent. A Windows flake that passes alone: run several copies of the test binary at once (each has its own
  scratch folders) to load the machine the way two `scripts/check.sh` runs do.
- A mock `stall_after` of half the file doesn't keep a multi-connection download unfinished (the others fetch the
  rest): use one connection and a `stall_after` under half, and prove it's still running with a delay before the
  assert.
- Never race an event a test causes against a timeout in the engine (a file change against the 0.5 s stall
  reconnect lost on a busy machine): set the timeout past the test's wait, so only the event can set things off, and
  prove a suspected race by sleeping at that point.
- Never compare the engine's own count (connections receiving, bytes kept) with the server's limit while responses
  can finish: the client hangs up about 0.2 ms before it lowers its count, and the server frees the slot on its
  last byte, so a slow CI runner sees one connection too many (#103). Check limits where nothing can finish (a server
  too slow to end a range), and trace both sides with env-gated `eprintln!` before guessing which one is wrong.
- A Manager download retries as Settings say (S6, 5 retries up to 60 s apart), not as `NewDownload.retries`: to
  make one reach Failed in a test, give it failures retrying can't fix (404, a sign-in it lacks), or it stays
  Connecting past the test's wait (#108).
- Anything measured per tick (speeds, slow connections) must count bytes received, not written (#25).
- A test that moves the scheduler's clock (`advance_clock`) must move it to exact times worked out from
  `scheduler_now()`, never by fixed amounts: real time keeps running under the offset, so a test that starts late in a
  minute overshoots the next event (the scheduler test failed on Linux, #59).
- **A test's scratch file or folder comes from `hd_core::scratch::Scratch`** (`::dir` makes an empty folder, `::path`
  only a name), declared before what uses it: it goes when the test ends, failed ones too. Folders made by hand and
  removed on a test's last line left about 5,000 in the Mac's temp folder (2026-12-06).
- **The control audit (`app/tests/control_audit.rs`)** draws each window in English and counts controls with no
  name, no hover text, under 24 × 24 points, and texts with a banned word, against
  `app/tests/control-audit-baseline.json` (the highest count of the three systems). A count above it fails, with the
  controls named. After a fix lowers a count on every system, lower the baseline; `CONTROL_AUDIT_WRITE=1` rewrites it
  from this machine's counts and `CONTROL_AUDIT_LIST=1` prints each fault's controls. egui_kittest already fails any
  window test with an unnamed control (its accessibility check, on by default); turn it off
  (`with_accessibility_check(false)`) only in a test that draws a bad control on purpose. `on_hover_text` reaches
  AccessKit as the description; `on_disabled_hover_text` does not. It sees each window as it first opens: disabled controls, closed menus and lists, and other states are not counted. A new window goes in its test.
- **A window picture's `*.controls.json` is compared, like the picture:** a list that differs fails with
  `NAME.controls.new.json` beside it; `UPDATE_SNAPSHOTS=1` takes the new pictures and lists. Never commit a list from
  another machine's run. To retake them on all three machines at once for a committed branch (no push needed), run
  `sh scripts/retake-pictures.sh [cargo test args]` from its worktree: it holds each machine's slot, runs the tests
  with `UPDATE_SNAPSHOTS=1` in throwaway worktrees there, and brings each machine's changed pictures back (uncommitted).
- **A PR that adds or removes texts anywhere, Android's included, changes Settings ▸ Language's count** ("2 of N
  texts translated"), so the `language` pictures fail on all three systems' checks (#430):
  `sh scripts/retake-pictures.sh -p hdm-app --test language` before landing, then delete the ignored `.diff.png` and
  `.old.png` files it leaves before `git add`.
- **A change to the app's icon (`ICON_PNG`, `app/assets/`) changes that system's About and alert pictures** (34 on
  Windows, #215): take them all in one run on its machine, `UPDATE_SNAPSHOTS=1 cargo test -p hdm-app
  --no-fail-fast`, run it again without the variable, and check each new picture differs only in the icon's box. In
  a `.ps1`, run cargo as `cmd /c "cargo … 2>&1"`: with `$ErrorActionPreference = 'Stop'` its progress on stderr ends
  the script.
- A core test that removes downloads with their files must give its Manager a Trash folder of its own
  (`use_trash_folder`), or their files go to dunkelherzmann's real Trash (one test's empty pieces folder did, #87).
- **A feature test (the app's window) that fails only on a loaded Mac:** burners at background priority beside a
  background test copy only slow it; 14 burners at normal priority beside a test copy at background priority reproduce
  it (frames take seconds). Start `hd-mock --features` once outside the loop (its debug build takes minutes to make its
  files at background priority) and run several test copies at once, each with its own `HD_DATA_DIR`. That load can stop a debug test copy for good: egui's
  debug-only lock check panics after 10 s ("Failed to acquire RwLock read after 10s") and the copy hangs at 0% CPU, so
  give each copy a time limit, or build with `--config profile.dev.package.epaint.debug-assertions=false` (a slow debug
  build without that check: 24 of 24 copies hung with it, 99 of 99 finished without it, R3b). A load proves a fix only
  if main's code from before it fails under that same load: 12 burners passed the old and the new code alike. A `slot.py` run
  started in the background needs a time limit past its length: the 600 s default stopped a 200-run proof midway.
- A test that fails now and then: run it 30–60 times on the machine where it fails to get the real error first
  (Windows "access denied" on a name being deleted, #30).
- **When a stream fails to join,** rejoin the kept `.hdparts` pieces with a scratch test (`Joiner` on the folder)
  and diff `ffprobe` packet times against the raw pieces: decode-only checks miss fragment drift and a wrong
  VP9 pick.
- **A session sign-in remembered from an earlier browser add** overrides a download's Dress Referer for that host
  until the app restarts: when testing header changes, add with a fresh host or check the vault's session entries.
- **A window test that counts frames gives its `App` a `logic`** that calls `MainWindow::logic`, as `app/tests/handover.rs`
  does. Without one, `MainWindow::draw` runs `logic` itself, but only every other frame (it takes `logic_done` before
  `logic` sets it), so what was handed over isn't looked at until the second step (#379).
- **Tests never bind fixed localhost ports** (add.rs used 47811/47812): Master Control's ssh tunnels hold such ports.
  Take a free port, and normalise the URL in pictures.
- **`scripts/mutants.sh`**: never point its `CARGO_TARGET_DIR` inside the repo. cargo-mutants copies the tree, fails
  with "Failed to copy … rcgu.o" and exits 1, though every mutant ran.
- **Waiting on `scripts/check.sh` in the background**: the background task can say "completed" within seconds while
  check.sh keeps running. Wait on `.build/check/*.status` (Monitor, with `pgrep check.sh` as the end), not on the
  task's notice.
- **A fix for one site covers its family**: when a fix is about how a site serves its media (Dailymotion's player,
  its streams), apply and test it on every compatible site built the same way, not only the one reported (dunkelherzmann:
  "all compatible sites were it applies").
- **ffmpeg differs by version on MP4 edit lists**: Linux's 8.1 drops a sound's end padding when writing MKV and doesn't
  cut it when reading MP4; the Mac's 9.1 does both. Compare a remux with ffmpeg's reading of the original, and allow
  the last sound frame to be a prefix.
