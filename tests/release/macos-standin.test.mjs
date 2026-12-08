// .github/local-check/macos.sh stands in for build.yml's macos job when GitHub gives it no runner (pr-land.sh runs it
// on the Mac and counts the pass), so it must run every build and test step the job runs.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const read = (p) => readFileSync(new URL(`../../${p}`, import.meta.url), 'utf8').replaceAll('\r\n', '\n');

test('the stand-in runs the macos job\'s build, test and clippy steps in its order', () => {
    const job = read('.github/workflows/build.yml').match(/^  macos:\n([\s\S]*?)(?=^  \S)/m)[1];
    // The runner's own setup (its Rust target and picture tolerance) isn't part of the check.
    const steps = [...job.matchAll(/^(?:      - |        )run: (.*)$/gm)].map((m) => m[1].trim())
        .filter((c) => !c.startsWith('rustup ') && !c.startsWith('printf '));
    assert.deepEqual(steps, ['app/scripts/build-mac.sh', 'scripts/test.sh', 'cargo clippy --workspace --all-targets']);
    const script = read('.github/local-check/macos.sh');
    const commands = script.split('\n').filter((l) => steps.includes(l));
    assert.deepEqual(commands, steps);
    assert.match(script, /^set -eu$/m);
});
