// scripts/check.sh on a detached HEAD has no branch to check: it said git's "fatal: ambiguous argument 'origin/'" and
// "push  first" (a full check on main from a detached worktree, 2026-12-07). It now says what to do and stops.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');

test('check.sh on a detached HEAD asks for a branch instead of a git error', () => {
  const dir = mkdtempSync(join(tmpdir(), 'check-detached-'));
  try {
    mkdirSync(join(dir, 'scripts'));
    copyFileSync(join(ROOT, 'scripts/check.sh'), join(dir, 'scripts/check.sh'));
    const git = (...a) => spawnSync('git', ['-C', dir, ...a], { encoding: 'utf8' });
    git('init', '-q', '-b', 'main');
    git('add', 'scripts/check.sh');
    git('-c', 'user.name=t', '-c', 'user.email=t@t', 'commit', '-qm', 'x');
    git('checkout', '-q', '--detach');
    const env = { ...process.env };
    delete env.CHECK_FULL; delete env.CHECK_TIER; delete env.FULL_CHECK_EACH_PR;
    const run = spawnSync('sh', [join(dir, 'scripts/check.sh')], { encoding: 'utf8', timeout: 30000, env });
    assert.equal(run.status, 2, run.stderr);
    assert.match(run.stderr, /detached HEAD: check out a branch/);
    assert.doesNotMatch(run.stderr, /fatal/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
