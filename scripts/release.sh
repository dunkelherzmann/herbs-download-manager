#!/bin/sh
# Makes a release of Herb's Download Manager from the commit origin/main is at (2026-11-10: "Create
# releases for HDM"). Run on the Mac; Linux builds on the Linux machine, driven through Master Control (mc-exec), and
# Windows on GitHub's Windows runner (.github/workflows/release-windows.yml, started here for the same commit).
#   scripts/release.sh             builds the eight files into dist/release-<version>/ and checks each one
#   scripts/release.sh --publish   then tags v<version> on GitHub and creates the release with them, marked Latest,
#                                  and copies the APK to my NAS (scripts/nas-apk.sh)
# Files: Herbs-Download-Manager-<version>-macOS.zip (the .app, ad-hoc signed, not notarized),
# …-Linux.flatpak (a bundle that installs the GNOME runtime from Flathub), …-Linux-x86_64.tar.gz (the portable binary:
# the app, hdm and hdm-pages, needing only glibc), …-Windows-Setup.exe (the installer, not
# code-signed), install-macos.sh, install-linux.sh, install-windows.ps1 (installs it as administrator without SmartScreen's warning; its name never changes,
# so releases/latest/download/install-windows.ps1 always finds the newest; Windows has no portable copy),
# …-Android.apk (the phone app for arm64, Android 8 or later, built here and signed with the release key in
# ~/.config/herbs-download-manager/android-release.jks, which is on this Mac only and never in git; the APK must carry
# the certificate android/release-cert.sha256 names, or nothing is published: a phone takes an update only from the
# key its copy came with), and
# Herbs-DM-extension-<extension version>.zip; SHA256SUMS.txt has a line for each (docs/self-update.md).
# Every one of them, SHA256SUMS.txt too, is published with its minisign signature (<file>.minisig), made here by
# scripts/release-sign.sh with the key in ~/.config/herbs-download-manager/update-signing-1.key, which is on this Mac
# only and never in git or on GitHub: the app takes an update only with it (docs/self-update.md, "The signature").
# The Windows files are signed here too, once GitHub's runner has built them. Without the key, or with one the
# commit's app doesn't carry, nothing is built.
# Every build runs in a throwaway worktree of that commit, so no checkout changes and my running copies are
# never touched. The notes are scripts/release-notes.md with VERSION and EXTENSION filled in.
# HDM_RELEASE_REF=origin/BRANCH builds a pushed branch instead, to try the files before merging (never with --publish).
# Before it builds main it folds the tracker fragments merged PRs left in bugs.d/ and enhancements.d/ (tracker-fold.py
# settle, from my ~/.agents library: a PR it lands on main), and builds nothing if that fails or has to wait.
# Needs gh signed in to GitHub with rights to start workflows.
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# The Linux machine, by its Master Control name (`mctl machines`): linux, or another from the environment or an
# untracked scripts/hosts.env (HDM_LINUX_HOST=name) in this checkout or the main one.
for hosts in "$ROOT/scripts/hosts.env" "$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)/../scripts/hosts.env"; do
    if [ -f "$hosts" ]; then . "$hosts"; break; fi
done
LINUX_MACHINE="${HDM_LINUX_HOST:-linux}"
REPO=dunkelherzmann/herbs-download-manager
PUBLISH=0
[ "${1:-}" = "--publish" ] && PUBLISH=1
REF="${HDM_RELEASE_REF:-origin/main}"
if [ "$PUBLISH" = 1 ] && [ "$REF" != "origin/main" ]; then echo "release.sh: only main is published" >&2; exit 2; fi
# The fold is a merge, so it raises the version: it goes before main is read. A branch being tried folds nothing.
if [ "$REF" = "origin/main" ]; then
    python3 "$HOME/.agents/library/owner-preferences/scripts/tracker-fold.py" settle "$ROOT" \
        || { echo "release.sh: the trackers aren't settled (see above); nothing built" >&2; exit 1; }
fi
git -C "$ROOT" fetch -q origin
COMMIT="$(git -C "$ROOT" rev-parse "$REF")"
# A release ships only a commit with a full check on all three machines (scripts/full-check-gate.sh).
if [ "$PUBLISH" = 1 ]; then sh "$ROOT/scripts/full-check-gate.sh" --rev "$COMMIT" "$ROOT" || exit 1; fi
if [ "$REF" = "origin/main" ]; then
    FILES="$(git -C "$ROOT" ls-tree -r --name-only "$COMMIT" -- bugs.d enhancements.d)"
    # Only what settle folds: a .md right in either folder.
    LEFT="$(printf '%s\n' "$FILES" | grep -E '^(bugs|enhancements)\.d/[^/]+\.md$' || true)"
    [ -z "$LEFT" ] || { echo "release.sh: main still has unfolded fragments, run it again: $LEFT" >&2; exit 1; }
