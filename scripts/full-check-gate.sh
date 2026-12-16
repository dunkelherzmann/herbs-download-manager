#!/bin/sh
# Installs and releases need a full check (trial T6, 2026-12-07): `CHECK_FULL=1 scripts/check.sh` passing on every
# machine at the commit being built. Each change is checked on the Mac alone, and only where its diff touches;
# a full check before each install or release proves all three machines on
# exactly what goes out.
#
#   scripts/full-check-gate.sh [--rev REV] [DIR]
#
# Exit 0 when REV (default: DIR's HEAD; DIR defaults to this checkout) or its nearest first-parent ancestor with a full
# pass differs from it only in docs/, design/, bugs.d/, enhancements.d/ or top-level .md files (not
# THIRD-PARTY-NOTICES.md, which ships in the app). A full pass is recorded by check.sh as refs/checks/full/<tree> on
# origin (the Mac's local trunk) and in the Linux and Windows clones themselves (sent over the local network; their
# origin is GitHub, which gets nothing until a release), so this reads both: DIR's own refs and origin's. Without --rev, DIR must have no
# uncommitted changes to tracked files (the build would include them). Exit 1 otherwise, saying what to run.
# HDM_INSTALL_UNCHECKED="reason" lets one install go without it; the reason is printed.
set -u
REV=""
if [ "${1:-}" = --rev ]; then REV=$2; shift 2; fi
DIR="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
if [ -n "${HDM_INSTALL_UNCHECKED:-}" ]; then
    echo "full-check-gate: going ahead without a full check: $HDM_INSTALL_UNCHECKED" >&2
    exit 0
fi
ASK="run CHECK_FULL=1 scripts/check.sh on that commit's branch first (it records a full pass for installs and releases)"
if [ -z "$REV" ]; then
    if [ -n "$(git -C "$DIR" status --porcelain --untracked-files=no)" ]; then
        echo "full-check-gate: uncommitted changes in $DIR: an install builds only a committed, fully checked commit" >&2
        exit 1
    fi
    REV=HEAD
fi
HEAD_SHA="$(git -C "$DIR" rev-parse --verify "$REV^{commit}")" || { echo "full-check-gate: no commit $REV" >&2; exit 1; }
OWN="$(git -C "$DIR" for-each-ref --format='%(objectname)	%(refname)' refs/checks/full)"
# An origin out of reach (GitHub, on a worker offline) is no reason to refuse while the clone holds records itself.
REFS="$(git -C "$DIR" ls-remote origin 'refs/checks/full/*')" || {
    [ -n "$OWN" ] || { echo "full-check-gate: can't read the full checks recorded on origin, and $DIR holds none" >&2; exit 1; }
    REFS=""; }
REFS="$OWN
$REFS"
for c in $(git -C "$DIR" rev-list --first-parent -n 100 "$HEAD_SHA"); do
    t="$(git -C "$DIR" rev-parse "$c^{tree}")"
    printf '%s\n' "$REFS" | grep -q "	refs/checks/full/$t\$" || continue
    code="$(git -C "$DIR" diff --name-only --no-renames "$c" "$HEAD_SHA" \
        | grep -v -E '^(docs|design|bugs\.d|enhancements\.d)/|^[^/]+\.md$' ; \
        git -C "$DIR" diff --name-only --no-renames "$c" "$HEAD_SHA" | grep -x 'THIRD-PARTY-NOTICES.md')"
    if [ -n "$code" ]; then
        echo "full-check-gate: the last full check (at $(printf '%.9s' "$c")) is older than code changed since" \
            "($(printf '%s\n' "$code" | head -5 | tr '\n' ' ' | sed 's/ $//')): $ASK" >&2
        exit 1
    fi
    echo "full-check-gate: full check passed at $(printf '%.9s' "$c")$([ "$c" = "$HEAD_SHA" ] || echo ", only docs changed since")"
    exit 0
done
echo "full-check-gate: no full check of $(printf '%.9s' "$HEAD_SHA") or the commits before it: $ASK" >&2
exit 1
