#!/bin/sh
# Pictures of the real screens, light and dark, for the design check: runs ShotsTest in hdm-test twice and copies the
# pictures (each with NAME.controls.json) to android/app/build/shots/. SHOTS_TEST=NAME runs one of its tests only
# (spanishPictures: the app in Spanish).
set -eu
cd "$(dirname "$0")/.."
. scripts/env.sh
out=app/build/shots
rm -rf "$out"; mkdir -p "$out"
# ShotsTest sets light or dark itself once it has the emulator (other sessions' runs share the setting), and
# pictures Android's Files app in each mode.
# Each run saves into a folder of its own on the phone, since other sessions' runs share the emulator.
dir="hdm-shots-$$"
for mode in light dark; do
    sh scripts/test-app.sh "-Pandroid.testInstrumentationRunnerArguments.class=com.herbertcisneros.herbsdownloadmanager.ShotsTest${SHOTS_TEST:+#$SHOTS_TEST}" \
        "-Pandroid.testInstrumentationRunnerArguments.shots=$mode" "-Pandroid.testInstrumentationRunnerArguments.shotsDir=$dir" || true
    adb pull "/sdcard/Download/$dir/." "$out/" >/dev/null 2>&1 || true
    adb shell rm -rf "/sdcard/Download/$dir"
done
ls "$out"
