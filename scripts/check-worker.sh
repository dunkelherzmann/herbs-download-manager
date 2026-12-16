#!/bin/sh
# Runs a check on a worker machine, then removes the run's check folder there, passed or failed: every run left its
# worktree in /tmp or %TEMP% until a later run swept those over a day old, and they piled up (24 on Linux,
# 2026-12-05). Exits with the check's status. scripts/check.sh runs it inside the machine's slot, so the folder is
# gone before the next run of the same branch makes it again.
#
# The pictures a failed run wrote go with that folder: egui_kittest's NAME.new.png and NAME.diff.png (and a changed
# controls list, NAME.controls.new.json). With --pictures DIR (the run's check folder there), a failed run's are first
# copied to .build/check/failed/MACHINE-YYYYMMDD-HHMMSS-pictures/ on the Mac (the newest ten a machine kept, as
# scripts/keep-failed-log.sh keeps logs), and the run's log names that folder.
#
# A run on the machine goes on when its mc-exec is killed, so a check stopped on the Mac left cargo running there,
# beside the next check in the same build folder (a locked test .exe failed #144's link on Windows, 2026-12-06).
# Stopped with TERM, INT or HUP, this stops its run on the machine before it ends (and frees the slot), looking again
# while the run's job isn't listed yet. A run killed outright can't (nor can it trap an INT it inherited as ignored, as
# under check.sh's background runs, where the slot then stays held until the run ends), so with --alone (this run
# holds the machine's slot) it first stops every check run left there, and runs nothing when it can't.
#
# With --send SHA REF it first sends the commit under test to the machine's clone as REF (scripts/send-commit.sh, over
# the local network through Master Control; --windows for a machine that runs cmd), and runs nothing when it can't:
# the workers' origin is GitHub, which gets nothing until a release (2026-12-13). CLEAN_COMMAND deletes REF there.
#   scripts/check-worker.sh MACHINE RUN_COMMAND CLEAN_COMMAND [--alone] [--pictures DIR] [--send SHA REF [--windows]]
set -u
machine=$1 run=$2 clean=$3
shift 3
alone="" pictures="" send_sha="" send_ref="" windows=""
while [ $# -gt 0 ]; do
    case "$1" in
    --alone) alone=--alone ;;
    --pictures) pictures=$2; shift ;;
    --send) send_sha=$2 send_ref=$3; shift 2 ;;
    --windows) windows=--windows ;;
    *) echo "check-worker: unknown option $1" >&2; exit 2 ;;
    esac
    shift
done
jobs="$(dirname "$0")/stop-check-jobs.py"
failed_dir=${HDM_CHECK_FAILED:-"$(cd "$(dirname "$0")/.." && pwd)/.build/check/failed"}
status=0
pid="" over="" sent=""

cleanup() {
    mc-exec "$machine" "$clean" || echo "check-worker: the check folder wasn't removed on $machine (a run a day from now sweeps it)"
}

# Zips the check folder's new and diff pictures into DIR/failed-pictures.zip and prints its full path (mc-exec --get
# needs one), or exits 3 when there are none. Python, which both workers have, so one script serves sh and cmd.
pack='
import os, sys, zipfile
root = os.path.join(sys.argv[1], "app", "tests", "snapshots")
found = [os.path.join(d, f) for d, _, fs in os.walk(root) for f in fs
         if f.endswith((".new.png", ".diff.png", ".new.json"))]
if not found:
    sys.exit(3)
out = os.path.abspath(os.path.join(sys.argv[1], "failed-pictures.zip"))
with zipfile.ZipFile(out, "w") as z:
    for f in sorted(found):
        z.write(f, os.path.relpath(f, root))
print(out)
'
keep_pictures() {
    case "$pictures" in
    %*|*\\*) python=python ;;  # a Windows folder: cmd, where Python is "python"
    *) python=python3 ;;
    esac
    archive=$(printf '%s' "$pack" | mc-exec "$machine" --stdin "$python - \"$pictures\"") || {
        [ $? = 3 ] || echo "check-worker: the failed run's pictures couldn't be packed on $machine"
        return
    }
    archive=$(printf '%s' "$archive" | tr -d '\r' | tail -n 1)
    kept="$failed_dir/$machine-$(date +%Y%m%d-%H%M%S)-pictures"
    mkdir -p "$kept" && local_zip="$kept.zip" \
        && mc-exec "$machine" --get "$archive" "$local_zip" && python3 -m zipfile -e "$local_zip" "$kept" || {
        echo "check-worker: the failed run's pictures couldn't be copied from $machine"
        rm -rf "$kept" "$kept.zip"
        return
    }
    rm -f "$local_zip"
    # The names sort by time, so the newest come first in reverse order.
    ls "$failed_dir" | grep -E "^$machine-[0-9]{8}-[0-9]{6}-pictures\$" | sort -r | tail -n +11 | while read -r old; do
        rm -rf "$failed_dir/$old"
    done
    echo "check-worker: the pictures of the failed run ($(find "$kept" -type f | wc -l | tr -d ' ')) are in $kept"
}

# A TERM just after mc-exec started can come before Master Control lists the run's job: the first look finds nothing,
# and the mctl call still on its way then starts the run (#149's Reviewer, 2026-12-06), which can take more than a few
# seconds (#192's Reviewer). So while nothing was stopped, look again every HDM_STOP_RECHECK seconds for up to
# HDM_STOP_WAIT seconds.
stop_run() {
    end=$(($(date +%s) + ${HDM_STOP_WAIT:-15}))
    while :; do
        said=$(python3 "$jobs" "$machine" --command "$run") || { [ -n "$said" ] && echo "$said"; echo "check-worker: the run may still be going on $machine"; return; }
        if [ -n "$said" ]; then echo "$said"; return; fi
        [ "$(date +%s)" -lt "$end" ] || return
        sleep "${HDM_STOP_RECHECK:-1}"
    done
}
stopped() {
    trap '' TERM INT HUP
    if [ -n "$pid" ] && [ -z "$over" ]; then
        # Ours first, so that nothing more is written to the check's log.
        kill "$pid" 2>/dev/null
        wait "$pid" 2>/dev/null
        stop_run
    fi
    if [ -n "$pid" ] || [ -n "$sent" ]; then cleanup; fi
    exit 143
}
trap stopped TERM INT HUP

if [ "$alone" = --alone ]; then
    python3 "$jobs" "$machine" --all || { echo "check-worker: not building beside a check that may still be running on $machine"; exit 1; }
fi
if [ -n "$send_sha" ]; then
    # From here a stop runs the clean step, which deletes the ref the send may have made.
    sent=1
    sh "$(dirname "$0")/send-commit.sh" "$machine" "$send_sha" "$send_ref" $windows \
        || { echo "check-worker: the commit under test couldn't be sent to $machine"; exit 1; }
fi
# In the background: sh runs a trap only once a foreground command has ended.
mc-exec "$machine" "$run" &
pid=$!
wait "$pid" || status=$?
over=1
if [ "$status" != 0 ] && [ -n "$pictures" ]; then keep_pictures; fi
cleanup
exit "$status"