fi
# Named by path, not with -t: the Mac's mktemp -t ignores TMPDIR. The whole folder goes at the end, however the run
# ends: removing only the worktree in it left an empty hdm-release.* behind every run (2026-12-06).
WORK="$(mktemp -d "${TMPDIR:-/tmp}/hdm-release.XXXXXX")"
WT="$WORK/wt"
cleanup() { git -C "$ROOT" worktree remove --force "$WT" 2>/dev/null || true; rm -rf "$WORK"; }
trap cleanup EXIT
git -C "$ROOT" worktree add -q --detach "$WT" "$COMMIT"
VERSION="$(sh "$WT/scripts/version.sh")"
EXT="$(sed -n 's/^ *"version": *"\([^"]*\)".*/\1/p' "$WT/extension/manifest.json" | head -1)"
# The public keys this commit's app is built with; the signing key must be one of them, checked before the builds.
KEYS="$WT/app/src/update/keys"
sh "$WT/scripts/release-sign.sh" --check "$KEYS" || exit 1
OUT="$ROOT/dist/release-$VERSION"
LOGS="$OUT/logs"
mkdir -p "$LOGS"
MAC="Herbs-Download-Manager-$VERSION-macOS.zip"
LIN="Herbs-Download-Manager-$VERSION-Linux.flatpak"
LINPORT="Herbs-Download-Manager-$VERSION-Linux-x86_64.tar.gz"
SETUP="Herbs-Download-Manager-$VERSION-Windows-Setup.exe"
PS1="install-windows.ps1"
MACSH="install-macos.sh"
LINSH="install-linux.sh"
APK="Herbs-Download-Manager-$VERSION-Android.apk"
EXTZIP="Herbs-DM-extension-$EXT.zip"
# Every file the release publishes, each with its line in SHA256SUMS.txt.
ASSETS="$MAC $LIN $LINPORT $SETUP $PS1 $MACSH $LINSH $APK $EXTZIP"
echo "Release $VERSION from $(git -C "$ROOT" log -1 --format='%h %s' "$COMMIT")"

# Linux and Windows build at the same time as the Mac.
# Master Control copies files by absolute path, so first the Linux machine's home folder.
LIN_HOME="$(mc-exec "$LINUX_MACHINE" 'echo $HOME')"
[ -n "$LIN_HOME" ] || { echo "release.sh: Master Control can't reach $LINUX_MACHINE" >&2; exit 1; }
mc-exec "$LINUX_MACHINE" "set -e; cd ~/Projects/herbs-download-manager && git fetch -q origin && rm -rf ~/Projects/wt-hdm-release && git worktree prune && git worktree add -q --detach ~/Projects/wt-hdm-release $COMMIT && cd ~/Projects/wt-hdm-release && sh linux/scripts/build-linux.sh --bundle ~/$LIN && sh scripts/version-check.sh $VERSION linux/.build/build/files/bin/herbs-download-manager linux/.build/build/files/bin/hdm && sh linux/scripts/build-linux.sh --portable ~/$LINPORT && cd ~/Projects/herbs-download-manager && git worktree remove --force ~/Projects/wt-hdm-release" >"$LOGS/linux.log" 2>&1 &
LINUX=$!
# The workflow runs from the branch's copy of it and checks out COMMIT; the run is found by the name it's given.
# The name ends in random letters nobody can guess before the run exists, and the oldest run of that name is taken:
# the files it gives are signed here, so no other run may pass for it.
REQUEST="$VERSION-$(date +%Y%m%d-%H%M%S)-$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')"
windows_release() {
    gh workflow run release-windows.yml --repo "$REPO" --ref "${REF#origin/}" -f commit="$COMMIT" -f request="$REQUEST" || return 1
    run=""
    for _ in $(seq 60); do
        run="$(gh run list --repo "$REPO" --workflow release-windows.yml --event workflow_dispatch --limit 20 \
            --json databaseId,displayTitle --jq ".[] | select(.displayTitle == \"Windows release $REQUEST\") | .databaseId" | tail -1)"
        [ -n "$run" ] && break
        sleep 5
    done
    [ -n "$run" ] || { echo "the workflow run didn't appear"; return 1; }
    echo "https://github.com/$REPO/actions/runs/$run"
    gh run watch "$run" --repo "$REPO" --exit-status --interval 30 >/dev/null || return 1
    gh run download "$run" --repo "$REPO" -n windows-release -D "$OUT"
}
rm -f "$OUT/$SETUP" "$OUT/$PS1"
windows_release >"$LOGS/windows.log" 2>&1 &
WINDOWS=$!
echo "windows: building on GitHub Actions (see $LOGS/windows.log for the run's address)"

failed=0
if "$WT/macos/scripts/build-mac.sh" --zip >"$LOGS/mac.log" 2>&1; then
    cp "$WT/dist/$MAC" "$OUT/"
    # The zip opens to the app, and the app inside starts and passes its self-check.
    CHECK="$(mktemp -d -t hdm-release-check)"
    ditto -x -k "$OUT/$MAC" "$CHECK"
    codesign --verify --strict "$CHECK/Herb's Download Manager.app" \
        && [ -s "$CHECK/Herb's Download Manager.app/Contents/Resources/THIRD-PARTY-NOTICES.md" ] \
        && "$CHECK/Herb's Download Manager.app/Contents/MacOS/HerbsDownloadManager" --self-check >>"$LOGS/mac.log" 2>&1 \
        && "$WT/scripts/version-check.sh" "$VERSION" "$CHECK/Herb's Download Manager.app/Contents/MacOS/HerbsDownloadManager" \
            "$CHECK/Herb's Download Manager.app/Contents/MacOS/hdm" >>"$LOGS/mac.log" 2>&1 \
        && [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$CHECK/Herb's Download Manager.app/Contents/Info.plist")" = "${VERSION%%+*}" ] \
        && echo "mac: $MAC" || { echo "mac: the zipped app failed its check (see $LOGS/mac.log)"; failed=1; }
    rm -rf "$CHECK"
else
    echo "mac: build failed (see $LOGS/mac.log)"; failed=1
fi
if wait $LINUX && mc-exec "$LINUX_MACHINE" --get "$LIN_HOME/$LIN" "$OUT/$LIN" \
    && mc-exec "$LINUX_MACHINE" --get "$LIN_HOME/$LINPORT" "$OUT/$LINPORT"; then
    echo "linux: $LIN, $LINPORT"
else
    echo "linux: build failed (see $LOGS/linux.log)"; failed=1
fi
# Windows' programs are checked inside the installer on GitHub's runner (release-windows.yml); here, the installer.
if wait $WINDOWS && [ -f "$OUT/$SETUP" ] && [ -f "$OUT/$PS1" ]; then
    if "$WT/scripts/version-check.sh" "$VERSION" "$OUT/$SETUP" >>"$LOGS/windows.log" 2>&1; then
        echo "windows: $SETUP, $PS1"
    else
        echo "windows: the installer doesn't say it's $VERSION (see $LOGS/windows.log)"; failed=1
    fi
else
    echo "windows: build failed (see $LOGS/windows.log)"; failed=1
fi
# Android: the release build, which must say the version and carry the release key's certificate (never the debug
# key's, which Gradle falls back to where the key file is missing).
android_release() {
    (cd "$WT/android/app" && . ../scripts/env.sh && ./gradlew -q assembleRelease) || return 1
    built="$WT/android/app/build/outputs/apk/release/herbs-download-manager-release.apk"
    tools="$(. "$WT/android/scripts/env.sh" && ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)"
    want="$(tr -d ' :\n' <"$WT/android/release-cert.sha256" | tr 'A-F' 'a-f')"
    got="$( (. "$WT/android/scripts/env.sh" && "$tools/apksigner" verify --print-certs "$built") \
        | sed -n 's/^Signer #1 certificate SHA-256 digest: //p')"
    [ -n "$got" ] && [ "$got" = "$want" ] || { echo "the APK's certificate is '$got', not the release key's"; return 1; }
    "$tools/aapt2" dump badging "$built" | grep -q "versionName='$VERSION'" || { echo "the APK doesn't say it's $VERSION"; return 1; }
    cp "$built" "$OUT/$APK"
}
rm -f "$OUT/$APK"
if android_release >"$LOGS/android.log" 2>&1; then
    echo "android: $APK"
else
    echo "android: build failed (see $LOGS/android.log)"; failed=1
fi
git -C "$ROOT" archive --format=zip --prefix="Herbs-DM-extension-$EXT/" -o "$OUT/$EXTZIP" "$COMMIT:extension"
echo "extension: $EXTZIP"
sed -e "s/VERSION/$VERSION/g" -e "s/EXTENSION/$EXT/g" "$WT/scripts/release-notes.md" >"$OUT/notes.md"
[ "$failed" = 0 ] || exit 1
cp "$WT/macos/$MACSH" "$WT/linux/$LINSH" "$OUT/"
(cd "$OUT" && shasum -a 256 $ASSETS >SHA256SUMS.txt)
# Each file's signature, read back with the app's public key; a file that can't be signed stops the release.
sh "$WT/scripts/release-sign.sh" "$KEYS" "$OUT" $ASSETS SHA256SUMS.txt || exit 1
SIGNATURES="$(for f in $ASSETS SHA256SUMS.txt; do printf '%s.minisig ' "$f"; done)"

if [ "$PUBLISH" = 1 ]; then
    (cd "$OUT" && gh release create "v$VERSION" --repo "$REPO" --target "$COMMIT" --latest \
        --title "Herb's Download Manager $VERSION" --notes-file notes.md $ASSETS SHA256SUMS.txt $SIGNATURES)
    # The published APK goes to my NAS too (scripts/nas-apk.sh); the release stands whatever happens there.
    sh "$WT/scripts/nas-apk.sh" "$OUT/$APK" "$VERSION" || echo "release.sh: $VERSION is published, but its APK isn't on the NAS (see above)" >&2
fi
