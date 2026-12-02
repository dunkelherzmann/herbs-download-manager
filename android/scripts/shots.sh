#!/bin/sh
# Pictures of the real screens, light and dark, for the design check: runs ShotsTest in hdm-test twice and copies the
# pictures (each with NAME.controls.json) to android/app/build/shots/, with Android's Files app in each mode.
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
    # Android's own Files app in the same mode: the colours the app's light and dark follow (design.md 4).
    adb shell am start -W -a android.intent.action.MAIN -c android.intent.category.LAUNCHER \
        -n com.google.android.documentsui/com.android.documentsui.files.FilesActivity >/dev/null 2>&1 || true
    sleep 3
    adb exec-out screencap -p > "$out/files-app-$mode.png" || true
    adb shell am force-stop com.google.android.documentsui
done
adb shell cmd uimode night no >/dev/null
ls "$out"
