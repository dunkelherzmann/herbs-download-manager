#!/bin/sh
# Runs the app's tests (Compose UI and instrumented) on dunkelherzmann's Pixel (the phone slot) or, when it is busy or missing,
# the test emulator hdm-test (slot-lane.sh; HDM_DEVICE=emulator or phone picks one), and prints each failure's first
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
# first served, and a killed run frees it at once (slot.py, dunkelherzmann's setup; `slot.py status` shows the queue).
SLOT="$HOME/.agents/library/owner-preferences/scripts/slot.py"
if [ -z "${SLOT_HELD:-}" ] && [ -f "$SLOT" ]; then
    SLOT_HELD=1 exec python3 "$SLOT" run "$(sh "$(dirname "$0")/slot-lane.sh")" --gb 6 --who "test-app.sh $(git -C "$(dirname "$0")" branch --show-current)" -- sh "$(dirname "$0")/slot-lane.sh" run sh "$0" "$@"
fi
cd "$(dirname "$0")/../app"
. ../scripts/env.sh
# The emulator, unless the run is on a phone; emulator.sh runs in a shell of its own, so hdm_device finds its serial.
hdm_on_phone || sh ../scripts/emulator.sh >/dev/null
hdm_device
# The older lock stays while copies of this script from before slot.py may still run in other worktrees.
# A phone run has a lock of its own, so the phone and the emulator can each run one at once.
lock="${HDM_CACHE:?env.sh sets it}/hdm-test-emulator.lock"
if hdm_on_phone; then lock="$HDM_CACHE/hdm-test-phone.lock"; fi
nopid=0
until mkdir "$lock" 2>/dev/null; do
    # A lock whose run has gone (killed) is taken over, and so is one that has had no pid for a minute (its run killed
    # between taking it and writing the pid).
    if [ -f "$lock/pid" ] && ! kill -0 "$(cat "$lock/pid")" 2>/dev/null; then rm -rf "$lock"; continue; fi
    if [ -f "$lock/pid" ]; then nopid=0; else nopid=$((nopid + 1)); fi
    if [ $nopid -ge 12 ]; then rm -rf "$lock"; nopid=0; continue; fi
    sleep 5
done
echo $$ > "$lock/pid"
# The phone settings tests change for a test (Base.setForTest; the phone is dunkelherzmann's own): each test puts its own back,
# and the values from before the run are kept in a file on the Mac until the run ends. A run killed before its end left
# its file, and the next run puts those values back first. Each line: tool, namespace, key, value ("null": unset).
kept_list="settings secure immersive_mode_confirmations"
kept="$HDM_CACHE/test-app-kept-$(adb get-serialno 2>/dev/null | tr -d '\r')"
# The traps act only on this run's device (ANDROID_SERIAL, which hdm_device set): with none, plain adb would pick
# whatever single device is attached, dunkelherzmann's own phone among them.
put_back() {
    [ -f "$kept" ] && [ -n "${ANDROID_SERIAL:-}" ] || return 0
    while read -r tool ns key value; do
        if [ "$value" = null ]; then adb shell "$tool delete $ns $key" </dev/null >/dev/null 2>&1
        # Quoted for the phone's shell: a value may hold spaces, quotes or ; (each ' closed, escaped and reopened).
        else adb shell "$tool put $ns $key '$(printf '%s' "$value" | sed "s/'/'\\\\''/g")'" </dev/null >/dev/null 2>&1; fi
    done <"$kept"
    rm -f "$kept"
}
put_back
# A read that fails (adb's error, or no answer) keeps no line: nothing is changed or put back for that key, where a
# saved "null" would delete dunkelherzmann's own value at the run's end (Reviewer, #432).
echo "$kept_list" | while read -r tool ns key; do
    value="$(adb shell "$tool get $ns $key" </dev/null 2>/dev/null)" || continue
    value="$(printf '%s' "$value" | tr -d '\r')"
    [ -n "$value" ] || continue
    echo "$tool $ns $key $value"
done >"$kept"
# The test servers (hd-mock) on the Mac, reached from the device through adb reverse: P to P+2 the feature servers
# ($L, $M1, $M2), P+10 a file without ranges that can't resume ($NR). P is 8480 on the emulator and 8580 on a phone
# (HDM_DEVICE naming one, or slot.py's phone lane): the phone and the emulator slots run at once on one Mac, and a
# phone run's hd-mock found 8480 taken by an emulator run's and waited 41 minutes for it (2026-12-08). The pages give
# their own port in their links, so each side of adb reverse uses the same one.
P=8480
if hdm_on_phone; then P=8580; fi
(cd ../.. && cargo build -q --release -p hd-mock) || exit 1
mkdir -p build
../../target/release/hd-mock --features --port $P >build/hd-mock.log 2>&1 &
mock1=$!
../../target/release/hd-mock --size 8 --mirrors 0 --port $((P + 10)) --no-ranges --rate 512 >build/hd-mock-nr.log 2>&1 &
mock2=$!
# Stopped on the Mac (killed), its tests would go on running on the phone and tap over the next run's (14 helper tests
# failed so, 2026-12-03): the tests and the app are stopped on the phone too.
# On a phone, Wi-Fi is turned back on too: WifiOnlyTest turns it off, and a run killed meanwhile left it off.
stop_phone() {
    [ -n "${ANDROID_SERIAL:-}" ] || return 0
    adb shell am force-stop com.dnklhrzmnn.herbsdownloadmanager.test >/dev/null 2>&1; adb shell am force-stop com.dnklhrzmnn.herbsdownloadmanager >/dev/null 2>&1
    if hdm_on_phone; then adb shell svc wifi enable >/dev/null 2>&1; fi
}
trap 'kill $mock1 $mock2 2>/dev/null; stop_phone; put_back; rm -rf "$lock"' EXIT
trap 'exit 143' TERM INT
# P+3 is the feature servers' FTP ($F), P+4 to P+9 its data connections (hd-mock's passive ports).
for p in $P $((P + 1)) $((P + 2)) $((P + 3)) $((P + 4)) $((P + 5)) $((P + 6)) $((P + 7)) $((P + 8)) $((P + 9)) $((P + 10)); do adb reverse tcp:$p tcp:$p >/dev/null; done
# Ready once it prints its files' sums; one that has exited (a port taken) or is silent for 60 s fails the run.
waited=0
until grep -q sha256 build/hd-mock.log 2>/dev/null; do
    if ! kill -0 $mock1 2>/dev/null || [ $waited -ge 300 ]; then
        echo "test-app: hd-mock didn't start on ports $P-$((P + 2)): $(tail -1 build/hd-mock.log 2>/dev/null) (another run holding them?)" >&2
        exit 1
    fi
    sleep 0.2; waited=$((waited + 1))
