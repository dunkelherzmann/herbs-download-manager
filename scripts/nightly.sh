#!/bin/sh
# The full gates, run nightly by launchd and by hand before a release (two gate tiers, 2026-12-12: each PR gets
# check.sh's change tier and one review pass; everything else waits for this).
#
#   scripts/nightly.sh             the gates on origin/main, unless they already passed at that commit
#   scripts/nightly.sh --install   writes and loads the launchd job (NIGHTLY_HOUR, 3 by default), from this checkout
#
# No model runs here. On origin/main, in a detached worktree of its own (NIGHTLY_WT, ~/Projects/wt-hdm-nightly):
# 1. the full check on the Mac, Linux and Windows (CHECK_FULL=1 scripts/check.sh main), which records
#    refs/checks/full/<tree> for installs and releases;
# 2. the Android suite on the phone (the emulator when the phone is busy): android/scripts/main-android.py run in its
#    slot, whose result lands in the agent queue's main-android.json. A pass recorded at this commit, or at an earlier
#    one with nothing since that the Android tests cover, holds and nothing runs;
# 3. mutants on the day's diff (scripts/mutants.sh against the last nightly's commit, else main a day ago), on the Mac
#    only (MUTANTS_REMOTE=0: its worker lanes need a branch); a missed mutant counts as a failure. Skipped when a gate
#    above failed: on 2026-12-13 the check failed at 04:45 and mutants still ran until past 20:00;
# 4. the Designer on changed windows: window pictures changed since then (app/tests/snapshots/) put one line in the
#    queue asking for a Designer pass, the one step that needs a model.
# Any failure writes ONE line to the agent queue's herbs-download-manager.md, naming each failed gate and the logs
# (QUEUE_DIR/logs/nightly-hdm-DATE/), and shows a notification banner on the Mac; the exit status is then 1.
# The last run's commit and result are in QUEUE_DIR/nightly-herbs-download-manager.txt; one run at a time.
#
# Estimates (dunkelherzmann, 2026-12-13: estimates exist to catch a hang and fix it on the fly). Stages 1-3 each get one
# from this script's own past nights: the 90% quantile of the stage's last 10 finished runs (stages.tsv in each
# night's logs: stage, seconds, finished 1, 0 or s for stopped), as slot.py does, else a default (check 150, android
# 120, mutants 240 minutes), never under 20 minutes, and doubled for each night in a row that stopped the stage (as
# slot.py doubles a limit after a stop): a bigger day's diff than ten small ones would otherwise be stopped every
# night, since a stopped run never raises the quantile. Each stage runs in its own process group and is stopped at 3x its estimate (TERM,
# KILL 30 s later), which counts as its failure. The running stage, its start and estimate are in the lock folder's
# `stage` file. NIGHTLY_EST ("check=SECONDS ...") sets estimates as they are (the test).
# A worker that didn't answer (Linux or Windows FAILED as unreachable): the check run of 2026-12-13 04:45 failed with
# "No route to host" though both answered later. Master Control is asked again; one still silent gets a Wake-on-LAN
# packet (its hardware address is kept in QUEUE_DIR/nightly-worker-macs.txt from nights it answered); either way it
# gets up to 5 minutes, then check.sh --only reruns the machines that answer, once. Each step says why in the log.
# MCTL and NIGHTLY_WOL stand in for mctl and the packet (the test).
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$(git -C "$HERE" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)"
QUEUE="${QUEUE_DIR:-$HOME/Library/Application Support/agent-queue}"
SLOT="${SLOT_PY:-$HOME/.agents/library/owner-preferences/scripts/slot.py}"
WT="${NIGHTLY_WT:-$HOME/Projects/wt-hdm-nightly}"
STATE="$QUEUE/nightly-herbs-download-manager.txt"
LABEL=org.dunkelherzmann.hdm-nightly

