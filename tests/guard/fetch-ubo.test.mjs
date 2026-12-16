// android/scripts/fetch-ubo.sh checks uBlock Origin's .xpi by its SHA-256 with sha256sum where there is one: Windows'
// Git sh has no shasum, and the Windows worker's emulator run failed there (2026-12-06). Stand-ins for sha256sum and
// curl: no download.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');

test('fetch-ubo.sh takes sha256sum when there is one: an approved .xpi already there needs no download', () => {
  const dir = mkdtempSync(join(tmpdir(), 'fetch-ubo-'));
  try {
    const script = join(dir, 'android/scripts/fetch-ubo.sh');
    mkdirSync(dirname(script), { recursive: true });
    copyFileSync(join(ROOT, 'android/scripts/fetch-ubo.sh'), script);
    const sha = readFileSync(script, 'utf8').match(/^SHA256=(\w+)/m)[1];
    mkdirSync(join(dir, 'android/app/build/browser'), { recursive: true });
    writeFileSync(join(dir, 'android/app/build/browser/ubo.xpi'), 'xpi');
    const bin = join(dir, 'bin');
    mkdirSync(bin);
    writeFileSync(join(bin, 'sha256sum'), `#!/bin/sh\necho "${sha}  $1"\n`);
    writeFileSync(join(bin, 'curl'), '#!/bin/sh\necho "curl ran" >&2\nexit 1\n');
    chmodSync(join(bin, 'sha256sum'), 0o755);
    chmodSync(join(bin, 'curl'), 0o755);
    const r = spawnSync('sh', [script], { env: { PATH: `${bin}:/usr/bin:/bin` }, encoding: 'utf8' });
    assert.equal(r.status, 0, r.stderr);
    assert.doesNotMatch(r.stderr, /curl ran/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
