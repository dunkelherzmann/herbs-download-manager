// scripts/check-worker.sh, which scripts/check.sh runs for the Linux and Windows machines: the run's check folder is
// removed when the run ends, passed or failed, and the run's exit status is the script's.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("../../scripts/check-worker.sh", import.meta.url));
const checkSh = fileURLToPath(new URL("../../scripts/check.sh", import.meta.url));

// A stand-in mc-exec: notes each call and exits as the command says ("run:7" exits 7).
function worker(run, clean) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-worker-"));
    try {
        const calls = path.join(dir, "calls");
        fs.writeFileSync(path.join(dir, "mc-exec"), '#!/bin/sh\necho "$1 $2" >>"$CALLS"\nexit "${2##*:}"\n', { mode: 0o755 });
        const out = spawnSync("sh", [script, "linux", run, clean], {
            encoding: "utf8",
            env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, CALLS: calls },
        });
        return { status: out.status, said: out.stdout, calls: fs.readFileSync(calls, "utf8").trim().split("\n") };
    } finally {
        fs.rmSync(dir, { recursive: true });
    }
}

for (const status of [0, 101]) {
    test(`a run that exits ${status} has its folder removed and keeps that status`, () => {
        const { status: got, calls } = worker(`run:${status}`, "clean:0");
        assert.equal(got, status);
        assert.deepEqual(calls, [`linux run:${status}`, "linux clean:0"]);
    });
}

test("a folder that can't be removed is said and doesn't change the run's status", () => {
    const passed = worker("run:0", "clean:1");
    assert.equal(passed.status, 0);
    assert.match(passed.said, /check folder wasn't removed on linux/);
    assert.equal(worker("run:3", "clean:1").status, 3);
});

test("check.sh runs both machines through it, each removing its own folder", () => {
    const text = fs.readFileSync(checkSh, "utf8");
    assert.match(text, /in_slot linux 0 sh "\$ROOT\/scripts\/check-worker\.sh" "\$LINUX_MACHINE"/);
    assert.match(text, /in_slot windows 0 sh "\$ROOT\/scripts\/check-worker\.sh" "\$WINDOWS_MACHINE"/);
    assert.match(text, /git worktree remove --force \/tmp\/\$DIR/);
    assert.match(text, /git worktree remove --force %TEMP%\\\\\$DIR/);
});
