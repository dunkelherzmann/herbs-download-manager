// scripts/mutants.sh takes the Mac's slot a few mutants at a time, so a scripts/check.sh waiting for it isn't held up
// for the whole run. Run here on a throwaway repository with a stand-in cargo and a stand-in slot.py.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("../../scripts/mutants.sh", import.meta.url));

// Lists MUTANTS mutants; a run reports its shard's mutants (every third one missed) and logs its arguments and the
// source it saw. The first run also edits the worktree, as a session may between two chunks.
const cargo = `#!/bin/sh
[ "$2" = --version ] && exit 0
case " $* " in *" --list "*) [ -n "$FAIL_LIST" ] && exit 1; i=0; while [ $i -lt $MUTANTS ]; do echo "m$i"; i=$((i+1)); done; exit 0 ;; esac
out= shard=0/1 skip= diff=
while [ $# -gt 0 ]; do
    case $1 in
        --output) out=$2; shift ;;
        --in-diff) diff=$2; shift ;;
        --shard) shard=$2; shift ;;
        --baseline) skip=$2; shift ;;
        --timeout) echo "timeout $2" >>"$LOG"; shift ;;
    esac
    shift
done
echo "run $shard baseline=\${skip:-run} source=$(cat src.rs)" >>"$LOG"
[ -n "$SLOW" ] && sleep "$SLOW"
if [ -n "$WATCH" ]; then
    # Three oversized processes of this run: one in its copy of the tree, one built into a target folder outside it,
    # and one left without its parent in a process group of its own (as cargo-mutants gives each cargo it starts).
    copy="$WATCH/cargo-mutants-$(basename "$WORKTREE")-Ab12Cd.tmp"
    for hog in "$copy/big" "$WATCH/target/debug/deps/big" "$WATCH/orphan/late"; do
        mkdir -p "$(dirname "$hog")"
        echo 'echo $$ >"$0.pid"; while :; do sleep 1; done' >"$hog"
    done
    sh "$copy/big" & own=$!
    sh "$WATCH/target/debug/deps/big" & target=$!
    perl -e 'setpgrp; if (fork) { sleep 2; exit } exec "sh", $ARGV[0]' "$WATCH/orphan/late"
    : >"$WATCH/grown"
    sleep 3
    for pair in own:$own target:$target "orphan:$(cat "$WATCH/orphan/late.pid")"; do
        if kill -0 \${pair#*:} 2>/dev/null; then echo "\${pair%:*} alive" >>"$LOG"; kill -9 \${pair#*:}; else echo "\${pair%:*} killed" >>"$LOG"; fi
    done
fi
[ -n "$KILLTOP" ] && kill -KILL "$(cat "$WORKTREE/.build/mutants/run.pid")"
echo edited >"$WORKTREE/src.rs"
[ -n "$diff" ] && echo "diff $(grep -c '^+original' "$diff")" >>"$LOG"
if [ -n "$SECOND" ] && [ "\${shard%/*}" = 0 ]; then
    # The base moves up to HEAD (the branch got merged) and the script is started again in the same worktree.
    git -C "$WORKTREE" update-ref refs/heads/base HEAD
    sh "$WORKTREE/scripts/mutants.sh" >>"$LOG.second" 2>&1
    echo "second exit $?" >>"$LOG"
fi
[ "$shard" = "$FAIL_SHARD" ] && exit 4
# A lock on the results left by a holder killed outright, while the run goes.
[ -n "$STALE_LOCK" ] && [ "\${shard%/*}" = 0 ] && mkdir -p "$WORKTREE/.build/mutants/adding"
mkdir -p "$out/mutants.out"
[ -z "$skip" ] && printf '{"outcomes":[{"scenario":"Baseline","phase_results":[{"phase":"Build","duration":9},{"phase":"Test","duration":40.2}]}]}' >"$out/mutants.out/outcomes.json"
if [ -n "$STOP" ]; then
    mkdir -p "$out/mutants.out"
    echo m0 >"$out/mutants.out/missed.txt"
    kill -TERM $PPID
    exec sleep 3
fi
k=\${shard%/*} n=\${shard#*/} i=0 code=0
while [ $i -lt $MUTANTS ]; do
    if [ $((i * n / MUTANTS)) = $k ]; then
        if [ $((i % 3)) = 0 ]; then echo "m$i" >>"$out/mutants.out/missed.txt"; code=2; else echo "m$i" >>"$out/mutants.out/caught.txt"; fi
    fi
    i=$((i+1))
done
exit $code
`;

// The real ps, but a shell running a script named "big" is shown as 8 GB, and one running "late" once $WATCH/grown is
// there: the watchdog sees oversized processes without any being made. The first listing after that fails. Without -ww
// it cuts its lines at COLUMNS, as Linux's ps does even into a pipe.
const ps = `#!/bin/sh
case "$2" in *rss=*) [ -f "$WATCH/grown" ] && [ ! -f "$WATCH/failed" ] && { : >"$WATCH/failed"; exit 1; } ;; esac
case "$*" in *ww*) width=1- ;; *) width=1-\${COLUMNS:-} ;; esac
/bin/ps "$@" | awk -v spec="$2" -v watch="$WATCH" -v grown="$([ -f "$WATCH/grown" ] && echo 1)" '
    BEGIN { n = split(spec, column, ","); for (i = 1; i <= n; i++) if (column[i] == "rss=") rss = i }
    rss && watch != "" && ($0 ~ /[ \\/]sh [^ ]*\\/big$/ || (grown && $0 ~ /[ \\/]sh [^ ]*\\/late$/)) { $rss = 8388608 }
    { print }' | cut -c"$width"
`;

