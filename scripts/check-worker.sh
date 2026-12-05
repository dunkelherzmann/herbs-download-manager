#!/bin/sh
# Runs a check on a worker machine, then removes the run's check folder there, passed or failed: every run left its
# worktree in /tmp or %TEMP% until a later run swept those over a day old, and they piled up (24 on Linux,
# 2026-12-05). Exits with the check's status. scripts/check.sh runs it inside the machine's slot, so the folder is
# gone before the next run of the same branch makes it again.
#   scripts/check-worker.sh MACHINE RUN_COMMAND CLEAN_COMMAND
set -u
machine=$1
status=0
mc-exec "$machine" "$2" || status=$?
mc-exec "$machine" "$3" || echo "check-worker: the check folder wasn't removed on $machine (a run a day from now sweeps it)"
exit "$status"
