// scripts/check.sh --only MACHINE (or CHECK_ONLY) reruns one machine at the same commit and tier, taking the others'
// passed lines from the earlier run's record of that exact commit (.build/check/runs/SHA.TIER). One machine's flake
// no longer costs a full rerun (#294, #297 each paid one), and a passed line for every machine at the head is still
// the only way to exit 0: a machine left out with no earlier pass at this commit fails.
// Run here on a throwaway repository with stand-ins for slot.py, the worker runs, the Mac build, gitleaks and cargo.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const scripts = fileURLToPath(new URL("../../scripts/", import.meta.url));

const slot = `import os, subprocess, sys
a = sys.argv[1:]
if a[0] == "run":
    open(os.environ["LOG"], "a").write("slot %s\\n" % a[1])
    sys.exit(subprocess.call([x.replace("{lane}", a[1].split("|")[0]) for x in a[a.index("--") + 1:]]))
if a[0] == "down":
    sys.exit(1)
sys.exit(2)
`;
// A worker run fails when its machine is in FAIL (e.g. "windows"); the Mac test fails when FAIL names mac.
const worker = `#!/bin/sh\necho "worker $1" >>"$LOG"\necho "hdm-check-machine: $1"\ncase " $FAIL " in *" $1 "*) exit 1 ;; esac\nexit 0\n`;
const mac = `#!/bin/sh\necho "mac test" >>"$LOG"\ncase " $FAIL " in *" mac "*) exit 1 ;; esac\nexit 0\n`;
const ok = "#!/bin/sh\nexit 0\n";

// A repo with a code change on feat/x, pushed; returns run(args, env) for check.sh there and commit() for a new one.
function setup() {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-only-test-"));
    const repo = path.join(dir, "repo"), origin = path.join(dir, "origin.git"), home = path.join(dir, "home");
    const bin = path.join(dir, "bin"), log = path.join(dir, "log");
    const write = (file, text, mode = 0o755) => { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, text, { mode }); };
    for (const name of ["check.sh", "keep-failed-log.sh"]) write(path.join(repo, "scripts", name), fs.readFileSync(path.join(scripts, name)));
    write(path.join(repo, "scripts/check-worker.sh"), worker);
    write(path.join(repo, "scripts/test.sh"), mac);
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
    let n = 0;
    const commit = () => {
        write(path.join(repo, "core/src/a.rs"), `// ${n++}\n`, 0o644);
        git("-C", repo, "add", ".");
        git("-C", repo, "commit", "-qm", "change");
        git("-C", repo, "push", "-q", "origin", "feat/x");
    };
    commit();
    const run = (args = [], extra = {}) => {
        fs.rmSync(log, { force: true });
        const env = { ...process.env, HOME: home, PATH: `${bin}:${process.env.PATH}`, LOG: log, FAIL: "" };
        for (const k of ["HDM_LINUX_HOST", "HDM_WINDOWS_HOST", "CHECK_FULL", "CHECK_TIER", "CHECK_ONLY", "FULL_CHECK_EACH_PR", "CHECK_LINUX_LANE"]) delete env[k];
        env.CHECK_TIER = "full";  // the change tier leaves Linux and Windows to the nightly
        Object.assign(env, extra);
        const r = spawnSync("sh", [path.join(repo, "scripts/check.sh"), ...args], { encoding: "utf8", env });
        let calls = [];
        try { calls = fs.readFileSync(log, "utf8").trim().split("\n"); } catch {}
        return { status: r.status, out: r.stdout + r.stderr, calls: calls.sort() };
    };
    return { run, commit, done: () => fs.rmSync(dir, { recursive: true, force: true }) };
}

test("a Windows flake: --only windows reruns Windows alone and keeps the others' passes from the same commit", () => {
    const t = setup();
    try {
        const first = t.run([], { FAIL: "windows" });
        assert.equal(first.status, 1, first.out);
        assert.match(first.out, /^windows: FAILED/m);
        const again = t.run(["--only", "windows"]);
        assert.equal(again.status, 0, again.out);
        assert.deepEqual(again.calls, ["slot windows", "worker windows"], "only Windows ran");
        assert.match(again.out, /^windows: passed \([0-9a-f]+\) on windows$/m);
        assert.match(again.out, /^linux: passed \([0-9a-f]+\) on linux \(earlier run, same commit\)$/m);
        assert.match(again.out, /^mac: passed \([0-9a-f]+\) \(earlier run, same commit\)$/m);
        assert.match(again.out, /^security: passed \([0-9a-f]+\) \(earlier run, same commit\)$/m);
        // That run's passes are the record now: another rerun at the commit finds all four.
        const third = t.run(["--only=mac"]);
        assert.equal(third.status, 0, third.out);
        assert.deepEqual(third.calls, ["mac test", "slot mac"]);
        assert.match(third.out, /^windows: passed \([0-9a-f]+\) on windows \(earlier run, same commit\)$/m);
    } finally { t.done(); }
});

