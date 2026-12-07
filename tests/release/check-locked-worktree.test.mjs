// A check stopped while `git worktree add` was running left its worker entry "missing but locked" (lock reason
// "initializing"): `git worktree prune` keeps locked entries, so the next check's add failed at once on Windows
// (2026-12-07). check.sh now unlocks its folder's entry before pruning, on both workers.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const checkSh = fs.readFileSync(fileURLToPath(new URL("../../scripts/check.sh", import.meta.url)), "utf8");
const skip = process.platform === "win32" && "check.sh runs on the Mac";

const git = (cwd, ...args) => {
  const r = spawnSync("git", args, { cwd, encoding: "utf8" });
  assert.equal(r.status, 0, `git ${args.join(" ")}: ${r.stderr}`);
  return r.stdout;
};

test("the Linux setup adds a worktree over an entry a stopped run left locked", { skip }, () => {
  // The setup's own words, from removing the old folder to adding the new one.
  const m = checkSh.match(/rm -rf \/tmp\/\$DIR \\\n\s*(&& .*?git worktree add -q --detach \/tmp\/\$DIR FETCH_HEAD)/s);
  assert.ok(m, "check.sh's Linux setup removes /tmp/$DIR and adds it again as a worktree");
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-locked-"));
  try {
    const repo = path.join(tmp, "repo");
    const dir = path.join(tmp, "hdm-check-branch");
    fs.mkdirSync(repo);
    git(repo, "init", "-q", "-b", "main");
    git(repo, "-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-q", "--allow-empty", "-m", "c");
    git(repo, "worktree", "add", "-q", "--detach", dir, "HEAD");
    git(repo, "worktree", "lock", "--reason", "initializing", dir);
    fs.rmSync(dir, { recursive: true, force: true });
    const setup = "true " + m[1].replaceAll("/tmp/$DIR", dir).replace("FETCH_HEAD", "HEAD");
    const r = spawnSync("sh", ["-c", setup], { cwd: repo, encoding: "utf8" });
    assert.equal(r.status, 0, r.stderr);
    assert.ok(fs.existsSync(path.join(dir, ".git")), "the worktree is there again");
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("the Windows setup unlocks its folder's entry before pruning", { skip }, () => {
  const line = checkSh.split("\n").find((l) => l.includes("rmdir /s /q %TEMP%\\\\$DIR)") && l.includes("git worktree prune"));
  assert.ok(line, "check.sh's Windows setup removes the folder and prunes");
  const unlock = line.indexOf("git worktree unlock %TEMP%\\\\$DIR");
  assert.ok(unlock >= 0 && unlock < line.indexOf("git worktree prune"), line);
});
