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
# the run started that goes above it and logs it in .build/mutants/memory.log; a killed test counts as caught.
# On dunkelherzmann's Mac the run takes the mac slot MUTANTS_CHUNK mutants at a time (5) and queues again after each chunk,
# so a scripts/check.sh waiting for the slot goes next instead of after the whole run (it held one up for an hour,
# 2026-12-05). The chunks test a copy of the tree taken at the start: edits made meanwhile don't reach them.
# Results: .build/mutants/mutants.out/ (missed.txt, caught.txt, timeout.txt), filled chunk by chunk; each chunk's own
# logs are in .build/mutants/chunks/ (MUTANTS_OUT moves .build/mutants). Needs `cargo install --locked cargo-mutants`.
# The Linux and Windows workers take chunks too, through Master Control (mc-exec), each in its machine's slot (linux,
# windows): each is sent this commit over the local network (scripts/send-commit.sh), checks it out and takes the next chunk no one has taken, so a long run ends sooner, and
# their results join the Mac's in the one report. A machine takes its chunk only once it has its slot, so one whose slot
# is busy holds none back; once every chunk is taken, a lane still waiting for its slot is stopped. Each machine runs its own baseline (its own time limit). A worker
# that can't be reached or fails a chunk leaves the run and gives the chunk back; one marked down (slot.py down) is skipped. Workers need every
# change committed and the same cargo-mutants as the Mac; MUTANTS_REMOTE=0 keeps the run on the Mac. Linux runs this script's
# chunk with its watchdog; Windows runs scripts/mutants-job.py, whose job object caps each process at MUTANTS_MEM_GB.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SLOT="$HOME/.agents/library/owner-preferences/scripts/slot.py"
PACKAGE="hd-core"
PATH="$HOME/.cargo/bin:$PATH"
cd "$ROOT" || exit 2
# The workers by their Master Control names, as scripts/check.sh finds them.
for hosts in "$ROOT/scripts/hosts.env" "$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)/../scripts/hosts.env"; do
    if [ -f "$hosts" ]; then . "$hosts"; break; fi
done
LINUX_MACHINE="${HDM_LINUX_HOST:-linux}"
WINDOWS_MACHINE="${HDM_WINDOWS_HOST:-windows}"

# Free space a worker needs for a chunk, on the disk of its folders: one chunk's build of hd-core's tests took 4.3 GB
# on Linux (2026-12-06). Linux's lane works in ~/.cache, on disk: its /tmp is a 12 GB tmpfs with per-user quotas, and
# every chunk's build there stopped with "Disk quota exceeded" (2026-12-10).
LANE_NEED_GB=6

# NAME VALUE LEAST: stops unless VALUE is a whole number, LEAST or more (no leading zero: the shell reads it as octal).
whole() {
    case $2 in
        *[!0-9]*|0?*) ;;
        *) [ "$2" -ge "$3" ] && return 0 ;;
    esac
    echo "mutants: $1 must be a whole number, $3 or more, not \"$2\""
    exit 2
}
whole MUTANTS_MEM_GB "${MUTANTS_MEM_GB:-4}" 0
whole MUTANTS_CHUNK "${MUTANTS_CHUNK:-5}" 1
whole MUTANTS_JOBS "${MUTANTS_JOBS:-1}" 1
whole MUTANTS_LOCK_WAIT "${MUTANTS_LOCK_WAIT:-120}" 1

# A chunk whose script was force-killed (its trap never ran) must not run on, or start once its slot comes.
orphaned() { [ -n "${MUTANTS_OWNER:-}" ] && ! kill -0 "$MUTANTS_OWNER" 2>/dev/null; }

