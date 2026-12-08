#!/bin/sh
# Runs test-app.sh or test-core.sh on a worker machine's emulator instead of the Mac's: `test-app.sh --on linux …`.
# The Mac's one emulator was the crew's bottleneck (2026-12-06) while the workers, which run x86_64 emulators (KVM on
# Linux, WHPX on Windows), sat idle. The run takes the machine's slot, emulator-linux or emulator-windows (slot.py: one run at a time, `slot.py status` shows the
# queue), then, through Master Control (mc-exec), tests the branch as pushed to origin in a folder of its own on the
# worker (~/.cache/hdm-android-run, kept between runs so Gradle and cargo build only what changed), and exits as the
# run there exits. Its log is copied back to android/app/build/test-app-<machine>.log.
#   android/scripts/on-worker.sh linux|windows|any test-app|test-core [ARGUMENTS FOR THE SCRIPT…]
# Windows' shell is cmd: the run there goes to Git's sh, which runs the same scripts.
set -u
machine=$1 script=$2
shift 2
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
case "$machine" in
    linux|windows|any) ;;
    *) echo "on-worker: only linux and windows run the test emulator, or any for the fastest free one (not $machine)" >&2; exit 2 ;;
esac
case "$script" in
    test-app|test-core) ;;
    *) echo "on-worker: runs test-app or test-core (not $script)" >&2; exit 2 ;;
esac
SLOT="$HOME/.agents/library/herberts-preferences/scripts/slot.py"
# `any` (test-app.sh --on any): the fastest free emulator, the Mac's or a worker's. slot.py's emulator-any ranks the
# lanes by their measured speed (lane-speed.json), drops a lane whose machine is down, and for emulator-linux or
# emulator-windows also holds that machine's slot (linux, windows) as the speeds were measured. So the run it grants
# takes no slot of its own (SLOT_HELD): nesting `slot.py run linux` inside it would wait on itself. SLOT_LANE names
# the lane it got. A branch whose commit origin hasn't got can run only on the Mac: a worker tests origin's copy.
# pick-lane.py looks first (slot.py status): the Mac's emulator when its slot is free, else the fastest worker whose
# emulator and build slots are both free (emulator-linux+linux, taken together as emulator-any would), else
# emulator-any. emulator-any alone took emulator-linux, and the linux slot with it, while three check.sh runs waited
# there and the Mac's emulator sat free (2026-12-08).
if [ "$machine" = any ]; then
    if [ -z "${SLOT_HELD:-}" ] && [ -f "$SLOT" ]; then
        lanes="$(python3 "$ROOT/android/scripts/pick-lane.py" 2>/dev/null)" || lanes=emulator-any
        [ -n "$lanes" ] || lanes=emulator-any
        b="$(git -C "$ROOT" branch --show-current)"
        if [ -z "$b" ] || ! git -C "$ROOT" fetch -q origin "$b" 2>/dev/null \
            || [ "$(git -C "$ROOT" rev-parse HEAD)" != "$(git -C "$ROOT" rev-parse FETCH_HEAD)" ]; then
            echo "on-worker: ${b:-this checkout} isn't pushed as it is: only the Mac's phone or emulator can test it" >&2
            lanes=android-any
        fi
        SLOT_HELD=1 exec python3 "$SLOT" run "$lanes" --who "$script.sh any ${b:-detached}" -- sh "$0" any "$script" "$@"
    fi
    case "${SLOT_LANE:-emulator}" in
        emulator-linux) machine=linux ;;
        emulator-windows) machine=windows ;;
        phone)
            echo "on-worker: on the phone"
            export SLOT_HELD=1
            exec sh "$ROOT/android/scripts/$script.sh" "$@" ;;
        emulator)
            echo "on-worker: on the Mac's emulator"
            export SLOT_HELD=1
            # test-core.sh starts no emulator.
            [ "$script" = test-core ] && { sh "$ROOT/android/scripts/emulator.sh" >/dev/null || exit 2; }
            # As a direct run's fallback: the emulator is stopped after the run when nobody waits for it (slot-lane.sh).
            exec sh "$ROOT/android/scripts/slot-lane.sh" run sh "$ROOT/android/scripts/$script.sh" "$@" ;;
        *) echo "on-worker: slot.py gave an unknown emulator lane ($SLOT_LANE)" >&2; exit 2 ;;
    esac
    echo "on-worker: on $machine's emulator"
fi
BRANCH="$(git -C "$ROOT" branch --show-current)"
[ -n "$BRANCH" ] || { echo "on-worker: no branch checked out: the worker tests a branch pushed to origin" >&2; exit 2; }
# The worker tests origin's copy: a commit not pushed yet would leave it testing an older one.
git -C "$ROOT" fetch -q origin "$BRANCH" 2>/dev/null || { echo "on-worker: push $BRANCH first (origin hasn't got it)" >&2; exit 2; }
if [ "$(git -C "$ROOT" rev-parse HEAD)" != "$(git -C "$ROOT" rev-parse FETCH_HEAD)" ]; then
    echo "on-worker: push $BRANCH first: origin's copy isn't this checkout's commit, and $machine would test origin's" >&2
    exit 2
