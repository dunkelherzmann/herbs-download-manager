#!/bin/sh
# Builds the egui app as a Mac .app: dist/egui/Herb's Download Manager.app, with hdm beside it, ad-hoc signed.
# Run it as a test copy (HD_DATA_DIR and HD_DOWNLOADS_DIR set); it replaces /Applications' copy only once the
# rewrite is merged (macos/scripts/build.sh --install does that today).
#   app/scripts/build-mac.sh
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
CARGO="${CARGO:-$HOME/.cargo/bin/cargo}"
VERSION="$(sh "$ROOT/scripts/version.sh")"
NUMBER="$(sh "$ROOT/scripts/version.sh" --number)"
NAME="Herb's Download Manager"
SHORT="Herb's DM"
APP="$ROOT/dist/egui/$NAME.app"
TARGET=aarch64-apple-darwin
cd "$ROOT"
MACOSX_DEPLOYMENT_TARGET=15.0 "$CARGO" build --quiet --release --target "$TARGET" -p hdm-app -p hd-core --bin herbs-download-manager --bin hdm
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "target/$TARGET/release/herbs-download-manager" "$APP/Contents/MacOS/HerbsDownloadManager"
cp "target/$TARGET/release/hdm" "$APP/Contents/MacOS/hdm"
strip -x "$APP/Contents/MacOS/HerbsDownloadManager" "$APP/Contents/MacOS/hdm"
cp macos/Resources/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>$SHORT</string>
    <key>CFBundleDisplayName</key><string>$NAME</string>
    <key>CFBundleIdentifier</key><string>com.herbertcisneros.HerbsDownloadManager</string>
    <key>CFBundleExecutable</key><string>HerbsDownloadManager</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$NUMBER</string>
    <key>CFBundleVersion</key><string>$NUMBER</string>
    <key>LSMinimumSystemVersion</key><string>15.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSAppleEventsUsageDescription</key><string>The scheduler shuts down your Mac when the queue is done, if you choose that in Settings.</string>
</dict>
</plist>
PLIST
codesign --force --sign - --options runtime --timestamp=none "$APP/Contents/MacOS/hdm"
codesign --force --sign - --options runtime --timestamp=none "$APP"
codesign --verify --strict "$APP"
printf 'Built %s (%s)\n' "$APP" "$VERSION"
