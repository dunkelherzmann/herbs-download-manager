#!/bin/sh
# Pictures of the real screens, light and dark, for the design check: runs ShotsTest in hdm-test twice and copies the
# pictures to android/app/build/shots/.
set -eu
cd "$(dirname "$0")/.."
. scripts/env.sh
out=app/build/shots
rm -rf "$out"; mkdir -p "$out"
for mode in light dark; do
    if [ $mode = dark ]; then adb shell cmd uimode night yes >/dev/null; else adb shell cmd uimode night no >/dev/null; fi
    sh scripts/test-app.sh "-Pandroid.testInstrumentationRunnerArguments.class=com.herbertcisneros.herbsdownloadmanager.ShotsTest" \
        "-Pandroid.testInstrumentationRunnerArguments.shots=$mode" || true
    adb pull /sdcard/Download/hdm-shots/. "$out/" >/dev/null 2>&1 || true
    adb shell rm -rf /sdcard/Download/hdm-shots
done
adb shell cmd uimode night no >/dev/null
ls "$out"
