// scripts/check.sh skips a machine marked down (`slot.py down`: dunkelherzmann's rule, reroute and don't hold work for a
// machine that stops answering), prints "<machine>: skipped (down), owed", records the owed check (`slot.py owe`) and
// passes if the machines that answer pass. Run here on a throwaway repository with stand-ins for slot.py, the worker
// runs, the Mac build, gitleaks and cargo.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const scripts = fileURLToPath(new URL("../../scripts/", import.meta.url));

// The stand-in slot.py: run takes the first lane not down (lanes joined with |, as slot.py's pooled runs) and puts
// it in {lane}, down answers from $DOWN, owe prints and logs.
const slot = `import os, subprocess, sys
log = os.environ["LOG"]
a = sys.argv[1:]
if a[0] == "run":
    lane = [l for l in a[1].split("|") if l not in os.environ.get("DOWN", "").split()][0]
    sys.exit(subprocess.call([x.replace("{lane}", lane) for x in a[a.index("--") + 1:]]))
if a[0] == "down":
    sys.exit(0 if a[1] in os.environ.get("DOWN", "").split() else 1)
if a[0] == "owe":
    open(log, "a").write("owe %s %s\\n" % (a[1], os.path.realpath(a[2])))
    print("%s: skipped (down), owed" % a[1])
    sys.exit(0)
sys.exit(2)
`;
const worker = `#!/bin/sh
echo "worker $1" >>"$LOG"
echo "hdm-check-machine: $1"
[ "$1" = "$FAIL_WORKER" ] && { echo "error: failed"; exit 1; }
exit 0
`;
const ok = "#!/bin/sh\nexit 0\n";

function check({ down = "", failWorker = "", tier = "", hosts = "", args = [], lane = "" } = {}) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-down-test-"));
    try {
        const repo = path.join(dir, "repo"), origin = path.join(dir, "origin.git"), home = path.join(dir, "home");
        const bin = path.join(dir, "bin"), log = path.join(dir, "log");
        const write = (file, text, mode = 0o755) => { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, text, { mode }); };
        for (const name of ["check.sh", "keep-failed-log.sh"]) write(path.join(repo, "scripts", name), fs.readFileSync(path.join(scripts, name)));
        write(path.join(repo, "scripts/check-worker.sh"), worker);
        write(path.join(repo, "scripts/test.sh"), ok);
        // Clippy's ratchet runs clippy itself (scripts/clippy-baseline.py): its stand-in passes.
        write(path.join(repo, "scripts/clippy-baseline.py"), "import sys\nsys.exit(0)\n");
        write(path.join(repo, "macos/scripts/build-mac.sh"), ok);
        write(path.join(repo, ".gitignore"), ".build/\n");
        for (const name of ["gitleaks", "cargo"]) write(path.join(bin, name), ok);
        write(path.join(home, ".agents/library/owner-preferences/scripts/slot.py"), slot);
        const git = (...args) => spawnSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], { encoding: "utf8" });
        git("init", "-q", "--bare", origin);
        git("init", "-q", "-b", "main", repo);
        git("-C", repo, "add", ".");
        git("-C", repo, "commit", "-qm", "base");
        git("-C", repo, "remote", "add", "origin", origin);
        git("-C", repo, "push", "-q", "origin", "main");
        git("-C", repo, "checkout", "-qb", "feat/x");
        git("-C", repo, "push", "-q", "origin", "feat/x");
        if (hosts) write(path.join(repo, "scripts/hosts.env"), hosts, 0o644);  // untracked, as on the Mac
        const env = { ...process.env, HOME: home, PATH: `${bin}:${process.env.PATH}`, LOG: log, DOWN: down, FAIL_WORKER: failWorker, CHECK_TIER: tier || "full" };
        delete env.HDM_LINUX_HOST; delete env.HDM_WINDOWS_HOST; delete env.CHECK_LINUX_LANE;
        if (lane) env.CHECK_LINUX_LANE = lane;
        delete env.CHECK_FULL; delete env.FULL_CHECK_EACH_PR; delete env.CHECK_ONLY;  // the outer run (--only too)'s tier must not reach the copy (CHECK_TIER is set above)
        const run = spawnSync("sh", [path.join(repo, "scripts/check.sh"), ...args], { encoding: "utf8", env });
        let calls = [];
        try { calls = fs.readFileSync(log, "utf8").trim().split("\n"); } catch {}
        return { status: run.status, out: run.stdout + run.stderr, calls, repo: fs.realpathSync(repo) };
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
}

// The full tier (the default here) runs every machine; the change tier leaves Linux and Windows to the nightly.
test("every machine up: each is checked and passes, nothing is owed", () => {
    const r = check();
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^linux: passed/m);
    assert.match(r.out, /^windows: passed/m);
    assert.deepEqual(r.calls.sort(), ["worker linux", "worker windows"]);
});

test("change tier: no worker is run, so a machine that is down owes nothing", () => {
    const r = check({ tier: "change", down: "windows linux linux-vm" });
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^linux: skipped \(change tier: /m);
    assert.match(r.out, /^windows: skipped \(change tier: /m);
    assert.deepEqual(r.calls, [], "no worker run, slot or owed check");
});

test("Windows down: skipped and owed, and the run passes on the machines that answer", () => {
    const r = check({ down: "windows" });
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^security: passed/m);
    assert.match(r.out, /^mac: passed/m);
    assert.match(r.out, /^linux: passed/m);
    assert.match(r.out, /^windows: skipped \(down\), owed$/m);
    assert.doesNotMatch(r.out, /^windows: (passed|FAILED)/m);
    assert.deepEqual(r.calls.sort(), [`owe windows ${r.repo}`, "worker linux"].sort());
});

