#!/bin/sh
# Builds the app's Linux packages on the Linux machine (SPECIFICATION.md §1), from anywhere in the repository.
#   linux/scripts/build-linux.sh --install        builds the Flatpak and installs it for this user
#                                               (flatpak run org.herbsdownloadmanager.app), like the Mac's /Applications
#   linux/scripts/build-linux.sh --bundle F       writes a single-file Flatpak bundle F, for a release (scripts/release.sh)
#   linux/scripts/build-linux.sh --test-flatpak   builds and installs a test copy as org.herbsdownloadmanager.app.EguiTest,
#                                               its list in ~/.cache/hdm-egui-flatpak-test (never my app or list)
#   linux/scripts/build-linux.sh --portable F     writes F, the portable binary's .tar.gz for a release: the app, hdm and hdm-pages (pages out of sight: WebKitGTK 6.0 where installed),
#                                               built in the GNOME 50 SDK, with LICENSE and THIRD-PARTY-NOTICES.md in
#                                               one folder; they need only glibc, GLIBC_FLOOR or later (the release
#                                               notes promise it), and nothing is written if they need more
# Needs org.flatpak.Builder, org.gnome.Sdk//50 and org.freedesktop.Sdk.Extension.rust-stable//25.08. flatpak-builder
# runs with --disable-rofiles-fuse: since fusermount3 3.18 its rofiles-fuse can't start (2026-11-20).
set -eu
GLIBC_FLOOR=2.39
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="$(sh "$ROOT/scripts/version.sh")"
printf '%s\n' "$VERSION" > "$ROOT/version.txt"
# The date the Flatpak's package information gives the version: the built commit's, today without git history.
DATE="$(git -C "$ROOT" log -1 --format=%cs 2>/dev/null)" || DATE="$(date -u +%F)"
printf '%s\n' "$DATE" > "$ROOT/release-date.txt"
WORK="$ROOT/linux/.build"
mkdir -p "$WORK"
flatpak info --user org.flatpak.Builder >/dev/null 2>&1 || flatpak install --user -y --noninteractive flathub org.flatpak.Builder
# The built Flatpak's package information says this version.
check_metainfo() { sh "$ROOT/scripts/version-check.sh" "$VERSION" "$WORK/build/files/share/metainfo/$1.metainfo.xml"; }
builder() { flatpak run org.flatpak.Builder --state-dir="$WORK/state" --disable-rofiles-fuse "$@"; }
# The shipped manifest, its source the repository itself. The copy is written to $WORK (linux/.build), so the source's
# path is relative to it: flatpak-builder keeps the manifest in the app (/app/manifest.json), and an absolute path
# there would name this machine's home folder.
manifest() { sed -e "s#path: \.\.\$#path: ../..#" "$ROOT/linux/org.herbsdownloadmanager.app.yml" "$@"; }
# A public build must not carry this machine's home folder, which holds my first name: not in the built files, the
# embedded manifest among them, nor in the package information.
no_home() {
    leaks="$(grep -r -l -a -F "$HOME/" "$WORK/build/files" "$WORK/build/metadata" 2>/dev/null || true)"
    [ -z "$leaks" ] || { printf 'build-linux.sh: these still name %s:\n%s\n' "$HOME" "$leaks" >&2; exit 1; }
}
case "${1:-}" in
--install)
    # An install builds only a commit with a full check on all three machines (scripts/full-check-gate.sh).
    sh "$ROOT/scripts/full-check-gate.sh" "$ROOT" || exit 1
    manifest > "$WORK/org.herbsdownloadmanager.app.yml"
    cd "$WORK"
    builder --user --install --force-clean build org.herbsdownloadmanager.app.yml
    check_metainfo org.herbsdownloadmanager.app
    flatpak run --command=herbs-download-manager org.herbsdownloadmanager.app --self-check
    printf 'Installed org.herbsdownloadmanager.app (%s)\n' "$VERSION"
    sh "$ROOT/scripts/extension-to-folder.sh"
    ;;
--bundle)
    BUNDLE="${2:?--bundle needs a file to write}"
    manifest > "$WORK/org.herbsdownloadmanager.app.yml"
    cd "$WORK"
    rm -rf release-repo
    builder --force-clean --repo=release-repo build org.herbsdownloadmanager.app.yml
    check_metainfo org.herbsdownloadmanager.app
    no_home
    # The built app's --self-check, in the build folder's sandbox (flatpak-builder's --run can't start rofiles-fuse).
    out="$(flatpak build build sh -c 'herbs-download-manager --self-check && echo SELF-CHECK-PASSED' 2>&1 || true)"
    printf '%s\n' "$out" | grep -v SELF-CHECK-PASSED || true
    printf '%s\n' "$out" | grep -q SELF-CHECK-PASSED || { echo "build-linux.sh: the self-check failed" >&2; exit 1; }
    flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo release-repo "$BUNDLE" org.herbsdownloadmanager.app
    rm -rf release-repo
    printf 'Bundled %s (%s)\n' "$BUNDLE" "$VERSION"
    ;;
