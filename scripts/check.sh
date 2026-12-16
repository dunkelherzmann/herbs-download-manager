#!/bin/sh
# Checks a pushed branch on dunkelherzmann's three machines before it lands on the local trunk (the setup's land.sh runs it).
# Land only on this script's exit status 0 and a "passed" line per machine, never judged through `| tail` (#89).
#
#   scripts/check.sh [--tier change|gui|full] [--only MACHINE[,MACHINE]] [--linux-lane linux|linux-vm] [BRANCH]
#                                            (default: the current branch, which must be pushed; a detached checkout
#                                            at origin/BRANCH works when BRANCH is named, as scripts/nightly.sh does)
#
# --linux-lane (or CHECK_LINUX_LANE) runs the Linux check on that lane only: linux, the Linux worker, or linux-vm, the
# Mac's Linux VM. Without it the check takes whichever is free first (below).
#
# --only (or CHECK_ONLY, which check-log.py run passes on) reruns only the named ones of security, mac, linux and
# windows, at the same commit and tier: the others count only from the earlier run's record of this exact commit
# (.build/check/runs/SHA.TIER, written at the end of every run whose checkout stayed at the commit), and only where it
# says "passed (COMMIT)". A machine with no such line fails ("not run (--only)"), so a passed line for every machine
# at the head is still the only way to exit 0. One machine's flake no longer costs a full rerun (#294, #297).
#
# Tiers (trial T6, 2026-12-07; two gate tiers since 2026-12-12), from --tier, CHECK_TIER (change by default) or
# CHECK_FULL=1 (full). Each change gets the change tier; the full gates (full tier on every machine, Android, mutants,
# the Designer) run nightly and before a release (scripts/nightly.sh).
# - change (each landing): security, and on the Mac only what the diff touches: `cargo test` and clippy's ratchet
#   (`--all-targets`, below) for each workspace crate with a changed file and every member that depends on one (the
#   whole workspace when Cargo.toml, Cargo.lock,
#   vendor/ or third-party/ changed), the guard and release Node tests for scripts/ and tests/, the extension's for
#   extension/. Linux and Windows are left to the nightly full check (scripts/nightly.sh). Docs and trackers alone run nothing
#   on the Mac ("mac: skipped (docs only ...)").
# - gui: only the app's window and picture tests (the app/tests/*.rs files that use egui_kittest), on Linux and Windows;
#   the Mac and security are skipped. Run by hand when a window changed and the nightly is too
#   far off.
# - full: everything on every machine, the Mac even for a docs-only change. A full pass with no machine down records
#   refs/checks/full/<tree> on origin and in the Linux and Windows clones, which installs and releases need
#   (scripts/full-check-gate.sh). Nothing goes to GitHub.
# - Mac (here, the full tier only): macos/scripts/build-mac.sh and scripts/test.sh, on the current checkout.
# - Linux and Windows are skipped too in the gui tier when the branch changed only docs/, design/, bugs.d/,
#   enhancements.d/ or top-level .md files other than THIRD-PARTY-NOTICES.md ("linux: skipped (docs only ...)").
# - Linux and Windows, through Master Control (mc-exec): the tier's cargo tests in a throwaway worktree of the commit
#   under test, sent from the Mac over the local network (scripts/send-commit.sh, below) (/tmp/hdm-check-BRANCH,
#   %TEMP%\hdm-check-BRANCH), so their own checkouts stay on main; builds are cached in
#   ~/.cache/hdm-check-target (hdm-check-target-<lock> for a branch whose Cargo.lock differs from main's). Before building, scripts/worker-disk.py removes that folder once it is over DISK_CAP_GB
#   keeps at most DISK_MAX_LOCKS lock folders, removes more while the disk is under DISK_WARN_GB free, and stops the
#   machine's check with "disk low on MACHINE" unless DISK_NEED_GB are free there.
# - On every machine, after the tests: clippy's ratchet, `scripts/clippy-baseline.py --workspace --all-targets`. It
#   fails on clippy's deny-level lints (real bugs) and on any crate's count of a lint above that system's baseline
#   (scripts/clippy-baseline/<os>.json): the warnings there today pass, a new one fails (LibreGet study, item 1).
# - First, without running anything: if the branch changed extension/, it must raise "version" in
#   extension/manifest.json too (docs/agents/extension.md), or the install steps never copy the new extension to his Downloads.
# - Then, on the Mac only and before the machines: security. `gitleaks detect` scans the whole git history for secrets
#   and fails on any finding (a false positive goes in .gitleaksignore, with a comment); `cargo audit` checks Cargo.lock
#   against the RustSec advisories and fails on a vulnerability (warnings such as unmaintained crates are only printed).
# - A machine marked down (`slot.py down`, from the agent queue's crew-slots.json: dunkelherzmann's rule, when a machine stops
#   answering, reroute and don't hold work for it) isn't run: its line reads "<machine>: skipped (down), owed", and
#   `slot.py owe` adds this branch and commit to the queue's owed-checks.md, to run once it answers.
# Prints one line for security and one per machine and exits non-zero if any that ran failed. Logs go to
# .build/check/<machine>.log and security.log, which the next run overwrites; a failed one is also copied to
# .build/check/failed/<machine>-<YYYYMMDD-HHMMSS>-<commit>.log (scripts/keep-failed-log.sh, the newest ten a machine),
# and its failure line names that copy.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# The Linux and Windows machines, by their Master Control names (`mctl machines`): linux and windows, or others from the
# environment or an untracked scripts/hosts.env (HDM_LINUX_HOST=name, HDM_WINDOWS_HOST=name) in this checkout or the main one.
for hosts in "$ROOT/scripts/hosts.env" "$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)/../scripts/hosts.env"; do
    if [ -f "$hosts" ]; then . "$hosts"; break; fi
