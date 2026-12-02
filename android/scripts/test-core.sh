#!/bin/sh
# Runs hd-core's tests on an Android device or emulator (adb's default, or ANDROID_SERIAL): builds them for arm64,
# copies them and the sample files they read into /data/local/tmp/hdm, runs each, and exits 1 if any test failed.
# Starts no emulator: android/scripts/emulator.sh does.
set -eu
cd "$(dirname "$0")/../.."
. android/scripts/env.sh
mkdir -p .build
adb get-state >/dev/null 2>&1 || { echo "test-core: no device: start one with android/scripts/emulator.sh" >&2; exit 2; }
cargo ndk -t arm64-v8a test -p hd-core --no-run 2>&1 | grep -E '^(error|warning: unused)' && exit 2
# cargo-ndk drops cargo's JSON output: take the newest build of each test program (the library's and core/tests/*).
deps=target/aarch64-linux-android/debug/deps
for name in hd_core $(cd core/tests && /bin/ls *.rs | sed 's/\.rs$//'); do
  /bin/ls -t "$deps/$name"-* 2>/dev/null | grep -E -- "-[0-9a-f]{16}$" | head -1
done > .build/android-tests.txt
[ -s .build/android-tests.txt ] || { echo "test-core: the tests didn't build" >&2; exit 2; }
dev=/data/local/tmp/hdm
adb shell "rm -rf $dev && mkdir -p $dev/bin $dev/tmp $dev/repo/core/tests $dev/repo/tests"
adb push -q core/tests/media "$dev/repo/core/tests/"
adb push -q extension "$dev/repo/"
adb push -q VERSION "$dev/repo/"
adb push -q tests/features.scenario "$dev/repo/tests/"
failed=0
while read -r exe; do
  name=$(basename "$exe")
  adb push -q "$exe" "$dev/bin/" </dev/null
  out=$(adb shell "cd $dev/tmp && HD_CORE_DIR=$dev/repo/core TMPDIR=$dev/tmp HOME=$dev/tmp $dev/bin/$name 2>&1; echo exit=\$?" </dev/null)  # adb shell would eat the list
  echo "$out" | grep -E '^test result|^test .* FAILED$|^failures:$' | sed "s/^/$name: /"
  case "$out" in *exit=0*) ;; *) failed=1 ;; esac
done < .build/android-tests.txt
adb shell "rm -rf $dev"
[ "$failed" = 0 ] && echo "test-core: passed" || { echo "test-core: FAILED" >&2; exit 1; }
