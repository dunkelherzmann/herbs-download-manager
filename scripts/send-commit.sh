#!/bin/sh
# Sends a commit from this checkout to a worker machine's herbs-download-manager clone over the local network, as REF
# there, through Master Control (mc-exec): the workers' own origin is GitHub, whose copy lags the Mac's local trunk and
# gets nothing until a release (dunkelherzmann, 2026-12-13: the machines share code over the LAN, never through GitHub).
#
#   scripts/send-commit.sh MACHINE SHA REF [--windows]
#
# Asks the clone which commits it holds, bundles SHA without those the Mac has too (git bundle, usually a few MB), copies
# the bundle there (mc-exec --put) and fetches it into REF. A clone that already holds SHA only gets REF set. --windows:
# the machine runs cmd. Exits 0 once REF names SHA there; otherwise prints why and exits 1. Measured 2026-12-13 on 59
# commits: 0.9 s to Linux, against 0.8 s (Linux) and 3.3 s (Windows) for a git push over ssh, which Master Control's
# rule (ssh only for Unison) and the Linux VM lane (no ssh) left out. scripts/check.sh sends the commit under test as
# refs/checks/run/<commit>-<pid>, and a full pass as refs/checks/full/<tree> for the workers' install gates.
set -u
[ $# -ge 3 ] || { echo "usage: scripts/send-commit.sh MACHINE SHA REF [--windows]" >&2; exit 2; }
machine=$1 sha=$2 ref=$3
root="$(cd "$(dirname "$0")/.." && pwd)"
name="hdm-send-$(printf '%.12s' "$sha")-$$.bundle"
if [ "${4:-}" = --windows ]; then
    repo='"%USERPROFILE%\Projects\herbs-download-manager"' there="\"%USERPROFILE%\\$name\"" put="~/$name" drop="del /q"
else
    repo='~/Projects/herbs-download-manager' there="~/$name" put="~/$name" drop="rm -f"
fi
sha="$(git -C "$root" rev-parse --verify -q "$sha^{commit}")" || { echo "send-commit: no commit $2 here" >&2; exit 1; }
tips="$(mc-exec "$machine" "git -C $repo for-each-ref \"--format=%(objectname)\" refs/heads refs/remotes refs/checks")" \
    || { echo "send-commit: can't read the clone's commits on $machine" >&2; exit 1; }
# The bundle leaves out what the clone holds and the Mac knows; with none in common it carries the whole history.
basis="$(printf '%s\n' "$tips" | tr -d '\r' | grep -E '^[0-9a-f]{40}$' \
    | git -C "$root" cat-file --batch-check='%(objectname) %(objecttype)' | awk '$2 == "commit" { print "^" $1 }')"
tmp="refs/checks/send/$(printf '%.12s' "$sha")-$$"
local_file="${TMPDIR:-/tmp}/$name"
trap 'git -C "$root" update-ref -d "$tmp" 2>/dev/null; rm -f "$local_file"' EXIT
trap 'exit 1' TERM INT HUP  # a stop still runs the EXIT trap's cleanup
git -C "$root" update-ref "$tmp" "$sha" || exit 1
if made="$(printf '%s\n%s\n' "$tmp" "$basis" | git -C "$root" bundle create -q "$local_file" --stdin 2>&1)"; then
    mc-exec "$machine" --put "$local_file" "$put" >/dev/null || {
        mc-exec "$machine" "$drop $there" >/dev/null 2>&1  # a copy cut short
        echo "send-commit: can't copy the bundle to $machine" >&2; exit 1; }
    mc-exec "$machine" "git -C $repo fetch -q $there +$tmp:$ref" ; got=$?
    mc-exec "$machine" "$drop $there" >/dev/null 2>&1
    [ $got = 0 ] || { echo "send-commit: $machine couldn't fetch the bundle into $ref" >&2; exit 1; }
else
    # An empty bundle: the clone holds the commit already.
    case "$made" in *"empty bundle"*) ;; *) printf '%s\n' "$made" >&2; echo "send-commit: no bundle of $sha" >&2; exit 1 ;; esac
    mc-exec "$machine" "git -C $repo update-ref $ref $sha" || { echo "send-commit: can't set $ref on $machine" >&2; exit 1; }
fi
