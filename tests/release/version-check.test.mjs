// scripts/version-check.sh, which scripts/release.sh and linux/scripts/build-linux.sh run on the built files: it passes only the version it's given.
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

// The Flatpak's package information, which Software and `flatpak` show.
const metainfo = (releases) => `<component>\n  <releases>\n    ${releases}\n  </releases>\n</component>\n`;
const release = (version, date = "2026-12-05") => `<release version="${version}" date="${date}"/>`;
const info = "org.herbsdownloadmanager.app.metainfo.xml";

test("package information that says the version and a date passes", () => {
    assert.equal(check(info, metainfo(release("0.1.26"))), 0);
    assert.equal(check(info, metainfo(release("0.1.26+branch.2")), "0.1.26+branch.2"), 0);
});
test("package information that says another version, or no date, fails", () => {
    for (const wrong of ["0.1.0", "0.1.263", "0.1.26+branch.1", "0x1x26"]) assert.notEqual(check(info, metainfo(release(wrong))), 0, wrong);
    for (const date of ["", "@DATE@", "today"]) assert.notEqual(check(info, metainfo(release("0.1.26", date))), 0, date);
    assert.notEqual(check(info, metainfo("")), 0);
});
// Software shows the newest release listed: an old one typed in beside the right one would be wrong too.
test("package information with a second release fails", () =>
    assert.notEqual(check(info, metainfo(release("0.1.26") + "\n    " + release("9.0.0"))), 0));