if [ "${1:-}" = --install ]; then
    plist="$HOME/Library/LaunchAgents/$LABEL.plist"
    mkdir -p "$HOME/Library/LaunchAgents" "$QUEUE/logs"
    cat >"$plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>$LABEL</string>
  <key>ProgramArguments</key>
  <array>
    <string>/bin/sh</string>
    <string>$REPO/scripts/nightly.sh</string>
  </array>
  <key>EnvironmentVariables</key>
  <dict>
    <key>PATH</key>
    <string>$HOME/.cargo/bin:$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin</string>
  </dict>
  <key>StartCalendarInterval</key>
  <dict>
    <key>Hour</key>
    <integer>${NIGHTLY_HOUR:-3}</integer>
    <key>Minute</key>
    <integer>0</integer>
  </dict>
  <key>StandardOutPath</key>
  <string>$QUEUE/logs/nightly-hdm.log</string>
  <key>StandardErrorPath</key>
  <string>$QUEUE/logs/nightly-hdm.log</string>
</dict>
</plist>
EOF
    launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null
    launchctl bootstrap "gui/$(id -u)" "$plist" || { echo "nightly: launchctl bootstrap failed for $plist" >&2; exit 1; }
    echo "nightly: $LABEL loaded, daily at ${NIGHTLY_HOUR:-3}:00 ($plist)"
    exit 0
