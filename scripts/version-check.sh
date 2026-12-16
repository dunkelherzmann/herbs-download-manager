#!/bin/sh
# Checks that built files say the version they're released as: each program carries "app-version:<version>;"
# (core/src/lib.rs), the same text About, hdm and servers are given; an installer has it in its file details; the
# Flatpak's package information (*.metainfo.xml) lists it as its one release, with a date.
#   scripts/version-check.sh VERSION FILE...
set -eu
VERSION="$1"
shift
[ "$#" -gt 0 ] || { echo "version-check.sh: no files to check" >&2; exit 2; }
for file in "$@"; do
    case "$file" in
        *-Setup.exe)
            python3 -I - "$VERSION" "$file" <<'PY' || { echo "version-check: $file doesn't say it's $VERSION" >&2; exit 1; }
import re, sys
version, data = sys.argv[1], open(sys.argv[2], "rb").read()
# Windows keeps the details in UTF-16; Inno Setup pads them with spaces.
said = "ProductVersion".encode("utf-16-le") + rb"(?:\0\0)+" + re.escape(version.encode("utf-16-le")) + rb"(?: \0|\0\0)"
sys.exit(not re.search(said, data))
PY
            ;;
        *.metainfo.xml)
            releases="$(grep -o '<release [^>]*>' "$file" | sed 's/date="[0-9]\{4\}-[0-9][0-9]-[0-9][0-9]"/date="DATE"/' || true)"
            [ "$releases" = "<release version=\"$VERSION\" date=\"DATE\"/>" ] || { echo "version-check: $file doesn't say it's $VERSION" >&2; exit 1; }
            ;;
        *)
            LC_ALL=C grep -a -q -F "app-version:$VERSION;" "$file" || { echo "version-check: $file doesn't say it's $VERSION" >&2; exit 1; }
            ;;
    esac
done
