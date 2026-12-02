# GeckoView spike (2026-12-02)

A throwaway app proving the in-app browser's engine: GeckoView 161 with uBlock Origin 1.77.4 (the Mozilla-signed
`.xpi` from github.com/gorhill/uBlock releases, installed from the APK's assets with `WebExtensionController.install`)
and a built-in scanning extension of ours (`assets/scan/`, webRequest, talking to the app through GeckoView's native
messaging). Results in the `hdm-test` emulator (Android 16) against a local page:

- The scanner saw every request with its type: the page, `index.m3u8` (application/x-mpegurl), `s0.ts`
  (video/mp2t), `clip.mp4` (video/mp4, kind "media").
- With uBlock Origin, the page's two ad scripts (googlesyndication, doubleclick) never reached the network; in the
  control run without it (`--ez noubo true`) they and two more ad requests loaded.
- A download the page starts reaches the app through `ContentDelegate.onExternalResponse` with its headers
  (Content-Disposition, Content-Length, Content-Type).
- APK size (arm64 only): 104 MB with native libraries compressed, 209 MB with them stored.

Run: `adb install app/build/outputs/apk/release/app-release.apk`, then
`adb shell am start -n org.herbsdownloadmanager.spike/.MainActivity --es url URL` and `adb logcat -s HDMSCAN`.
The `.xpi` and the build output aren't kept in git.
