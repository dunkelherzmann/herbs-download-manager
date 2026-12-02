#!/bin/sh
# Builds hd-core for the Android app: the hd-ffi library for arm64 phones (cargo-ndk) and its Kotlin bindings
# (UniFFI), into android/app/build/core/. Writes the app's version for the core first (version.txt, read by
# core/build.rs), so About's "core" line matches the APK's versionName. Run by Gradle before every build.
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
. android/scripts/env.sh
OUT="$ROOT/android/app/build/core"
mkdir -p "$OUT/jniLibs/arm64-v8a" "$OUT/kotlin"
VERSION="$(sh scripts/version.sh)"
[ "$(cat version.txt 2>/dev/null)" = "$VERSION" ] || printf '%s\n' "$VERSION" > version.txt
# Symbols kept: UniFFI reads its metadata from them. The Android build strips the library it packs.
CARGO_PROFILE_RELEASE_STRIP=none cargo ndk -t arm64-v8a --platform 26 build --quiet --release -p hd-ffi
LIB="target/aarch64-linux-android/release/libhd_ffi.so"
cmp -s "$LIB" "$OUT/jniLibs/arm64-v8a/libhd_ffi.so" || cp "$LIB" "$OUT/jniLibs/arm64-v8a/libhd_ffi.so"
cargo run --quiet --release -p uniffi-bindgen -- generate --library "$LIB" --language kotlin \
    --out-dir "$OUT/kotlin" --no-format >/dev/null
