#!/bin/sh
# Runs the app's tests (Compose UI and instrumented) in the test emulator hdm-test and prints each failure's first
# lines. Arguments go to Gradle: `test-app.sh -Pandroid.testInstrumentationRunnerArguments.class=…AboutTest`.
set -u
cd "$(dirname "$0")/../app"
. ../scripts/env.sh
sh ../scripts/emulator.sh >/dev/null
rm -rf build/outputs/androidTest-results/connected
./gradlew -q connectedDebugAndroidTest "$@" >build/test-app.log 2>&1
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
