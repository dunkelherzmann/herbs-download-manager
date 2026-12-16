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

test("lock folders no branch uses go; when space is short the oldest others go before \"disk low\"", () => scratch((dir) => {
    const base = path.join(dir, "hdm-check-target");
    const old = (Date.now() - 5 * 3600e3) / 1000, older = (Date.now() - 9 * 3600e3) / 1000;
    for (const name of ["", "-aaaaaaaaaaaa", "-bbbbbbbbbbbb", "-cccccccccccc", "-dddddddddddd"]) file(path.join(base + name, "x"), 10);
    file(path.join(dir, "hdm-check-other/x"), 10);
    for (const [name, t] of [["-bbbbbbbbbbbb", older], ["-cccccccccccc", old]]) {
        fs.utimesSync(path.join(base + name, "x"), t, t);
        fs.utimesSync(base + name, t, t);
    }
    // a: this run's own; b, c: another open branch's; d: no branch's any more.
    let r = run("--target", base + "-aaaaaaaaaaaa", "--cap-gb", "25", "--locks", base,
        "--keep-locks", "bbbbbbbbbbbb,cccccccccccc", "--need-gb", "0");
    assert.equal(r.status, 0, r.stderr);
    assert.ok(!fs.existsSync(base + "-dddddddddddd"), "a lock folder no branch uses was kept");
    for (const name of ["", "-aaaaaaaaaaaa", "-bbbbbbbbbbbb", "-cccccccccccc"]) assert.ok(fs.existsSync(base + name), `${name || "the shared folder"} was removed`);
    assert.ok(fs.existsSync(path.join(dir, "hdm-check-other/x")), "a folder of another name was removed");
    assert.match(r.stdout, /linux removed .*hdm-check-target-dddddddddddd, no open branch's Cargo\.lock/);
    // Short of space: the other branches' lock folders go, oldest first, then it still fails; its own and the shared stay.
    r = run("--target", base + "-aaaaaaaaaaaa", "--cap-gb", "25", "--locks", base,
        "--keep-locks", "bbbbbbbbbbbb,cccccccccccc", "--need-gb", "1000000");
    assert.equal(r.status, 3);
    assert.ok(!fs.existsSync(base + "-bbbbbbbbbbbb") && !fs.existsSync(base + "-cccccccccccc"), r.stdout);
    assert.ok(fs.existsSync(base + "-aaaaaaaaaaaa") && fs.existsSync(base), "its own or the shared folder was removed");
    assert.ok(r.stdout.indexOf("bbbbbbbbbbbb") < r.stdout.indexOf("cccccccccccc"), `not oldest first: ${r.stdout}`);
    // Without --keep-locks (the Mac couldn't list the branches) nothing is swept.
    file(path.join(base + "-eeeeeeeeeeee", "x"), 10);
    assert.equal(run("--target", base, "--cap-gb", "25", "--locks", base, "--need-gb", "0").status, 0);
    assert.ok(fs.existsSync(base + "-eeeeeeeeeeee"), "swept without a list of branches");
}));

test("--max-locks keeps only the most recently used lock folders, its own counted; the run marks its own as used", () => scratch((dir) => {
    const base = path.join(dir, "hdm-check-target");
    const hours = (h) => (Date.now() - h * 3600e3) / 1000;
    const age = { "-aaaaaaaaaaaa": 1, "-bbbbbbbbbbbb": 9, "-cccccccccccc": 5, "-dddddddddddd": 3 };
    for (const name of ["", ...Object.keys(age)]) file(path.join(base + name, "x"), 10);
    for (const [name, h] of Object.entries(age)) fs.utimesSync(base + name, hours(h), hours(h));
    const all = "aaaaaaaaaaaa,bbbbbbbbbbbb,cccccccccccc,dddddddddddd";
    // main's build (the shared folder): one variant may stay, the one used last.
    let r = run("--target", base, "--cap-gb", "25", "--locks", base, "--keep-locks", all, "--max-locks", "1", "--need-gb", "0");
    assert.equal(r.status, 0, r.stderr);
    assert.deepEqual(["", "-aaaaaaaaaaaa", "-bbbbbbbbbbbb", "-cccccccccccc", "-dddddddddddd"].filter((n) => fs.existsSync(base + n)),
        ["", "-aaaaaaaaaaaa"], r.stdout);
    assert.match(r.stdout, /linux removed .*hdm-check-target-bbbbbbbbbbbb, over the 1 lock folders kept \(least recently used first\)/);
    assert.ok(r.stdout.indexOf("bbbbbbbbbbbb") < r.stdout.indexOf("cccccccccccc") && r.stdout.indexOf("cccccccccccc") < r.stdout.indexOf("dddddddddddd"), r.stdout);
    // A branch's build in a variant of its own: that one is the variant kept, and it is marked as used now.
    file(path.join(base + "-eeeeeeeeeeee", "x"), 10);
    fs.utimesSync(base + "-eeeeeeeeeeee", hours(20), hours(20));
    r = run("--target", base + "-eeeeeeeeeeee", "--cap-gb", "25", "--locks", base, "--keep-locks", all + ",eeeeeeeeeeee", "--max-locks", "1", "--need-gb", "0");
    assert.equal(r.status, 0, r.stderr);
    assert.ok(fs.existsSync(base + "-eeeeeeeeeeee") && fs.existsSync(base) && !fs.existsSync(base + "-aaaaaaaaaaaa"), r.stdout);
    assert.ok(fs.statSync(base + "-eeeeeeeeeeee").mtimeMs > Date.now() - 60e3, "its own folder wasn't marked as used");
    // A branch's first run, its own folder not made yet: it still counts, so the other variant goes.
    r = run("--target", base + "-ffffffffffff", "--cap-gb", "25", "--locks", base, "--keep-locks", "eeeeeeeeeeee,ffffffffffff", "--max-locks", "1", "--need-gb", "0");
    assert.equal(r.status, 0, r.stderr);
    assert.ok(!fs.existsSync(base + "-eeeeeeeeeeee") && fs.existsSync(base), r.stdout);
}));

test("--warn-gb removes other lock folders, least recently used first, while the disk is under the warn line", () => scratch((dir) => {
    const base = path.join(dir, "hdm-check-target");
    const hours = (h) => (Date.now() - h * 3600e3) / 1000;
    for (const [name, h] of [["", 30], ["-aaaaaaaaaaaa", 2], ["-bbbbbbbbbbbb", 7], ["-cccccccccccc", 4]]) {
        file(path.join(base + name, "x"), 10);
        fs.utimesSync(base + name, hours(h), hours(h));
    }
    // The warn line is never reached here, but the build itself still has room: every other variant goes, no failure.
    const r = run("--target", base + "-aaaaaaaaaaaa", "--cap-gb", "25", "--locks", base,
        "--keep-locks", "aaaaaaaaaaaa,bbbbbbbbbbbb,cccccccccccc", "--warn-gb", "1000000", "--need-gb", "0");
    assert.equal(r.status, 0, r.stderr);
    assert.ok(!fs.existsSync(base + "-bbbbbbbbbbbb") && !fs.existsSync(base + "-cccccccccccc"), r.stdout);
    assert.ok(fs.existsSync(base + "-aaaaaaaaaaaa") && fs.existsSync(base), "its own or the shared folder was removed");
    assert.ok(r.stdout.indexOf("bbbbbbbbbbbb") < r.stdout.indexOf("cccccccccccc"), `not least recently used first: ${r.stdout}`);
    assert.match(r.stdout, /under the 1e\+06 GB warn line/);
}));

// A hand-made target: cargo's CACHEDIR.TAG at its top (or in target/, as hdm-android-run keeps it), with times set
// HOURS ago on every folder and file up to debug/deps.
function handTarget(dir, name, bytes, hours, sub = "") {
    const top = path.join(dir, name), root = path.join(top, sub);
    file(path.join(root, "CACHEDIR.TAG"), 10);
    file(path.join(root, "debug/deps/bin"), bytes);
    const t = (Date.now() - hours * 3600e3) / 1000;
    for (const p of [path.join(root, "debug/deps/bin"), path.join(root, "debug/deps"), path.join(root, "debug"),
        path.join(root, "CACHEDIR.TAG"), root, top]) fs.utimesSync(p, t, t);
    return top;
}

test("hand-made build folders beside the target go once unchanged for 12 h and unused; others stay", () => scratch((dir) => {
    const cache = path.join(dir, "cache"), proc = path.join(dir, "proc");
    fs.mkdirSync(proc);
    const target = handTarget(cache, "hdm-check-target", MB, 20);
    const lock = handTarget(cache, "hdm-check-target-0123abcd", MB, 20);
    const stale = handTarget(cache, "hdm-linux-test-target", MB, 13);
    const nested = handTarget(cache, "hdm-android-run", MB, 13, "target");
    for (const beside of ["src/deep/a/b/file.rs", "artifacts/shot.png"]) {
        const p = path.join(nested, beside), t = Date.now() / 1000 - 40 * 3600;
        file(p, 10);
        fs.utimesSync(p, t, t);
    }
    const fresh = handTarget(cache, "hdm-linux-target", MB, 2);
    const busy = handTarget(cache, "hdm-picture-target", MB, 30);
    file(path.join(cache, "hdm-egui-src/old.rs"), 10);
    fs.utimesSync(path.join(cache, "hdm-egui-src"), Date.now() / 1000 - 99 * 3600, Date.now() / 1000 - 99 * 3600);
    fs.mkdirSync(path.join(proc, "42/fd"), { recursive: true });
    fs.symlinkSync(path.join(fs.realpathSync(busy), "debug/deps/bin"), path.join(proc, "42/fd/3"));
    fs.mkdirSync(path.join(proc, "self"));
    const r = run("--target", target, "--cap-gb", "100", "--locks", target, "--need-gb", "0", "--proc", proc);
    assert.equal(r.status, 0, r.stderr);
    assert.ok(!fs.existsSync(stale), r.stdout);
    assert.ok(!fs.existsSync(path.join(nested, "target")), "a target one level down wasn't seen");
    for (const beside of ["src/deep/a/b/file.rs", "artifacts/shot.png"]) {
        assert.ok(fs.existsSync(path.join(nested, beside)), `${beside} beside a nested target was removed`);
    }
    for (const kept of [target, lock, fresh, busy, path.join(cache, "hdm-egui-src")]) {
        assert.ok(fs.existsSync(kept), `${path.basename(kept)} removed: ${r.stdout}`);
    }
    assert.match(r.stdout, /linux removed .*hdm-linux-test-target \(0\.0 GB\), a build folder unchanged for 13 h and in no process's use/);
}));

test("a process's working folder keeps a stale build folder; without /proc an hour's quiet is enough", () => scratch((dir) => {
    const cache = path.join(dir, "cache"), proc = path.join(dir, "proc");
    const used = handTarget(cache, "used-target", MB, 24);
    fs.mkdirSync(path.join(proc, "7"), { recursive: true });
    fs.symlinkSync(fs.realpathSync(used), path.join(proc, "7/cwd"));
    let r = run("--cache", cache, "--need-gb", "0", "--on", dir, "--proc", proc);
    assert.equal(r.status, 0, r.stderr);
    assert.ok(fs.existsSync(used), r.stdout);
    r = run("--cache", cache, "--need-gb", "0", "--on", dir, "--proc", path.join(dir, "no-proc"));
    assert.equal(r.status, 0, r.stderr);
    assert.ok(!fs.existsSync(used), "kept without /proc");
}));

test("over --hand-cap-gb the least recently used idle build folders go until the rest fit", () => scratch((dir) => {
    const cache = path.join(dir, "cache"), proc = path.join(dir, "proc");
    fs.mkdirSync(proc);
    const oldest = handTarget(cache, "a-target", 2 * MB, 5);
    const middle = handTarget(cache, "b-target", 2 * MB, 4);
    const newest = handTarget(cache, "c-target", 2 * MB, 3);
    const r = run("--cache", cache, "--hand-cap-gb", String(3 / 1024), "--need-gb", "0", "--on", dir, "--proc", proc);
    assert.equal(r.status, 0, r.stderr);
    assert.deepEqual([oldest, middle, newest].map((p) => fs.existsSync(p)), [false, false, true], r.stdout);
    assert.match(r.stdout, /removed .*a-target \(0\.0 GB\), the least recently used idle build folder, while the hand-made ones passed their 0\.00292969 GB cap/);
}));

test("the cap never takes a build folder changed in the last hour, though nothing has it open", () => scratch((dir) => {
    const cache = path.join(dir, "cache"), proc = path.join(dir, "proc");
    fs.mkdirSync(proc);
    const just = handTarget(cache, "just-built-target", 4 * MB, 5 / 60);
    const r = run("--cache", cache, "--hand-cap-gb", String(1 / 1024), "--need-gb", "0", "--on", dir, "--proc", proc);
    assert.equal(r.status, 0, r.stderr);
    assert.ok(fs.existsSync(just), r.stdout);
}));

test("a program running from a build folder keeps it; another tool's tagged cache is no build folder", () => scratch((dir) => {
    const cache = path.join(dir, "cache"), proc = path.join(dir, "proc");
    const running = handTarget(cache, "running-target", MB, 30);
    fs.mkdirSync(path.join(proc, "9"), { recursive: true });
    fs.symlinkSync(path.join(fs.realpathSync(running), "debug/deps/bin"), path.join(proc, "9/exe"));
    const uv = path.join(cache, "uv");
    file(path.join(uv, "CACHEDIR.TAG"), 10);
    file(path.join(uv, "wheels/x.whl"), MB);
    const old = Date.now() / 1000 - 30 * 3600;
    for (const p of [path.join(uv, "wheels/x.whl"), path.join(uv, "wheels"), path.join(uv, "CACHEDIR.TAG"), uv]) fs.utimesSync(p, old, old);
    const r = run("--cache", cache, "--need-gb", "0", "--on", dir, "--proc", proc);
    assert.equal(r.status, 0, r.stderr);
    assert.ok(fs.existsSync(running), r.stdout);
    assert.ok(fs.existsSync(uv), r.stdout);
}));

test("check.sh caps the shared build folder and checks the free space on both workers before building", () => {
    const text = fs.readFileSync(checkSh, "utf8");
    assert.match(text, /^DISK_CAP_GB=25$/m);
    assert.match(text, /^DISK_NEED_GB=20$/m);
    assert.match(text, /^DISK_WARN_GB=25$/m);
    assert.match(text, /^DISK_MAX_LOCKS=1$/m);
    assert.match(text, /&& cd \/tmp\/\$DIR \\\n    && python3 scripts\/worker-disk\.py --machine \$LINUX_MACHINE --target \\\$HOME\/\.cache\/\$TARGET --cap-gb \$DISK_CAP_GB --locks \\\$HOME\/\.cache\/hdm-check-target\$KEEP_LOCKS --max-locks \$DISK_MAX_LOCKS --warn-gb \$DISK_WARN_GB --need-gb \$DISK_NEED_GB \\\n    && export PATH=\\\$HOME\/\.cargo\/bin:\\\$PATH CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_TARGET_DIR=\\\$HOME\/\.cache\/\$TARGET && /);
    assert.match(text, /&& cd \/d %TEMP%\\\\\$DIR \\\n    && powershell -NoProfile -ExecutionPolicy Bypass -File scripts\\\\test-firewall-guard\.ps1 -Ensure -Run \$DIR \\\n    && python scripts\\\\worker-disk\.py --machine \$WINDOWS_MACHINE --target %USERPROFILE%\\\\\.cache\\\\\$TARGET --cap-gb \$DISK_CAP_GB --locks %USERPROFILE%\\\\\.cache\\\\hdm-check-target\$KEEP_LOCKS --max-locks \$DISK_MAX_LOCKS --warn-gb \$DISK_WARN_GB --need-gb \$DISK_NEED_GB \\\n    && set PATH=.*set CARGO_TARGET_DIR=%USERPROFILE%\\\\\.cache\\\\\$TARGET&& /);
    // A branch whose Cargo.lock differs from main's builds in a folder of its own, named for its lock.
    assert.match(text, /^    TARGET=hdm-check-target-\$\{LOCK\}$/m);
    // A failed machine's summary names the cause.
    assert.match(text, /grep -E "disk low on\|panicked\|/);
});

test("mutants.sh's worker lanes keep cargo-mutants' copies in their own folder and remove it", () => {
    const text = fs.readFileSync(mutantsSh, "utf8");
    // Linux: TMPDIR; Windows: TMP and TEMP (GetTempPath reads TMP first).
    assert.match(text, /rtpl="\$\{gone\}cd \$base && TMPDIR=\$base\.tmp PATH=/);
    assert.match(text, /rtpl="\$\{gone\}cd \/d \$base && powershell -NoProfile -ExecutionPolicy Bypass -File scripts\\\\test-firewall-guard\.ps1 -Ensure -Run \$name && set TMP=\$base\.tmp&& set TEMP=\$base\.tmp&& set PATH=/);
    assert.match(text, /clean="cd ~\/Projects\/herbs-download-manager && git worktree remove --force \$base; git update-ref -d \$ref; rm -rf \$base \$base\.out \$base\.tmp \$base\.diff; git worktree prune"/);
    assert.match(text, /\(if exist \$base\.tmp rmdir \/s \/q \$base\.tmp\)/);
});
