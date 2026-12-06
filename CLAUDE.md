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
tests run on the Mac's emulator (`android/scripts/test-app.sh`, `test-core.sh`), not in `scripts/check.sh` or Actions;
run them when a change touches `android/`, `core/`, `ffi/` or `extension/`. A merge that changes only `android/`,
`design/android/` or docs needs no new desktop install.

## Hard stops

- Never run `cargo fmt`: it rewrites the whole workspace.
- Work in your own worktree from the start (`git worktree add ~/Projects/wt-hdm-<topic> -b <branch> origin/main`), never in the shared checkout.
- Never edit a shell script while a run of `scripts/check.sh` is in flight.
- Never judge `scripts/check.sh` through `| tail`: merge only on exit status 0 and a `passed` line for every machine.

## Trying the app

- Never quit, relaunch or click in Herbert's running copy. Run a test copy from `dist/` with `HD_DATA_DIR` (and
  `HD_DOWNLOADS_DIR`) set to a scratch folder: it keeps its own list and its own UI settings. Read windows by the
  test copy's pid (`CGWindowListCopyWindowInfo`), or with computer-use when his copy isn't running.
  `app/scripts/build-mac.sh --install` leaves his running copy alone; the new build loads at his next launch.
  A test copy's window looks like his app: he took one's test downloads ("Facebook mp3.mp3") for a bug (2026-12-05).
  Name test downloads as tests ("TEST reel as AAC") and quit the test copy as soon as its check is done.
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
