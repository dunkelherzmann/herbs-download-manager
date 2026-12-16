#!/bin/sh
# Run by the setup's land.sh, detached, after it lands a branch on the local trunk: `after-merge.sh SHA` (main's new
# head). Off the landing path: it only queues work and returns. Today one thing: the app's Android tests on main
# (android/scripts/main-android.py, trial T47), when the merge changed what they cover.
python3 "$(dirname "$0")/../android/scripts/main-android.py" queue "$1"
