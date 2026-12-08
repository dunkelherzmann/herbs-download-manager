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
function run({ gradleLog = '', gradleStatus = 0, xml, installed, cache = false, pyEncoding }) {
  const dir = mkdtempSync(join(tmpdir(), 'test-app-'));
  try {
    const app = join(dir, 'android/app');
    mkdirSync(join(dir, 'android/scripts'), { recursive: true });
    copyFileSync(join(ROOT, 'android/scripts/test-app.sh'), join(dir, 'android/scripts/test-app.sh'));
    writeFileSync(join(dir, 'android/scripts/env.sh'), 'hdm_device() { :; } # no SDK here\n');
    writeFileSync(join(dir, 'android/scripts/emulator.sh'), ': # the emulator is up\n');
    exe(join(dir, 'scripts/version.sh'), 'echo 0.1.600');
    exe(join(dir, 'target/release/hd-mock'), 'case "$*" in *--features*) echo "small sha256 abc";; esac');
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
    ].join('\n'));
    const home = join(dir, 'home');
    // On Linux (env.sh's HDM_CACHE) there is no ~/Library/Caches: the lock goes in ~/.cache.
    if (cache) mkdirSync(join(home, '.cache'), { recursive: true });
    else mkdirSync(join(home, 'Library/Caches'), { recursive: true });
    const env = { ...process.env, HOME: home, PATH: `${bin}:${process.env.PATH}`, SLOT_HELD: '1' };
    if (cache) env.HDM_CACHE = join(home, '.cache');
    if (pyEncoding) env.PYTHONIOENCODING = pyEncoding;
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
  assert.match(r.adb, /uninstall com\.herbertcisneros\.herbsdownloadmanager\.test\n/);
  assert.match(r.adb, /uninstall com\.herbertcisneros\.herbsdownloadmanager\n/);
});

test('a failed test still fails the run', () => {
  const xml = `<testsuite><testcase classname="com.x.AboutTest" name="shows"><failure>boom</failure></testcase></testsuite>`;
  const r = run({ xml, gradleStatus: 1 });
  assert.notEqual(r.status, 0, r.out);
  assert.match(r.out, /FAIL AboutTest\.shows/);
});

test('on Linux the emulator lock goes in env.sh\'s cache folder (there is no ~/Library/Caches)', () => {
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
