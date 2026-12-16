// scripts/nightly.sh, the full gates nightly and before a release: the full check, Android by main-android.py's
// record, mutants on the day's diff and a Designer line for changed window pictures; a failure writes one queue line;
// each stage stopped at 3x its estimate; an unreachable worker woken and checked again once.
// Run here on a throwaway repository with stand-ins for check.sh, mutants.sh, main-android.py, slot.py, mctl and the
// Wake-on-LAN packet.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const nightly = fileURLToPath(new URL("../../scripts/nightly.sh", import.meta.url));
const skip = process.platform === "win32" && "nightly.sh runs on the Mac";

const write = (file, text, mode = 0o755) => {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, text, { mode });
};
const git = (...args) => spawnSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], { encoding: "utf8" });

// The stand-ins log what ran to $LOG; CHECK_RC, MISSED and ANDROID choose their results, CHECK_SLEEP makes the check
// hang, UNREACH makes Linux fail as unreachable (a rerun with --only passes).
const checkSh = `#!/bin/sh
echo "check $CHECK_FULL $*" >>"$LOG"
case "$*" in *--only*) echo "linux: passed (x)"; exit 0 ;; esac
[ -n "\${CHECK_SLEEP:-}" ] && sleep "$CHECK_SLEEP"
[ -n "\${UNREACH:-}" ] && echo "    stop-check-jobs: linux: jobs failed: mctl: unreachable: the worker didn't answer: No route to host"
[ -n "\${PANIC:-}" ] && echo "    linux: thread 'a' panicked: internal error: entered unreachable code"
if [ "\${CHECK_RC:-0}" = 0 ]; then echo "mac: passed (x)"; echo "linux: passed (x)"; else echo "mac: passed (x)"; echo "linux: FAILED (x), see l"; fi
exit "\${CHECK_RC:-0}"
`;
const mutantsSh = `#!/bin/sh
echo "mutants $MUTANTS_BASE $MUTANTS_REMOTE" >>"$LOG"
echo "mutants: 4 caught, \${MISSED:-0} missed, 0 timed out, 0 unviable"
`;
const mainAndroid = `import json, os, subprocess, sys
NAME = "herbs-download-manager"
PATHS = ("android/", "core/")
def touches(files):
    return [f for f in files if f.startswith(PATHS)]
if __name__ == "__main__" and sys.argv[1:] == ["run"]:
    open(os.environ["LOG"], "a").write("android run\\n")
    head = subprocess.run(["git", "-C", os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    p = os.path.join(os.environ["QUEUE_DIR"], "main-android.json")
    json.dump({NAME: {"sha": head, "result": os.environ.get("ANDROID", "passed"), "fails": ["T.a"] if os.environ.get("ANDROID") == "failed" else []}}, open(p, "w"))
`;
// mctl answers once the Wake-on-LAN stand-in has run (AWAKE file), or always with ANSWERS=1.
const mctl = `#!/bin/sh
if [ -n "\${ANSWERS:-}" ] || [ -f "$AWAKE" ]; then echo '{"$2": {"ok": true}}'; else echo '{"$2": {"ok": false}}'; fi
`;
const wol = `#!/bin/sh
echo "wol $1" >>"$LOG"; touch "$AWAKE"; echo "sent"
`;
const slot = `import subprocess, sys
a = sys.argv[1:]
sys.exit(subprocess.call(a[a.index("--") + 1:]) if a[0] == "run" else 2)
`;