# DIR ARGS...: one cargo-mutants run of this tree, results and logs in DIR, no process it starts above the cap.
cargo_run() {
    dir=$1
    shift
    orphaned && return 143
    mkdir -p "$dir"
    : >"$dir/memory.log"
    # One job by default: each job copies the tree and runs the tests, and parallel jobs beside the Android emulator
    # took the Mac past the 24 GB dunkelherzmann allows a run (2026-12-05). It takes about 70 s a mutant.
    cargo mutants --package "$PACKAGE" --output "$dir" --no-shuffle --jobs "${MUTANTS_JOBS:-1}" "$@" >"$dir/run.log" 2>&1 &
    run=$!
    trap 'kill "$run" 2>/dev/null; wait "$run" 2>/dev/null; exit 143' INT TERM HUP
    cap=$(( ${MUTANTS_MEM_GB:-4} * 1048576 ))
    # The run's processes are those descended from it, whatever their commands name (a target folder outside the copy
    # of the tree, a checkout elsewhere with the same folder name), and those left without their parent in a process
    # group a descendant had (cargo-mutants gives each cargo it starts its own). The run's own group is also its
    # caller's, so it isn't one of them; a group is forgotten once empty, so a reused number isn't taken for it.
    groups=" "
    while kill -0 "$run" 2>/dev/null; do
        orphaned && kill "$run" 2>/dev/null
        seen="$(ps -axwwo pid=,ppid=,pgid=,rss=,command= | RUN="$run" GROUPS_SEEN="$groups" CAP="$cap" awk '
            { parent[$1] = $2; group[$1] = $3; rss[$1] = $4; line[$1] = $0 }
            END {
                run = ENVIRON["RUN"]
                if (!(run in parent)) exit # a failed listing: keep the groups known so far
                n = split(ENVIRON["GROUPS_SEEN"], g, " ")
                for (i = 1; i <= n; i++) known[g[i]] = 1
                for (p in parent) {
                    q = p
                    for (depth = 0; depth < 64 && (q in parent) && q != run; depth++) q = parent[q]
                    if (p != run && q == run) {
                        ours[p] = 1
                        if ((run in group) && group[p] != group[run] && group[p] > 1) known[group[p]] = 1
                    }
                }
                for (p in parent) if (group[p] in known) { ours[p] = 1; live[group[p]] = 1 }
                kept = " "
                for (i in live) kept = kept i " "
                print "groups" kept
                for (p in ours) if (rss[p] > ENVIRON["CAP"] + 0) {
                    cmd = line[p]
                    sub(/^ *[0-9]+ +[0-9]+ +[0-9]+ +[0-9]+ +/, "", cmd)
                    print p, rss[p], cmd
                }
            }')"
        while read -r pid kb cmd; do
            case $pid in
                groups) groups=" $kb $cmd " ;;
                ?*) kill -9 "$pid" 2>/dev/null &&
                    echo "$(date '+%H:%M:%S') killed $pid at $(( kb / 1048576 )) GB: $(printf '%s' "$cmd" | cut -c1-200)" >>"$dir/memory.log" ;;
            esac
        done <<LIST
$seen
LIST
        sleep 1
    done
    wait "$run"
}

# One chunk, run again by this script under slot.py from the copy of the tree.
if [ "${1:-}" = --chunk ]; then
    shift
    cargo_run "$@"
    exit
fi

# FILE: the chunk number FILE holds, if it holds one.
knum() {
    kn="$(cat "$1" 2>/dev/null)"
    case $kn in ""|*[!0-9]*) return 1 ;; esac
    echo "$kn"
}
# TEXT K: TEXT with every @K@ made K.
fill() {
    ft=$1 fo=""
    while :; do
        case $ft in
            *@K@*) fo="$fo${ft%%@K@*}$2" ft=${ft#*@K@} ;;
            *) printf '%s' "$fo$ft"; return ;;
        esac
    done
}

# OUT CHUNKS KFILE -- CMD...: run by slot.py once a lane has its slot, so a lane waiting for its slot holds no chunk.
# Takes the first chunk no machine has taken (mkdir is atomic), writes its number to KFILE and runs CMD with every @K@
# made that number. Exits 99 with no KFILE when no chunk is left, the run has stopped or the lane was told to stop
# (KFILE's .off): KFILE holds "?" before the .off is read, so the run, which writes the .off before it reads KFILE,
# never stops a lane between its claim and its KFILE.
if [ "${1:-}" = --claim ]; then
    out=$2 n=$3 kfile=$4
    shift 4
    [ "${1:-}" = -- ] && shift
    orphaned && exit 143
    echo "?" >"$kfile"
    if [ -f "$out/stop" ] || [ -f "${kfile%.k}.off" ]; then rm -f "$kfile"; exit 99; fi
    i=0
    while [ "$i" -lt "$n" ]; do
        if mkdir "$out/claims/$i" 2>/dev/null; then
            rm -rf "$out/chunks/$i"
            mkdir -p "$out/chunks/$i"
            echo "$i" >"$kfile"
            c=$#
            while [ "$c" -gt 0 ]; do
                a="$(fill "$1" "$i")"
                shift
                set -- "$@" "$a"
                c=$(( c - 1 ))
            done
            exec "$@"
        fi
        i=$(( i + 1 ))
    done
    rm -f "$kfile"
    exit 99
