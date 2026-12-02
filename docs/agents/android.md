# Android notes for agents

- **Toolchain on the Mac** (installed 2026-12-02): JDK 21 (`brew install openjdk@21`), the Android SDK in
  `~/Library/Android/sdk` (platform 36, build-tools 36, NDK 28.2.13676358, emulator, platform-tools, cmdline-tools),
  `cargo-ndk` (`cargo install cargo-ndk`; it isn't in Homebrew) and the Rust targets `aarch64-linux-android` and
  `x86_64-linux-android`. Source `android/scripts/env.sh` before any Android command: Homebrew's
  `android-commandlinetools` look in an SDK folder of their own (`/opt/homebrew/share/android-commandlinetools`), so
  only the tools inside `~/Library/Android/sdk` are used.
- **Emulator**: `android/scripts/emulator.sh` starts the headless arm64 emulator `hdm-test` (Android 16, Pixel 8; no
  window on the Mac's screen) and waits for its boot; `emulator.sh stop` shuts it down.
- **Core tests on Android**: `android/scripts/test-core.sh` builds `hd-core`'s tests for arm64, copies them and their
  sample files to `/data/local/tmp/hdm`, runs every one and exits 1 if any failed. Tests find their sample files
  through `hd_core::test_crate_dir()` (`HD_CORE_DIR` on the device): never `env!("CARGO_MANIFEST_DIR")` in a test.
  `cargo-ndk` drops cargo's JSON output, so the script finds the test programs by name; `adb shell` inside a
  `while read` loop needs `</dev/null` or it eats the list.
- **What the core does differently on Android**: no system Trash (`core/src/trash.rs` answers with an error; the app
  sets its own Trash folder with `Manager::set_trash_dir`), and no desktop browsers to register with (links come in
  through the share sheet).
- **UI stack**: not decided yet (egui or Jetpack Compose over UniFFI); the mockups are in `design/android/`.
- **Tests use the phone's real folders**: the list and the Trash in the app's internal storage, downloads on shared
  storage, which is another mount (`Base.kt`). With both on one mount the Trash's plain `rename` passed every test and
  failed on a phone (EXDEV), so the core copies across mounts (`core/src/manager/app_trash.rs`).
- **The test emulator is shared by sessions**: `test-app.sh` takes turns through a lock, but anything a run leaves on
  the phone is shared too. Set phone-wide state (light or dark: `cmd uimode`) inside the test, once the run holds the
  emulator, and put it back after; save pictures in a folder of the run's own (`shots.sh` passes `shotsDir`). Before
  this, another session's picture run switched the phone to light while ours waited, and our "dark" pictures came out
  light (2026-12-02). A run can wait 15 minutes or more for the lock: start it in the background.
