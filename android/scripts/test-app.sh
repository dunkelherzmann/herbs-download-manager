#!/bin/sh
# Runs the app's tests (Compose UI and instrumented) in the test emulator hdm-test and prints each failure's first
# lines. Arguments go to Gradle: `test-app.sh -Pandroid.testInstrumentationRunnerArguments.class=…AboutTest`.
# `test-app.sh --on linux …` runs them on the Linux worker's emulator instead (on-worker.sh), `--on windows` on Windows',
# and `--on any` on the fastest free emulator of the three (slot.py's emulator-any).
set -u
if [ "${1:-}" = --on ]; then
    [ -n "${2:-}" ] || { echo "test-app: --on needs a machine (linux, windows or any)" >&2; exit 2; }
    machine=$2
    shift 2
    exec sh "$(dirname "$0")/on-worker.sh" "$machine" test-app "$@"
fi
# One run at a time on the emulator (several sessions share it): the run waits for the emulator's slot, first come
# first served, and a killed run frees it at once (slot.py, Herbert's setup; `slot.py status` shows the queue).
SLOT="$HOME/.agents/library/herberts-preferences/scripts/slot.py"
if [ -z "${SLOT_HELD:-}" ] && [ -f "$SLOT" ]; then
    SLOT_HELD=1 exec python3 "$SLOT" run emulator --gb 6 --who "test-app.sh $(git -C "$(dirname "$0")" branch --show-current)" -- sh "$0" "$@"
fi
cd "$(dirname "$0")/../app"
. ../scripts/env.sh
# The emulator, unless HDM_DEVICE names a phone; emulator.sh runs in a shell of its own, so hdm_device finds its serial.
[ -n "${HDM_DEVICE:-}" ] || sh ../scripts/emulator.sh >/dev/null
hdm_device
# The older lock stays while copies of this script from before slot.py may still run in other worktrees.
lock="${HDM_CACHE:-$HOME/Library/Caches}/hdm-test-emulator.lock"
until mkdir "$lock" 2>/dev/null; do
    # A lock whose run has gone (killed) is taken over.
    if [ -f "$lock/pid" ] && ! kill -0 "$(cat "$lock/pid")" 2>/dev/null; then rm -rf "$lock"; continue; fi
    sleep 5
done
echo $$ > "$lock/pid"
# The test servers (hd-mock) on the Mac, reached from the emulator through adb reverse: 8480-8482 the feature
# servers ($L, $M1, $M2), 8490 a file without ranges that can't resume ($NR).
(cd ../.. && cargo build -q --release -p hd-mock) || exit 1
mkdir -p build
../../target/release/hd-mock --features --port 8480 >build/hd-mock.log 2>&1 &
mock1=$!
../../target/release/hd-mock --size 8 --mirrors 0 --port 8490 --no-ranges --rate 512 >/dev/null 2>&1 &
mock2=$!
# Stopped on the Mac (killed), its tests would go on running on the phone and tap over the next run's (14 helper tests
# failed so, 2026-12-03): the tests and the app are stopped on the phone too.
stop_phone() { adb shell am force-stop com.herbertcisneros.herbsdownloadmanager.test >/dev/null 2>&1; adb shell am force-stop com.herbertcisneros.herbsdownloadmanager >/dev/null 2>&1; }
trap 'kill $mock1 $mock2 2>/dev/null; stop_phone; rm -rf "$lock"' EXIT
trap 'exit 143' TERM INT
for p in 8480 8481 8482 8490; do adb reverse tcp:$p tcp:$p >/dev/null; done
until grep -q sha256 build/hd-mock.log 2>/dev/null; do sleep 0.2; done
sha="$(awk '/sha256/ { print $3 }' build/hd-mock.log)"
# The emulator is shared: a run from a newer main leaves an app with a higher version code, and Gradle's install of
# this older build is refused as a downgrade, its tests never run, and Gradle still said "0 tests" and exit 0 (#107,
# version code 100619, 2026-12-05). This run holds the emulator, so what's installed is an earlier run's leftover:
# the newer copy is uninstalled first, and said so.
app=com.herbertcisneros.herbsdownloadmanager
ours="$(sh ../../scripts/version.sh --number | awk -F. '{ print $1 * 10000000 + $2 * 100000 + $3 }')"
theirs="$(adb shell dumpsys package $app 2>/dev/null | tr -d '\r' | sed -n 's/.*versionCode=\([0-9]*\).*/\1/p' | head -1)"
if [ -n "$theirs" ] && [ "$theirs" -gt "$ours" ]; then
    echo "test-app: the emulator held version code $theirs, newer than this build's $ours (a run from a newer main): uninstalled it first"
    adb uninstall $app.test >/dev/null 2>&1
    adb uninstall $app >/dev/null 2>&1
fi
a=-Pandroid.testInstrumentationRunnerArguments
rm -rf build/outputs/androidTest-results/connected
./gradlew -q connectedDebugAndroidTest "$a.L=http://127.0.0.1:8480" "$a.M1=http://127.0.0.1:8481" \
    "$a.M2=http://127.0.0.1:8482" "$a.NR=http://127.0.0.1:8490" "$a.SMALL_SHA256=$sha" "$@" >build/test-app.log 2>&1
status=$?
# Any refused install fails the run, whatever Gradle's status, with the cause named.
refused="$(grep -o -E 'INSTALL(_PARSE)?_FAILED_[A-Z_]+' build/test-app.log | sort -u | tr '\n' ' ')"
if [ -n "$refused" ]; then
    echo "test-app: the emulator refused the install (${refused% }): no test ran; see android/app/build/test-app.log" >&2
    [ $status = 0 ] && status=1
fi
python3 - build/outputs/androidTest-results/connected <<'PY' || { [ $status = 0 ] && status=1; }
import sys, glob, xml.etree.ElementTree as ET
# Windows' Python writes a pipe in cp1252, which has no ☰: a failure naming the menu crashed this summary, and the run
# came back with no reason (H23, 2026-12-08). Its output is UTF-8 everywhere.
sys.stdout.reconfigure(encoding="utf-8", errors="replace")
sys.stderr.reconfigure(encoding="utf-8", errors="replace")
tests = fails = 0
for f in glob.glob(sys.argv[1] + "/**/*.xml", recursive=True):
    for case in ET.parse(f).getroot().iter("testcase"):
        tests += 1
        for bad in list(case.iter("failure")) + list(case.iter("error")):
            fails += 1
            print(f"FAIL {case.get('classname').split('.')[-1]}.{case.get('name')}")
            print("  " + "\n  ".join((bad.text or "").strip().splitlines()[:6]))
print(f"{tests} tests, {fails} failed")
# A run where no test ran passed nothing: it fails (a refused install gave "0 tests" and exit 0, 2026-12-05).
if tests == 0:
    print("test-app: no test ran (0 tests): failed", file=sys.stderr)
    sys.exit(1)
PY
[ $status = 0 ] || tail -5 build/test-app.log
exit $status
