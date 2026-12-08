#!/bin/sh
# Starts the headless test emulator (no window on the screen; env.sh's HDM_AVD, hdm-test: arm64 on the Mac, x86_64
# with KVM on the Linux worker; the crew's crew-test with WHPX on the Windows worker), creating it the first time as a
# Pixel 8, and waits until Android has booted. The emulator lists the AVDs (avdmanager is a .bat on Windows).
# `emulator.sh stop` shuts it down, after the phone has written its disk (adb shell sync): killed outright, the
# emulator loses the phone's last seconds of writes (Immich2 lost a sync step the server had counted as received so,
# 2026-12-06). The emulator runs in a session of its own, so a run that is killed (stopping a task sends SIGKILL to its
# whole process group) leaves it running instead of cutting it off mid-write; the next run reuses it, and the crew's
# emulator guard stops it, flushed, once its slot has been free 20 minutes.
set -eu
cd "$(dirname "$0")/../.."
# Only the emulator itself, never a phone HDM_DEVICE or a caller's ANDROID_SERIAL names: settle and stop act on it.
unset HDM_DEVICE ANDROID_SERIAL
. android/scripts/env.sh
avd=$HDM_AVD image="system-images;android-36;google_apis;$HDM_ABI"
# The AVD's emulator process (qemu-system, with -avd in its arguments): after `adb emu kill` adb drops it in 2 s, but it
# takes about 2 minutes to exit (the Mac, 2026-12-06), and a start meanwhile would boot a second copy of the AVD.
# Without pgrep (Git's sh on Windows) tasklist lists any qemu-system there: the emulator-windows slot holds the one
# emulator, and a start while the stopped one still exits fails ("Running multiple emulators with the same AVD",
# 2026-12-08).
avd_running() {
    if command -v pgrep >/dev/null 2>&1; then pgrep -f "qemu-system.*-avd $avd( |\$)" >/dev/null 2>&1
    elif command -v tasklist >/dev/null 2>&1; then tasklist //NH //FI "IMAGENAME eq qemu-system-x86_64.exe" 2>/dev/null | grep -qi qemu-system
    else return 1; fi
}
# Waits while the emulator's process runs and adb doesn't list it: one still exiting after a stop, or one booting
# that adb doesn't list yet (a run killed during the boot leaves it running). Returns once the process has gone, or
# adb lists it (ANDROID_SERIAL is then set); gives up after 4 minutes.
settle() {
    waited=0
    while [ -z "${ANDROID_SERIAL:-}" ] && avd_running; do
        [ $waited -lt 240 ] || { echo "emulator: $avd's emulator has run 4 minutes without adb listing it: stop its qemu-system process" >&2; exit 1; }
        sleep 2; waited=$((waited + 2))
        . android/scripts/env.sh
    done
}
# adb shell sync, given 20 s: a frozen phone would hang it, and the stop must still come.
flush() {
    adb shell sync </dev/null >/dev/null 2>&1 &
    syncing=$!
    # The timer ends by itself once the sync has (killing it made sh print "Terminated" on every stop).
    (n=0; while [ $n -lt 20 ] && kill -0 $syncing 2>/dev/null; do sleep 1; n=$((n + 1)); done; kill $syncing 2>/dev/null) &
    timer=$!
    wait $syncing 2>/dev/null || true
    wait $timer 2>/dev/null || true
}
if [ "${1:-}" = stop ]; then
    settle
    [ -n "${ANDROID_SERIAL:-}" ] || exit 0
    flush
    adb emu kill </dev/null >/dev/null 2>&1 || true
    # Back once adb no longer lists it (30 s at most) and its process has exited, so a start right after finds it gone.
    for _ in $(seq 1 30); do
        adb devices </dev/null 2>/dev/null | awk -v s="$ANDROID_SERIAL" '$1 == s { f = 1 } END { exit !f }' || break
        sleep 1
    done
    ANDROID_SERIAL=
    settle
    [ -z "${ANDROID_SERIAL:-}" ] || { echo "emulator: $avd ($ANDROID_SERIAL) didn't stop" >&2; exit 1; }
    exit 0
