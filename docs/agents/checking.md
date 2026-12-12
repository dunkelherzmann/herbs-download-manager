# Checking and merging

Part of this project's agent notes (`CLAUDE.md` points here); these rules are as binding as that file.

## What to run for what you changed

Run the narrowest check that covers each changed path while you work (each test under `timeout 300`, testing.md);
before the PR, `scripts/check.sh` through `check-log.py run` as `pr-land.sh` asks. From the LibreGet study, item 6.

| Changed | Run |
|---|---|
| `core/` | `cargo test -p hd-core`; before the PR, `scripts/mutants.sh` on the changed code |
| `app/src/` | `cargo test -p hdm-app`; a changed window: `UPDATE_SNAPSHOTS=1 cargo test -p hdm-app --test NAME`, then the Designer |
| a `do` command or `tests/features.scenario` | `app/scripts/features.sh` (Mac) |
| `ffi/`, or `core/` code Android calls | `cargo test -p hd-ffi`, then `android/scripts/test-core.sh` |
| `android/` | `android/scripts/test-app.sh` (Mac: pictures and release build), else `--on any` |
| `extension/` | `node --test tests/extension`, and raise `version` in `extension/manifest.json` |
| `scripts/`, `tests/guard/`, `tests/release/` | `node --test tests/guard/*.test.mjs tests/release/*.test.mjs` |
| `docs/`, `design/`, trackers, top-level `.md` | nothing more: check.sh's pr tier (security) |

