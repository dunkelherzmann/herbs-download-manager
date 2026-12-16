#!/bin/sh
# Shows the extension's list outside the browser, with stand-in items (stub.js), to check its look and its keys in
# the app's built-in browser: copies extension/ to a scratch folder, loads stub.js before popup.js, and serves it on
# http://127.0.0.1:8765/popup.html (a file:// page can't be scripted there); `?lang=es` shows it in Spanish. Ctrl+C stops it.
set -eu
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
DIR="${TMPDIR:-/tmp}/hdm-popup-preview"
rm -rf "$DIR"
cp -R "$ROOT/extension" "$DIR"
cp "$ROOT/tests/extension/popup-preview/stub.js" "$DIR/stub.js"
cp -R "$ROOT/tests/extension/popup-preview/samples" "$DIR/samples"
mkdir "$DIR/languages"
cp "$ROOT"/core/languages/extension-*.json "$DIR/languages/"
sed -i.bak 's#<script src="popup.js"></script>#<script src="stub.js"></script><script src="popup.js"></script>#' "$DIR/popup.html"
# The Naming Rules page too (http://127.0.0.1:8765/options.html), with one rule.
sed -i.bak 's#<script src="naming.js"></script>#<script src="stub.js"></script><script src="naming.js"></script>#' "$DIR/options.html"
sed -i.bak 's#<script src="fresh.js"></script>##' "$DIR/options.html"
# The background check (fresh.js) runs before the stand-in exists, and has no extension to restart here.
sed -i.bak 's#<script src="fresh.js"></script>##' "$DIR/popup.html"
echo "http://127.0.0.1:8765/popup.html"
cd "$DIR" && exec python3 -m http.server 8765 --bind 127.0.0.1
