// scripts/nas-apk.sh puts a published APK on my NAS as herbs-download-manager-<version>.apk, checks the copy's
// SHA-256 against the release's file and only then removes the older copies there; scripts/release.sh runs it after
// publishing. My rule (2026-12-04): each new APK from main goes there and only the newest stays. 0.2.1379 was
// published without it (2026-12-09). The folder here is a temp one (HDM_NAS_DIR): the test never touches the share.
import { test } from "node:test";
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const script = path.join(root, "scripts/nas-apk.sh");
const posix = { skip: process.platform === "win32" };
const VERSION = "0.2.9";
const NEW = `herbs-download-manager-${VERSION}.apk`;
const sha = (file) => crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");

// A "share" holding an older copy and files that aren't ours; `stubs` are programs put first in PATH.
function nas(run, { mounted = true, stubs = {} } = {}) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-nas-"));
    try {
        const share = path.join(dir, "share", "Downloads");
        const apk = path.join(dir, `Herbs-Download-Manager-${VERSION}-Android.apk`);
        fs.writeFileSync(apk, "the published apk");
        if (mounted) {
            fs.mkdirSync(path.join(share, "herbs-download-manager-old.apk.d"), { recursive: true });
            fs.writeFileSync(path.join(share, "herbs-download-manager-0.2.7.apk"), "older");
            fs.writeFileSync(path.join(share, "herbs-download-manager-0.2.8.apk"), "old");
            fs.writeFileSync(path.join(share, "herbs-cash-flow-0.1.3.apk"), "another app");
            fs.writeFileSync(path.join(share, "herbs-download-manager-notes.txt"), "my notes");
            fs.writeFileSync(path.join(share, "film.mkv"), "a download");
        }
        fs.mkdirSync(path.join(dir, "bin"));
        for (const [name, body] of Object.entries(stubs)) {
            fs.writeFileSync(path.join(dir, "bin", name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
        }
        const call = (args = [apk, VERSION]) => {
            const done = spawnSync("sh", [script, ...args], {
                encoding: "utf8",
                env: { PATH: `${path.join(dir, "bin")}:/usr/bin:/bin`, HOME: dir, TMPDIR: dir, HDM_NAS_DIR: share },
            });
            return { status: done.status, output: done.stdout + done.stderr };
        };
        run({ call, share, apk, list: () => fs.readdirSync(share).sort() });
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
}
const OTHERS = ["film.mkv", "herbs-cash-flow-0.1.3.apk", "herbs-download-manager-notes.txt", "herbs-download-manager-old.apk.d"];

test("the new APK is copied, its hash checked, and the older copies removed; nothing else is touched", posix, () => {
    nas(({ call, share, apk, list }) => {
        const { status, output } = call();
        assert.equal(status, 0, output);
        assert.deepEqual(list(), [...OTHERS, NEW].sort());
        assert.equal(sha(path.join(share, NEW)), sha(apk));
        assert.equal(fs.readFileSync(path.join(share, "herbs-cash-flow-0.1.3.apk"), "utf8"), "another app");
        assert.match(output, new RegExp(`nas: ${NEW.replaceAll(".", "\\.")} \\(SHA-256 ${sha(apk)}\\)`));
        assert.match(output, /removed herbs-download-manager-0\.2\.7\.apk/);
        assert.match(output, /removed herbs-download-manager-0\.2\.8\.apk/);
        // Run again: the same folder, nothing removed.
        const again = call();
        assert.equal(again.status, 0, again.output);
        assert.deepEqual(list(), [...OTHERS, NEW].sort());
        assert.doesNotMatch(again.output, /removed/);
    });
});

test("a newer copy stays, compared by number, and a part file left by a killed run is cleared", posix, () => {
    nas(({ call, share, list }) => {
        fs.writeFileSync(path.join(share, "herbs-download-manager-0.2.10.apk"), "newer");
        fs.writeFileSync(path.join(share, ".herbs-download-manager-0.2.8.apk.part"), "half");
        const { status, output } = call();
        assert.equal(status, 0, output);
        assert.deepEqual(list(), [...OTHERS, NEW, "herbs-download-manager-0.2.10.apk"].sort());
        assert.match(output, /kept herbs-download-manager-0\.2\.10\.apk, newer than 0\.2\.9/);
    });
});

test("a share that isn't mounted fails nothing: the copy is owed, with the command that makes it", posix, () => {
    nas(({ call, share, apk }) => {
        const { status, output } = call();
        assert.equal(status, 0, output);
        assert.match(output, /isn't mounted/);
        assert.match(output, /the NAS copy is owed/);
        assert.ok(output.includes(`sh scripts/nas-apk.sh '${apk}' ${VERSION}`), output);
        assert.ok(!fs.existsSync(share), "the folder isn't made");
    }, { mounted: false });
});

test("a copy whose hash differs is removed and the older copies stay", posix, () => {
    // cp writes something else, as a share that drops bytes would.
    nas(({ call, list }) => {
        const { status, output } = call();
        assert.equal(status, 1, output);
        assert.match(output, /SHA-256/);
        assert.match(output, /the NAS copy is owed/);
        assert.deepEqual(list(), [...OTHERS, "herbs-download-manager-0.2.7.apk", "herbs-download-manager-0.2.8.apk"].sort());
    }, { stubs: { cp: 'printf damaged >"$2"' } });
});

test("a copy that can't be written leaves the older copies", posix, () => {
    nas(({ call, list }) => {
        const { status, output } = call();
        assert.equal(status, 1, output);
        assert.match(output, /the NAS copy is owed/);
        assert.deepEqual(list(), [...OTHERS, "herbs-download-manager-0.2.7.apk", "herbs-download-manager-0.2.8.apk"].sort());
    }, { stubs: { cp: "echo 'cp: No space left on device' >&2; exit 1" } });
});

test("a missing APK or version is refused before the share is looked at", posix, () => {
    nas(({ call, apk, list }) => {
        const before = list();
        for (const args of [[], [apk], [`${apk}.missing`, VERSION], [apk, "../x"]]) {
            const { status, output } = call(args);
            assert.equal(status, 2, output);
        }
        assert.deepEqual(list(), before);
    });
});

test("release.sh makes the NAS copy only after publishing, and a failed copy doesn't fail the release", () => {
    const text = fs.readFileSync(path.join(root, "scripts/release.sh"), "utf8");
    const publish = text.slice(text.indexOf('if [ "$PUBLISH" = 1 ]; then\n    (cd "$OUT" && gh release create'));
    assert.match(publish, /gh release create [\s\S]*\n    sh "\$WT\/scripts\/nas-apk\.sh" "\$OUT\/\$APK" "\$VERSION" \|\| echo "[^"\n]*is published[^"\n]*NAS[^"\n]*" >&2\nfi/);
    const nasText = fs.readFileSync(script, "utf8");
    assert.match(nasText, /^DIR="\$\{HDM_NAS_DIR:-\$\(cat "\$HOME\/\.config\/herbs-download-manager\/nas-dir" 2>\/dev\/null\)\}"$/m);
});