test("Windows down and Linux failing: the run still fails", () => {
    const r = check({ down: "windows", failWorker: "linux" });
    assert.equal(r.status, 1, r.out);
    assert.match(r.out, /^linux: FAILED/m);
    assert.match(r.out, /^windows: skipped \(down\), owed$/m);
});

// gui and full ask for the Linux worker first, then the Mac's Linux VM.
for (const [tier, first, second] of [["gui", "linux", "linux-vm"], ["full", "linux", "linux-vm"]]) {
    test(`${tier} tier, every machine up: Linux runs on ${first}, the first of its lanes, and its line says so`, () => {
        const r = check({ tier });
        assert.match(r.out, new RegExp(`^linux: passed \\(\\w+\\) on ${first}$`, "m"));
    });

    test(`${tier} tier, ${first} down: the Linux check runs on ${second} instead, nothing owed`, () => {
        const r = check({ tier, down: first });
        assert.equal(r.status, 0, r.out);
        assert.match(r.out, new RegExp(`^linux: passed \\(\\w+\\) on ${second}$`, "m"));
        assert.deepEqual(r.calls.sort(), [`worker ${second}`, "worker windows"]);
    });
}

test("Linux down (the worker and the VM): skipped and owed the same way", () => {
    const r = check({ down: "linux linux-vm" });
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^linux: skipped \(down\), owed$/m);
    assert.match(r.out, /^windows: passed/m);
    assert.deepEqual(r.calls.sort(), ["owe linux " + r.repo, "worker windows"].sort());
});

// A hosts.env naming the default machine (the main checkout's "HDM_LINUX_HOST=linux") pinned every run to the one
// linux slot, leaving the VM idle while six checks queued behind an emulator run (2026-12-08).
test("hosts.env naming the Linux worker itself: the Linux check still takes the VM's lane", () => {
    const r = check({ hosts: "HDM_LINUX_HOST=linux\nHDM_WINDOWS_HOST=windows\n", down: "linux" });
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^linux: passed \(\w+\) on linux-vm$/m);
});

test("hosts.env naming another Linux machine: the check keeps the one linux slot and runs there", () => {
    const r = check({ hosts: "HDM_LINUX_HOST=otherbox\n", down: "linux-vm" });
    assert.equal(r.status, 0, r.out);
    assert.deepEqual(r.calls.sort(), ["worker otherbox", "worker windows"]);
});

// --linux-lane pins the Linux check to one lane: with the pool, a proof meant for the real worker went to linux-vm
// (2026-12-08). Without it the gui and full tiers take their pool, the worker first (the tests above).
for (const [how, opts] of [["--linux-lane linux-vm", { args: ["--linux-lane", "linux-vm"] }], ["--linux-lane=linux-vm", { args: ["--linux-lane=linux-vm"] }], ["CHECK_LINUX_LANE=linux-vm", { lane: "linux-vm" }]]) {
    test(`${how}: the full tier's Linux check runs on the VM, though the worker is free`, () => {
        const r = check(opts);
        assert.equal(r.status, 0, r.out);
        assert.match(r.out, /^linux: passed \(\w+\) on linux-vm$/m);
        assert.deepEqual(r.calls.sort(), ["worker linux-vm", "worker windows"]);
    });
}

test("--linux-lane linux-vm in the gui tier: its Linux check runs on the VM, though the worker is free", () => {
    const r = check({ tier: "gui", args: ["--linux-lane", "linux-vm"] });
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^linux: passed \(\w+\) on linux-vm$/m);
});

test("--linux-lane linux with the worker down: skipped and owed, not moved to the VM", () => {
    const r = check({ args: ["--linux-lane", "linux"], down: "linux" });
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^linux: skipped \(down\), owed$/m);
    assert.deepEqual(r.calls.sort(), [`owe linux ${r.repo}`, "worker windows"].sort());
});

// The change tier runs no Linux or Windows check: asking it for one refuses, not a green run that tested
// nothing (Reviewer, PR 313).
for (const [how, opts] of [["--linux-lane linux", { args: ["--linux-lane", "linux"] }], ["CHECK_LINUX_LANE=linux", { lane: "linux" }],
    ["--only linux", { args: ["--only", "linux"] }],
    ["--only security,windows", { args: ["--only", "security,windows"] }]]) {
    test(`change tier with ${how}: refused with the tiers that run it`, () => {
        const r = check({ tier: "change", ...opts });
        assert.equal(r.status, 2, r.out);
        assert.match(r.out, /the change tier runs no Linux or Windows check .*CHECK_FULL=1/);
        assert.deepEqual(r.calls, []);
    });
}

test("change tier with --only security: runs as asked", () => {
    const r = check({ tier: "change", args: ["--only", "security"] });
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^security: passed/m);
});

test("--linux-lane with another name, or beside a hosts.env naming another machine, stops with a message", () => {
    let r = check({ args: ["--linux-lane", "otherbox"] });
    assert.equal(r.status, 2, r.out);
    assert.match(r.out, /--linux-lane takes linux .* or linux-vm/);
    r = check({ args: ["--linux-lane", "linux"], hosts: "HDM_LINUX_HOST=otherbox\n" });
    assert.equal(r.status, 2, r.out);
    assert.match(r.out, /HDM_LINUX_HOST names otherbox/);
});
