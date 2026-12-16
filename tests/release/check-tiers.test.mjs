// scripts/check.sh runs in tiers (trial T6, 2026-12-07): change (the default since 2026-12-12) runs security and, on
// the Mac, the tests of what the diff touches; Linux and Windows wait for the
// nightly full check; gui runs only the app's window and picture tests there; full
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
m=$1 clean=$3; shift 3; printf 'worker-args %s | %s || %s\\n' "$m" "$clean" "$*" >>"$LOG"
[ "$m" = "$FAIL_WORKER" ] && { echo "error: failed"; exit 1; }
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
// DEPS: path dependencies between the members, { "app": { "hd-core": "../core" } }, under [dependencies] (or a
// "dev:" key, under [dev-dependencies]).
function repo(changed = ["core/src/a.rs"], deps = {}) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-check-tiers-test-"));
    const r = { dir, repo: path.join(dir, "repo"), origin: path.join(dir, "origin.git"), home: path.join(dir, "home"),
        bin: path.join(dir, "bin"), log: path.join(dir, "log") };
    for (const name of ["check.sh", "keep-failed-log.sh", "full-check-gate.sh"]) {
        write(path.join(r.repo, "scripts", name), fs.readFileSync(path.join(scripts, name)));
    }
    write(path.join(r.repo, "scripts/check-worker.sh"), worker);
    write(path.join(r.repo, "scripts/test.sh"), logged("mac test"));
    write(path.join(r.repo, "macos/scripts/build-mac.sh"), logged("mac build"));
    // A full pass's record goes to each worker's clone (scripts/send-commit.sh): its stand-in logs where it was sent.
    write(path.join(r.repo, "scripts/send-commit.sh"), `#!/bin/sh\necho "send $*" >>"$LOG"\nexit 0\n`);
    write(path.join(r.repo, "app/tests/about.rs"), "use egui_kittest::Harness;\n", 0o644);
    write(path.join(r.repo, "app/tests/logic.rs"), "#[test] fn t() {}\n", 0o644);
    write(path.join(r.repo, "app/tests/common/mod.rs"), "use egui_kittest::Harness;\n", 0o644);
    write(path.join(r.repo, ".gitignore"), ".build/\n");
    // Clippy's ratchet (scripts/clippy-baseline.py) runs clippy itself: its stand-in logs what it was asked to lint.
    write(path.join(r.repo, "scripts/clippy-baseline.py"), 'import os, sys\nopen(os.environ["LOG"], "a").write("clippy-baseline %s\\n" % " ".join(sys.argv[1:]))\n');
    write(path.join(r.bin, "gitleaks"), logged("gitleaks"));
    write(path.join(r.bin, "cargo"), `#!/bin/sh\n[ "$1" = audit ] || echo "cargo $*" >>"$LOG"\nexit 0\n`);
    write(path.join(r.bin, "node"), `#!/bin/sh\necho "node $*" >>"$LOG"\nexit 0\n`);
    write(path.join(r.repo, "Cargo.toml"), '[workspace]\nresolver = "3"\nmembers = ["core", "ffi", "app", "tools/hd-mock"]\n', 0o644);
    for (const [dir, name] of [["core", "hd-core"], ["ffi", "hd-ffi"], ["app", "hdm-app"], ["tools/hd-mock", "hd-mock"]]) {
        const d = deps[dir] ?? {};
        const lines = (dev) => Object.entries(d).filter(([k]) => k.startsWith("dev:") === dev)
            .map(([k, v]) => `${k.replace("dev:", "")} = { path = "${v}" }\n`).join("");
        write(path.join(r.repo, dir, "Cargo.toml"), `[package]\nname = "${name}"\n\n[dependencies]\nname = "not-this"\n${lines(false)}`
            + `\n[dev-dependencies]\n${lines(true)}`, 0o644);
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
    const all = calls;
    const sent = (m) => all.find((c) => c.startsWith(`worker-args ${m} |`)) ?? "";
    calls = calls.filter((c) => !c.startsWith("worker-args ") && !c.startsWith("send "));
    return { status: run.status, out: run.stdout + run.stderr, calls, on, args: sent };
}

