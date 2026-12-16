#!/bin/sh
# Signs a release's files with minisign, so the app can tell an update is ours (docs/self-update.md, "The
# signature"; SPECIFICATION.md Part II §18). scripts/release.sh runs it on the Mac, for every file it publishes, the
# Windows files GitHub's runner built among them: they are signed here after they are downloaded.
#   scripts/release-sign.sh --check KEYS          the secret key is here and is one of the public keys in KEYS
#   scripts/release-sign.sh KEYS DIR FILE...      writes DIR/FILE.minisig for each FILE, then reads each back with
#                                                 the public key: it must pass and name its file
# KEYS is the folder of public keys the app is built with (app/src/update/keys). The secret key is
# ~/.config/herbs-download-manager/update-signing-1.key (HDM_UPDATE_KEY names another): on dunkelherzmann's Mac only, beside
# the Android release key, readable by him alone, and never in git, on GitHub, in a log or in a message. It has no
# password, as nobody is there to type one; its folder's backup is what guards against losing it. Nothing here
# prints it. Needs minisign (brew install minisign).
set -eu
KEY="${HDM_UPDATE_KEY:-$HOME/.config/herbs-download-manager/update-signing-1.key}"
fail() { echo "release-sign.sh: $1" >&2; exit 1; }
CHECK=0
if [ "${1:-}" = "--check" ]; then CHECK=1; shift; fi
KEYS="${1:-}"
[ -d "$KEYS" ] || fail "no folder of public keys at '$KEYS'"
shift
command -v minisign >/dev/null 2>&1 || fail "minisign isn't installed (brew install minisign)"
[ -f "$KEY" ] || fail "no signing key at $KEY (docs/self-update.md, The signature)"
case "$KEY" in /*) ;; *) KEY="$PWD/$KEY" ;; esac
MODE="$(stat -f %Lp "$KEY" 2>/dev/null || stat -c %a "$KEY")"
case "$MODE" in 600 | 400) ;; *) fail "$KEY can be read by others (mode $MODE): chmod 600 it" ;; esac
TMP="$(mktemp -d "${TMPDIR:-/tmp}/hdm-sign.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
# The key's public half, to find which of the app's keys it is. A key with a password would ask for it: no input.
minisign -R -s "$KEY" -p "$TMP/key.pub" </dev/null >/dev/null 2>&1 || fail "$KEY isn't a minisign secret key without a password"
MINE="$(sed -n 2p "$TMP/key.pub")"
PUB=""
for pub in "$KEYS"/*.pub; do
    [ -f "$pub" ] || continue
    # Kept as a copy: the files are signed from inside their own folder, where a relative KEYS leads nowhere.
    if [ "$(sed -n 2p "$pub")" = "$MINE" ]; then PUB="$(basename "$pub" .pub)"; cp "$pub" "$TMP/app.pub"; fi
done
[ -n "$PUB" ] || fail "the key at $KEY isn't one the app carries ($KEYS): no copy would take an update signed with it"
[ "$CHECK" = 1 ] && exit 0

DIR="${1:-}"
[ -d "$DIR" ] || fail "no folder of release files at '$DIR'"
shift
[ $# -gt 0 ] || fail "no files to sign"
cd "$DIR"
for file in "$@"; do
    [ -f "$file" ] || fail "$DIR/$file isn't there to sign"
    case "$file" in */*) fail "$file: sign files by name, in their folder (the signature names the file)" ;; esac
    rm -f "$file.minisig"
    minisign -S -s "$KEY" -x "$file.minisig" -m "$file" </dev/null >/dev/null 2>&1 || fail "$file couldn't be signed"
    # As the app reads it: the key's signature on the file, and the file's own name in the signed words.
    SAID="$(minisign -V -Q -p "$TMP/app.pub" -x "$file.minisig" -m "$file" 2>/dev/null)" || fail "$file's new signature doesn't pass with $PUB"
    printf '%s\n' "$SAID" | tr '\t' '\n' | grep -q -x -F "file:$file" || fail "$file's signature doesn't name it"
done
echo "signed: $# files with $PUB"
