#!/bin/sh
# Runs a check on a worker machine, then removes the run's check folder there, passed or failed: every run left its
# worktree in /tmp or %TEMP% until a later run swept those over a day old, and they piled up (24 on Linux,
# 2026-12-05). Exits with the check's status. scripts/check.sh runs it inside the machine's slot, so the folder is
# gone before the next run of the same branch makes it again.
#
# A run on the machine goes on when its mc-exec is killed, so a check stopped on the Mac left cargo running there,
# beside the next check in the same build folder (a locked test .exe failed #144's link on Windows, 2026-12-06).
# Stopped with TERM, INT or HUP, this stops its run on the machine before it ends (and frees the slot), looking a
# second time when the run's job isn't listed yet. A run killed outright can't (nor can it trap an INT it inherited
# as ignored, as under check.sh's background runs, where the slot then stays held until the run ends), so with
# --alone (this run holds the machine's slot) it first stops every check run left there, and runs nothing when it
# can't.
#   scripts/check-worker.sh MACHINE RUN_COMMAND CLEAN_COMMAND [--alone]
set -u
machine=$1 run=$2 clean=$3 alone=${4:-}
jobs="$(dirname "$0")/stop-check-jobs.py"
status=0
pid=""

cleanup() {
    mc-exec "$machine" "$clean" || echo "check-worker: the check folder wasn't removed on $machine (a run a day from now sweeps it)"
}
# A TERM just after mc-exec started can come before Master Control lists the run's job: the first look finds nothing,
# and the mctl call still on its way then starts the run (#149's Reviewer, 2026-12-06). So when nothing was stopped,
# look a second time after a moment (HDM_STOP_RECHECK seconds).
stop_run() {
    said=$(python3 "$jobs" "$machine" --command "$run") || { [ -n "$said" ] && echo "$said"; echo "check-worker: the run may still be going on $machine"; return; }
    if [ -n "$said" ]; then echo "$said"; return; fi
    sleep "${HDM_STOP_RECHECK:-3}"
    python3 "$jobs" "$machine" --command "$run" || echo "check-worker: the run may still be going on $machine"
}
stopped() {
    trap '' TERM INT HUP
    if [ -n "$pid" ]; then
        # Ours first, so that nothing more is written to the check's log.
        kill "$pid" 2>/dev/null
        wait "$pid" 2>/dev/null
        stop_run
        cleanup
    fi
    exit 143
}
trap stopped TERM INT HUP

if [ "$alone" = --alone ]; then
    python3 "$jobs" "$machine" --all || { echo "check-worker: not building beside a check that may still be running on $machine"; exit 1; }
fi
# In the background: sh runs a trap only once a foreground command has ended.
mc-exec "$machine" "$run" &
pid=$!
wait "$pid" || status=$?
cleanup
exit "$status"
