#!/bin/sh
# Runs the app's tests (Compose UI and instrumented) in the test emulator hdm-test and prints each failure's first
# lines. Arguments go to Gradle: `test-app.sh -Pandroid.testInstrumentationRunnerArguments.class=…AboutTest`.
set -u
cd "$(dirname "$0")/../app"
. ../scripts/env.sh
sh ../scripts/emulator.sh >/dev/null
# The test servers (hd-mock) on the Mac, reached from the emulator through adb reverse: 8480-8482 the feature
# servers ($L, $M1, $M2), 8490 a file without ranges that can't resume ($NR).
(cd ../.. && cargo build -q --release -p hd-mock) || exit 1
mkdir -p build
../../target/release/hd-mock --features --port 8480 >build/hd-mock.log 2>&1 &
mock1=$!
../../target/release/hd-mock --size 8 --mirrors 0 --port 8490 --no-ranges --rate 512 >/dev/null 2>&1 &
mock2=$!
trap 'kill $mock1 $mock2 2>/dev/null' EXIT
for p in 8480 8481 8482 8490; do adb reverse tcp:$p tcp:$p >/dev/null; done
until grep -q sha256 build/hd-mock.log 2>/dev/null; do sleep 0.2; done
sha="$(awk '/sha256/ { print $3 }' build/hd-mock.log)"
a=-Pandroid.testInstrumentationRunnerArguments
rm -rf build/outputs/androidTest-results/connected
./gradlew -q connectedDebugAndroidTest "$a.L=http://127.0.0.1:8480" "$a.M1=http://127.0.0.1:8481" \
    "$a.M2=http://127.0.0.1:8482" "$a.NR=http://127.0.0.1:8490" "$a.SMALL_SHA256=$sha" "$@" >build/test-app.log 2>&1
status=$?
python3 - build/outputs/androidTest-results/connected <<'PY'
import sys, glob, xml.etree.ElementTree as ET
tests = fails = 0
for f in glob.glob(sys.argv[1] + "/**/*.xml", recursive=True):
    for case in ET.parse(f).getroot().iter("testcase"):
        tests += 1
        for bad in list(case.iter("failure")) + list(case.iter("error")):
            fails += 1
            print(f"FAIL {case.get('classname').split('.')[-1]}.{case.get('name')}")
            print("  " + "\n  ".join((bad.text or "").strip().splitlines()[:6]))
print(f"{tests} tests, {fails} failed")
PY
[ $status = 0 ] || tail -5 build/test-app.log
exit $status
