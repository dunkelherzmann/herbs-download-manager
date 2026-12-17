#!/bin/sh
# Run with sh, optionally passing --version 0.2.123. Read the whole script before installing.
{
set -eu
fail() { echo "$*" >&2; exit 1; }

releases=https://github.com/dunkelherzmann/herbs-download-manager/releases
base=$releases/latest/download
version=
if [ "$#" -gt 0 ]; then
    [ "$#" = 2 ] && [ "$1" = --version ] || fail "Usage: sh install-macos.sh [--version NUMBER]"
    version=${2#v}
    case "$version" in ''|*[!0-9.]*|.*|*.|*..*) fail "Invalid version: $2" ;; esac
    base=$releases/download/v$version
fi
dir=/Applications
if [ ! -w "$dir" ]; then
    dir=$HOME/Applications
    mkdir -p "$dir"
fi
work=$(mktemp -d "$dir/.hdm.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

# The manifest names the package, even when latest moves during the download.
curl -fsSL --connect-timeout 15 --speed-limit 1 --speed-time 15 --max-time 1800 "$base/SHA256SUMS.txt" -o "$work/sums"
package=$(awk '$2 ~ /^Herbs-Download-Manager-[0-9]+(\.[0-9]+)+-macOS\.zip$/ {print $2}' "$work/sums")
[ -n "$package" ] || fail "No macOS zip in SHA256SUMS.txt"
case "$package" in *[[:space:]]*) fail "Ambiguous package list" ;; esac
found=${package#Herbs-Download-Manager-}
found=${found%-macOS.zip}
[ -z "$version" ] || [ "$version" = "$found" ] || fail "Expected $version, found $found"
echo "Downloading $package"
curl -fsSL --connect-timeout 15 --speed-limit 1 --speed-time 15 --max-time 1800 "$releases/download/v$found/$package" -o "$work/$package"
expected=$(awk -v file="$package" '$2 == file {print $1}' "$work/sums")
actual=$(shasum -a 256 "$work/$package")
[ "${actual%% *}" = "$expected" ] || fail "Checksum mismatch for $package"
echo "Verified $package against SHA256SUMS.txt"

bundle="Herb's Download Manager.app"
target=$dir/$bundle
ditto -x -k "$work/$package" "$work/new"
app=$work/new/$bundle
[ -x "$app/Contents/MacOS/HerbsDownloadManager" ] || fail "Missing app in $package"
xattr -cr "$app"

# Ask only the copy at the installation path to quit. Never force it out.
running=$(osascript -l JavaScript - "$target" <<'JXA'
ObjC.import('AppKit')
function run(argv) {
    const apps = $.NSWorkspace.sharedWorkspace.runningApplications
    for (let i = 0; i < apps.count; i++) {
        const app = apps.objectAtIndex(i)
        if (ObjC.unwrap(app.bundleURL.path) !== argv[0]) continue
        if (!app.terminate) throw Error("Quit the app and try again.")
        return String(app.processIdentifier)
    }
    return ""
}
JXA
)
if [ -n "$running" ]; then
    tries=30
    while kill -0 "$running" 2>/dev/null; do
        [ "$tries" -gt 0 ] || fail "Quit the app and try again"
        sleep 1
        tries=$((tries - 1))
    done
fi

# Both renames stay on the destination volume. Keep the backup if rollback fails.
if [ -e "$target" ]; then
    [ -x "$target/Contents/MacOS/HerbsDownloadManager" ] || fail "Unexpected contents in $target"
    trap '' HUP INT TERM
    mv "$target" "$work/previous.app"
fi
if ! mv "$app" "$target"; then
    if [ -d "$work/previous.app" ]; then
        mv "$work/previous.app" "$target" || { trap - EXIT; fail "Previous app saved in $work"; }
    fi
    fail "Could not install $target"
fi
echo "Installed $found in $target"
if [ -n "$running" ]; then
    echo "Reopening $target"
    open "$target"
fi
}