done
LINUX_MACHINE="${HDM_LINUX_HOST:-linux}"
LINUX_INSTALLS="$LINUX_MACHINE"  # the Linux machine whose clone keeps full-check records (not a lane picked below)
WINDOWS_MACHINE="${HDM_WINDOWS_HOST:-windows}"
ONLY="${CHECK_ONLY:-}" BRANCH="" LINUX_LANE="${CHECK_LINUX_LANE:-}" TIER="${CHECK_TIER:-change}"
[ "${CHECK_FULL:-}" = 1 ] && TIER=full
while [ $# -gt 0 ]; do
    case "$1" in
        --only) [ $# -ge 2 ] || { echo "check.sh: --only needs security, mac, linux or windows" >&2; exit 2; }; ONLY="$2"; shift 2 ;;
        --only=*) ONLY="${1#--only=}"; shift ;;
        --linux-lane) [ $# -ge 2 ] || { echo "check.sh: --linux-lane needs linux or linux-vm" >&2; exit 2; }; LINUX_LANE="$2"; shift 2 ;;
        --linux-lane=*) LINUX_LANE="${1#--linux-lane=}"; shift ;;
        --tier) [ $# -ge 2 ] || { echo "check.sh: --tier needs change, gui or full" >&2; exit 2; }; TIER="$2"; shift 2 ;;
        --tier=*) TIER="${1#--tier=}"; shift ;;
        -*) echo "check.sh: unknown option $1 (scripts/check.sh [--tier change|gui|full] [--only MACHINE[,MACHINE]] [--linux-lane linux|linux-vm] [BRANCH])" >&2; exit 2 ;;
        *) BRANCH="$1"; shift ;;
    esac
done
set -f  # a name like '*' stays itself, not the folder's files
for m in $(printf '%s' "$ONLY" | tr ',' ' '); do
    case "$m" in security|mac|linux|windows) ;; *) echo "check.sh: --only takes security, mac, linux or windows, not \"$m\"" >&2; exit 2 ;; esac
done
set +f
case "$LINUX_LANE" in
    ""|linux|linux-vm) ;;
    *) echo "check.sh: --linux-lane takes linux (the Linux worker) or linux-vm (the Mac's Linux VM), not \"$LINUX_LANE\"" >&2; exit 2 ;;
esac
if [ -n "$LINUX_LANE" ] && [ "$LINUX_MACHINE" != linux ]; then
    echo "check.sh: --linux-lane picks a lane of the default Linux machines, but HDM_LINUX_HOST names $LINUX_MACHINE" >&2; exit 2
fi
if [ -n "$ONLY" ] && [ -z "$(printf '%s' "$ONLY" | tr -d ', ')" ]; then
    echo "check.sh: --only names no machine (security, mac, linux or windows)" >&2; exit 2
fi
CURRENT="$(git -C "$ROOT" branch --show-current)"
[ -n "$BRANCH" ] || BRANCH="$CURRENT"
if [ -z "$BRANCH" ]; then  # a detached HEAD has no branch: git's "ambiguous argument 'origin/'" said nothing useful
    echo "check.sh: detached HEAD: check out a branch (pushed to origin, whose copy is what's checked)" >&2
    exit 2
fi
LOGS="$ROOT/.build/check"
case "$TIER" in
    change) echo "tier: change (security; the Mac: what the diff touches; linux and windows: nightly.sh's full check; CHECK_FULL=1 runs all)" ;;
    gui) echo "tier: gui (linux and windows: window and picture tests only)" ;;
    full) echo "tier: full (every test on every machine)" ;;
    *) echo "check.sh: the tier is change, gui or full, not \"$TIER\"" >&2; exit 2 ;;
esac
# A run asked for a machine the change tier doesn't check refuses, rather than print "skipped" and pass having tested
# nothing (PR 313's review).
if [ "$TIER" = change ] && { [ -n "$LINUX_LANE" ] || case ",$ONLY," in *,linux,*|*,windows,*) true ;; *) false ;; esac; }; then
    echo "check.sh: the change tier runs no Linux or Windows check (nightly.sh's full check does): run it with CHECK_FULL=1 (CHECK_TIER=gui for their window tests)" >&2
    exit 2
