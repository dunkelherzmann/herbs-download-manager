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
import { basename, join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const skip = process.platform !== 'darwin' && process.platform !== 'linux';
// The real python3, by path: one test hides it behind a stand-in that fails.
const PY = spawnSync('sh', ['-c', 'command -v python3'], { env: { PATH: '/usr/bin:/bin:/usr/local/bin' }, encoding: 'utf8' }).stdout.trim();

function exe(path, body) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `#!/bin/sh\n${body}\n`);
  chmodSync(path, 0o755);
}
const alive = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// What a call of emulator.sh may take, and how long to wait for the stand-in. A loaded Mac (load average 40) took 27 s
// for a stop that takes 3 s when idle, so the limits have headroom; the waits that prove a fault are the script's own.
const LIMIT = 120000;
const until = async (ok) => { for (const end = Date.now() + LIMIT; !ok() && Date.now() < end;) await sleep(100); };

// A scratch copy of the scripts with an SDK of stand-ins where env.sh looks on this system. The emulator stand-in
// writes its pid to `state` and stays until stopped; while `listed` exists adb lists emulator-5554. Like the real one,
// it runs as a qemu-system process with `-avd` and its AVD in its arguments, and after `adb emu kill` it drops out of
// adb's list at once but takes a while (here 3 s, on the Mac about 2 minutes) to exit; adb logs every call.
function scratch() {
  const dir = mkdtempSync(join(tmpdir(), 'emulator-stop-'));
  // An AVD name of its own: emulator.sh finds the emulator by its process (pgrep -f "-avd NAME"), so copies of these
  // tests running at once (two checkouts' check.sh) would otherwise each wait for the others' stand-ins.
  const avd = `hdm-stop-${basename(dir).replace(/[^A-Za-z0-9]/g, '')}`;
  const repo = join(dir, 'repo');
  mkdirSync(join(repo, 'android'), { recursive: true });
  cpSync(join(ROOT, 'android/scripts'), join(repo, 'android/scripts'), { recursive: true });
  const home = join(dir, 'home');
  const sdk = process.platform === 'darwin' ? join(home, 'Library/Android/sdk') : join(home, 'Android/Sdk');
  const state = join(dir, 'emulator.pid');
  const listed = join(dir, 'listed');
  const launches = join(dir, 'launches');
  const hang = join(dir, 'hang-sync');
  const hung = join(dir, 'hung-pid');
  const calls = join(dir, 'adb-calls');
  const abi = process.platform === 'darwin' ? 'arm64-v8a' : 'x86_64';
  mkdirSync(join(sdk, 'system-images/android-36/google_apis', abi), { recursive: true });
  exe(join(sdk, 'platform-tools/adb'), [
    `printf '%s\\n' "$*" >> '${calls}'`,
    `[ "$1" = -s ] && shift 2`,
    `up() { [ -f '${listed}' ] && kill -0 "$(cat '${state}')" 2>/dev/null; }`,
    // The emulator whose pid is in `hung` stays listed but answers nothing else, as a hung emulator does.
    `if [ "$1" != devices ] && [ -f '${hung}' ] && [ "$(cat '${hung}')" = "$(cat '${state}')" ]; then exec /bin/sleep 300; fi`,
    'case "$*" in',
    `  devices) echo 'List of devices attached'; up && printf 'emulator-5554\\tdevice\\n'; exit 0;;`,
    `  "emu avd name") up && echo ${avd} && echo OK;;`,
    `  "shell sync") [ -f '${hang}' ] && exec /bin/sleep 300;;`,
    `  "emu kill") up && rm -f '${listed}' && kill "$(cat '${state}')";;`,
    '  "shell getprop sys.boot_completed") up && echo 1;;',
    '  "shell getprop ro.build.version.release") echo 16;;',
    'esac',
    'exit 0',
  ].join('\n'));
  // Stays up until stopped, as the emulator does; a SIGKILL to its process group ends it too.
  const py = `import os, signal, sys, time
open(sys.argv[1], "w").write(str(os.getpid()))
if not os.environ.get("STANDIN_UNLISTED"): open(sys.argv[2], "w").close()
signal.signal(signal.SIGTERM, lambda *a: (time.sleep(3), sys.exit(0)))
time.sleep(300)`;
  // `emulator -list-avds` (emulator.sh's AVD check) only lists, as the real one does.
  exe(join(sdk, 'emulator/emulator'), `[ "$1" = -list-avds ] && { echo ${avd}; exit 0; }\necho x >> '${launches}'\nexec '${PY}' -c '${py}' '${state}' '${listed}' qemu-system-test -avd ${avd} "$@"`);
  exe(join(sdk, 'cmdline-tools/latest/bin/avdmanager'), `echo ${avd}`);
  const env = { HOME: home, HDM_AVD: avd, PATH: `/usr/bin:/bin:/usr/sbin:/sbin`, XDG_CACHE_HOME: join(home, '.cache') };
  const pid = () => (existsSync(state) ? Number(readFileSync(state, 'utf8').trim()) : 0);
  const adbCalls = () => (existsSync(calls) ? readFileSync(calls, 'utf8') : '');
  const done = () => { const p = pid(); if (p && alive(p)) process.kill(p, 'SIGKILL'); rmSync(dir, { recursive: true, force: true }); };
  const count = () => (existsSync(launches) ? readFileSync(launches, 'utf8').split('\n').length - 1 : 0);
  return { repo, env, pid, adbCalls, done, count, listed, hang, hung, sdk, adb: join(sdk, "platform-tools/adb") };
}

