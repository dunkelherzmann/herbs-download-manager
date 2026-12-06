// android/scripts/emulator.sh stops the test emulator only after the phone has written its disk (adb shell sync), and
// a run that is killed (stopping a task sends SIGKILL to its whole process group) leaves the emulator running rather
// than taking it down mid-write: a killed emulator loses the phone's last seconds of writes (Immich2 lost a sync step
// so, 2026-12-06). The emulator left running is stopped later, flushed, by emulator.sh stop or the crew's emulator
// guard. Stand-ins for adb, the emulator and avdmanager in a scratch SDK: no emulator is needed.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, chmodSync, existsSync, cpSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const skip = process.platform !== 'darwin' && process.platform !== 'linux';

function exe(path, body) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `#!/bin/sh\n${body}\n`);
  chmodSync(path, 0o755);
}
const alive = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// A scratch copy of the scripts with an SDK of stand-ins where env.sh looks on this system. The emulator stand-in
// writes its pid to `state` and stays until stopped; while `listed` exists adb lists emulator-5554. Like the real one,
// it runs as a qemu-system process with `-avd` and its AVD in its arguments, and after `adb emu kill` it drops out of
// adb's list at once but takes a while (here 3 s, on the Mac about 2 minutes) to exit; adb logs every call.
function scratch() {
  const dir = mkdtempSync(join(tmpdir(), 'emulator-stop-'));
  const repo = join(dir, 'repo');
  mkdirSync(join(repo, 'android'), { recursive: true });
  cpSync(join(ROOT, 'android/scripts'), join(repo, 'android/scripts'), { recursive: true });
  const home = join(dir, 'home');
  const sdk = process.platform === 'darwin' ? join(home, 'Library/Android/sdk') : join(home, 'Android/Sdk');
  const state = join(dir, 'emulator.pid');
  const listed = join(dir, 'listed');
  const calls = join(dir, 'adb-calls');
  const abi = process.platform === 'darwin' ? 'arm64-v8a' : 'x86_64';
  mkdirSync(join(sdk, 'system-images/android-36/google_apis', abi), { recursive: true });
  exe(join(sdk, 'platform-tools/adb'), [
    `printf '%s\\n' "$*" >> '${calls}'`,
    `[ "$1" = -s ] && shift 2`,
    `up() { [ -f '${listed}' ] && kill -0 "$(cat '${state}')" 2>/dev/null; }`,
    'case "$*" in',
    `  devices) echo 'List of devices attached'; up && printf 'emulator-5554\\tdevice\\n'; exit 0;;`,
    '  "emu avd name") up && echo hdm-stop-test && echo OK;;',
    `  "emu kill") up && rm -f '${listed}' && kill "$(cat '${state}')";;`,
    '  "shell getprop sys.boot_completed") up && echo 1;;',
    '  "shell getprop ro.build.version.release") echo 16;;',
    'esac',
    'exit 0',
  ].join('\n'));
  // Stays up until stopped, as the emulator does; a SIGKILL to its process group ends it too.
  const py = `import os, signal, sys, time
open(sys.argv[1], "w").write(str(os.getpid())); open(sys.argv[2], "w").close()
signal.signal(signal.SIGTERM, lambda *a: (time.sleep(3), sys.exit(0)))
time.sleep(300)`;
  exe(join(sdk, 'emulator/emulator'), `exec python3 -c '${py}' '${state}' '${listed}' qemu-system-test -avd hdm-stop-test`);
  exe(join(sdk, 'cmdline-tools/latest/bin/avdmanager'), 'echo hdm-stop-test');
  const env = { HOME: home, HDM_AVD: 'hdm-stop-test', PATH: `/usr/bin:/bin:/usr/sbin:/sbin`, XDG_CACHE_HOME: join(home, '.cache') };
  const pid = () => (existsSync(state) ? Number(readFileSync(state, 'utf8').trim()) : 0);
  const adbCalls = () => (existsSync(calls) ? readFileSync(calls, 'utf8') : '');
  const done = () => { const p = pid(); if (p && alive(p)) process.kill(p, 'SIGKILL'); rmSync(dir, { recursive: true, force: true }); };
  return { repo, env, pid, adbCalls, done, adb: join(sdk, "platform-tools/adb") };
}

