#!/bin/sh
# Runs test-app.sh or test-core.sh on a worker machine's emulator instead of the Mac's: `test-app.sh --on linux …`.
# The Mac's one emulator was the crew's bottleneck (2026-12-06) while the Linux worker, which runs an x86_64 emulator
# with KVM, sat idle. The run takes the emulator-linux slot (slot.py: one run at a time, `slot.py status` shows the
# queue), then, through Master Control (mc-exec), tests the branch as pushed to origin in a folder of its own on the
# worker (~/.cache/hdm-android-run, kept between runs so Gradle and cargo build only what changed), and exits as the
# run there exits. Its log is copied back to android/app/build/test-app-<machine>.log.
#   android/scripts/on-worker.sh MACHINE test-app|test-core [ARGUMENTS FOR THE SCRIPT…]
# Only Linux: Windows can't run a fast emulator (no Windows Hypervisor Platform there).
set -u
machine=$1 script=$2
shift 2
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
case "$machine" in
    linux) ;;
    *) echo "on-worker: only linux runs the test emulator (not $machine)" >&2; exit 2 ;;
esac
case "$script" in
    test-app|test-core) ;;
    *) echo "on-worker: runs test-app or test-core (not $script)" >&2; exit 2 ;;
esac
BRANCH="$(git -C "$ROOT" branch --show-current)"
[ -n "$BRANCH" ] || { echo "on-worker: no branch checked out: the worker tests a branch pushed to origin" >&2; exit 2; }
# The worker tests origin's copy: a commit not pushed yet would leave it testing an older one.
git -C "$ROOT" fetch -q origin "$BRANCH" 2>/dev/null || { echo "on-worker: push $BRANCH first (origin hasn't got it)" >&2; exit 2; }
if [ "$(git -C "$ROOT" rev-parse HEAD)" != "$(git -C "$ROOT" rev-parse FETCH_HEAD)" ]; then
    echo "on-worker: push $BRANCH first: origin's copy isn't this checkout's commit, and $machine would test origin's" >&2
    exit 2
fi
SLOT="$HOME/.agents/library/herberts-preferences/scripts/slot.py"
if [ -z "${SLOT_HELD:-}" ] && [ -f "$SLOT" ]; then
    SLOT_HELD=1 exec python3 "$SLOT" run "emulator-$machine" --who "$script.sh on $machine $BRANCH" -- sh "$0" "$machine" "$script" "$@"
fi
# Each argument quoted for the worker's sh.
quoted=""
for a in "$@"; do quoted="$quoted '$(printf '%s' "$a" | sed "s/'/'\\\\''/g")'"; done
DIR='$HOME/.cache/hdm-android-run'
if [ "$script" = test-app ]; then
    test="sh android/scripts/test-app.sh$quoted"
    log=android/app/build/test-app.log
else
    # test-core.sh starts no emulator.
    test="sh android/scripts/emulator.sh >/dev/null && sh android/scripts/test-core.sh$quoted"
    log=.build/android-build.log
fi
# The commit by its id: FETCH_HEAD is per worktree, so the clone's fetch leaves none in $DIR.
COMMIT="$(git -C "$ROOT" rev-parse HEAD)"
# The last run's log goes first: a run that dies before writing one would bring the old one back as its own.
run="rm -f /tmp/hdm-android-$script.log; cd ~/Projects/herbs-download-manager && git fetch -q origin $BRANCH && git worktree prune \
&& { [ -d $DIR ] || git worktree add -q --detach $DIR $COMMIT; } && cd $DIR && git checkout -q -f --detach $COMMIT \
&& $test; s=\$?; cp $DIR/$log /tmp/hdm-android-$script.log 2>/dev/null; exit \$s"
status=0
sh "$ROOT/scripts/check-worker.sh" "$machine" "$run" true || status=$?
mkdir -p "$ROOT/android/app/build"
mc-exec "$machine" --get "/tmp/hdm-android-$script.log" "$ROOT/android/app/build/$script-$machine.log" >/dev/null 2>&1 \
    && echo "on-worker: $machine's log is android/app/build/$script-$machine.log"
exit $status
