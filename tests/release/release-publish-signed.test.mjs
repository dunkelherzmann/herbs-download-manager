// A release's files reach GitHub only from the Mac, each with its minisign signature beside it: the app takes no
// update without one (docs/self-update.md, "The signature"), and the secret key is on the Mac only. So GitHub's
// runners build files and publish none: a tag push once attached the Windows files and rewrote SHA256SUMS.txt
// there, unsigned, which made a release the app refuses.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const read = (file) => fs.readFileSync(path.join(root, file), "utf8");
const code = (text) => text.split("\n").filter((l) => !l.trim().startsWith("#")).join("\n");

test("no workflow can publish a file: none may write to the repository or touch a release", () => {
    const dir = ".github/workflows";
    for (const name of fs.readdirSync(path.join(root, dir))) {
        const yml = code(read(`${dir}/${name}`));
        assert.ok(!/^\s*contents:\s*write\b/m.test(yml), `${name} asks to write to the repository`);
        assert.ok(!/write-all/.test(yml), `${name} asks to write everything`);
        assert.match(yml, /^permissions:\n(  [a-z-]+: (read|none)\n)+/m, `${name} names read-only rights for all its jobs`);
        assert.ok(!/gh\s+release|releases\/|action-gh-release|upload-release-asset/.test(yml), `${name} touches a release`);
    }
});

test("the Windows release workflow runs only when release.sh starts it, and only builds", () => {
    const yml = code(read(".github/workflows/release-windows.yml"));
    const on = yml.match(/^on:\n((?:  .*\n)+)/m)[1];
    assert.deepEqual(on.match(/^  [a-z_]+:/gm), ["  workflow_dispatch:"], "no tag push starts it");
    assert.ok(!/tags:/.test(yml));
    assert.deepEqual(yml.match(/^  [a-z_]+:\n    (?:needs|if|runs-on)/gm).map((j) => j.trim().split(":")[0]), ["windows"], "its one job builds");
    assert.match(yml, /uses: actions\/upload-artifact@v4\n        with:\n          name: windows-release\n/, "and leaves the files for release.sh");
});

test("release.sh is the one publisher, and every file it publishes has its signature beside it", () => {
    const sh = code(read("scripts/release.sh"));
    // The Windows files are among the files signed.
    assert.match(sh, /^SETUP="Herbs-Download-Manager-\$VERSION-Windows-Setup\.exe"$/m);
    assert.match(sh, /^PS1="install-windows\.ps1"$/m);
    const assets = sh.match(/^ASSETS="(.*)"$/m)[1].split(" ");
    assert.ok(assets.includes("$SETUP") && assets.includes("$PS1"), assets.join(" "));
    assert.match(sh, /release-sign\.sh" "\$KEYS" "\$OUT" \$ASSETS SHA256SUMS\.txt \|\| exit 1/);
    assert.match(sh, /^SIGNATURES="\$\(for f in \$ASSETS SHA256SUMS\.txt; do printf '%s\.minisig ' "\$f"; done\)"$/m);
    // One command publishes, with the files and their signatures together; nothing is added to a release later.
    const publish = sh.replace(/\\\n\s*/g, " ").match(/gh release [a-z]+[^\n]*/g);
    assert.equal(publish.length, 1, publish.join("\n"));
    assert.match(publish[0], /^gh release create "v\$VERSION" .* \$ASSETS SHA256SUMS\.txt \$SIGNATURES\)$/);
    // No other script publishes.
    for (const dir of ["scripts", "app/scripts", "macos/scripts", "linux/scripts", "windows/scripts", "android/scripts"]) {
        for (const name of fs.readdirSync(path.join(root, dir))) {
            if (dir === "scripts" && name === "release.sh") continue;
            const file = path.join(dir, name);
            if (!fs.statSync(path.join(root, file)).isFile()) continue;
            assert.ok(!/gh\s+release\s+(create|upload|edit)/.test(code(read(file))), `${file} publishes release files`);
        }
    }
});
