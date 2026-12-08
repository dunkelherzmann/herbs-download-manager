// scripts/check.sh runs the Mac phase (build, tests, clippy) only when the branch changed something the Mac checks:
// a branch that changed only android/, docs/, design/, bugs.d/, enhancements.d/ or top-level .md files prints
// "mac: skipped (no change the Mac checks)" and leaves the Mac slot to other runs (Setup evaluation rec 3: the mac
// slot was about 80% busy, and 28% of PRs changed only those). Linux and Windows still run, and so does security.
// Run here on a throwaway repository with stand-ins for slot.py, the worker runs, the Mac build, gitleaks and cargo.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const scripts = fileURLToPath(new URL("../../scripts/", import.meta.url));

const slot = `import os, subprocess, sys
a = sys.argv[1:]
if a[0] == "run":
    open(os.environ["LOG"], "a").write("slot %s\\n" % a[1])
    sys.exit(subprocess.call([x.replace("{lane}", a[1].split("|")[0]) for x in a[a.index("--") + 1:]]))
if a[0] == "down":
    sys.exit(1)
sys.exit(2)
`;
const logged = (what) => `#!/bin/sh\necho "${what}" >>"$LOG"\nexit 0\n`;
const ok = "#!/bin/sh\nexit 0\n";

// Commits CHANGED (file paths) on feat/x over main, pushes it and runs check.sh there (EXTRA: more environment).
// MOVED: [from, to] pairs, each file committed on main first and moved on feat/x.
function check(changed, moved = [], extra = {}) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-mac-skip-test-"));
    try {
        const repo = path.join(dir, "repo"), origin = path.join(dir, "origin.git"), home = path.join(dir, "home");
        const bin = path.join(dir, "bin"), log = path.join(dir, "log");
        const write = (file, text, mode = 0o755) => { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, text, { mode }); };
        for (const name of ["check.sh", "keep-failed-log.sh"]) write(path.join(repo, "scripts", name), fs.readFileSync(path.join(scripts, name)));
        write(path.join(repo, "scripts/check-worker.sh"), logged("worker $1"));
        write(path.join(repo, "scripts/test.sh"), logged("mac test"));
        write(path.join(repo, "app/scripts/build-mac.sh"), logged("mac build"));
        write(path.join(repo, ".gitignore"), ".build/\n");
        for (const name of ["gitleaks", "cargo"]) write(path.join(bin, name), ok);
        write(path.join(home, ".agents/library/herberts-preferences/scripts/slot.py"), slot);
        const git = (...args) => spawnSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], { encoding: "utf8" });
        git("init", "-q", "--bare", origin);
        git("init", "-q", "-b", "main", repo);
        for (const [from] of moved) write(path.join(repo, from), "same text in both places\n", 0o644);
        git("-C", repo, "add", ".");
        git("-C", repo, "commit", "-qm", "base");
        git("-C", repo, "remote", "add", "origin", origin);
        git("-C", repo, "push", "-q", "origin", "main");
        git("-C", repo, "checkout", "-qb", "feat/x");
        for (const f of changed) write(path.join(repo, f), "x\n", 0o644);
        for (const [from, to] of moved) { fs.mkdirSync(path.dirname(path.join(repo, to)), { recursive: true }); git("-C", repo, "mv", from, to); }
        git("-C", repo, "add", ".");
        git("-C", repo, "commit", "-qm", "change");
        git("-C", repo, "push", "-q", "origin", "feat/x");
        const env = { ...process.env, HOME: home, PATH: `${bin}:${process.env.PATH}`, LOG: log };
        delete env.HDM_LINUX_HOST; delete env.HDM_WINDOWS_HOST;
        delete env.CHECK_FULL; delete env.CHECK_TIER; delete env.FULL_CHECK_EACH_PR; delete env.CHECK_LINUX_LANE; delete env.CHECK_ONLY;  // the outer run (--only too)'s tier must not reach the copy
        Object.assign(env, extra);
        const run = spawnSync("sh", [path.join(repo, "scripts/check.sh")], { encoding: "utf8", env });
        let calls = [];
        try { calls = fs.readFileSync(log, "utf8").trim().split("\n"); } catch {}
        return { status: run.status, out: run.stdout + run.stderr, calls: calls.sort() };
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
}