- The repository is public (since 2026-11-10). Releases: `scripts/release.sh` builds and checks the release's files from
  origin/main (HDM_RELEASE_REF=origin/BRANCH to try a branch), and `scripts/release.sh --publish` tags v<version> and
  publishes the release, marked Latest (a repo with only pre-releases shows none on its front page). The Android APK
  is built on the Mac and needs the release key there (`docs/agents/android.md`, "The published APK and its key").
  After publishing, `scripts/nas-apk.sh` copies the APK to Herbert's NAS (`/Volumes/Herbert/Downloads/`, as
  `herbs-download-manager-<version>.apk`, his rule), checks the copy's SHA-256 and then removes the older
  `herbs-download-manager-*.apk` there, nothing else. If the share isn't mounted, or the copy fails, the release still
  stands and the run prints "the NAS copy is owed" with the command to run once it is mounted. `HDM_NAS_DIR` names
  another folder (its test, `tests/release/release-nas.test.mjs`, never touches the share). The two Windows
  files come from `.github/workflows/release-windows.yml` on GitHub's runner (release.sh starts it and downloads them;
  it only builds: a pushed tag starts nothing, and no workflow may write to a release, since only the Mac can sign),
  with `app/packaging/windows/install-windows.ps1` (installs as administrator without SmartScreen's warning; the files aren't
  code-signed: SignPath Foundation declined, and paid signing isn't wanted). On Linux, run a command in a build folder with `flatpak build build CMD`, not
  `flatpak-builder --run`: since fusermount3 3.18 on the Linux machine, `--run` fails with "Failure spawning rofiles-fuse"
  (2026-11-20; it also exits 1 even for `true`).

- GitHub Actions checks every pull request (free since the repo went public, 2026-11-10;
  `.github/workflows/build.yml`), and since trials T24 and T27 (2026-12-08) its `macos` and `rust` jobs are each PR's
  Mac, Linux and Windows check: every test, then clippy, on GitHub's runners, with cargo's build cached between runs
  (`Swatinem/rust-cache`, saved from main's runs). `.github/required-checks` names them, and the setup's `pr-land.sh`
  merges only once each has a passed run at the PR's head; a run GitHub never started counts as not passed (start one
  with `gh workflow run build.yml --ref BRANCH`). A new push to a PR cancels that PR's older run; pushes to main
  don't cancel a run already going. Before merging, also check a pushed branch with `scripts/check.sh`, which in the default tier runs only security here and, in the gui and full tiers (below), the tier's cargo tests on the Linux and Windows machines (the Mac's build and tests: full only) through Master Control (`mc-exec linux|windows "…"`; other machine names go in the untracked `scripts/hosts.env`, see `scripts/hosts.env.example`), then merge.
  Its Linux check takes whichever is free first of the Linux worker (`linux`) and the Mac's arm64 Linux VM
  (`linux-vm`, a Lima VM slot.py starts and stops): slot.py's pooled lane `linux|linux-vm` puts the lane it granted in
  `{lane}`, the Master Control machine the check runs on, and the result line names it ("linux: passed (abc1234) on
  linux-vm"). Emulator runs held the one `linux` slot 20 to 55 minutes at a time (2026-12-07). Linux counts as down
  only when both are; `HDM_LINUX_HOST` naming another machine (or no slot.py) keeps the one `linux` slot; naming `linux` itself doesn't. To prove a change on one lane, pin it in the gui or full tier: `CHECK_TIER=gui scripts/check.sh --linux-lane linux` (the real worker) or `--linux-lane linux-vm` (or `CHECK_LINUX_LANE`, which `check-log.py run` passes on); it takes that lane's slot only, and a down lane is skipped and owed, not moved. The pr tier refuses `--linux-lane`, and `--only` naming mac, linux or windows, since it runs none of them. In the VM the picture tests draw
  on lavapipe's Vulkan driver, named in `VK_ICD_FILENAMES`: left to wgpu's own pick, `app/tests/download.rs` (six
  tests at once) crashed with SIGSEGV in 2 runs of 4 there.
  check.sh runs in tiers (trial T6, 2026-12-07; `CHECK_TIER`, printed on its first line):
  - `pr` (the default, each PR): security only; the Mac, Linux and Windows print "skipped (pr tier: GitHub Actions'
    build.yml checks it)" and take no slot (trials T24 and T27, 2026-12-08: until then each PR was built, tested and
    linted here too, and the slots waited for hours a day).
    Known risk, the Mac: GitHub's macOS runner sometimes starts late, or cancels a job that waited about 15 minutes
    for it (`gh run watch` the run holding it, then `gh run rerun ID --failed`), and its picture tests let 24 pixels
    differ where Herbert's Mac lets none, so a small picture change can land and show only in the full check before an
    install.
  - `gui` (once per merge batch, on the combined batch): only the app's window and picture tests on Linux and Windows,
    the `app/tests/*.rs` files that use egui_kittest (`Harness`, snapshots), sorted from the checkout at run time, so a
    new test file sorts itself; the Mac and security print "skipped (gui tier)". Herb's AI Coding Setup's
    `merge-queue.py` and `pr-land.sh` run it.
  - `full` (`CHECK_FULL=1`): everything on every machine, the Mac even for a docs-only branch. A pass with no machine
    down records `refs/checks/full/<tree>` on origin ("full check recorded"); a merge with the same tree counts too.
  Installs and releases need that record: `scripts/full-check-gate.sh` runs in `build-mac.sh --install`,
  `build-linux.sh --install`, `package-windows.ps1` (not with `-Test`, nor on GitHub's runners) and
  `release.sh --publish`. It passes when the commit, or its nearest first-parent ancestor with a full pass, differs
  only in docs, designs, tracker fragments or top-level `.md` (not `THIRD-PARTY-NOTICES.md`), with no uncommitted
  changes to tracked files; otherwise run `CHECK_FULL=1 scripts/check.sh` on main first. `HDM_INSTALL_UNCHECKED="reason"`
  lets one install through and prints the reason. To go back to full checks on every PR, the setup's `pr-land.sh` has
  one switch (`PLATFORM_TESTS_PER_LAND`), or run check.sh with `CHECK_FULL=1`.
  One machine failed on a flake: rerun only it at the same commit and tier with `scripts/check.sh --only windows`
  (`linux`, `mac`, `security`, or several: `--only linux,windows`; through check-log.py: `CHECK_ONLY=windows python3
  …/check-log.py run`). The others count only from the earlier run's record of that exact commit and tier
  (`.build/check/runs/SHA.TIER`, written by every run whose checkout stayed at the commit), and only where it says
  "passed (COMMIT)"; their lines end "(earlier run, same commit)". A machine left out with no such pass fails ("not
  run (--only …)"), so exit 0 still means a passed line for every machine at the head, which is all pr-land.sh and
  merge-queue.py read. A new commit needs a full run. Before this, #294 and #297 each paid a full three-machine rerun.
  Never edit `scripts/check.sh` (or any shell script) while a background run of it is in flight: sh reads the file
  as it goes, and an edit made a failed Windows run report as passed.
  On Windows, check.sh and each mutants chunk first run `scripts/test-firewall-guard.ps1 -Ensure -Run NAME`, and
  `-Stop -Run NAME` when the run ends; the guard runs while any run holds it. It lists the test programs' deps folders
  (`hdm-check-*` targets, each `hdm-mutants-*` copy) every second and at once when an .exe appears, and gives each new
  test program an inbound Block rule about 30 ms after it is linked, so Windows' firewall never asks Herbert about it.
  The tests use loopback only, which the firewall doesn't filter. The guard also removes the rules whose program is
  gone. A prompt it misses is pressed Permitir from the Mac (`scripts/firewall-prompt-net.sh`, Herbert's standing
  answer). Its log is `%USERPROFILE%\.cache\hdm-firewall-guard\guard.log`. A test must listen on loopback alone, but
  every librqbit session also opens a UDP tracker socket on [::]:0 that no setting turns off, so the guard is needed
  even then; a test that turns the DHT on is ignored on Windows.
  To stop a check's jobs on a machine by hand, name them: `scripts/stop-check-jobs.py MACHINE --branch BRANCH` (that
  branch's check) or `--command TEXT`. `--all` stops every check there, other sessions' too, and is only for
  `scripts/check-worker.sh --alone`, which holds the machine's slot; a bare `MACHINE` prints its usage and stops
  nothing (it once stopped another session's Windows run, 2026-12-06).
  A stopped check (TERM, INT or HUP to `scripts/check-worker.sh`) stops its run on the worker too, looking for the
  run's job every second for up to 15 (`HDM_STOP_RECHECK`, `HDM_STOP_WAIT`), since Master Control may list it late.
  A failed worker run's new and diff pictures (egui_kittest's `NAME.new.png`, `NAME.diff.png` and a changed
  `NAME.controls.new.json`) come back to `.build/check/failed/MACHINE-YYYYMMDD-HHMMSS-pictures/` before its check
  folder goes (the newest ten a machine); that machine's log names the folder.
  The workers' disks: before building, each worker's check runs `scripts/worker-disk.py`, which removes the shared
  build folder (`~/.cache/hdm-check-target`, `%USERPROFILE%\.cache\hdm-check-target`) whole once it is over
  `DISK_CAP_GB` (25; one build there is 18 GB on Linux, 15.4 GB on Windows) and fails that machine's check with "disk
  low on MACHINE" unless `DISK_NEED_GB` (20) are free. It grew to 65 GB and filled Linux's disk twice (2026-12-06).
  A branch whose Cargo.lock differs from main's builds in `hdm-check-target-<lock>` instead, so it doesn't make the
  shared folder recompile for everyone (Linux runs around MB7's new crates took 385-399 s against about 225,
  2026-12-08); `worker-disk.py --locks` removes a lock's folder once no branch on origin has that lock, keeps at most
  `DISK_MAX_LOCKS` (1) lock folders, this run's own counted, and removes the other locks' folders, least recently used
  first, while the disk is under `DISK_WARN_GB` (25, the Overlord's warn line) or short of `DISK_NEED_GB`. One folder
  per open branch's lock held 50 GB and left Linux 31 GB free (2026-12-08).
  It also removes hand-made build folders beside the shared one (a cargo target in `~/.cache`, its `CACHEDIR.TAG`
  beside `debug/` or `release/`, at the top or one level down, such as a picture run's own target; a nested one goes
  alone, never the folder around it): each once
  unchanged for 12 hours and in no process's use (a file, working folder, program or library, read from `/proc`),
  then the least recently used idle ones while they pass 30 GB together, never one changed in the last hour. Three debug trees of the same workspace held 58 GB and left Linux 33 GB free (2026-12-11).
  Nor commit in the checked worktree while it runs: a build from a branch is numbered by its commits (`+branch.N`),
  and a commit between the build and the tests failed `said_version` on the Mac (N 9 against 10, 2026-12-04).
  Merge only on its exit status 0 and a `passed` line for every machine: never judge it through `| tail`, which
  returns tail's status (#89 merged with Linux and Windows failing, 2026-11-10). The one exception is a machine marked
  down (`slot.py down MACHINE`, from the agent queue's `crew-slots.json`): Herbert's rule is to reroute and not hold
  work for a machine that stops answering, so check.sh skips it with "MACHINE: skipped (down), owed", adds the branch
  and commit to the queue's `owed-checks.md` (`slot.py owe`), and passes if the machines that ran pass. Run the owed
  check once the machine answers. A branch that changed only
  `docs/`, `design/`, `bugs.d/`, `enhancements.d/` or top-level `.md` files (not `THIRD-PARTY-NOTICES.md`) skips Linux
  and Windows too in the gui tier ("linux: skipped (docs only: the same code as main)"), the set
  `scripts/full-check-gate.sh` counts as no code change; the full tier still runs every machine.
  Merge only when `gh pr checks` shows that every GitHub Actions job passed too: a failing Actions job was missed
  on #101 (2026-11-10). `pr-land.sh` waits for them, and refuses a PR whose required jobs have no run at its head.
  Every merge to main raises the version (`scripts/version.sh`), a docs-only one too: merge bookkeeping PRs (bugs.md
  ticks, notes) before building the installs, or the installed copies are one behind main (2026-11-17). A build from
  anything but main shows main's number plus `+branch.N`.
  After `gh pr merge`, confirm the PR says MERGED before removing its worktree or branch: a merge refused for a
  conflict, then the branch deleted, closed #100 unmerged and the installs built main without it (2026-11-10).
- `scripts/mutants.sh` runs mutation testing (cargo-mutants) on `hd-core`'s code that the branch changes against `origin/main` (`-f FILE` for one file, `--all` for everything, which takes hours). It reports the mutants the tests missed in `.build/mutants/`; it doesn't block a merge. It takes the Mac's slot five mutants at a time (`MUTANTS_CHUNK`), so a waiting `scripts/check.sh` goes next; keep it that way. The Linux and Windows workers take chunks beside the Mac, each in its slot (`linux`, `windows`), from a checkout of the pushed commit that they remove at the end; a machine takes a chunk only once it has its slot, so a busy slot holds none back. Push the branch first (unpushed or uncommitted, the run stays on the Mac and says why; `MUTANTS_REMOTE=0` keeps it there). Each machine runs its own baseline; a worker that fails leaves the run and the others take its chunk, and one marked down (`slot.py down`) is skipped, owing nothing (a mutation run is a report); the report ends with how many chunks each machine ran, and a worker's left log (why it left) is copied with the run's log to `~/Library/Application Support/hdm-mutants/<branch>-<time>/` (not `~/Library/Logs`, which a cleaner app empties), since the worktree holding it goes after merging. A worker lane keeps everything it makes there in its own `hdm-mutants-BRANCH*` folders (cargo-mutants' copies of the tree through TMPDIR, or TMP and TEMP), on Linux in `~/.cache` (its `/tmp` is a 12 GB tmpfs with per-user quotas, where every chunk's build stopped with "Disk quota exceeded", 2026-12-10) and on Windows in %TEMP%; Linux clears its copies after each chunk and builds with line-tables-only debug info as Windows does. It removes them when it ends or is stopped, needs `LANE_NEED_GB` (6) free before its first chunk or leaves saying "disk low", and removes what runs that have gone left there (`~/.cache/hdm-mutants-lanes` on the Mac lists the runs going; others go after a day). Each worker chunk first checks its checkout is there; if it is gone, the lane leaves at once saying so, and its left log lists the folders with their times and `git worktree list` (a Windows checkout was emptied under its lane, 2026-12-06, cause not found). Linux needs the Mac's cargo-mutants version (`cargo install --locked cargo-mutants --version N`), and Windows caps each process through `scripts/mutants-job.py`'s job object. It runs one job and kills any of its build or test processes above 4 GB (`MUTANTS_JOBS`, `MUTANTS_MEM_GB`): five jobs beside the emulator took the Mac past 139 GB (2026-12-05); raise them only with the emulator idle. Run it before merging a change to `hd-core`'s logic and add tests for the missed mutants that matter. With `scripts/check.sh` waiting on the same Mac slot the two can pass 45 minutes: watch the run with a Monitor that prints each new missed mutant, so the wait isn't silent. Run it in the background: `hd-core`'s tests take about 70 s per mutant, so a changed file takes about 10 minutes.
- Other sessions often work in this same folder: do your own work in a worktree of your own from the start (`git
  worktree add ~/Projects/wt-hdm-<topic> -b <branch> origin/main`), and run `scripts/check.sh` there. In the shared
  checkout, another session switched the branch under a running task: a commit landed on local main and the check
  tested the other session's commit (#64).
- Never run `cargo fmt`: there is no `rustfmt.toml` and the code isn't rustfmt-formatted (about 120-column lines);
  it rewrites the whole workspace.
- These rules are hard stops too: `scripts/guard-bash.mjs`, a PreToolUse hook in `.claude/settings.json`, blocks
  `cargo fmt`, commits, PR merges and
  branch switches (other than back to `main`) in the shared checkout, and ssh or mc-exec commands with an unquoted "Herb's"
  (tests in `tests/guard`, run by `scripts/test.sh`). It applies to sessions opened in this folder or a worktree of
  it; a session started elsewhere (`~/Projects`) doesn't load it. `scripts/check.sh` piped into tail or head and
  `pkill -f` inside `ssh host '…'` or `mc-exec machine '…'` are blocked by the global guard
  (`~/.agents/library/self-improvement/scripts/guard-bash.py`), in every folder and with no `GUARD_OK` waiver. `scripts/check.sh` also fails a branch that
  changed `extension/` without raising the manifest's version, and one that raised it with nothing else in
  `extension/` changed (a new version only for a real difference, his rule, 2026-11-26).
