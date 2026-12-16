#!/bin/sh
# Puts the browser extension in the installed app's "Browser Extension" folder, the one Edge loads unpacked, so a
# Reload in Edge picks up the newest version (dunkelherzmann, 2026-12-07). The new copy is made in a folder beside it and
# swapped in at the same path (Edge points at it), so a copy that fails partway leaves the old one whole; a newer
# version already there is left alone. Either way the "Herb's DM extension <version>" folders earlier installs left in
# Downloads are deleted, and on the Mac the Edge Add-ons package of the version in the folder goes to ~/Downloads as
# "Herb's DM extension <version> - Edge store.zip" and the older zips of that name are deleted, so only the newest is
# there (dunkelherzmann, 2026-12-07). Run by macos/scripts/build-mac.sh and build-linux.sh when they install, and on the Mac and
# Linux by scripts/extension-everywhere.sh.
# Usage: extension-to-folder.sh [EXTENSION_DIR]   (default: this checkout's extension/)
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SOURCE="${1:-$ROOT/extension}"
version() { sed -n 's/^ *"version": *"\([^"]*\)".*/\1/p' "$1" 2>/dev/null | head -1; }
VERSION="$(version "$SOURCE/manifest.json")"
[ -n "$VERSION" ] || { echo "extension-to-folder: no version in $SOURCE/manifest.json" >&2; exit 1; }

# The installed app's data folder, as core's default_data_dir finds it (HD_DATA_DIR is a test copy's: not used here).
if [ "$(uname)" = Darwin ]; then
    DATA="$HOME/Library/Application Support/Herb's Download Manager"
else
    first=""; found=""; existing=""
    for d in ${XDG_DATA_HOME:+"$XDG_DATA_HOME/herbs-download-manager"} \
        "$HOME/.var/app/org.herbsdownloadmanager.app/data/herbs-download-manager" "$HOME/.local/share/herbs-download-manager"; do
        [ -n "$first" ] || first="$d"
        [ -z "$found" ] && [ -e "$d/control.json" ] && found="$d"
        [ -z "$existing" ] && [ -e "$d" ] && existing="$d"
    done
    DATA="${found:-${existing:-$first}}"
fi
DEST="$DATA/Browser Extension"

# "1.55" against "1.6", part by part as numbers (a missing part counts as 0: 1.5.0 isn't newer than 1.5).
newer() { [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$2" "$1" | sort -s -t. -k1,1n -k2,2n -k3,3n -k4,4n | tail -1)" = "$1" ] &&
    [ "$(printf '%s\n%s\n' "$1" "$2" | sort -s -t. -k1,1n -k2,2n -k3,3n -k4,4n | tail -1)" = "$1" ]; }
THERE="$(version "$DEST/manifest.json")"
if [ -n "$THERE" ] && newer "$THERE" "$VERSION"; then
    printf 'Extension %s left in %s (newer than %s)\n' "$THERE" "$DEST" "$VERSION"
    # The Downloads zip below is of what Edge loads: the newer copy in the folder.
    SOURCE="$DEST" VERSION="$THERE"
else
    NEW="$DATA/.Browser Extension.new" OLD="$DATA/.Browser Extension.old"
    # A run stopped between the two moves below left the old copy only in $OLD: put it back first.
    [ -e "$DEST" ] || [ ! -e "$OLD" ] || mv "$OLD" "$DEST"
    rm -rf "$NEW" "$OLD"
    mkdir -p "$NEW"
    cp -R "$SOURCE/." "$NEW/" || {
        rm -rf "$NEW"; echo "extension-to-folder: couldn't copy $SOURCE; $DEST is unchanged" >&2; exit 1; }
    [ ! -e "$DEST" ] || mv "$DEST" "$OLD" || { rm -rf "$NEW"; exit 1; }
    mv "$NEW" "$DEST" || { [ ! -e "$OLD" ] || mv "$OLD" "$DEST"; rm -rf "$NEW"; exit 1; }
    rm -rf "$OLD"
    printf 'Extension %s put in %s\n' "$VERSION" "$DEST"
fi

DOWNLOADS="$(xdg-user-dir DOWNLOAD 2>/dev/null || true)"
[ -n "$DOWNLOADS" ] && [ "$DOWNLOADS" != "$HOME" ] || DOWNLOADS="$HOME/Downloads"
for old in "$DOWNLOADS"/"Herb's DM extension "*; do
    [ -d "$old" ] || continue
    rm -rf "$old" && printf 'Deleted the old copy %s in %s\n' "$(basename "$old")" "$DOWNLOADS"
done

if [ "$(uname)" = Darwin ]; then
    PACKAGE="$DOWNLOADS/Herb's DM extension $VERSION - Edge store.zip"
    mkdir -p "$DOWNLOADS"
    if [ -f "$PACKAGE" ]; then
        printf 'Edge store zip %s already in %s\n' "$VERSION" "$DOWNLOADS"
    else
        PACKAGE="$PACKAGE" SOURCE="$SOURCE" sh "$ROOT/scripts/edge-store-package.sh" --zip-only >/dev/null
        printf 'Edge store zip %s written to %s\n' "$VERSION" "$PACKAGE"
    fi
    for old in "$DOWNLOADS"/"Herb's DM extension "*" - Edge store.zip"; do
        [ -f "$old" ] && [ "$old" != "$PACKAGE" ] || continue
        rm -f "$old" && printf 'Deleted the older %s\n' "$(basename "$old")"
    done
fi