// BUSY names a slot someone else holds for a minute, far longer than the run: whoever queues for it waits.
// DOWN names machines marked down (slot.py down MACHINE exits 0 for them).
const slot = `import os, subprocess, sys, time
log = os.environ["LOG"]
if sys.argv[1] == "down":
    open(log, "a").write("asked down %s\\n" % sys.argv[2])
    sys.exit(0 if sys.argv[2] in os.environ.get("DOWN", "").split() else 1)
if os.environ.get("BUSY") == sys.argv[2]:
    open(log, "a").write("busy %s\\n" % sys.argv[2])
    time.sleep(60)
open(log, "a").write("take %s %s\\n" % (sys.argv[2], sys.argv[sys.argv.index("--who") + 1]))
if os.environ.get("ORPHAN"):  # the script is force-killed while this chunk still waits for the slot
    import signal, time
    os.kill(os.getppid(), signal.SIGKILL)
    time.sleep(0.5)
code = subprocess.call(sys.argv[sys.argv.index("--") + 1:])
open(log, "a").write("release\\n")
sys.exit(code)
`;

// Master Control's mc-exec for the workers "linux" and "windows": files put and got live in $FAKE/MACHINE by name; a
// chunk runs the stand-in cargo here with the chunk's shard and time limit and packs its results as the worker does.
// FAIL_MACHINE can't be reached (exit 255); FAIL_CHUNK ("linux 1/12", or "linux *" for any) fails those chunks there.
const mcExec = `#!/bin/sh
m=$1; shift
[ "$1" = --timeout ] && shift 2
[ "$m" = "$FAIL_MACHINE" ] && { echo "mc-exec: can't reach $m" >&2; exit 255; }
store="$FAKE/$m"; mkdir -p "$store"
name() { printf '%s' "$1" | sed 's/.*[\\\\/]//'; }
case $1 in
    --put) cp "$2" "$store/$(name "$3")"; exit ;;
    --get) cp "$store/$(name "$2")" "$3"; exit ;;
esac
case $1 in
    *"echo %TEMP%"*) echo 'C:\\Users\\t\\AppData\\Local\\Temp'; exit 0 ;;
    *'echo $HOME'*) echo "$FAKE/$m-home"; exit 0 ;;
    *"worktree remove"*) echo "$m clean" >>"$LOG"; echo "$m dropped $(printf '%s' "$1" | sed -n 's/.*update-ref -d \\([^ ;]*\\).*/\\1/p')" >>"$LOG"; exit 0 ;;
    *"worktree add"*)
        echo "$m setup $(printf '%s' "$1" | sed -n 's/.*--detach [^ ]* \\([0-9a-f]*\\).*/\\1/p')" >>"$LOG"
        echo "$m disk $(printf '%s' "$1" | sed -n 's/.*worker-disk\\.py --machine [^ ]* --need-gb [0-9]* --on [^ ]* --sweep [^ ]* --prefix hdm-mutants- \\(--keep=[^ ]* --dead=[^ ]*\\).*/\\1/p')" >>"$LOG"
        case " $LOW_DISK " in *" $m "*) echo "disk low on $m: 1.2 GB free on /tmp, a build here needs 8 GB; free some space there" >&2; exit 3 ;; esac
        cargo mutants --version; exit 0 ;;
    *"--chunk "*)
        shard=$(printf '%s' "$1" | sed -n 's/.*--shard \\([0-9]*\\/[0-9]*\\).*/\\1/p')
        limit=$(printf '%s' "$1" | sed -n 's/.*\\(--baseline skip --timeout [0-9]*\\).*/\\1/p')
        case $1 in *'"--in-diff"'*) [ -f "$store/$(name "$(printf '%s' "$1" | sed -n 's/.*"--in-diff" "\\([^"]*\\)".*/\\1/p')")" ] || exit 9 ;; esac
        case " $GONE " in *" $m "*)
            # The worker's checkout emptied under the lane (Windows, 2026-12-06 18:46): its guard reports and exits 86.
            case $1 in *"mutants: checkout gone: "*) ;; *) exit 9 ;; esac
            echo "mutants: checkout gone: $(printf '%s' "$1" | sed -n 's/.*checkout gone: \\([^"]*\\)".*/\\1/p')"
            echo "worktree list: main only"
            echo "$m gone" >>"$LOG"
            exit 86 ;;
        esac
        echo "$m $shard" >>"$LOG"
        [ -n "$STOP_RUN" ] && { kill -TERM "$(cat "$WORKTREE/.build/mutants/run.pid")"; sleep 2; }
        case "$m $shard" in $FAIL_CHUNK) exit 1 ;; esac
        d=$(mktemp -d)
        (cd "$WORKTREE" && cargo mutants --output "$d" --shard "$shard" $limit)
        code=$?
        tar -cf "$store/\${shard%/*}.tar" -C "$d" .
        rm -rf "$d"
        exit $code ;;
esac
echo "mc-exec stand-in: unknown command: $1" >&2
exit 7
`;

