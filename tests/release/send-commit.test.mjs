// scripts/send-commit.sh sends a commit to a worker's clone over the local network through Master Control (a git
// bundle of what the clone lacks, mc-exec --put, then a fetch there), so check.sh's Linux and Windows runs and their
// install gates never need GitHub (C8, 2026-12-13). The "worker" here is a clone in a throwaway home: the stand-in
// mc-exec runs its command with HOME there, as the Linux worker's sh would.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const scripts = fileURLToPath(new URL("../../scripts/", import.meta.url));

// The stand-in mc-exec: `--put LOCAL ~/X` copies into the worker's home, a command runs there with sh; DOWN_MACHINE
// answers 255, as an unreachable machine does.
const mcExec = `#!/bin/sh
echo "$*" >>"$CALLS"
[ "$1" = "$DOWN_MACHINE" ] && { echo "mc-exec: $1 did not answer" >&2; exit 255; }
if [ "$2" = --put ]; then cp "$3" "$WORKER_HOME/\${4#\\~/}"; exit; fi
cd "$WORKER_HOME" && HOME="$WORKER_HOME" exec sh -c "$2"
`;

const git = (...args) => {
    const r = spawnSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], { encoding: "utf8" });
    assert.equal(r.status, 0, `git ${args.join(" ")}: ${r.stderr}`);
    return r.stdout.trim();
};

// The Mac's checkout, two commits ahead of the worker's clone of it.
function setUp() {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-send-commit-"));
    const mac = path.join(dir, "mac"), home = path.join(dir, "home"), bin = path.join(dir, "bin");
    const clone = path.join(home, "Projects", "herbs-download-manager");
    fs.mkdirSync(path.join(mac, "scripts"), { recursive: true });
    fs.copyFileSync(path.join(scripts, "send-commit.sh"), path.join(mac, "scripts", "send-commit.sh"));
    fs.copyFileSync(path.join(scripts, "full-check-gate.sh"), path.join(mac, "scripts", "full-check-gate.sh"));
    fs.mkdirSync(bin);
    fs.writeFileSync(path.join(bin, "mc-exec"), mcExec, { mode: 0o755 });
    git("init", "-q", "-b", "main", mac);
    fs.writeFileSync(path.join(mac, "a.txt"), "1\n");
    git("-C", mac, "add", ".");
    git("-C", mac, "commit", "-qm", "one");
    fs.mkdirSync(path.dirname(clone), { recursive: true });
    git("clone", "-q", mac, clone);
    // The clone's origin stands for GitHub, out of reach here.
    git("-C", clone, "remote", "set-url", "origin", path.join(dir, "no-github.git"));
    for (const n of ["2", "3"]) {
        fs.writeFileSync(path.join(mac, "a.txt"), `${n}\n`);
        git("-C", mac, "commit", "-qam", `c${n}`);
    }
    const calls = path.join(dir, "calls");
    const env = { ...process.env, PATH: `${bin}:${process.env.PATH}`, WORKER_HOME: home, CALLS: calls, TMPDIR: dir };
    delete env.DOWN_MACHINE;
    const send = (...args) => {
        try { fs.rmSync(calls); } catch {}
        const r = spawnSync("sh", [path.join(mac, "scripts", "send-commit.sh"), ...args], { encoding: "utf8", env });
        const called = fs.existsSync(calls) ? fs.readFileSync(calls, "utf8").trim().split("\n") : [];
        return { status: r.status, out: r.stdout + r.stderr, calls: called };
    };
    return { dir, mac, home, clone, env, send, remove: () => fs.rmSync(dir, { recursive: true, force: true }) };
}

test("a commit the clone lacks arrives as REF, through a bundle of only what it lacks, and leaves nothing behind", () => {
    const t = setUp();
    try {
        const sha = git("-C", t.mac, "rev-parse", "HEAD");
        const r = t.send("linux", sha, `refs/checks/run/${sha}-1`);
        assert.equal(r.status, 0, r.out);
        assert.equal(git("-C", t.clone, "rev-parse", `refs/checks/run/${sha}-1`), sha);
        assert.ok(r.calls.some((c) => /^linux --put \S+hdm-send-\S+\.bundle ~\/hdm-send-/.test(c)), r.calls.join("\n"));
        assert.deepEqual(fs.readdirSync(t.home), ["Projects"], "the bundle is removed there");
        assert.equal(fs.readdirSync(t.dir).filter((f) => f.endsWith(".bundle")).length, 0, "and here");
        assert.equal(spawnSync("git", ["-C", t.mac, "for-each-ref", "refs/checks"], { encoding: "utf8" }).stdout, "", "no ref left here");
    } finally {
        t.remove();
    }
});

test("a commit the clone already holds only gets REF set, with no bundle sent", () => {
    const t = setUp();
    try {
        const first = git("-C", t.mac, "rev-parse", "HEAD~2");
        const r = t.send("linux", first, "refs/checks/full/abc");
        assert.equal(r.status, 0, r.out);
        assert.equal(git("-C", t.clone, "rev-parse", "refs/checks/full/abc"), first);
        assert.ok(!r.calls.some((c) => c.includes("--put")), r.calls.join("\n"));
    } finally {
        t.remove();
    }
});

test("an unreachable machine fails the send, saying so", () => {
    const t = setUp();
    try {
        const sha = git("-C", t.mac, "rev-parse", "HEAD");
        t.env.DOWN_MACHINE = "windows";
        const down = spawnSync("sh", [path.join(t.mac, "scripts", "send-commit.sh"), "windows", sha, "refs/checks/run/x", "--windows"],
            { encoding: "utf8", env: t.env });
        assert.equal(down.status, 1, down.stdout + down.stderr);
        assert.match(down.stderr, /can't read the clone's commits on windows/);
    } finally {
        t.remove();
    }
});

