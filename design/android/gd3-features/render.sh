#!/bin/sh
# Draws the gd3-features phone mockups (design/android/gd3-features; its mockups.py imports ../phone/mockups.py) and renders each SVG to a PNG beside it (headless Microsoft Edge, twice the size).
# From anywhere: sh design/android/gd3-features/render.sh
cd "$(dirname "$0")" || exit 1
E="/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"
T=$(mktemp -d)
PYTHONDONTWRITEBYTECODE=1 python3 mockups.py . || exit 1
for f in *.svg; do
    size=$(sed -n '1s/^<svg[^>]* width="\([0-9.]*\)" height="\([0-9.]*\)".*/\1,\2/p' "$f")
    last=
    for try in 1 2 3 4 5; do  # Edge now and then leaves part unpainted: keep the first picture painted the same twice
        "$E" --headless --disable-gpu --user-data-dir="$T" --hide-scrollbars --force-device-scale-factor=2 \
            --allow-file-access-from-files --window-size="$size" --screenshot="$PWD/${f%.svg}.png" "file://$PWD/$f" >/dev/null 2>&1
        sum=$(magick "${f%.svg}.png" -alpha off rgb:- | cksum)
        [ "$sum" = "$last" ] && break
        last=$sum
    done
    magick "${f%.svg}.png" -alpha off "${f%.svg}.png"
done
rm -rf "$T"
