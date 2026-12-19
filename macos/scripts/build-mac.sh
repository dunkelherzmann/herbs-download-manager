#!/bin/sh
# Builds the app for the Mac: dist/Herb's Download Manager.app, with hdm inside, ad-hoc signed. Run it as a test copy
# (HD_DATA_DIR and HD_DOWNLOADS_DIR set) to try it.
#   macos/scripts/build-mac.sh [--install] [--zip]
#   --install  copies it to /Applications (a running copy is left running; it uses the new build next launch)
#   --zip      also writes dist/Herbs-Download-Manager-<version>-macOS.zip
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
CARGO="${CARGO:-$HOME/.cargo/bin/cargo}"
[ -x "$CARGO" ] || CARGO=cargo
VERSION="$(sh "$ROOT/scripts/version.sh")"
NUMBER="$(sh "$ROOT/scripts/version.sh" --number)"
# The same version for the engine (About, hdm and the release check read it; core/build.rs).
printf '%s\n' "$VERSION" > "$ROOT/version.txt"
NAME="Herb's Download Manager"
SHORT="Herb's DM"
APP="$ROOT/dist/$NAME.app"
TARGET=aarch64-apple-darwin
INSTALL=0; ZIP=0
for a in "$@"; do
    case "$a" in
        --install) INSTALL=1 ;;
        --zip) ZIP=1 ;;
        *) echo "usage: $0 [--install] [--zip]" >&2; exit 2 ;;
    esac
done
cd "$ROOT"
# An install builds only a commit with a full check on all three machines (scripts/full-check-gate.sh).
if [ "$INSTALL" = 1 ]; then sh "$ROOT/scripts/full-check-gate.sh" "$ROOT" || exit 1; fi
# Panic messages keep the source paths: name the toolchain and this checkout without the home folder.
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$HOME/.rustup=/rustup --remap-path-prefix=$ROOT=/build" \
    MACOSX_DEPLOYMENT_TARGET=15.0 "$CARGO" build --quiet --release --target "$TARGET" -p hdm-app -p hd-core --bin herbs-download-manager --bin hdm
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "target/$TARGET/release/herbs-download-manager" "$APP/Contents/MacOS/HerbsDownloadManager"
cp "target/$TARGET/release/hdm" "$APP/Contents/MacOS/hdm"
strip -x "$APP/Contents/MacOS/HerbsDownloadManager" "$APP/Contents/MacOS/hdm"
# A public build must not carry this Mac's home folder, which holds my first name (panic messages keep source paths).
for bin in HerbsDownloadManager hdm; do
    if grep -q -a -F "$HOME/" "$APP/Contents/MacOS/$bin"; then
        echo "build-mac.sh: $bin still names $HOME; the paths are not remapped" >&2
        exit 1
    fi
done
cp macos/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
# The licences of the app and of the third-party code built into it go with every package (SPECIFICATION.md §1).
cp LICENSE THIRD-PARTY-NOTICES.md "$APP/Contents/Resources/"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>$SHORT</string>
    <key>CFBundleDisplayName</key><string>$NAME</string>
    <key>CFBundleIdentifier</key><string>com.dnklhrzmnn.HerbsDownloadManager</string>
    <key>CFBundleExecutable</key><string>HerbsDownloadManager</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$NUMBER</string>
    <key>CFBundleVersion</key><string>$NUMBER</string>
    <key>LSMinimumSystemVersion</key><string>15.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
    <key>NSHighResolutionCapable</key><true/>
    <!-- Files with links (§5.4, §5.7): Open With and a drop on the Dock icon open Add Links. Never the default app. -->
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key><string>Files with links</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key>
            <array>
                <string>public.text</string>
                <string>com.apple.rtfd</string>
                <string>com.apple.web-internet-location</string>
                <string>com.apple.webarchive</string>
                <string>org.openxmlformats.wordprocessingml.document</string>
                <string>org.oasis-open.opendocument.text</string>
                <string>com.microsoft.word.doc</string>
            </array>
        </dict>
    </array>
    <key>NSAppleEventsUsageDescription</key><string>The scheduler shuts down your Mac when the queue is done, if you choose that in Settings.</string>
</dict>
</plist>
PLIST
codesign --force --sign - --options runtime --timestamp=none "$APP/Contents/MacOS/hdm"
codesign --force --sign - --options runtime --timestamp=none "$APP"
codesign --verify --strict "$APP"
printf 'Built %s (%s)\n' "$APP" "$VERSION"
if [ "$ZIP" = 1 ]; then
    (cd "$ROOT/dist" && ditto -c -k --keepParent "$NAME.app" "Herbs-Download-Manager-$VERSION-macOS.zip")
    printf 'Zipped dist/Herbs-Download-Manager-%s-macOS.zip\n' "$VERSION"
fi
if [ "$INSTALL" = 1 ]; then
    # Never quits my running copy: it keeps working from the old build (macOS keeps the replaced files open)
    # and picks up the new one the next time I open it.
    rm -rf "/Applications/$NAME.app"
    ditto "$APP" "/Applications/$NAME.app"
    if pgrep -qf "/Applications/$NAME.app/Contents/MacOS/"; then
        printf 'Installed /Applications/%s.app (the running copy uses it from its next launch)\n' "$NAME"
    else
        printf 'Installed /Applications/%s.app\n' "$NAME"
    fi
    sh "$ROOT/scripts/extension-to-folder.sh"
fi
