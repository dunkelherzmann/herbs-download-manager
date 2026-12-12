# Notes for agents working on Herb's Download Manager

Read `~/.agents/library/herberts-preferences/SKILL.md` first (Herbert's global CLAUDE.md says so). `SPECIFICATION.md`
is the product, `enhancements.md` and `bugs.md` the record of requests.

## The desktop app

Herb's DM on the Mac, Linux and Windows is the egui app in `app/`: the one desktop app, the original, and the only
one maintained. The Swift, GTK and Win32 apps it replaced were a trial and were removed on 2026-12-05 (his words:
"the egui version of the app should be the only version"); git history keeps them. Never call it a rewrite, port or
branch in text, versions or names; its builds number 0.2.N (`VERSION` 0.2). Build it with `app/scripts/build-mac.sh
[--install] [--zip]` on the Mac, `app/scripts/build-linux.sh --install` on Linux and `app\scripts\package-windows.ps1`
on Windows; its packaging files (icons, the Flatpak manifest, the installer) are in `app/packaging/`.

## Android

The Android app lives in `android/` (Jetpack Compose over UniFFI, the same `core/`, `ffi/` and `extension/`; joined
from its local fork on 2026-12-03, `docs/fork-or-merge.md`). The two share a core, not a spec: `SPECIFICATION.md` is
Part I shared core (what both do, built once), Part II desktop only, Part III Android only, and each platform's caveats
stay in its own part, never forced through the other's design (the 1:1 rule is between Mac, Linux and Windows). Android work: read `docs/agents/android.md` first. Its
tests run on Herbert's Pixel on the Mac's USB, or the Mac's emulator when the phone is busy (`android/scripts/test-app.sh`,
`test-core.sh`; slot.py's android-any), not in `scripts/check.sh` or Actions;
run them when a change touches `android/`, `core/`, `ffi/` or `extension/`. A merge that changes only `android/`,
`design/android/` or docs needs no new desktop install.

## Hard stops

- Never run `cargo fmt`: it rewrites the whole workspace.
- Work in your own worktree from the start (`git worktree add ~/Projects/wt-hdm-<topic> -b <branch> origin/main`), never in the shared checkout.
- Never edit a shell script while a run of `scripts/check.sh` is in flight.
- Never judge `scripts/check.sh` through `| tail`: merge only on exit status 0 and a `passed` line for every machine
  (or its "skipped" line: down and owed, or left to GitHub Actions or another tier).

## Trying the app

- Never test or click in Herbert's running copy. Run a test copy from `dist/` with `HD_DATA_DIR` (and
  `HD_DOWNLOADS_DIR`) set to a scratch folder: it keeps its own list and its own UI settings. Read windows by the
  test copy's pid (`CGWindowListCopyWindowInfo`), or with computer-use when his copy isn't running.
  A test copy's window looks like his app: he took one's test downloads ("Facebook mp3.mp3") for a bug (2026-12-05).
  Name test downloads as tests ("TEST reel as AAC") and quit the test copy as soon as its check is done.
- Launch a test copy (and any test server or browser) keeping its pid (`$!`) and stop that pid, never by name: guard-bash
  refuses `pkill -f` and `killall` (two refused tries on 2026-12-12), and a name can match his copy.
- Close whatever a step needs closed, his running copy too, gracefully, and reopen it after; never ask (his rule,
  2026-12-08). `app/scripts/build-mac.sh --install` leaves his running copy on the old build: then quit it with
  AppleScript (`quit app "Herb's Download Manager"`) and `open` the new one. On Windows `install-windows.ps1`
  closes and reopens it.
- Keys in a Mac test copy: Master Control's `click`/`key` with `window` answer `focus_refused` for it (2026-11-27),
  though `lsappinfo front` shows its pid in front. Bring it forward with a real click at a point of a screenshot of its
  window (no `window`), press its buttons with `press`, and send keys with System Events (`key code N`) only after
  checking `lsappinfo front` is the test copy's pid. Test on the Mac through Master Control without
  needing him (his rule, 2026-12-04): its `take_over` asks only when he is using the Mac; never a `display dialog`
  of your own, and read the result yourself (`screenshot`, `log stream`).
