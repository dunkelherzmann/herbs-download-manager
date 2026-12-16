// The release's files: linux/scripts/build-linux.sh --portable writes the portable Linux binary's archive (the app,
// hdm and hdm-pages with LICENSE and THIRD-PARTY-NOTICES.md, SPECIFICATION.md §1), and scripts/release.sh lists every file it
// publishes once, so SHA256SUMS.txt has a line for each (docs/self-update.md checks downloads against it).
// For build-linux.sh, flatpak, strip and objdump are stand-ins: the stand-in SDK "builds" three scripts that say their
// version and answer --self-check.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const posix = { skip: process.platform === "win32" };
const VERSION = "0.2.9";

function portable({ selfCheck = 0, glibc = "2.39", version = VERSION, objdump = null } = {}) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-portable-"));
    try {
        for (const file of ["linux/scripts/build-linux.sh", "scripts/version-check.sh", "LICENSE", "THIRD-PARTY-NOTICES.md"]) {
            fs.mkdirSync(path.dirname(path.join(dir, file)), { recursive: true });
            fs.copyFileSync(path.join(root, file), path.join(dir, file));
        }
        fs.writeFileSync(path.join(dir, "scripts/version.sh"), `echo ${VERSION}\n`);
        fs.mkdirSync(path.join(dir, "bin"));
        const stub = (name, body) => fs.writeFileSync(path.join(dir, "bin", name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
        // A built program: says its version (as core/src/lib.rs's marker) and passes or fails its self-check.
        const program = `#!/bin/sh\n# app-version:${version};\n[ "$1" = --self-check ] && exit ${selfCheck}\nexit 0\n`;
        stub("flatpak", `case "$1" in
    info) exit 0 ;;
    run) T="$HOME/.cache/hdm-egui-sdk-target/release"; mkdir -p "$T"
         for p in herbs-download-manager hdm hdm-pages; do printf '%s' '${program}' >"$T/$p"; chmod +x "$T/$p"; done ;;
    *) exit 3 ;;
esac`);
        stub("strip", "exit 0");
        stub("objdump", objdump ?? `echo "0000 DF *UND* GLIBC_2.17 memcpy"; echo "0000 DF *UND* GLIBC_${glibc} f"`);
        const out = path.join(dir, "out", `Herbs-Download-Manager-${VERSION}-Linux-x86_64.tar.gz`);
        const run = spawnSync("sh", [path.join(dir, "linux/scripts/build-linux.sh"), "--portable", out], {
            encoding: "utf8",
            env: { PATH: `${path.join(dir, "bin")}:/usr/bin:/bin`, HOME: dir, TMPDIR: dir },
        });
        let listing = null;
        if (fs.existsSync(out)) {
            listing = spawnSync("tar", ["-tzf", out], { encoding: "utf8" }).stdout.trim().split("\n").sort();
        }
        return { status: run.status, output: run.stdout + run.stderr, listing };
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
}

test("--portable writes the archive with the app, hdm, hdm-pages and the licences in one folder", posix, () => {
    const { status, output, listing } = portable();
    assert.equal(status, 0, output);
    const folder = `herbs-download-manager-${VERSION}`;
    assert.deepEqual(listing, [`${folder}/`, `${folder}/LICENSE`, `${folder}/THIRD-PARTY-NOTICES.md`,
        `${folder}/hdm`, `${folder}/hdm-pages`, `${folder}/herbs-download-manager`].sort());
    assert.match(output, /glibc 2\.39/);
});

test("a program that fails its self-check writes no archive", posix, () => {
    const { status, output, listing } = portable({ selfCheck: 1 });
    assert.notEqual(status, 0, output);
    assert.equal(listing, null);
});

test("programs that don't say the version write no archive", posix, () => {
    const { status, output, listing } = portable({ version: "0.2.8" });
    assert.notEqual(status, 0, output);
    assert.equal(listing, null);
});

test("a binary needing a newer glibc than the release notes promise writes no archive", posix, () => {
    const { status, output, listing } = portable({ glibc: "2.41" });
    assert.notEqual(status, 0, output);
    assert.match(output, /glibc 2\.41/);
    assert.equal(listing, null);
});

test("the release notes promise the glibc build-linux.sh holds the binary to", () => {
    const floor = fs.readFileSync(path.join(root, "linux/scripts/build-linux.sh"), "utf8").match(/^GLIBC_FLOOR=([0-9.]+)$/m);
    assert.ok(floor, "build-linux.sh sets GLIBC_FLOOR");
    const notes = fs.readFileSync(path.join(root, "scripts/release-notes.md"), "utf8");
    assert.ok(notes.includes(`glibc ${floor[1]} or later`), "the notes name the same glibc");
    assert.ok(notes.includes("Herbs-Download-Manager-VERSION-Linux-x86_64.tar.gz"), "the notes name the archive");
    assert.ok(notes.includes("`hdm-pages`"), "the notes name every program in the archive");
});

test("release.sh checksums and publishes the same files, the portable Linux archive among them", () => {
    const text = fs.readFileSync(path.join(root, "scripts/release.sh"), "utf8");
    const assets = text.match(/^ASSETS="([^"]*)"$/m);
    assert.ok(assets, "release.sh lists its files once, in ASSETS");
    const names = assets[1].trim().split(/\s+/);
    // Every file it names for the release is in the list.
    const named = [...text.matchAll(/^([A-Z0-9]+)="(?:Herbs-|install-)[^"]*"$/gm)].map((m) => `$${m[1]}`);
    assert.ok(named.length >= 7, named.join(" "));
    assert.deepEqual([...names].sort(), [...named].sort());
    assert.match(text, /^LINPORT="Herbs-Download-Manager-\$VERSION-Linux-x86_64\.tar\.gz"$/m);
    assert.match(text, /shasum -a 256 \$ASSETS >SHA256SUMS\.txt/);
    assert.match(text, /gh release create [^\n]*(?:\n[^\n]*)*?\$ASSETS SHA256SUMS\.txt \$SIGNATURES\)?$/m);
    assert.match(text, /build-linux\.sh --portable ~\/\$LINPORT/);
    // The Android APK is published only with the release key's certificate, which the repository names.
    assert.match(text, /^APK="Herbs-Download-Manager-\$VERSION-Android\.apk"$/m);
    assert.match(text, /apksigner" verify --print-certs/);
    const cert = fs.readFileSync(path.join(root, "android/release-cert.sha256"), "utf8").trim();
    assert.match(cert, /^([0-9A-F]{2}:){31}[0-9A-F]{2}$/);
    assert.ok(named.length >= 7, named.join(" "));
    // Windows ships its installer only: no portable zip (dunkelherzmann, 2026-12-11).
    assert.match(text, /^SETUP="Herbs-Download-Manager-\$VERSION-Windows-Setup\.exe"$/m);
    assert.doesNotMatch(text, /-Windows\.zip/);
});

test("a glibc that can't be read writes no archive", posix, () => {
    for (const objdump of ["exit 1", "echo 'no symbols'"]) {
        const { status, output, listing } = portable({ objdump });
        assert.notEqual(status, 0, output);
        assert.equal(listing, null);
    }
});
