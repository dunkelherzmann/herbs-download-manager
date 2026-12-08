// scripts/check.sh builds through sccache (RUSTC_WRAPPER) on the Mac, Linux and Windows when it is installed there
// (trial T25), so a cold build folder (a new Cargo.lock's, or one the disk cap removed) takes its dependencies from the
// machine's shared compiler cache, and each machine's log shows the cache's hits. Without sccache the run builds as
// before.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { fileURLToPath } from "node:url";

const text = fs.readFileSync(fileURLToPath(new URL("../../scripts/check.sh", import.meta.url)), "utf8");

test("each machine's cache has a size that keeps its disk above the warn line", () => {
    assert.match(text, /^SCCACHE_GB_MAC=30$/m);
    assert.match(text, /^SCCACHE_GB_LINUX=10$/m);
    assert.match(text, /^SCCACHE_GB_WINDOWS=20$/m);
});

test("Linux builds through sccache when it is installed, and its log shows the hits", () => {
    assert.ok(text.includes(
        "CARGO_TARGET_DIR=\\$HOME/.cache/$TARGET && if command -v sccache >/dev/null; then export RUSTC_WRAPPER=sccache "
        + "SCCACHE_CACHE_SIZE=${SCCACHE_GB_LINUX}G; sccache --zero-stats >/dev/null; fi && $CARGO_RUN\""), "no sccache on Linux");
    assert.ok(text.includes("\"(\\$HOME/.cargo/bin/sccache --show-stats 2>/dev/null | grep -E '$SCCACHE_STATS' | sed 's/^/sccache: /' || true); "
        + "cd ~/Projects/herbs-download-manager && git worktree remove --force /tmp/$DIR\""), "no stats in the Linux log");
});

test("Windows builds through sccache when it is installed, and its log shows the hits", () => {
    assert.ok(text.includes("set CARGO_TARGET_DIR=%USERPROFILE%\\\\.cache\\\\$TARGET&& "
        + "(if exist %USERPROFILE%\\\\.cargo\\\\bin\\\\sccache.exe set RUSTC_WRAPPER=sccache)&& "
        + "(if exist %USERPROFILE%\\\\.cargo\\\\bin\\\\sccache.exe set SCCACHE_CACHE_SIZE=${SCCACHE_GB_WINDOWS}G)&& "
        + "(if exist %USERPROFILE%\\\\.cargo\\\\bin\\\\sccache.exe sccache --zero-stats >nul)&& $CARGO_RUN\""), "no sccache on Windows");
    assert.ok(text.includes("\"(%USERPROFILE%\\\\.cargo\\\\bin\\\\sccache --show-stats 2>nul | findstr /b $SCCACHE_FINDSTR)& "
        + "cd /d %USERPROFILE%\\\\Projects\\\\herbs-download-manager"), "no stats in the Windows log");
});

test("the Mac builds through sccache when it is installed, keeps the build's exit status, and logs the hits", () => {
    assert.ok(text.includes("in_slot mac 6 env SCCACHE_GB=$SCCACHE_GB_MAC SCCACHE_STATS=\"$SCCACHE_STATS\" sh -c '"
        + "if command -v sccache >/dev/null; then export RUSTC_WRAPPER=sccache SCCACHE_CACHE_SIZE=${SCCACHE_GB}G; sccache --zero-stats >/dev/null; fi; "
        + "app/scripts/build-mac.sh && scripts/test.sh && cargo clippy --workspace --all-targets 2>&1; s=$?; "
        + "if command -v sccache >/dev/null; then sccache --show-stats | grep -E \"$SCCACHE_STATS\" | sed \"s/^/sccache: /\"; fi; exit $s'"),
        "no sccache on the Mac");
});

test("the stats shown are the requests, hits, misses and the cache's size", () => {
    assert.match(text, /^SCCACHE_STATS='\^\(Compile requests\|Cache hits\|Cache misses\|Cache size\|Max cache size\)'$/m);
    assert.match(text, /^SCCACHE_FINDSTR='\/c:"Compile requests" \/c:"Cache hits" \/c:"Cache misses" \/c:"Cache size" \/c:"Max cache size"'$/m);
});