function mutants(count, { withSlot = true, branch = false, workers = false, env = {}, then = null, before = () => {} } = {}) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-mutants-test-"));
    try {
        // Named after its own temporary folder: a watchdog test running at the same time elsewhere must not match it.
        const repo = path.join(dir, path.basename(dir)), home = path.join(dir, "home"), log = path.join(dir, "log"), tmp = path.join(dir, "tmp");
        fs.mkdirSync(tmp);
        before(tmp, repo, home);
        const write = (file, text, mode) => { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, text, { mode }); };
        write(path.join(repo, "scripts/mutants.sh"), fs.readFileSync(script));
        // scripts/send-commit.sh (its own test: send-commit.test.mjs) notes what it sends where; FAIL_SEND names a machine.
        write(path.join(repo, "scripts/send-commit.sh"), `#!/bin/sh\necho "send $*" >>"$LOG"\n[ "$1" != "$FAIL_SEND" ]\n`);
        write(path.join(repo, "src.rs"), "original\n");
        write(path.join(home, ".cargo/bin/cargo"), cargo, 0o755);
        if (env.WATCH || env.COLUMNS) write(path.join(home, ".cargo/bin/ps"), ps, 0o755);
        if (withSlot) write(path.join(home, ".agents/library/owner-preferences/scripts/slot.py"), slot);
        // Without workers, an mc-exec that fails the test if called: the Mac's real one must never be reached.
        write(path.join(home, ".cargo/bin/mc-exec"), workers ? mcExec : `#!/bin/sh\necho "mc-exec $1" >>"$LOG"\nexit 99\n`, 0o755);
        const git = (...args) => spawnSync("git", ["-C", repo, "-c", "user.name=t", "-c", "user.email=t@t", ...args]);
        spawnSync("git", ["init", "-q", repo]);
        if (branch) {
            // src.rs differs from the branch "base", and the chunks must still see "original".
            write(path.join(repo, "src.rs"), "before\n");
            write(path.join(repo, ".gitignore"), ".build/\n");
            git("add", ".gitignore", "src.rs", "scripts"); git("commit", "-qm", "base"); git("branch", "base");
            write(path.join(repo, "src.rs"), "original\n"); git("commit", "-qam", "change");
        }
        const fake = path.join(dir, "workers");
        const clean = { ...process.env, HOME: home, LOG: log, TMPDIR: tmp, MUTANTS: String(count), WORKTREE: repo, FAIL_SHARD: "", FAIL_LIST: "", SECOND: "", STOP: "", ORPHAN: "", WATCH: "", KILLTOP: "", SLOW: "", BUSY: "", STALE_LOCK: "", DOWN: "", LOW_DISK: "", STOP_RUN: "", GONE: "", FAKE: fake, FAIL_MACHINE: "", FAIL_SEND: "", FAIL_CHUNK: "", HDM_LINUX_HOST: "linux", HDM_WINDOWS_HOST: "windows", MUTANTS_BASE: "base", ...env };
        for (const name of ["SLOT_HELD", "MUTANTS_CHUNK", "MUTANTS_JOBS", "MUTANTS_REMOTE", "MUTANTS_LOCK_WAIT"]) if (!(name in env)) delete clean[name];
        const start = (vars) => spawnSync("sh", [path.join(repo, "scripts/mutants.sh"), ...(branch ? [] : ["--all"])], { encoding: "utf8", env: vars, timeout: 120e3 });
        const snapshots = () => fs.readdirSync(tmp).filter((name) => name.startsWith("hdm-mutants.")).sort();
        const run = start(clean);
        const left = snapshots();
        const again = then && start({ ...clean, ...then });
        const read = (file) => { try { return fs.readFileSync(file, "utf8").trim().split("\n"); } catch { return []; } };
        return {
            name: path.basename(repo), head: git("rev-parse", "HEAD").stdout.toString().trim(), status: run.status, out: run.stdout + run.stderr, log: read(log), left,
            windowsLeft: (() => { try { return fs.readFileSync(path.join(repo, ".build/mutants/windows-left.log"), "utf8"); } catch { return ""; } })(),
            kept: (() => {
                const k = path.join(home, "Library/Application Support/hdm-mutants");
                if (!fs.existsSync(k)) return [];
                return fs.readdirSync(k).map((name) => ({ name, files: fs.readdirSync(path.join(k, name)).sort(), windowsLeft: fs.existsSync(path.join(k, name, "windows-left.log")) ? fs.readFileSync(path.join(k, name, "windows-left.log"), "utf8") : "" }));
            })(),
            lanes: fs.existsSync(path.join(home, ".cache/hdm-mutants-lanes")) ? fs.readdirSync(path.join(home, ".cache/hdm-mutants-lanes")).sort() : [],
            againStatus: again?.status, againLeft: then ? snapshots() : undefined,
            memory: read(path.join(repo, ".build/mutants/memory.log")),
            caught: read(path.join(repo, ".build/mutants/mutants.out/caught.txt")),
            missed: read(path.join(repo, ".build/mutants/mutants.out/missed.txt")),
        };
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
}

