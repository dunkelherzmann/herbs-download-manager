#!/bin/sh
# Builds the egui app for Linux and installs it under a prefix (/app inside the Flatpak build).
#   sh app/packaging/linux/install.sh PREFIX [APP_ID]   (from the repository root; APP_ID names the desktop entry
#   and icons, org.herbsdownloadmanager.app unless a test copy gives its own)
set -eu
PREFIX="${1:-/app}"
ID="${2:-org.herbsdownloadmanager.app}"
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
cd "$ROOT"
cargo build --release --locked -p hdm-app -p hd-core --bin herbs-download-manager --bin hdm 2>/dev/null \
    || cargo build --release -p hdm-app -p hd-core --bin herbs-download-manager --bin hdm
# hdm-pages, a project of its own (it links WebKitGTK), into the same target folder.
cargo build --release --locked --manifest-path app/pages/Cargo.toml --target-dir "${CARGO_TARGET_DIR:-target}" 2>/dev/null \
    || cargo build --release --manifest-path app/pages/Cargo.toml --target-dir "${CARGO_TARGET_DIR:-target}"
T="${CARGO_TARGET_DIR:-target}/release"
install -Dm755 "$T/herbs-download-manager" "$PREFIX/bin/herbs-download-manager"
install -Dm755 "$T/hdm" "$PREFIX/bin/hdm"
# Pages out of sight (Part II §15): WebKitGTK, in a program of its own beside the app.
install -Dm755 "$T/hdm-pages" "$PREFIX/bin/hdm-pages"
mkdir -p "$PREFIX/share/applications"
sed -e "s/^Icon=.*/Icon=$ID/" -e 's/^Categories=.*/Categories=Network;FileTransfer;/' \
    -e 's/^Exec=.*/Exec=herbs-download-manager/' -e '/^MimeType=/d' -e '/^#/d' \
    app/packaging/linux/data/org.herbsdownloadmanager.app.desktop > "$PREFIX/share/applications/$ID.desktop"
for dir in app/packaging/linux/icons/hicolor/*/apps; do
    for icon in "$dir"/*; do
        install -Dm644 "$icon" "$PREFIX/share/${dir#app/packaging/linux/}/$ID.${icon##*.}"
    done
done
# Through a variable: in a pipe, a failure to fill it in would install an empty file.
METAINFO="$(sh app/packaging/linux/metainfo.sh "$ID")"
printf '%s\n' "$METAINFO" | install -Dm644 /dev/stdin "$PREFIX/share/metainfo/$ID.metainfo.xml"
install -Dm644 LICENSE "$PREFIX/share/licenses/$ID/LICENSE"
install -Dm644 THIRD-PARTY-NOTICES.md "$PREFIX/share/licenses/$ID/THIRD-PARTY-NOTICES.md"
