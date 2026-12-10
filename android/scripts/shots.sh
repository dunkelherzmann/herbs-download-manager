#!/bin/sh
# Pictures of the real screens, light and dark, for the design check: runs ShotsTest in hdm-test twice and copies the
# pictures (each with NAME.controls.json) to android/app/build/shots/. SHOTS_TEST=NAME runs one of its tests only
# (spanishPictures: the app in Spanish). SHOTS_CLASS=CLASS runs another test class that takes pictures when given
# `shots` and `shotsDir` (BrowseTest's format tests: SHOTS_CLASS=BrowseTest SHOTS_TEST=a,b).
set -eu
# The whole run holds one device (slot-lane.sh: the phone first): both test-app.sh runs and the pulls go to it.
SLOT="$HOME/.agents/library/herberts-preferences/scripts/slot.py"
if [ -z "${SLOT_HELD:-}" ] && [ -f "$SLOT" ]; then
    SLOT_HELD=1 exec python3 "$SLOT" run "$(sh "$(dirname "$0")/slot-lane.sh")" --gb 6 --who "shots.sh" -- sh "$(dirname "$0")/slot-lane.sh" run sh "$0" "$@"
fi
cd "$(dirname "$0")/.."
. scripts/env.sh
out=app/build/shots
rm -rf "$out"; mkdir -p "$out"
# ShotsTest sets light or dark itself once it has the emulator (other sessions' runs share the setting), and
# pictures Android's Files app in each mode.
# Each run saves into a folder of its own on the phone, since other sessions' runs share the emulator.
dir="hdm-shots-$$"
# ShotsTest turns Do Not Disturb on and puts it back after each test, but a run killed partway skips that: the
# phone's own setting (zen_mode 0 off, 1 priority, 2 total silence, 3 alarms) is put back here on any exit too. Only
# when a device is up already (a phone; test-app.sh starts the emulator) and its setting reads as one of those.
hdm_pick
dnd=""
if [ -n "${ANDROID_SERIAL:-}" ]; then
    case "$(adb shell settings get global zen_mode 2>/dev/null | tr -d '\r')" in
        0) dnd=off ;; 1) dnd=priority ;; 2) dnd=none ;; 3) dnd=alarms ;;
    esac
fi
trap '[ -z "$dnd" ] || adb shell cmd notification set_dnd "$dnd" >/dev/null 2>&1 || true' EXIT
trap 'exit 130' INT TERM HUP
for mode in light dark; do
    cls="com.herbertcisneros.herbsdownloadmanager.${SHOTS_CLASS:-ShotsTest}"
    # Several tests: each named with its class (a,b becomes CLASS#a,CLASS#b).
    tests=""
    [ -n "${SHOTS_TEST:-}" ] && tests=$(printf '%s' "$SHOTS_TEST" | tr ',' '\n' | sed "s|^|$cls#|" | paste -sd, -)
    sh scripts/test-app.sh "-Pandroid.testInstrumentationRunnerArguments.class=${tests:-$cls}" \
        "-Pandroid.testInstrumentationRunnerArguments.shots=$mode" "-Pandroid.testInstrumentationRunnerArguments.shotsDir=$dir" || true
    hdm_device
    adb pull "/sdcard/Download/$dir/." "$out/" >/dev/null 2>&1 || true
    adb shell rm -rf "/sdcard/Download/$dir"
done
ls "$out"
