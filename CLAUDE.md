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

## Checking and merging

- The repository is public (since 2026-11-10). Releases: `scripts/release.sh` builds and checks the four files from
  origin/main (HDM_RELEASE_REF=origin/BRANCH to try a branch), and `scripts/release.sh --publish` tags v<version> and
  publishes the release, marked Latest (a repo with only pre-releases shows none on its front page). The two Windows
  files come from `.github/workflows/release-windows.yml` on GitHub's runner (release.sh starts it and downloads them),
  with `app/packaging/windows/install-windows.ps1` (installs as administrator without SmartScreen's warning; the files aren't
  code-signed: SignPath Foundation declined, and paid signing isn't wanted). On Linux, run a command in a build folder with `flatpak build build CMD`, not
  `flatpak-builder --run`: since fusermount3 3.18 on the Linux machine, `--run` fails with "Failure spawning rofiles-fuse"
  (2026-11-20; it also exits 1 even for `true`).

- GitHub Actions checks every pull request again (free since the repo went public, 2026-11-10;
  `.github/workflows/build.yml`). Before merging, also check a pushed branch with `scripts/check.sh`, which runs the Mac build and tests here and `cargo test --workspace` on the Linux and Windows machines through Master Control (`mc-exec linux|windows "…"`; other machine names go in the untracked `scripts/hosts.env`, see `scripts/hosts.env.example`), then merge.
  Never edit `scripts/check.sh` (or any shell script) while a background run of it is in flight: sh reads the file
  as it goes, and an edit made a failed Windows run report as passed.
  Nor commit in the checked worktree while it runs: a build from a branch is numbered by its commits (`+branch.N`),
  and a commit between the build and the tests failed `said_version` on the Mac (N 9 against 10, 2026-12-04).
  Merge only on its exit status 0 and a `passed` line for every machine: never judge it through `| tail`, which
  returns tail's status (#89 merged with Linux and Windows failing, 2026-11-10).
  Merge only when `gh pr checks` shows that every GitHub Actions job passed too: a failing Actions job was missed
  on #101 (2026-11-10).
  Every merge to main raises the version (`scripts/version.sh`), a docs-only one too: merge bookkeeping PRs (bugs.md
  ticks, notes) before building the installs, or the installed copies are one behind main (2026-11-17). A build from
  anything but main shows main's number plus `+branch.N`.
  After `gh pr merge`, confirm the PR says MERGED before removing its worktree or branch: a merge refused for a
  conflict, then the branch deleted, closed #100 unmerged and the installs built main without it (2026-11-10).
- `scripts/mutants.sh` runs mutation testing (cargo-mutants) on `hd-core`'s code that the branch changes against `origin/main` (`-f FILE` for one file, `--all` for everything, which takes hours). It reports the mutants the tests missed in `.build/mutants/`; it doesn't block a merge. It takes the Mac's slot five mutants at a time (`MUTANTS_CHUNK`), so a waiting `scripts/check.sh` goes next; keep it that way. It runs one job and kills any of its build or test processes above 4 GB (`MUTANTS_JOBS`, `MUTANTS_MEM_GB`): five jobs beside the emulator took the Mac past 139 GB (2026-12-05); raise them only with the emulator idle. Run it before merging a change to `hd-core`'s logic and add tests for the missed mutants that matter. With `scripts/check.sh` waiting on the same Mac slot the two can pass 45 minutes: watch the run with a Monitor that prints each new missed mutant, so the wait isn't silent. Run it in the background: `hd-core`'s tests take about 70 s per mutant, so a changed file takes about 10 minutes.
- Other sessions often work in this same folder: do your own work in a worktree of your own from the start (`git
  worktree add ~/Projects/wt-hdm-<topic> -b <branch> origin/main`), and run `scripts/check.sh` there. In the shared
  checkout, another session switched the branch under a running task: a commit landed on local main and the check
  tested the other session's commit (#64).
- Never run `cargo fmt`: there is no `rustfmt.toml` and the code isn't rustfmt-formatted (about 120-column lines);
  it rewrites the whole workspace.
- These rules are hard stops too: `scripts/guard-bash.mjs`, a PreToolUse hook in `.claude/settings.json`, blocks
  `cargo fmt`, `scripts/check.sh` piped into tail or head, `pkill -f` inside `ssh host '…'` or `mc-exec machine '…'`, commits, PR merges and
  branch switches (other than back to `main`) in the shared checkout, and ssh or mc-exec commands with an unquoted "Herb's"
  (tests in `tests/guard`, run by `scripts/test.sh`). It applies to sessions opened in this folder or a worktree of
  it; a session started elsewhere (`~/Projects`) doesn't load it. `scripts/check.sh` also fails a branch that
  changed `extension/` without raising the manifest's version, and one that raised it with nothing else in
  `extension/` changed (a new version only for a real difference, his rule, 2026-11-26).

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

- Building, running or testing the app on Linux or Windows (Flatpak, cargo in the SDK, `.ps1` through Master Control,
  the installer, stopping a test copy): read `docs/agents/linux-windows.md` first.
- Any change to `extension/` or a test in a browser (Node harness, popup preview, headless and signed-in Edge,
  embedded frames, Downloads copies): read `docs/agents/extension.md` first.
- Adding a feature or writing or fixing a test (`tests/features.scenario`, hd-mock, races, clocks, Trash, flaky
  tests, stream joins): read `docs/agents/testing.md` first.
