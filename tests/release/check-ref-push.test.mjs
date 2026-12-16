// scripts/check.sh records a full pass as refs/checks/full/<tree> on origin (HDM's local trunk) and in the Linux and
// Windows clones, sent over the local network (scripts/send-commit.sh), where their install gates read it: their origin
// is GitHub, which gets nothing until a release (C8, 2026-12-13). A failed send only warns. Nothing goes to GitHub.
// Run here on a throwaway repository with the same stand-ins as check-tiers.test.mjs.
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
    lane = [l for l in a[1].split("|") if l not in os.environ.get("DOWN", "").split()][0]
    sys.exit(subprocess.call([x.replace("{lane}", lane) for x in a[a.index("--") + 1:]]))
if a[0] == "down":
    sys.exit(0 if a[1] in os.environ.get("DOWN", "").split() else 1)
if a[0] == "owe":
    print("%s: skipped (down), owed" % a[1])
    sys.exit(0)
sys.exit(2)
`;
// The worker stand-in logs its machine and the command it would run there.
const worker = `#!/bin/sh
printf 'worker %s | %s\\n' "$1" "$2" >>"$LOG"
[ "$1" = "$FAIL_WORKER" ] && { echo "error: failed"; exit 1; }
exit 0
`;
const logged = (what) => `#!/bin/sh\necho "${what}" >>"$LOG"\nexit 0\n`;
const ok = "#!/bin/sh\nexit 0\n";

const write = (file, text, mode = 0o755) => {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, text, { mode });
};
const git = (...args) => spawnSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], { encoding: "utf8" });

// A repo with origin, main and a pushed feat/x that changed CHANGED; app/tests has a window test and a unit test.
function repo(changed = ["core/src/a.rs"]) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-ref-push-test-"));
    const r = { dir, repo: path.join(dir, "repo"), origin: path.join(dir, "origin.git"), home: path.join(dir, "home"),
        bin: path.join(dir, "bin"), log: path.join(dir, "log") };
    for (const name of ["check.sh", "keep-failed-log.sh", "full-check-gate.sh"]) {
        write(path.join(r.repo, "scripts", name), fs.readFileSync(path.join(scripts, name)));
    }
    write(path.join(r.repo, "scripts/check-worker.sh"), worker);
    // The record's sends: logged, and refused for the machine in FAIL_SEND.
    write(path.join(r.repo, "scripts/send-commit.sh"),
        `#!/bin/sh\necho "send $*" >>"$LOG"\n[ "$1" = "$FAIL_SEND" ] && { echo "send-commit: no" >&2; exit 1; }\nexit 0\n`);
    write(path.join(r.repo, "scripts/test.sh"), logged("mac test"));
    // Clippy's ratchet runs clippy itself (scripts/clippy-baseline.py): its stand-in passes.
    write(path.join(r.repo, "scripts/clippy-baseline.py"), "import sys\nsys.exit(0)\n");
    write(path.join(r.repo, "macos/scripts/build-mac.sh"), logged("mac build"));
    write(path.join(r.repo, "app/tests/about.rs"), "use egui_kittest::Harness;\n", 0o644);
    write(path.join(r.repo, "app/tests/logic.rs"), "#[test] fn t() {}\n", 0o644);
    write(path.join(r.repo, "app/tests/common/mod.rs"), "use egui_kittest::Harness;\n", 0o644);
    write(path.join(r.repo, ".gitignore"), ".build/\n");
    write(path.join(r.bin, "gitleaks"), logged("gitleaks"));
    write(path.join(r.bin, "cargo"), `#!/bin/sh\n[ "$1" = audit ] || echo "cargo $*" >>"$LOG"\nexit 0\n`);
    write(path.join(r.bin, "node"), `#!/bin/sh\necho "node $*" >>"$LOG"\nexit 0\n`);
    write(path.join(r.repo, "Cargo.toml"), '[workspace]\nresolver = "3"\nmembers = ["core", "ffi", "app", "tools/hd-mock"]\n', 0o644);
    for (const [dir, name] of [["core", "hd-core"], ["ffi", "hd-ffi"], ["app", "hdm-app"], ["tools/hd-mock", "hd-mock"]]) {
        write(path.join(r.repo, dir, "Cargo.toml"), `[package]\nname = "${name}"\n\n[dependencies]\nname = "not-this"\n`, 0o644);
    }
    write(path.join(r.home, ".agents/library/owner-preferences/scripts/slot.py"), slot);
    git("init", "-q", "--bare", r.origin);
    git("init", "-q", "-b", "main", r.repo);
    git("-C", r.repo, "add", ".");
    git("-C", r.repo, "commit", "-qm", "base");
    git("-C", r.repo, "remote", "add", "origin", r.origin);
    git("-C", r.repo, "push", "-q", "origin", "main");
    git("-C", r.repo, "checkout", "-qb", "feat/x");
    for (const f of changed) write(path.join(r.repo, f), "x\n", 0o644);
    git("-C", r.repo, "add", ".");
    git("-C", r.repo, "commit", "-qm", "change");
    git("-C", r.repo, "push", "-q", "origin", "feat/x");
    r.env = { ...process.env, HOME: r.home, PATH: `${r.bin}:${process.env.PATH}`, LOG: r.log };
    delete r.env.CHECK_FULL; delete r.env.CHECK_TIER; delete r.env.FULL_CHECK_EACH_PR; delete r.env.CHECK_LINUX_LANE; delete r.env.CHECK_ONLY;  // the outer run (--only too)'s tier must not reach the copy
    for (const k of ["HDM_LINUX_HOST", "HDM_WINDOWS_HOST", "CHECK_TIER", "CHECK_FULL", "HDM_INSTALL_UNCHECKED"]) delete r.env[k];
    r.refs = () => git("-C", r.repo, "ls-remote", "origin", "refs/checks/*").stdout.trim();
    r.tree = () => git("-C", r.repo, "rev-parse", "HEAD^{tree}").stdout.trim();
    r.remove = () => fs.rmSync(dir, { recursive: true, force: true });
    return r;
}