test("only Android, docs, designs, tracker fragments and top-level Markdown: the Mac phase is skipped", () => {
    const r = check(["android/app/src/main/A.kt", "docs/a.md", "design/w.svg", "bugs.d/fix-x.md",
        "enhancements.d/feat-x.md", "SPECIFICATION.md", "README.md"]);
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^mac: skipped \(no change the Mac checks\)$/m);
    assert.match(r.out, /^security: passed/m);
    // The pr tier leaves Linux and Windows to GitHub Actions (trial T24).
    assert.match(r.out, /^linux: skipped \(pr tier: /m);
    assert.match(r.out, /^windows: skipped \(pr tier: /m);
    assert.deepEqual(r.calls, [], "no slot taken, no worker run");
});

for (const file of ["core/src/a.rs", "app/src/b.rs", "Cargo.lock", "scripts/x.sh", "tests/extension/y.test.js",
    "ffi/src/c.rs", "THIRD-PARTY-NOTICES.md", "core/README.md", "android/scripts/test-app.sh"]) {
    test(`${file} changed: the Mac phase runs`, () => {
        const r = check(["android/app/src/main/A.kt", file]);
        assert.equal(r.status, 0, r.out);
        assert.match(r.out, /^mac: passed/m);
        assert.ok(r.calls.includes("slot mac") && r.calls.includes("mac build") && r.calls.includes("mac test"), r.calls.join(", "));
    });
}

test("a Mac file moved into a skipped folder: the Mac phase runs", () => {
    const r = check([], [["core/src/a.rs", "docs/a.rs"]]);
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^mac: passed/m);
});

// Docs only (trial T13): Linux and Windows build the same code as main, so the gui tier leaves them to other runs (the pr
// tier never runs them: GitHub Actions does, trial T24).
const docs = ["docs/a.md", "design/w.svg", "bugs.d/fix-x.md", "enhancements.d/feat-x.md", "SPECIFICATION.md", "README.md"];

test("only docs, designs, tracker fragments and top-level Markdown: Linux and Windows are skipped too", () => {
    const r = check(docs);
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^linux: skipped \(pr tier: GitHub Actions' build\.yml checks it\)$/m);
    assert.match(r.out, /^windows: skipped \(pr tier: GitHub Actions' build\.yml checks it\)$/m);
    assert.match(r.out, /^mac: skipped/m);
    assert.match(r.out, /^security: passed/m);
    assert.deepEqual(r.calls, [], "no slot taken, no worker run");
});

test("docs only in the gui tier (pr-land's run per land): Linux and Windows are skipped", () => {
    const r = check(docs, [], { CHECK_TIER: "gui" });
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^linux: skipped \(docs only: the same code as main\)$/m);
    assert.match(r.out, /^windows: skipped \(docs only: the same code as main\)$/m);
    assert.deepEqual(r.calls, []);
});

test("docs only in the full tier: every machine runs", () => {
    const r = check(docs, [], { CHECK_FULL: "1" });
    assert.match(r.out, /^linux: passed/m);
    assert.match(r.out, /^windows: passed/m);
    assert.match(r.out, /^mac: passed/m);
});

for (const file of ["THIRD-PARTY-NOTICES.md", "android/app/src/main/A.kt", "core/src/a.rs", "Cargo.lock", "LICENSE"]) {
    test(`docs and ${file}: Linux and Windows run (gui tier)`, () => {
        const r = check([...docs, file], [], { CHECK_TIER: "gui" });
        assert.equal(r.status, 0, r.out);
        assert.match(r.out, /^linux: passed/m);
        assert.match(r.out, /^windows: passed/m);
    });
}

test("a code file moved into docs/: Linux and Windows run (gui tier)", () => {
    const r = check([], [["core/src/a.rs", "docs/a.rs"]], { CHECK_TIER: "gui" });
    assert.match(r.out, /^linux: passed/m);
    assert.match(r.out, /^windows: passed/m);
});
