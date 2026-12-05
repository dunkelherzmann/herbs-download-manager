#!/bin/sh
# Mutation testing with cargo-mutants on the Rust core: changes the code in small ways (a `+` to `-`,
# a function body to `Default::default()`) and checks that some test fails. A "missed" mutant is code
# the tests don't really check. Reports only; it doesn't block a merge.
#
#   scripts/mutants.sh            mutants in what this branch changes against BASE
#   scripts/mutants.sh --all      every mutant in the core (slow)
#   scripts/mutants.sh -f FILE    mutants in one file (path relative to the repo root)
#
# MUTANTS_BASE and MUTANTS_JOBS override the base branch and the number of parallel jobs (1 unless set).
# MUTANTS_MEM_GB (4) caps the memory of each build or test process of the run: a mutant can make a test allocate
# without end (one on the MP4 sample bound took the Mac past 139 GB, 2026-12-05), so a watchdog kills any process
# of this run's copies above it and logs it in .build/mutants/memory.log; a killed test counts as caught.
# Results: .build/mutants/mutants.out/ (missed.txt, caught.txt, timeout.txt). Needs
# `cargo install --locked cargo-mutants`.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# One heavy run at a time on the Mac, inside the memory budget (4 GB a job, #110): wait for the mac slot (slot.py).
SLOT="$HOME/.agents/library/herberts-preferences/scripts/slot.py"
if [ -z "${SLOT_HELD:-}" ] && [ -f "$SLOT" ]; then
    SLOT_HELD=1 exec python3 "$SLOT" run mac --gb $(( ${MUTANTS_JOBS:-1} * 4 )) --who "mutants.sh $(git -C "$ROOT" branch --show-current)" -- sh "$ROOT/scripts/mutants.sh" "$@"
fi
cd "$ROOT" || exit 2
PACKAGE="hd-core"
BASE="${MUTANTS_BASE:-origin/main}"
OUT="$ROOT/.build/mutants"
mkdir -p "$OUT"
PATH="$HOME/.cargo/bin:$PATH"
if ! cargo mutants --version >/dev/null 2>&1; then
    echo "mutants: cargo-mutants isn't installed; run: cargo install --locked cargo-mutants"
    exit 2
fi
# One job by default: each job copies the tree and runs the tests, and parallel jobs beside the Android emulator took
# the Mac past the 24 GB Herbert allows a run (2026-12-05). It takes about 70 s a mutant.
COMMON="--package $PACKAGE --output $OUT --no-shuffle --timeout-multiplier 3 --jobs ${MUTANTS_JOBS:-1}"
CAP_KB=$(( ${MUTANTS_MEM_GB:-4} * 1048576 ))
case "${1:-}" in
    --all) shift ;;
    -f) ;;
    *)
        git diff "$BASE"...HEAD -- '*.rs' >"$OUT/branch.diff"
        if [ ! -s "$OUT/branch.diff" ]; then
            echo "mutants: no Rust changes against $BASE"
            exit 0
        fi
        set -- --in-diff "$OUT/branch.diff" "$@" ;;
esac
# shellcheck disable=SC2086
set -- $COMMON "$@"
R="$OUT/mutants.out"
rm -rf "$R" "$R.old"
# cargo-mutants copies the tree to $TMPDIR/cargo-mutants-<folder name>-XXXX.tmp; only this run's copies are watched.
COPY="cargo-mutants-$(basename "$ROOT")-"
: >"$OUT/memory.log"
cargo mutants "$@" >"$OUT/run.log" 2>&1 &
run=$!
while kill -0 "$run" 2>/dev/null; do
    # The copy's name goes through the environment, so awk's own command line doesn't match it.
    ps -axo pid=,rss=,command= | CAP="$CAP_KB" COPY="$COPY" awk 'index($0, ENVIRON["COPY"]) && $2 > ENVIRON["CAP"] + 0' |
        while read -r pid kb cmd; do
            kill -9 "$pid" 2>/dev/null &&
                echo "$(date '+%H:%M:%S') killed $pid at $(( kb / 1048576 )) GB: $(echo "$cmd" | cut -c1-200)" >>"$OUT/memory.log"
        done
    sleep 1
done
wait "$run"
code=$?
[ -s "$OUT/memory.log" ] && echo "mutants: $(grep -c . "$OUT/memory.log") process(es) killed above ${MUTANTS_MEM_GB:-4} GB; see .build/mutants/memory.log"
if [ ! -d "$R" ]; then
    grep -q 'No mutants' "$OUT/run.log" && { echo "mutants: nothing to mutate in $PACKAGE's changes"; exit 0; }
fi
count() { n=$(grep -c . "$R/$1" 2>/dev/null); echo "${n:-0}"; }
echo "mutants: $(count caught.txt) caught, $(count missed.txt) missed, $(count timeout.txt) timed out, $(count unviable.txt) unviable"
[ -s "$R/missed.txt" ] && sed 's/^/    missed: /' "$R/missed.txt" | head -20
# cargo-mutants exits 2 when mutants were missed and 3 on timeouts; that's a report, not a failure.
case $code in 0|2|3) exit 0 ;; *) echo "mutants: cargo-mutants failed (exit $code); see .build/mutants/run.log"; tail -5 "$OUT/run.log"; exit 1 ;; esac