test("a machine left out that failed earlier fails: every machine needs a pass at the commit", () => {
    const t = setup();
    try {
        t.run([], { FAIL: "linux windows" });
        const r = t.run(["--only", "windows"]);
        assert.equal(r.status, 1, r.out);
        assert.match(r.out, /^linux: FAILED \([0-9a-f]+\), not run \(--only windows\).*no record of linux.*add it to --only/m);
        assert.match(r.out, /^windows: passed/m);
        const both = t.run(["--only", "linux,windows"]);
        assert.equal(both.status, 0, both.out);
        assert.deepEqual(both.calls, ["slot linux|linux-vm", "slot windows", "worker linux", "worker windows"]);
    } finally { t.done(); }
});

test("a new commit: the earlier run's passes don't count", () => {
    const t = setup();
    try {
        assert.equal(t.run().status, 0);
        t.commit();
        const r = t.run(["--only", "windows"]);
        assert.equal(r.status, 1, r.out);
        for (const m of ["security", "mac", "linux"]) assert.match(r.out, new RegExp(`^${m}: FAILED .*not run \\(--only windows\\)`, "m"));
    } finally { t.done(); }
});

test("another tier's run doesn't count, and CHECK_ONLY works like --only", () => {
    const t = setup();
    try {
        assert.equal(t.run().status, 0);
        const r = t.run([], { CHECK_ONLY: "windows", CHECK_TIER: "gui" });
        assert.equal(r.status, 1, r.out);
        assert.match(r.out, /^only: windows/m);
        assert.match(r.out, /^linux: FAILED .*not run/m);
        assert.doesNotMatch(r.out, /full check recorded/);
        const same = t.run([], { CHECK_ONLY: "windows" });
        assert.equal(same.status, 0, same.out);
        assert.deepEqual(same.calls, ["slot windows", "worker windows"]);
    } finally { t.done(); }
});

test("no earlier run: --only fails the rest", () => {
    const t = setup();
    try {
        const r = t.run(["--only", "linux"]);
        assert.equal(r.status, 1, r.out);
        assert.match(r.out, /^windows: FAILED .*no record of windows/m);
    } finally { t.done(); }
});

test("--only takes only security, mac, linux and windows", () => {
    const t = setup();
    try {
        const r = t.run(["--only", "android"]);
        assert.equal(r.status, 2, r.out);
        assert.match(r.out, /--only takes security, mac, linux or windows, not "android"/);
        assert.equal(t.run(["--only"]).status, 2);
        const glob = t.run(["--only", "*"]);
        assert.equal(glob.status, 2, glob.out);
        assert.match(glob.out, /not "\*"/);
        assert.match(t.run(["--only", ","]).out, /--only names no machine/);
        assert.equal(t.run(["--bogus"]).status, 2);
    } finally { t.done(); }
});

// A pinned Linux lane (--linux-lane) takes only a pass from that lane: a pass on the worker doesn't prove the VM.
test("--linux-lane linux-vm with Linux left out: an earlier pass on linux doesn't count, one on linux-vm does", () => {
    const t = setup();
    try {
        assert.equal(t.run().status, 0);  // the stand-in slot.py grants the pool's first lane, linux in the full tier
        const r = t.run(["--only", "mac", "--linux-lane", "linux-vm"]);
        assert.equal(r.status, 1, r.out);
        assert.match(r.out, /^linux: FAILED .*on linux, not on the pinned lane linux-vm/m);
        assert.equal(t.run(["--only", "linux", "--linux-lane", "linux-vm"]).status, 0);
        const again = t.run(["--only", "mac", "--linux-lane", "linux-vm"]);
        assert.equal(again.status, 0, again.out);
        assert.match(again.out, /^linux: passed \([0-9a-f]+\) on linux-vm \(earlier run, same commit\)$/m);
    } finally { t.done(); }
});
