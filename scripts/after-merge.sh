#!/bin/sh
# Run by the setup's pr-land.sh, detached, after it merges a PR here: `after-merge.sh SHA` (the merge commit on main).
# Off the merge path: it only queues work and returns. Today one thing: the app's Android tests on main
# (android/scripts/main-android.py, trial T47), when the merge changed what they cover.
python3 "$(dirname "$0")/../android/scripts/main-android.py" queue "$1"