function setup() {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-nightly-test-"));
    const r = { dir, repo: path.join(dir, "repo"), origin: path.join(dir, "origin.git"), queue: path.join(dir, "queue"),
        wt: path.join(dir, "wt"), log: path.join(dir, "log"), bin: path.join(dir, "bin") };
    write(path.join(r.repo, "scripts/nightly.sh"), fs.readFileSync(nightly));
    write(path.join(r.repo, "scripts/check.sh"), checkSh);
    write(path.join(r.repo, "scripts/mutants.sh"), mutantsSh);
    write(path.join(r.repo, "android/scripts/main-android.py"), mainAndroid, 0o644);
    write(path.join(r.repo, "android/scripts/slot-lane.sh"), "#!/bin/sh\necho android-any\n");
    write(path.join(r.repo, "core/src/a.rs"), "a\n", 0o644);
    write(path.join(r.dir, "slot.py"), slot, 0o644);
    write(path.join(r.dir, "mctl"), mctl);
    write(path.join(r.dir, "wol"), wol);
    fs.mkdirSync(r.queue, { recursive: true });
    git("init", "-q", "--bare", r.origin);
    git("init", "-q", "-b", "main", r.repo);
    git("-C", r.repo, "add", ".");
    git("-C", r.repo, "commit", "-qm", "base");
    git("-C", r.repo, "remote", "add", "origin", r.origin);
    git("-C", r.repo, "push", "-q", "origin", "main");
    r.commit = (files) => {
        for (const f of files) write(path.join(r.repo, f), `${Math.random()}\n`, 0o644);
        git("-C", r.repo, "add", ".");
        git("-C", r.repo, "commit", "-qm", "change");
        git("-C", r.repo, "push", "-q", "origin", "main");
        return git("-C", r.repo, "rev-parse", "HEAD").stdout.trim();
    };
    r.run = (env = {}) => {
        try { fs.rmSync(r.log); } catch {}
        const run = spawnSync("sh", [path.join(r.repo, "scripts/nightly.sh")], { encoding: "utf8", env: { ...process.env,
            QUEUE_DIR: r.queue, NIGHTLY_WT: r.wt, SLOT_PY: path.join(r.dir, "slot.py"), LOG: r.log, NIGHTLY_NOTIFY: "0",
            MCTL: path.join(r.dir, "mctl"), NIGHTLY_WOL: path.join(r.dir, "wol"), AWAKE: path.join(r.dir, "awake"),
            MC_MACHINES: path.join(r.dir, "no-machines.json"), NIGHTLY_WAKE_SLEEP: "0", NIGHTLY_POLL: "1", ...env } });
        let calls = [];
        try { calls = fs.readFileSync(r.log, "utf8").trim().split("\n"); } catch {}
        let queue = "";
        try { queue = fs.readFileSync(path.join(r.queue, "herbs-download-manager.md"), "utf8"); } catch {}
        return { status: run.status, out: run.stdout + run.stderr, calls, queue };
    };
    r.remove = () => fs.rmSync(dir, { recursive: true, force: true });
    return r;
}

test("every gate passes: nothing queued, and the same main again runs nothing", { skip }, () => {
    const r = setup();
    try {
        const head = r.commit(["core/src/b.rs"]);
        const c = r.run();
        assert.equal(c.status, 0, c.out);
        assert.deepEqual(c.calls, ["check 1 main", "android run", `mutants ${git("-C", r.repo, "rev-parse", "HEAD^").stdout.trim()} 0`]);
        assert.equal(c.queue, "");
        assert.match(fs.readFileSync(path.join(r.queue, "nightly-herbs-download-manager.txt"), "utf8"), new RegExp(`^${head} passed `));
        assert.equal(git("-C", r.wt, "rev-parse", "HEAD").stdout.trim(), head, "the gates ran on origin/main");
        const again = r.run();
        assert.equal(again.status, 0, again.out);
        assert.match(again.out, /passed already; nothing new/);
        assert.deepEqual(again.calls, []);
    } finally {
        r.remove();
    }
});

