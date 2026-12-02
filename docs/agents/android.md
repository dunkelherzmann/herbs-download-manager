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
- **Pictures of the notification shade** (`ShotsTest.shade`, UiAutomator): the progress notification is redrawn twice
  a second, so a found view goes stale (`StaleObjectException`): search again in a `for` loop with `break`
  (`return@repeat` only skips a round, and ten slow shade searches let the downloads finish before the picture). A speed
  limit in Settings keeps them running. Check which pictures a run made before reading them.
- **Background downloads**: `DownloadService.kt` (the specialUse foreground service, `Background` keeps its
  notification; `AppModel.refresh()` calls `Background.update`). Its notifications have groups of their own: Android
  bundles an app's ungrouped ones and folds the progress under Finished. Its channel is default importance without
  sound: a low one puts it folded under "Silent".
- **Android 16's bar of segments in a notification (open)**: `Notification.ProgressStyle` with 12 segments (83/84 long,
  green/blue/translucent or opaque grey, sum 1000, `setStyledByProgress(false)`) drew as one full plain bar on the
  hdm-test emulator, with or without text, buttons, ongoing or repeated posts; 3 segments (400/100/500) drew right.
  The posted extras were valid (`android.progressSegments`, `progressMax` 1000). AOSP main has no width rule that
  explains it. So the notification uses the plain bar; the segment code is in commit 5be4888 (`barRuns`).
