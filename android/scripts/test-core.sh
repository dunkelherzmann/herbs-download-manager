#!/bin/sh
# Runs hd-core's tests on an Android device: on the Mac, dunkelherzmann's Pixel or, when it is busy or missing, the test
# emulator (slot.py's android-any, slot-lane.sh; HDM_DEVICE=emulator or phone picks one); elsewhere the emulator
# on-worker.sh started. Builds them for the
# machine's ABI (env.sh: arm64 on the Mac, x86_64 on Linux and Windows), copies them and the sample files they read into
# /data/local/tmp/hdm, runs each, and exits 1 if any test failed. On the Mac's emulator lane it starts the emulator.
# `test-core.sh --on linux|windows` starts that worker's emulator and runs them there (on-worker.sh); `--on any` on the
# fastest free emulator, the Mac's included (slot.py's emulator-any).
set -eu
if [ "${1:-}" = --on ]; then
  [ -n "${2:-}" ] || { echo "test-core: --on needs a machine (linux, windows or any)" >&2; exit 2; }
  machine=$2
  shift 2
  exec sh "$(dirname "$0")/on-worker.sh" "$machine" test-core "$@"
fi
SLOT="$HOME/.agents/library/owner-preferences/scripts/slot.py"
if [ -z "${SLOT_HELD:-}" ] && [ -f "$SLOT" ] && [ "$(uname -s)" = Darwin ]; then
  SLOT_HELD=1 exec python3 "$SLOT" run "$(sh "$(dirname "$0")/slot-lane.sh")" --who "test-core.sh $(git -C "$(dirname "$0")" branch --show-current)" -- sh "$(dirname "$0")/slot-lane.sh" run sh "$0" "$@"
fi
cd "$(dirname "$0")/../.."
. android/scripts/env.sh
# The emulator lane slot.py gave this run (on-worker.sh has started it already, and emulator.sh reuses a running one).
if [ -n "${SLOT_LANE:-}" ] && ! hdm_on_phone; then sh android/scripts/emulator.sh >/dev/null || exit 2; fi
mkdir -p .build
hdm_device
# Android 8 (API 26), as build-core.sh builds the app's library: librqbit needs getifaddrs and pwritev (API 24).
cargo ndk -t "$HDM_ABI" --platform 26 test -p hd-core --no-run > .build/android-build.log 2>&1 \
  || { tail -20 .build/android-build.log >&2; echo "test-core: the tests didn't build (.build/android-build.log)" >&2; exit 2; }
# cargo-ndk drops cargo's JSON output: take the newest build of each test program (the library's and core/tests/*),
# and stop if any is missing rather than run fewer.
case "$HDM_ABI" in x86_64) triple=x86_64-linux-android ;; *) triple=aarch64-linux-android ;; esac
deps=target/$triple/debug/deps
: > .build/android-tests.txt
for name in hd_core $(cd core/tests && /bin/ls *.rs | sed 's/\.rs$//'); do
  exe=$(/bin/ls -t "$deps/$name"-* 2>/dev/null | grep -E -- "-[0-9a-f]{16}$" | head -1)
  [ -n "$exe" ] || { echo "test-core: no test program for $name" >&2; exit 2; }
  echo "$exe" >> .build/android-tests.txt
done
dev=/data/local/tmp/hdm
# One run at a time on the emulator, as test-app.sh: another session's run of this script would share (and remove) $dev.
lock="${HDM_CACHE:?env.sh sets it}/hdm-test-emulator.lock"
if hdm_on_phone; then lock="$HDM_CACHE/hdm-test-phone.lock"; fi
nopid=0
until mkdir "$lock" 2>/dev/null; do
  # Taken over when its run has gone, or when it has had no pid for a minute (its run killed before writing it).
  if [ -f "$lock/pid" ] && ! kill -0 "$(cat "$lock/pid")" 2>/dev/null; then rm -rf "$lock"; continue; fi
  if [ -f "$lock/pid" ]; then nopid=0; else nopid=$((nopid + 1)); fi
  if [ $nopid -ge 12 ]; then rm -rf "$lock"; nopid=0; continue; fi
  sleep 5
done
echo $$ > "$lock/pid"
# The programs and sample files leave the phone however the run ends: a failed push (set -e) left 6.5 GB there.
# Only on this run's device: with ANDROID_SERIAL empty plain adb would pick whatever single device is attached.
trap '[ -z "${ANDROID_SERIAL:-}" ] || adb -s "$ANDROID_SERIAL" shell "rm -rf $dev" </dev/null >/dev/null 2>&1; rm -rf "$lock"' EXIT
trap 'exit 143' TERM INT
adb shell "rm -rf $dev && mkdir -p $dev/bin $dev/tmp $dev/repo/core/tests $dev/repo/tests"
adb push -q core/tests/media "$dev/repo/core/tests/"
adb push -q core/tests/fixtures "$dev/repo/core/tests/"
adb push -q extension "$dev/repo/"
adb push -q VERSION "$dev/repo/"
# The version the tests were built as (core/build.rs): version.txt, which build-core.sh writes, or HDM_VERSION.
# Without them on the phone said_version expects VERSION's "+dev" number and fails.
[ -f version.txt ] && adb push -q version.txt "$dev/repo/"
said=${HDM_VERSION:+HDM_VERSION=$HDM_VERSION }
adb push -q tests/features.scenario "$dev/repo/tests/"
failed=0
while read -r exe; do
  name=$(basename "$exe")
  adb push -q "$exe" "$dev/bin/" </dev/null
  # adb shell would eat the list from standard input; a test program hung for 10 minutes is killed and fails.
  # chmod: a file pushed from Windows has no execute bit, and the phone refused to run it (exit 126).
  # Each program (about 210 MB in a debug build) leaves the phone once it has run: kept, the 33 of them filled the
  # emulator's 6.7 GB and the push of the last ones failed (2026-12-08).
  out=$(adb shell "chmod 755 $dev/bin/$name && cd $dev/tmp && ${said}HD_CORE_DIR=$dev/repo/core TMPDIR=$dev/tmp HOME=$dev/tmp timeout 600 $dev/bin/$name 2>&1; s=\$?; rm -f $dev/bin/$name; echo; echo hdm-exit=\$s" </dev/null | tr -d '\r')
  echo "$out" | grep -E '^test result|^test .* FAILED$' | sed "s/^/$name: /"
  [ "$(echo "$out" | tail -1)" = hdm-exit=0 ] || { echo "$name: exited $(echo "$out" | tail -1)" >&2; failed=1; }
done < .build/android-tests.txt
adb shell "rm -rf $dev"
[ "$failed" = 0 ] && echo "test-core: passed" || { echo "test-core: FAILED" >&2; exit 1; }
