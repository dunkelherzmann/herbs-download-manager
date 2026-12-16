// The Android scripts test on the test emulator (env.sh's HDM_AVD) and on no other device unless HDM_DEVICE names it.
// On 2026-12-08 dunkelherzmann plugged his Pixel into the Mac: plain adb refuses when two devices are attached, and with the
// emulator stopped it would have run the tests on his phone. A stand-in adb lists the devices: no emulator or phone
// is needed.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, chmodSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const skip = process.platform === 'win32';
const EMULATOR = 'emulator-5554';
const PIXEL = '61050DLCR002GC';

function exe(path, body) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `#!/bin/sh\n${body}\n`);
  chmodSync(path, 0o755);
}

// A scratch tree with the real env.sh (and `script`, when given) and an adb that lists `devices`, says the emulator
// is hdm-test, and notes every call. Runs `cmd` in sh from the tree's root.
// `hang`: a pattern of calls the stand-in never answers (it sleeps), as a hung emulator's adb.
function run(devices, cmd, { env: extra = {}, script, hang } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'android-device-'));
  try {
    mkdirSync(join(dir, 'android/scripts'), { recursive: true });
    copyFileSync(join(ROOT, 'android/scripts/env.sh'), join(dir, 'android/scripts/env.sh'));
    if (script) copyFileSync(join(ROOT, 'android/scripts', script), join(dir, 'android/scripts', script));
    const bin = join(dir, 'bin');
    const calls = join(dir, 'adb-calls');
    exe(join(bin, 'uname'), `[ "$1" = -s ] && echo Darwin || echo arm64`);
    exe(join(bin, 'adb'), [
      `echo "$ANDROID_SERIAL|$*" >> '${calls}'`,
      hang ? `case "$*" in ${hang}) exec /bin/sleep 30;; esac` : '',
      `case "$*" in`,
      `  devices) echo 'List of devices attached'; ${devices.map((d) => `printf '%s\\tdevice\\n' ${d};`).join(' ')} ;;`,
      `  "-s emulator-"*" emu avd name") echo hdm-test; echo OK ;;`,
      `esac`,
    ].join('\n'));
    exe(join(bin, 'cargo'), 'echo cargo ran >&2; exit 1');
    const env = { HOME: join(dir, 'home'), PATH: `${bin}:/usr/bin:/bin`, ...extra };
    const r = spawnSync('sh', ['-c', cmd], { cwd: dir, env, encoding: 'utf8', timeout: 30000 });
    return { status: r.status, out: r.stdout.trim(), err: r.stderr, adb: existsSync(calls) ? readFileSync(calls, 'utf8') : '' };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
const pick = (devices, env) => run(devices, '. android/scripts/env.sh; hdm_device; echo "$ANDROID_SERIAL"', { env });

test('with the emulator and a phone attached, the emulator is the device', { skip }, () => {
  const r = pick([PIXEL, EMULATOR]);
  assert.equal(r.status, 0, r.err);
  assert.equal(r.out, EMULATOR);
});

test('with only a phone attached and no HDM_DEVICE, nothing runs on it: the script stops and says why', { skip }, () => {
  const r = pick([PIXEL]);
  assert.equal(r.status, 2, r.out + r.err);
  assert.equal(r.out, '');
  assert.match(r.err, /test emulator hdm-test isn't running: start it with android\/scripts\/emulator\.sh, or set HDM_DEVICE=phone/);
  // Only the listing and the emulator check, never a command sent to the phone.
  assert.doesNotMatch(r.adb, /shell|push|install/);
});

test('HDM_DEVICE=phone takes the phone, even beside the emulator', { skip }, () => {
  const r = pick([EMULATOR, PIXEL], { HDM_DEVICE: 'phone' });
  assert.equal(r.status, 0, r.err);
  assert.equal(r.out, PIXEL);
});

test('HDM_DEVICE=phone with two phones attached stops and names them', { skip }, () => {
  const r = pick([PIXEL, 'R5CT1234'], { HDM_DEVICE: 'phone' });
  assert.equal(r.status, 2, r.out + r.err);
  assert.match(r.err, /exactly one phone.*61050DLCR002GC R5CT1234/);
});

test('HDM_DEVICE=SERIAL takes that device', { skip }, () => {
  const r = pick([PIXEL, EMULATOR], { HDM_DEVICE: 'R5CT1234' });
  assert.equal(r.out, 'R5CT1234');
});

test('test-core.sh with only a phone attached stops before building or touching the phone', { skip }, () => {
  const r = run([PIXEL], 'sh android/scripts/test-core.sh', { script: 'test-core.sh' });
  assert.equal(r.status, 2, r.out + r.err);
  assert.match(r.err, /hdm-test isn't running/);
  assert.doesNotMatch(r.err, /cargo ran/);
  assert.doesNotMatch(r.adb, /shell|push/);
});

test('emulator.sh never takes a phone for its emulator, whatever HDM_DEVICE or ANDROID_SERIAL says', { skip }, () => {
  const src = readFileSync(join(ROOT, 'android/scripts/emulator.sh'), 'utf8');
  const unset = src.indexOf('unset HDM_DEVICE ANDROID_SERIAL');
  assert.ok(unset > 0 && unset < src.indexOf('. android/scripts/env.sh'), 'emulator.sh must unset both before sourcing env.sh');
});

// Trial T22 (2026-12-08): dunkelherzmann's Pixel on the Mac's USB is the default lane, through slot.py's phone slot, and the
// Mac's emulator the fallback (android-any). HDM_DEVICE=emulator or phone picks one.
const lane = (system, device) => {
  const dir = mkdtempSync(join(tmpdir(), 'slot-lane-'));
  try {
    exe(join(dir, 'uname'), `echo ${system}`);
    const env = { PATH: `${dir}:/usr/bin:/bin`, ...(device === undefined ? {} : { HDM_DEVICE: device }) };
    return spawnSync('sh', [join(ROOT, 'android/scripts/slot-lane.sh')], { env, encoding: 'utf8' }).stdout.trim();
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
};

test('slot-lane.sh: on the Mac the phone first (android-any), the emulator or phone when asked; a worker keeps its emulator', { skip }, () => {
  assert.equal(lane('Darwin'), 'android-any');
  assert.equal(lane('Darwin', 'emulator'), 'emulator');
  assert.equal(lane('Darwin', 'phone'), 'phone');
  assert.equal(lane('Darwin', PIXEL), 'phone');
  assert.equal(lane('Linux'), 'emulator');
});

test('in the phone slot the run is on the phone (no emulator started); HDM_DEVICE=emulator takes the emulator', { skip }, () => {
  const on = (devices, env) => run(devices, '. android/scripts/env.sh; hdm_on_phone && echo phone || echo emulator; hdm_device; echo "$ANDROID_SERIAL"', { env }).out.split('\n');
  assert.deepEqual(on([PIXEL, EMULATOR], { SLOT_LANE: 'phone', ANDROID_SERIAL: PIXEL }), ['phone', PIXEL]);
  assert.deepEqual(on([PIXEL, EMULATOR], { HDM_DEVICE: 'emulator' }), ['emulator', EMULATOR]);
  assert.deepEqual(on([PIXEL, EMULATOR], { SLOT_LANE: 'emulator', ANDROID_SERIAL: EMULATOR }), ['emulator', EMULATOR]);
  // A serial named in HDM_DEVICE wins over the phone slot's (the configured phone): the run goes where it was sent.
  assert.deepEqual(on([PIXEL, 'R5CX0001', EMULATOR], { SLOT_LANE: 'phone', ANDROID_SERIAL: PIXEL, HDM_DEVICE: 'R5CX0001' }), ['phone', 'R5CX0001']);
});

// A run that fell back to the Mac's emulator stops it afterwards when no run waits for it (it holds about 6 GB until the
// crew's guard stops it 20 minutes later); one that asked for the emulator, or with a run waiting, leaves it running.
const fallback = ({ lane: slotLane, device, waiting, status = 0 }) => {
  const dir = mkdtempSync(join(tmpdir(), 'slot-lane-run-'));
  try {
    copyFileSync(join(ROOT, 'android/scripts/slot-lane.sh'), join(dir, 'slot-lane.sh'));
    writeFileSync(join(dir, 'emulator.sh'), `[ "$1" = stop ] && echo stopped >> '${dir}/calls'\n`);
    exe(join(dir, 'bin/uname'), 'echo Darwin');
    writeFileSync(join(dir, 'slot.py'), `import json; print(json.dumps({"slots": {"emulator": {"holder": {}, "waiting": [{}] * ${waiting}}}}))\n`);
    const env = { PATH: `${join(dir, 'bin')}:/usr/bin:/bin`, SLOT_PY: join(dir, 'slot.py'), SLOT_LANE: slotLane, ...(device ? { HDM_DEVICE: device } : {}) };
    const r = spawnSync('sh', [join(dir, 'slot-lane.sh'), 'run', 'sh', '-c', `exit ${status}`], { env, encoding: 'utf8' });
    return { status: r.status, stopped: existsSync(join(dir, 'calls')) };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
};

test('slot-lane.sh run: android-any\'s fallback to the emulator stops it after the run unless a run waits for it', { skip }, () => {
  assert.deepEqual(fallback({ lane: 'emulator', waiting: 0 }), { status: 0, stopped: true });
  assert.deepEqual(fallback({ lane: 'emulator', waiting: 0, status: 3 }), { status: 3, stopped: true });
  assert.deepEqual(fallback({ lane: 'emulator', waiting: 1 }), { status: 0, stopped: false });
  assert.deepEqual(fallback({ lane: 'emulator', device: 'emulator', waiting: 0 }), { status: 0, stopped: false });
  assert.deepEqual(fallback({ lane: 'phone', waiting: 0 }), { status: 0, stopped: false });
});

test('an emulator that never answers adb (hung) is taken as no device within the probe\'s limit, and said so', { skip }, () => {
  // The Mac's hdm-test hung after 20 hours: adb listed it, `adb emu avd name` never answered, and a run sat 3 hours
  // in emulator.sh holding the emulator's slot (2026-12-13).
  const t0 = Date.now();
  const r = run([EMULATOR], '. android/scripts/env.sh; echo "hung=$HDM_HUNG"; hdm_device', { env: { HDM_ADB_PROBE: '1' }, hang: '"-s emulator-5554 emu avd name"' });
  assert.ok(Date.now() - t0 < 15000, `took ${Date.now() - t0} ms`);
  assert.equal(r.status, 2, r.out + r.err);
  assert.match(r.out, /hung=emulator-5554/);
  assert.match(r.err, /emulator-5554 didn't answer adb emu avd name in 1 s: taken as no device/);
});

test('every adb call has a time limit on the Mac and Linux too, and a call stopped at it says so', { skip }, () => {
  for (const os of ['Darwin', 'Linux']) {
    const t0 = Date.now();
    const r = run([EMULATOR], `uname() { echo ${os}; }; . android/scripts/env.sh; hdm_adb 1 -s emulator-5554 shell getprop x; echo "status=$?"`, { hang: '*getprop*' });
    assert.ok(Date.now() - t0 < 15000, `${os}: took ${Date.now() - t0} ms`);
    assert.match(r.out, /status=124/, `${os}: ${r.out}${r.err}`);
    assert.match(r.err, /adb shell on emulator-5554: no answer in 1 s, stopped/);
  }
});

test('an adb whose server hangs (adb devices never answers) is taken as no device, and said so', { skip }, () => {
  const r = run([EMULATOR], '. android/scripts/env.sh; hdm_device', { env: { HDM_ADB_PROBE: '1' }, hang: 'devices' });
  assert.equal(r.status, 2, r.out + r.err);
  assert.match(r.err, /adb devices didn't answer in 1 s: taken as no device/);
});
