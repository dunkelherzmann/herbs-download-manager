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

// A stand-in mc-exec: notes each call and exits as the command says ("run:7" exits 7). The "machine" is this one: a
// --stdin command runs here, and --get copies the file.
const mcExec = `#!/bin/sh
echo "$*" >>"$CALLS"
case "$2" in
--stdin) exec sh -c "$3";;
--get) exec cp "$3" "$4";;
esac
exit "\${2##*:}"
`;

function worker(run, clean, extra = [], setUp = () => {}) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-worker-"));
    try {
        const calls = path.join(dir, "calls");
        fs.writeFileSync(path.join(dir, "mc-exec"), mcExec, { mode: 0o755 });
        const failed = path.join(dir, "failed");
        const checkDir = path.join(dir, "hdm-check-x");
        setUp({ failed, checkDir });
        const out = spawnSync("sh", [script, "linux", run, clean, ...extra.map((a) => a.replace("CHECKDIR", checkDir))], {
            encoding: "utf8",
            env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, CALLS: calls, HDM_CHECK_FAILED: failed },
        });
        const kept = fs.existsSync(failed) ? fs.readdirSync(failed).sort() : [];
        const inside = Object.fromEntries(kept.map((k) => [k, fs.statSync(path.join(failed, k)).isDirectory()
            ? fs.readdirSync(path.join(failed, k), { recursive: true }).sort() : []]));
        const files = (name) => inside[name];
        return { status: out.status, said: out.stdout, calls: fs.readFileSync(calls, "utf8").trim().split("\n"), kept, files };
    } finally {
        fs.rmSync(dir, { recursive: true });
    }
}

// A check folder whose picture tests failed: egui_kittest wrote NAME.new.png and NAME.diff.png beside NAME.png.
function failedPictures({ checkDir }) {
    const shots = path.join(checkDir, "app", "tests", "snapshots", "download");
    fs.mkdirSync(shots, { recursive: true });
    for (const name of ["info.png", "info.new.png", "info.diff.png", "add.controls.json", "add.controls.new.json"]) {
        fs.writeFileSync(path.join(shots, name), name);
    }
}

test("a failed run's new and diff pictures are copied back before its folder is removed", () => {
    const got = worker("run:101", "clean:0", ["--pictures", "CHECKDIR"], failedPictures);
    assert.equal(got.status, 101);
    assert.equal(got.calls[0], "linux run:101");
    assert.match(got.calls[1], /^linux --stdin python3 - "[^"]*hdm-check-x"$/);
    assert.match(got.calls[2], /^linux --get \S*hdm-check-x\/failed-pictures\.zip /);
    assert.equal(got.calls[3], "linux clean:0");
    assert.equal(got.kept.length, 1);
    assert.match(got.kept[0], /^linux-\d{8}-\d{6}-pictures$/);
    assert.deepEqual(got.files(got.kept[0]),
        ["download", "download/add.controls.new.json", "download/info.diff.png", "download/info.new.png"]);
    assert.match(got.said, /pictures of the failed run \(3\) are in \S+linux-\d{8}-\d{6}-pictures/);
});

test("a passed run, or a failed one with no new pictures, brings nothing back", () => {
    const passed = worker("run:0", "clean:0", ["--pictures", "CHECKDIR"], failedPictures);
    assert.deepEqual(passed.calls, ["linux run:0", "linux clean:0"]);
    assert.deepEqual(passed.kept, []);
    const none = worker("run:101", "clean:0", ["--pictures", "CHECKDIR"], ({ checkDir }) => fs.mkdirSync(checkDir));
    assert.equal(none.status, 101);
    assert.deepEqual(none.calls.filter((c) => c.includes("--get")), []);
    assert.deepEqual(none.kept, []);
    assert.equal(none.calls.at(-1), "linux clean:0");
});

test("only the newest ten failed runs' pictures are kept for a machine", () => {
    const got = worker("run:1", "clean:0", ["--pictures", "CHECKDIR"], (dirs) => {
        failedPictures(dirs);
        for (let n = 10; n < 20; n++) fs.mkdirSync(path.join(dirs.failed, `linux-202611${n}-000000-pictures`), { recursive: true });
        fs.mkdirSync(path.join(dirs.failed, "windows-20261201-000000-pictures"));
        fs.writeFileSync(path.join(dirs.failed, "linux-20261201-000000-abc.log"), "");
    });
    const linux = got.kept.filter((k) => /^linux-.*-pictures$/.test(k));
    assert.equal(linux.length, 10);
    assert.ok(!linux.includes("linux-20261110-000000-pictures"));
    assert.ok(got.kept.includes("windows-20261201-000000-pictures"));
    assert.ok(got.kept.includes("linux-20261201-000000-abc.log"));
});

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
    // Each passes its check folder, whose failed pictures come back to the Mac.
    assert.match(text, /\$ALONE --pictures \/tmp\/\$DIR --send \$SHA \$RUN_REF \\/);
    assert.match(text, /\$ALONE --pictures "%TEMP%\\\\\$DIR" --send \$SHA \$RUN_REF --windows \\/);
    assert.match(text, /in_slot windows 0 sh "\$ROOT\/scripts\/check-worker\.sh" "\$WINDOWS_MACHINE"/);
    assert.match(text, /git worktree remove --force \/tmp\/\$DIR/);
    // In the Mac's Linux VM the picture tests draw on lavapipe, named outright (wgpu's own pick crashed there).
    assert.match(text, /if \[ \$LINUX_MACHINE = linux-vm \]; then export VK_ICD_FILENAMES=\/usr\/share\/vulkan\/icd\.d\/lvp_icd\.json; fi/);
    assert.match(text, /git worktree remove --force %TEMP%\\\\\$DIR/);
});

