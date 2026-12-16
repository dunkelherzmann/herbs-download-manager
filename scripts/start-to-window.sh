#!/bin/sh
# Starts the built app up to its window and quits it: the window must draw frames and answer a step in one, so startup
# past `--self-check` (data folder, settings, the list, the window and its graphics) is proved, not only the core.
# A test copy: its own data and downloads folders in a scratch folder, never dunkelherzmann's. The app runs a one-feature
# scenario through `--features` (app/src/features.rs): each step waits for the window's next frame to do it, then the
# app quits itself as Quit does and exits 0. A window that never draws hangs the step, so a time limit fails it.
# Linux needs a display: build.yml runs this under xvfb-run. Windows: scripts/start-to-window.ps1.
#   scripts/start-to-window.sh APP [SECONDS]      APP: the built binary (target/debug/herbs-download-manager)
set -u
APP="${1:?usage: start-to-window.sh APP [SECONDS]}"
LIMIT="${2:-120}"
[ -x "$APP" ] || { echo "start-to-window: no app at $APP" >&2; exit 2; }
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/data" "$WORK/dl"
# English whatever the system speaks, as app/scripts/features.sh does: the report's words are matched below.
printf en > "$WORK/data/language"
cat > "$WORK/start.scenario" <<'EOF'
feature The window opens and answers
do start-queue
do stop-queue
EOF
HD_DATA_DIR="$WORK/data" HD_DOWNLOADS_DIR="$WORK/dl" "$APP" --features "$WORK/start.scenario" "$WORK/report.txt" \
    > "$WORK/app.log" 2>&1 &
PID=$!
i=0
while kill -0 "$PID" 2>/dev/null; do
    if [ "$i" -ge "$((LIMIT * 10))" ]; then
        kill "$PID" 2>/dev/null; sleep 1; kill -9 "$PID" 2>/dev/null
        echo "start-to-window: the window answered nothing in $LIMIT s; the app's output:" >&2
        cat "$WORK/app.log" >&2
        exit 1
    fi
    sleep 0.1; i=$((i + 1))
done
wait "$PID"; STATUS=$?
if [ "$STATUS" -ne 0 ] || ! grep -q "^PASS  The window opens and answers" "$WORK/report.txt" 2>/dev/null; then
    echo "start-to-window: the app exited $STATUS; its report and output:" >&2
    cat "$WORK/report.txt" "$WORK/app.log" >&2 2>/dev/null
    exit 1
fi
echo "start-to-window: the window opened, answered and quit in $((i / 10)) s"
