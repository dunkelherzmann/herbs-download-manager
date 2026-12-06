#!/bin/sh
# Fetches uBlock Origin's Mozilla-signed .xpi (its GitHub release) for the in-app browser, into
# app/build/browser/ubo.xpi, and checks it is the file approved (its SHA-256). Kept out of git; fetched once.
# To move to a new version: change VERSION and SHA256 (shasum -a 256 the new release's .firefox.signed.xpi).
set -eu
VERSION=1.77.4
SHA256=5ffd52b863d5a02a639423e90252f7a7f8866c5599e360970f4d1f69dfc4b74a
out="$(dirname "$0")/../app/build/browser/ubo.xpi"
mkdir -p "$(dirname "$out")"
# sha256sum where there is one (Linux, Windows' Git sh, which has no shasum), else the Mac's shasum.
sha256() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }
ok() { [ -f "$1" ] && [ "$(sha256 "$1")" = "$SHA256" ]; }
ok "$out" && exit 0
curl -fsSL -o "$out.part" "https://github.com/gorhill/uBlock/releases/download/$VERSION/uBlock0_$VERSION.firefox.signed.xpi"
if ! ok "$out.part"; then
    rm -f "$out.part"
    echo "uBlock Origin $VERSION's .xpi doesn't match its SHA-256: not used" >&2
    exit 1
fi
mv "$out.part" "$out"