fi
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
# Each run has an id of its own (branch, time, pid), set first in its command, so that command names its job alone.
RUN_ID="$(printf '%s' "$BRANCH" | tr -c 'A-Za-z0-9' '-')-$(date +%Y%m%d%H%M%S)-$$"
# The last run's log goes first: a run that dies before writing one would bring the old one back as its own.
run="HDM_RUN=$RUN_ID; rm -f /tmp/hdm-android-$script.log; cd ~/Projects/herbs-download-manager && git fetch -q origin $BRANCH && git worktree prune \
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
    # Master Control stops a run at mc-exec's hour with `taskkill /T`, which follows Windows' parent links, and Git's sh
    # breaks them: #267's run went on testing for minutes after its mc-exec ended, unseen, beside the next run's build
    # (2026-12-08). So the run ends itself first: Git's `timeout` stops its whole process group, Windows programs
    # (Gradle, adb, hd-mock) too, at HDM_RUN_LIMIT seconds, 5 minutes before mc-exec's hour. A run that still escaped
    # (its Mac side killed outright) is stopped by the next one: each run writes its group to
    # /tmp/hdm-android-run.pgid, and the next stops that group if one of its programs is still an Android test run.
    # The slot gives the machine one emulator run at a time, so a group left there is a leftover.
    sweep='o="$(cat /tmp/hdm-android-run.pgid 2>/dev/null)"; if [ -n "$o" ] && [ "$o" != "$(cat /proc/$$/pgid)" ]; then for p in /proc/[0-9]*; do
[ "$(cat $p/pgid 2>/dev/null)" = "$o" ] && tr "\0" " " <$p/cmdline 2>/dev/null | grep -q -e android/scripts/ -e hdm-android-run && { echo "on-worker: a run left going here (group $o) stopped first"; kill -9 -- -$o 2>/dev/null; break; }; done; fi
cat /proc/$$/pgid >/tmp/hdm-android-run.pgid; '
    run="$(printf '{ SLOT_HELD=1; export SLOT_HELD; %s%s%s\n}\n' "$sweep" "$kill" "$run" | base64 | tr -d '\n')"
    run="\"C:\\Program Files\\Git\\bin\\sh.exe\" -o pipefail -c \"[ \${#1} -gt 0 ] && echo \$1 | base64 -d | timeout -k 30 ${HDM_RUN_LIMIT:-3300} sh\" _ $run"
    clean="exit 0"
    log="$(mc-exec windows 'echo %TEMP%' | tr -d '\r')\\hdm-android-$script.log"
fi
# A run on the worker goes on when this script is killed on the Mac, and the next run would then check out and build
# in the same folder beside it. So each run keeps a record on the Mac, in a folder of its own: the exact command it
# gives Master Control and this script's pid. The record goes when the run ends or is stopped; one a run killed
# outright left behind, the next run here stops first (it holds the machine's slot), through Master Control's job of
# that exact command, whose kill ends the job's whole process tree. Nothing is stopped by a process's name.
# The build folder stays one per machine: one per run or branch would build cargo and Gradle from nothing each time.
# The records are state, not cache: they sit in Application Support, since macOS or a clean-up may purge
# ~/Library/Caches mid-run, and a lost record leaves its job running unseen.
RECORDS="${HDM_STATE:-$HOME/Library/Application Support}/hdm-on-worker/$machine"
JOBS="$ROOT/scripts/stop-check-jobs.py"
for rec in "$RECORDS"/*; do
    [ -d "$rec" ] || continue
    # A record killed while it was being written names no run: nothing to stop.
    [ -s "$rec/command" ] || { rm -rf "$rec"; continue; }
    owner="$(cat "$rec/owner" 2>/dev/null)"
    # A live on-worker.sh for this machine owns its record (a pid since taken by another program, or by a run for the
    # other machine, or by this very run, doesn't).
    if [ -n "$owner" ] && [ "$owner" != $$ ] && ps -p "$owner" -o command= 2>/dev/null | grep -q "on-worker\\.sh $machine "; then
        echo "on-worker: another run is going on $machine (${rec##*/}, Mac pid $owner): not testing beside it" >&2
        exit 1
    fi
    python3 "$JOBS" "$machine" --command "$(cat "$rec/command")" || {
        echo "on-worker: the run ${rec##*/} may still be going on $machine: not testing beside it" >&2
        exit 1
    }
    rm -rf "$rec"
done
mkdir -p "$RECORDS/$RUN_ID"
printf '%s' "$run" >"$RECORDS/$RUN_ID/command"
echo $$ >"$RECORDS/$RUN_ID/owner"
# slot.py passes a TERM, INT or HUP on to this script alone: check-worker.sh gets it from here and stops the run on
# the worker. The record stays when the run may still be going, for the next run to stop.
checker=""
stopped() {
    trap '' TERM INT HUP
    if [ -n "$checker" ]; then
        kill -TERM "$checker" 2>/dev/null
        wait "$checker" 2>/dev/null
    fi
    if python3 "$JOBS" "$machine" --command "$run"; then
        rm -rf "$RECORDS/$RUN_ID"
    else
        echo "on-worker: the run may still be going on $machine: the next run stops it first" >&2
    fi
    exit 143
}
trap stopped TERM INT HUP
status=0
# In the background: sh runs a trap only once a foreground command has ended.
sh "$ROOT/scripts/check-worker.sh" "$machine" "$run" "$clean" &
checker=$!
wait "$checker" || status=$?
if [ "$machine" = windows ] && { [ "$status" -eq 124 ] || [ "$status" -eq 137 ]; }; then
    echo "on-worker: the run passed ${HDM_RUN_LIMIT:-3300} s on windows and stopped itself, Gradle and the tests too; its log stays in ~/.cache/hdm-android-run/$log there" >&2
fi
# A failed run may only have lost Master Control's link while its job goes on: the record stays until the job is gone.
if [ "$status" -eq 0 ] || python3 "$JOBS" "$machine" --command "$run"; then
    rm -rf "$RECORDS/$RUN_ID"
else
    echo "on-worker: the run may still be going on $machine: the next run stops it first" >&2
fi
mkdir -p "$ROOT/android/app/build"
mc-exec "$machine" --get "$log" "$ROOT/android/app/build/$script-$machine.log" >/dev/null 2>&1 \
    && echo "on-worker: $machine's log is android/app/build/$script-$machine.log"
exit $status
