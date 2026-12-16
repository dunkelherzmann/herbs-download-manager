// scripts/clippy-baseline.py, clippy's warning ratchet (LibreGet study, item 1): a crate's count of a lint above this
// system's baseline fails, the warnings counted there pass, and a lower count says how to lower the baseline. Run on a
// throwaway copy of the script with a stand-in cargo that prints clippy's JSON messages.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";

const script = fs.readFileSync(new URL("../../scripts/clippy-baseline.py", import.meta.url));

// The stand-in cargo: the workspace's two members, a clippy version, and clippy's messages from $MESSAGES.
const cargo = `#!/bin/sh
case "$1 $2" in
    "metadata "*) printf '%s' '{"packages":[{"id":"path+file:///w/core#hd-core@0.1.0","name":"hd-core"},{"id":"path+file:///w/app#hdm-app@0.1.0","name":"hdm-app"}]}' ;;
    "clippy --version") echo "\${CLIPPY_VERSION:-clippy 0.1.99 (x 2026-10-13)}" ;;
    "clippy --message-format=json") shift 2; echo "$*" >"$ARGS"; cat "$MESSAGES"; exit "\${CLIPPY_EXIT:-0}" ;;
esac
`;

// One clippy message: CRATE's warning (or error) of LINT at LINE, as cargo prints it per target.
const msg = (pkg, lint, line, level = "warning") => JSON.stringify({
    reason: "compiler-message", package_id: pkg,
    message: { level, code: lint ? { code: lint } : null, message: `${lint} here`,
        rendered: `${level}: ${lint} here\n  --> src/a.rs:${line}:1\n`,
        spans: [{ is_primary: true, file_name: "src/a.rs", line_start: line, column_start: 1 }] },
});
const core = "path+file:///w/core#hd-core@0.1.0";
const app = "path+file:///w/app#hdm-app@0.1.0";
const fdk = "path+file:///w/third-party/fdk-aac#0.1.0";

function setup(messages, baseline) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-clippy-baseline-test-"));
    fs.mkdirSync(path.join(dir, "scripts/clippy-baseline"), { recursive: true });
    fs.mkdirSync(path.join(dir, "bin"));
    fs.writeFileSync(path.join(dir, "scripts/clippy-baseline.py"), script);
    fs.writeFileSync(path.join(dir, "bin/cargo"), cargo, { mode: 0o755 });
    fs.writeFileSync(path.join(dir, "bin/rustc"), "#!/bin/sh\necho 'rustc 1.99.1 (x 2026-10-13)'\n", { mode: 0o755 });
    fs.writeFileSync(path.join(dir, "messages"), messages.join("\n") + "\n");
    if (baseline) {
        fs.writeFileSync(path.join(dir, "scripts/clippy-baseline/linux.json"),
            JSON.stringify({ clippy: "clippy 0.1.99 (x 2026-10-13)", warnings: baseline }));
    }
    const run = (args, env = {}) => {
        const r = spawnSync("python3", [path.join(dir, "scripts/clippy-baseline.py"), "--os", "linux", ...args], {
            encoding: "utf8",
            env: { ...process.env, PATH: `${path.join(dir, "bin")}:${process.env.PATH}`, MESSAGES: path.join(dir, "messages"),
                ARGS: path.join(dir, "args"), ...env },
        });
        return { status: r.status, out: r.stdout + r.stderr };
    };
    const base = () => JSON.parse(fs.readFileSync(path.join(dir, "scripts/clippy-baseline/linux.json"), "utf8"));
    return { run, base, file: path.join(dir, "scripts/clippy-baseline/linux.json"), args: () => fs.readFileSync(path.join(dir, "args"), "utf8").trim(),
        remove: () => fs.rmSync(dir, { recursive: true, force: true }) };
}