fi
# Gives up after about 3 minutes, with the emulator's last words.
tries=0
give_up() { tries=$((tries + 1)); [ $tries -lt 90 ] || { tail -5 .build/emulator.log >&2; echo "emulator: $avd didn't $1" >&2; exit 1; }; sleep 2; }
mkdir -p .build
# One still exiting is let go first; one booting is taken as it is.
settle
# One started without env.sh's drawing arguments (by a run from a branch with an older env.sh) is stopped, flushed, and
# started again with them: reused, the Linux emulator stayed on lavapipe, drawing on the CPU, and 62 of BrowseTest's
# 67 tests lost window focus (2026-12-07). Without pgrep (Windows) the next check does it.
if [ -n "${ANDROID_SERIAL:-}" ] && [ -n "${HDM_EMU_ARGS:-}" ] && command -v pgrep >/dev/null 2>&1 && avd_running \
    && ! ps -eo args 2>/dev/null | grep -E "qemu-system.*-avd $avd( |\$)" | grep -qF -- "$HDM_EMU_ARGS"; then
    echo "emulator: $avd runs without $HDM_EMU_ARGS: restarting it" >&2
    sh android/scripts/emulator.sh stop || exit 1
    ANDROID_SERIAL=
    . android/scripts/env.sh
fi
# Where ps can't list the emulator (Windows), the arguments it was started with are kept in HDM_CACHE: one started with
# others (or before they were kept) is restarted the same way. With 2 GB the Windows phone swapped and 41 of
# BrowseTest's 62 tests waited on pages that never loaded; with software drawing its renderer hung (2026-12-08).
started="${HDM_CACHE:-.build}/emulator-$avd.args"
if [ -n "${ANDROID_SERIAL:-}" ] && [ -n "${HDM_EMU_ARGS:-}" ] && ! command -v pgrep >/dev/null 2>&1 \
    && [ "$(cat "$started" 2>/dev/null)" != "$HDM_EMU_ARGS" ]; then
    echo "emulator: $avd was started without $HDM_EMU_ARGS: restarting it" >&2
    sh android/scripts/emulator.sh stop || exit 1
    ANDROID_SERIAL=
    . android/scripts/env.sh
fi
if [ -z "${ANDROID_SERIAL:-}" ]; then
    [ -d "$ANDROID_HOME/system-images/android-36/google_apis/$HDM_ABI" ] || sdkmanager "$image"
    emulator -list-avds 2>/dev/null | tr -d '\r' | grep -qx "$avd" || echo no | avdmanager create avd -n "$avd" -k "$image" -d pixel_8
    # In a session of its own (setsid, or Python's where there is no setsid command, as on the Mac): out of reach of a
    # signal sent to this run's process group. Where neither works (Windows) it starts as before.
    detach() {
        if command -v setsid >/dev/null 2>&1; then exec setsid "$@"; fi
        for py in python3 python; do
            if "$py" -c 'import os; os.setsid' >/dev/null 2>&1; then
                exec "$py" -c 'import os, sys; os.setsid(); os.execvp(sys.argv[1], sys.argv[1:])' "$@"
            fi
        done
        exec "$@"
    }
    # HDM_EMU_ARGS: env.sh's extra arguments for the machine (software drawing on Windows), left unquoted to split.
    (detach emulator -avd "$avd" -no-window -no-audio -no-boot-anim -no-snapshot ${HDM_EMU_ARGS:-} </dev/null > .build/emulator.log 2>&1) &
    mkdir -p "$(dirname "$started")" && printf '%s\n' "${HDM_EMU_ARGS:-}" > "$started"
    until . android/scripts/env.sh && [ -n "${ANDROID_SERIAL:-}" ]; do give_up start; done
    HDM_EMU_FRESH=1
fi
# Waited for here too when it was already running: a run killed during the boot leaves it booting.
until [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do give_up boot; done
# A phone it finds running must still draw: when the emulator's renderer hangs (Windows' software drawing,
# 2026-12-08), Android stays booted but every app's first frame waits for good, and each later run's tests waited out
# their 10 minutes on a frozen screen. A screenshot that doesn't come in 30 s restarts it, once.
if [ -z "${HDM_EMU_FRESH:-}" ]; then
    # The adb program itself (env.sh's adb is a function with its own 700 s limit), the phone's path kept as written.
    shot=0
    MSYS_NO_PATHCONV=1 timeout 30 adb shell screencap -p /data/local/tmp/hdm-alive.png </dev/null >/dev/null 2>&1 || shot=$?
    if [ "$shot" = 124 ]; then
        echo "emulator: $avd doesn't draw (no screenshot in 30 s): restarting it" >&2
        sh android/scripts/emulator.sh stop || exit 1
        ANDROID_SERIAL= HDM_EMU_FRESH=1 exec sh android/scripts/emulator.sh
    fi
fi
echo "emulator: ready (Android $(adb shell getprop ro.build.version.release | tr -d '\r'))"
