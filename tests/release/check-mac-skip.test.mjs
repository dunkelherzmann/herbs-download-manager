// Which machines scripts/check.sh leaves out. The change tier leaves Linux and Windows to the
// nightly full check, and the Mac too for docs only. The gui tier skips the Mac, and Linux and Windows too for a docs-only branch (trial T13). The full
// tier runs everything. Run here on a throwaway repository with stand-ins for slot.py, the worker runs, the Mac build,
// gitleaks and cargo.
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
        // Clippy's ratchet runs clippy itself (scripts/clippy-baseline.py): its stand-in passes.
        write(path.join(repo, "scripts/clippy-baseline.py"), "import sys\nsys.exit(0)\n");
        write(path.join(repo, "macos/scripts/build-mac.sh"), logged("mac build"));
        write(path.join(repo, ".gitignore"), ".build/\n");
        for (const name of ["gitleaks", "cargo"]) write(path.join(bin, name), ok);
        write(path.join(home, ".agents/library/owner-preferences/scripts/slot.py"), slot);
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

// Docs only (trial T13): Linux and Windows build the same code as main, so the gui tier leaves them out.
const docs = ["docs/a.md", "design/w.svg", "bugs.d/fix-x.md", "enhancements.d/feat-x.md", "SPECIFICATION.md", "README.md"];

test("change tier, docs only: security only, no machine runs", () => {
    const r = check(docs, [], { CHECK_TIER: "change" });
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^mac: skipped \(docs only/m);
    for (const m of ["linux", "windows"]) {
        assert.match(r.out, new RegExp(`^${m}: skipped \\(change tier: nightly\\.sh's full check runs it\\)$`, "m"), m);
    }
    assert.match(r.out, /^security: passed/m);
    assert.deepEqual(r.calls, [], "no slot taken, no build, no worker run");
});

test("docs only in the gui tier (trial T13): Linux and Windows are skipped", () => {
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