fi
mkdir -p "$LOGS"
rm -f "$LOGS"/*.status "$LOGS"/*.reused

# A detached checkout (scripts/nightly.sh's worktree of origin/main) passes when it is at origin/BRANCH (below).
if [ -n "$CURRENT" ] && [ "$CURRENT" != "$BRANCH" ]; then
    echo "check.sh: the Mac check runs on the current checkout; switch to $BRANCH first" >&2
    exit 2
fi
git -C "$ROOT" fetch -q origin "$BRANCH" || { echo "check.sh: $BRANCH isn't pushed" >&2; exit 2; }
if [ "$(git -C "$ROOT" rev-parse HEAD)" != "$(git -C "$ROOT" rev-parse "origin/$BRANCH")" ]; then
    echo "check.sh: push $BRANCH to origin first; the checkout must be what's on origin" >&2
    exit 2
fi
COMMIT="$(git -C "$ROOT" rev-parse --short HEAD)"
# The commit and tree this run tests, kept for the record at the end: a commit made meanwhile isn't what was tested.
SHA="$(git -C "$ROOT" rev-parse HEAD)"
TREE="$(git -C "$ROOT" rev-parse "HEAD^{tree}")"
# --only: what this run runs, and the earlier run's record it takes the rest from (same commit, same tier).
DIRTY_START="$(git -C "$ROOT" status --porcelain --untracked-files=no)"
RECORD="$LOGS/runs/$SHA.$TIER"
[ -n "$ONLY" ] && echo "only: $ONLY (the rest from the earlier run at $COMMIT, where it passed)"
wanted() { [ -z "$ONLY" ] || case ",$ONLY," in *",$1,"*) true ;; *) false ;; esac; }
# A machine left out keeps the earlier run's line only when that says "passed (COMMIT)" (the record is the commit's
# own); anything else (failed, down and owed, no record) fails it, naming what the record had.
reuse() {
    line="$(grep -s "^$1: " "$RECORD" | head -1)"
    case "$line" in
        # A pinned Linux lane (--linux-lane) takes only a pass from that lane.
        "$1: passed ($COMMIT) on "*) if [ "$1" = linux ] && [ -n "$LINUX_LANE" ] && [ "${line##* on }" != "$LINUX_LANE" ]; then
            echo noprior >"$LOGS/$1.status"; line="$line, not on the pinned lane $LINUX_LANE"
        else echo 0 >"$LOGS/$1.status"; fi ;;
        "$1: passed ($COMMIT)"*) echo 0 >"$LOGS/$1.status" ;;
        *) echo noprior >"$LOGS/$1.status"; line="${line:-no record of $1}" ;;
    esac
    printf '%s\n' "$line" >"$LOGS/$1.reused"
}
# A full run is recorded for the commit's tree, so the Mac must test exactly that: no uncommitted tracked changes.
if [ "$TIER" = full ] && [ -n "$(git -C "$ROOT" status --porcelain --untracked-files=no)" ]; then
    echo "check.sh: uncommitted changes in $ROOT: a full check proves the commit, so commit or stash them first" >&2
    exit 2
fi

# Every change to extension/ raises its manifest's version: compared with where the branch left main.
git -C "$ROOT" fetch -q origin main || { echo "check.sh: can't fetch origin/main" >&2; exit 2; }
BASE="$(git -C "$ROOT" merge-base HEAD origin/main)"
if ! git -C "$ROOT" diff --quiet "$BASE" HEAD -- extension/; then
    ext_version() { git -C "$ROOT" show "${1}:extension/manifest.json" 2>/dev/null | sed -n 's/^ *"version" *: *"\([^"]*\)".*/\1/p'; }
    OLD_EXT="$(ext_version "$BASE")"
    NEW_EXT="$(ext_version HEAD)"
    if [ "$OLD_EXT" = "$NEW_EXT" ]; then
        echo "extension: FAILED ($COMMIT), extension/ changed but its manifest's version is still ${NEW_EXT:-unknown}: raise it (docs/agents/extension.md)"
        exit 1
    fi
    # A new version only for a real change: with the version left out (the manifest's and SCRIPT_VERSION in
    # background.js), the extension must differ from main's, or the new version would be an empty update (dunkelherzmann, 2026-11-26).
    unversioned() {
        git -C "$ROOT" ls-tree -r "$1" extension | grep -v -E '	extension/(manifest\.json|background\.js)$'
        git -C "$ROOT" show "${1}:extension/manifest.json" | grep -v -E '^ *"version" *:'
        git -C "$ROOT" show "${1}:extension/background.js" | grep -v -E '^const SCRIPT_VERSION = '
    }
    if [ "$(unversioned "$BASE" | shasum)" = "$(unversioned HEAD | shasum)" ]; then
        echo "extension: FAILED ($COMMIT), only the version changed ($OLD_EXT to $NEW_EXT): leave it at $OLD_EXT; a new version needs a real change (docs/agents/extension.md)"
        exit 1
    fi
