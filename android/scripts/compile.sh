#!/bin/sh
# Builds the app and its tests (no emulator) and prints only the Kotlin errors. Run it before test-app.sh: a compile
# error found there comes after a wait of up to 15 minutes for the shared emulator, and gives up the turn.
set -u
cd "$(dirname "$0")/../app"
. ../scripts/env.sh
mkdir -p build  # a fresh worktree has none yet
./gradlew -q assembleDebug assembleDebugAndroidTest > build/compile.log 2>&1
status=$?
grep '^e:' build/compile.log | sed 's|^e: file://.*/herbsdownloadmanager/||'
[ $status = 0 ] && echo "compiled" || { grep -q '^e:' build/compile.log || tail -20 build/compile.log; echo "compile failed"; }
exit $status
