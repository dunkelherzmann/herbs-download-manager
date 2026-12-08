// scripts/check.sh runs in tiers (trial T6, 2026-12-07): pr (the default) runs only security here and leaves the Mac,
// Linux and Windows to GitHub Actions (trials T24 and T27, 2026-12-08); gui runs only the app's window and picture tests there, once per merge batch; full
// (CHECK_FULL=1) runs everything and records a pass on origin as refs/checks/full/<tree>, which installs and releases
// need (scripts/full-check-gate.sh). Run here on a throwaway repository with stand-ins for slot.py, the worker runs,
// the Mac build, gitleaks and cargo.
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
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-tiers-test-"));
    const r = { dir, repo: path.join(dir, "repo"), origin: path.join(dir, "origin.git"), home: path.join(dir, "home"),
        bin: path.join(dir, "bin"), log: path.join(dir, "log") };
    for (const name of ["check.sh", "keep-failed-log.sh", "full-check-gate.sh"]) {
        write(path.join(r.repo, "scripts", name), fs.readFileSync(path.join(scripts, name)));
    }
    write(path.join(r.repo, "scripts/check-worker.sh"), worker);
    write(path.join(r.repo, "scripts/test.sh"), logged("mac test"));
    write(path.join(r.repo, "app/scripts/build-mac.sh"), logged("mac build"));
    write(path.join(r.repo, "app/tests/about.rs"), "use egui_kittest::Harness;\n", 0o644);
    write(path.join(r.repo, "app/tests/logic.rs"), "#[test] fn t() {}\n", 0o644);
    write(path.join(r.repo, "app/tests/common/mod.rs"), "use egui_kittest::Harness;\n", 0o644);
    write(path.join(r.repo, ".gitignore"), ".build/\n");
    write(path.join(r.bin, "gitleaks"), logged("gitleaks"));
    write(path.join(r.bin, "cargo"), ok);
    write(path.join(r.home, ".agents/library/herberts-preferences/scripts/slot.py"), slot);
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

function check(r, env = {}) {
    try { fs.rmSync(r.log); } catch {}
    const run = spawnSync("sh", [path.join(r.repo, "scripts/check.sh")], { encoding: "utf8", env: { ...r.env, ...env } });
    let calls = [];
    try { calls = fs.readFileSync(r.log, "utf8").trim().split("\n"); } catch {}
    const on = (m) => calls.find((c) => c.startsWith(`worker ${m} |`)) ?? "";
    return { status: run.status, out: run.stdout + run.stderr, calls, on };
}

test("pr tier (the default): security only; the Mac, Linux and Windows are left to GitHub Actions (trials T24, T27)", () => {
    const r = repo();
    try {
        const c = check(r);
        assert.equal(c.status, 0, c.out);
        assert.match(c.out, /^tier: pr \(/);
        for (const m of ["mac", "linux", "windows"]) {
            assert.match(c.out, new RegExp(`^${m}: skipped \\(pr tier: GitHub Actions' build\\.yml checks it\\)$`, "m"), m);
        }
        assert.deepEqual(c.calls, ["gitleaks"], "no build, test, slot or worker run");
        assert.match(c.out, /^security: passed/m);
        assert.equal(r.refs(), "", "a pr pass records no full check");
    } finally {
        r.remove();
    }
});

// What the pr tier leaves to GitHub Actions must be there: the macos job runs what check.sh runs on the Mac, and
// pr-land.sh needs it passed (.github/required-checks), as it does the Linux and Windows jobs.
test("the macos job runs check.sh's Mac commands, and the required checks name it", () => {
    const file = (f) => fs.readFileSync(path.join(scripts, "..", f), "utf8");
    const mac = file("scripts/check.sh").match(/in_slot mac \d+ sh -c '([^']+)'/)[1].split(" && ").map((c) => c.replace(" 2>&1", ""));
    assert.ok(mac.includes("cargo clippy --workspace --all-targets"), mac.join(", "));
    const job = file(".github/workflows/build.yml").match(/\n  macos:\n([\s\S]*?)\n  [a-z]+:\n/)[1];
    const runs = [...job.matchAll(/^      - run: (.*)$/gm)].map((m) => m[1]);
    assert.deepEqual(runs.filter((c) => mac.includes(c)), mac);
    const required = file(".github/required-checks").split("\n").filter((l) => l && !l.startsWith("#"));
    assert.deepEqual(required, ["macos", "rust (ubuntu-*)", "rust (windows-*)"]);
});