fi

BASE="${MUTANTS_BASE:-origin/main}"
OUT="${MUTANTS_OUT:-$ROOT/.build/mutants}"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)" || exit 2 # absolute: the chunks run from the copy of the tree
R="$OUT/mutants.out"
if ! VERSION="$(cargo mutants --version 2>/dev/null)"; then
    echo "mutants: cargo-mutants isn't installed; run: cargo install --locked cargo-mutants"
    exit 2
fi
# Claimed before anything is written in $OUT: a second run must leave the first one's diff and results alone.
# The pid counts only while it is still this script: after a force-killed run another program can get the number.
is_run() { [ -n "$1" ] && kill -0 "$1" 2>/dev/null && ps -ww -p "$1" -o command= | grep -q 'mutants\.sh'; }
owner="$(cat "$OUT/run.pid" 2>/dev/null)"
if is_run "$owner"; then
    echo "mutants: a run is already going in this worktree (pid $owner); wait for it or stop it"
    exit 2
fi
echo $$ >"$OUT/run.pid"
# A run killed with SIGKILL can't remove its snapshot (below): remove those whose run has gone and that nothing uses.
in_use() { ps -axwwo command= | OLD="/${1##*/}/" awk 'index($0, ENVIRON["OLD"]) { found = 1 } END { exit !found }'; }
for old in "${TMPDIR:-/tmp}"/hdm-mutants.*.*; do
    [ -d "$old" ] || continue
    owner="${old##*/hdm-mutants.}"
    owner="${owner%%.*}"
    case $owner in ""|*[!0-9]*) continue ;; esac # not a run's snapshot
    kill -0 "$owner" 2>/dev/null && continue
    in_use "$old" || rm -rf "$old" 2>/dev/null