const posix = { skip: process.platform === "win32" };

test("a long run releases the slot after every chunk and loses no results", posix, () => {
    const r = mutants(12);
    assert.equal(r.status, 0, r.out);
    assert.deepEqual(r.log.map((l) => l.split(" ")[0]).filter((w) => w !== "timeout"),
        ["take", "run", "release", "take", "run", "release", "take", "run", "release"], r.log.join("\n"));
    assert.equal(r.caught.length + r.missed.length, 12);
    assert.equal(new Set([...r.caught, ...r.missed]).size, 12);
    assert.match(r.out, /8 caught, 4 missed, 0 timed out, 0 unviable/);
});

test("later chunks skip the baseline, keep its timeout, and test the source the run started with", posix, () => {
    const r = mutants(12);
    const runs = r.log.filter((l) => l.startsWith("run "));
    assert.deepEqual(runs, ["run 0/3 baseline=run source=original", "run 1/3 baseline=skip source=original", "run 2/3 baseline=skip source=original"]);
    assert.deepEqual(r.log.filter((l) => l.startsWith("timeout ")), ["timeout 121", "timeout 121"]);
});

test("a failing chunk stops the run and keeps the results before it", posix, () => {
    const r = mutants(12, { env: { FAIL_SHARD: "1/3" } });
    assert.equal(r.status, 1, r.out);
    assert.equal(r.caught.length + r.missed.length, 4);
    assert.equal(r.log.filter((l) => l.startsWith("run ")).length, 2);
});

test("without slot.py, or inside a slot already, it is one run", posix, () => {
    for (const options of [{ withSlot: false }, { env: { SLOT_HELD: "1" } }]) {
        const r = mutants(12, options);
        assert.equal(r.status, 0, r.out);
        assert.deepEqual(r.log, ["run 0/1 baseline=run source=original"]);
        assert.equal(r.caught.length + r.missed.length, 12);
    }
});

test("nothing to mutate takes no slot", posix, () => {
    const r = mutants(0);
    assert.equal(r.status, 0, r.out);
    assert.deepEqual(r.log, []);
});

test("a second run in the same worktree is refused and changes nothing", posix, () => {
    const r = mutants(12, { branch: true, env: { SECOND: "1" } });
    assert.equal(r.status, 0, r.out);
    assert.deepEqual(r.log.filter((l) => l.startsWith("second ")), ["second exit 2"]);
    assert.deepEqual(r.log.filter((l) => l.startsWith("diff ")), ["diff 1", "diff 1", "diff 1"], r.log.join("\n"));
});

test("a second run is refused too where COLUMNS would cut the first one's command short", posix, () => {
    const r = mutants(12, { branch: true, env: { SECOND: "1", COLUMNS: "20" } });
    assert.equal(r.status, 0, r.out);
    assert.deepEqual(r.log.filter((l) => l.startsWith("second ")), ["second exit 2"]);
});

test("a stopped single run leaves what it found in mutants.out", posix, () => {
    const r = mutants(12, { env: { SLOT_HELD: "1", STOP: "1" } });
    assert.notEqual(r.status, 0, r.out);
    assert.deepEqual(r.missed, ["m0"]);
});

test("a chunk still queued when the script is force-killed never runs", posix, () => {
    const r = mutants(12, { env: { ORPHAN: "1" } });
    assert.deepEqual(r.log.filter((l) => l.startsWith("run ")), [], r.log.join("\n"));
});

test("MUTANTS_OUT moves the results", posix, () => {
    const out = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-mutants-out-"));
    try {
        const r = mutants(4, { env: { MUTANTS_OUT: out } });
        assert.equal(r.status, 0, r.out);
        assert.equal(r.caught.length + r.missed.length, 0);
        assert.ok(fs.existsSync(path.join(out, "mutants.out/caught.txt")));
    } finally {
        fs.rmSync(out, { recursive: true, force: true });
    }
});

test("messages name the folder MUTANTS_OUT moved the results to", posix, () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-mutants-said-"));
    try {
        const out = path.join(dir, "out"), env = { MUTANTS_OUT: out, SLOT_HELD: "1" };
        for (const [more, file] of [[{ FAIL_LIST: "1" }, "run.log"], [{ FAIL_SHARD: "0/1" }, "mutants.out"], [{ WATCH: path.join(dir, "watch") }, "memory.log"]]) {
            const r = mutants(3, { env: { ...env, ...more } });
            assert.ok(r.out.includes(path.join(out, file)), r.out);
            assert.ok(!r.out.includes(".build/mutants"), r.out);
        }
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
});

test("a relative MUTANTS_OUT keeps the results", posix, () => {
    const name = "hdm-mutants-rel-" + process.pid;
    const out = path.join(process.cwd(), name);
    try {
        const r = mutants(4, { env: { MUTANTS_OUT: name } });
        assert.equal(r.status, 0, r.out);
        assert.match(r.out, /2 caught, 2 missed/, r.out);
    } finally {
        fs.rmSync(out, { recursive: true, force: true });
    }
});