test("gui tier: only the window and picture tests on Linux and Windows; the Mac and security are skipped", () => {
    const r = repo();
    try {
        const c = check(r, { CHECK_TIER: "gui" });
        assert.equal(c.status, 0, c.out);
        assert.match(c.out, /^tier: gui /);
        // Windows runs the window tests one at a time (several wgpu harnesses at once crashed or hung a test binary there).
        assert.match(c.on("linux"), /&& cargo test -p hdm-app --test about 2>&1"?$/);
        assert.match(c.on("windows"), /&& cargo test -p hdm-app --test about -- --test-threads 1 2>&1"?$/);
        for (const m of ["linux", "windows"]) {
            assert.doesNotMatch(c.on(m), /clippy|--test logic|--workspace --exclude/, m);
        }
        assert.match(c.out, /^mac: skipped \(gui tier\)$/m);
        assert.match(c.out, /^security: skipped \(gui tier\)$/m);
        assert.deepEqual(c.calls.filter((x) => !x.startsWith("worker")).sort(), ["slot linux|linux-vm", "slot windows"]);
        assert.equal(r.refs(), "");
    } finally {
        r.remove();
    }
});

test("full tier: every test everywhere, the Mac even for a docs-only change, and the pass is recorded by tree", () => {
    const r = repo(["docs/a.md"]);
    try {
        const c = check(r, { CHECK_FULL: "1" });
        assert.equal(c.status, 0, c.out);
        assert.match(c.out, /^tier: full /);
        assert.match(c.on("linux"), /&& cargo test --workspace 2>&1 && cargo clippy --workspace --all-targets 2>&1"?$/);
        // Windows: everything but the window tests in parallel, then those one at a time, then clippy.
        assert.match(c.on("windows"), new RegExp("&& cargo test --workspace --exclude hdm-app 2>&1"
            + " && cargo test -p hdm-app --lib --bins --test logic 2>&1 && cargo test -p hdm-app --doc 2>&1"
            + " && cargo test -p hdm-app --test about -- --test-threads 1 2>&1"
            + " && cargo clippy --workspace --all-targets 2>&1\"?$"));
        assert.match(c.out, /^mac: passed/m);
        const tree = r.tree();
        assert.match(c.out, new RegExp(`^full check recorded: refs/checks/full/${tree}$`, "m"));
        assert.match(r.refs(), new RegExp(`\trefs/checks/full/${tree}$`));
    } finally {
        r.remove();
    }
});

for (const [what, env] of [["a machine failing", { FAIL_WORKER: "windows" }], ["a machine down", { DOWN: "windows" }]]) {
    test(`full tier with ${what}: no full check is recorded`, () => {
        const r = repo();
        try {
            const c = check(r, { CHECK_TIER: "full", ...env });
            assert.doesNotMatch(c.out, /full check recorded/);
            assert.equal(r.refs(), "");
        } finally {
            r.remove();
        }
    });
}

test("full tier with uncommitted tracked changes: refused before anything runs, nothing recorded", () => {
    const r = repo();
    try {
        write(path.join(r.repo, "app/tests/logic.rs"), "changed\n", 0o644);
        const c = check(r, { CHECK_FULL: "1" });
        assert.equal(c.status, 2, c.out);
        assert.match(c.out, /uncommitted changes/);
        assert.deepEqual(c.calls, []);
        assert.equal(r.refs(), "");
    } finally {
        r.remove();
    }
});

test("full tier, the tree already recorded through another commit: said so, no warning", () => {
    const r = repo();
    try {
        assert.equal(check(r, { CHECK_FULL: "1" }).status, 0);
        git("-C", r.repo, "commit", "-q", "--allow-empty", "-m", "same tree");
        git("-C", r.repo, "push", "-q", "origin", "feat/x");
        const c = check(r, { CHECK_FULL: "1" });
        assert.equal(c.status, 0, c.out);
        assert.match(c.out, /^full check recorded: refs\/checks\/full\/\w+ \(already there\)$/m);
        assert.doesNotMatch(c.out, /warning/);
    } finally {
        r.remove();
    }
});

test("full tier, a commit made in the checkout during the run: nothing recorded, and it says why", () => {
    const r = repo();
    try {
        write(path.join(r.repo, "app/scripts/build-mac.sh"),
            '#!/bin/sh\nmkdir -p app/src && echo moved >>app/src/new.rs && git add app/src/new.rs && git -c user.name=t -c user.email=t@t commit -qm meanwhile\n');
        git("-C", r.repo, "commit", "-qam", "a build that commits");
        git("-C", r.repo, "push", "-q", "origin", "feat/x");
        const c = check(r, { CHECK_FULL: "1" });
        assert.equal(c.status, 0, c.out);
        assert.match(c.out, /checkout changed during the run/);
        assert.equal(r.refs(), "");
    } finally {
        r.remove();
    }
});

test("an unknown tier stops before anything runs", () => {
    const r = repo();
    try {
        const c = check(r, { CHECK_TIER: "fast" });
        assert.equal(c.status, 2, c.out);
        assert.match(c.out, /CHECK_TIER is pr, gui or full, not "fast"/);
        assert.deepEqual(c.calls, []);
    } finally {
        r.remove();
    }
});

// scripts/full-check-gate.sh, which installs and releases run first.
function gate(r, args = [], env = {}) {
    const g = spawnSync("sh", [path.join(r.repo, "scripts/full-check-gate.sh"), ...args], { encoding: "utf8", env: { ...r.env, ...env } });
    return { status: g.status, out: g.stdout + g.stderr };
}
function commit(r, file) {
    write(path.join(r.repo, file), `${file} ${Math.random()}\n`, 0o644);
    git("-C", r.repo, "add", ".");
    git("-C", r.repo, "commit", "-qm", file);
}

test("the gate: no full check fails; the exact tree passes; docs-only drift passes; code drift fails", () => {
    const r = repo();
    try {
        assert.equal(gate(r).status, 1);
        assert.match(gate(r).out, /no full check of .*CHECK_FULL=1 scripts\/check\.sh/);
        assert.equal(check(r, { CHECK_FULL: "1" }).status, 0);
        let g = gate(r);
        assert.equal(g.status, 0, g.out);
        assert.match(g.out, /full check passed at \w{9}$/m);
        for (const f of ["docs/b.md", "README.md", "bugs.d/x.md", "enhancements.d/x.md", "design/w.svg"]) commit(r, f);
        g = gate(r);
        assert.equal(g.status, 0, g.out);
        assert.match(g.out, /only docs changed since/);
        commit(r, "app/src/c.rs");
        g = gate(r);
        assert.equal(g.status, 1, g.out);
        assert.match(g.out, /older than code changed since \(app\/src\/c\.rs\)/);
    } finally {
        r.remove();
    }
});

test("the gate: THIRD-PARTY-NOTICES.md ships in the app, so it counts as code", () => {
    const r = repo();
    try {
        check(r, { CHECK_FULL: "1" });
        commit(r, "THIRD-PARTY-NOTICES.md");
        const g = gate(r);
        assert.equal(g.status, 1, g.out);
        assert.match(g.out, /THIRD-PARTY-NOTICES\.md/);
    } finally {
        r.remove();
    }
});

test("the gate: uncommitted changes fail an install, --rev judges the commit alone, and the override says why", () => {
    const r = repo();
    try {
        check(r, { CHECK_FULL: "1" });
        write(path.join(r.repo, "app/tests/logic.rs"), "changed\n", 0o644);
        let g = gate(r);
        assert.equal(g.status, 1, g.out);
        assert.match(g.out, /uncommitted changes/);
        g = gate(r, ["--rev", "HEAD"]);
        assert.equal(g.status, 0, g.out);
        g = gate(r, [], { HDM_INSTALL_UNCHECKED: "trial build for Herbert" });
        assert.equal(g.status, 0, g.out);
        assert.match(g.out, /without a full check: trial build for Herbert/);
    } finally {
        r.remove();
    }
});
