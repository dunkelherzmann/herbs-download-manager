#!/bin/sh
# Builds the egui app's Linux packages on the Linux machine (SPECIFICATION.md §1): a Flatpak and one binary.
#   app/scripts/build-linux.sh --test-flatpak   builds and installs a test copy as org.herbsdownloadmanager.app.EguiTest,
#                                               its list in ~/.cache/hdm-egui-flatpak-test (never his app or list)
#   app/scripts/build-linux.sh --binary DIR     writes DIR/herbs-download-manager-<version>-linux-x86_64.tar.gz: the app
#                                               and hdm, built in the GNOME 49 SDK, needing only glibc
#                                               (2.39 or later at 1bb07c2; it prints the version)
# Needs org.flatpak.Builder, org.gnome.Sdk//49 and org.freedesktop.Sdk.Extension.rust-stable//25.08.
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="$(sh "$ROOT/scripts/version.sh")"
printf '%s\n' "$VERSION" > "$ROOT/version.txt"
case "${1:-}" in
--test-flatpak)
    ID=org.herbsdownloadmanager.app.EguiTest
    DATA="$HOME/.cache/hdm-egui-flatpak-test"
    mkdir -p "$DATA/data" "$DATA/dl"
    WORK="$ROOT/app/packaging/linux/.build"
    mkdir -p "$WORK"
    # The shipped manifest with the test copy's id and its own list and downloads folder.
    sed -e "s/^id: .*/id: $ID/" -e "s#sh linux/install.sh /app#sh app/packaging/linux/install.sh /app $ID#" \
        -e "s#^  - --share=ipc#  - --share=ipc\n  - --env=HD_DATA_DIR=$DATA/data\n  - --env=HD_DOWNLOADS_DIR=$DATA/dl#" \
        -e "s#path: \.\.#path: $ROOT#" -e 's#^          - target$#          - target\n          - app/packaging/linux/.build#' \
        "$ROOT/linux/org.herbsdownloadmanager.app.yml" > "$WORK/$ID.yml"
    cd "$WORK"
    flatpak run org.flatpak.Builder --state-dir="$WORK/state" --disable-rofiles-fuse --user --install --force-clean build "$ID.yml"
    flatpak run --command=herbs-download-manager "$ID" --self-check
    printf 'Installed %s (%s)\n' "$ID" "$VERSION"
    ;;
--binary)
    OUT="${2:?--binary needs a folder}"
    mkdir -p "$OUT"
    flatpak run --filesystem=home --share=network --command=sh org.gnome.Sdk//49 -c "export PATH=/usr/lib/sdk/rust-stable/bin:\$PATH CARGO_TARGET_DIR=\$HOME/.cache/hdm-egui-sdk-target; cd '$ROOT' && cargo build --release -p hdm-app -p hd-core --bin herbs-download-manager --bin hdm"
    T="$HOME/.cache/hdm-egui-sdk-target/release"
    NAME="herbs-download-manager-$VERSION-linux-x86_64"
    rm -rf "$OUT/$NAME"; mkdir -p "$OUT/$NAME"
    cp "$T/herbs-download-manager" "$T/hdm" "$ROOT/LICENSE" "$OUT/$NAME/"
    strip "$OUT/$NAME/herbs-download-manager" "$OUT/$NAME/hdm"
    tar -C "$OUT" -czf "$OUT/$NAME.tar.gz" "$NAME"
    "$OUT/$NAME/herbs-download-manager" --self-check
    printf 'Wrote %s (needs glibc %s or later)\n' "$OUT/$NAME.tar.gz" "$(objdump -T "$OUT/$NAME/herbs-download-manager" | grep -o 'GLIBC_[0-9.]*' | sort -V | tail -1)"
    ;;
*) echo "usage: $0 --test-flatpak | --binary DIR" >&2; exit 2 ;;
esac
