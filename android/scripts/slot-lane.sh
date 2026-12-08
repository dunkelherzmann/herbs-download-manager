#!/bin/sh
# Prints the slot.py resource an Android run on the Mac waits in (trial T22, 2026-12-08): android-any, Herbert's Pixel
# on the Mac's USB first and the Mac's emulator when the phone is busy, missing or hot; `emulator` with
# HDM_DEVICE=emulator; `phone` when HDM_DEVICE names a phone (phone or a serial). Elsewhere (a worker's own run) the
# emulator, as before: the phone is on the Mac.
case "${HDM_DEVICE:-}" in
    emulator) echo emulator ;;
    '') if [ "$(uname -s)" = Darwin ]; then echo android-any; else echo emulator; fi ;;
    *) echo phone ;;
esac
