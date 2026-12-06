// scripts/release.sh folds the tracker fragments into main (tracker-fold.py settle) before it builds from it, and
// builds nothing when that fails. git and python3 are stand-ins that log their calls; the stand-in git ends the run
// where the building would start.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("../../scripts/release.sh", import.meta.url));
const BUILDING = 42;

function release({ settle = 0, left = "", ref = "" } = {}) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-release-settle-"));
    const ours = (folder) => fs.readdirSync(folder).filter((n) => n.startsWith("hdm-release."));
    const before = new Set(ours(os.tmpdir()));
    try {
        const log = path.join(dir, "calls");
        fs.mkdirSync(path.join(dir, "scripts"));
        fs.mkdirSync(path.join(dir, "bin"));
        fs.copyFileSync(script, path.join(dir, "scripts", "release.sh"));
        const stub = (name, body) => fs.writeFileSync(path.join(dir, "bin", name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
        stub("python3", `echo "python3 $*" >>"$CALLS"; exit ${settle}`);
        stub("git", `shift 2
echo "git $1" >>"$CALLS"
case "$1" in
    rev-parse) echo abc123 ;;
    ls-tree) printf '%s' "$LEFT" ;;
    worktree) exit ${BUILDING} ;;
esac`);
        const run = spawnSync("sh", [path.join(dir, "scripts", "release.sh")], {
            encoding: "utf8",
            env: { PATH: `${path.join(dir, "bin")}:/usr/bin:/bin`, HOME: dir, TMPDIR: dir, CALLS: log, LEFT: left, HDM_RELEASE_REF: ref },
        });
        const calls = fs.existsSync(log) ? fs.readFileSync(log, "utf8").trim().split("\n") : [];
        // git rev-parse before settle only looks for hosts.env.
        // Folders the run left in the system's temp folder or its own TMPDIR.
        const stray = [...ours(os.tmpdir()).filter((n) => !before.has(n)), ...ours(dir)];
        return { status: run.status, stderr: run.stderr, calls: calls.filter((c, i) => !(i === 0 && c === "git rev-parse")), root: dir, stray };
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
}

test("the trackers are settled before main is fetched and built", () => {
    const { status, calls, root } = release();
    assert.equal(status, BUILDING);
    assert.match(calls[0], /^python3 .*\/\.agents\/library\/herberts-preferences\/scripts\/tracker-fold\.py settle /);
    assert.ok(calls[0].endsWith(`/${path.basename(root)}`), calls[0]); // this checkout, by its full path
    assert.equal(calls[1], "git fetch");
});
test("a fold that must wait or fails stops the release before anything is fetched", () => {
    for (const settle of [1, 2]) {
        const { status, calls, stderr } = release({ settle });
        assert.equal(status, 1, stderr);
        assert.equal(calls.length, 1, calls.join("; "));
        assert.match(stderr, /trackers aren't settled/);
    }
});
test("fragments still on the commit to build stop the release", () => {
    const { status, calls, stderr } = release({ left: "bugs.d/fix-x.md\n" });
    assert.equal(status, 1, stderr);
    assert.ok(!calls.includes("git worktree"), calls.join("; "));
    assert.match(stderr, /bugs\.d\/fix-x\.md/);
});
test("a release that stops leaves no folder in the temp folder", () => {
    const { status, stray } = release();
    assert.equal(status, BUILDING);
    assert.deepEqual(stray, []);
});
test("files settle doesn't fold don't stop the release", () => {
    const { status, calls, stderr } = release({ left: "bugs.d/.gitkeep\nenhancements.d/sub/x.md\n" });
    assert.equal(status, BUILDING, stderr);
    assert.ok(calls.includes("git worktree"), calls.join("; "));
});
test("a branch tried before merging folds nothing", () => {
    const { status, calls } = release({ ref: "origin/fix/x", left: "bugs.d/fix-x.md\n" });
    assert.equal(status, BUILDING);
    assert.ok(!calls.some((c) => c.startsWith("python3")), calls.join("; "));
});