--test-flatpak)
    ID=org.herbsdownloadmanager.app.EguiTest
    DATA="$HOME/.cache/hdm-egui-flatpak-test"
    mkdir -p "$DATA/data" "$DATA/dl"
    # The shipped manifest with the test copy's id and its own list and downloads folder.
    manifest -e "s/^id: .*/id: $ID/" -e "s#sh linux/install.sh /app#sh linux/install.sh /app $ID#" \
        -e "s#^  - --share=ipc#  - --share=ipc\n  - --env=HD_DATA_DIR=$DATA/data\n  - --env=HD_DOWNLOADS_DIR=$DATA/dl#" > "$WORK/$ID.yml"
    cd "$WORK"
    builder --user --install --force-clean build "$ID.yml"
    check_metainfo "$ID"
    flatpak run --command=herbs-download-manager "$ID" --self-check
    printf 'Installed %s (%s)\n' "$ID" "$VERSION"
    ;;
--portable)
    ARCHIVE="${2:?--portable needs a file to write}"
    # Panic messages keep the source paths: name the toolchain and this checkout without the home folder.
    flatpak run --filesystem=home --share=network --command=sh org.gnome.Sdk//50 -c "export PATH=/usr/lib/sdk/rust-stable/bin:\$PATH CARGO_TARGET_DIR=\$HOME/.cache/hdm-egui-sdk-target RUSTFLAGS=\"--remap-path-prefix=\$HOME/.cargo=/cargo --remap-path-prefix=\$HOME/.rustup=/rustup --remap-path-prefix=$ROOT=/build\"; cd '$ROOT' && cargo build --release -p hdm-app -p hd-core --bin herbs-download-manager --bin hdm && cargo build --release --manifest-path app/pages/Cargo.toml --target-dir \$CARGO_TARGET_DIR"
    T="$HOME/.cache/hdm-egui-sdk-target/release"
    NAME="herbs-download-manager-$VERSION"
    rm -rf "$WORK/portable"; mkdir -p "$WORK/portable/$NAME"
    cp "$T/herbs-download-manager" "$T/hdm" "$T/hdm-pages" "$ROOT/LICENSE" "$ROOT/THIRD-PARTY-NOTICES.md" "$WORK/portable/$NAME/"
    strip "$WORK/portable/$NAME/herbs-download-manager" "$WORK/portable/$NAME/hdm" "$WORK/portable/$NAME/hdm-pages"
    # A public build must not carry this machine's home folder, which holds my first name (panic messages keep source paths).
    for bin in herbs-download-manager hdm hdm-pages; do
        if grep -q -a -F "$HOME/" "$WORK/portable/$NAME/$bin"; then
            echo "build-linux.sh: $bin still names $HOME; the paths are not remapped" >&2
            exit 1
        fi
    done
    sh "$ROOT/scripts/version-check.sh" "$VERSION" "$WORK/portable/$NAME/herbs-download-manager" "$WORK/portable/$NAME/hdm"
    "$WORK/portable/$NAME/herbs-download-manager" --self-check
    # The newest glibc any of the programs asks for, against the floor.
    GLIBC="$(objdump -T "$WORK/portable/$NAME/herbs-download-manager" "$WORK/portable/$NAME/hdm" "$WORK/portable/$NAME/hdm-pages" | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -V | tail -1)"
    [ -n "$GLIBC" ] || { echo "build-linux.sh: objdump found no glibc version the programs need" >&2; exit 1; }
    [ "$(printf '%s\n%s\n' "$GLIBC" "$GLIBC_FLOOR" | sort -V | tail -1)" = "$GLIBC_FLOOR" ] \
        || { echo "build-linux.sh: the programs need glibc $GLIBC, newer than the $GLIBC_FLOOR the release notes promise" >&2; exit 1; }
    mkdir -p "$(dirname "$ARCHIVE")"
    tar -C "$WORK/portable" -czf "$ARCHIVE" "$NAME"
    rm -rf "$WORK/portable"
    printf 'Wrote %s (%s, needs glibc %s or later)\n' "$ARCHIVE" "$VERSION" "$GLIBC"
    ;;
*) echo "usage: $0 --install | --bundle FILE | --test-flatpak | --portable FILE" >&2; exit 2 ;;
esac