test('emulator.sh stop flushes the phone\'s disk (adb shell sync) before it shuts the emulator down', { skip }, async () => {
  const s = scratch();
  try {
    const start = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env: s.env, encoding: 'utf8', timeout: 30000 });
    assert.equal(start.status, 0, start.stdout + start.stderr);
    assert.ok(alive(s.pid()), 'the emulator stand-in runs');
    const stop = spawnSync('sh', ['android/scripts/emulator.sh', 'stop'], { cwd: s.repo, env: s.env, encoding: 'utf8', timeout: 60000 });
    assert.equal(stop.status, 0, stop.stdout + stop.stderr);
    const calls = s.adbCalls().split('\n');
    const sync = calls.findIndex((c) => /(^| )shell sync$/.test(c));
    const kill = calls.findIndex((c) => /emu kill$/.test(c));
    assert.ok(sync >= 0, `no adb shell sync before the stop:\n${s.adbCalls()}`);
    assert.ok(kill > sync, `adb emu kill came before the flush:\n${s.adbCalls()}`);
    await sleep(200);
    assert.ok(!alive(s.pid()), 'emulator.sh stop returned while the emulator was still exiting: a start then would boot a second copy of the AVD');
  } finally {
    s.done();
  }
});

test('a run killed outright (SIGKILL to its process group) leaves the emulator running, not cut off mid-write', { skip }, async () => {
  const s = scratch();
  try {
    // The run as a task runs it: the leader of a process group of its own, which a stop kills whole.
    const run = spawn('sh', ['-c', 'sh android/scripts/emulator.sh && echo READY && sleep 300'], { cwd: s.repo, env: s.env, detached: true, stdio: ['ignore', 'pipe', 'pipe'] });
    let out = '';
    run.stdout.on('data', (d) => { out += d; });
    run.stderr.on('data', (d) => { out += d; });
    for (let i = 0; i < 150 && !out.includes('READY'); i++) await sleep(100);
    assert.match(out, /READY/, out);
    const emulator = s.pid();
    assert.ok(alive(emulator), 'the emulator stand-in runs');
    process.kill(-run.pid, 'SIGKILL');
    await sleep(500);
    assert.ok(alive(emulator), 'the emulator was killed with the run: the phone would lose its last writes');
    assert.doesNotMatch(s.adbCalls(), /emu kill/, 'nothing stopped it unflushed');
  } finally {
    s.done();
  }
});

test('a start while the last emulator is still exiting (stopped elsewhere) waits for it, not booting a second copy', { skip }, async () => {
  const s = scratch();
  try {
    const first = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env: s.env, encoding: 'utf8', timeout: 30000 });
    assert.equal(first.status, 0, first.stdout + first.stderr);
    const old = s.pid();
    // Stopped as the crew's guard stops it: flushed, then emu kill, without waiting for it to exit.
    spawnSync('adb', ['shell', 'sync'], { env: { ...s.env, PATH: `${dirname(s.adb)}:${s.env.PATH}` } });
    spawnSync('adb', ['emu', 'kill'], { env: { ...s.env, PATH: `${dirname(s.adb)}:${s.env.PATH}` } });
    assert.ok(alive(old), 'the stand-in is still exiting');
    const again = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env: s.env, encoding: 'utf8', timeout: 30000 });
    assert.equal(again.status, 0, again.stdout + again.stderr);
    assert.notEqual(s.pid(), old, 'a new emulator started');
    assert.ok(!alive(old), 'the new emulator started while the old one was still exiting');
  } finally {
    s.done();
  }
});