const running = (pid) => /^[^Z]/.test(spawnSync("ps", ["-o", "stat=", "-p", String(pid)], { encoding: "utf8" }).stdout.trim());
const idle = (file) => {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, "while :; do sleep 1; done\n");
    return spawn("sh", [file], { stdio: "ignore" });
};

test("the memory watchdog kills this run's processes wherever they are, and not a same-named checkout's", posix, () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-mutants-watch-"));
    let other, alive;
    try {
        const r = mutants(3, { env: { SLOT_HELD: "1", WATCH: dir }, before: (tmp, repo) => {
            // Oversized and named like this run's copy, but another run's: a checkout of the same name elsewhere.
            other = idle(path.join(dir, "elsewhere", `cargo-mutants-${path.basename(repo)}-Zz99Zz.tmp`, "big"));
        } });
        alive = running(other.pid);
        assert.equal(r.status, 0, r.out);
        assert.deepEqual(r.log.filter((l) => /^(own|target|orphan) /.test(l)), ["own killed", "target killed", "orphan killed"], r.log.join("\n"));
        assert.ok(alive, r.memory.join("\n"));
        assert.equal(r.memory.length, 3, r.memory.join("\n"));
        assert.match(r.out, /3 process\(es\) killed above 4 GB/);
    } finally {
        other?.kill("SIGKILL");
        fs.rmSync(dir, { recursive: true, force: true });
    }
});

test("a setting that isn't a whole number is named, and nothing runs", posix, () => {
    const bad = [["MUTANTS_MEM_GB", "4.5"], ["MUTANTS_MEM_GB", "four"], ["MUTANTS_MEM_GB", "08"], ["MUTANTS_CHUNK", "2.5"], ["MUTANTS_CHUNK", "0"], ["MUTANTS_JOBS", "two"], ["MUTANTS_JOBS", "0"]];
    for (const [name, value] of bad) {
        const r = mutants(12, { env: { [name]: value } });
        assert.equal(r.status, 2, `${name}=${value}: ${r.out}`);
        assert.ok(r.out.startsWith(`mutants: ${name} must be a whole number`) && r.out.includes(`"${value}"`), `${name}=${value}: ${r.out}`);
        assert.deepEqual(r.log, [], `${name}=${value}`);
    }
});

test("a run.pid whose pid another program has taken doesn't refuse a run", posix, () => {
    let other;
    try {
        const r = mutants(3, { env: { SLOT_HELD: "1" }, before: (tmp, repo) => {
            other = spawn("sleep", ["30"], { stdio: "ignore" });
            fs.mkdirSync(path.join(repo, ".build/mutants"), { recursive: true });
            fs.writeFileSync(path.join(repo, ".build/mutants/run.pid"), `${other.pid}\n`);
        } });
        assert.equal(r.status, 0, r.out);
        assert.equal(r.caught.length + r.missed.length, 3);
    } finally {
        other?.kill("SIGKILL");
    }
});

test("snapshots named the old way go once a day old, unless in use or not a copy of the tree", posix, () => {
    const gone = "hdm-mutants.Ab12Cd", fresh = "hdm-mutants.Ef34Gh", used = "hdm-mutants.Ij56Kl", other = "hdm-mutants.backup";
    const twoDaysAgo = new Date(Date.now() - 2 * 86400e3);
    let chunk;
    try {
        const r = mutants(3, { env: { SLOT_HELD: "1" }, before: (tmp) => {
            for (const name of [gone, fresh]) {
                fs.mkdirSync(path.join(tmp, name, "repo/scripts"), { recursive: true });
                fs.writeFileSync(path.join(tmp, name, "repo/scripts/mutants.sh"), "");
            }
            chunk = idle(path.join(tmp, used, "repo/scripts/mutants.sh"));
            fs.mkdirSync(path.join(tmp, other));
            for (const name of [gone, used, other]) fs.utimesSync(path.join(tmp, name), twoDaysAgo, twoDaysAgo);
        } });
        assert.equal(r.status, 0, r.out);
        assert.deepEqual(r.left, [fresh, used, other]);
    } finally {
        chunk?.kill("SIGKILL");
    }
});

test("the next run removes the snapshot a killed run left behind, and leaves a live run's and other folders alone", posix, () => {
    const live = `hdm-mutants.${process.pid}.Ab12Cd`, other = "hdm-mutants.backup.d";
    const r = mutants(12, { env: { KILLTOP: "1" }, then: { KILLTOP: "" }, before: (tmp) => { fs.mkdirSync(path.join(tmp, live)); fs.mkdirSync(path.join(tmp, other)); } });
    assert.equal(r.left.length, 3, r.left.join(" "));
    assert.equal(r.againStatus, 0);
    assert.deepEqual(r.againLeft, [live, other]);
});

test("a snapshot whose run has gone but a chunk still uses is left alone", posix, () => {
    // 99999 is above the Mac's highest pid, so its run is gone; the chunk left running from it still reads the copy.
    const used = "hdm-mutants.99999.Ab12Cd";
    let chunk;
    try {
        const r = mutants(3, { env: { SLOT_HELD: "1" }, before: (tmp) => {
            const hog = path.join(tmp, used, "repo/scripts/mutants.sh");
            fs.mkdirSync(path.dirname(hog), { recursive: true });
            fs.writeFileSync(hog, "while :; do sleep 1; done\n");
            chunk = spawn("sh", [hog], { stdio: "ignore" });
        } });
        assert.equal(r.status, 0, r.out);
        assert.deepEqual(r.left, [used]);
    } finally {
        chunk?.kill("SIGKILL");
    }
});