// The change tier (the default): per landing, the Mac tests only what the diff touches; Linux and Windows wait for the nightly full check.
const macRun = (c) => c.calls.filter((l) => /^(cargo|node|clippy-baseline) /.test(l));
test("change tier (the default), core changed: the Mac tests and lints hd-core alone; Linux and Windows are the nightly's", () => {
    const r = repo(["core/src/a.rs", "core/src/b.rs", "docs/a.md"]);
    try {
        const c = check(r);
        assert.equal(c.status, 0, c.out);
        assert.match(c.out, /^tier: change \(/);
        for (const m of ["linux", "windows"]) {
            assert.match(c.out, new RegExp(`^${m}: skipped \\(change tier: nightly\\.sh's full check runs it\\)$`, "m"), m);
        }
        assert.ok(c.calls.includes("slot mac"), c.calls.join("\n"));
        assert.deepEqual(macRun(c), ["cargo test -p hd-core", "clippy-baseline -p hd-core --all-targets"]);
        assert.match(c.out, /^mac: passed/m);
        assert.match(c.out, /^the Mac's run took \d+ s, after \d+ s waiting for its slot$/m);
        assert.equal(c.on("linux") + c.on("windows"), "", "no worker run");
        assert.equal(r.refs(), "", "a change pass records no full check");
    } finally {
        r.remove();
    }
});

// HDM's own path dependencies: the app and ffi use hd-core, and hd-core and the app test against hd-mock.
const hdmDeps = { "app": { "hd-core": "../core", "dev:hd-mock": "../tools/hd-mock" }, "ffi": { "hd-core": "../core" },
    "core": { "dev:hd-mock": "../tools/hd-mock" } };
// A changed crate's dependents run too: X1's texts in core/languages/ broke hdm-app's pictures while the change tier
// ran hd-core alone, and land.sh has no GitHub run to catch it (2026-12-13). Through a dev-dependency only that
// crate's own tests join, not its dependents (hd-mock: hd-core and the app, never hd-ffi).
for (const [changed, want] of [
    [["core/languages/extension-pages.es.json"], " -p hd-core -p hd-ffi -p hdm-app"],
    [["tools/hd-mock/src/m.rs"], " -p hd-mock -p hd-core -p hdm-app"],
    [["app/src/a.rs"], " -p hdm-app"],
    [["ffi/src/f.rs", "core/src/a.rs"], " -p hd-core -p hd-ffi -p hdm-app"],
]) {
    test(`change tier runs ${changed.join(", ")}'s dependents too`, () => {
        const r = repo(changed, hdmDeps);
        try {
            const c = check(r);
            assert.equal(c.status, 0, c.out);
            assert.deepEqual(macRun(c), [`cargo test${want}`, `clippy-baseline${want} --all-targets`]);
        } finally {
            r.remove();
        }
    });
}

// A crate reached first through a dev-dependency (hd-ffi from hd-core) and then through a plain one (from hd-mock)
// still brings its own dependents (hdm-app): the walk once stopped at the first visit (Reviewer, #481).
test("change tier: a dependent reached by a dev edge and then a plain one still brings its dependents", () => {
    const r = repo(["core/src/a.rs", "tools/hd-mock/src/m.rs"],
        { "ffi": { "dev:hd-core": "../core", "hd-mock": "../tools/hd-mock" }, "app": { "hd-ffi": "../ffi" } });
    try {
        const c = check(r);
        assert.equal(c.status, 0, c.out);
        const want = " -p hd-core -p hd-mock -p hd-ffi -p hdm-app";
        assert.deepEqual(macRun(c), [`cargo test${want}`, `clippy-baseline${want} --all-targets`]);
    } finally {
        r.remove();
    }
});

// WANT: what the stand-ins see, crates in git's path order and the shell's globs expanded (tests/guard has none here).
for (const [changed, want] of [
    [["app/src/a.rs", "tools/hd-mock/src/m.rs", "ffi/src/f.rs"], ["cargo test -p hdm-app -p hd-ffi -p hd-mock", "clippy-baseline -p hdm-app -p hd-ffi -p hd-mock --all-targets"]],
    [["core/src/a.rs", "Cargo.lock"], ["cargo test --workspace", "clippy-baseline --workspace --all-targets"]],
    [["vendor/egui/src/a.rs"], ["cargo test --workspace", "clippy-baseline --workspace --all-targets"]],
    [["tests/features.scenario"], ["cargo test --workspace", "clippy-baseline --workspace --all-targets"]],
    [["scripts/x.sh", "tests/release/y.test.mjs"], ["node --test tests/guard/*.test.mjs tests/release/y.test.mjs"]],
    [["tests/extension/a.test.js", "core/src/a.rs"], ["cargo test -p hd-core", "clippy-baseline -p hd-core --all-targets", "node --test tests/extension/a.test.js"]],
]) {
    test(`change tier runs what ${changed.join(", ")} touch`, () => {
        const r = repo(changed);
        try {
            const c = check(r);
            assert.equal(c.status, 0, c.out);
            assert.deepEqual(macRun(c), want);
        } finally {
            r.remove();
        }
    });
}

test("change tier, docs and trackers only: nothing runs on the Mac", () => {
    const r = repo(["docs/a.md", "bugs.d/fix-x.md", "README.md", "android/app/src/main/A.kt"]);
    try {
        const c = check(r, {}, ["--tier", "change"]);
        assert.equal(c.status, 0, c.out);
        assert.match(c.out, /^mac: skipped \(docs only: no crate, script or extension changed\)$/m);
        assert.deepEqual(c.calls, ["gitleaks"], "no slot, build or test");
    } finally {
        r.remove();
    }
});

test("change tier: a failing Mac run fails the check", () => {
    const r = repo();
    try {
        write(path.join(r.bin, "cargo"), `#!/bin/sh\necho "cargo $*" >>"$LOG"\n[ "$1" = audit ] && exit 0\necho "error: it broke"\nexit 101\n`);
        const c = check(r);
        assert.equal(c.status, 1, c.out);
        assert.match(c.out, /^mac: FAILED/m);
    } finally {
        r.remove();
    }
});

test("change tier refuses a Linux or Windows check, which it doesn't run", () => {
    const r = repo();
    try {
        for (const args of [["--only", "linux"], ["--linux-lane", "linux"], ["--only", "windows"]]) {
            const c = check(r, {}, args);
            assert.equal(c.status, 2, c.out);
            assert.match(c.out, /the change tier runs no Linux or Windows check/);
        }
        assert.equal(check(r, {}, ["--only", "mac"]).status, 1, "mac alone runs; security has no earlier pass");
    } finally {
        r.remove();
    }
});

test("--tier picks the tier like CHECK_TIER, and a detached checkout at origin/BRANCH is checked when BRANCH is named", () => {
    const r = repo();
    try {
        assert.match(check(r, {}, ["--tier=gui"]).out, /^tier: gui \(/);
        git("-C", r.repo, "checkout", "-q", "--detach", "origin/feat/x");
        const c = check(r, {}, ["--tier", "change", "feat/x"]);
        assert.equal(c.status, 0, c.out);
        assert.match(c.out, /^mac: passed/m);
        assert.equal(check(r).status, 2, "detached with no branch named still stops");
    } finally {
        r.remove();
    }
});

// A release is built and tested again on GitHub's clean runners: the macos job runs what check.sh's full tier runs on the
// Mac. A change never starts a run there (dunkelherzmann, 2026-12-12: local trunk, GitHub builds only for a release).
test("build.yml's macos job runs check.sh's Mac commands, and only a release or a hand starts it", () => {
    const file = (f) => fs.readFileSync(path.join(scripts, "..", f), "utf8");
    const mac = file("scripts/check.sh").match(/in_slot mac \d+ sh -c '([^']+)'/)[1].split(" && ").map((c) => c.replace(" 2>&1", ""));
    assert.ok(mac.includes("python3 scripts/clippy-baseline.py --workspace --all-targets"), mac.join(", "));
    const job = file(".github/workflows/build.yml").match(/\n  macos:\n([\s\S]*?)\n  [a-z]+:\n/)[1];
    const runs = [...job.matchAll(/^      - run: (.*)$/gm)].map((m) => m[1]);
    assert.deepEqual(runs.filter((c) => mac.includes(c)), mac);
    const on = file(".github/workflows/build.yml").match(/^on:\n((?:  .*\n)+)/m)[1];
    assert.equal(on, "  release:\n    types: [published]\n  workflow_dispatch:\n");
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
        assert.match(c.on("linux"), /&& cargo test --workspace 2>&1 && python3 scripts\/clippy-baseline\.py --workspace --all-targets 2>&1"?$/);
        // Windows: everything but the window tests in parallel, then those one at a time, then clippy.
        assert.match(c.on("windows"), new RegExp("&& cargo test --workspace --exclude hdm-app 2>&1"
            + " && cargo test -p hdm-app --lib --bins --test logic 2>&1 && cargo test -p hdm-app --doc 2>&1"
            + " && cargo test -p hdm-app --test about -- --test-threads 1 2>&1"
            + " && python scripts/clippy-baseline\\.py --workspace --all-targets 2>&1\"?$"));
        assert.match(c.out, /^mac: passed/m);
        const tree = r.tree();
        assert.match(c.out, new RegExp(`^full check recorded: refs/checks/full/${tree}$`, "m"));
        assert.match(r.refs(), new RegExp(`\trefs/checks/full/${tree}$`));
    } finally {
        r.remove();
    }
});

// The workers' origin is GitHub, which lags the Mac's local trunk and gets nothing until a release (dunkelherzmann, 2026-12-13):
// nightly's `check.sh main` had tested GitHub's older main there. Each worker run gets the commit under test from the
// Mac over the local network (check-worker.sh --send, scripts/send-commit.sh) as refs/checks/run/<commit>-<pid>, checks
// out that commit, and deletes the ref when it ends; nothing is pushed to GitHub, nor fetched from it.
test("the workers get the commit under test from the Mac, never from GitHub", () => {
    const r = repo(["core/src/a.rs"]);
    const gh = path.join(r.dir, "github.git");
    try {
        git("init", "-q", "--bare", gh);
        git("-C", r.repo, "remote", "add", "github", gh);
        const sha = git("-C", r.repo, "rev-parse", "HEAD").stdout.trim();
        const c = check(r, { CHECK_FULL: "1" });
        assert.equal(c.status, 0, c.out);
        for (const m of ["linux", "windows"]) {
            assert.doesNotMatch(c.on(m), /git fetch/, m);
            assert.match(c.on(m), new RegExp(`git worktree add -q --detach \\S+hdm-check-feat-x ${sha} && `), m);
            const ref = c.args(m).match(new RegExp(`--send ${sha} (refs/checks/run/${sha}-\\d+)( |$)`));
            assert.ok(ref, `${m} is sent the commit: ${c.args(m)}`);
            assert.match(c.args(m), new RegExp(`git update-ref -d ${ref[1]}`), `${m}'s clean step deletes the run ref`);
        }
        assert.match(c.args("windows"), / --windows$/);
        assert.doesNotMatch(c.args("linux"), /--windows/);
        assert.equal(git("-C", r.repo, "ls-remote", gh).stdout, "", "nothing reaches github");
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
        write(path.join(r.repo, "macos/scripts/build-mac.sh"),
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
        // pr ran security alone and left the tests to GitHub's run of each pull request; there is none any more, so a
        // pass of it would have let land.sh land untested code.
        for (const tier of ["fast", "pr"]) {
            const c = check(r, { CHECK_TIER: tier });
            assert.equal(c.status, 2, c.out);
            assert.match(c.out, new RegExp(`the tier is change, gui or full, not "${tier}"`));
            assert.deepEqual(c.calls, []);
        }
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
        g = gate(r, [], { HDM_INSTALL_UNCHECKED: "trial build for dunkelherzmann" });
        assert.equal(g.status, 0, g.out);
        assert.match(g.out, /without a full check: trial build for dunkelherzmann/);
    } finally {
        r.remove();
    }
});