function check(r, env = {}, args = []) {
    try { fs.rmSync(r.log); } catch {}
    const run = spawnSync("sh", [path.join(r.repo, "scripts/check.sh"), ...args], { encoding: "utf8", env: { ...r.env, ...env } });
    let calls = [];
    try { calls = fs.readFileSync(r.log, "utf8").trim().split("\n"); } catch {}
    const on = (m) => calls.find((c) => c.startsWith(`worker ${m} |`)) ?? "";
    return { status: run.status, out: run.stdout + run.stderr, calls, on };
}

const refsOn = (r, remote) => git("-C", r.repo, "ls-remote", remote, "refs/checks/*").stdout.trim();

const sends = (c) => c.calls.filter((l) => l.startsWith("send "));

test("a full pass is recorded on origin and sent to the Linux and Windows clones, never to github", () => {
    const r = repo();
    try {
        const github = path.join(r.dir, "github.git");
        git("init", "-q", "--bare", github);
        git("-C", r.repo, "remote", "add", "github", github);
        const sha = git("-C", r.repo, "rev-parse", "HEAD").stdout.trim();
        const c = check(r, { CHECK_FULL: "1" });
        assert.equal(c.status, 0, c.out);
        const tree = r.tree();
        assert.match(c.out, new RegExp(`^full check recorded: refs/checks/full/${tree}$`, "m"));
        assert.match(refsOn(r, "origin"), new RegExp(`\trefs/checks/full/${tree}$`));
        assert.deepEqual(sends(c), [`send linux ${sha} refs/checks/full/${tree}`, `send windows ${sha} refs/checks/full/${tree} --windows`]);
        for (const m of ["linux", "windows"]) assert.match(c.out, new RegExp(`^full check recorded on ${m}: refs/checks/full/${tree}$`, "m"));
        assert.equal(refsOn(r, "github"), "", "nothing reaches github");
        assert.doesNotMatch(c.out, /github/);
        // A second pass finds origin's there and sends again (a clone may have been recloned).
        const again = check(r, { CHECK_FULL: "1" });
        assert.equal(again.status, 0, again.out);
        assert.match(again.out, /^full check recorded: refs\/checks\/full\/\w+ \(already there\)$/m);
        assert.equal(sends(again).length, 2);
    } finally {
        r.remove();
    }
});

test("a pass on the Linux VM lane still records the full check in the Linux worker's clone", () => {
    const r = repo();
    try {
        const c = check(r, { CHECK_FULL: "1", DOWN: "linux" });
        assert.equal(c.status, 0, c.out);
        assert.match(c.on("linux-vm"), /cargo test/);
        assert.match(sends(c)[0], /^send linux /);
    } finally {
        r.remove();
    }
});

test("a failed send warns and the pass still stands", () => {
    const r = repo();
    try {
        const c = check(r, { CHECK_FULL: "1", FAIL_SEND: "windows" });
        assert.equal(c.status, 0, c.out);
        const tree = r.tree();
        assert.match(c.out, new RegExp(`^full check recorded: refs/checks/full/${tree}$`, "m"));
        assert.match(c.out, new RegExp(`^full check recorded on linux: refs/checks/full/${tree}$`, "m"));
        assert.match(c.out, /^warning: couldn't record the full check on windows; its installs of this commit will ask for one$/m);
        assert.match(refsOn(r, "origin"), new RegExp(`\trefs/checks/full/${tree}$`));
    } finally {
        r.remove();
    }
});

test("with no github remote, nothing is said about github", () => {
    const r = repo();
    try {
        const c = check(r, { CHECK_FULL: "1" });
        assert.equal(c.status, 0, c.out);
        assert.doesNotMatch(c.out, /github: refs|on github/);
        assert.match(refsOn(r, "origin"), /\trefs\/checks\/full\//);
    } finally {
        r.remove();
    }
});

test("a pass that is not full records nothing and sends no record", () => {
    const r = repo();
    try {
        const github = path.join(r.dir, "github.git");
        git("init", "-q", "--bare", github);
        git("-C", r.repo, "remote", "add", "github", github);
        const c = check(r, { CHECK_TIER: "gui" });
        assert.equal(c.status, 0, c.out);
        assert.equal(refsOn(r, "github"), "");
        assert.deepEqual(sends(c), []);
    } finally {
        r.remove();
    }
});