test("the warnings in the baseline pass; one warning built for two targets counts once", () => {
    const t = setup([msg(core, "clippy::collapsible_if", 1), msg(core, "clippy::collapsible_if", 1), msg(core, "clippy::collapsible_if", 2)],
        { "hd-core": { "clippy::collapsible_if": 2 } });
    try {
        const r = t.run(["--workspace", "--all-targets"]);
        assert.equal(r.status, 0, r.out);
        assert.match(r.out, /^clippy: 2 warnings, baseline 2 \(linux, clippy 0\.1\.99/m);
        assert.equal(t.args(), "--workspace --all-targets");
        assert.equal(r.out.split("collapsible_if here").length - 1, 2, "each warning printed once");
    } finally { t.remove(); }
});

test("a crate's count of a lint above the baseline fails, naming the crate and lint", () => {
    const t = setup([msg(core, "clippy::collapsible_if", 1), msg(app, "clippy::collapsible_if", 1)],
        { "hd-core": { "clippy::collapsible_if": 1 } });
    try {
        const r = t.run(["--workspace", "--all-targets"]);
        assert.equal(r.status, 1, r.out);
        assert.match(r.out, /^clippy: FAILED, more warnings than the baseline$/m);
        assert.match(r.out, /^    hdm-app clippy::collapsible_if: 1, baseline 0$/m);
        assert.doesNotMatch(r.out, /^    hd-core /m);
    } finally { t.remove(); }
});

test("moving a warning to another line changes nothing; a lower count passes and says how to lower the baseline", () => {
    const t = setup([msg(core, "clippy::collapsible_if", 40)], { "hd-core": { "clippy::collapsible_if": 1, "deprecated": 2 } });
    try {
        const r = t.run(["-p", "hd-core", "--all-targets"]);
        assert.equal(r.status, 0, r.out);
        assert.match(r.out, /^clippy: fewer warnings than the baseline; lower it in this PR \(run on linux\): python3 scripts\/clippy-baseline\.py --update -p hd-core --all-targets$/m);
        assert.match(r.out, /^    hd-core deprecated: 0, baseline 2$/m);
    } finally { t.remove(); }
});

test("-p lints only the crates it names: the others' baselines are neither compared nor changed", () => {
    const t = setup([msg(core, "deprecated", 1)], { "hd-core": { "deprecated": 3 }, "hdm-app": { "deprecated": 5 } });
    try {
        const r = t.run(["-p", "hd-core", "--all-targets"]);
        assert.equal(r.status, 0, r.out);
        assert.doesNotMatch(r.out, /hdm-app/);
        const u = t.run(["--update", "-p", "hd-core", "--all-targets"]);
        assert.equal(u.status, 0, u.out);
        assert.deepEqual(t.base().warnings, { "hd-core": { "deprecated": 1 }, "hdm-app": { "deprecated": 5 } });
    } finally { t.remove(); }
});

test("--update writes this system's counts, path dependencies' warnings included, and the clippy version", () => {
    const t = setup([msg(core, "clippy::let_and_return", 1), msg(fdk, "unused_variables", 9), msg(app, null, 3)]);
    try {
        const r = t.run(["--update", "--workspace", "--all-targets"]);
        assert.equal(r.status, 0, r.out);
        assert.deepEqual(t.base(), { clippy: "clippy 0.1.99 (x 2026-10-13)", toolchain: "1.99.1", warnings: {
            "fdk-aac": { unused_variables: 1 }, "hd-core": { "clippy::let_and_return": 1 }, "hdm-app": { "(no lint name)": 1 } } });
        assert.equal(t.run(["--workspace", "--all-targets"]).status, 0);
    } finally { t.remove(); }
});

test("under another clippy version a rise is reported, not failed: a newer clippy brings new lints", () => {
    const t = setup([msg(core, "clippy::new_lint", 1)], {});
    try {
        const r = t.run(["--workspace", "--all-targets"], { CLIPPY_VERSION: "clippy 0.1.100 (y 2026-11-25)" });
        assert.equal(r.status, 0, r.out);
        assert.match(r.out, /^clippy: more warnings than the baseline, not failed: it was counted with clippy 0\.1\.99 .*, this is clippy 0\.1\.100/m);
        assert.match(r.out, /^    hd-core clippy::new_lint: 1, baseline 0$/m);
    } finally { t.remove(); }
});

test("clippy's own failure (a deny-level lint, a build error) fails with its status, the error printed", () => {
    const t = setup([msg(core, "clippy::absurd_extreme_comparisons", 1, "error")], {});
    try {
        const r = t.run(["--workspace", "--all-targets"], { CLIPPY_EXIT: "101" });
        assert.equal(r.status, 101, r.out);
        assert.match(r.out, /^error: clippy::absurd_extreme_comparisons here$/m);
        assert.match(r.out, /^clippy: FAILED \(exit 101\)/m);
    } finally { t.remove(); }
});

test("-p on a crate that depends on another: the other, built without its tests, is checked for rises only", () => {
    // hdm-app depends on hd-core, which clippy then lints as a library alone: hd-core's test-code warnings are missing.
    const t = setup([msg(app, "deprecated", 1), msg(core, "deprecated", 1)],
        { "hd-core": { "deprecated": 1, "clippy::bool_assert_comparison": 2 }, "hdm-app": { "deprecated": 1 } });
    try {
        const r = t.run(["-p", "hdm-app", "--all-targets"]);
        assert.equal(r.status, 0, r.out);
        assert.doesNotMatch(r.out, /fewer warnings/);
        const u = t.run(["--update", "-p", "hdm-app", "--all-targets"]);
        assert.equal(u.status, 0, u.out);
        assert.deepEqual(t.base().warnings["hd-core"], { "deprecated": 1, "clippy::bool_assert_comparison": 2 }, "left alone");
    } finally { t.remove(); }
    const rise = setup([msg(app, "deprecated", 1), msg(core, "clippy::new_one", 1)], { "hdm-app": { "deprecated": 1 } });
    try {
        const r = rise.run(["-p", "hdm-app", "--all-targets"]);
        assert.equal(r.status, 1, r.out);
        assert.match(r.out, /^    hd-core clippy::new_one: 1, baseline 0$/m);
    } finally { rise.remove(); }
});

test("a warning with characters outside cp1252, Windows' encoding for piped output, is printed as UTF-8", () => {
    const m = JSON.parse(msg(core, "deprecated", 1));
    m.message.rendered = "warning: \u2192 \u65e5\u672c\n";
    const t = setup([JSON.stringify(m)], { "hd-core": { "deprecated": 1 } });
    try {
        const r = t.run(["--workspace", "--all-targets"], { PYTHONIOENCODING: "cp1252" });
        assert.equal(r.status, 0, r.out);
        assert.match(r.out, /^warning: \u2192 \u65e5\u672c$/m);
    } finally { t.remove(); }
});

const noBaseline = /^clippy-baseline\.py: scripts\/clippy-baseline\/linux\.json: baseline missing or has no clippy version: run --update$/m;

test("a missing baseline file is named as missing (exit 2), before clippy runs", () => {
    const t = setup([msg(core, "deprecated", 1)]);
    try {
        const r = t.run(["--workspace", "--all-targets"]);
        assert.equal(r.status, 2, r.out);
        assert.match(r.out, noBaseline);
        assert.throws(t.args, "clippy didn't run");
    } finally { t.remove(); }
});

test("a baseline without its clippy version fails (exit 2) instead of passing every rise; --update mends it", () => {
    const t = setup([msg(core, "deprecated", 1)]);
    try {
        fs.writeFileSync(t.file, JSON.stringify({ warnings: {} }));
        const r = t.run(["--workspace", "--all-targets"]);
        assert.equal(r.status, 2, r.out);
        assert.match(r.out, noBaseline);
        assert.equal(t.run(["--update", "--workspace", "--all-targets"]).status, 0);
        assert.equal(t.run(["--workspace", "--all-targets"]).status, 0);
    } finally { t.remove(); }
});