fi
# Heavy runs take their machine's slot first (slot.py in dunkelherzmann's setup): one at a time per machine, first come first
# served, so parallel sessions queue here and not on messages. Without slot.py, runs go straight ahead.
SLOT="$HOME/.agents/library/owner-preferences/scripts/slot.py"
in_slot() {
    res=$1 gb=$2; shift 2
    if [ -f "$SLOT" ]; then python3 "$SLOT" run "$res" --gb "$gb" --who "check.sh $BRANCH" -- "$@"; else "$@"; fi
}
# With slots, a machine's run has its machine to itself: scripts/check-worker.sh may then stop any check run still
# going there. Without them another session's check may be running beside this one.
ALONE=""
[ -f "$SLOT" ] && ALONE=--alone
# A machine marked down is skipped, its check owed (slot.py down/owe); without slot.py every machine runs.
is_down() { [ -f "$SLOT" ] && python3 "$SLOT" down "$1"; }
# The Linux check takes whichever is free first of the Linux worker (linux) and the Mac's arm64 Linux VM (linux-vm):
# emulator runs held the one linux slot 20 to 55 minutes at a time while check.sh waited (2026-12-07). slot.py names
# the lane it granted in {lane}, which is also that machine's Master Control name. A machine named in HDM_LINUX_HOST
# (or a setup without slot.py) keeps the one linux slot; naming the worker itself ("linux", as the main checkout's
# hosts.env does) doesn't: it pinned every run there while the VM sat idle (2026-12-08). Down only when every lane is down.
# --linux-lane linux|linux-vm (CHECK_LINUX_LANE) pins the check to that one lane and its slot: with the pool nothing
# could prove a change on the real worker, a proof meant for it went to linux-vm (2026-12-08).
LINUX_SLOT=linux
if [ -n "$LINUX_LANE" ]; then
    LINUX_SLOT="$LINUX_LANE"
    LINUX_MACHINE="$LINUX_LANE"
elif [ -f "$SLOT" ] && [ "$LINUX_MACHINE" = linux ]; then
    LINUX_SLOT="linux|linux-vm"
    LINUX_MACHINE="{lane}"
fi
linux_down() { for lane in $(printf '%s' "$LINUX_SLOT" | tr '|' ' '); do is_down "$lane" || return 1; done; }
# The change tier leaves Linux and Windows to the nightly full check: the local slots waited for hours a day on
# builds and tests per change (trial T24, 2026-12-08).
# A branch that changed only docs, designs, tracker fragments or top-level Markdown (not THIRD-PARTY-NOTICES.md, which
# ships in the app and a test reads) builds the same code as main, so the gui tier leaves Linux and Windows to other
# runs too ("linux: skipped (docs only ...)"), the set scripts/full-check-gate.sh treats as no code change. Windows
# was 94% busy while docs-only PRs queued for it (trial T13, 2026-12-08). android/ isn't in it: a Rust test reads it.
# Security still runs; the full tier runs everything. A file moved out of code counts by its old path (--no-renames).
CHANGED="$(git -C "$ROOT" diff --name-only --no-renames "$BASE" HEAD)"
SKIP_WORKERS=""
if [ "$TIER" = change ]; then
    SKIP_WORKERS="change tier: nightly.sh's full check runs it"
elif [ "$TIER" != full ] && [ -n "$CHANGED" ] && ! printf '%s\n' "$CHANGED" | grep -q -x 'THIRD-PARTY-NOTICES.md' \
    && ! printf '%s\n' "$CHANGED" | grep -v -E '^(docs|design|bugs\.d|enhancements\.d)/|^[^/]+\.md$' | grep -q .; then
    SKIP_WORKERS="docs only: the same code as main"
fi
if [ -n "$SKIP_WORKERS" ]; then
    for m in linux windows; do echo "$SKIP_WORKERS" >"$LOGS/$m.log"; echo skipped >"$LOGS/$m.status"; done
fi
# Security, on the Mac only (gitleaks and cargo-audit are installed there, ~/.agents/config/tools.json:
# `python3 ~/.agents/sync/agents.py tools --install`). Its line is printed with the machines' below.
if [ "$TIER" = gui ]; then
    echo "gui tier" >"$LOGS/security.log"
    echo skipped >"$LOGS/security.status"
elif ! wanted security; then
    reuse security
else
    (cd "$ROOT" && PATH="$HOME/.local/bin:$PATH" && gitleaks detect --no-banner --no-color --redact 2>&1 \
        && cargo audit 2>&1) >"$LOGS/security.log" 2>&1
    echo $? >"$LOGS/security.status"
fi