done
# Snapshots from before they carried a pid (hdm-mutants.XXXXXX) don't say whose they are: one goes when it holds a copy
# of the tree, is over a day old and nothing uses it.
for old in "${TMPDIR:-/tmp}"/hdm-mutants.??????; do
    case ${old##*/hdm-mutants.} in *[!A-Za-z0-9]*) continue ;; esac
    for copy in "$old"/*/scripts/mutants.sh; do
        [ -f "$copy" ] && [ -n "$(find "$old" -maxdepth 0 -mmin +1440)" ] && ! in_use "$old" && rm -rf "$old" 2>/dev/null
    done
done
SNAPSHOT=""
child=""
pending=""
lanes=""
# The lock on the run's results. A holder keeps it for milliseconds and lets it go on the way out (its traps call
# release); one left by a holder killed outright is broken once it is MUTANTS_LOCK_WAIT seconds old. Its age, not how
# long this one waited: two waiters breaking it at once must not take a lock one of them has just taken again.
holding=""
lock() {
    until mkdir "$OUT/adding" 2>/dev/null; do
        perl -e '@s = stat $ARGV[0]; exit !(@s && time - $s[9] > $ARGV[1])' "$OUT/adding" "${MUTANTS_LOCK_WAIT:-120}" &&
            rmdir "$OUT/adding" 2>/dev/null
        sleep 1
    done
    holding=1
}
release() {
    [ -n "$holding" ] && rmdir "$OUT/adding" 2>/dev/null
    holding=""
}
# DIR: adds a chunk's results and logs to the run's, one chunk at a time (the workers' lanes add theirs meanwhile).
# A chunk is added once: the mark is made under the lock, so a stop that calls this again for it adds nothing.
add_results() {
    lock
    if [ -f "$1/added" ]; then release; return; fi
    for list in caught missed timeout unviable; do
        [ -f "$1/mutants.out/$list.txt" ] && cat "$1/mutants.out/$list.txt" >>"$R/$list.txt"
    done
    [ -f "$1/run.log" ] && cat "$1/run.log" >>"$OUT/run.log"
    [ -f "$1/memory.log" ] && cat "$1/memory.log" >>"$OUT/memory.log"
    : >"$1/added"
    release
}
# The Mac's chunk: after it, and on the way out of a stopped one (the one its mac.k names).
collect() {
    [ -z "$pending" ] && ck="$(knum "$OUT/mac.k")" && pending="$OUT/chunks/$ck"
    [ -n "$pending" ] || return 0
    add_results "$pending"
    rm -f "$OUT/mac.k"
    pending=""
}
# The workers' lanes (PID:MACHINE each) stop their runs there and remove their checkouts.
stop_lanes() {
    [ -n "$lanes" ] || return 0
    pids=""
    for lane in $lanes; do pids="$pids ${lane%%:*}"; done
    # shellcheck disable=SC2086
    kill $pids 2>/dev/null
    # shellcheck disable=SC2086
    wait $pids 2>/dev/null
    lanes=""
}
# The workers' folders of the runs going on this Mac, by name (hdm-mutants-NAME there), each file holding its run's pid:
# a lane removes there what runs that have gone left behind (scripts/worker-disk.py).
LANES="$HOME/.cache/hdm-mutants-lanes"
lane_name=""
trap 'release; stop_lanes; collect; rm -rf "$OUT/run.pid" ${SNAPSHOT:+"$SNAPSHOT"}; [ -n "$lane_name" ] && rm -f "$LANES/$lane_name"' EXIT
trap '[ -n "$child" ] && kill "$child" 2>/dev/null && wait "$child" 2>/dev/null; exit 130' INT TERM HUP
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
if ! listed="$(cargo mutants --package "$PACKAGE" --list "$@" 2>"$OUT/run.log")"; then
    echo "mutants: cargo-mutants couldn't list the mutants; see $OUT/run.log"
    tail -5 "$OUT/run.log"
    exit 1
fi
total=$(printf '%s' "$listed" | grep -c .)
rm -rf "$R" "$R.old" "$OUT/chunks" "$OUT/claims" "$OUT/stop" "$OUT/adding" "$OUT"/*-left.log "$OUT"/*-chunk.log "$OUT"/*.k "$OUT"/*.off
if [ "$total" = 0 ]; then
    echo "mutants: nothing to mutate in $PACKAGE's changes"
    exit 0
fi
mkdir -p "$R"
: >"$OUT/run.log"
: >"$OUT/memory.log"

# Chunks only where there is a slot to give back; a caller that holds one already gets a single run.
chunks=1
if [ -z "${SLOT_HELD:-}" ] && [ -f "$SLOT" ]; then
    size="${MUTANTS_CHUNK:-5}"
    chunks=$(( (total + size - 1) / size ))
    # Named after this run's pid, so a later run can tell when it's gone.
    SNAPSHOT="$(mktemp -d "${TMPDIR:-/tmp}/hdm-mutants.$$.XXXXXX")" || exit 2
    tree="$SNAPSHOT/$(basename "$ROOT")"
    mkdir "$tree"
    # What cargo-mutants would copy: tracked and new files, not ignored ones.
    git ls-files -z --cached --others --exclude-standard | perl -0 -ne 'chomp; print "$_\0" if -e || -l' |
        tar --null -T - -cf - | tar -xf - -C "$tree"
    [ -f "$tree/scripts/mutants.sh" ] || { echo "mutants: couldn't copy the tree to $tree"; exit 1; }
    branch="$(git branch --show-current)"
fi

# Prints the first chunk no machine has taken yet and takes it (mkdir is atomic): each machine takes the next one as it
# finishes its own. A chunk given back is free again.
mkdir -p "$OUT/claims" "$OUT/chunks"
claim() {
    i=0
    while [ "$i" -lt "$chunks" ]; do
        [ -f "$OUT/stop" ] && return 1
        if mkdir "$OUT/claims/$i" 2>/dev/null; then
            echo "$i"
            return 0
        fi
        i=$(( i + 1 ))
    done
    return 1
}
# MACHINE: whether a chunk is still free for MACHINE, before it queues for its slot (the claim itself is made there).
free() {
    [ -f "$OUT/stop" ] || [ -f "$OUT/$1.off" ] && return 1
    i=0
    while [ "$i" -lt "$chunks" ]; do
        [ -d "$OUT/claims/$i" ] || return 0
        i=$(( i + 1 ))
    done
    return 1
}
# DIR: cargo-mutants' own rule, three times the baseline's test time, at least 20 s. Unread, every chunk runs it.
baseline_timeout() {
    python3 -I -c 'import json, math, sys
for o in json.load(open(sys.argv[1]))["outcomes"]:
    if o["scenario"] == "Baseline":
        print(max(20, math.ceil(3 * sum(p["duration"] for p in o["phase_results"] if p["phase"] == "Test"))))' \
        "$1/mutants.out/outcomes.json" 2>/dev/null
}

# ARGS...: the Mac's chunks. Its first chunk tests the unchanged tree and sets the time limit; the later ones reuse it.
timeout=""
mac_lane() {
    while :; do
        if [ -n "$timeout" ]; then limit="--baseline skip --timeout $timeout"; else limit="--timeout-multiplier 3"; fi
        if [ -n "$SNAPSHOT" ]; then
            free mac || return 0
            rm -f "$OUT/mac.k"
            # shellcheck disable=SC2086
            SLOT_HELD=1 MUTANTS_OWNER=$$ python3 "$SLOT" run mac --gb $(( ${MUTANTS_JOBS:-1} * 4 )) --who "mutants.sh $branch" -- \
                sh "$tree/scripts/mutants.sh" --claim "$OUT" "$chunks" "$OUT/mac.k" -- \
                sh "$tree/scripts/mutants.sh" --chunk "$OUT/chunks/@K@" --shard "@K@/$chunks" $limit "$@" &
            child=$!
            wait "$child"
            code=$?
            child=""
            if ! k="$(knum "$OUT/mac.k")"; then
                [ "$code" = 99 ] && return 0
                : >"$OUT/stop"
                stop_lanes
                echo "mutants: the Mac's slot failed (exit $code) before a chunk; the earlier chunks' results are in $R"
                exit 1
            fi
            dir="$OUT/chunks/$k"
            pending=$dir
        else
            k=$(claim) || return 0
            dir="$OUT/chunks/$k"
            rm -rf "$dir"
            mkdir -p "$dir"
            pending=$dir
            # shellcheck disable=SC2086
            cargo_run "$dir" --shard 0/1 $limit "$@"
            code=$?
        fi
        collect
        echo mac >"$dir/machine"
        # cargo-mutants exits 2 when mutants were missed and 3 on timeouts; that's a report, not a failure.
        case $code in
            0|2|3) ;;
            *)
                : >"$OUT/stop"
                stop_lanes
                echo "mutants: cargo-mutants failed (exit $code) in chunk $(( k + 1 ))/$chunks; the earlier chunks' results are in $R; see $OUT/run.log"
                tail -5 "$OUT/run.log"
                exit 1 ;;
        esac
        [ -z "$timeout" ] && [ "$chunks" -gt 1 ] && timeout="$(baseline_timeout "$dir")"
    done
}

# MACHINE KIND ARGS...: a worker's chunks (KIND linux or windows), in a checkout of this commit there that it removes
# at the end. A worker that can't be reached, set up or that fails a chunk leaves the run and gives that chunk back.
remote_lane() {
    m=$1 kind=$2
    shift 2
    say() { printf 'mutants: %s %s\n' "$m" "$*"; } # printf: Windows paths hold backslashes
    # A machine marked down (crew-slots.json gives it 0) isn't tried: mutation runs are reports, so nothing is owed.
    if python3 "$SLOT" down "$m" >/dev/null 2>&1; then say "skipped: marked down"; return; fi
    name="hdm-mutants-$lane_name" ref="refs/checks/run/$commit-$$" send_windows=""
    # Everything the lane makes there is in $base, $base.out, $base.tmp (cargo-mutants' copies of the tree and their
    # builds, and the tests' temporary files) and $base.diff, which it removes when it ends or is stopped. Before its
    # first chunk the worker must have LANE_NEED_GB free for a chunk's build, or the lane leaves saying so.
    disk() { printf -- '--need-gb %s --on %s.tmp --sweep %s --prefix hdm-mutants- --keep=%s --dead=%s' "$LANE_NEED_GB" "$base" "$1" "$lanes_keep" "$lanes_dead"; }
    if [ "$kind" = windows ]; then
        tmp="$(mc-exec "$m" "echo %TEMP%" 2>/dev/null | tr -d '\r' | tail -1)"
        case $tmp in
            [A-Za-z]:\\*) ;;
            *) say "left the run: it didn't answer (its temporary folder)"; return ;;
        esac
        base="$tmp\\$name" sep='\' send_windows=--windows
        repo='%USERPROFILE%\Projects\herbs-download-manager'
        setup="cd /d $repo && (if exist $base rmdir /s /q $base) & (if exist $base.out rmdir /s /q $base.out) & (if exist $base.tmp rmdir /s /q $base.tmp) & git worktree prune & git worktree add -q --detach $base $commit && mkdir $base.out $base.tmp && python $base\\scripts\\worker-disk.py --machine $m $(disk "$tmp") && git worktree prune && powershell -NoProfile -ExecutionPolicy Bypass -File $base\\scripts\\test-firewall-guard.ps1 -Ensure -Run $name && set PATH=%USERPROFILE%\\.cargo\\bin;%PATH%&& cargo mutants --version"
        # The skill junctions a Windows worktree may get come off first, each as a link only (as in scripts/check.sh).
        clean="cd /d $repo && (for /f \"delims=\" %j in ('dir /al /s /b $base\\.agents $base\\.claude 2^>nul') do @rmdir \"%j\") & git worktree remove --force $base & git update-ref -d $ref & (if exist $base.out rmdir /s /q $base.out) & (if exist $base.tmp rmdir /s /q $base.tmp) & (if exist $base.diff del /q $base.diff) & git worktree prune & (if exist %USERPROFILE%\\.cache\\hdm-firewall-guard\\test-firewall-guard.ps1 powershell -NoProfile -ExecutionPolicy Bypass -File %USERPROFILE%\\.cache\\hdm-firewall-guard\\test-firewall-guard.ps1 -Stop -Run $name)"
    else
        # Its absolute home, as for Windows' %TEMP%: mc-exec's --put and --get don't expand ~.
        home="$(mc-exec "$m" 'echo $HOME' 2>/dev/null | tr -d '\r' | tail -1)"
        case $home in
            /?*) ;;
            *) say "left the run: it didn't answer (its home folder)"; return ;;
        esac
        base="$home/.cache/$name" sep=/
        setup="mkdir -p $home/.cache && cd ~/Projects/herbs-download-manager && rm -rf $base $base.out $base.tmp; git worktree prune; git worktree add -q --detach $base $commit && mkdir -p $base.out $base.tmp && python3 $base/scripts/worker-disk.py --machine $m $(disk "$home/.cache") && git worktree prune && PATH=\$HOME/.cargo/bin:\$PATH cargo mutants --version"
        clean="cd ~/Projects/herbs-download-manager && git worktree remove --force $base; git update-ref -d $ref; rm -rf $base $base.out $base.tmp $base.diff; git worktree prune"
    fi
    # Each chunk first checks the checkout is still there: on Windows one emptied under its lane between two chunks
    # (2026-12-06 18:46, cause not found), and the chunk failed on a missing script. Without it, the chunk lists the
    # folders with their times and git's worktrees, which go to the left log, and exits 86.
    if [ "$kind" = windows ]; then
        gone="(if not exist $base\\scripts\\mutants-job.py (echo mutants: checkout gone: $base& echo %DATE% %TIME%& dir /a /t:c $base*& dir /a /t:w $base& cd /d $repo& git worktree list& exit 86)) & "
    else
        gone="[ -f $base/scripts/mutants.sh ] || { echo \"mutants: checkout gone: $base\"; date; ls -la --time-style=full-iso $base $base.out $base.tmp 2>&1; cd ~/Projects/herbs-download-manager && git worktree list; exit 86; }; "
    fi
    kfile="$OUT/$m.k" rtpl="" rjob=""
    # A chunk it was running is stopped there by its command: the template with the number its KFILE holds.
    stop_remote() {
        [ -n "$rjob" ] && kill "$rjob" 2>/dev/null && wait "$rjob" 2>/dev/null
        [ -n "$rtpl" ] && rk="$(knum "$kfile")" && python3 "$ROOT/scripts/stop-check-jobs.py" "$m" --command "$(fill "$rtpl" "$rk")" >/dev/null 2>&1
        mc-exec "$m" "$clean" >/dev/null 2>&1
    }
    trap 'release; stop_remote; exit 143' TERM INT HUP
    # A Windows firewall prompt the guard misses is pressed Permitir, as dunkelherzmann asked (scripts/firewall-prompt-net.sh).
    [ "$kind" = windows ] && sh "$ROOT/scripts/firewall-prompt-net.sh" "$m" $$ >>"$OUT/$m-firewall.log" 2>&1 &
    # The workers' own origin is GitHub, which gets nothing until a release (2026-12-13).
    if ! sh "$ROOT/scripts/send-commit.sh" "$m" "$commit" "$ref" $send_windows >"$OUT/$m-left.log" 2>&1; then
        say "left the run: $commit couldn't be sent there (see $OUT/$m-left.log)"
        stop_remote
        return
    fi
    rm -f "$OUT/$m-left.log"
    said="$(mc-exec "$m" --timeout 1200 "$setup" 2>&1)"
    code=$?
    ver="$(printf '%s\n' "$said" | tr -d '\r' | tail -1)"
    if [ "$code" != 0 ]; then
        printf '%s\n' "$said" >"$OUT/$m-left.log"
        low="$(printf '%s\n' "$said" | tr -d '\r' | grep -m1 '^disk low on ')"
        if [ -n "$low" ]; then say "left the run: $low"
        else say "left the run: its checkout of $commit failed (exit $code; see $OUT/$m-left.log)"; fi
        stop_remote
        return
    fi
    if [ "$ver" != "$VERSION" ]; then
        say "left the run: it has ${ver:-no cargo-mutants}, the Mac $VERSION (cargo install --locked cargo-mutants --version ${VERSION#cargo-mutants })"
        stop_remote
        return
    fi
    rargs=""
    for a in "$@"; do
        if [ "$a" = "$OUT/branch.diff" ]; then
            a="$base.diff"
            mc-exec "$m" --put "$OUT/branch.diff" "$a" >/dev/null 2>&1 || { say "left the run: the branch's diff didn't reach it"; stop_remote; return; }
        fi
        case $a in
            *[\"%\$]*) say "left the run: it can't be passed $a"; stop_remote; return ;;
        esac
        rargs="$rargs \"$a\""
    done
    t=""
    while free "$m"; do
        if [ -n "$t" ]; then limit="--baseline skip --timeout $t"; else limit="--timeout-multiplier 3"; fi
        rout="$base.out$sep@K@"
        if [ "$kind" = windows ]; then
            rtpl="${gone}cd /d $base && powershell -NoProfile -ExecutionPolicy Bypass -File scripts\\test-firewall-guard.ps1 -Ensure -Run $name && set TMP=$base.tmp&& set TEMP=$base.tmp&& set PATH=%USERPROFILE%\\.cargo\\bin;%PATH%&& set CARGO_PROFILE_DEV_DEBUG=line-tables-only&& python scripts\\mutants-job.py --mem-gb ${MUTANTS_MEM_GB:-4} --chunk $rout -- cargo mutants --package $PACKAGE --no-shuffle --jobs ${MUTANTS_JOBS:-1} --shard @K@/$chunks $limit$rargs"
        else
            # Its copies of the tree go after each chunk, a failed one's too: the disk is shared with everything else.
            rtpl="${gone}cd $base && TMPDIR=$base.tmp PATH=\$HOME/.cargo/bin:\$PATH CARGO_PROFILE_DEV_DEBUG=line-tables-only MUTANTS_MEM_GB=${MUTANTS_MEM_GB:-4} MUTANTS_JOBS=${MUTANTS_JOBS:-1} sh scripts/mutants.sh --chunk $rout --shard @K@/$chunks $limit$rargs; c=\$?; rm -rf $base.tmp; mkdir -p $base.tmp; tar -cf $rout.tar -C $rout . && exit \$c"
        fi
        rm -f "$kfile"
        MUTANTS_OWNER=$$ python3 "$SLOT" run "$m" --who "mutants.sh $branch $m" -- \
            sh "$tree/scripts/mutants.sh" --claim "$OUT" "$chunks" "$kfile" -- mc-exec "$m" --timeout 3600 "$rtpl" >"$OUT/$m-chunk.log" 2>&1 &
        rjob=$!
        wait "$rjob"
        code=$?
        rjob=""
        if ! k="$(knum "$kfile")"; then
            [ "$code" = 99 ] && break
            mv "$OUT/$m-chunk.log" "$OUT/$m-left.log"
            say "left the run: its slot failed (exit $code) before a chunk (see $OUT/$m-left.log)"
            stop_remote
            trap - TERM INT HUP
            return
        fi
        d="$OUT/chunks/$k"
        rout="$(fill "$rout" "$k")"
        mv "$OUT/$m-chunk.log" "$d/worker.log"
        got=""
        case $code in
            0|2|3) mc-exec "$m" --get "$rout.tar" "$d/chunk.tar" >>"$d/worker.log" 2>&1 && tar -xf "$d/chunk.tar" -C "$d" && rm -f "$d/chunk.tar" && got=1 ;;
        esac
        if [ -z "$got" ]; then
            mv "$d/worker.log" "$OUT/$m-left.log"
            rm -rf "$d"
            rmdir "$OUT/claims/$k"
            if [ "$code" = 86 ] && grep -q '^mutants: checkout gone: ' "$OUT/$m-left.log"; then
                say "left the run: its checkout $base is gone (chunk $(( k + 1 ))/$chunks goes back; what was there and git worktree list: $OUT/$m-left.log)"
            else
                say "left the run: chunk $(( k + 1 ))/$chunks ended with exit $code there (see $OUT/$m-left.log); the others take it"
            fi
            stop_remote
            rm -f "$kfile"
            trap - TERM INT HUP
            return
        fi
        echo "$m" >"$d/machine"
        add_results "$d"
        rm -f "$kfile"
        [ -z "$t" ] && t="$(baseline_timeout "$d")"
    done
    trap - TERM INT HUP
    mc-exec "$m" "$clean" >/dev/null 2>&1 || say "kept its checkout $base: removing it failed"
}

# The workers join only a run of several chunks, of a branch with every change committed: they're sent its commit.
if [ "$chunks" -gt 1 ] && [ "${MUTANTS_REMOTE:-1}" != 0 ]; then
    why=""
    if ! command -v mc-exec >/dev/null 2>&1; then why="Master Control's mc-exec isn't installed"
    elif [ -z "$branch" ]; then why="no branch is checked out"
    elif [ -n "$(git status --porcelain)" ]; then why="the worktree has changes that aren't committed"
    fi
    if [ -n "$why" ]; then
        echo "mutants: on the Mac only: $why"
    else
        commit="$(git rev-parse HEAD)"
        # This run's name there, and the other runs' names: those still going are kept, those gone are removed.
        lane_name="$(printf '%s' "$branch" | tr -c 'A-Za-z0-9' '-')"
        mkdir -p "$LANES"
        lanes_keep="" lanes_dead=""
        for f in "$LANES"/*; do
            [ -f "$f" ] || continue
            n=${f##*/}
            [ "$n" = "$lane_name" ] && continue
            if is_run "$(cat "$f" 2>/dev/null)"; then lanes_keep="$lanes_keep,$n"; else lanes_dead="$lanes_dead,$n"; rm -f "$f"; fi
        done
        lanes_keep=${lanes_keep#,} lanes_dead=${lanes_dead#,}
        echo $$ >"$LANES/$lane_name"
        remote_lane "$LINUX_MACHINE" linux "$@" &
        lanes="$!:$LINUX_MACHINE"
        remote_lane "$WINDOWS_MACHINE" windows "$@" &
        lanes="$lanes $!:$WINDOWS_MACHINE"
    fi
fi
mac_lane "$@"
if [ -n "$lanes" ]; then
    # Every chunk is taken: a lane still waiting for its slot is told to stop (its .off) and stopped, and the run waits
    # only for the chunks being run. The .off comes before the look at the lane's KFILE (see --claim).
    while [ -n "$lanes" ]; do
        running=""
        for lane in $lanes; do
            pid=${lane%%:*} m=${lane#*:}
            : >"$OUT/$m.off"
            if ! kill -0 "$pid" 2>/dev/null || [ ! -f "$OUT/$m.k" ]; then
                kill "$pid" 2>/dev/null
                wait "$pid" 2>/dev/null
            else
                running="$running $lane"
            fi
        done
        lanes=${running# }
        [ -n "$lanes" ] && sleep 2
    done
    # Chunks a worker gave back after the Mac's last one go to the Mac.
    mac_lane "$@"
    tally=""
    for machine in mac "$LINUX_MACHINE" "$WINDOWS_MACHINE"; do
        n=$(cat "$OUT"/chunks/*/machine 2>/dev/null | grep -cx "$machine")
        tally="$tally, $machine $n"
    done
    echo "mutants: chunks:${tally#,}"
    # A worker's left log says why it left; the worktree holding it goes once its PR merges, so a copy is kept.
    if ls "$OUT"/*-left.log >/dev/null 2>&1; then
        keep="${MUTANTS_KEEP:-$HOME/Library/Application Support/hdm-mutants}/$(printf '%s' "${branch:-run}" | tr / -)-$(date +%Y%m%d-%H%M%S)"
        mkdir -p "$keep" && cp "$OUT"/*-left.log "$OUT/run.log" "$keep/" && echo "mutants: the workers' left logs are kept in $keep"
    fi
fi

[ -s "$OUT/memory.log" ] && echo "mutants: $(grep -c . "$OUT/memory.log") process(es) killed above ${MUTANTS_MEM_GB:-4} GB; see $OUT/memory.log"
count() { n=$(grep -c . "$R/$1" 2>/dev/null); echo "${n:-0}"; }
echo "mutants: $(count caught.txt) caught, $(count missed.txt) missed, $(count timeout.txt) timed out, $(count unviable.txt) unviable"
[ -s "$R/missed.txt" ] && sed 's/^/    missed: /' "$R/missed.txt" | head -20
exit 0
