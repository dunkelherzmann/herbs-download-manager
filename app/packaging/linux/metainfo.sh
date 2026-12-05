#!/bin/sh
# Prints the Flatpak's package information (data/…metainfo.xml) for an app id, with the version and date of this
# build filled in from version.txt and release-date.txt at the repository's root (written by app/scripts/build-linux.sh;
# the build's copy of the repository has no git history to ask).
#   sh app/packaging/linux/metainfo.sh APP_ID
set -eu
ID="${1:?metainfo.sh needs the app id}"
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
VERSION="$(cat "$ROOT/version.txt" 2>/dev/null || true)"
DATE="$(cat "$ROOT/release-date.txt" 2>/dev/null || true)"
case "$VERSION" in
    ""|*[!A-Za-z0-9.+-]*) echo "metainfo.sh: version.txt holds no version: build with app/scripts/build-linux.sh" >&2; exit 1 ;;
esac
case "$DATE" in
    [0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]) ;;
    *) echo "metainfo.sh: release-date.txt holds no date: build with app/scripts/build-linux.sh" >&2; exit 1 ;;
esac
sed -e "s/org\.herbsdownloadmanager\.app/$ID/g" -e "s/@VERSION@/$VERSION/" -e "s/@DATE@/$DATE/" \
    "$ROOT/app/packaging/linux/data/org.herbsdownloadmanager.app.metainfo.xml"