# What Linux and Windows run. The app's window and picture tests are the app/tests files that use egui_kittest
# (Harness, snapshots), sorted from this checkout, so a new test file sorts itself; the rest are unit tests.
GUI_TESTS="" UNIT_TESTS=""
for f in "$ROOT"/app/tests/*.rs; do
    [ -f "$f" ] || continue
    if grep -q -E 'Harness|kittest|snapshot' "$f"; then GUI_TESTS="$GUI_TESTS --test $(basename "$f" .rs)"
    else UNIT_TESTS="$UNIT_TESTS --test $(basename "$f" .rs)"; fi
done
# Windows runs the window and picture tests one at a time (--test-threads 1), everything else in parallel: several
# wgpu harnesses at once crashed a test binary there (0xc0000005) in about.rs and add.rs, never one at a time
# (bugs.d/fix-quarantine-about-windows.md, 2026-12-08). GitHub's Windows job does the same (build.yml).
case "$TIER" in
    change) CARGO_RUN="" WINDOWS_RUN="" ;;  # not run: Linux and Windows are skipped above
    gui) CARGO_RUN="cargo test -p hdm-app${GUI_TESTS:- --test none-found} 2>&1"
        WINDOWS_RUN="cargo test -p hdm-app${GUI_TESTS:- --test none-found} -- --test-threads 1 2>&1" ;;
    full) CARGO_RUN="cargo test --workspace 2>&1 && python3 scripts/clippy-baseline.py --workspace --all-targets 2>&1"
        WINDOWS_RUN="cargo test --workspace --exclude hdm-app 2>&1 && cargo test -p hdm-app --lib --bins$UNIT_TESTS 2>&1 \
&& cargo test -p hdm-app --doc 2>&1 && cargo test -p hdm-app$GUI_TESTS -- --test-threads 1 2>&1 \
&& python scripts/clippy-baseline.py --workspace --all-targets 2>&1" ;;
esac

# The workers' disks: one check build there took 18 GB on Linux and 15.4 GB on Windows, and the shared build folder grew
# to 65 GB one branch after another until Linux's disk was full (2026-12-06). Over the cap it goes whole, so the next
# build starts cold; a build needs DISK_NEED_GB free beside it, or the machine's check fails naming the cause.
DISK_CAP_GB=25
DISK_NEED_GB=20
# At most DISK_MAX_LOCKS hdm-check-target-<lock> folders stay on a worker, this run's own counted, the least recently
# used going first; and other lock folders go, least recently used first, while the disk is under the Overlord's warn
# line (DISK_WARN_GB): one folder per open branch's lock held 50 GB on Linux, down to 31 GB free (2026-12-08).
DISK_WARN_GB=25
DISK_MAX_LOCKS=1
# A branch whose Cargo.lock differs from main's builds in a folder of its own, hdm-check-target-<lock>: switching the
# shared folder between lock files recompiled most crates each time, so the branch with new crates and the runs on either
# side of it took 385-399 s on Linux against about 225 (2026-12-08). worker-disk.py removes a lock's folder once no
# branch on origin has that lock (KEEP_LOCKS, empty when origin can't be listed: then none goes) and, short of space,
# the other locks' folders oldest first.
LOCK="$(git -C "$ROOT" rev-parse --short=12 HEAD:Cargo.lock 2>/dev/null)"
TARGET=hdm-check-target
if [ -n "$LOCK" ] && [ "$LOCK" != "$(git -C "$ROOT" rev-parse --short=12 origin/main:Cargo.lock 2>/dev/null)" ]; then
    TARGET=hdm-check-target-${LOCK}
fi
KEEP_LOCKS=""
if git -C "$ROOT" fetch -q --prune origin 2>/dev/null; then
    locks="$(git -C "$ROOT" for-each-ref --format='%(refname)' refs/remotes/origin | while read -r ref; do
        git -C "$ROOT" rev-parse --short=12 "$ref:Cargo.lock" 2>/dev/null; done | sort -u | paste -sd, -)"
    [ -n "$locks" ] && KEEP_LOCKS=" --keep-locks $locks"
fi

# How the workers get the commit under test: the Mac sends it over the local network into their clone as
# refs/checks/run/<commit>-<pid>, through Master Control (scripts/send-commit.sh, a git bundle of what the clone lacks),
# inside the machine's slot, and the run's clean step deletes it. Their origin is GitHub, which gets nothing until a
# release (dunkelherzmann, 2026-12-13): fetching it tested an older tree there, and pushing each run there broke the hold.
# The pid keeps two runs of one commit apart.
RUN_REF="refs/checks/run/$SHA-$$"

# Each branch checks in its own folder: sessions check their branches at the same time, and one run deleting the
# shared folder under another's tests failed them (2026-11-10).
DIR="hdm-check-$(printf '%s' "$BRANCH" | tr -c 'A-Za-z0-9' '-')"

# Each run removes its folder when it ends, passed or failed (scripts/check-worker.sh, which keeps the check's exit
# status), a failed run's new and diff pictures first copied to .build/check/failed/ (--pictures). A run that was killed leaves it, so each run also first removes check folders over a day old (any
# branch's). A day leaves alone the checks other sessions are running now. A run killed inside `git worktree add`
# leaves its entry locked ("initializing"), which prune keeps and the next add refuses, so the entry is unlocked first
# (a Windows check failed at once on this, 2026-12-07). In the Linux VM the picture tests draw on lavapipe's Vulkan
# driver, named outright: left to choose, wgpu's tests ran six at a time crashed (SIGSEGV) in 2 runs of 4 there, and
# none in 8 on lavapipe (2026-12-07).
if [ -n "$SKIP_WORKERS" ]; then :; elif ! wanted linux; then reuse linux; elif linux_down; then echo down >"$LOGS/linux.status"; else
(in_slot "$LINUX_SLOT" 0 sh "$ROOT/scripts/check-worker.sh" "$LINUX_MACHINE" "echo hdm-check-machine: $LINUX_MACHINE \
    && if [ $LINUX_MACHINE = linux-vm ]; then export VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json; fi \
    && cd ~/Projects/herbs-download-manager \
    && (find /tmp -maxdepth 1 -name 'hdm-check-*' -mmin +1440 -exec rm -rf {} + || true) && rm -rf /tmp/$DIR \
    && (git worktree unlock /tmp/$DIR 2>/dev/null || true) && git worktree prune && git worktree add -q --detach /tmp/$DIR $SHA && cd /tmp/$DIR \
    && python3 scripts/worker-disk.py --machine $LINUX_MACHINE --target \$HOME/.cache/$TARGET --cap-gb $DISK_CAP_GB --locks \$HOME/.cache/hdm-check-target$KEEP_LOCKS --max-locks $DISK_MAX_LOCKS --warn-gb $DISK_WARN_GB --need-gb $DISK_NEED_GB \
    && export PATH=\$HOME/.cargo/bin:\$PATH CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_TARGET_DIR=\$HOME/.cache/$TARGET && $CARGO_RUN" \
    "cd ~/Projects/herbs-download-manager && git worktree remove --force /tmp/$DIR; git update-ref -d $RUN_REF" \
    $ALONE --pictures /tmp/$DIR --send $SHA $RUN_REF \
    >"$LOGS/linux.log" 2>&1; echo $? >"$LOGS/linux.status") &
fi

# Master Control runs Windows commands in cmd. Rust goes in with rustup, into %USERPROFILE%\.cargo\bin.
# Test and clippy builds there keep only line tables as debug info (panics still name file and line): with full debug
# info the 24 jobs committed 40 GB, which thrashed the machine while it had 15.6 GB of RAM, and the build folder was
# twice the size (2026-12-06, bugs.md).
# The skill junctions a Windows worktree may get come off first, each as a link only: removing through one would reach
# the library it points at.
if [ -n "$SKIP_WORKERS" ]; then :; elif ! wanted windows; then reuse windows; elif is_down windows; then echo down >"$LOGS/windows.status"; else
(sh "$ROOT/scripts/firewall-prompt-net.sh" "$WINDOWS_MACHINE" $$ >"$LOGS/windows-firewall.log" 2>&1 &
in_slot windows 0 sh "$ROOT/scripts/check-worker.sh" "$WINDOWS_MACHINE" "cd /d %USERPROFILE%\\Projects\\herbs-download-manager \
    && (forfiles /p %TEMP% /m hdm-check-* /d -1 /c \"cmd /c if @isdir==TRUE rmdir /s /q @path\" >nul 2>&1) \
    & (if exist %TEMP%\\$DIR rmdir /s /q %TEMP%\\$DIR) & (git worktree unlock %TEMP%\\$DIR >nul 2>&1) & git worktree prune \
    && git worktree add -q --detach %TEMP%\\$DIR $SHA && cd /d %TEMP%\\$DIR \
    && powershell -NoProfile -ExecutionPolicy Bypass -File scripts\\test-firewall-guard.ps1 -Ensure -Run $DIR \
    && python scripts\\worker-disk.py --machine $WINDOWS_MACHINE --target %USERPROFILE%\\.cache\\$TARGET --cap-gb $DISK_CAP_GB --locks %USERPROFILE%\\.cache\\hdm-check-target$KEEP_LOCKS --max-locks $DISK_MAX_LOCKS --warn-gb $DISK_WARN_GB --need-gb $DISK_NEED_GB \
    && set PATH=%USERPROFILE%\\.cargo\\bin;%PATH%&& set CARGO_PROFILE_DEV_DEBUG=line-tables-only&& set CARGO_TARGET_DIR=%USERPROFILE%\\.cache\\$TARGET&& $WINDOWS_RUN" \
    "cd /d %USERPROFILE%\\Projects\\herbs-download-manager \
    && (for /f \"delims=\" %j in ('dir /al /s /b %TEMP%\\$DIR\\.agents %TEMP%\\$DIR\\.claude 2^>nul') do @rmdir \"%j\") \
    & git worktree remove --force %TEMP%\\$DIR \
    & (if exist %USERPROFILE%\\.cache\\hdm-firewall-guard\\test-firewall-guard.ps1 powershell -NoProfile -ExecutionPolicy Bypass -File %USERPROFILE%\\.cache\\hdm-firewall-guard\\test-firewall-guard.ps1 -Stop -Run $DIR) \
    & git update-ref -d $RUN_REF" \
    $ALONE --pictures "%TEMP%\\$DIR" --send $SHA $RUN_REF --windows \
    >"$LOGS/windows.log" 2>&1; echo $? >"$LOGS/windows.status") &
fi

# The change tier's Mac run: only what the diff touches (above). A file's crate is the workspace member whose folder
# holds it; the workspace's own files (Cargo.toml, Cargo.lock, vendor/, third-party/, .cargo/) and
# tests/features.scenario build every crate. The members that depend on a changed crate join below.
MAC_CHANGE=""
if [ "$TIER" = change ]; then
    MEMBERS="$(sed -n '/^\[workspace\]/,/^\[/s/^members *= *\[\(.*\)\]/\1/p' "$ROOT/Cargo.toml" | tr -d '" ' | tr ',' ' ')"
    CRATES="" NODE_TESTS=""
    set -f  # a path is itself, never a pattern
    for f in $CHANGED; do
        case "$f" in
            # tests/features.scenario is read by the core and the app's tests alike.
            Cargo.toml|Cargo.lock|vendor/*|third-party/*|.cargo/*|rust-toolchain*|tests/features.scenario) CRATES=" --workspace"; continue ;;
            scripts/*|macos/*|linux/*|windows/*|tests/guard/*|tests/release/*) case "$NODE_TESTS" in *guard*) ;; *) NODE_TESTS="$NODE_TESTS tests/guard/*.test.mjs tests/release/*.test.mjs" ;; esac ;;
            extension/*|tests/extension/*) case "$NODE_TESTS" in *extension*) ;; *) NODE_TESTS="$NODE_TESTS tests/extension/*.test.js" ;; esac ;;
        esac
        [ "$CRATES" = " --workspace" ] && continue
        for m in $MEMBERS; do
            case "$f" in "$m"/*)
                pkg="$(sed -n '/^\[package\]/,/^\[/s/^name *= *"\(.*\)"/\1/p' "$ROOT/$m/Cargo.toml" | head -1)"
                case "$CRATES " in *" -p $pkg "*) ;; *) [ -n "$pkg" ] && CRATES="$CRATES -p $pkg" ;; esac ;;
            esac
        done
    done
    set +f
    # A changed crate's dependents run too: a change in core/ (X1's texts in core/languages/) broke hdm-app's pictures,
    # and a branch landed on the local trunk (land.sh) has no GitHub run to catch it (2026-12-13). A member that
    # depends on a changed one through a path dependency joins; one that takes it as a dev-dependency joins for its
    # own tests only, so its dependents don't follow.
    if [ -n "$CRATES" ] && [ "$CRATES" != " --workspace" ]; then
        CRATES="$(python3 - "$ROOT" "$CRATES" $MEMBERS <<'PY'
import os, sys, tomllib
root, picked, members = sys.argv[1], sys.argv[2].split()[1::2], sys.argv[3:]
names, uses = {}, {}  # member folder -> package name; package -> [(dependent, through a dev-dependency)]
tables = {}
for m in members:
    try:
        with open(os.path.join(root, m, "Cargo.toml"), "rb") as f:
            t = tomllib.load(f)
    except (OSError, tomllib.TOMLDecodeError):
        continue
    names[m] = t.get("package", {}).get("name")
    tables[m] = t
for m, t in tables.items():
    sections = [(t, k) for k in ("dependencies", "build-dependencies", "dev-dependencies")]
    sections += [(v, k) for v in t.get("target", {}).values() for k in ("dependencies", "build-dependencies", "dev-dependencies")]
    for table, kind in sections:
        for dep in (table.get(kind) or {}).values():
            if isinstance(dep, dict) and "path" in dep:
                folder = os.path.relpath(os.path.normpath(os.path.join(root, m, dep["path"])), root).replace(os.sep, "/")
                if names.get(folder) and names.get(m):
                    uses.setdefault(names[folder], []).append((names[m], kind == "dev-dependencies"))
# A crate reached first through a dev-dependency and later through a plain one is still expanded the second time.
out, todo, expanded = list(picked), list(picked), set(picked)
while todo:
    for user, dev in uses.get(todo.pop(0), []):
        if user not in out:
            out.append(user)
        if not dev and user not in expanded:
            expanded.add(user)
            todo.append(user)
print("".join(" -p " + n for n in out))
PY
)" || CRATES=""
        # Without the dependents' list (no python3 or tomllib), the whole workspace: never fewer crates than needed.
        [ -n "$CRATES" ] || CRATES=" --workspace"
    fi
    [ -n "$CRATES" ] && MAC_CHANGE="cargo test$CRATES 2>&1 && python3 scripts/clippy-baseline.py$CRATES --all-targets 2>&1"
    [ -n "$NODE_TESTS" ] && MAC_CHANGE="${MAC_CHANGE:+$MAC_CHANGE && }node --test$NODE_TESTS 2>&1"
fi

# The Mac phase runs in the full tier, and in the change tier for what the diff touches.
if [ "$TIER" = change ] && [ -n "$MAC_CHANGE" ]; then
    if ! wanted mac; then
        reuse mac
    else
        echo "change tier on the Mac: $MAC_CHANGE"
        # The wait for the Mac's slot is told apart from the run: a queue behind other sessions' checks (525 s on #470)
        # is not the check's own time.
        start=$(date +%s)
        rm -f "$LOGS/mac.began"
        (cd "$ROOT" && echo "change tier: $MAC_CHANGE" \
            && in_slot mac 6 sh -c "date +%s >'$LOGS/mac.began'; $MAC_CHANGE") >"$LOGS/mac.log" 2>&1
        echo $? >"$LOGS/mac.status"
        began=$(cat "$LOGS/mac.began" 2>/dev/null || echo "$start")
        echo "the Mac's run took $(( $(date +%s) - began )) s, after $(( began - start )) s waiting for its slot"
    fi
elif [ "$TIER" = change ]; then
    echo "docs only: no crate, script or extension changed" >"$LOGS/mac.log"
    echo skipped >"$LOGS/mac.status"
elif [ "$TIER" != full ]; then
    if [ "$TIER" = gui ]; then echo "gui tier" >"$LOGS/mac.log"; else echo "$SKIP_WORKERS" >"$LOGS/mac.log"; fi
    echo skipped >"$LOGS/mac.status"
elif ! wanted mac; then
    reuse mac
else
    (cd "$ROOT" && in_slot mac 6 sh -c 'macos/scripts/build-mac.sh && scripts/test.sh && python3 scripts/clippy-baseline.py --workspace --all-targets 2>&1') >"$LOGS/mac.log" 2>&1
    echo $? >"$LOGS/mac.status"
fi
wait

failed=0
PASSED_LINES=""
for m in security mac linux windows; do
    s="$(cat "$LOGS/$m.status" 2>/dev/null || echo 1)"
    # Which machine ran it, where a lane was picked (linux or linux-vm).
    on="$(sed -n 's/^hdm-check-machine: \(.*\)/ on \1/p' "$LOGS/$m.log" 2>/dev/null | head -1)"
    if [ "$s" = 0 ] && [ -f "$LOGS/$m.reused" ]; then
        line="$(cat "$LOGS/$m.reused")"
        echo "$line (earlier run, same commit)"
        PASSED_LINES="$PASSED_LINES$line
"
    elif [ "$s" = noprior ]; then
        failed=1
        echo "$m: FAILED ($COMMIT), not run (--only $ONLY) and the earlier run at this commit didn't pass it ($(cat "$LOGS/$m.reused")): add it to --only, or run without --only"
    elif [ "$s" = 0 ]; then
        echo "$m: passed ($COMMIT)$on"
        PASSED_LINES="$PASSED_LINES$m: passed ($COMMIT)$on
"
    elif [ "$s" = down ]; then
        python3 "$SLOT" owe "$m" "$ROOT" || failed=1
    elif [ "$s" = skipped ]; then
        echo "$m: skipped ($(head -1 "$LOGS/$m.log"))"
    else
        failed=1
        # The next run overwrites $m.log: a copy of a failed one is kept under failed/ (the newest ten a machine).
        kept="$(sh "$ROOT/scripts/keep-failed-log.sh" "$LOGS/$m.log" "$m" "$COMMIT")" || kept="$LOGS/$m.log"
        echo "$m: FAILED ($COMMIT)$on, see $kept"
        grep -E "disk low on|panicked|didn't start|FAILED|error(\[|:)|leaks found|^(RuleID|File|Crate|ID):|not found|^clippy: FAILED|^    [a-z_-]+ [a-z_:]+: [0-9]+, baseline" "$LOGS/$m.log" | head -8 | sed 's/^/    /'
    fi
done
# This run's passes, fresh or kept, are the record a later --only run at this commit takes the rest from: only when
# the checkout was the commit from start to end, so a Mac pass is the commit's own.
if [ "$(git -C "$ROOT" rev-parse HEAD)" = "$SHA" ] && [ -z "$DIRTY_START" ] \
    && [ -z "$(git -C "$ROOT" status --porcelain --untracked-files=no)" ]; then
    mkdir -p "$LOGS/runs"
    printf '%s' "$PASSED_LINES" >"$RECORD"
    find "$LOGS/runs" -type f -mtime +14 -exec rm -f {} + 2>/dev/null
fi
# A full pass on every machine, none down, is recorded on origin for installs and releases (scripts/full-check-gate.sh).
# The record names the tree, so the merge of this commit into main, with the same tree, counts too.
if [ "$TIER" = full ] && [ "$failed" = 0 ] && [ "$(cat "$LOGS"/*.status | sort -u)" = 0 ]; then
  if [ "$(git -C "$ROOT" rev-parse HEAD)" != "$SHA" ] || [ -n "$(git -C "$ROOT" status --porcelain --untracked-files=no)" ]; then
    echo "warning: the checkout changed during the run (a commit or an edit), so the Mac may not have tested $COMMIT: no full check recorded" >&2
  else
    # The same tree reached through another commit is recorded already: a push would be refused as not a fast-forward.
    if git -C "$ROOT" ls-remote --exit-code -q origin "refs/checks/full/$TREE" >/dev/null 2>&1; then
        echo "full check recorded: refs/checks/full/$TREE (already there)"
    elif git -C "$ROOT" push -q origin "$SHA:refs/checks/full/$TREE"; then
        echo "full check recorded: refs/checks/full/$TREE"
    else
        echo "warning: couldn't record the full check on origin; installs of this commit will ask for one" >&2
    fi
    # Linux's and Windows' install gates read the record in their own clone (their origin is GitHub, which gets
    # nothing until a release): it is sent there over the local network as on each run. A failed send only warns, as
    # the pass itself stands.
    for m in "$LINUX_INSTALLS" "$WINDOWS_MACHINE"; do
        win=""; [ "$m" = "$WINDOWS_MACHINE" ] && win=--windows
        if sh "$ROOT/scripts/send-commit.sh" "$m" "$SHA" "refs/checks/full/$TREE" $win; then
            echo "full check recorded on $m: refs/checks/full/$TREE"
        else
            echo "warning: couldn't record the full check on $m; its installs of this commit will ask for one" >&2
        fi
    done
  fi
fi
exit $failed