// A TERM that comes just after the run started, before Master Control lists its job: the first look finds nothing,
// and the mctl call still on its way starts the run, maybe seconds later. check-worker.sh looks again, every
// HDM_STOP_RECHECK seconds for up to HDM_STOP_WAIT, and stops it.
for (const looks of [2, 4]) test(`a run stopped before its job is listed is looked for again and stopped (listed at look ${looks})`, async () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-worker-term-"));
    try {
        const calls = path.join(dir, "calls");
        const write = (name, text) => fs.writeFileSync(path.join(dir, name), text, { mode: 0o755 });
        // mc-exec: the run waits until it is killed; the clean-up exits 0.
        write("mc-exec", '#!/bin/sh\necho "mc-exec $1 $2" >>"$CALLS"\ncase "$2" in run*) exec sleep 30;; esac\nexit 0\n');
        // mctl: its jobs calls list nothing (the job isn't there yet) until the one numbered LOOKS.
        write("mctl", `#!/bin/sh
echo "mctl $2 $3" >>"$CALLS"
case "$3" in
jobs) echo x >>"$CALLS.looks"
      if [ "$(wc -l <"$CALLS.looks")" -ge ${looks} ]; then echo '{"jobs":[{"id":"j1","state":"running","command":"run:0"}]}'
      else echo '{"jobs":[]}'; fi;;
kill) echo '{"state":"killed"}';;
esac
`);
        const { spawn } = await import("node:child_process");
        const child = spawn("sh", [script, "linux", "run:0", "clean:0"], {
            env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, CALLS: calls, MCTL: path.join(dir, "mctl"), HDM_STOP_RECHECK: "0.2", HDM_STOP_WAIT: "5" },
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
            ["mc-exec linux run:0", ...Array(looks).fill("mctl linux jobs"), "mctl linux kill", "mc-exec linux clean:0"]);
        assert.match(said, /stopped job j1 on linux/);
    } finally {
        fs.rmSync(dir, { recursive: true });
    }
});

test("a run never listed is looked for only until HDM_STOP_WAIT has passed (to the second)", async () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-worker-gone-"));
    try {
        const calls = path.join(dir, "calls");
        const write = (name, text) => fs.writeFileSync(path.join(dir, name), text, { mode: 0o755 });
        write("mc-exec", '#!/bin/sh\necho "mc-exec $1 $2" >>"$CALLS"\ncase "$2" in run*) exec sleep 30;; esac\nexit 0\n');
        write("mctl", '#!/bin/sh\necho "mctl $2 $3" >>"$CALLS"\necho \'{"jobs":[]}\'\n');
        const { spawn } = await import("node:child_process");
        const child = spawn("sh", [script, "linux", "run:0", "clean:0"], {
            env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, CALLS: calls, MCTL: path.join(dir, "mctl"), HDM_STOP_RECHECK: "0.2", HDM_STOP_WAIT: "2" },
        });
        const started = Date.now();
        while (!(fs.existsSync(calls) && fs.readFileSync(calls, "utf8").includes("mc-exec linux run:0"))) {
            assert.ok(Date.now() - started < 10000, "the run never started");
            await new Promise((r) => setTimeout(r, 20));
        }
        const stoppedAt = Date.now();
        child.kill("SIGTERM");
        assert.equal(await new Promise((r) => child.on("exit", (code) => r(code))), 143);
        const took = Date.now() - stoppedAt;
        assert.ok(took >= 1000 && took < 5000, `took ${took} ms`);
        const looks = fs.readFileSync(calls, "utf8").split("\n").filter((l) => l === "mctl linux jobs").length;
        assert.ok(looks >= 3, `${looks} looks`);
        assert.ok(fs.readFileSync(calls, "utf8").trim().endsWith("mc-exec linux clean:0"));
    } finally {
        fs.rmSync(dir, { recursive: true });
    }
});
