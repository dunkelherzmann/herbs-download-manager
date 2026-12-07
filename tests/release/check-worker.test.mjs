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
    assert.match(text, /in_slot "\$LINUX_SLOT" 0 sh "\$ROOT\/scripts\/check-worker\.sh" "\$LINUX_MACHINE"/);
    assert.match(text, /in_slot windows 0 sh "\$ROOT\/scripts\/check-worker\.sh" "\$WINDOWS_MACHINE"/);
    assert.match(text, /git worktree remove --force \/tmp\/\$DIR/);
    // In the Mac's Linux VM the picture tests draw on lavapipe, named outright (wgpu's own pick crashed there).
    assert.match(text, /if \[ \$LINUX_MACHINE = linux-vm \]; then export VK_ICD_FILENAMES=\/usr\/share\/vulkan\/icd\.d\/lvp_icd\.json; fi/);
    assert.match(text, /git worktree remove --force %TEMP%\\\\\$DIR/);
});

// A TERM that comes just after the run started, before Master Control lists its job: the first look finds nothing,
// and the mctl call still on its way starts the run. check-worker.sh looks a second time after a moment and stops it.
test("a run stopped before its job is listed is looked for again and stopped", async () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-worker-term-"));
    try {
        const calls = path.join(dir, "calls");
        const write = (name, text) => fs.writeFileSync(path.join(dir, name), text, { mode: 0o755 });
        // mc-exec: the run waits until it is killed; the clean-up exits 0.
        write("mc-exec", '#!/bin/sh\necho "mc-exec $1 $2" >>"$CALLS"\ncase "$2" in run*) exec sleep 30;; esac\nexit 0\n');
        // mctl: its first jobs call lists nothing (the job isn't there yet), later ones list the run.
        write("mctl", `#!/bin/sh
echo "mctl $2 $3" >>"$CALLS"
case "$3" in
jobs) if [ -e "$CALLS.listed" ]; then echo '{"jobs":[{"id":"j1","state":"running","command":"run:0"}]}'
      else : >"$CALLS.listed"; echo '{"jobs":[]}'; fi;;
kill) echo '{"state":"killed"}';;
esac
`);
        const { spawn } = await import("node:child_process");
        const child = spawn("sh", [script, "linux", "run:0", "clean:0"], {
            env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, CALLS: calls, MCTL: path.join(dir, "mctl"), HDM_STOP_RECHECK: "0.2" },
        });
        let said = "";
        child.stdout.on("data", (d) => { said += d; });
        const started = Date.now();
        while (!(fs.existsSync(calls) && fs.readFileSync(calls, "utf8").includes("mc-exec linux run:0"))) {
            assert.ok(Date.now() - started < 10000, "the run never started");
            await new Promise((r) => setTimeout(r, 20));
        }
        child.kill("SIGTERM");
        const status = await new Promise((r) => child.on("exit", (code) => r(code)));
        assert.equal(status, 143);
        assert.deepEqual(fs.readFileSync(calls, "utf8").trim().split("\n"),
            ["mc-exec linux run:0", "mctl linux jobs", "mctl linux jobs", "mctl linux kill", "mc-exec linux clean:0"]);
        assert.match(said, /stopped job j1 on linux/);
    } finally {
        fs.rmSync(dir, { recursive: true });
    }
});
