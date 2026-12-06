#!/bin/sh
# Starts the headless test emulator (no window on the screen; env.sh's HDM_AVD, hdm-test: arm64 on the Mac, x86_64
# with KVM on the Linux worker), creating it the first time as a Pixel 8, and waits until Android has booted.
# `emulator.sh stop` shuts it down.
set -eu
cd "$(dirname "$0")/../.."
. android/scripts/env.sh
avd=$HDM_AVD image="system-images;android-36;google_apis;$HDM_ABI"
if [ "${1:-}" = stop ]; then [ -z "${ANDROID_SERIAL:-}" ] || adb emu kill >/dev/null 2>&1 || true; exit 0; fi
if [ -n "${ANDROID_SERIAL:-}" ]; then echo "emulator: already running ($ANDROID_SERIAL)"; exit 0; fi
[ -d "$ANDROID_HOME/system-images/android-36/google_apis/$HDM_ABI" ] || sdkmanager "$image"
avdmanager list avd -c | grep -qx "$avd" || echo no | avdmanager create avd -n "$avd" -k "$image" -d pixel_8
mkdir -p .build
nohup emulator -avd "$avd" -no-window -no-audio -no-boot-anim -no-snapshot > .build/emulator.log 2>&1 &
# Gives up after about 3 minutes, with the emulator's last words.
tries=0
give_up() { tries=$((tries + 1)); [ $tries -lt 90 ] || { tail -5 .build/emulator.log >&2; echo "emulator: $avd didn't $1" >&2; exit 1; }; sleep 2; }
until . android/scripts/env.sh && [ -n "${ANDROID_SERIAL:-}" ]; do give_up start; done
until [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do give_up boot; done
echo "emulator: ready (Android $(adb shell getprop ro.build.version.release | tr -d '\r'))"
