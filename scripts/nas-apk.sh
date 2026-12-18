#!/bin/sh
# Puts a published Android APK on my NAS, as I requested (2026-12-04): each new APK from main goes to the
# share's Downloads folder as herbs-download-manager-<version>.apk, and the older herbs-download-manager-*.apk copies
# there are removed, so only the newest stays. scripts/release.sh runs it after --publish; run it by hand when a
# release says the NAS copy is owed:
#   sh scripts/nas-apk.sh dist/release-<version>/Herbs-Download-Manager-<version>-Android.apk <version>
# The copy is written under a temporary name, its SHA-256 checked against the APK's, and only then renamed and the
# older copies removed: a bad copy never costs the last good one. Nothing else in the folder is touched.
# The folder is HDM_NAS_DIR, else the path in ~/.config/herbs-download-manager/nas-dir (kept out of the repo; the
# tests use a temporary one). A share that isn't mounted fails nothing (exit 0)
# and says how to make the copy later; a copy that goes wrong exits 1; wrong arguments exit 2.
set -u
DIR="${HDM_NAS_DIR:-$(cat "$HOME/.config/herbs-download-manager/nas-dir" 2>/dev/null)}"
APK="${1:-}"
VERSION="${2:-}"
if [ ! -f "$APK" ] || ! printf '%s\n' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'; then
    echo "usage: nas-apk.sh APK VERSION (an APK file and a version like 0.2.1379)" >&2
    exit 2
fi
NAME="herbs-download-manager-$VERSION.apk"
owed() { echo "nas: the NAS copy is owed: mount the share, then run: sh scripts/nas-apk.sh '$APK' $VERSION" >&2; }
if [ -z "$DIR" ] || [ ! -d "$DIR" ]; then
    if [ -z "$DIR" ]; then echo "nas: no NAS folder set (HDM_NAS_DIR or ~/.config/herbs-download-manager/nas-dir)" >&2
    else echo "nas: $DIR isn't mounted" >&2; fi
    owed
    exit 0
fi
want="$(shasum -a 256 "$APK" | cut -d' ' -f1)"
# A run killed between copy and rename leaves its hidden part file: clear any first.
for part in "$DIR"/.herbs-download-manager-*.apk.part; do
    [ -f "$part" ] && rm -f "$part"
done
PART="$DIR/.$NAME.part"
if ! cp "$APK" "$PART"; then
    rm -f "$PART"
    echo "nas: couldn't write $PART" >&2
    owed
    exit 1
fi
got="$(shasum -a 256 "$PART" | cut -d' ' -f1)"
if [ -z "$got" ] || [ "$got" != "$want" ]; then
    rm -f "$PART"
    echo "nas: the copy's SHA-256 is '$got', not the APK's $want; removed it" >&2
    owed
    exit 1
fi
if ! mv -f "$PART" "$DIR/$NAME"; then
    rm -f "$PART"
    echo "nas: couldn't name the copy $DIR/$NAME" >&2
    owed
    exit 1
fi
echo "nas: $NAME (SHA-256 $want) in $DIR"
failed=0
for old in "$DIR"/herbs-download-manager-*.apk; do
    [ -f "$old" ] || continue
    [ "$(basename "$old")" = "$NAME" ] && continue
    # A newer copy stays (an owed copy of an older release made late): only the newest is kept.
    v="$(basename "$old" .apk)"; v="${v#herbs-download-manager-}"
    if printf '%s\n' "$v" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' \
        && awk -v a="$v" -v b="$VERSION" 'BEGIN { split(a, x, "."); split(b, y, ".");
            for (i = 1; i <= 3; i++) if (x[i] + 0 != y[i] + 0) exit !(x[i] + 0 > y[i] + 0); exit 1 }'; then
        echo "nas: kept $(basename "$old"), newer than $VERSION"
        continue
    fi
    if rm -f "$old"; then
        echo "nas: removed $(basename "$old")"
    else
        echo "nas: couldn't remove $old" >&2; failed=1
    fi
done
exit "$failed"
