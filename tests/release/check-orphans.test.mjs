// A check that was stopped on the Mac left its cargo run going on Windows, where it kept the next check's test .exe
// locked (LNK1104 on #144, 2026-12-06): killing mc-exec doesn't stop the Master Control job. scripts/check-worker.sh
// now stops its job when it is stopped itself, and, holding the machine's slot, every check run left there before it
// builds (a run that was SIGKILLed can't stop anything).
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("../../scripts/check-worker.sh", import.meta.url));
const checkSh = fileURLToPath(new URL("../../scripts/check.sh", import.meta.url));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const skip = process.platform === "win32" && "check.sh runs on the Mac";

const RUN = "cd /tmp/hdm-check-mine && CARGO_TARGET_DIR=$HOME/.cache/hdm-check-target cargo test --workspace";
const LEFT = "set CARGO_TARGET_DIR=%USERPROFILE%\\.cache\\hdm-check-target&& cargo test --workspace 2>&1";

// A stand-in Master Control: `mctl call M jobs|kill` over a list in a file, and an mc-exec that adds its run to the
// list as a running job, which stays running when mc-exec dies, as on a real machine.
const MCTL = `#!/usr/bin/env python3
import json, os, sys
path = os.environ["JOBS"]
jobs = json.load(open(path))
tool = sys.argv[3]
if os.environ.get("BROKEN") == tool:
    sys.exit("mctl: " + tool + " failed")
if tool == "jobs":
    print(json.dumps({"jobs": jobs}))
else:
    n = json.loads(sys.argv[4])["id"]
    job = next(j for j in jobs if j["id"] == n)
    if os.environ.get("BROKEN") != "stays":
        job["state"] = "killed"
    json.dump(jobs, open(path, "w"))
    print(json.dumps(job))
`;
const MC_EXEC = `#!/usr/bin/env python3
import json, os, sys, time
path = os.environ["JOBS"]
jobs = json.load(open(path))
with open(os.environ["CALLS"], "a") as f:
    f.write(sys.argv[2] + " | " + ",".join(str(j["id"]) for j in jobs if j["state"] == "running") + "\\n")
if sys.argv[2] != "clean":
    jobs.append({"id": 100, "state": "running", "command": sys.argv[2]})
    json.dump(jobs, open(path, "w"))
    time.sleep(float(os.environ.get("TAKES", "0")))
    jobs = json.load(open(path))
    jobs[-1]["state"] = "exited"
    json.dump(jobs, open(path, "w"))
`;

function machine(jobs) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-orphans-"));
    fs.writeFileSync(path.join(dir, "mctl"), MCTL, { mode: 0o755 });
    fs.writeFileSync(path.join(dir, "mc-exec"), MC_EXEC, { mode: 0o755 });
    fs.writeFileSync(path.join(dir, "jobs.json"), JSON.stringify(jobs));
    fs.writeFileSync(path.join(dir, "calls"), "");
    const env = { ...process.env, PATH: `${dir}:${process.env.PATH}`, MCTL: path.join(dir, "mctl"),
        JOBS: path.join(dir, "jobs.json"), CALLS: path.join(dir, "calls") };
    return {
        env,
        calls: () => fs.readFileSync(env.CALLS, "utf8").split("\n").filter(Boolean),
        states: () => Object.fromEntries(JSON.parse(fs.readFileSync(env.JOBS, "utf8")).map((j) => [j.id, j.state])),
        remove: () => fs.rmSync(dir, { recursive: true, force: true }),
    };
}

const others = () => [
    { id: 1, state: "running", command: LEFT },
    { id: 2, state: "running", command: "cargo build --release" },
    { id: 3, state: "running", command: "dir %USERPROFILE%\\.cache\\hdm-check-target" },
    { id: 4, state: "exited", command: LEFT },
];

test("holding the slot, a check an earlier run left is stopped before this one builds", { skip }, () => {
    const m = machine(others());
    try {
        const out = spawnSync("sh", [script, "windows", RUN, "clean", "--alone"], { encoding: "utf8", env: m.env });
        assert.equal(out.status, 0, out.stdout + out.stderr);
        assert.equal(m.calls()[0], `${RUN} | 2,3`);
        assert.deepEqual(m.states(), { 1: "killed", 2: "running", 3: "running", 4: "exited", 100: "exited" });
        assert.match(out.stdout, /stopped job 1 on windows/);
    } finally {
        m.remove();
    }
});

for (const broken of ["jobs", "kill", "stays"]) {
    test(`a left check that can't be stopped (${broken}) fails the run before it builds`, { skip }, () => {
        const m = machine(others());
        try {
            const out = spawnSync("sh", [script, "windows", RUN, "clean", "--alone"],
                { encoding: "utf8", env: { ...m.env, BROKEN: broken } });
            assert.notEqual(out.status, 0);
            assert.deepEqual(m.calls(), []);
        } finally {
            m.remove();
        }
    });
}

test("without a slot nothing is stopped: another session's check may be running", { skip }, () => {
    const m = machine(others());
    try {
        assert.equal(spawnSync("sh", [script, "windows", RUN, "clean"], { env: m.env }).status, 0);
        assert.equal(m.states()[1], "running");
    } finally {
        m.remove();
    }
});

for (const signal of ["SIGTERM", "SIGHUP", "SIGINT"]) {
    test(`a check stopped with ${signal} stops its run on the machine before it ends`, { skip }, async () => {
        const m = machine(others());
        try {
            const child = spawn("sh", [script, "windows", RUN, "clean"], { env: { ...m.env, TAKES: "20" }, stdio: "ignore" });
            const ended = new Promise((resolve) => child.on("exit", (code, sig) => resolve(code ?? sig)));
            for (let i = 0; i < 100 && m.states()[100] !== "running"; i++) await sleep(100);
            assert.equal(m.states()[100], "running");
            child.kill(signal);
            assert.equal(await Promise.race([ended, sleep(8000).then(() => "still running")]), 143);
            // Only its own run: the others are someone else's to stop.
            assert.deepEqual(m.states(), { 1: "running", 2: "running", 3: "running", 4: "exited", 100: "killed" });
            assert.match(m.calls().at(-1), /^clean \|/);
        } finally {
            m.remove();
        }
    });
}

test("check.sh gives both machines --alone only where there are slots, and its run matches what is swept", () => {
    const text = fs.readFileSync(checkSh, "utf8");
    assert.match(text, /\[ -f "\$SLOT" \] && ALONE=--alone/);
    assert.equal(text.match(/^ *\$ALONE \\$/gm)?.length, 2);
    assert.equal(text.match(/hdm-check-target(&&)? cargo test --workspace/g)?.length, 2);
});
