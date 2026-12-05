// The heavy scripts take their machine's slot before they run (slot.py in Herbert's setup, ~/.agents): with the slot
// held by another run, each one waits in the queue instead of starting. Skipped where slot.py isn't installed
// (GitHub's runners). check.sh's in_slot is proven by check.sh's own runs, which need a pushed branch.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir, homedir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const SLOT = join(homedir(), '.agents/library/herberts-preferences/scripts/slot.py');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const status = (env) => JSON.parse(execFileSync('python3', [SLOT, 'status', '--json'], { env }).toString());

async function waitsBehind(resource, script, name, args = []) {
  const dir = mkdtempSync(join(tmpdir(), 'slots-'));
  const env = { ...process.env, SLOT_DIR: dir, SLOT_POLL: '0.1', SLOT_FAKE_USED_GB: '0' };
  delete env.SLOT_HELD;
  env.MUTANTS_OUT = join(dir, 'mutants'); // leaves a worktree's own mutation results and runs alone
  env.TMPDIR = dir;
  const holder = spawn('python3', [SLOT, 'run', resource, '--who', 'holder', '--', 'sleep', '20'], { env, stdio: 'ignore' });
  let waiter;
  try {
    // Start the script only once the holder owns the slot, or the script can take it first.
    for (let i = 0; i < 50 && !status(env).slots[resource]?.holder; i++) await sleep(100);
    // Its own process group: what it started (its queued slot.py) is stopped with it.
    waiter = spawn('sh', [join(ROOT, script), ...args], { env, stdio: 'ignore', detached: true });
    let s;
    for (let i = 0; i < 300; i++) {
      await sleep(100);
      s = status(env).slots[resource];
      if (s && s.holder && s.waiting.length) break;
    }
    assert.equal(s.holder.who, 'holder');
    assert.equal(s.waiting.length, 1, `${script} should wait for the ${resource} slot`);
    assert.match(s.waiting[0].who, new RegExp(name));
    assert.equal(waiter.exitCode, null, `${script} must not have run`);
  } finally {
    if (waiter) try { process.kill(-waiter.pid, 'SIGKILL'); } catch { /* already gone */ }
    holder.kill('SIGKILL');
    await sleep(200);
    rmSync(dir, { recursive: true, force: true });
  }
}

const skip = !existsSync(SLOT) && 'slot.py is not installed here';
// --all: with no arguments a branch without Rust changes rightly ends without asking for the slot.
test('mutants.sh waits for the mac slot', { skip }, () => waitsBehind('mac', 'scripts/mutants.sh', 'mutants.sh', ['--all']));
test('test-app.sh waits for the emulator slot', { skip }, () => waitsBehind('emulator', 'android/scripts/test-app.sh', 'test-app.sh'));
test('prove-filter-updates.sh waits for the emulator slot', { skip }, () =>
  waitsBehind('emulator', 'android/scripts/prove-filter-updates.sh', 'prove-filter-updates.sh'));
