#!/bin/sh
# Runs every automatic test on this machine: the Rust workspace (core, the app's window tests, bindings, mock
# server), the extension's, then on the Mac the built app's --self-check and feature tests. Build first on the Mac
# (macos/scripts/build-mac.sh).
# Usage: scripts/test.sh
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

printf 'Rust tests…\n'
# Run once, output kept: a second run to get the status could fail where the first passed and show nothing.
LOG="$(mktemp)"
STATUS=0
cargo test --quiet --workspace >"$LOG" 2>&1 || STATUS=$?
grep -E '^test result|FAILED|panicked|error' "$LOG" || true
if [ "$STATUS" != 0 ]; then
    grep -E -A25 '^---- .* stdout ----' "$LOG" | head -80 >&2 || true
    rm -f "$LOG"
    echo "Rust tests failed (run: cargo test --workspace)" >&2
    exit 1
fi
rm -f "$LOG"

# android/scripts/pick-lane.py: which emulator lane `test-app.sh --on any` waits in.
# (tests/release copies this script into a bare folder: there it has nothing to run.)
if command -v python3 >/dev/null 2>&1 && [ -f android/scripts/pick-lane.py ]; then
    printf 'Script tests…\n'
    python3 android/scripts/pick-lane.py --test || { echo "pick-lane.py tests failed (run: python3 android/scripts/pick-lane.py --test)" >&2; exit 1; }
    python3 android/scripts/main-android.py --test || { echo "main-android.py tests failed (run: python3 android/scripts/main-android.py --test)" >&2; exit 1; }
fi

# The browser extension's background, run in Node with a stand-in browser (tests/extension).
if command -v node >/dev/null 2>&1; then
    printf 'Extension and guard tests…\n'
    # The files by name: older Node (as on GitHub's runners) doesn't take a folder.
    # tests/guard: scripts/guard-bash.mjs, the Claude Code hook that blocks commands the agent notes forbid; tests/release:
    # scripts/version-check.sh, which a release's files have to pass, and the Flatpak's package information.
    # TAP on every Node version, so a failure reads the same here and on the runners.
    if ! OUT="$(node --test --test-reporter=tap tests/extension/*.test.js tests/guard/*.test.mjs tests/release/*.test.mjs 2>&1)"; then
        # Every failing test's `not ok` line and its indented diagnostic first: the tail alone can hide the name.
        printf '%s\n' "$OUT" | awk '
            inb { n = match($0, /[^ ]/) - 1; if (n > ind || $0 ~ /^ *$/) { print; next } inb = 0 }
            /^ *not ok / { inb = 1; ind = match($0, /[^ ]/) - 1; print }' >&2
        echo "…" >&2
        printf '%s\n' "$OUT" | tail -40 >&2
        echo "Extension tests failed (run: node --test tests/extension/*.test.js tests/guard/*.test.mjs tests/release/*.test.mjs)" >&2
        exit 1
    fi
    printf '%s\n' "$OUT" | grep -E '^ℹ (pass|fail)|^# (pass|fail)' || true
else
    echo "Extension tests skipped: Node isn't installed" >&2
fi

if [ "$(uname)" = Darwin ]; then
    printf 'Mac app self-check…\n'
    APP="$ROOT/dist/Herb's Download Manager.app/Contents/MacOS/HerbsDownloadManager"
    [ -x "$APP" ] || { echo "Build the app first: macos/scripts/build-mac.sh" >&2; exit 1; }
    OUT="$("$APP" --self-check)" || { echo "$OUT"; echo "The app's self-check failed" >&2; exit 1; }
    echo "$OUT"
    case "$OUT" in
        *"self-check"*": passed") ;;
        *) echo "Self-check gave unexpected output" >&2; exit 1 ;;
    esac
    # Feature tests: tests/features.scenario run by the built app, every step through the window's own code.
    echo "Mac app features…"
    APP="$APP" "$ROOT/app/scripts/features.sh" || { echo "Feature tests failed" >&2; exit 1; }
fi
printf 'All tests passed\n'