test("failures: one queue line names each failed gate and the logs, mutants skipped; the next night runs again", { skip }, () => {
    const r = setup();
    try {
        r.commit(["core/src/b.rs"]);
        const c = r.run({ CHECK_RC: "1", ANDROID: "failed", MISSED: "2" });
        assert.equal(c.status, 1, c.out);
        const lines = c.queue.trim().split("\n");
        assert.equal(lines.length, 1, c.queue);
        assert.match(lines[0], /^- \[ \] herbs-download-manager, nightly \d{4}-\d\d-\d\d \(main [0-9a-f]{7}\): full check \(linux\); android \(T\.a\)\. Logs: .*nightly-hdm-/);
        assert.ok(!c.calls.some((x) => x.startsWith("mutants")), c.calls.join("\n"));
        assert.match(c.out, /mutants: skipped, a gate above failed/);
        assert.ok(!c.calls.some((x) => x.startsWith("wol")), "a failure that isn't unreachable wakes nothing");
        r.commit(["core/src/c.rs"]);
        const panic = r.run({ CHECK_RC: "1", PANIC: "1" });
        assert.ok(!panic.calls.some((x) => x.includes("--only")), "a test's own 'unreachable' is no reason to check again");
        assert.ok(r.run().calls.includes("check 1 main"), "a failed main is checked again");
    } finally {
        r.remove();
    }
});

test("missed mutants on an otherwise green night fail it", { skip }, () => {
    const r = setup();
    try {
        r.commit(["core/src/b.rs"]);
        const c = r.run({ MISSED: "2" });
        assert.equal(c.status, 1, c.out);
        assert.match(c.queue, /: mutants \(2 missed\)\. Logs: /);
    } finally {
        r.remove();
    }
});

test("a stage past 3x its estimate is stopped and fails the night; mutants don't run", { skip }, () => {
    const r = setup();
    try {
        r.commit(["core/src/b.rs"]);
        const t0 = Date.now();
        const c = r.run({ CHECK_SLEEP: "60", NIGHTLY_EST: "check=1" });
        assert.equal(c.status, 1, c.out);
        assert.ok(Date.now() - t0 < 30000, `stopped in ${Date.now() - t0} ms`);
        assert.match(c.out, /STOPPED check after 0 min, 3x its estimate/);
        assert.match(c.queue, /: full check \(stopped at 3x its estimate\)\. Logs: /);
        assert.deepEqual(c.calls.filter((x) => !x.startsWith("android")), ["check 1 main"]);
        const stages = fs.readdirSync(path.join(r.queue, "logs")).map((d) => path.join(r.queue, "logs", d, "stages.tsv"));
        assert.match(fs.readFileSync(stages[0], "utf8"), /^check\t[0-9]+\ts\n/);
    } finally {
        r.remove();
    }
});

