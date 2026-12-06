#!/bin/sh
# Starts the headless test emulator (no window on the screen; env.sh's HDM_AVD, hdm-test: arm64 on the Mac, x86_64
# with KVM on the Linux worker), creating it the first time as a Pixel 8, and waits until Android has booted.
# `emulator.sh stop` shuts it down, after the phone has written its disk (adb shell sync): killed outright, the
# emulator loses the phone's last seconds of writes (Immich2 lost a sync step the server had counted as received so,
# 2026-12-06). The emulator runs in a session of its own, so a run that is killed (stopping a task sends SIGKILL to its
# whole process group) leaves it running instead of cutting it off mid-write; the next run reuses it, and the crew's
# emulator guard stops it, flushed, once its slot has been free 20 minutes.
set -eu
cd "$(dirname "$0")/../.."
. android/scripts/env.sh
avd=$HDM_AVD image="system-images;android-36;google_apis;$HDM_ABI"
# The AVD's emulator process (qemu-system, with -avd in its arguments): after `adb emu kill` adb drops it in 2 s, but it
# takes about 2 minutes to exit (the Mac, 2026-12-06), and a start meanwhile would boot a second copy of the AVD.
# Without pgrep (Git's sh on Windows) only adb's list is waited for.
avd_running() { command -v pgrep >/dev/null 2>&1 && pgrep -f "qemu-system.*-avd $avd( |\$)" >/dev/null 2>&1; }
wait_gone() {
    waited=0
    while avd_running; do
        [ $waited -lt 240 ] || { echo "emulator: $avd still hasn't exited 4 minutes after it was stopped" >&2; exit 1; }
        sleep 1; waited=$((waited + 1))
    done
}
if [ "${1:-}" = stop ]; then
    [ -n "${ANDROID_SERIAL:-}" ] || { wait_gone; exit 0; }
    adb shell sync </dev/null >/dev/null 2>&1 || true
    adb emu kill </dev/null >/dev/null 2>&1 || true
    # Back once adb no longer lists it (30 s at most) and its process has exited, so a start right after finds it gone.
    for _ in $(seq 1 30); do
        adb devices </dev/null 2>/dev/null | awk -v s="$ANDROID_SERIAL" '$1 == s { f = 1 } END { exit !f }' || break
        sleep 1
    done
    wait_gone
    exit 0
fi
if [ -n "${ANDROID_SERIAL:-}" ]; then echo "emulator: already running ($ANDROID_SERIAL)"; exit 0; fi
# One still exiting (stopped by emulator.sh stop elsewhere or the crew's guard) is let go first.
wait_gone
[ -d "$ANDROID_HOME/system-images/android-36/google_apis/$HDM_ABI" ] || sdkmanager "$image"
avdmanager list avd -c | grep -qx "$avd" || echo no | avdmanager create avd -n "$avd" -k "$image" -d pixel_8
mkdir -p .build
# In a session of its own (setsid, or Python's where there is no setsid command, as on the Mac): out of reach of a
# signal sent to this run's process group.
detach() {
    if command -v setsid >/dev/null 2>&1; then setsid "$@"
    else python3 -c 'import os, sys; os.setsid(); os.execvp(sys.argv[1], sys.argv[1:])' "$@"; fi
}
detach emulator -avd "$avd" -no-window -no-audio -no-boot-anim -no-snapshot </dev/null > .build/emulator.log 2>&1 &
# Gives up after about 3 minutes, with the emulator's last words.
tries=0
give_up() { tries=$((tries + 1)); [ $tries -lt 90 ] || { tail -5 .build/emulator.log >&2; echo "emulator: $avd didn't $1" >&2; exit 1; }; sleep 2; }
until . android/scripts/env.sh && [ -n "${ANDROID_SERIAL:-}" ]; do give_up start; done
until [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do give_up boot; done
echo "emulator: ready (Android $(adb shell getprop ro.build.version.release | tr -d '\r'))"
