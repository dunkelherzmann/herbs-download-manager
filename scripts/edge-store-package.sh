#!/bin/sh
# Builds what the Edge Add-ons listing needs (SPECIFICATION.md §13): the extension as a zip, and the 300 × 300 store
# logo from icon/icon.svg. Needs a Mac (AppKit draws the SVG). Writes to dist/edge-store/ (OUT to change it).
# --zip-only: only the zip (no logo, so no Swift needed); PACKAGE=PATH writes it there instead
# (not ZIP: zip reads that variable as its own options); SOURCE=DIR packages that copy of the extension folder.
# --against-store: also asks Edge Add-ons which version is live and fails unless the package's is higher.
# Every zip is checked before its path is printed (scripts/edge-store-check.py): the manifest parses and sits at the
# zip's root, none of the fields the store refused is left, every file it names is in the zip, its icons are PNGs of
# the sizes it says, and nothing hidden is packed.
set -eu
ZIP_ONLY=0
AGAINST_STORE=0
for arg in "$@"; do
    case "$arg" in
        --zip-only) ZIP_ONLY=1 ;;
        --against-store) AGAINST_STORE=1 ;;
        *) echo "usage: edge-store-package.sh [--zip-only] [--against-store]" >&2; exit 1 ;;
    esac
done
CHECK="$(cd "$(dirname "$0")" && pwd)/edge-store-check.py"
cd "$(dirname "$0")/.."
OUT=${OUT:-dist/edge-store}
SOURCE=${SOURCE:-extension}
VERSION=$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$SOURCE/manifest.json" | head -1)
PACKAGE=${PACKAGE:-$PWD/$OUT/herbs-dm-extension-$VERSION.zip}
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$(dirname "$PACKAGE")"
rm -f "$PACKAGE"
# Edge Add-ons refuses two fields the other ways of loading the extension need: `key` (it fixes the id when loaded
# unpacked; the store gives its own) and `background.scripts` (Firefox's background page). The package leaves them out.
cp -R "$SOURCE" "$TMP/extension"
python3 -I - "$TMP/extension/manifest.json" <<'PY'
import json, sys
path = sys.argv[1]
manifest = json.load(open(path, encoding="utf-8"))
manifest.pop("key", None)
manifest["background"].pop("scripts", None)
json.dump(manifest, open(path, "w", encoding="utf-8"), ensure_ascii=False, indent=2)
PY
(cd "$TMP/extension" && zip -q -r -X "$PACKAGE" . -x '.*' -x '*/.*')
if [ "$AGAINST_STORE" = 1 ]; then
    python3 -I "$CHECK" "$PACKAGE" --against-store >&2 || { rm -f "$PACKAGE"; exit 1; }
else
    python3 -I "$CHECK" "$PACKAGE" >&2 || { rm -f "$PACKAGE"; exit 1; }
fi
echo "$PACKAGE"
[ "$ZIP_ONLY" = 1 ] && exit 0
mkdir -p "$OUT"
swiftc -O -o "$TMP/render" icon/render.swift
"$TMP/render" icon/icon.svg "$OUT/logo-300.png" 300 > /dev/null
echo "$OUT/logo-300.png"
