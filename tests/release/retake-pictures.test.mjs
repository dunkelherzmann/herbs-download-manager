// scripts/retake-pictures.sh sends this checkout's commit to Linux and Windows over the local network
// (scripts/send-commit.sh): their origin is GitHub, which gets nothing until a release, so a fetch there pictured an
// old commit (2026-12-13). Stand-ins for mc-exec, slot.py, cargo and the send; nothing real is reached.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const scripts = path.join(path.dirname(fileURLToPath(import.meta.url)), "../../scripts");

test("a commit no remote has is sent to both workers, pictured there by its id, and its ref removed", { skip: process.platform === "win32" }, () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-retake-test-"));
    try {
        const repo = path.join(dir, "repo"), home = path.join(dir, "home"), bin = path.join(dir, "bin"), log = path.join(dir, "log");
        const write = (file, text) => { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, text, { mode: 0o755 }); };
        for (const f of ["retake-pictures.sh", "check-worker.sh"]) write(path.join(repo, "scripts", f), fs.readFileSync(path.join(scripts, f)));
        write(path.join(repo, "scripts/send-commit.sh"), `#!/bin/sh\necho "send $*" >>"$LOG"\n`);
        write(path.join(home, ".agents/library/owner-preferences/scripts/slot.py"),
            `import subprocess, sys\nsys.exit(subprocess.call(sys.argv[sys.argv.index("--") + 1:]))\n`);
        write(path.join(bin, "cargo"), `#!/bin/sh\necho "test result: ok. 1 passed"\n`);
        // Keeps the scripts put on the workers; a run there passes.
        write(path.join(bin, "mc-exec"), `#!/bin/sh
echo "$*" >>"$LOG"
case "$2" in
    --put) cp "$3" "$STORE/$1-run" ;;
    --get) exit 1 ;;
    "echo %USERPROFILE%") echo 'C:\\Users\\t' ;;
    'echo "$HOME"') echo '/home/t' ;;
    bash*|powershell*) echo "test result: ok. 1 passed" ;;
esac
`);
        const git = (...args) => spawnSync("git", ["-C", repo, "-c", "user.name=t", "-c", "user.email=t@t", ...args], { encoding: "utf8" }).stdout.trim();
        git("init", "-q", "-b", "feat/x"); git("add", "."); git("commit", "-qm", "one");
        const head = git("rev-parse", "HEAD");
        const r = spawnSync("sh", ["scripts/retake-pictures.sh", "--test", "about"], { cwd: repo, encoding: "utf8",
            env: { ...process.env, HOME: home, PATH: `${bin}:${process.env.PATH}`, LOG: log, STORE: dir } });
        assert.equal(r.status, 0, r.stdout + r.stderr);
        const calls = fs.readFileSync(log, "utf8");
        assert.match(calls, /^linux --put \S+ \/home\/t\/pictures-feat-x\.sh$/m, calls);
        assert.match(calls, /^linux --get \/home\/t\/pictures-feat-x\.tgz /m, calls);
        for (const [machine, windows] of [["linux", ""], ["windows", " --windows"]]) {
            const ref = calls.match(new RegExp(`^send ${machine} ${head} (refs/checks/run/${head}-\\d+)${windows}$`, "m"))?.[1];
            assert.ok(ref, calls);
            assert.match(calls, new RegExp(`^${machine} git -C .* update-ref -d ${ref}$`, "m"));
            const run = fs.readFileSync(path.join(dir, `${machine}-run`), "utf8");
            assert.doesNotMatch(run, /git fetch/);
            assert.match(run, new RegExp(`git worktree add -q --detach \\S+ ${head}`));
        }
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
});
