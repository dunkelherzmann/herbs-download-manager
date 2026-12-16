// scripts/extension-to-folder.sh, which puts the extension in the installed app's "Browser Extension" folder (the one
// Edge loads unpacked) and clears the old copies out of Downloads. Each run gets a home folder of its own.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const script = path.join(root, "scripts/extension-to-folder.sh");
const mac = process.platform === "darwin";
const posix = { skip: process.platform === "win32" };

function home() {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-extension-folder-"));
    const data = mac
        ? path.join(dir, "Library/Application Support/Herb's Download Manager")
        : path.join(dir, "xdg-data/herbs-download-manager");
    return { dir, data, dest: path.join(data, "Browser Extension"), downloads: path.join(dir, "Downloads") };
}

// A copy of this checkout's extension with its manifest set to `version`.
function extension(where, version) {
    fs.cpSync(path.join(root, "extension"), where, { recursive: true });
    const file = path.join(where, "manifest.json");
    fs.writeFileSync(file, fs.readFileSync(file, "utf8").replace(/"version": *"[^"]*"/, `"version": "${version}"`));
    return where;
}

function run(h, source) {
    const env = { ...process.env, HOME: h.dir, XDG_DATA_HOME: path.join(h.dir, "xdg-data"), XDG_CONFIG_HOME: path.join(h.dir, "config") };
    return spawnSync("sh", [script, source], { encoding: "utf8", env });
}

const versionIn = (dir) => JSON.parse(fs.readFileSync(path.join(dir, "manifest.json"), "utf8")).version;

test("a new version replaces the folder's contents, and nothing is left beside it", posix, () => {
    const h = home();
    try {
        extension(h.dest, "1.0");
        fs.writeFileSync(path.join(h.dest, "gone.js"), "");
        const source = extension(path.join(h.dir, "src"), "2.0");
        const r = run(h, source);
        assert.equal(r.status, 0, r.stderr);
        assert.equal(versionIn(h.dest), "2.0");
        assert.ok(!fs.existsSync(path.join(h.dest, "gone.js")), "a file only the old version had stays");
        assert.deepEqual(fs.readdirSync(h.data), ["Browser Extension"]);
    } finally {
        fs.rmSync(h.dir, { recursive: true, force: true });
    }
});

test("a copy that fails partway leaves the folder Edge loads as it was", { skip: posix.skip || process.getuid?.() === 0 }, () => {
    const h = home();
    try {
        extension(h.dest, "1.0");
        const source = extension(path.join(h.dir, "src"), "2.0");
        const unreadable = path.join(source, "unreadable.js");
        fs.writeFileSync(unreadable, "");
        fs.chmodSync(unreadable, 0);
        const r = run(h, source);
        assert.notEqual(r.status, 0, "a failed copy must fail the run");
        assert.match(r.stderr, /is unchanged/);
        assert.equal(versionIn(h.dest), "1.0");
        assert.ok(fs.existsSync(path.join(h.dest, "background.js")), "the old copy lost its files");
        assert.deepEqual(fs.readdirSync(h.data), ["Browser Extension"]);
    } finally {
        fs.rmSync(h.dir, { recursive: true, force: true });
    }
});

test("an old copy a stopped run left beside the folder is put back when the next copy fails", { skip: posix.skip || process.getuid?.() === 0 }, () => {
    const h = home();
    try {
        extension(path.join(h.data, ".Browser Extension.old"), "1.0");
        const source = extension(path.join(h.dir, "src"), "2.0");
        const unreadable = path.join(source, "unreadable.js");
        fs.writeFileSync(unreadable, "");
        fs.chmodSync(unreadable, 0);
        const r = run(h, source);
        assert.notEqual(r.status, 0);
        assert.equal(versionIn(h.dest), "1.0");
        assert.deepEqual(fs.readdirSync(h.data), ["Browser Extension"]);
    } finally {
        fs.rmSync(h.dir, { recursive: true, force: true });
    }
});

test("with a newer version in the folder, the Downloads cleanup still runs", posix, () => {
    const h = home();
    try {
        extension(h.dest, "99.0");
        fs.mkdirSync(path.join(h.downloads, "Herb's DM extension 1.2"), { recursive: true });
        if (mac) fs.writeFileSync(path.join(h.downloads, "Herb's DM extension 1.2 - Edge store.zip"), "");
        const r = run(h, extension(path.join(h.dir, "src"), "2.0"));
        assert.equal(r.status, 0, r.stderr);
        assert.match(r.stdout, /Extension 99\.0 left in/);
        assert.equal(versionIn(h.dest), "99.0");
        // On the Mac the store zip is of what Edge loads, the newer folder.
        const left = fs.readdirSync(h.downloads).sort();
        assert.deepEqual(left, mac ? ["Herb's DM extension 99.0 - Edge store.zip"] : []);
    } finally {
        fs.rmSync(h.dir, { recursive: true, force: true });
    }
});
