// scripts/test.sh names every failing Node test: a failed run prints each `not ok` block (the test's name and its
// diagnostic) before the last 40 lines, which alone can hide the name behind a long diagnostic (#241 lost an hour to
// it). Run here on a throwaway repository with a stand-in cargo and one failing test among many passing ones.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const scripts = fileURLToPath(new URL("../../scripts/", import.meta.url));

test("a failed Node run prints the failing test's name and diagnostic", () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-test-sh-test-"));
    try {
        const write = (file, text, mode = 0o644) => { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, text, { mode }); };
        write(path.join(dir, "scripts/test.sh"), fs.readFileSync(path.join(scripts, "test.sh")), 0o755);
        write(path.join(dir, "bin/cargo"), "#!/bin/sh\necho 'test result: ok.'\n", 0o755);
        const many = (n, prefix) => Array.from({ length: n }, (_, i) => `test("${prefix} ${i}", () => {});`).join("\n");
        const long = Array.from({ length: 60 }, (_, i) => `detail line ${i}`).join("\\n");
        write(path.join(dir, "tests/extension/many.test.js"), `const { test } = require("node:test");
${many(30, "passes before")}
test("the buried failing test", () => { throw new Error("BURIED-CAUSE\\n${long}"); });
${many(30, "passes after")}
`);
        write(path.join(dir, "tests/guard/ok.test.mjs"), `import { test } from "node:test";\ntest("guard ok", () => {});\n`);
        write(path.join(dir, "tests/release/ok.test.mjs"), `import { test } from "node:test";\ntest("release ok", () => {});\n`);
        const env = { ...process.env, PATH: `${path.join(dir, "bin")}:${process.env.PATH}` };
        delete env.NODE_TEST_CONTEXT;   // the inner run reports on its own, not to this one
        const r = spawnSync("sh", [path.join(dir, "scripts/test.sh")], { env, encoding: "utf8" });
        assert.equal(r.status, 1, r.stdout + r.stderr);
        assert.match(r.stderr, /not ok \d+ - the buried failing test/, r.stderr);
        assert.match(r.stderr, /BURIED-CAUSE/, r.stderr);
        assert.doesNotMatch(r.stderr, /not ok \d+ - passes/, r.stderr);
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
});
