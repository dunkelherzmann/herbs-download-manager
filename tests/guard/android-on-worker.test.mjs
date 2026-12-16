// android/scripts/test-app.sh and test-core.sh can run on the Linux or Windows worker (`--on linux|windows`): the
// Mac's one emulator was the crew's bottleneck (2026-12-06) while Linux (KVM) and Windows (WHPX) sat idle. On Windows
// the shell is cmd: the run goes to Git's sh. The run takes the emulator-linux slot, tests the
// checkout's commit, sent over the local network (scripts/send-commit.sh), in a folder of its own on Linux through Master Control (mc-exec), and fails as the run there fails.
// env.sh picks Linux's SDK, JDK 21, the x86_64 ABI and its own hdm-test emulator there. Stand-ins for mc-exec, slot.py,
// uname and adb: no worker or emulator is needed.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync, chmodSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');

function exe(path, body, shell = '/bin/sh') {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `#!${shell}\n${body}\n`);
  chmodSync(path, 0o755);
}
const git = (cwd, ...args) => {
  const r = spawnSync('git', args, { cwd, encoding: 'utf8', env: { ...process.env, GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@t' } });
  assert.equal(r.status, 0, r.stderr);
  return r.stdout.trim();
};

// What env.sh sets on a system that `uname -s` names.
function envOn(system, extra = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'android-env-'));
  try {
    const bin = join(dir, 'bin');
    exe(join(bin, 'uname'), `[ "$1" = -s ] && echo ${system} || echo x86_64`);
    exe(join(bin, 'adb'), '[ "$1" = push ] && echo "${MSYS_NO_PATHCONV:-converted}"; exit 0');
    exe(join(bin, 'python'), 'echo "python $*"');
    // env.sh's Windows adb runs under Git's timeout; GitHub's macOS runner has no timeout of its own.
    exe(join(bin, 'timeout'), 'shift; exec "$@"');
    const env = { HOME: join(dir, 'home'), PATH: `${bin}:/usr/bin:/bin`, ...extra };
    const r = spawnSync('sh', ['-c', `. '${join(ROOT, 'android/scripts/env.sh')}'; echo "$HDM_ABI|$HDM_AVD|$ANDROID_HOME|$JAVA_HOME|$HDM_CACHE|$(python3 -V)|\${HDM_EMU_ARGS:-}|$(adb push a /data/local/tmp/b)"`], { env, encoding: 'utf8' });
    assert.equal(r.status, 0, r.stderr);
    return r.stdout.trim().split('|').map((v) => v.replace(env.HOME, '~'));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test('env.sh on Linux: its SDK in ~/Android/Sdk, JDK 21, the x86_64 ABI, a phone-sized hdm-test (not the crew\'s 320x640 crew-test), ~/.cache', () => {
  assert.deepEqual(envOn('Linux').slice(0, 5), ['x86_64', 'hdm-test', '~/Android/Sdk', '/usr/lib/jvm/java-21-openjdk-amd64', '~/.cache']);
});

test('env.sh on the Mac: arm64, hdm-test, ~/Library, locks in Application Support (a cleaner app empties ~/Library/Caches)', () => {
  const [abi, avd, sdk, jdk, cache] = envOn('Darwin');
  assert.deepEqual([abi, avd, sdk, cache], ['arm64-v8a', 'hdm-test', '~/Library/Android/sdk', '~/Library/Application Support/hdm-android']);
  assert.match(jdk, /openjdk@21/);
});

test('env.sh in Windows\' Git sh: the SDK in %LOCALAPPDATA%, its JDK 21, x86_64, the crew-test Pixel 7, ~/.cache, python for python3', () => {
  // Windows' python3 is the Microsoft Store's stand-in, which runs nothing.
  // Its emulator draws on the host's GPU with 4 GB: in software with 2 GB, BrowseTest stalled in the renderer within half
  // an hour; with both changed it ran 62 tests in 34 minutes (2026-12-08).
  const [abi, avd, sdk, jdk, cache, py, emu] = envOn('MINGW64_NT-10.0-26200', { LOCALAPPDATA: '/c/Users/u/AppData/Local', JAVA_HOME: 'C:\\jdk-21' });
  assert.deepEqual([abi, avd, sdk, jdk, cache, py, emu], ['x86_64', 'crew-test', '/c/Users/u/AppData/Local/Android/Sdk', 'C:\\jdk-21', '~/.cache', 'python -V', '-gpu host -memory 4096']);
  // Linux draws on the host's GPU (the Iris Xe through Mesa): on lavapipe, which draws on the CPU, BrowseTest's
  // full-screen test timed out at a load of 13-16, and the class took 37 minutes instead of 17 (2026-12-07).
  assert.equal(envOn('Linux')[6], '-gpu host', 'Linux\'s emulator draws on the host\'s GPU');
  assert.equal(envOn('Linux', { HDM_EMU_ARGS: '-gpu auto' })[6], '-gpu auto', 'a run can still pick another renderer');
  // Git's sh rewrites an argument like /data/local/tmp/x into C:/Program Files/Git/data/local/tmp/x for a Windows
  // program: adb pushed there, and the push of core/tests/media ran 24 minutes, then adb died of bad_alloc.
  assert.equal(envOn('MINGW64_NT-10.0-26200', { LOCALAPPDATA: '/c/Users/u/AppData/Local' })[7], '1', 'adb gets the phone\'s paths as written (MSYS_NO_PATHCONV=1)');
  assert.equal(envOn('Darwin')[6], '');
});

test('env.sh in Windows\' Git sh puts a time limit on every adb call, and a call stopped at it fails the run, saying why', () => {
  // Idle adb clients piled up on the Windows worker and hung test-core.sh after its build for 25 minutes (2026-12-07).
  // `adb shell` gets 700 s (a core test may run 600 s on the phone), the rest 120 s.
  const dir = mkdtempSync(join(tmpdir(), 'android-adb-limit-'));
  try {
    const bin = join(dir, 'bin');
    const log = join(dir, 'timeout-calls');
    exe(join(bin, 'uname'), '[ "$1" = -s ] && echo MINGW64_NT-10.0-26200 || echo x86_64');
    exe(join(bin, 'adb'), 'exit 0');
    exe(join(bin, 'timeout'), `echo "$1 $3" >> '${log}'; [ -n "\${HANG:-}" ] && exit 124; shift; exec "$@"`);
    const env = { HOME: join(dir, 'home'), PATH: `${bin}:/usr/bin:/bin`, LOCALAPPDATA: '/c/x', ANDROID_SERIAL: 'emulator-5554' };
    const src = `set -eu; . '${join(ROOT, 'android/scripts/env.sh')}';`;
    let r = spawnSync('sh', ['-c', `${src} adb push a /data/b; adb -s emulator-5554 shell ls; adb shell getprop x`], { env, encoding: 'utf8' });
    assert.equal(r.status, 0, r.stderr);
    assert.deepEqual(readFileSync(log, 'utf8').trim().split('\n'), ['120 push', '700 -s', '700 shell']);
    r = spawnSync('sh', ['-c', `${src} adb push a /data/b; echo not reached`], { env: { ...env, HANG: '1' }, encoding: 'utf8' });
    assert.equal(r.status, 124, r.stdout + r.stderr);
    assert.match(r.stderr, /adb push: no answer in 120 s, stopped/);
    assert.doesNotMatch(r.stdout, /not reached/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// A scratch clone on branch `feat/x`, which no remote has (the workers get its commit over the local network), with the scripts under test and stand-ins for mc-exec (answers `status`, prints `said`) and slot.py.
// With `worker`, mc-exec runs the command for real in a stand-in worker home whose clone holds an older commit, the test
// script swapped for `git rev-parse HEAD`, so the run shows which commit the worker's folder tested.
// Master Control's jobs come from a stand-in mctl: `jobs` lists the scratch `jobs.json` and, while the stand-in
// mc-exec runs, the run it was given (its exact command); `kill` notes the job's id in `events` and answers
// `killState`. `records` are earlier runs' records on the Mac ({ name, owner, command }), and `during` is shell run
// by the stand-in mc-exec when it gets the run, with $RECORDS (the records' folder) and $SCRATCH set. `events` holds mc-exec's and mctl's calls in order.
function onLinux({ machine = 'linux', script = 'test-app.sh', args = [], detached = false, status = 0, said = '12 tests, 0 failed', slotHeld = true, worker = false, jobs = [], records = [], killState = 'exited', during = '', lane = '' } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'android-on-linux-'));
  try {
    const repo = join(dir, 'repo');
    mkdirSync(join(repo, 'android/scripts'), { recursive: true });
    mkdirSync(join(repo, 'scripts'), { recursive: true });
    for (const f of ['test-app.sh', 'test-core.sh', 'on-worker.sh', 'slot-lane.sh']) {
      if (existsSync(join(ROOT, 'android/scripts', f))) copyFileSync(join(ROOT, 'android/scripts', f), join(repo, 'android/scripts', f));
    }
    for (const f of ['check-worker.sh', 'send-commit.sh', 'stop-check-jobs.py']) copyFileSync(join(ROOT, 'scripts', f), join(repo, 'scripts', f));
    // The Mac's own emulator run: stand-ins for emulator.sh and env.sh note that it ran here, with which slot held.
    const macRun = join(dir, 'mac-run');
    mkdirSync(join(repo, 'android/app'), { recursive: true });
    exe(join(repo, 'android/scripts/emulator.sh'), `echo "emulator.sh${'$'}{1:+ $1}" >> '${macRun}'`);
    writeFileSync(join(repo, 'android/scripts/env.sh'), `echo "local $(basename "$0") SLOT_HELD=\${SLOT_HELD:-} $*" >> '${macRun}'; echo '${said}'; exit ${status}\n`);
    writeFileSync(join(repo, 'README'), 'x\n');
    git(repo, 'init', '-q', '-b', 'feat/x');
    git(repo, 'add', '.');
    git(repo, 'commit', '-qm', 'one');
    const bin = join(dir, 'bin');
    const calls = join(dir, 'mc-calls');
    const workerHome = join(dir, 'worker');
    if (worker) {
      mkdirSync(join(workerHome, 'Projects'), { recursive: true });
      git(join(workerHome, 'Projects'), 'clone', '-q', repo, 'herbs-download-manager');
    }
    writeFileSync(join(repo, 'README'), 'y\n');
    git(repo, 'commit', '-qam', 'two');
    if (detached) git(repo, 'checkout', '-q', '--detach');
    const real = worker
      ? `case "$2" in *hdm-android-run*) HOME='${workerHome}' exec sh -c "$(printf '%s' "$2" | sed 's#sh android/scripts/test-[a-z]*\\.sh[^;]*;#git rev-parse HEAD;#')";; esac\n`
      : '';
    // The send (scripts/send-commit.sh): its git calls on the worker's clone, kept in `sent`, run there for real with
    // `worker` (else the clone answers that it holds nothing), and its bundle is copied into the worker's home.
    const sends = join(dir, 'sends');
    const send = `case "$2" in --put) ${worker ? `cp "$3" '${workerHome}'/"$(basename "$4")"; ` : ''}exit 0;; 'git -C '*|'rm -f ~/hdm-send-'*|'del /q '*) `
      + `printf '%s\\n' "$*" >> '${sends}'; ${worker ? `HOME='${workerHome}' exec sh -c "$2"` : 'exit 0'};; esac\n`;
    const events = join(dir, 'events');
    const running = join(dir, 'running');
    const cache = join(dir, 'cache');
    // Run records are state, not cache: they live in Application Support (a path with a space), in a folder of their
    // own, not under HDM_CACHE (on a worker a real cache folder, which a clean-up may purge mid-run).
    const recordsDir = join(dir, 'home', 'Library', 'Application Support', 'hdm-on-worker', machine);
    for (const r of records) {
      mkdirSync(join(recordsDir, r.name), { recursive: true });
      writeFileSync(join(recordsDir, r.name, 'command'), r.command);
      writeFileSync(join(recordsDir, r.name, 'owner'), `${r.owner}\n`);
    }
    writeFileSync(join(dir, 'jobs.json'), JSON.stringify(jobs));
    exe(join(bin, 'mctl'), [
      'import json, os, sys',
      `d = ${JSON.stringify(dir)}`,
      'tool, args = sys.argv[3], json.loads(sys.argv[4])',
      'jobs = json.load(open(os.path.join(d, "jobs.json")))',
      'r = os.path.join(d, "running")',
      'if os.path.exists(r): jobs.append({"id": 99, "pid": 1, "command": open(r).read(), "state": "running"})',
      'if tool == "jobs": print(json.dumps({"jobs": jobs}))',
      'if tool == "kill":',
      '    open(os.path.join(d, "events"), "a").write(f"kill {args[\'id\']}\\n")',
      '    if args["id"] == 99 and os.path.exists(r): os.remove(r)',
      `    print(json.dumps({"state": ${JSON.stringify(killState)}}))`,
    ].join('\n'), '/usr/bin/env python3');
    exe(join(bin, 'mc-exec'), `${send}printf '%s\\n' "$*" >> '${calls}'\ncase "$2" in --get|true|'exit 0') exit 0;; 'echo %TEMP%') echo 'C:\\Temp'; exit 0;; esac\n`
      + `echo "run $(printf '%s' "$2" | cut -c1-40)" >> '${events}'\nprintf '%s' "$2" > '${running}'\nRECORDS='${recordsDir}' SCRATCH='${dir}'\n${during}\n`
      + `${real}echo '${said}'\nrm -f '${running}'\nexit ${status}`);
    const home = join(dir, 'home');
    const slotCalls = join(dir, 'slot-calls');
    exe(join(home, '.agents/library/owner-preferences/scripts/slot.py'), [
      'import json, os, subprocess, sys',
      'if sys.argv[1] == "status": print(json.dumps({"slots": {"emulator": {"waiting": []}}})); sys.exit(0)',
      `open(${JSON.stringify(slotCalls)}, "a").write(" ".join(sys.argv[1:]) + "\\n")`,
      'cmd = sys.argv[sys.argv.index("--") + 1:]',
      '# The lane granted: the first of the run\'s lanes, or for emulator-any the one the test gives (GIVE_LANE).',
      'res = sys.argv[2]',
      'lane = os.environ.get("GIVE_LANE") if res.endswith("-any") else res.replace("+", "|").split("|")[0]',
      'sys.exit(subprocess.call(cmd, env=dict(os.environ, SLOT_LANE=lane)))',
    ].join('\n'), '/usr/bin/env python3');
    const env = { ...process.env, HOME: home, PATH: `${bin}:${process.env.PATH}`, MCTL: join(bin, 'mctl'), HDM_CACHE: cache };
    if (slotHeld) env.SLOT_HELD = '1';
    else delete env.SLOT_HELD;
    delete env.SLOT_LANE;
    if (lane) env.GIVE_LANE = lane;
    const r = spawnSync('sh', [join(repo, 'android/scripts', script), '--on', machine, ...args], { cwd: repo, env, encoding: 'utf8', timeout: 30000 });
    const read = (f) => (existsSync(f) ? readFileSync(f, 'utf8') : '');
    const left = existsSync(recordsDir) ? readdirSync(recordsDir) : [];
    return { status: r.status, out: r.stdout + r.stderr, mc: read(calls), sent: read(sends), slot: read(slotCalls), mac: read(macRun), head: git(repo, 'rev-parse', 'HEAD'), events: read(events), seen: read(join(dir, 'seen')), left };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test('test-app.sh --on linux tests this checkout\'s commit on Linux, with its arguments, and passes when the run there passes', () => {
  const r = onLinux({ args: ['-Pandroid.testInstrumentationRunnerArguments.class=com.x.AboutTest', "it's"] });
  assert.equal(r.status, 0, r.out);
  assert.match(r.out, /12 tests, 0 failed/);
  const run = r.mc.split('\n')[0];
  assert.match(run, /^linux /);
  assert.doesNotMatch(run, /git fetch/, 'the worker\'s origin is GitHub, which lacks the commit');
  assert.match(run, /android\/scripts\/test-app\.sh '-Pandroid\.testInstrumentationRunnerArguments\.class=com\.x\.AboutTest' 'it'\\''s'/);
  assert.doesNotMatch(run, /--on/, 'the run on Linux runs there, not on again');
});

test('test-app.sh --on linux fails as the run on Linux fails', () => {
  const r = onLinux({ status: 1, said: 'FAIL AboutTest.shows' });
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /FAIL AboutTest\.shows/);
});

test('test-app.sh --on linux and windows send the commit over the local network, and delete its ref after', () => {
  for (const machine of ['linux', 'windows']) {
    const r = onLinux({ machine });
    assert.equal(r.status, 0, r.out);
    const ref = r.sent.match(new RegExp(`fetch -q \\S+ \\+\\S+:(refs/checks/run/${r.head}-\\d+)`))?.[1];
    assert.ok(ref, r.sent);
    assert.match(r.sent.trim().split('\n').at(-1), new RegExp(`update-ref -d ${ref}$`));
  }
});

test('test-app.sh --on linux waits for the emulator-linux slot, not the Mac emulator', () => {
  const r = onLinux({ slotHeld: false });
  assert.equal(r.status, 0, r.out);
  assert.match(r.slot, /^run emulator-linux[+ ]/);
  assert.doesNotMatch(r.slot, /^run emulator /m);
});

test('test-app.sh --on linux also holds the linux slot, taken together with emulator-linux, so no build runs beside the emulator', () => {
  // With check.sh or mutants building on Linux beside the emulator, BrowseTest's real sites stayed at about:blank,
  // still loading; with the machine to itself, every site loaded (2026-12-07). Taken together (slot.py A+B), the run
  // holds neither while it waits: nested, emulator-linux sat held while the run waited for linux.
  const r = onLinux({ slotHeld: false });
  assert.equal(r.status, 0, r.out);
  assert.deepEqual(r.slot.trim().split('\n').map((l) => l.split(' ').slice(0, 2).join(' ')), ['run emulator-linux+linux']);
  assert.match(r.mc, /hdm-android-run/, 'the run itself still goes to the worker');
  const w = onLinux({ machine: 'windows', slotHeld: false });
  assert.equal(w.status, 0, w.out);
  assert.doesNotMatch(w.slot, /^run windows /m, 'Windows\' emulator run takes only emulator-windows');
});

test('test-core.sh --on linux starts the emulator there and runs the core tests', () => {
  const r = onLinux({ script: 'test-core.sh', said: 'test-core: passed' });
  assert.equal(r.status, 0, r.out);
  assert.match(r.mc.split('\n')[0], /android\/scripts\/emulator\.sh .*&& .*android\/scripts\/test-core\.sh/);
});

test('test-app.sh --on linux tests a commit no remote has in its own folder on Linux', () => {
  const r = onLinux({ worker: true });
  assert.equal(r.status, 0, r.out);
  assert.match(r.out, new RegExp(r.head));
});

test('test-app.sh --on linux removes the last run\'s log on Linux first: a run that dies early brings no old log back', () => {
  const r = onLinux({ status: 1 });
  assert.match(r.mc.split('\n')[0], /rm -f \/tmp\/hdm-android-test-app\.log;.*git checkout/);
});

// The run that Windows' cmd hands to Git's sh: base64, past cmd's quoting.
const shOnWindows = (line) => {
  const m = line.match(/^windows "C:\\Program Files\\Git\\bin\\sh\.exe" -o pipefail -c "\[ \$\{#1\} -gt 0 \] && echo \$1 \| base64 -d \| timeout -k 30 3300 sh" _ ([A-Za-z0-9+/=]+)$/);
  assert.ok(m, line);
  return Buffer.from(m[1], 'base64').toString();
};

test('test-app.sh --on windows runs this checkout\'s commit in Git\'s sh on Windows, with its arguments, in the emulator-windows slot', () => {
  const r = onLinux({ machine: 'windows', slotHeld: false, args: ['-Pa=b', "it's"] });
  assert.equal(r.status, 0, r.out);
  assert.match(r.slot, /^run emulator-windows /);
  const run = shOnWindows(r.mc.split('\n').find((l) => l.includes('sh.exe')));
  assert.match(run, new RegExp(`git checkout -q -f --detach ${r.head}`));
  assert.match(run, /android\/scripts\/test-app\.sh '-Pa=b' 'it'\\''s'/);
  // The Mac holds the slot: the run there takes none of its own.
  assert.match(run, /SLOT_HELD=1/);
  // A fresh adb server first: idle adb clients piled up there and hung test-core.sh for 25 minutes (2026-12-07). The
  // SDK's adb is found on Windows (%LOCALAPPDATA% expands there, not on the Mac).
  assert.match(run, /cygpath -u "\$LOCALAPPDATA"\)\/Android\/Sdk\/platform-tools\/adb\.exe"; timeout 60 "\$a" kill-server/);
  assert.ok(run.indexOf('kill-server') < run.indexOf('git checkout'), run);
  // The run ends itself inside mc-exec's hour (timeout above) and first stops a group an earlier run left going.
  assert.match(run, /o="\$\(cat \/tmp\/hdm-android-run\.pgid 2>\/dev\/null\)"/);
  assert.match(run, /kill -9 -- -\$o/);
  assert.match(run, /cat \/proc\/\$\$\/pgid >\/tmp\/hdm-android-run\.pgid/);
  assert.ok(run.indexOf('hdm-android-run.pgid') < run.indexOf('kill-server'), run);
  assert.match(r.mc, /--get C:\\Temp\\hdm-android-test-app\.log /);
});

// cmd stops a command line at 8191 characters, cutting its end. Split as Windows' C runtime splits one: "…" keeps
// spaces, and a cut leaves the last quote open.
const splitCmd = (line) => [...line.matchAll(/"([^"]*)"?|(\S+)/g)].map((x) => x[1] ?? x[2]);
// Runs the line Windows' cmd would hand to Git's sh, with bash for sh.exe, in a scratch HOME.
const runCut = (line) => {
  const [, ...args] = splitCmd(line);
  const home = mkdtempSync(join(tmpdir(), 'cut-run-'));
  const res = spawnSync('bash', args, { env: { HOME: home, PATH: '/usr/bin:/bin' }, encoding: 'utf8' });
  rmSync(home, { recursive: true, force: true });
  return res;
};
// A run cut on its way runs none of itself and fails, wherever the cut falls: in the encoded run, before it, or in
// the command that decodes it; and a run whose decoded text is cut doesn't parse, so none of it runs.
test('test-app.sh --on windows: a run cut on its way runs none of it and fails', () => {
  const r = onLinux({ machine: 'windows' });
  const line = r.mc.split('\n').find((l) => l.includes('sh.exe')).replace(/^windows /, '');
  const [b64] = line.match(/[A-Za-z0-9+/=]{200,}/) ?? [];
  assert.ok(b64, line);
  const at = line.indexOf(b64);
  for (const n of [at + Math.floor(b64.length / 2), at + 8, at, at - 6, line.indexOf(' -c ') + 12]) {
    const res = runCut(line.slice(0, n));
    assert.notEqual(res.status, 0, `cut at ${n} of ${line.length} passed: ${line.slice(0, n)}`);
  }
  // The decoded run cut after its first command, with a stand-in that leaves a mark.
  const run = Buffer.from(b64, 'base64').toString();
  const mark = join(mkdtempSync(join(tmpdir(), 'cut-mark-')), 'ran');
  const first = run.indexOf('rm -f ');
  assert.ok(first > 0, run);
  const res = runCut(line.replace(b64, Buffer.from(`${run.slice(0, first)}touch '${mark}'; `).toString('base64')));
  const ran = existsSync(mark);
  rmSync(dirname(mark), { recursive: true, force: true });
  assert.notEqual(res.status, 0, 'the cut run passed');
  assert.ok(!ran, 'part of the cut run ran');
});

test('test-app.sh --on windows fails as the run on Windows fails', () => {
  const r = onLinux({ machine: 'windows', status: 1, said: 'FAIL AboutTest.shows' });
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /FAIL AboutTest\.shows/);
});

// `--on any` (2026-12-07, Overlord commission 9): slot.py's emulator-any picks the fastest free emulator lane by
// measured speed and, for a worker's lane, holds that machine's slot too, so the run there takes no slot of its own:
// a nested `slot.py run emulator-linux+linux` would wait for the linux slot its own run holds.
test('test-app.sh --on any waits in emulator-any and runs on the lane it got, taking no second slot', () => {
  for (const [lane, machine] of [['emulator-linux', 'linux'], ['emulator-windows', 'windows']]) {
    const r = onLinux({ machine: 'any', slotHeld: false, lane, args: ['-Pa.class=x.AboutTest'] });
    assert.equal(r.status, 0, r.out);
    assert.deepEqual(r.slot.trim().split('\n').map((l) => l.split(' ').slice(0, 2).join(' ')), ['run emulator-any'], `${lane}: one slot.py run, no nested one`);
    assert.match(r.out, new RegExp(`on ${machine}'s emulator`));
    assert.match(r.mc.split('\n').find((l) => !/^\w+ (true|exit 0|echo %TEMP%)$/.test(l)), new RegExp(`^${machine} `), `${lane}: the run goes to ${machine}`);
    assert.equal(r.mac, '', `${lane}: nothing ran on the Mac's emulator`);
  }
  const w = onLinux({ machine: 'any', slotHeld: false, lane: 'emulator-linux', status: 1, said: 'FAIL AboutTest.shows' });
  assert.equal(w.status, 1, 'a failed run on the worker fails');
});

test('test-app.sh --on any on the Mac\'s lane runs the tests here, holding only the emulator slot emulator-any took', () => {
  const r = onLinux({ machine: 'any', slotHeld: false, lane: 'emulator', args: ['-Pa.class=x.AboutTest'] });
  assert.equal(r.status, 0, r.out);
  assert.equal(r.slot.trim().split('\n').length, 1, r.slot);
  assert.match(r.slot, /^run emulator-any /);
  assert.equal(r.mc, '', 'nothing went to a worker');
  assert.equal(r.mac.trim().split('\n')[0], 'local test-app.sh SLOT_HELD=1 -Pa.class=x.AboutTest', 'test-app.sh ran here with its arguments, inside the granted slot');
  assert.match(r.out, /12 tests, 0 failed/);
  const f = onLinux({ machine: 'any', slotHeld: false, lane: 'emulator', status: 1 });
  assert.equal(f.status, 1, 'a failed run here fails');
});

test('test-core.sh --on any on the Mac\'s lane starts the emulator first (test-core.sh starts none)', () => {
  const r = onLinux({ machine: 'any', script: 'test-core.sh', slotHeld: false, lane: 'emulator', said: 'test-core: passed' });
  assert.equal(r.status, 0, r.out);
  // On the Mac the emulator is stopped after the run, as after a direct run's fallback (nobody waits for it here).
  assert.deepEqual(r.mac.trim().split('\n').map((l) => l.trim()), ['emulator.sh', 'local test-core.sh SLOT_HELD=1', ...(process.platform === 'darwin' ? ['emulator.sh stop'] : [])]);
  const l = onLinux({ machine: 'any', script: 'test-core.sh', slotHeld: false, lane: 'emulator-linux', said: 'test-core: passed' });
  assert.equal(l.status, 0, l.out);
  assert.match(l.mc, /android\/scripts\/emulator\.sh .*&& .*android\/scripts\/test-core\.sh/);
});

test('test-app.sh --on any sends a checkout with no branch to a worker like any other', () => {
  const r = onLinux({ machine: 'any', slotHeld: false, detached: true, lane: 'emulator-linux' });
  assert.equal(r.status, 0, r.out);
  assert.match(r.mc, new RegExp(`git checkout -q -f --detach ${r.head}`));
});

test('test-app.sh --on refuses a machine without a test emulator', () => {
  const r = onLinux({ machine: 'mac' });
  assert.equal(r.status, 2, r.out);
  assert.equal(r.mc, '');
});

// A run on the worker goes on when on-worker.sh is killed on the Mac, and the next run's checkout and Gradle build
// then share ~/.cache/hdm-android-run with it. Each run keeps a record of its own on the Mac (its exact command, which
// carries its run id, and its pid), the next run stops what a record names before it starts, and nothing is ever
// stopped by a process's name.
test('on-worker.sh keeps a record of its run while it goes, with the exact command it gave Master Control, and removes it after', () => {
  for (const machine of ['linux', 'windows']) {
    const r = onLinux({ machine, during: 'for d in "$RECORDS"/*/; do cat "$d/command"; done > "$SCRATCH/seen"' });
    assert.equal(r.status, 0, r.out);
    const run = r.mc.split('\n').find((l) => l.includes('hdm-android-run') || l.includes('sh.exe')).replace(/^[a-z]+ /, '');
    assert.equal(r.seen, run, `${machine}: the record names the run's exact command`);
    assert.match(machine === 'linux' ? run : shOnWindows(`windows ${run}`), /HDM_RUN=feat-x-\d{14}-\d+;/, 'the command carries its own run id');
    assert.deepEqual(r.left, [], `${machine}: the record is gone once the run ends`);
  }
});

test('on-worker.sh first stops the run an earlier on-worker.sh left going (killed outright), by its record, and only that run', () => {
  const left = 'HDM_RUN=feat-y-20261207120000-4242; rm -f /tmp/hdm-android-test-app.log; cd ~/Projects/herbs-download-manager';
  const r = onLinux({
    // Its owner's pid is now another program's (this test's node): only a live on-worker.sh owns a record.
    records: [{ name: 'feat-y-20261207120000-4242', owner: process.pid, command: left }],
    jobs: [
      { id: 7, pid: 70, command: left, state: 'running' },
      { id: 8, pid: 80, command: 'cd ~/.cache/hdm-android-run && sh android/scripts/test-app.sh', state: 'running' },
      { id: 9, pid: 90, command: `${left} `, state: 'running' },
    ],
  });
  assert.equal(r.status, 0, r.out);
  const ev = r.events.trim().split('\n');
  assert.equal(ev[0], 'kill 7', `the left run is stopped first: ${r.events}`);
  assert.ok(!ev.includes('kill 8') && !ev.includes('kill 9'), `nothing else is stopped, however alike: ${r.events}`);
  assert.match(ev[1], /^run /, 'then the run goes');
  assert.deepEqual(r.left, [], 'its record is gone');
});

test('on-worker.sh runs nothing beside a left run it couldn\'t stop, and keeps that run\'s record', () => {
  const left = 'HDM_RUN=feat-y-20261207120000-4242; true';
  const r = onLinux({
    records: [{ name: 'feat-y-20261207120000-4242', owner: 999999, command: left }],
    jobs: [{ id: 7, pid: 70, command: left, state: 'running' }],
    killState: 'running',
  });
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /may still be going on linux/);
  assert.doesNotMatch(r.events, /^run /m, 'nothing ran');
  assert.deepEqual(r.left, ['feat-y-20261207120000-4242']);
});

test('on-worker.sh runs nothing beside a live on-worker.sh\'s run on the same machine', () => {
  // As slot.py starts it: sh .../on-worker.sh MACHINE SCRIPT ...
  const owner = spawn('sh', ['-c', 'sleep 30; :', 'android/scripts/on-worker.sh', 'linux', 'test-app'], { stdio: 'ignore' });
  const other = spawn('sh', ['-c', 'sleep 30; :', 'android/scripts/on-worker.sh', 'windows', 'test-app'], { stdio: 'ignore' });
  try {
    const r = onLinux({ records: [{ name: 'feat-y-20261207120000-1', owner: owner.pid, command: 'HDM_RUN=feat-y; true' }] });
    assert.equal(r.status, 1, r.out);
    assert.match(r.out, new RegExp(`another run is going on linux .*Mac pid ${owner.pid}`));
    assert.equal(r.events, '', 'nothing stopped, nothing ran');
    assert.deepEqual(r.left, ['feat-y-20261207120000-1']);
    // A pid since taken by a run for the other machine doesn't own a linux record.
    const left = 'HDM_RUN=feat-z; true';
    const o = onLinux({ records: [{ name: 'feat-z-20261207120000-2', owner: other.pid, command: left }], jobs: [{ id: 5, pid: 50, command: left, state: 'running' }] });
    assert.equal(o.status, 0, o.out);
    assert.match(o.events, /^kill 5$/m, o.events);
    assert.deepEqual(o.left, []);
  } finally {
    owner.kill();
    other.kill();
  }
});

test('on-worker.sh stopped with TERM on the Mac stops its own run on the worker, then removes its record', () => {
  // slot.py passes a TERM on to on-worker.sh alone; check-worker.sh, its child, never got it, and the run went on.
  const r = onLinux({ during: 'kill -TERM "$(cat "$RECORDS"/*/owner)"; sleep 5 >/dev/null 2>&1' });
  assert.equal(r.status, 143, r.out);
  assert.match(r.events, /^kill 99$/m, `its run is stopped: ${r.events}`);
  assert.deepEqual(r.left, []);
});

test('on-worker.sh keeps its record when its run failed while the job may still be going (Master Control\'s link lost)', () => {
  // mc-exec exits 255 when it loses the worker, and the job there goes on: stopped, the record goes.
  const r = onLinux({ during: 'exit 255' });
  assert.equal(r.status, 255, r.out);
  assert.match(r.events, /^kill 99$/m, `the run is stopped: ${r.events}`);
  assert.deepEqual(r.left, []);
  // Not stopped: the record stays for the next run.
  const k = onLinux({ during: 'exit 255', killState: 'running' });
  assert.equal(k.status, 255, k.out);
  assert.match(k.out, /may still be going on linux/);
  assert.equal(k.left.length, 1, k.out);
  // A run that simply fails leaves nothing going, and no record.
  assert.deepEqual(onLinux({ status: 1 }).left, []);
});

test('on-worker.sh drops a record that names no run (killed while it was written) and goes ahead', () => {
  const r = onLinux({ records: [{ name: 'feat-y-20261207120000-3', owner: 999999, command: '' }] });
  assert.equal(r.status, 0, r.out);
  assert.equal(r.events.split('\n').filter((l) => l.startsWith('kill')).length, 0, r.events);
  assert.deepEqual(r.left, []);
});

test('--on any on the phone lane (trial T22) runs here, on the phone, and starts no emulator', () => {
  for (const script of ['test-app.sh', 'test-core.sh']) {
    const r = onLinux({ machine: 'any', script, slotHeld: false, lane: 'phone', said: 'test-core: passed' });
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /on-worker: on the phone/);
    assert.equal(r.mc, '', `${script}: nothing ran on a worker`);
    assert.match(r.mac, new RegExp(`local ${script.replace('.', '\\.')}`));
    assert.doesNotMatch(r.mac, /local emulator\.sh/, `${script}: no emulator started`);
  }
});
