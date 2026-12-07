#!/bin/sh
# Runs test-app.sh or test-core.sh on a worker machine's emulator instead of the Mac's: `test-app.sh --on linux …`.
# The Mac's one emulator was the crew's bottleneck (2026-12-06) while the workers, which run x86_64 emulators (KVM on
# Linux, WHPX on Windows), sat idle. The run takes the machine's slot, emulator-linux or emulator-windows (slot.py: one run at a time, `slot.py status` shows the
# queue), then, through Master Control (mc-exec), tests the branch as pushed to origin in a folder of its own on the
# worker (~/.cache/hdm-android-run, kept between runs so Gradle and cargo build only what changed), and exits as the
# run there exits. Its log is copied back to android/app/build/test-app-<machine>.log.
#   android/scripts/on-worker.sh MACHINE test-app|test-core [ARGUMENTS FOR THE SCRIPT…]
# Windows' shell is cmd: the run there goes to Git's sh, which runs the same scripts.
set -u
machine=$1 script=$2
shift 2
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
case "$machine" in
    linux|windows) ;;
    *) echo "on-worker: only linux and windows run the test emulator (not $machine)" >&2; exit 2 ;;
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
    # On Linux the run holds the linux slot too, so no check.sh or mutants builds beside the emulator: with one
    # beside it, real sites in BrowseTest stopped loading (about:blank, still loading); alone, all loaded (2026-12-07).
    # slot.py takes both together (+): it holds neither while it waits, and its estimate clock starts once it has both.
    if [ "$machine" = linux ]; then
        SLOT_HELD=1 exec python3 "$SLOT" run emulator-linux+linux --who "$script.sh on linux $BRANCH" -- \
            sh "$0" "$machine" "$script" "$@"
    fi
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
clean=true log="/tmp/hdm-android-$script.log"
if [ "$machine" = windows ]; then
    # cmd would mangle the run's quotes: it goes to Git's sh as base64. The Mac holds the slot, so the run there takes
    # none of its own (slot.py there would need a python3, which on Windows is the Store's stand-in). Git's sh keeps
    # /tmp in %TEMP%, where the log is fetched from.
    # cmd stops a command line at 8191 characters, cutting its end, so the run comes last, and a cut one runs none of
    # itself and fails: missing, it fails the length test; cut short, base64 fails (pipefail) or the { } block of the
    # decoded run doesn't parse.
    # Idle adb clients pile up in the worker's Services session (about 20) and hung test-core.sh after its build for
    # 25 minutes (2026-12-07); a fresh adb server before each run clears them (env.sh also limits each adb call).
    kill='a="$(cygpath -u "$LOCALAPPDATA")/Android/Sdk/platform-tools/adb.exe"; timeout 60 "$a" kill-server >/dev/null 2>&1; '
    run="$(printf '{ SLOT_HELD=1; export SLOT_HELD; %s%s\n}\n' "$kill" "$run" | base64 | tr -d '\n')"
    run="\"C:\\Program Files\\Git\\bin\\sh.exe\" -o pipefail -c \"[ \${#1} -gt 0 ] && echo \$1 | base64 -d | sh\" _ $run"
    clean="exit 0"
    log="$(mc-exec windows 'echo %TEMP%' | tr -d '\r')\\hdm-android-$script.log"
fi
status=0
sh "$ROOT/scripts/check-worker.sh" "$machine" "$run" "$clean" || status=$?
mkdir -p "$ROOT/android/app/build"
mc-exec "$machine" --get "$log" "$ROOT/android/app/build/$script-$machine.log" >/dev/null 2>&1 \
    && echo "on-worker: $machine's log is android/app/build/$script-$machine.log"
exit $status
