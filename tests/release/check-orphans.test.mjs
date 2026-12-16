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
// list as a running job, which stays running when mc-exec dies, as on a real machine. Each writes the list whole and
// renames it in: an open(path, "w") empties the file first, and a test polling states() then read "" (2026-12-07).
const SAVE = `
def save(jobs):
    with open(path + ".%d" % os.getpid(), "w") as f:
        json.dump(jobs, f)
    os.replace(path + ".%d" % os.getpid(), path)
`;
const MCTL = `#!/usr/bin/env python3
import json, os, sys
path = os.environ["JOBS"]
${SAVE}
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
    save(jobs)
    print(json.dumps(job))
`;
const MC_EXEC = `#!/usr/bin/env python3
import json, os, sys, time
path = os.environ["JOBS"]
${SAVE}
jobs = json.load(open(path))
with open(os.environ["CALLS"], "a") as f:
    f.write(sys.argv[2] + " | " + ",".join(str(j["id"]) for j in jobs if j["state"] == "running") + "\\n")
if sys.argv[2] != "clean":
    jobs.append({"id": 100, "state": "running", "command": sys.argv[2]})
    save(jobs)
    time.sleep(float(os.environ.get("TAKES", "0")))
    jobs = json.load(open(path))
    jobs[-1]["state"] = "exited"
    save(jobs)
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
            const child = spawn("sh", [script, "windows", RUN, "clean"], { env: { ...m.env, TAKES: "60" }, stdio: "ignore" });
            const ended = new Promise((resolve) => child.on("exit", (code, sig) => resolve(code ?? sig)));
            // Generous waits for a loaded Mac (a stop took over 8 s beside 12 CPU burners); the run alone would last 60 s.
            for (let i = 0; i < 300 && m.states()[100] !== "running"; i++) await sleep(100);
            assert.equal(m.states()[100], "running");
            child.kill(signal);
            assert.equal(await Promise.race([ended, sleep(30000).then(() => "still running")]), 143);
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
    assert.equal(text.match(/^ *\$ALONE --pictures \S+ --send \$SHA \$RUN_REF( --windows)? \\$/gm)?.length, 2);
    // Both runs build into hdm-check-target or hdm-check-target-<lock> ($TARGET) and run the tier's cargo tests
    // (stop-check-jobs.py: "hdm-check-target" and "cargo test" in it).
    assert.equal(text.match(/\$TARGET && \$CARGO_RUN"/g)?.length, 1);
    assert.equal(text.match(/\$TARGET&& \$WINDOWS_RUN"/g)?.length, 1);
    assert.match(text, /^TARGET=hdm-check-target$/m);
    for (const run of text.match(/^ *(gui|full)\) CARGO_RUN="[^"]*"/gm)) assert.match(run, /cargo test/);
    // Windows runs the window tests one at a time and the rest in parallel (bugs.d/fix-quarantine-about-windows.md).
    for (const run of text.match(/WINDOWS_RUN="cargo[^"]*"/g)) assert.match(run, /\$\{?GUI_TESTS[^"]*-- --test-threads 1/);
});

// scripts/stop-check-jobs.py by hand: a bare machine name once stopped every check there, another session's with them
// (Windows job 6788, 2026-12-06). Stopping all needs --all now; a branch or a command stops only its own.
const stop = fileURLToPath(new URL("../../scripts/stop-check-jobs.py", import.meta.url));
const OF = (branch) => `cd /d %USERPROFILE%\\Projects\\herbs-download-manager `
    + `&& git worktree add -q --detach %TEMP%\\hdm-check-${branch.replace(/[^A-Za-z0-9]/g, "-")} 0123abcd `
    + `&& set CARGO_TARGET_DIR=%USERPROFILE%\\.cache\\hdm-check-target&& cargo test --workspace 2>&1`;
const checks = () => [
    { id: 1, state: "running", command: OF("fix/a") },
    { id: 2, state: "running", command: OF("fix/a-b") },
    { id: 3, state: "running", command: RUN.replace("hdm-check-mine", "hdm-check-fix-a") },
    { id: 4, state: "running", command: "cargo build --release" },
];

for (const [args, code, stopped] of [
    [[], 2, []],
    [["--branch"], 2, []],
    [["--branch", ""], 2, []],
    [["--all", "x"], 2, []],
    [["--every"], 2, []],
    [["--branch", "fix/a"], 0, [1, 3]],
    [["--branch", "fix/a-b"], 0, [2]],
    [["--branch", "fix/c"], 0, []],
    [["--command", OF("fix/a-b")], 0, [2]],
    [["--all"], 0, [1, 2, 3]],
]) {
    test(`stop-check-jobs.py windows ${args.join(" ").slice(0, 30) || "(nothing more)"} stops ${stopped.join(", ") || "nothing"}`, { skip }, () => {
        const m = machine(checks());
        try {
            const out = spawnSync("python3", [stop, "windows", ...args], { encoding: "utf8", env: m.env });
            assert.equal(out.status, code, out.stdout + out.stderr);
            if (code === 2) assert.match(out.stderr, /--branch BRANCH/);
            const states = m.states();
            for (const id of [1, 2, 3, 4]) assert.equal(states[id], stopped.includes(id) ? "killed" : "running", `job ${id}`);
        } finally {
            m.remove();
        }
    });
}

test("check-worker.sh stops everything only with --alone, and by its own command when stopped", () => {
    const text = fs.readFileSync(script, "utf8");
    // Stopped, it looks for its own command (again, in a loop, while it finds nothing); --all only with --alone.
    assert.deepEqual([...text.matchAll(/python3 "\$jobs" "\$machine" (--\w+(?: "\$run")?)/g)].map((m) => m[1]),
        ['--command "$run"', '--all']);
    assert.match(text, /if \[ "\$alone" = --alone \]; then\n\s*python3 "\$jobs" "\$machine" --all/);
});