fi
[ $# -eq 0 ] || { echo "usage: scripts/nightly.sh [--install]" >&2; exit 2; }

mkdir -p "$QUEUE/logs"
LOCK="$QUEUE/nightly-herbs-download-manager.lock"
if ! mkdir "$LOCK" 2>/dev/null; then
    if kill -0 "$(cat "$LOCK/pid" 2>/dev/null)" 2>/dev/null; then echo "nightly: a run is going (pid $(cat "$LOCK/pid"))"; exit 0; fi
    rm -rf "$LOCK"; mkdir "$LOCK" || exit 1
fi
echo $$ >"$LOCK/pid"
CHILD=""  # the running stage's process group
trap 'rm -rf "$LOCK"' EXIT
trap '[ -n "$CHILD" ] && kill -TERM -- "-$CHILD" 2>/dev/null; exit 143' INT TERM HUP

git -C "$REPO" fetch -q origin main || { echo "nightly: can't fetch origin/main" >&2; exit 1; }
HEAD="$(git -C "$REPO" rev-parse origin/main)"
SHORT="$(printf %.7s "$HEAD")"
read -r LAST LAST_RESULT _ <"$STATE" 2>/dev/null || LAST="" LAST_RESULT=""
if [ "$LAST" = "$HEAD" ] && [ "$LAST_RESULT" = passed ]; then
    echo "nightly: main $SHORT passed already; nothing new"
    exit 0
fi
# The day's diff starts at the last nightly's commit, else at main a day ago, else main's first parent.
BASE=""
if [ -n "$LAST" ] && git -C "$REPO" merge-base --is-ancestor "$LAST" "$HEAD" 2>/dev/null; then BASE="$LAST"; fi
[ -n "$BASE" ] || BASE="$(git -C "$REPO" rev-list -1 --first-parent --before='24 hours ago' "$HEAD" 2>/dev/null)"
[ -n "$BASE" ] || BASE="$(git -C "$REPO" rev-parse "$HEAD^" 2>/dev/null || echo "$HEAD")"
LOGS="$QUEUE/logs/nightly-hdm-$(date +%Y%m%d-%H%M)"
mkdir -p "$LOGS"
echo "nightly: main $SHORT since $(printf %.7s "$BASE"), logs in $LOGS"

# The worktree is this script's own: anything left in it from a stopped run goes.
if [ -e "$WT/.git" ]; then
    git -C "$WT" reset -q --hard && git -C "$WT" clean -q -fd -e .build && git -C "$WT" checkout -q --detach "$HEAD"
else
    git -C "$REPO" worktree prune && git -C "$REPO" worktree add -q --detach "$WT" "$HEAD"
fi || { echo "nightly: couldn't put $WT at $SHORT" >&2; exit 1; }

FAILED=""
fail() { FAILED="${FAILED:+$FAILED; }$1"; echo "nightly: FAILED $1"; }

estimate() {  # STAGE: its estimate in seconds
    e="$(printf ' %s ' "${NIGHTLY_EST:-}" | sed -n "s/.* $1=\([0-9][0-9]*\) .*/\1/p")"
    [ -n "$e" ] && { echo "$e"; return; }
    python3 - "$QUEUE/logs" "$LOGS" "$1" <<'PY'
import glob, math, os, sys
logs, now, stage = sys.argv[1:4]
runs, stops, streak = [], 0, True
for d in sorted(glob.glob(os.path.join(logs, "nightly-hdm-*")), reverse=True):
    if d == now:
        continue
    try:
        rows = [(row.rstrip("\n").split("\t") + ["", ""])[:3] for row in open(os.path.join(d, "stages.tsv"))]
    except OSError:
        continue
    mine = [(secs, done) for s, secs, done in rows if s == stage]
    if mine and streak:
        if any(done == "s" for _, done in mine):
            stops += 1
        else:
            streak = False
    runs += [int(secs) for secs, done in mine if done == "1" and secs.isdigit()]
    if len(runs) >= 10 and not streak:
        break
runs = sorted(runs[:10])
default = {"check": 150, "android": 120, "mutants": 240}.get(stage, 60) * 60
print((max(1200, runs[math.ceil(0.9 * len(runs)) - 1]) if len(runs) >= 3 else default) * 2 ** min(stops, 5))
PY
}
SECS=0
bounded() {  # STAGE LOG DIR CMD...: CMD in DIR, in its own process group, output to LOG, stopped at 3x the estimate
    stage=$1 out=$2 dir=$3; shift 3
    : >"$out"
    est="$(estimate "$stage")"; stop=$((est * 3)); t0=$(date +%s)
    printf '%s\t%s\t%s\n' "$stage" "$t0" "$est" >"$LOCK/stage"
    echo "nightly: $stage: estimate $((est / 60)) min, stopped at $((stop / 60)) min"
    python3 -c 'import os, sys; os.setsid(); os.chdir(sys.argv[1]); os.execvp(sys.argv[2], sys.argv[2:])' "$dir" "$@" >>"$out" 2>&1 &
    CHILD=$!
    while kill -0 "$CHILD" 2>/dev/null && [ $(($(date +%s) - t0)) -lt "$stop" ]; do sleep "${NIGHTLY_POLL:-10}"; done
    if kill -0 "$CHILD" 2>/dev/null; then
        kill -TERM -- "-$CHILD" 2>/dev/null
        i=0; while kill -0 "$CHILD" 2>/dev/null && [ $i -lt 30 ]; do sleep 1; i=$((i + 1)); done
        kill -KILL -- "-$CHILD" 2>/dev/null
        wait "$CHILD" 2>/dev/null
        rc=124
        echo "nightly: STOPPED $stage after $((($(date +%s) - t0) / 60)) min, 3x its estimate of $((est / 60)) min" | tee -a "$out"
    else
        wait "$CHILD"; rc=$?
    fi
    CHILD="" SECS=$(($(date +%s) - t0))
    return $rc
}
record() {  # STAGE RC [FINISHED]: FINISHED (1 or 0, default: RC is 0) or s when RC says the stage was stopped
    if [ "$2" = 124 ]; then f=s; elif [ -n "${3:-}" ]; then f=$3; elif [ "$2" = 0 ]; then f=1; else f=0; fi
    printf '%s\t%s\t%s\n' "$1" "$SECS" "$f" >>"$LOGS/stages.tsv"
}

MACHINES="${MC_MACHINES:-$HOME/.agents/library/master-control/machines.json}"
MACS="$QUEUE/nightly-worker-macs.txt"
answers() { "${MCTL:-mctl}" status "$1" 2>/dev/null | grep -q '"ok": true'; }
worker_ip() {  # MACHINE: the address its ssh name resolves to
    h="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))[sys.argv[2]]["ssh"])' "$MACHINES" "$1" 2>/dev/null)"
    [ -n "$h" ] && ssh -G "$h" 2>/dev/null | awk '$1 == "hostname" {print $2}'
}
keep_mac() {  # MACHINE: notes its hardware address from the ARP table while it answers
    ip="$(worker_ip "$1")"; [ -n "$ip" ] || return 0
    mac="$(arp -n "$ip" 2>/dev/null | sed -n 's/.* at \([0-9a-fA-F:]*\) .*/\1/p' | head -1)"
    case "$mac" in *:*:*:*:*:*) { grep -v "^$1 " "$MACS" 2>/dev/null; echo "$1 $mac"; } >"$MACS.new" && mv "$MACS.new" "$MACS" ;; esac
}
wol() {  # MACHINE: a Wake-on-LAN packet to its kept hardware address
    [ -n "${NIGHTLY_WOL:-}" ] && { "$NIGHTLY_WOL" "$1"; return; }
    mac="$(awk -v m="$1" '$1 == m {print $2}' "$MACS" 2>/dev/null)"
    [ -n "$mac" ] || { echo "no hardware address kept for $1"; return 1; }
    python3 - "$mac" <<'PY'
import socket, sys
try:
    mac = bytes(int(p, 16) for p in sys.argv[1].split(":"))
    assert len(mac) == 6
except (ValueError, AssertionError):
    sys.exit(f"bad hardware address {sys.argv[1]}")
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
s.sendto(b"\xff" * 6 + mac * 16, ("255.255.255.255", 9))
print(f"Wake-on-LAN sent to {sys.argv[1]}")
PY
}
unreachable() {  # MACHINE LOG: the check failed on MACHINE because it didn't answer
    grep -q "^$1: FAILED" "$2" || return 1
    f="$(sed -n "s/^$1: FAILED.*see \(.*\)$/\1/p" "$2" | tail -1)"
    # Master Control's own words only: a test's log can say "unreachable" (a Rust unreachable! panic)
    grep -E "(^|: )$1: .*mctl: unreachable" "$2" >/dev/null || { [ -n "$f" ] && grep -q "mctl: unreachable" "$f" 2>/dev/null; }
}

