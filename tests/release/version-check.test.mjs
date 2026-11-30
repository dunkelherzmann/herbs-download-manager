// scripts/version-check.sh, which scripts/release.sh runs on the built files: it passes only the version it's given.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("../../scripts/version-check.sh", import.meta.url));

function check(name, contents, version = "0.1.26") {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-version-check-"));
    try {
        const file = path.join(dir, name);
        if (contents !== null) fs.writeFileSync(file, contents);
        return spawnSync("sh", [script, version, file], { encoding: "utf8" }).status;
    } finally {
        fs.rmSync(dir, { recursive: true });
    }
}

const program = (version) => Buffer.concat([Buffer.from([0, 255, 1]), Buffer.from(`app-version:${version};`), Buffer.from([0, 254])]);
// Inno Setup pads the installer's text fields with spaces.
const setup = (version) => Buffer.concat([Buffer.from([0, 255]), Buffer.from(`ProductVersion\0${version}   `, "utf16le")]);

test("a program that says the version passes", () => assert.equal(check("hdm", program("0.1.26")), 0));
test("a program that says another version fails", () => {
    for (const wrong of ["0.1.0", "0.1.263", "0.1.2", "0.1.26+branch.1", "10.1.26"]) assert.notEqual(check("hdm", program(wrong)), 0, wrong);
});
test("a dot stands only for itself", () => assert.notEqual(check("hdm", program("0x1x26")), 0));
test("a program that says none, and one that isn't there, fail", () => {
    assert.notEqual(check("hdm", "nothing"), 0);
    assert.notEqual(check("hdm", null), 0);
});
test("no file at all fails", () => assert.notEqual(spawnSync("sh", [script, "0.1.26"]).status, 0));
test("the installer's file details are what is read", () => {
    assert.equal(check("X-Windows-Setup.exe", setup("0.1.26")), 0);
    for (const wrong of ["0.1.0", "0.1.263", "0.1.2"]) assert.notEqual(check("X-Windows-Setup.exe", setup(wrong)), 0, wrong);
});