test("the install gate takes a record in the clone itself while its origin (GitHub) is out of reach", () => {
    const t = setUp();
    try {
        const sha = git("-C", t.mac, "rev-parse", "HEAD");
        const tree = git("-C", t.mac, "rev-parse", "HEAD^{tree}");
        git("-C", t.clone, "fetch", "-q", t.mac, "main");
        git("-C", t.clone, "merge", "-q", "--ff-only", "FETCH_HEAD");
        const gate = () => spawnSync("sh", [path.join(t.mac, "scripts", "full-check-gate.sh"), t.clone], { encoding: "utf8", env: t.env });
        const before = gate();
        assert.equal(before.status, 1, before.stdout + before.stderr);
        assert.match(before.stderr, /can't read the full checks recorded on origin, and \S+ holds none/);
        assert.equal(t.send("linux", sha, `refs/checks/full/${tree}`).status, 0);
        const after = gate();
        assert.equal(after.status, 0, after.stdout + after.stderr);
        assert.match(after.stdout, /full check passed at /);
    } finally {
        t.remove();
    }
});

// check-worker.sh --send: the commit goes first, and a failed send runs nothing there.
test("check-worker runs nothing when the commit can't be sent", () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-worker-send-"));
    try {
        fs.mkdirSync(path.join(dir, "scripts"));
        fs.copyFileSync(path.join(scripts, "check-worker.sh"), path.join(dir, "scripts", "check-worker.sh"));
        fs.writeFileSync(path.join(dir, "scripts", "send-commit.sh"), `#!/bin/sh\necho "send $*" >>"$CALLS"\nexit "$SEND"\n`);
        fs.writeFileSync(path.join(dir, "mc-exec"), `#!/bin/sh\necho "mc $*" >>"$CALLS"\nexit 0\n`, { mode: 0o755 });
        const calls = path.join(dir, "calls");
        const run = (send) => {
            try { fs.rmSync(calls); } catch {}
            const r = spawnSync("sh", [path.join(dir, "scripts", "check-worker.sh"), "windows", "RUN", "CLEAN", "--send", "abc", "refs/checks/run/abc-1", "--windows"],
                { encoding: "utf8", env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, CALLS: calls, SEND: send } });
            return { status: r.status, out: r.stdout, calls: fs.readFileSync(calls, "utf8").trim().split("\n") };
        };
        const ok = run("0");
        assert.equal(ok.status, 0, ok.out);
        assert.deepEqual(ok.calls, ["send windows abc refs/checks/run/abc-1 --windows", "mc windows RUN", "mc windows CLEAN"]);
        const no = run("1");
        assert.equal(no.status, 1);
        assert.match(no.out, /the commit under test couldn't be sent to windows/);
        assert.deepEqual(no.calls, ["send windows abc refs/checks/run/abc-1 --windows"]);
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
});

test("a copy cut short is removed there", () => {
    const t = setUp();
    try {
        const sha = git("-C", t.mac, "rev-parse", "HEAD");
        t.env.FAIL_PUT = "1";
        const bin = path.join(t.dir, "bin", "mc-exec");
        fs.writeFileSync(bin, fs.readFileSync(bin, "utf8").replace('if [ "$2" = --put ]; then',
            'if [ "$2" = --put ] && [ -n "$FAIL_PUT" ]; then : >"$WORKER_HOME/${4#\\~/}"; exit 1; fi\nif [ "$2" = --put ]; then'));
        const r = spawnSync("sh", [path.join(t.mac, "scripts", "send-commit.sh"), "linux", sha, "refs/checks/run/x"], { encoding: "utf8", env: t.env });
        assert.equal(r.status, 1, r.stdout + r.stderr);
        assert.match(r.stderr, /can't copy the bundle to linux/);
        assert.deepEqual(fs.readdirSync(t.home), ["Projects"], "the partial bundle is gone");
    } finally {
        t.remove();
    }
});

test("check-worker stopped during the send still runs the clean step, which deletes the run ref", async () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-worker-stop-"));
    try {
        fs.mkdirSync(path.join(dir, "scripts"));
        fs.copyFileSync(path.join(scripts, "check-worker.sh"), path.join(dir, "scripts", "check-worker.sh"));
        // A slow send; stop-check-jobs.py finds nothing to stop.
        fs.writeFileSync(path.join(dir, "scripts", "send-commit.sh"), `#!/bin/sh\necho "send $*" >>"$CALLS"\nsleep 2\n`);
        fs.writeFileSync(path.join(dir, "scripts", "stop-check-jobs.py"), "import sys\nsys.exit(0)\n");
        fs.writeFileSync(path.join(dir, "mc-exec"), `#!/bin/sh\necho "mc $*" >>"$CALLS"\nexit 0\n`, { mode: 0o755 });
        const calls = path.join(dir, "calls");
        const { spawn } = await import("node:child_process");
        const child = spawn("sh", [path.join(dir, "scripts", "check-worker.sh"), "linux", "RUN", "CLEAN", "--send", "abc", "refs/checks/run/abc-1"],
            { env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, CALLS: calls, HDM_STOP_WAIT: "0" } });
        await new Promise((ok) => setTimeout(ok, 700));
        child.kill("SIGTERM");
        const code = await new Promise((ok) => child.on("exit", (c, sig) => ok(c ?? sig)));
        assert.equal(code, 143);
        const called = fs.readFileSync(calls, "utf8").trim().split("\n");
        assert.ok(called.includes("mc linux CLEAN"), called.join("\n"));
        assert.ok(!called.includes("mc linux RUN"), "nothing ran");
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
});
