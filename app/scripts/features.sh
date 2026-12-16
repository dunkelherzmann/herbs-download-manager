#!/bin/sh
# Feature tests for the egui app: tests/features.scenario run by the built app (a test copy with its own data and
# downloads folders, never dunkelherzmann's), every step through the window's own code. Prints one PASS or FAIL line per
# feature and exits 0 when all pass.
#   app/scripts/features.sh            builds target/debug/herbs-download-manager first
#   APP=/path/to/binary app/scripts/features.sh
#   SCENARIO=file.scenario app/scripts/features.sh    (some features only)
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SCENARIO="${SCENARIO:-$ROOT/tests/features.scenario}"
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
CARGO="${CARGO:-$HOME/.cargo/bin/cargo}"
[ -x "$CARGO" ] || CARGO=cargo
WORK="$(mktemp -d)"
PORT=$((20000 + $$ % 20000))
"$CARGO" build -q --manifest-path "$ROOT/Cargo.toml" -p hd-mock || exit 2
if [ -z "${APP:-}" ]; then
    "$CARGO" build -q --manifest-path "$ROOT/Cargo.toml" -p hdm-app || exit 2
    APP="$TARGET/debug/herbs-download-manager"
fi
"$TARGET/debug/hd-mock" --features --port "$PORT" > "$WORK/mock.txt" 2>&1 &
MOCK=$!
trap 'kill $MOCK 2>/dev/null; wait $MOCK 2>/dev/null; rm -rf "$WORK"' EXIT
# hd-mock prints its sha256 line last, once every server listens. A debug build takes about 6 s to make its test files:
# the old 5 s limit carried on with SUM empty and two features failed (full check on main, 2026-12-11). Wait while it
# runs, up to 120 s, and stop with the cause rather than test without the checksum.
i=0
while ! grep -q '^sha256' "$WORK/mock.txt"; do
    if ! kill -0 $MOCK 2>/dev/null || [ $i -ge 1200 ]; then
        echo "features.sh: hd-mock printed no sha256 line after $((i / 10)) s on ports $PORT-$((PORT + 3)): $(tail -1 "$WORK/mock.txt")" >&2
        exit 2
    fi
    sleep 0.1; i=$((i + 1))
done
SUM="$(awk '/^sha256/ {print $3}' "$WORK/mock.txt")"
[ -n "$SUM" ] || { echo "features.sh: hd-mock's sha256 line has no checksum: $(grep '^sha256' "$WORK/mock.txt")" >&2; exit 2; }
# The scenario's steps read the app's English words: the test copy speaks English whatever the system's language
# (Settings' pick, kept in its data folder; a Spanish Windows failed 9 features, 2026-12-11).
mkdir -p "$WORK/data" && printf en > "$WORK/data/language"
HD_DATA_DIR="$WORK/data" HD_DOWNLOADS_DIR="$WORK/dl" "$APP" --features "$SCENARIO" "$WORK/report.txt" \
    "L=http://127.0.0.1:$PORT" "M1=http://127.0.0.1:$((PORT + 1))" "M2=http://127.0.0.1:$((PORT + 2))" "F=ftp://127.0.0.1:$((PORT + 3))" \
    "DL=$WORK/dl" "SMALL_SHA256=$SUM" > "$WORK/app.txt" 2>&1
STATUS=$?
cat "$WORK/report.txt" 2>/dev/null || echo "the app wrote no report"
[ -n "${SHOW_LOG:-}" ] || [ $STATUS -ne 0 ] && tail -20 "$WORK/app.txt"
exit $STATUS