- A web view the app runs out of sight (the page player, YouTube's page; WKWebView, WebKitGTK, WebView2) must sit in
  a shown but invisible window (off every screen, transparent, ignoring the mouse): outside one its video never
  really plays, YouTube gives only a cold token and refuses the stream after ~5 MB, and timers slow down. On the Mac
  it's also named as Safari, or Vimeo sends no player. Check `currentTime` moves before trusting a hidden run (2026-11-25).

## More notes (read when the step needs them)

- Checking, merging, releases, check.sh, mutants, worktrees: read `docs/agents/checking.md` first.
- Building, running or testing the app on Linux or Windows (Flatpak, cargo in the SDK, `.ps1` through Master Control,
  the installer, stopping a test copy): read `docs/agents/linux-windows.md` first.
- Any change to `extension/` or a test in a browser (Node harness, popup preview, headless and signed-in Edge,
  embedded frames, Downloads copies): read `docs/agents/extension.md` first.
- Adding a feature or writing or fixing a test (`tests/features.scenario`, hd-mock, races, clocks, Trash, flaky
  tests, stream joins): read `docs/agents/testing.md` first.

## Traps from earlier sessions

- Removing Android UI that used a `core/languages` key: delete the key from `en.json` and `es.json` in the same PR. `language::tests::every_key_is_known_and_used` also scans `android/` and fails GitHub's checks otherwise (PR #159), which makes the PR a core change, so run `scripts/check.sh` on all three machines.
- Before trimming a shared hd-mock page, grep every test class that loads it, `ShotsTest` too and not only the one being moved. Commit 805e8ff cut `page.html` for `BrowseTest` and left `ShotsTest` waiting for finds for a day. A `waitUntil` with no message hid it, so give long waits an `AssertionError` that prints what was on screen.
- A change to the MP3 encoder's bitrate (`core/src/media/mp3.rs`) breaks Android `BrowseTest.aYouTubeVideoAndAYouTubeMusicSongAreSavedAsMp3`, which asserts the MP3's kb/s and is not in `scripts/check.sh`. Run it whenever the MP3 output changes.
- A UI word rename must grep the old word in every case and inside longer strings (Android `waitFor`/`hasText` substrings, core format tests, media error texts), not only whole quoted labels. Nine tests were missed in #181.
- Pause ends a live recording and Quit sends Pause too, so the stop watch still reads PAUSE after a recording's fetch loop. Any stop check added after fetching (join, MP3) must exempt the pause that ended a recording.
- `scripts/mutants.sh -f FILE` mutates the whole file (`transfer.rs` has 122 chunks and takes hours). For a branch's own change run it with no `-f`: it takes the diff against `origin/main` (25 mutants, about 30 minutes).
- A test that runs `git init` must not assume the branch is `main`: GitHub's macOS runner makes `master`. Use `git init -b main` or match the name loosely (PR 195's macos job failed twice on this).
- Reproduce a load-only test flake on the Mac with `taskpolicy -c background` on both the tests and the CPU burners (8 copies beside 12 burners, one slot chunk). Plain burners on 14 cores never failed it, and normal-priority burners starve background-QoS tests outright (one held the slot 28 minutes). Rebuild inside the chunk: a `git stash` check once left a stale binary that ran instead.
- `android/scripts/test-app.sh --on linux|windows|any` checks that origin's branch is this checkout's commit only when its emulator slot is granted (it can be 15+ minutes later), and it reads `HEAD` then, not when queued. A local commit made while it waits throws the run away ("push first") or tests the newer commit. Do not commit to the branch while a queued worker run waits, and run a red proof from a worktree of its own at the test commit.