test('emulator.sh stop flushes the phone\'s disk (adb shell sync) before it shuts the emulator down', { skip }, async () => {
  const s = scratch();
  try {
    const start = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env: s.env, encoding: 'utf8', timeout: LIMIT });
    assert.equal(start.status, 0, start.stdout + start.stderr);
    assert.ok(alive(s.pid()), 'the emulator stand-in runs');
    const stop = spawnSync('sh', ['android/scripts/emulator.sh', 'stop'], { cwd: s.repo, env: s.env, encoding: 'utf8', timeout: LIMIT });
    assert.equal(stop.status, 0, stop.stdout + stop.stderr);
    assert.doesNotMatch(stop.stdout + stop.stderr, /Terminated/, 'the stop says nothing when all is well');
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
    await until(() => out.includes('READY'));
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
    const first = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env: s.env, encoding: 'utf8', timeout: LIMIT });
    assert.equal(first.status, 0, first.stdout + first.stderr);
    const old = s.pid();
    // Stopped as the crew's guard stops it: flushed, then emu kill, without waiting for it to exit.
    spawnSync('adb', ['shell', 'sync'], { env: { ...s.env, PATH: `${dirname(s.adb)}:${s.env.PATH}` } });
    spawnSync('adb', ['emu', 'kill'], { env: { ...s.env, PATH: `${dirname(s.adb)}:${s.env.PATH}` } });
    assert.ok(alive(old), 'the stand-in is still exiting');
    const again = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env: s.env, encoding: 'utf8', timeout: LIMIT });
    assert.equal(again.status, 0, again.stdout + again.stderr);
    assert.notEqual(s.pid(), old, 'a new emulator started');
    assert.ok(!alive(old), 'the new emulator started while the old one was still exiting');
  } finally {
    s.done();
  }
});

test('a start while the emulator is still booting (its run was killed during the boot) takes it as it is, not starting a second', { skip }, async () => {
  const s = scratch();
  try {
    // Booting: its process runs, adb doesn't list it yet.
    const booting = spawn(join(s.sdk, 'emulator/emulator'), [], { env: { ...s.env, STANDIN_UNLISTED: '1' }, detached: true, stdio: 'ignore' });
    booting.unref();
    await until(() => s.pid());
    // adb lists it 3 s later (a process of its own: spawnSync below holds this one).
    spawn('sh', ['-c', `sleep 3; : > '${s.listed}'`], { detached: true, stdio: 'ignore' }).unref();
    const start = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env: s.env, encoding: 'utf8', timeout: LIMIT });
    assert.equal(start.status, 0, start.stdout + start.stderr);
    assert.equal(s.count(), 1, 'a second emulator was started beside the booting one');
    assert.match(start.stdout, /ready/);
  } finally {
    s.done();
  }
});