test("an unreachable worker is woken and checked again once; the night passes", { skip }, () => {
    const r = setup();
    try {
        r.commit(["core/src/b.rs"]);
        const c = r.run({ CHECK_RC: "1", UNREACH: "1" });
        assert.equal(c.status, 0, c.out);
        assert.deepEqual(c.calls.filter((x) => !x.startsWith("android") && !x.startsWith("mutants")),
            ["check 1 main", "wol linux", "check 1 main --only linux"]);
        assert.match(c.out, /linux doesn't answer Master Control: sent/);
        assert.match(c.out, /linux answers after the wake/);
    } finally {
        r.remove();
    }
});

test("an unreachable worker that answers again is checked again without a wake; one that stays silent fails", { skip }, () => {
    const r = setup();
    try {
        r.commit(["core/src/b.rs"]);
        const c = r.run({ CHECK_RC: "1", UNREACH: "1", ANSWERS: "1" });
        assert.equal(c.status, 0, c.out);
        assert.ok(!c.calls.some((x) => x.startsWith("wol")), c.calls.join("\n"));
        assert.ok(c.calls.includes("check 1 main --only linux"), c.calls.join("\n"));
        r.commit(["core/src/c.rs"]);
        const silent = r.run({ CHECK_RC: "1", UNREACH: "1", NIGHTLY_WOL: "/usr/bin/true", NIGHTLY_WAKE_ROUNDS: "2" });
        assert.equal(silent.status, 1, silent.out);
        assert.match(silent.out, /linux still doesn't answer; its check stays failed/);
        assert.match(silent.queue, /: full check \(linux\)/);
    } finally {
        r.remove();
    }
});

test("estimates come from past nights' finished runs (90% quantile, at least 20 minutes), else the default", { skip }, () => {
    const r = setup();
    try {
        r.commit(["core/src/b.rs"]);
        assert.match(r.run({ CHECK_RC: "1" }).out, /check: estimate 150 min, stopped at 450 min/);
        const past = (name, rows) => write(path.join(r.queue, "logs", name, "stages.tsv"), rows, 0o644);
        past("nightly-hdm-20000101-0300", "check\t3000\t1\nmutants\t60\t1\n");
        past("nightly-hdm-20000102-0300", "check\t4200\t1\nmutants\t60\t1\n");
        past("nightly-hdm-20000103-0300", "check\t3600\t1\ncheck\t99999\t0\nmutants\t60\t1\n");
        const c = r.run();
        assert.match(c.out, /check: estimate 70 min, stopped at 210 min/);
        assert.match(c.out, /mutants: estimate 20 min, stopped at 60 min/);
        past("nightly-hdm-20000104-0300", "check\t3600\t1\nmutants\t3600\ts\n");
        past("nightly-hdm-20000105-0300", "check\t3600\t1\nmutants\t7200\ts\n");
        r.commit(["core/src/c.rs"]);
        assert.match(r.run().out, /mutants: estimate 80 min, stopped at 240 min/, "each stop in a row doubles it");
        past("nightly-hdm-20000106-0300", "check\t3600\t1\nmutants\t60\t1\n");
        r.commit(["core/src/d.rs"]);
        assert.match(r.run().out, /mutants: estimate 20 min, stopped at 60 min/, "a finished run ends the streak");
    } finally {
        r.remove();
    }
});

test("Android: a pass at an earlier main holds when nothing since touches what its tests cover", { skip }, () => {
    const r = setup();
    try {
        const first = r.commit(["core/src/b.rs"]);
        fs.writeFileSync(path.join(r.queue, "main-android.json"), JSON.stringify({ "herbs-download-manager": { sha: first, result: "passed" } }));
        r.commit(["docs/x.md"]);
        const c = r.run();
        assert.equal(c.status, 0, c.out);
        assert.ok(!c.calls.includes("android run"), c.calls.join("\n"));
        r.commit(["android/app/A.kt"]);
        assert.ok(r.run().calls.includes("android run"), "an Android change runs it");
    } finally {
        r.remove();
    }
});

test("changed window pictures queue a Designer pass; the day's diff starts at the last nightly", { skip }, () => {
    const r = setup();
    try {
        const first = r.commit(["core/src/b.rs"]);
        assert.equal(r.run().status, 0);
        r.commit(["app/tests/snapshots/settings/a.png", "app/tests/snapshots/add/b.png", "app/tests/snapshots/add/c.json"]);
        const c = r.run();
        assert.equal(c.status, 0, c.out);
        assert.ok(c.calls.includes(`mutants ${first} 0`), c.calls.join("\n"));
        assert.match(c.queue, /^- \[ \] herbs-download-manager, nightly .*: the Designer on 2 window pictures changed since [0-9a-f]{7} \(add,settings\)/);
    } finally {
        r.remove();
    }
});

test("a failure on a night with changed pictures: one failure line and the Designer's own line", { skip }, () => {
    const r = setup();
    try {
        r.commit(["app/tests/snapshots/add/b.png"]);
        const c = r.run({ CHECK_RC: "1" });
        assert.equal(c.status, 1, c.out);
        const lines = c.queue.trim().split("\n");
        assert.equal(lines.length, 2, c.queue);
        assert.match(lines[0], /the Designer on 1 window pictures/);
        assert.match(lines[1], /: full check \(linux\)\. Logs: /);
    } finally {
        r.remove();
    }
});