# 1. The full check on every machine.
CLOG="$LOGS/check.log"
bounded check "$CLOG" "$WT" env CHECK_FULL=1 sh scripts/check.sh main; rc=$?
record check "$rc"
for m in linux windows; do grep -q "^$m: passed" "$CLOG" && keep_mac "$m"; done
if [ $rc != 0 ] && [ $rc != 124 ]; then
    down=""; for m in linux windows; do unreachable "$m" "$CLOG" && down="$down $m"; done
    woke=""
    for m in $down; do
        if answers "$m"; then echo "nightly: $m didn't answer the check but answers Master Control now"
        else
            echo "nightly: $m doesn't answer Master Control: $(wol "$m" 2>&1)"
            i=0; while ! answers "$m" && [ $i -lt "${NIGHTLY_WAKE_ROUNDS:-20}" ]; do sleep "${NIGHTLY_WAKE_SLEEP:-15}"; i=$((i + 1)); done
            answers "$m" || { echo "nightly: $m still doesn't answer; its check stays failed"; continue; }
            echo "nightly: $m answers after the wake"
        fi
        woke="${woke:+$woke,}$m"
    done
    if [ -n "$woke" ]; then
        echo "nightly: the check again on $woke, once"
        CLOG="$LOGS/check-again.log"
        bounded check "$CLOG" "$WT" env CHECK_FULL=1 sh scripts/check.sh main --only "$woke"; rc=$?
    fi
fi
if [ $rc = 124 ]; then fail "full check (stopped at 3x its estimate)"
elif [ $rc != 0 ]; then fail "full check ($(grep -E '^[a-z]+: FAILED' "$CLOG" | cut -d: -f1 | paste -sd, - | sed 's/^$/see check.log/'))"; fi
grep -E '^(security|mac|linux|windows): ' "$CLOG"

