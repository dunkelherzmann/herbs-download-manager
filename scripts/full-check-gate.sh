#!/bin/sh
# Installs and releases need a full check (trial T6, 2026-12-07): `CHECK_FULL=1 scripts/check.sh` passing on every
# machine at the commit being built. Per-PR checks run only build and unit tests on Linux and Windows; their window and
# picture tests run once per merge batch, and a full check before each install or release proves all three machines
# on exactly what goes out.
#
#   scripts/full-check-gate.sh [--rev REV] [DIR]
#
# Exit 0 when REV (default: DIR's HEAD; DIR defaults to this checkout) or its nearest first-parent ancestor with a full
# pass differs from it only in docs/, design/, bugs.d/, enhancements.d/ or top-level .md files (not
# THIRD-PARTY-NOTICES.md, which ships in the app). A full pass is recorded by check.sh on origin as
# refs/checks/full/<tree>, so the Linux and Windows machines read the same record. Without --rev, DIR must have no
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
REFS="$(git -C "$DIR" ls-remote origin 'refs/checks/full/*')" || {
    echo "full-check-gate: can't read the full checks recorded on origin" >&2; exit 1; }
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