// Chunks on the workers too (merge-order 31): each worker gets the commit over the local network and takes the next chunk no one
// has taken, in its own slot, so the run ends sooner; the report is the one the Mac prints.
const ran = (r) => r.log.filter((l) => /^(linux|windows) \d+\/\d+$/.test(l));
const macRuns = (r) => r.log.filter((l) => /^take mac /.test(l));

test("with the workers, every chunk runs once on the Mac, Linux or Windows, each in its own slot", posix, () => {
    const r = mutants(60, { branch: true, workers: true, env: { SLOW: "0.3" } });
    assert.equal(r.status, 0, r.out);
    assert.equal(r.caught.length + r.missed.length, 60, r.log.join("\n"));
    assert.equal(new Set([...r.caught, ...r.missed]).size, 60);
    const shards = r.log.filter((l) => l.startsWith("run ")).map((l) => l.split(" ")[1]);
    assert.equal(shards.length, 12, r.log.join("\n"));
    assert.equal(new Set(shards).size, 12, r.log.join("\n"));
    for (const machine of ["linux", "windows"]) {
        assert.ok(ran(r).some((l) => l.startsWith(machine + " ")), `no chunk on ${machine}:\n${r.log.join("\n")}`);
        assert.ok(r.log.some((l) => l.startsWith(`take ${machine} mutants.sh `)), `${machine}'s slot never taken`);
        assert.ok(r.log.includes(`${machine} setup ${r.head}`), `${machine} didn't check out ${r.head}:\n${r.log.join("\n")}`);
        assert.ok(r.log.includes(`${machine} clean`), `${machine}'s checkout left behind`);
        const ref = r.log.map((l) => l.match(new RegExp(`^send ${machine} ${r.head} (refs/checks/run/${r.head}-\\d+)${machine === "windows" ? " --windows" : ""}$`))?.[1]).find(Boolean);
        assert.ok(ref, `${machine} wasn't sent the commit:\n${r.log.join("\n")}`);
        assert.ok(r.log.includes(`${machine} dropped ${ref}`), `${ref} left on ${machine}`);
    }
    assert.ok(macRuns(r).length > 0, "no chunk on the Mac");
    assert.match(r.out, /40 caught, 20 missed, 0 timed out, 0 unviable/);
    assert.match(r.out, /chunks: mac \d+, linux \d+, windows \d+/);
});

test("each worker runs its own baseline first and keeps its time limit after", posix, () => {
    const r = mutants(60, { branch: true, workers: true, env: { SLOW: "0.3" } });
    // One baseline per machine that ran a chunk: a worker's speed sets its own limit.
    const baselines = r.log.filter((l) => / baseline=run /.test(l)).length;
    assert.equal(baselines, 3, r.log.join("\n"));
});

test("a worker that can't be reached leaves the run, and the others take its chunks", posix, () => {
    const r = mutants(60, { branch: true, workers: true, env: { SLOW: "0.1", FAIL_MACHINE: "windows" } });
    assert.equal(r.status, 0, r.out);
    assert.equal(r.caught.length + r.missed.length, 60);
    assert.ok(!ran(r).some((l) => l.startsWith("windows ")));
    assert.match(r.out, /windows/);
});

