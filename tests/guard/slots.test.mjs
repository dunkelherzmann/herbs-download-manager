// The heavy scripts take their machine's slot before they run (slot.py in dunkelherzmann's setup, ~/.agents): with the slot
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
const SLOT = join(homedir(), '.agents/library/owner-preferences/scripts/slot.py');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const status = (env) => JSON.parse(execFileSync('python3', [SLOT, 'status', '--json'], { env }).toString());

// With `hold` held by another run, starts the script and waits until it shows in `lane` as `as` ('waiting' or
// 'holder'), then stops it.
async function queued(hold, lane, as, script, name, args = []) {
  const dir = mkdtempSync(join(tmpdir(), 'slots-'));
  const env = { ...process.env, SLOT_DIR: dir, SLOT_POLL: '0.1', SLOT_FAKE_USED_GB: '0' };
  delete env.SLOT_HELD;
  env.MUTANTS_OUT = join(dir, 'mutants'); // leaves a worktree's own mutation results and runs alone
  // On a pushed branch mutants.sh would first set up real lanes on the Linux and Windows workers (tens of seconds, and
  // work on those machines): the Mac's own lane is what this test is about.
  env.MUTANTS_REMOTE = '0';
  env.TMPDIR = dir;
  const holder = spawn('python3', [SLOT, 'run', hold, '--who', 'holder', '--', 'sleep', '60'], { env, stdio: 'ignore' });
  let run;
  try {
    // Start the script only once the holder owns the slot, or the script can take it first.
    for (let i = 0; i < 50 && !status(env).slots[hold]?.holder; i++) await sleep(100);
    // Its own process group: what it started (its slot.py, and a run that got its slot) is stopped with it.
    run = spawn('sh', [join(ROOT, script), ...args], { env, stdio: 'ignore', detached: true });
    const shown = (sl) => as === 'waiting' ? sl?.waiting.some((w) => w.who.match(name)) : sl?.holder?.who.match(name);
    let all;
    for (let i = 0; i < 450; i++) {
      await sleep(100);
      all = status(env).slots;
      if (shown(all[lane])) break;
    }
    assert.ok(shown(all[lane]), `${script} should be ${as} in ${lane}: ${JSON.stringify(all)}`);
    assert.equal(all[hold].holder.who, 'holder');
    if (as === 'waiting') assert.equal(run.exitCode, null, `${script} must not have run`);
    else assert.equal(all[hold].waiting.length, 0, `${script} must not wait for ${hold}`);
  } finally {
    if (run) try { process.kill(-run.pid, 'SIGKILL'); } catch { /* already gone */ }
    holder.kill('SIGKILL');
    await sleep(200);
    rmSync(dir, { recursive: true, force: true });
  }
}

const skip = !existsSync(SLOT) && 'slot.py is not installed here';
// --all: with no arguments a branch without Rust changes rightly ends without asking for the slot.
// A mutation run blocks no merge: slot.py puts it in the Mac's background lane (mac-bg), beside a check holding mac.
test('mutants.sh runs beside a run holding the mac slot, in mac-bg', { skip }, () =>
  queued('mac', 'mac-bg', 'holder', 'scripts/mutants.sh', /mutants\.sh/, ['--all']));
test('mutants.sh waits for the mac-bg slot', { skip }, () =>
  queued('mac-bg', 'mac-bg', 'waiting', 'scripts/mutants.sh', /mutants\.sh/, ['--all']));
test('test-app.sh waits for the emulator slot', { skip }, () =>
  queued('emulator', 'emulator', 'waiting', 'android/scripts/test-app.sh', /test-app\.sh/));
test('prove-filter-updates.sh waits for the emulator slot', { skip }, () =>
  queued('emulator', 'emulator', 'waiting', 'android/scripts/prove-filter-updates.sh', /prove-filter-updates\.sh/));