test('a running emulator started without env.sh\'s drawing arguments is stopped, flushed, and started with them', { skip }, async () => {
  // A run from a branch whose env.sh had no -gpu host started the Linux emulator on lavapipe; the next run reused it,
  // and 62 of BrowseTest's 67 tests lost window focus (2026-12-07).
  const s = scratch();
  try {
    const first = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env: s.env, encoding: 'utf8', timeout: LIMIT });
    assert.equal(first.status, 0, first.stdout + first.stderr);
    const old = s.pid();
    const env = { ...s.env, HDM_EMU_ARGS: '-gpu host' };
    const again = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env, encoding: 'utf8', timeout: LIMIT });
    assert.equal(again.status, 0, again.stdout + again.stderr);
    assert.equal(s.count(), 2, 'the emulator without -gpu host was reused');
    assert.ok(!alive(old), 'the old emulator still runs beside the new one');
    assert.match(s.adbCalls(), /shell sync[\s\S]*emu kill/, 'the old one was stopped without a flush');
    const same = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env, encoding: 'utf8', timeout: LIMIT });
    assert.equal(same.status, 0, same.stdout + same.stderr);
    assert.equal(s.count(), 2, 'one started with -gpu host is reused as it is');
  } finally {
    s.done();
  }
});

test('emulator.sh stop still stops the emulator when the phone hangs in its flush (given 20 ticks of a second)', { skip }, async () => {
  const s = scratch();
  try {
    const start = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env: s.env, encoding: 'utf8', timeout: LIMIT });
    assert.equal(start.status, 0, start.stdout + start.stderr);
    writeFileSync(s.hang, '');
    // The script's 20 one-second ticks of the flush's limit pass in 2 s: its sleep, found on PATH, waits a tenth.
    const fast = join(s.sdk, '..', 'fastbin');
    exe(join(fast, 'sleep'), `exec /bin/sleep "$(awk "BEGIN { print $1 / 10 }")"`);
    const env = { ...s.env, PATH: `${fast}:${s.env.PATH}` };
    const stop = spawnSync('sh', ['android/scripts/emulator.sh', 'stop'], { cwd: s.repo, env, encoding: 'utf8', timeout: LIMIT });
    assert.equal(stop.status, 0, `stop hung on the flush: ${stop.error || ''}${stop.stdout}${stop.stderr}`);
    assert.match(s.adbCalls(), /emu kill/);
    await sleep(200);
    assert.ok(!alive(s.pid()), 'the emulator still runs');
  } finally {
    s.done();
  }
});

test('with python but no python3 that can setsid (Windows\' Store stand-in), the emulator still starts', { skip }, async () => {
  const s = scratch();
  try {
    const bin = join(s.sdk, '..', 'pybin');
    exe(join(bin, 'python3'), 'exit 9');
    exe(join(bin, 'python'), `exec '${PY}' "$@"`);
    const env = { ...s.env, PATH: `${bin}:${s.env.PATH}` };
    const start = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env, encoding: 'utf8', timeout: LIMIT });
    assert.equal(start.status, 0, `${start.error || ''}${start.stdout}${start.stderr}`);
    assert.ok(alive(s.pid()), 'no emulator runs');
  } finally {
    s.done();
  }
});

test('a hung emulator (adb lists it but it answers nothing) is killed by its pid and started fresh, not waited on', { skip }, async () => {
  // The Mac's hdm-test hung after 20 hours: `adb emu avd name` and `adb shell` never answered, and a run sat 3 hours
  // in emulator.sh holding the emulator's slot (2026-12-13).
  const s = scratch();
  try {
    const first = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env: s.env, encoding: 'utf8', timeout: LIMIT });
    assert.equal(first.status, 0, first.stdout + first.stderr);
    const old = s.pid();
    writeFileSync(s.hung, String(old));
    // A 5 s probe: the kill comes after 15 s by the clock, so within 4 probes; counting passes as 2 s each took 8.
    const again = spawnSync('sh', ['android/scripts/emulator.sh'], { cwd: s.repo, env: { ...s.env, HDM_ADB_PROBE: '5' }, encoding: 'utf8', timeout: LIMIT });
    assert.equal(again.status, 0, again.stdout + again.stderr);
    assert.match(again.stderr, /emulator-5554 didn't answer adb emu avd name in 5 s/);
    const hungProbes = (again.stderr.match(/didn't answer adb emu avd name/g) || []).length;
    assert.ok(hungProbes <= 4, `${hungProbes} probes of the hung emulator before the kill`);
    assert.match(again.stderr, new RegExp(`doesn't answer adb \\(emulator-5554\\): killing its emulator \\(pid ${old}\\)`));
    assert.ok(!alive(old), 'the hung emulator was killed');
    assert.notEqual(s.pid(), old, 'a new emulator started');
    assert.equal(s.count(), 2);
  } finally {
    s.done();
  }
});
