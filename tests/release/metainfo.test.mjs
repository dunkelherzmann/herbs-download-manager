// app/packaging/linux/metainfo.sh, with which the Flatpak build (install.sh) fills in the package information: the
// version and date scripts/version.sh and git gave build-linux.sh, never a number typed into the file.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const posix = { skip: process.platform === "win32" };
const template = "app/packaging/linux/data/org.herbsdownloadmanager.app.metainfo.xml";

function fill({ version = "0.2.7\n", date = "2026-12-05\n", id = "org.herbsdownloadmanager.app" } = {}) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-metainfo-"));
    try {
        for (const file of ["app/packaging/linux/metainfo.sh", template]) {
            fs.mkdirSync(path.dirname(path.join(dir, file)), { recursive: true });
            fs.copyFileSync(path.join(root, file), path.join(dir, file));
        }
        if (version !== null) fs.writeFileSync(path.join(dir, "version.txt"), version);
        if (date !== null) fs.writeFileSync(path.join(dir, "release-date.txt"), date);
        return spawnSync("sh", [path.join(dir, "app/packaging/linux/metainfo.sh"), id], { encoding: "utf8" });
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
}

test("the package information says the version and date the build wrote", posix, () => {
    for (const version of ["0.2.7", "0.2.7+fix-metainfo-version.2"]) {
        const run = fill({ version: version + "\n" });
        assert.equal(run.status, 0, run.stderr);
        assert.deepEqual(run.stdout.match(/<release [^>]*>/g), [`<release version="${version}" date="2026-12-05"/>`]);
        assert.match(run.stdout, /<id>org\.herbsdownloadmanager\.app<\/id>/);
    }
});

test("a test copy's package information carries its own id", posix, () => {
    const run = fill({ id: "org.herbsdownloadmanager.app.EguiTest" });
    assert.equal(run.status, 0, run.stderr);
    assert.match(run.stdout, /<id>org\.herbsdownloadmanager\.app\.EguiTest<\/id>/);
});

test("without a version or date from the build, nothing is written", posix, () => {
    for (const bad of [{ version: null }, { date: null }, { version: "" }, { date: "" }, { version: "0.2.7\"/>" }, { date: "yesterday" }]) {
        const run = fill(bad);
        assert.notEqual(run.status, 0, JSON.stringify(bad));
        assert.equal(run.stdout, "", JSON.stringify(bad));
        assert.match(run.stderr, /^metainfo\.sh: /m, JSON.stringify(bad));
    }
});
