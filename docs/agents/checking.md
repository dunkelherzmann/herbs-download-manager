# Checking and merging

Part of this project's agent notes (`CLAUDE.md` points here); these rules are as binding as that file.

## What to run for what you changed

Run the narrowest check that covers each changed path while you work (each test under `timeout 300`, testing.md);
then land with the setup's `land.sh`, which runs `scripts/check.sh` through `check-log.py run`. From the LibreGet study, item 6.

Two gate tiers (dunkelherzmann, 2026-12-12). **Per change:** check.sh's `change` tier (the default) runs security and, on the
Mac, only what the diff touches (the table's Rust and Node rows), plus ONE review pass: the `reviewer` agent with the
description "adversary: review PIECE", given the plan and the claims, which reviews the code and checks the claims in
one run (both gates count it). Docs and trackers alone run nothing on the Mac. **Nightly and before a release:**
`scripts/nightly.sh` runs the full gates on origin/main (below).

| Changed | Run |
|---|---|
| `core/` | `cargo test -p hd-core`; before landing, `scripts/mutants.sh` on the changed code |
| `app/src/` | `cargo test -p hdm-app`; a changed window: `UPDATE_SNAPSHOTS=1 cargo test -p hdm-app --test NAME`, then the Designer |
| a `do` command or `tests/features.scenario` | `app/scripts/features.sh` (Mac) |
| `ffi/`, or `core/` code Android calls | `cargo test -p hd-ffi`, then `android/scripts/test-core.sh` |
| `android/` | `android/scripts/test-app.sh` (Mac: pictures and release build), else `--on any` |
| `extension/` | `node --test tests/extension`, and raise `version` in `extension/manifest.json` |
| `scripts/`, `tests/guard/`, `tests/release/` | `node --test tests/guard/*.test.mjs tests/release/*.test.mjs` |
| `docs/`, `design/`, trackers, top-level `.md` | nothing more: check.sh's change tier runs only security |

- The repository is public (since 2026-11-10). Releases: `scripts/release.sh` builds and checks the release's files from
  origin/main (HDM_RELEASE_REF=origin/BRANCH to try a branch), and `scripts/release.sh --publish` tags v<version> and
  publishes the release, marked Latest (a repo with only pre-releases shows none on its front page). The Android APK
  is built on the Mac and needs the release key there (`docs/agents/android.md`, "The published APK and its key").
  After publishing, `scripts/nas-apk.sh` copies the APK to dunkelherzmann's NAS (`/Volumes/NAS/Downloads/`, as
  `herbs-download-manager-<version>.apk`, his rule), checks the copy's SHA-256 and then removes the older
  `herbs-download-manager-*.apk` there, nothing else. If the share isn't mounted, or the copy fails, the release still
  stands and the run prints "the NAS copy is owed" with the command to run once it is mounted. `HDM_NAS_DIR` names
  another folder (its test, `tests/release/release-nas.test.mjs`, never touches the share). The two Windows
  files come from `.github/workflows/release-windows.yml` on GitHub's runner (release.sh starts it and downloads them;
  it only builds: a pushed tag starts nothing, and no workflow may write to a release, since only the Mac can sign),
  with `windows/install-windows.ps1` (installs as administrator without SmartScreen's warning; the files aren't
  code-signed: SignPath Foundation declined, and paid signing isn't wanted). On Linux, run a command in a build folder with `flatpak build build CMD`, not
  `flatpak-builder --run`: since fusermount3 3.18 on the Linux machine, `--run` fails with "Failure spawning rofiles-fuse"
  (2026-11-20; it also exits 1 even for `true`).

- Each change lands on the Mac's local trunk with the setup's `land.sh`: no pull request, no GitHub run. It runs
  `scripts/check.sh` in the `change` tier (below) and keeps every other gate (review, plan, trackers, humanizer, the
  Mac's whole-workspace clippy). Linux, Windows and Android are checked every night by `scripts/nightly.sh`.
  GitHub's clean runners (`.github/workflows/build.yml`: every test, then clippy's ratchet, on the Mac, Linux and
  Windows) start only for a published release, or by hand with `gh workflow run build.yml`; `release.sh` doesn't wait
  for them, since it asks for check.sh's full pass first.
  The `gui` and `full` tiers run the tier's cargo tests on the Linux and Windows machines through Master Control
  (`mc-exec linux|windows "…"`; other machine names go in the untracked `scripts/hosts.env`, see
  `scripts/hosts.env.example`).
  Its Linux check takes whichever is free first of the Linux worker (`linux`) and the Mac's arm64 Linux VM
  (`linux-vm`, a Lima VM slot.py starts and stops): slot.py's pooled lane `linux|linux-vm` puts the lane it granted in
  `{lane}`, the Master Control machine the check runs on, and the result line names it ("linux: passed (abc1234) on
  linux-vm"). Emulator runs held the one `linux` slot 20 to 55 minutes at a time (2026-12-07). Linux counts as down
  only when both are; `HDM_LINUX_HOST` naming another machine (or no slot.py) keeps the one `linux` slot; naming `linux` itself doesn't. To prove a change on one lane, pin it in the gui or full tier: `CHECK_TIER=gui scripts/check.sh --linux-lane linux` (the real worker) or `--linux-lane linux-vm` (or `CHECK_LINUX_LANE`, which `check-log.py run` passes on); it takes that lane's slot only, and a down lane is skipped and owed, not moved. The change tier refuses `--linux-lane`, and `--only` naming linux or windows, since it runs neither. In the VM the picture tests draw
  on lavapipe's Vulkan driver, named in `VK_ICD_FILENAMES`: left to wgpu's own pick, `app/tests/download.rs` (six
  tests at once) crashed with SIGSEGV in 2 runs of 4 there.
  Clippy runs as a ratchet: `scripts/clippy-baseline.py CLIPPY_ARGS` (check.sh on every machine, build.yml's three
  jobs) runs `cargo clippy --message-format=json`, prints each warning once and counts
  them by crate and lint, rustc's own lints and path dependencies' (`third-party/`) included. It fails on clippy's
  deny-level lints, as before, and on any crate's count of a lint above that system's baseline,
  `scripts/clippy-baseline/<mac|linux|windows>.json`; the warnings counted there pass, and moving code changes no
  count. A lower count passes and prints the command that lowers the baseline: `python3 scripts/clippy-baseline.py
  --update --workspace --all-targets`, run on that system (Linux and Windows through Master Control), committed in the
  same branch. A new warning is fixed, or allowed in the code with `#[allow(...)]` and a reason; the baseline is never
  raised to let one in. With `-p` (the change tier) the named crates are compared whole; their workspace dependencies,
  built without their tests, only for a rise. Each baseline names the clippy version and the Rust (`toolchain`) it
  was counted with. GitHub's jobs install that Rust first, so a rise there always fails; on a machine with another
  clippy (a new Rust brings new lints) a rise is printed but doesn't fail, and the baseline is counted again with
  `--update`, then the new `toolchain` reaches the runners with it. First counted on 2026-12-13 with clippy 0.1.99 (LibreGet study, item 1).
  **Code moves between the machines over the local network, never through GitHub** (dunkelherzmann, 2026-12-13; GitHub gets
  nothing until a release). The route, for every script that needs a commit on a worker: `scripts/send-commit.sh
  MACHINE SHA REF [--windows]` asks the worker's clone (`~/Projects/herbs-download-manager`) which commits it holds,
  bundles the commit without those (`git bundle`, a few MB), copies it with `mc-exec --put` and fetches it there into
  REF; a clone that holds the commit only gets REF set. Measured on 59 commits: 0.6 s to Linux, 1.1 s to Windows, against
  0.8 s and 3.3 s for `git push` over ssh (left out: Master Control is the route to the workers, ssh only for Unison,
  and the Linux VM lane has no ssh). check.sh sends the commit under test inside the machine's slot
  (`check-worker.sh --send`) as `refs/checks/run/<commit>-<pid>`, checks that commit out, and the run's clean step
  deletes the ref; a worker that can't be sent it fails its line. `test-app.sh`/`test-core.sh --on`, `mutants.sh` and
  `retake-pictures.sh` send theirs the same way, so a commit pushed nowhere runs there. The workers' own origin stays GitHub (read-only, for
  releases).
  check.sh runs in tiers (trial T6, 2026-12-07; `--tier` or `CHECK_TIER`, printed on its first line):
  - `change` (the default, each landing, since 2026-12-12): security, then on the Mac in its slot `cargo test` and clippy's
    ratchet (`--all-targets`) for each workspace crate with a changed file and every member that depends on one
    through a path dependency (a change in `core/` runs `-p hd-core -p hd-ffi -p hdm-app`; through a dev-dependency only
    that member's own tests join, so `tools/hd-mock` adds hd-core and hdm-app, not hd-ffi: X1's texts in
    `core/languages/` broke hdm-app's pictures on main when only hd-core ran, 2026-12-13; the whole
    workspace when `Cargo.toml`, `Cargo.lock`, `vendor/`, `third-party/` or `.cargo/` changed), the guard and release
    Node tests for `scripts/` and `tests/`, the extension's for `extension/`; "the Mac's run took N s" says how long.
    Linux and Windows print "skipped (change tier: nightly.sh's full check runs it)"; with nothing of those
    changed the Mac prints "skipped (docs only: ...)". It refuses `--linux-lane` and `--only linux|windows`.
  - `gui` (by hand, when a changed window shouldn't wait for the nightly): only the app's window and picture tests on Linux and Windows,
    the `app/tests/*.rs` files that use egui_kittest (`Harness`, snapshots), sorted from the checkout at run time, so a
    new test file sorts itself; the Mac and security print "skipped (gui tier)".
  - `full` (`CHECK_FULL=1`, `--tier full`): everything on every machine, the Mac even for a docs-only branch. A pass with no machine
    down records `refs/checks/full/<tree>` on origin ("full check recorded") and sends it to the Linux worker's and
    Windows' clones ("full check recorded on linux"; a failed send only warns), where their install gates read it; a
    merge with the same tree counts too.
  Installs and releases need that record: `scripts/full-check-gate.sh` runs in `build-mac.sh --install`,
  `build-linux.sh --install`, `package-windows.ps1` (not with `-Test`, nor on GitHub's runners) and
  `release.sh --publish`. It passes when the commit, or its nearest first-parent ancestor with a full pass, differs
  only in docs, designs, tracker fragments or top-level `.md` (not `THIRD-PARTY-NOTICES.md`), with no uncommitted
  changes to tracked files; otherwise run `CHECK_FULL=1 scripts/check.sh` on main first. `HDM_INSTALL_UNCHECKED="reason"`
  lets one install through and prints the reason.
  `scripts/nightly.sh` (launchd `org.dunkelherzmann.hdm-nightly`, 03:00, loaded by `scripts/nightly.sh --install`
  from the main checkout; run it by hand before `release.sh --publish`) runs the full gates on origin/main in its own
  detached worktree (`~/Projects/wt-hdm-nightly`), with no model: the full tier (`check.sh main`, which also records
  the full check for installs), the Android suite through `android/scripts/main-android.py run` in its slot (a pass
  recorded in the queue's `main-android.json` at this main, or at an earlier one with nothing since that its tests
  cover, holds), `scripts/mutants.sh` on the day's diff (since the last nightly's commit, Mac only; a missed mutant
  fails), and for window pictures changed in that diff one queue line asking for a Designer pass. Any failure adds
  ONE failure line (the Designer line is its own) to the agent queue's `herbs-download-manager.md` naming the failed gates and the logs
  (`agent-queue/logs/nightly-hdm-DATE/`) and shows a notification banner. A main that passed already runs nothing.
  Mutants are skipped once a gate above them has failed. The check, Android and mutants stages each get an estimate
  from the script's own past nights (`stages.tsv` in each night's logs, the 90% quantile of the last 10 finished runs,
  at least 20 minutes; else 150, 120 and 240 minutes), doubled for each night in a row that stopped the stage. A
  stage past 3x its estimate is stopped and fails the night;
  the running stage is in the lock folder's `stage` file. A Linux or Windows check that failed because the worker
  didn't answer gets the worker woken: Master Control is asked again, and a worker still silent gets a Wake-on-LAN
  packet to the hardware address kept in `agent-queue/nightly-worker-macs.txt`. It has 5 minutes to answer, then
  `check.sh --only` checks it again, once.
  check.sh takes a detached checkout at origin/BRANCH when BRANCH is named (`check.sh main`), which is how it runs there.
  One machine failed on a flake: rerun only it at the same commit and tier with `scripts/check.sh --only windows`
  (`linux`, `mac`, `security`, or several: `--only linux,windows`; through check-log.py: `CHECK_ONLY=windows python3
  …/check-log.py run`). The others count only from the earlier run's record of that exact commit and tier
  (`.build/check/runs/SHA.TIER`, written by every run whose checkout stayed at the commit), and only where it says
  "passed (COMMIT)"; their lines end "(earlier run, same commit)". A machine left out with no such pass fails ("not
  run (--only …)"), so exit 0 still means a passed line for every machine at the head, which is all land.sh
  reads. A new commit needs a full run. Before this, #294 and #297 each paid a full three-machine rerun.
  Never edit `scripts/check.sh` (or any shell script) while a background run of it is in flight: sh reads the file
  as it goes, and an edit made a failed Windows run report as passed.
  On Windows, check.sh and each mutants chunk first run `scripts/test-firewall-guard.ps1 -Ensure -Run NAME`, and
  `-Stop -Run NAME` when the run ends; the guard runs while any run holds it. It lists the test programs' deps folders
  (`hdm-check-*` targets, each `hdm-mutants-*` copy) every second and at once when an .exe appears, and gives each new
  test program an inbound Block rule about 30 ms after it is linked, so Windows' firewall never asks dunkelherzmann about it.
  The tests use loopback only, which the firewall doesn't filter. The guard also removes the rules whose program is
  gone. A prompt it misses is pressed Permitir from the Mac (`scripts/firewall-prompt-net.sh`, dunkelherzmann's standing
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
  Land only on its exit status 0 and a `passed` line for every machine: never judge it through `| tail`, which
  returns tail's status (#89 merged with Linux and Windows failing, 2026-11-10). The one exception is a machine marked
  down (`slot.py down MACHINE`, from the agent queue's `crew-slots.json`): dunkelherzmann's rule is to reroute and not hold
  work for a machine that stops answering, so check.sh skips it with "MACHINE: skipped (down), owed", adds the branch
  and commit to the queue's `owed-checks.md` (`slot.py owe`), and passes if the machines that ran pass. Run the owed
  check once the machine answers. A branch that changed only
  `docs/`, `design/`, `bugs.d/`, `enhancements.d/` or top-level `.md` files (not `THIRD-PARTY-NOTICES.md`) skips Linux
  and Windows too in the gui tier ("linux: skipped (docs only: the same code as main)"), the set
  `scripts/full-check-gate.sh` counts as no code change; the full tier still runs every machine.
  Every commit that lands raises the version (`scripts/version.sh`), a docs-only one too: land bookkeeping (bugs.md
  ticks, notes) before building the installs, or the installed copies are one behind main (2026-11-17). A build from
  anything but main shows main's number plus `+branch.N`.
- `scripts/mutants.sh` runs mutation testing (cargo-mutants) on `hd-core`'s code that the branch changes against `origin/main` (`-f FILE` for one file, `--all` for everything, which takes hours). It reports the mutants the tests missed in `.build/mutants/`; it doesn't block a merge. It takes the Mac's slot five mutants at a time (`MUTANTS_CHUNK`), so a waiting `scripts/check.sh` goes next; keep it that way. The Linux and Windows workers take chunks beside the Mac, each in its slot (`linux`, `windows`), from a checkout of this commit, sent over the local network (`scripts/send-commit.sh`), that they remove at the end; a machine takes a chunk only once it has its slot, so a busy slot holds none back. Commit every change first (uncommitted, the run stays on the Mac and says why; no push is needed; `MUTANTS_REMOTE=0` keeps it there). Each machine runs its own baseline; a worker that fails leaves the run and the others take its chunk, and one marked down (`slot.py down`) is skipped, owing nothing (a mutation run is a report); the report ends with how many chunks each machine ran, and a worker's left log (why it left) is copied with the run's log to `~/Library/Application Support/hdm-mutants/<branch>-<time>/` (not `~/Library/Logs`, which a cleaner app empties), since the worktree holding it goes after merging. A worker lane keeps everything it makes there in its own `hdm-mutants-BRANCH*` folders (cargo-mutants' copies of the tree through TMPDIR, or TMP and TEMP), on Linux in `~/.cache` (its `/tmp` is a 12 GB tmpfs with per-user quotas, where every chunk's build stopped with "Disk quota exceeded", 2026-12-10) and on Windows in %TEMP%; Linux clears its copies after each chunk and builds with line-tables-only debug info as Windows does. It removes them when it ends or is stopped, needs `LANE_NEED_GB` (6) free before its first chunk or leaves saying "disk low", and removes what runs that have gone left there (`~/.cache/hdm-mutants-lanes` on the Mac lists the runs going; others go after a day). Each worker chunk first checks its checkout is there; if it is gone, the lane leaves at once saying so, and its left log lists the folders with their times and `git worktree list` (a Windows checkout was emptied under its lane, 2026-12-06, cause not found). Linux needs the Mac's cargo-mutants version (`cargo install --locked cargo-mutants --version N`), and Windows caps each process through `scripts/mutants-job.py`'s job object. It runs one job and kills any of its build or test processes above 4 GB (`MUTANTS_JOBS`, `MUTANTS_MEM_GB`): five jobs beside the emulator took the Mac past 139 GB (2026-12-05); raise them only with the emulator idle. Run it before merging a change to `hd-core`'s logic and add tests for the missed mutants that matter. With `scripts/check.sh` waiting on the same Mac slot the two can pass 45 minutes: watch the run with a Monitor that prints each new missed mutant, so the wait isn't silent. Run it in the background: `hd-core`'s tests take about 70 s per mutant, so a changed file takes about 10 minutes.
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
