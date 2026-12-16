// scripts/release-sign.sh signs a release's files with minisign and reads each signature back with the public key the
// app carries; scripts/release.sh runs it for every file it publishes (docs/self-update.md, "The signature"). The key
// here is made for the test and thrown away with its folder; dunkelherzmann's own is never read.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const script = path.join(root, "scripts/release-sign.sh");
const has = spawnSync("minisign", ["-v"], { encoding: "utf8" }).status === 0;
const skip = !has && "minisign isn't installed here (only the Mac signs releases)";

// A folder with a new key pair (its public half in keys/), another pair's public key, and two files to sign.
function setup() {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-release-sign-test-"));
    for (const f of ["keys", "other-keys", "out"]) fs.mkdirSync(path.join(dir, f));
    const make = (pub, key) => {
        const made = spawnSync("minisign", ["-G", "-E", "-W", "-p", path.join(dir, pub), "-s", path.join(dir, key)], { encoding: "utf8" });
        assert.equal(made.status, 0, made.stderr);
    };
    make("keys/test-1.pub", "test.key");
    make("other-keys/other.pub", "other.key");
    fs.writeFileSync(path.join(dir, "out", "Herbs-Download-Manager-0.2.40-macOS.zip"), "TEST release file");
    fs.writeFileSync(path.join(dir, "out", "SHA256SUMS.txt"), "TEST sums");
    return dir;
}

function sign(dir, args, key = "test.key") {
    return spawnSync("sh", [script, ...args], { encoding: "utf8", cwd: dir, env: { ...process.env, HDM_UPDATE_KEY: path.join(dir, key), TMPDIR: dir } });
}

test("each file gets a signature that passes with the app's key and names the file", { skip }, () => {
    const dir = setup();
    try {
        const name = "Herbs-Download-Manager-0.2.40-macOS.zip";
        // A relative folder of keys, as a caller in the checkout would give it.
        const run = sign(dir, ["keys", "out", name, "SHA256SUMS.txt"]);
        assert.equal(run.status, 0, run.stderr);
        assert.match(run.stdout, /signed: 2 files with test-1/);
        for (const file of [name, "SHA256SUMS.txt"]) {
            const text = fs.readFileSync(path.join(dir, "out", `${file}.minisig`), "utf8");
            assert.ok(text.split("\n")[2].split("\t").includes(`file:${file}`), text);
            const check = spawnSync("minisign", ["-V", "-p", path.join(dir, "keys/test-1.pub"), "-m", path.join(dir, "out", file)], { encoding: "utf8" });
            assert.equal(check.status, 0, check.stderr);
        }
        // Nothing of the secret key is said, and nothing is left in the temp folder.
        const secret = fs.readFileSync(path.join(dir, "test.key"), "utf8").split("\n")[1];
        assert.ok(!(run.stdout + run.stderr).includes(secret));
        assert.deepEqual(fs.readdirSync(dir).filter((n) => n.startsWith("hdm-sign.")), []);
        // A changed file no longer passes.
        fs.appendFileSync(path.join(dir, "out", name), "!");
        const changed = spawnSync("minisign", ["-V", "-p", path.join(dir, "keys/test-1.pub"), "-m", path.join(dir, "out", name)], { encoding: "utf8" });
        assert.notEqual(changed.status, 0);
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
});

test("a key the app doesn't carry, a missing one and one others can read sign nothing", { skip }, () => {
    const dir = setup();
    try {
        const files = ["out", "SHA256SUMS.txt"];
        const left = () => fs.readdirSync(path.join(dir, "out")).filter((n) => n.endsWith(".minisig"));
        let run = sign(dir, ["keys", ...files], "other.key");
        assert.equal(run.status, 1);
        assert.match(run.stderr, /isn't one the app carries/);
        assert.equal(sign(dir, ["--check", "keys"], "other.key").status, 1, "the check release.sh makes before it builds");
        assert.equal(sign(dir, ["--check", "keys"]).status, 0);
        run = sign(dir, ["keys", ...files], "none.key");
        assert.equal(run.status, 1);
        assert.match(run.stderr, /no signing key at/);
        fs.chmodSync(path.join(dir, "test.key"), 0o644);
        run = sign(dir, ["keys", ...files]);
        assert.equal(run.status, 1);
        assert.match(run.stderr, /can be read by others \(mode 644\)/);
        fs.chmodSync(path.join(dir, "test.key"), 0o600);
        run = sign(dir, ["keys", "out", "missing.zip"]);
        assert.equal(run.status, 1);
        assert.match(run.stderr, /missing\.zip isn't there to sign/);
        assert.deepEqual(left(), []);
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
});

test("release.sh checks the key before it builds, signs what it publishes, and the key stays off GitHub", () => {
    const text = fs.readFileSync(path.join(root, "scripts/release.sh"), "utf8");
    const check = text.indexOf('release-sign.sh" --check "$KEYS" || exit 1');
    assert.ok(check > 0 && check < text.indexOf("build-mac.sh\" --zip"), "the key is checked before anything is built");
    assert.ok(check < text.indexOf("gh workflow run"), "and before GitHub's runner is started");
    assert.match(text, /^KEYS="\$WT\/app\/src\/update\/keys"$/m, "against the keys of the commit being released");
    // Every published file and SHA256SUMS.txt, after the Windows files have come from the runner.
    const signing = text.indexOf('release-sign.sh" "$KEYS" "$OUT" $ASSETS SHA256SUMS.txt || exit 1');
    assert.ok(signing > text.indexOf("gh run download") && signing > text.indexOf("shasum -a 256 $ASSETS"));
    assert.ok(signing < text.indexOf("gh release create"));
    assert.match(text, /^SIGNATURES="\$\(for f in \$ASSETS SHA256SUMS\.txt; do printf '%s\.minisig ' "\$f"; done\)"$/m);
    // The runner's files are signed here, so its run is found by a name nobody can guess, the first of that name.
    assert.match(text, /^REQUEST="\$VERSION-\$\(date \+%Y%m%d-%H%M%S\)-\$\(od -An -N8 -tx1 \/dev\/urandom \| tr -d ' \\n'\)"$/m);
    assert.match(text, /select\(\.displayTitle == \\"Windows release \$REQUEST\\"\) \| \.databaseId" \| tail -1\)"/);
    // The secret key is named nowhere outside comments, so no command of release.sh can send it anywhere.
    const code = text.split("\n").filter((l) => !l.trim().startsWith("#")).join("\n");
    assert.ok(!/update-signing|HDM_UPDATE_KEY/.test(code));
    for (const workflow of fs.readdirSync(path.join(root, ".github/workflows"))) {
        const yml = fs.readFileSync(path.join(root, ".github/workflows", workflow), "utf8");
        assert.ok(!/minisign|update-signing|UPDATE_KEY/i.test(yml), `${workflow} never signs: the key is on the Mac only`);
    }
    // The app carries public keys only.
    for (const file of fs.readdirSync(path.join(root, "app/src/update/keys"))) {
        const lines = fs.readFileSync(path.join(root, "app/src/update/keys", file), "utf8").trim().split("\n");
        assert.ok(file.endsWith(".pub") && lines.length === 2 && /^RW[A-Za-z0-9+/]{54}$/.test(lines[1]), file);
        assert.ok(!/secret/i.test(lines[0]), file);
    }
});
