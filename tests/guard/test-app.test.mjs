// android/scripts/test-app.sh must never pass a run in which no test ran. On 2026-12-05 (#107) the shared emulator
// held a newer build (version code 100619), Gradle's install was refused as a downgrade, and the script still said
// "0 tests" and exited 0. Here the script runs in a scratch tree with stand-ins for adb, Gradle, hd-mock and cargo,
// so no emulator is needed: a refused install fails, a run of 0 tests fails, a newer app on the emulator is
// uninstalled first, and a real run still passes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, chmodSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');

function exe(path, body) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `#!/bin/sh\n${body}\n`);
  chmodSync(path, 0o755);
}

const ONE_TEST = `<testsuite><testcase classname="com.x.AboutTest" name="shows"/></testsuite>`;

// gradle: what the stand-in Gradle writes to its log; xml: the results it leaves (none when absent); installed: the
// version code `adb shell dumpsys package` reports (none when absent).
// adbAnswers: more lines for the stand-in adb (a `case "$*"` of what it answers).
function run({ gradleLog = '', gradleStatus = 0, xml, installed, cache = false, pyEncoding, mock, env: extra = {}, adbAnswers = '' }) {
  const dir = mkdtempSync(join(tmpdir(), 'test-app-'));
  try {
    const app = join(dir, 'android/app');
    mkdirSync(join(dir, 'android/scripts'), { recursive: true });
    copyFileSync(join(ROOT, 'android/scripts/test-app.sh'), join(dir, 'android/scripts/test-app.sh'));
    // No SDK here: env.sh is cut down to its hdm_on_phone line, taken from the real one.
    const onPhone = readFileSync(join(ROOT, 'android/scripts/env.sh'), 'utf8').split('\n').find((l) => l.startsWith('hdm_on_phone()'));
    writeFileSync(join(dir, 'android/scripts/env.sh'), `hdm_device() { :; }\nhdm_limit() { shift; "$@"; }\n${onPhone}\n`);
    writeFileSync(join(dir, 'android/scripts/emulator.sh'), ': # the emulator is up\n');
    exe(join(dir, 'scripts/version.sh'), 'echo 0.1.600');
    // Like the real one it keeps serving until the run kills it; `mock` stands in for one that can't start.
    exe(join(dir, 'target/release/hd-mock'), mock ?? 'case "$*" in *--features*) echo "small sha256 abc";; esac; exec sleep 30');
    const results = join(app, 'build/outputs/androidTest-results/connected');
    exe(join(app, 'gradlew'), [
      `printf '%s\\n' '${gradleLog}'`,
      xml === undefined ? '' : `mkdir -p '${results}' && printf '%s' '${xml}' > '${results}/r.xml'`,
      `exit ${gradleStatus}`,
    ].join('\n'));
    const bin = join(dir, 'bin');
    const calls = join(dir, 'adb-calls');
    exe(join(bin, 'cargo'), 'exit 0');
    exe(join(bin, 'adb'), [
      `echo "$*" >> '${calls}'`,
      installed === undefined ? '' : `case "$*" in *"dumpsys package"*) printf 'Packages:\\r\\n    versionCode=${installed} minSdk=26 targetSdk=36\\r\\n';; esac`,
      adbAnswers,
    ].join('\n'));
    const home = join(dir, 'home');
    // The lock goes in env.sh's HDM_CACHE (the cut-down env.sh here sets none): on the Mac a folder in Application
    // Support, since a cleaner app empties ~/Library/Caches (2026-12-11); on Linux ~/.cache.
    const lockDir = join(home, cache ? '.cache' : 'Library/Application Support/hdm-android');
    mkdirSync(lockDir, { recursive: true });
    // hdm_device (cut out here) has set the run's device.
    const env = { ...process.env, HOME: home, PATH: `${bin}:${process.env.PATH}`, SLOT_HELD: '1', HDM_CACHE: lockDir, ANDROID_SERIAL: 'emulator-5554' };
    if (pyEncoding) env.PYTHONIOENCODING = pyEncoding;
    Object.assign(env, extra);
    const r = spawnSync('sh', [join(dir, 'android/scripts/test-app.sh')], { env, encoding: 'utf8', timeout: 30000 });
    return { status: r.status, out: r.stdout + r.stderr, adb: existsSync(calls) ? readFileSync(calls, 'utf8') : '' };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test('a run with a test that passed passes', () => {
  const r = run({ xml: ONE_TEST, installed: 100600 });
  assert.equal(r.status, 0, r.out);
  assert.match(r.out, /1 tests, 0 failed/);
  assert.doesNotMatch(r.adb, /uninstall/);
});

test('an install the emulator refuses fails the run and names the cause, though Gradle exits 0', () => {
  const r = run({ gradleLog: 'com.android.ddmlib.InstallException: INSTALL_FAILED_VERSION_DOWNGRADE', xml: '<testsuite/>' });
  assert.notEqual(r.status, 0, r.out);
  assert.match(r.out, /refused the install \(INSTALL_FAILED_VERSION_DOWNGRADE\)/);
});

test('a run in which no test ran fails, though Gradle exits 0', () => {
  for (const xml of [undefined, '<testsuite tests="0"/>']) {
    const r = run({ xml });
    assert.notEqual(r.status, 0, r.out);
    assert.match(r.out, /no test ran \(0 tests\)/);
  }
});

test('a newer app left on the emulator is uninstalled first, and said so', () => {
  const r = run({ xml: ONE_TEST, installed: 100619 });
  assert.equal(r.status, 0, r.out);
  assert.match(r.out, /held version code 100619, newer than this build's 100600/);
  assert.match(r.adb, /uninstall com\.dnklhrzmnn\.herbsdownloadmanager\.test\n/);
  assert.match(r.adb, /uninstall com\.dnklhrzmnn\.herbsdownloadmanager\n/);
});

test('a failed test still fails the run', () => {
  const xml = `<testsuite><testcase classname="com.x.AboutTest" name="shows"><failure>boom</failure></testcase></testsuite>`;
  const r = run({ xml, gradleStatus: 1 });
  assert.notEqual(r.status, 0, r.out);
  assert.match(r.out, /FAIL AboutTest\.shows/);
});

test('on Linux the emulator lock goes in env.sh\'s ~/.cache (there is no ~/Library)', () => {
  const r = run({ xml: ONE_TEST, cache: true });
  assert.equal(r.status, 0, r.out);
});

// On Windows Python writes a pipe in cp1252, and a failure naming the ☰ menu crashed the summary before any result
// came back (H23's MainScreenTest failure, 2026-12-08). PYTHONIOENCODING=cp1252 stands in for that here.
test('a failure whose text cp1252 cannot write is still printed in full', () => {
  const xml = `<testsuite><testcase classname="com.x.MainScreenTest" name="menuPath"><failure>expected ☰ › Ajustes</failure></testcase></testsuite>`;
  const r = run({ xml, gradleStatus: 1, pyEncoding: 'cp1252' });
  assert.notEqual(r.status, 0, r.out);
  assert.match(r.out, /FAIL MainScreenTest\.menuPath\n {2}expected ☰ › Ajustes\n1 tests, 1 failed/);
  assert.doesNotMatch(r.out, /UnicodeEncodeError/);
});

// 2026-12-08: the phone and the emulator slots run at once on one Mac. A phone run's hd-mock found 8480 taken by an
// emulator run's, exited, and the run waited 41 minutes for its "sha256" line.
test('an hd-mock that cannot start (its port taken) fails the run at once, saying why', () => {
  const t = Date.now();
  const r = run({ xml: ONE_TEST, mock: 'echo \'Error: Os { code: 48, kind: AddrInUse, message: "Address already in use" }\'; exit 1' });
  assert.notEqual(r.status, 0, r.out);
  assert.match(r.out, /hd-mock didn't start on ports 8480-8482: Error: .*Address already in use.* \(another run holding them\?\)/);
  assert.ok(Date.now() - t < 20000, 'it gave up at once');
});

test('a phone run turns Wi-Fi back on when it ends (WifiOnlyTest turns it off); an emulator run leaves it', () => {
  const phone = run({ xml: ONE_TEST, env: { HDM_DEVICE: 'phone' } });
  assert.equal(phone.status, 0, phone.out);
  assert.match(phone.adb, /^shell svc wifi enable$/m);
  const emulator = run({ xml: ONE_TEST });
  assert.doesNotMatch(emulator.adb, /svc wifi/);
});

test('a phone run uses ports of its own (8580-8582, 8590), on both sides of adb reverse; an emulator run keeps 8480', () => {
  for (const env of [{ HDM_DEVICE: 'phone' }, { SLOT_LANE: 'phone' }]) {
    const r = run({ xml: ONE_TEST, env });
    assert.equal(r.status, 0, r.out);
    for (const p of [8580, 8581, 8582, 8590]) assert.match(r.adb, new RegExp(`reverse tcp:${p} tcp:${p}`));
    assert.doesNotMatch(r.adb, /tcp:8480/);
  }
  const e = run({ xml: ONE_TEST, env: { HDM_DEVICE: 'emulator' } });
  assert.match(e.adb, /reverse tcp:8480 tcp:8480[\s\S]*reverse tcp:8490 tcp:8490/);
});

// The release key (2026-12-09): a copy signed with another key refuses the build. An emulator's copy is a leftover
// and goes; the phone's may be dunkelherzmann's own, with his downloads, and stays.
const OTHER_KEY = 'INSTALL_FAILED_UPDATE_INCOMPATIBLE: signatures do not match';

test('a copy signed with another key is uninstalled on the emulator and the run tried again', () => {
  const r = run({ gradleLog: OTHER_KEY, xml: ONE_TEST });
  assert.match(r.out, /signed with another key: uninstalled it and ran again/);
  assert.match(r.adb, /uninstall com\.dnklhrzmnn\.herbsdownloadmanager\n/);
});

test('a copy signed with another key is never uninstalled on the phone, and the run fails saying why', () => {
  // The phone lane, and a phone's serial set by hand (the Reviewer's case).
  for (const env of [{ HDM_DEVICE: 'phone' }, { ANDROID_SERIAL: 'ABC123' }]) {
    const r = run({ gradleLog: OTHER_KEY, xml: ONE_TEST, env });
    assert.notEqual(r.status, 0, r.out);
    assert.match(r.out, /the phone's copy is signed with another key; nothing was uninstalled/);
    assert.doesNotMatch(r.adb, /uninstall/);
  }
});

// The phone's settings a test changes are saved at a run's start and put back at its end (Reviewer lows on #432).
const GET = '*"settings get secure immersive_mode_confirmations"*)';

test('a setting whose read fails at the start is neither deleted nor put back at the end', () => {
  const r = run({ xml: ONE_TEST, adbAnswers: `case "$*" in ${GET} echo "adb: device offline" >&2; exit 1;; esac` });
  assert.equal(r.status, 0, r.out);
  assert.match(r.adb, /settings get secure immersive_mode_confirmations/);
  assert.doesNotMatch(r.adb, /settings (delete|put) secure immersive_mode_confirmations/);
});

test('a setting read as nothing is neither deleted nor put back either', () => {
  const r = run({ xml: ONE_TEST, adbAnswers: `case "$*" in ${GET} exit 0;; esac` });
  assert.equal(r.status, 0, r.out);
  assert.doesNotMatch(r.adb, /settings (delete|put) secure immersive_mode_confirmations/);
});

test('an unset setting is deleted again at the end', () => {
  const r = run({ xml: ONE_TEST, adbAnswers: `case "$*" in ${GET} printf 'null\\r\\n';; esac` });
  assert.equal(r.status, 0, r.out);
  assert.match(r.adb, /shell settings delete secure immersive_mode_confirmations/);
});

test('a value put back reaches the phone\'s shell quoted, as one word, spaces and quotes kept', () => {
  const value = "a b'c;d";
  const r = run({ xml: ONE_TEST, adbAnswers: `case "$*" in ${GET} printf '%s\\r\\n' "a b'c;d";; esac` });
  assert.equal(r.status, 0, r.out);
  const put = r.adb.split('\n').find((l) => l.startsWith('shell settings put secure immersive_mode_confirmations '));
  assert.ok(put, r.adb);
  // What the phone's sh makes of it: the value, whole.
  const words = spawnSync('sh', ['-c', `printf '%s\\n' ${put.slice('shell settings put secure immersive_mode_confirmations '.length)}`], { encoding: 'utf8' });
  assert.equal(words.stdout, `${value}\n`);
});

test('with no device set (ANDROID_SERIAL empty), the run\'s end sends the device nothing: plain adb would pick any attached phone', () => {
  const r = run({ xml: ONE_TEST, env: { ANDROID_SERIAL: '' } });
  assert.doesNotMatch(r.adb, /force-stop|svc wifi|settings (put|delete)/, r.adb);
});
