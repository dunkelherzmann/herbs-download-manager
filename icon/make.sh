#!/bin/sh
# Builds every platform's app icon from icon.svg (needs a Mac: AppKit draws the SVG; ImageMagick packs the .ico).
#   app/packaging/mac/AppIcon.icns, app/packaging/linux/icons/hicolor/<size>/apps/…, app/packaging/windows/icons/app.ico,
#   app/assets/icon.ico, icon-128.png (Windows), icon-128-linux.png, icon-128-mac.png and the extension's toolbar buttons
set -eu
cd "$(dirname "$0")"
ROOT=..
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
swiftc -O -o "$TMP/render" render.swift
render() { "$TMP/render" icon.svg "$1" "$2" > /dev/null; }

# macOS
SET="$TMP/AppIcon.iconset"
mkdir -p "$SET" "$ROOT/app/packaging/mac"
for s in 16 32 128 256 512; do
  render "$SET/icon_${s}x${s}.png" $s
  render "$SET/icon_${s}x${s}@2x.png" $((s * 2))
done
iconutil -c icns -o "$ROOT/app/packaging/mac/AppIcon.icns" "$SET"

# Each system's own icon grid, so the tile is as big as its neighbours' (Herbert, 2026-12-07): the macOS grid's ~100 px
# margin (the tile 80% of the square) made it look about a fifth smaller in the Windows taskbar, Start menu and tray.
# Windows: a slim border at 64 px and up (room for the tile's shadow), none at 48 px and below. Linux: GNOME's
# Adwaita grid, the tile about 85% of the square at every size, like Files, Terminal and Text Editor.
sed 's/viewBox="0 0 1024 1024"/viewBox="68 68 888 888"/' icon.svg > "$TMP/slim.svg"
sed 's/viewBox="0 0 1024 1024"/viewBox="28 28 968 968"/' icon.svg > "$TMP/gnome.svg"
sed 's/viewBox="0 0 1024 1024"/viewBox="100 100 824 824"/' icon.svg > "$TMP/full.svg"
tile() { if [ "$2" -le 48 ]; then "$TMP/render" "$TMP/full.svg" "$1" "$2"; else "$TMP/render" "$TMP/slim.svg" "$1" "$2"; fi > /dev/null; }

# Linux (Flatpak id org.herbsdownloadmanager.app)
for s in 16 24 32 48 64 128 256 512; do
  d="$ROOT/app/packaging/linux/icons/hicolor/${s}x${s}/apps"
  mkdir -p "$d"
  "$TMP/render" "$TMP/gnome.svg" "$d/org.herbsdownloadmanager.app.png" $s > /dev/null
done
mkdir -p "$ROOT/app/packaging/linux/icons/hicolor/scalable/apps"
cp "$TMP/gnome.svg" "$ROOT/app/packaging/linux/icons/hicolor/scalable/apps/org.herbsdownloadmanager.app.svg"

# Windows
mkdir -p "$ROOT/app/packaging/windows/icons"
for s in 16 20 24 32 40 48 64 256; do tile "$TMP/w$s.png" $s; done
magick "$TMP"/w16.png "$TMP"/w20.png "$TMP"/w24.png "$TMP"/w32.png "$TMP"/w40.png "$TMP"/w48.png "$TMP"/w64.png \
  "$TMP"/w256.png "$ROOT/app/packaging/windows/icons/app.ico"

# The app's own copies: the .exe's icon, and each system's window, tray, notification and alert icon
cp "$ROOT/app/packaging/windows/icons/app.ico" "$ROOT/app/assets/icon.ico"
tile "$ROOT/app/assets/icon-128.png" 128
cp "$ROOT/app/packaging/linux/icons/hicolor/128x128/apps/org.herbsdownloadmanager.app.png" "$ROOT/app/assets/icon-128-linux.png"
render "$ROOT/app/assets/icon-128-mac.png" 128
# The browser extension's toolbar button: the square without the macOS margin around it, so it is as big as the
# other extensions' buttons (Herbert, 2026-11-11: it looked smaller). The Extensions page keeps the full icon.
sed 's/viewBox="0 0 1024 1024"/viewBox="96 96 832 832"/' icon.svg > "$TMP/toolbar.svg"
for s in 16 24 32; do "$TMP/render" "$TMP/toolbar.svg" "$ROOT/extension/icons/toolbar-$s.png" $s > /dev/null; done
echo "Icons written."
