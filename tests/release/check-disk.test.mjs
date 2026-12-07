// scripts/worker-disk.py, which scripts/check.sh and scripts/mutants.sh run on the Linux and Windows workers before a
// build: the shared build folder is removed once over its cap, leftovers of mutants runs that have gone are removed,
// and a disk without room for the build fails with "disk low on MACHINE" and not with cargo's "No space left".
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("../../scripts/worker-disk.py", import.meta.url));
const checkSh = fileURLToPath(new URL("../../scripts/check.sh", import.meta.url));
const mutantsSh = fileURLToPath(new URL("../../scripts/mutants.sh", import.meta.url));
const MB = 1024 * 1024;

function scratch(fn) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-worker-disk-"));
    try {
        return fn(dir);
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
}
const run = (...args) => spawnSync("python3", [script, "--machine", "linux", ...args], { encoding: "utf8" });
const file = (p, bytes) => { fs.mkdirSync(path.dirname(p), { recursive: true }); fs.writeFileSync(p, Buffer.alloc(bytes)); };

test("a build folder over its cap is removed whole; one under it is left alone", () => scratch((dir) => {
    const target = path.join(dir, "hdm-check-target");
    file(path.join(target, "debug/deps/big"), 3 * MB);
    let r = run("--target", target, "--cap-gb", String(4 / 1024), "--need-gb", "0");
    assert.equal(r.status, 0, r.stderr);
    assert.ok(fs.existsSync(path.join(target, "debug/deps/big")), "removed under its cap");
    r = run("--target", target, "--cap-gb", String(2 / 1024), "--need-gb", "0");
    assert.equal(r.status, 0, r.stderr);
    assert.ok(!fs.existsSync(target), "kept over its cap");
    assert.match(r.stdout, /linux removed .*hdm-check-target \(0\.0 GB, over its 0\.00195312 GB cap\)/);
}));

test("a link inside the folder goes as a link, and what it points at stays", () => scratch((dir) => {
    const target = path.join(dir, "target"), library = path.join(dir, "library");
    file(path.join(library, "skill/SKILL.md"), 10);
    file(path.join(target, "big"), 3 * MB);
    fs.symlinkSync(library, path.join(target, "skills"));
    const r = run("--target", target, "--cap-gb", String(1 / 1024), "--need-gb", "0");
    assert.equal(r.status, 0, r.stderr);
    assert.ok(!fs.existsSync(target));
    assert.ok(fs.existsSync(path.join(library, "skill/SKILL.md")), "removed through the link");
}));

test("a disk without the room a build needs fails with \"disk low on\" the machine, after the cap is applied", () => scratch((dir) => {
    const target = path.join(dir, "target");
    file(path.join(target, "big"), 3 * MB);
    const r = run("--target", target, "--cap-gb", String(1 / 1024), "--need-gb", "1000000");
    assert.equal(r.status, 3);
    assert.match(r.stderr, /^disk low on linux: [\d.]+ GB free on .+, a build here needs 1e\+06 GB; free some space there$/m);
    assert.ok(!fs.existsSync(target), "the cap wasn't applied first");
    assert.equal(run("--on", path.join(dir, "not/made/yet"), "--need-gb", "0").status, 0, "a folder not made yet is measured by its parent");
}));

test("mutants leftovers go at once when their run has gone, never while it runs, and others after a day", () => scratch((dir) => {
    const old = (Date.now() - 25 * 3600e3) / 1000;
    const made = {};
    for (const name of ["dead", "live", "unknown", "fresh"]) {
        for (const suffix of ["", ".out", ".tmp", ".diff"]) {
            const p = path.join(dir, `hdm-mutants-${name}${suffix}`);
            if (suffix === ".diff") fs.writeFileSync(p, "diff"); else file(path.join(p, "x"), 10);
            if (name !== "fresh" && name !== "dead") {
                if (suffix !== ".diff") fs.utimesSync(path.join(p, "x"), old, old);
                fs.utimesSync(p, old, old);
            }
            made[p] = name;
        }
    }
    file(path.join(dir, "hdm-check-other/x"), 10);
    const r = run("--sweep", dir, "--prefix", "hdm-mutants-", "--keep", "live", "--dead", "dead", "--need-gb", "0", "--on", dir);
    assert.equal(r.status, 0, r.stderr);
    for (const [p, name] of Object.entries(made)) {
        assert.equal(fs.existsSync(p), name === "live" || name === "fresh", `${path.basename(p)}: ${r.stdout}`);
    }
    assert.ok(fs.existsSync(path.join(dir, "hdm-check-other/x")), "a folder of another prefix was removed");
}));

test("check.sh caps the shared build folder and checks the free space on both workers before building", () => {
    const text = fs.readFileSync(checkSh, "utf8");
    assert.match(text, /^DISK_CAP_GB=25$/m);
    assert.match(text, /^DISK_NEED_GB=20$/m);
    assert.match(text, /&& cd \/tmp\/\$DIR \\\n    && python3 scripts\/worker-disk\.py --machine \$LINUX_MACHINE --target \\\$HOME\/\.cache\/hdm-check-target --cap-gb \$DISK_CAP_GB --need-gb \$DISK_NEED_GB \\\n    && export PATH=/);
    assert.match(text, /&& cd \/d %TEMP%\\\\\$DIR \\\n    && python scripts\\\\worker-disk\.py --machine \$WINDOWS_MACHINE --target %USERPROFILE%\\\\\.cache\\\\hdm-check-target --cap-gb \$DISK_CAP_GB --need-gb \$DISK_NEED_GB \\\n    && set PATH=/);
    // A failed machine's summary names the cause.
    assert.match(text, /grep -E "disk low on\|panicked\|/);
});

test("mutants.sh's worker lanes keep cargo-mutants' copies in their own folder and remove it", () => {
    const text = fs.readFileSync(mutantsSh, "utf8");
    // Linux: TMPDIR; Windows: TMP and TEMP (GetTempPath reads TMP first).
    assert.match(text, /rtpl="\$\{gone\}cd \$base && TMPDIR=\$base\.tmp PATH=/);
    assert.match(text, /rtpl="\$\{gone\}cd \/d \$base && set TMP=\$base\.tmp&& set TEMP=\$base\.tmp&& set PATH=/);
    assert.match(text, /clean="cd ~\/Projects\/herbs-download-manager && git worktree remove --force \$base; rm -rf \$base \$base\.out \$base\.tmp \$base\.diff; git worktree prune"/);
    assert.match(text, /\(if exist \$base\.tmp rmdir \/s \/q \$base\.tmp\)/);
});
