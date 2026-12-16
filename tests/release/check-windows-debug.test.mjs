// Windows check builds with full debug info committed 40 GB across their 24 jobs and thrashed the machine
// (bugs.md, 2026-12-06): scripts/check.sh's Windows run asks for line tables only, before it runs cargo.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";

const checkSh = fs.readFileSync(new URL("../../scripts/check.sh", import.meta.url), "utf8");

test("the Windows check builds tests and clippy with line tables only", () => {
    const runs = checkSh.split("\n").filter((l) => l.includes("CARGO_TARGET_DIR=%USERPROFILE%"));
    assert.equal(runs.length, 1);
    // cmd's `set` keeps for the rest of the command, clippy's run included; no space before && or it joins the value.
    assert.match(runs[0], /set CARGO_PROFILE_DEV_DEBUG=line-tables-only&& .*\$WINDOWS_RUN"/);
});

test("the Linux check does the same: one run's build folder reached 42 GB (bugs.md, 2026-12-08)", () => {
    const runs = checkSh.split("\n").filter((l) => l.includes("CARGO_TARGET_DIR=\\$HOME"));
    assert.equal(runs.length, 1);
    // Exported, so it holds for every command of $CARGO_RUN.
    assert.match(runs[0], /export .*CARGO_PROFILE_DEV_DEBUG=line-tables-only .*&& \$CARGO_RUN"/);
});