# 2. Android, by main-android.py's record (QUEUE_DIR/main-android.json).
android() {  # prints passed, failed:WHAT, error:WHAT or run
    QUEUE_DIR="$QUEUE" python3 - "$WT" "$HEAD" <<'PY'
import importlib.util, json, os, subprocess, sys
wt, head = sys.argv[1:3]
spec = importlib.util.spec_from_file_location("ma", os.path.join(wt, "android/scripts/main-android.py"))
ma = importlib.util.module_from_spec(spec); spec.loader.exec_module(ma)
try:
    rec = json.load(open(os.path.join(os.environ["QUEUE_DIR"], "main-android.json"))).get(ma.NAME) or {}
except (OSError, ValueError):
    rec = {}
sha, result = rec.get("sha", ""), rec.get("result", "")
if sha == head:
    print("passed" if result == "passed" else f"{result or 'error'}:{', '.join(rec.get('fails') or [])}")
elif result == "passed" and sha and subprocess.run(["git", "-C", wt, "merge-base", "--is-ancestor", sha, head]).returncode == 0:
    changed = subprocess.run(["git", "-C", wt, "diff", "--name-only", sha, head], capture_output=True, text=True).stdout.split()
    print("run" if ma.touches(changed) else "passed")
else:
    print("run")
PY
}
a="$(android)"
if [ "$a" = run ]; then
    lane="$(sh "$WT/android/scripts/slot-lane.sh")"
    bounded android "$LOGS/android.log" "$WT" python3 "$SLOT" run "${lane:-android-any}" --gb 6 --who "nightly.sh (main)" -- \
        python3 "$WT/android/scripts/main-android.py" run
    rc=$?
    a="$(android)"
    record android "$rc" "$([ "$a" = passed ] && echo 1 || echo 0)"
    [ $rc = 124 ] && a="error:stopped at 3x its estimate, see android.log"
    [ "$a" = run ] && a="error:no result recorded at $SHORT, see android.log"
fi
echo "android: $a"
case "$a" in passed) ;; *) fail "android (${a#*:})" ;; esac

# 3. Mutants on the day's diff, on the Mac; not after a failed gate (its fix comes first, and mutants run again then).
if [ -n "$FAILED" ]; then
    echo "mutants: skipped, a gate above failed"
else
    bounded mutants "$LOGS/mutants.log" "$WT" env MUTANTS_BASE="$BASE" MUTANTS_REMOTE=0 sh scripts/mutants.sh
    rc=$?
    summary="$(grep -E '^mutants: [0-9]+ caught' "$LOGS/mutants.log" | tail -1)"
    record mutants "$rc" "$([ -n "$summary" ] && echo 1 || echo 0)"
    echo "${summary:-mutants: no summary (exit $rc)}"
    missed="$(printf '%s' "$summary" | sed -n 's/.*caught, \([0-9]*\) missed.*/\1/p')"
    if [ $rc = 124 ]; then fail "mutants (stopped at 3x its estimate)"
    elif [ -z "$summary" ] && [ "$rc" != 0 ]; then fail "mutants (exit $rc, see mutants.log)"
    elif [ "${missed:-0}" != 0 ]; then fail "mutants ($missed missed)"; fi
fi

# 4. Changed window pictures: a Designer pass is owed (a model's job, so it goes to the queue).
pics="$(git -C "$WT" diff --name-only "$BASE" "$HEAD" -- app/tests/snapshots | grep -c '\.png$')"
if [ "$pics" -gt 0 ]; then
    dirs="$(git -C "$WT" diff --name-only "$BASE" "$HEAD" -- app/tests/snapshots | grep '\.png$' | cut -d/ -f4 | sort -u | paste -sd, -)"
    echo "- [ ] herbs-download-manager, nightly $(date '+%Y-%m-%d') (main $SHORT): the Designer on $pics window pictures changed since $(printf %.7s "$BASE") ($dirs): git diff --stat $BASE $HEAD -- app/tests/snapshots" >>"$QUEUE/herbs-download-manager.md"
    echo "designer: $pics changed window pictures ($dirs), a pass queued"
fi

if [ -n "$FAILED" ]; then
    echo "$HEAD failed $(date '+%Y-%m-%dT%H:%M')" >"$STATE"
    echo "- [ ] herbs-download-manager, nightly $(date '+%Y-%m-%d') (main $SHORT): $FAILED. Logs: $LOGS" >>"$QUEUE/herbs-download-manager.md"
    if [ "${NIGHTLY_NOTIFY:-1}" = 1 ] && command -v osascript >/dev/null 2>&1; then
        osascript -e 'on run argv' -e 'display notification (item 1 of argv) with title "HDM nightly failed"' -e 'end run' \
            "main $SHORT: $FAILED" >/dev/null 2>&1
    fi
    exit 1
fi
echo "$HEAD passed $(date '+%Y-%m-%dT%H:%M')" >"$STATE"
echo "nightly: main $SHORT passed every gate"