test("a worker the commit can't be sent to leaves the run, and the others take its chunks", posix, () => {
    const r = mutants(60, { branch: true, workers: true, env: { SLOW: "0.1", FAIL_SEND: "windows" } });
    assert.equal(r.status, 0, r.out);
    assert.equal(r.caught.length + r.missed.length, 60);
    assert.ok(!r.log.some((l) => l.startsWith("windows setup")), r.log.join("\n"));
    assert.match(r.out, /windows left the run: [0-9a-f]+ couldn't be sent there/);
});

test("a chunk that fails on a worker goes back to the queue, and that worker leaves the run", posix, () => {
    const r = mutants(60, { branch: true, workers: true, env: { SLOW: "0.3", FAIL_CHUNK: "linux *" } });
    assert.equal(r.status, 0, r.out);
    assert.equal(r.caught.length + r.missed.length, 60, r.log.join("\n"));
    assert.equal(new Set([...r.caught, ...r.missed]).size, 60);
    assert.equal(ran(r).filter((l) => l.startsWith("linux ")).length, 1, `linux took more chunks after failing:\n${r.log.join("\n")}`);
    assert.match(r.out, /linux left the run/);
});

test("the workers aren't used with changes that aren't committed, nor with MUTANTS_REMOTE=0", posix, () => {
    const dirty = (tmp, repo) => { fs.mkdirSync(repo, { recursive: true }); fs.writeFileSync(path.join(repo, "new.rs"), ""); };
    for (const [options, why] of [[{ branch: true, workers: true, before: dirty }, /aren't committed/], [{ branch: true, workers: true, env: { MUTANTS_REMOTE: "0" } }, null]]) {
        const r = mutants(12, options);
        assert.equal(r.status, 0, r.out);
        assert.deepEqual(r.log.filter((l) => /^(linux|windows|send) /.test(l)), [], r.log.join("\n"));
        assert.equal(r.caught.length + r.missed.length, 12);
        if (why) assert.match(r.out, why);
    }
});

test("a worker whose slot stays busy takes no chunk and doesn't hold the run up", posix, () => {
    const began = Date.now();
    const r = mutants(60, { branch: true, workers: true, env: { SLOW: "0.1", BUSY: "linux" } });
    assert.ok(Date.now() - began < 40e3, `the run waited for linux's slot:\n${r.log.join("\n")}`);
    assert.equal(r.status, 0, r.out);
    assert.ok(r.log.includes("busy linux"), r.log.join("\n"));
    const shards = r.log.filter((l) => l.startsWith("run ")).map((l) => l.split(" ")[1]);
    assert.equal(shards.length, 12, r.log.join("\n"));
    assert.equal(new Set(shards).size, 12);
    assert.equal(r.caught.length + r.missed.length, 60);
    assert.ok(!ran(r).some((l) => l.startsWith("linux ")), r.log.join("\n"));
    assert.ok(r.log.includes("linux clean"), `linux's checkout left behind:\n${r.log.join("\n")}`);
    assert.match(r.out, /chunks: mac \d+, linux 0, windows \d+/);
});

test("a lock on the results left by a killed holder is broken, and the run ends with every result", posix, () => {
    for (const workers of [false, true]) {
        const r = mutants(60, { branch: true, workers, env: { STALE_LOCK: "1", MUTANTS_LOCK_WAIT: "2" } });
        assert.equal(r.status, 0, r.out);
        assert.equal(r.caught.length + r.missed.length, 60, r.log.join("\n"));
        assert.equal(new Set([...r.caught, ...r.missed]).size, 60);
    }
});

test("a worker marked down is skipped without being reached, and the others take its chunks", posix, () => {
    const r = mutants(60, { branch: true, workers: true, env: { SLOW: "0.1", DOWN: "windows" } });
    assert.equal(r.status, 0, r.out);
    assert.ok(r.log.includes("asked down windows"), r.log.join("\n"));
    assert.ok(!r.log.some((l) => l.startsWith("windows ")), `windows was reached:\n${r.log.join("\n")}`);
    assert.ok(ran(r).some((l) => l.startsWith("linux ")), r.log.join("\n"));
    assert.equal(r.caught.length + r.missed.length, 60);
    assert.match(r.out, /windows skipped: marked down/);
});

test("a run of one chunk leaves the workers alone", posix, () => {
    const r = mutants(4, { branch: true, workers: true });
    assert.equal(r.status, 0, r.out);
    assert.deepEqual(r.log.filter((l) => /^(linux|windows) /.test(l)), []);
});

test("the Windows chunk runner runs the command with its output folder, keeps its log and status, and packs the folder", () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-mutants-job-"));
    try {
        const chunk = path.join(dir, "3");
        const job = fileURLToPath(new URL("../../scripts/mutants-job.py", import.meta.url));
        // Stands in for cargo mutants: its last two arguments are the --output the runner adds.
        const r = spawnSync("python3", [job, "--mem-gb", "4", "--chunk", chunk, "--", "sh", "-c",
            'echo building; mkdir -p "$3/mutants.out"; echo "m1 $1" >"$3/mutants.out/caught.txt"; exit 2', "sh", "--shard"], { encoding: "utf8" });
        assert.equal(r.status, 2, r.stderr);
        assert.match(fs.readFileSync(path.join(chunk, "run.log"), "utf8"), /building/);
        const listed = spawnSync("tar", ["-tf", chunk + ".tar"], { encoding: "utf8" }).stdout;
        assert.match(listed, /mutants\.out\/caught\.txt/);
        assert.match(listed, /memory\.log/);
        const out = path.join(dir, "got");
        fs.mkdirSync(out);
        spawnSync("tar", ["-xf", chunk + ".tar", "-C", out]);
        assert.equal(fs.readFileSync(path.join(out, "mutants.out/caught.txt"), "utf8"), "m1 --shard\n");
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
});

// The workers' disks (2026-12-06: Linux's filled twice). Each lane's checkout, results and cargo-mutants' copies of the
// tree live in its own folders there, which it removes when it ends or is stopped; what a run that has gone left
// behind is removed by the next lane there; and a disk without room for a chunk's build is named as the cause.
const lanesDir = (home) => path.join(home, ".cache/hdm-mutants-lanes");

test("a run stopped while its workers run chunks removes its folders on both", posix, () => {
    const r = mutants(60, { branch: true, workers: true, env: { SLOW: "0.3", STOP_RUN: "1" } });
    assert.notEqual(r.status, 0, r.out);
    for (const machine of ["linux", "windows"]) assert.ok(r.log.includes(`${machine} clean`), `${machine}'s folders left behind:\n${r.log.join("\n")}`);
});

test("a lane removes there what runs that have gone left, and keeps what runs still going use", posix, () => {
    let live;
    try {
        const r = mutants(60, { branch: true, workers: true, env: { SLOW: "0.1" }, before: (tmp, repo, home) => {
            fs.mkdirSync(lanesDir(home), { recursive: true });
            // 99999 is above the Mac's highest pid: that run has gone. The other is a mutants.sh still going.
            fs.writeFileSync(path.join(lanesDir(home), "gone-branch"), "99999\n");
            live = spawn("sh", ["-c", "sleep 60; :", "mutants.sh"], { stdio: "ignore" });
            fs.writeFileSync(path.join(lanesDir(home), "live-branch"), `${live.pid}\n`);
        } });
        assert.equal(r.status, 0, r.out);
        for (const machine of ["linux", "windows"]) {
            const said = r.log.find((l) => l.startsWith(`${machine} disk `));
            assert.equal(said, `${machine} disk --keep=live-branch --dead=gone-branch`, r.log.join("\n"));
        }
        assert.deepEqual(r.lanes, ["live-branch"], "the run's own name or the gone one is still listed");
    } finally {
        live?.kill("SIGKILL");
    }
});

test("a worker whose disk is low leaves the run saying so, and the others take its chunks", posix, () => {
    const r = mutants(60, { branch: true, workers: true, env: { SLOW: "0.1", LOW_DISK: "linux" } });
    assert.equal(r.status, 0, r.out);
    assert.equal(r.caught.length + r.missed.length, 60);
    assert.ok(!ran(r).some((l) => l.startsWith("linux ")), r.log.join("\n"));
    assert.match(r.out, /mutants: linux left the run: disk low on linux: 1\.2 GB free on \/tmp, a build here needs 8 GB/);
    assert.ok(r.log.includes("linux clean"), r.log.join("\n"));
});

test("a worker whose checkout is gone leaves at once, naming it, and logs what it found there", posix, () => {
    const r = mutants(60, { branch: true, workers: true, env: { SLOW: "0.1", GONE: "windows" } });
    assert.equal(r.status, 0, r.out);
    assert.equal(r.caught.length + r.missed.length, 60);
    // The stand-in's echo makes the fake path's "\t" a tab; real Windows paths keep their backslashes.
    assert.equal(r.log.filter((l) => l === "windows gone").length, 1, `windows tried again after its checkout went:\n${r.log.join("\n")}`);
    assert.match(r.out, /mutants: windows left the run: its checkout C:\\Users.*\\Temp\\hdm-mutants-[\w-]+ is gone \(chunk \d+\/12 goes back; what was there and git worktree list: .*windows-left\.log\)/);
    assert.match(r.windowsLeft, /mutants: checkout gone: C:\\Users.*\\Temp\\hdm-mutants-[\w-]+/);
    assert.match(r.windowsLeft, /worktree list: main only/);
    // The left log outlives the worktree: a copy goes under ~/Library/Application Support/hdm-mutants/<branch>-<time>/ (a cleaner app empties ~/Library/Logs).
    assert.equal(r.kept.length, 1, JSON.stringify(r.kept));
    assert.deepEqual(r.kept[0].files, ["run.log", "windows-left.log"]);
    assert.match(r.kept[0].windowsLeft, /mutants: checkout gone: /);
    assert.match(r.out, /mutants: the workers' left logs are kept in .*Library\/Application Support\/hdm-mutants\//);
});

test("each worker's chunk first checks its checkout is there, and lists the folders and worktrees when not", () => {
    const text = fs.readFileSync(script, "utf8");
    assert.match(text, /gone="\[ -f \$base\/scripts\/mutants\.sh \] \|\| \{ echo \\"mutants: checkout gone: \$base\\"; date; ls -la --time-style=full-iso \$base \$base\.out \$base\.tmp 2>&1; cd ~\/Projects\/herbs-download-manager && git worktree list; exit 86; \}; "/);
    assert.match(text, /gone="\(if not exist \$base\\\\scripts\\\\mutants-job\.py \(echo mutants: checkout gone: \$base& echo %DATE% %TIME%& dir \/a \/t:c \$base\*& dir \/a \/t:w \$base& cd \/d \$repo& git worktree list& exit 86\)\) & "/);
    assert.match(text, /rtpl="\$\{gone\}cd \/d \$base && /);
    assert.match(text, /rtpl="\$\{gone\}cd \$base && /);
});

test("Linux's lane works in its home's .cache on disk, not /tmp, and clears its copies after each chunk", () => {
    // /tmp there is a 12 GB tmpfs with per-user quotas: every chunk's build stopped with "Disk quota exceeded" (2026-12-10).
    const text = fs.readFileSync(script, "utf8");
    assert.match(text, /base="\$home\/\.cache\/\$name" sep=\//);
    assert.doesNotMatch(text, /base="\/tmp\//);
    assert.match(text, /\$\(disk "\$home\/\.cache"\)/);
    assert.match(text, /rtpl="\$\{gone\}cd \$base && TMPDIR=\$base\.tmp PATH=\\\$HOME\/\.cargo\/bin:\\\$PATH CARGO_PROFILE_DEV_DEBUG=line-tables-only /);
    assert.match(text, /c=\\\$\?; rm -rf \$base\.tmp; mkdir -p \$base\.tmp; tar -cf /);
});