done
kill -0 $mock2 2>/dev/null || { echo "test-app: hd-mock didn't start on port $((P + 10)): $(tail -1 build/hd-mock-nr.log 2>/dev/null)" >&2; exit 1; }
sha="$(awk '/sha256/ { print $3 }' build/hd-mock.log)"
# The emulator is shared: a run from a newer main leaves an app with a higher version code, and Gradle's install of
# this older build is refused as a downgrade, its tests never run, and Gradle still said "0 tests" and exit 0 (#107,
# version code 100619, 2026-12-05). This run holds the emulator, so what's installed is an earlier run's leftover:
# the newer copy is uninstalled first, and said so.
app=com.dnklhrzmnn.herbsdownloadmanager
ours="$(sh ../../scripts/version.sh --number | awk -F. '{ print $1 * 10000000 + $2 * 100000 + $3 }')"
theirs="$(adb shell dumpsys package $app 2>/dev/null | tr -d '\r' | sed -n 's/.*versionCode=\([0-9]*\).*/\1/p' | head -1)"
if [ -n "$theirs" ] && [ "$theirs" -gt "$ours" ]; then
    echo "test-app: the emulator held version code $theirs, newer than this build's $ours (a run from a newer main): uninstalled it first"
    adb uninstall $app.test >/dev/null 2>&1
    adb uninstall $app >/dev/null 2>&1
fi
a=-Pandroid.testInstrumentationRunnerArguments
rm -rf build/outputs/androidTest-results/connected
# Gradle gets 3 hours (HDM_GRADLE_LIMIT, in seconds; the whole suite takes 17-37 minutes on the emulators): a device
# that stops answering mid-run must not hold the emulator's slot for good.
run_tests() {
    hdm_limit "${HDM_GRADLE_LIMIT:-10800}" ./gradlew -q connectedDebugAndroidTest "$a.L=http://127.0.0.1:$P" "$a.M1=http://127.0.0.1:$((P + 1))" \
        "$a.M2=http://127.0.0.1:$((P + 2))" "$a.F=ftp://127.0.0.1:$((P + 3))" "$a.NR=http://127.0.0.1:$((P + 10))" "$a.SMALL_SHA256=$sha" "$@" >build/test-app.log 2>&1
}
run_tests "$@"
status=$?
[ $status != 124 ] || echo "test-app: Gradle didn't finish in ${HDM_GRADLE_LIMIT:-10800} s: stopped" >&2
# A copy signed with another key (a run from a branch older than the release key, 2026-12-09, or the other way round)
# refuses this build. On an emulator that copy is a leftover: uninstalled, and the run tried once more. On the phone
# it may be dunkelherzmann's own copy with his downloads, so nothing is uninstalled and the run fails below.
# A serial set by hand counts as the phone too unless it is an emulator's.
other_key_on_emulator() {
    grep -q INSTALL_FAILED_UPDATE_INCOMPATIBLE build/test-app.log || return 1
    hdm_on_phone && return 1
    case "${ANDROID_SERIAL:-emulator-}" in emulator-*) return 0 ;; *) return 1 ;; esac
}
if other_key_on_emulator; then
    echo "test-app: the emulator held a copy signed with another key: uninstalled it and ran again"
    adb uninstall $app.test >/dev/null 2>&1
    adb uninstall $app >/dev/null 2>&1
    run_tests "$@"
    status=$?
fi
# Any refused install fails the run, whatever Gradle's status, with the cause named.
refused="$(grep -o -E 'INSTALL(_PARSE)?_FAILED_[A-Z_]+' build/test-app.log | sort -u | tr '\n' ' ')"
if [ -n "$refused" ]; then
    echo "test-app: the device refused the install (${refused% }): no test ran; see android/app/build/test-app.log" >&2
    case "$refused" in *UPDATE_INCOMPATIBLE*) other_key_on_emulator || echo "test-app: the phone's copy is signed with another key; nothing was uninstalled (docs/agents/android.md, The published APK and its key)" >&2 ;; esac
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
        # A skipped test (an assumption, such as the doze test's alarm clock due) is named, so a pass isn't read as it.
        if case.find("skipped") is not None:
            print(f"SKIP {case.get('classname').split('.')[-1]}.{case.get('name')}")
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
