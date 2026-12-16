#!/bin/sh
# Prints the slot.py resource an Android run on the Mac waits in (trial T22, 2026-12-08): android-any, dunkelherzmann's Pixel
# on the Mac's USB first and the Mac's emulator when the phone is busy, missing or hot; `emulator` with
# HDM_DEVICE=emulator; `phone` when HDM_DEVICE names a phone (phone or a serial). Elsewhere (a worker's own run) the
# emulator, as before: the phone is on the Mac.
# `slot-lane.sh run COMMAND...` (what slot.py runs) runs COMMAND and exits with its status; when the run was android-any's
# fallback to the Mac's emulator and no other run waits in the emulator slot, it then stops the emulator (emulator.sh
# stop), which would otherwise hold about 6 GB of the Mac's memory until the crew's guard stops it 20 minutes later.
# A run that asked for the emulator (HDM_DEVICE=emulator) leaves it running.
if [ "${1:-}" = run ]; then
    shift
    "$@"
    status=$?
    if [ "${SLOT_LANE:-}" = emulator ] && [ -z "${HDM_DEVICE:-}" ] && [ "$(uname -s)" = Darwin ]; then
        slot="${SLOT_PY:-$HOME/.agents/library/owner-preferences/scripts/slot.py}"
        waiting=$(python3 "$slot" status --json 2>/dev/null | python3 -c 'import json,sys; print(len(json.load(sys.stdin)["slots"].get("emulator", {}).get("waiting", [])))' 2>/dev/null)
        if [ "$waiting" = 0 ]; then
            echo "slot-lane: the run fell back to the Mac's emulator and no run waits for it: stopping it" >&2
            sh "$(dirname "$0")/emulator.sh" stop || true
        fi
    fi
    exit $status
fi
case "${HDM_DEVICE:-}" in
    emulator) echo emulator ;;
    '') if [ "$(uname -s)" = Darwin ]; then echo android-any; else echo emulator; fi ;;
    *) echo phone ;;
esac
