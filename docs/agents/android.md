# Android notes for agents

- **Shared core, desktop-only, Android-only** (2026-12-04: the two apps share a core, not a spec). Behaviour
  both apps have goes into `SPECIFICATION.md` Part I and into `core/`, `ffi/` or `extension/`, built once; what only
  the phone does goes into Part III and `design/android/layout.md`; desktop-only rules are Part II. A shared feature
  that needs to work differently on the phone gets its Android caveat in Part III (and the code behind
  `cfg(target_os = "android")` or in `android/`), never by bending the desktop's design, and a desktop rule (the 1:1
  look of Mac, Linux and Windows, Keep on Top, menus and shortcuts) never binds the phone.
- **Toolchain on the Mac** (installed 2026-12-02): JDK 21 (`brew install openjdk@21`), the Android SDK in
  `~/Library/Android/sdk` (platform 36, build-tools 36, NDK 28.2.13676358, emulator, platform-tools, cmdline-tools),
  `cargo-ndk` (`cargo install cargo-ndk`; it isn't in Homebrew) and the Rust targets `aarch64-linux-android` and
  `x86_64-linux-android`. Source `android/scripts/env.sh` before any Android command: Homebrew's
  `android-commandlinetools` look in an SDK folder of their own (`/opt/homebrew/share/android-commandlinetools`), so
  only the tools inside `~/Library/Android/sdk` are used.
- **Compile before a test run**: `android/scripts/compile.sh` builds the app and its tests and prints only the
  Kotlin errors; run it before `test-app.sh`, whose compile error comes after the wait for the shared emulator. It takes minutes: run it in the background with its output in a log, never in the foreground (a foreground
  compile blocked a session for 17 minutes and died with it, 2026-12-06). Thousands of "Unresolved reference" errors (`ComponentActivity`, `setContent`) mean a stale Gradle daemon,
  not the code: `./gradlew --stop` in `android/app`, then compile again (2026-12-03, a daemon from another worktree).
  `--stop` stops every Gradle daemon on the Mac, other sessions' builds and test runs too: run it only when no other
  session holds the emulator or Mac slot (`slot.py status`), or ask the Controller. A corrupt incremental cache ("Storage
  corrupted ... lookups.tab", after a rebase) needs only `rm -rf android/app/build/kotlin` in your worktree (2026-12-05).
- **Emulator**: `android/scripts/emulator.sh` starts the headless arm64 emulator `hdm-test` (Android 16, Pixel 8; no
  window on the Mac's screen) and waits for its boot; `emulator.sh stop` shuts it down. Stop it only that way (or
  leave it to the crew's emulator guard): the stop flushes the phone's disk (`adb shell sync`) first and returns once
  the emulator has exited (about 2 minutes on the Mac); killing it loses the phone's last seconds of writes. It runs in
  a session of its own, so a killed run (a stopped task) leaves it running for the next run (2026-12-06,
  `tests/guard/emulator-stop.test.mjs`). The emulator keeps the DNS of
  the network it booted on: when internet tests fail with "didn't load: at about:blank", compare netsimd's
  `--host-dns` with `scutil --dns`, and after the Mac changes networks restart it while holding the emulator lock.
- **The phone lane** (trial T22, 2026-12-08): my Pixel 10 (Android 17, arm64) on the Mac's USB is the
  default test device, and the Mac's emulator `hdm-test` is the fallback. `test-app.sh`, `test-core.sh` and `shots.sh`
  wait in slot.py's `android-any` (`android/scripts/slot-lane.sh`): the phone slot first, and the emulator slot when the
  phone is busy, off USB or hot (slot.py's `phone` command shows its state; its serial is in agent-queue's `phone.json`,
  never in this repo). slot.py sets `SLOT_LANE` and `ANDROID_SERIAL` for the lane it gives. `HDM_DEVICE=emulator` or
  `HDM_DEVICE=phone` asks for one lane. After a run that fell back to the emulator, `slot-lane.sh run` stops it
  when no other run waits for it (a run that asked for the emulator leaves it up). It's a test phone (2026-12-08): runs reinstall HDM there and wipe its
  data. I set it up for the tests: animations off, no screen lock, stay awake on power, charging limited to 80%
  (`settings get secure charge_optimization_mode` is 1, and `dumpsys battery` says `Charging policy: 2`). Change
  nothing else on it, and keep it on USB (Wi-Fi adb drops after reboots and network changes).
- **Main's Android tests after a merge** (trial T47, 2026-12-11): check.sh has no Android phase, and four tests stayed
  red on main for about 21 hours unnoticed. After land.sh lands a branch it runs `scripts/after-merge.sh SHA`, detached,
  and `android/scripts/main-android.py` queues one full `test-app.sh` on main when main changed, since the last landing it looked at
  (agent-queue's `main-android-herbs-download-manager.seen`), what they build or run (`android/`,
  `core/`, `ffi/`, `extension/`, `tools/hd-mock/`, `vendor/`, the Cargo files, `VERSION`, `scripts/version.sh` or
  `tests/features.scenario`). It waits in `android-any` as `--bg`, behind every branch's
  own run; at most one waits, and it tests the newest main once its slot comes. It runs in the locked worktree
  `~/Projects/wt-hdm-android-main` on the phone and `~/Projects/wt-hdm-android-main-emulator` on the emulator (never edit
  there): two runs at once in one worktree swapped each other's checkout and build, and the run named for daa375c ran
  3ada7a8's tests (2026-12-12). It writes its result to agent-queue's `main-android.json`, unless a newer main's
  result is already there;
  the setup's health.py shows RED "Android app tests fail on main SHA: TESTS" until a later main passes. Its log is
  agent-queue's `main-android-herbs-download-manager.log`.
- **Which device** (2026-12-08): outside the phone slot the scripts use only the test emulator (env.sh's `HDM_AVD`),
  whatever else adb lists. `HDM_DEVICE=phone` (the one phone attached) or `HDM_DEVICE=SERIAL` picks a phone instead,
  and the run then starts no emulator (`hdm_on_phone`). A script calls `hdm_device` before it uses the device: with
  none it stops, saying why (`tests/guard/android-device.test.mjs`). A test-app run on the phone has a lock of its own
  (`hdm-test-phone.lock`), so the phone and the emulator can each run one at a time.
- **Core tests on Android**: `android/scripts/test-core.sh` builds `hd-core`'s tests for arm64, copies them and their
  sample files to `/data/local/tmp/hdm`, runs every one and exits 1 if any failed. Tests find their sample files
  through `hd_core::test_crate_dir()` (`HD_CORE_DIR` on the device): never `env!("CARGO_MANIFEST_DIR")` in a test.
  `cargo-ndk` drops cargo's JSON output, so the script finds the test programs by name; `adb shell` inside a
  `while read` loop needs `</dev/null` or it eats the list. Each test program (about 210 MB) leaves the phone once it has run, and
  the folder when the script ends: kept, 33 of them filled the emulator's 6.7 GB (2026-12-08).
- **What the core does differently on Android** (Part III of the spec lists every caveat): HTTPS trusts Android's
  own certificates (`core/src/http.rs`), no system Trash (`core/src/trash.rs` answers with an error; the app
  sets its own Trash folder with `Manager::set_trash_dir`), and no desktop browsers to register with (links come in
  through the share sheet).
- **UI stack**: Jetpack Compose over UniFFI; the mockups are in `design/android/`.
- **Tabs and pushed screens** (layout.md [97–107], `design/android/phone/`): `ui/App.kt`'s `Ui` holds the tabs
  (`AppTab`: a home (`Screen.Main` for Downloads, tab 0, or `Screen.Web`) with the screens pushed over it in its
  `stack`, the tab that opened it, a restored web tab's saved address and Gecko state). `Ui.go` pushes every screen but
  Main, Browse and Web onto the tab in sight (one already in its stack comes back to the top), `Ui.pushed` is true while
  one is in sight, and `Ui.back` pops it. `Screen.Web(page, incognito)` is a web tab; its
  `Page` (`Browser.pages[page]`) is made when the tab is first shown, and `Browser.show` puts it in sight (the
  extension's active tab). Downloads and normal pages are saved to `<dataDir>/tabs.json` at every change and restored by
  the next `Ui` (pushed screens aren't, and an older build's non-page kinds are dropped); a blank tab (about:blank) is
  saved blank. The homes' bottom row and a pushed screen's ← are `ui/Bars.kt` (`TabScaffold`, `ButtonRow`, `NavigateUp`);
  the slots wrap `TooltipBox` in a weighted `Box`, since `TooltipBox` doesn't pass a `weight` on (the row drew one slot
  across the whole width). The main window's `Ui` lives for the process (`Ui.forMain`):
  turning the phone or a theme change makes a new activity, which takes the same tabs and live pages (a new `Ui` reloaded
  every tab and left the old pages, incognito ones too, running with no tab; reviewer, 2026-12-03). The share entry
  (`ShareActivity`) has no Ui: it hands the shared links to MainActivity, whose `Ui` is the only one. A test that means an
  app restart calls `Base.restartApp()` (no pages, `Ui.forget()`, a new window); `Base.recreate()` is a new window in
  the same process. Tests reach the tabs through `Ui.last` and the page in sight through `Browser.shown`; ☰'s
  grid tiles have `tile:NAME` tags, Tabs' rows `tab:TITLE` (`no-open-tabs` when none), ← `navigate-up`, Downloads' globe
  `browser-button`, the tab button `tabs-button` (a tap is `Ui.toggleTabs`, a
  hold `Ui.switchTabsMode`; the mode Tabs shows is `Ui.tabsIncognito`), Tabs' circles `tabs-close-all`, `tabs-new`,
  `tabs-leave` and `tabs-new-incognito`.
- **Test pages for the browser's own features**: `tools/hd-mock/browse/features.html` places a link over the top 40%
  of the view and a `<select>` over 50–70%, so BrowseTest long-presses and taps them by position (`geckoOnScreen`),
  and holds "needle" three times for Find in Page, and a `target=_blank` link over 70–85% for the new-tab test. Tap the page
  only after its layout has settled (a keyboard going away resizes the view) and again if a tap didn't land; Find
  scrolls the page to its matches, so press by position before it. Gecko reads `geckoview-config.yaml` (the test sites'
  names) once as it starts: write it in a `@BeforeClass`, never mid-class.
- **Tests use the phone's real folders**: the list and the Trash in the app's internal storage, downloads on shared
  storage, which is another mount (`Base.kt`). With both on one mount the Trash's plain `rename` passed every test and
  failed on a phone (EXDEV), so the core copies across mounts (`core/src/manager/app_trash.rs`).
- **The Linux worker's emulator** (2026-12-06; the Mac's one emulator was the crew's bottleneck): `test-app.sh --on
  linux …` and `test-core.sh --on linux` (`android/scripts/on-worker.sh`) take the `emulator-linux` slot and then the
  `linux` slot, so no `check.sh` or mutants build runs beside the emulator (with one beside it, BrowseTest's real
  sites stayed at about:blank, still loading; 2026-12-07), then through
  Master Control (`mc-exec`) test this checkout's commit, sent over the local network (`scripts/send-commit.sh`; no push needed), in
  `~/.cache/hdm-android-run` on Linux, a worktree of its clone kept between runs so Gradle and cargo build only what
  changed, and exit as the run there exits; its log comes back as `android/app/build/test-app-linux.log`. It reads the checkout's commit only once its slot is granted, so a commit made while the run waits in the queue is the one tested: commit nothing to that branch until it starts, and run a red proof (the test on main's code) from a branch and worktree of its own (2026-12-07). A run killed on the Mac stops its job there too: each run keeps a record of its exact command in `~/Library/Application Support/hdm-on-worker/<machine>` (state, not cache, so a purge of `~/Library/Caches` can't lose it), and the next run on that machine stops a leftover's job by that command before it starts (2026-12-07). There
  `env.sh` picks `~/Android/Sdk` (platform-tools, emulator, cmdline-tools 24 (10.0 knew no `pixel_8`), build-tools
  36, NDK 28.2.13676358, the android-36 google_apis x86_64 image), Ubuntu's JDK 21 and the x86_64 ABI (`HDM_ABI`: `build-core.sh`, `test-core.sh` and the
  app's `abiFilters` follow it; arm64 stays the default everywhere else) and its own AVD `hdm-test`, a Pixel 8 like the
  Mac's that `emulator.sh` makes the first time (KVM; not the crew's 320x640 `crew-test`, too small for the tests),
  drawn on the host's GPU (`HDM_EMU_ARGS=-gpu host`: on the CPU renderer, lavapipe, BrowseTest ran 37 minutes at a
  load of 13-16 and its full-screen test timed out; on the GPU, 17 minutes at 3-5; `emulator.sh` restarts, flushed,
  one left running without those arguments by a run from an older branch); `cargo-ndk` and the `x86_64-linux-android` target are in `~/.cargo`. One `mc-exec` lasts at most an hour:
  split a longer run by class. Pictures (`shots.sh`) and the release-build check stay on the Mac's arm64 emulator,
  as phones are arm64.
- **The Windows worker's emulator** (2026-12-06): `test-app.sh --on windows …` and `test-core.sh --on windows` work as
  on Linux, in the `emulator-windows` slot. Windows' shell is `cmd`, so `on-worker.sh` hands the run to Git's `sh`
  (`C:\Program Files\Git\bin\sh.exe`) as base64, past `cmd`'s quoting; the Mac holds the slot, so the run there takes
  none (`SLOT_HELD=1`), and its log comes back from `%TEMP%`. There `env.sh` picks the SDK in
  `%LOCALAPPDATA%\Android\Sdk` (cmdline-tools 24, build-tools 36, NDK 28.2.13676358, the android-36 google_apis x86_64
  image), the JDK 21 that `JAVA_HOME` names, x86_64 (WHPX), the crew's AVD `crew-test` (a Pixel 7, 1080x2400 at 420
  dpi), `python` for `python3` (Windows' `python3` is the Microsoft Store's stand-in) and `-gpu host -memory 4096`
  (`HDM_EMU_ARGS`). With 2 GB the phone swapped and Android killed GeckoView's tabs, so 41 of BrowseTest's 62 tests
  waited on pages that never loaded; with software drawing (`swiftshader_indirect`, `swangle`) the phone's renderer
  hung within half an hour and stayed hung; with both changed BrowseTest ran 62 tests in 34 minutes and the whole
  suite 193 in 41 (2026-12-08). Without `pgrep` there, `emulator.sh` keeps the arguments it started the emulator with in
  `~/.cache/emulator-crew-test.args` and restarts one started with others, and waits through `tasklist` until a
  stopped emulator's process has gone. On every machine a phone it finds running must give a screenshot within 30 s,
  or it is restarted once. `emulator.sh` finds its AVD with `emulator -list-avds` (`avdmanager` is a `.bat` there), and
  `fetch-ubo.sh` takes `sha256sum` (Git's `sh` has no `shasum`). `cargo-ndk` and the `x86_64-linux-android` target are
  in `%USERPROFILE%\.cargo`. A first build there takes about 10 minutes. Git's `sh` rewrites an argument that looks
  like a path for a Windows program, so `env.sh` wraps `adb` with `MSYS_NO_PATHCONV=1`: without it `/data/local/tmp/x`
  reached adb as `C:/Program Files/Git/data/local/tmp/x`, and the push of `core/tests/media` ran 24 minutes, then adb
  died of `bad_alloc`. A file pushed from Windows has no execute bit, so `test-core.sh` makes each test program
  executable on the phone. `test-core.sh --on windows` takes about 2 minutes once built.
- **The fastest free emulator** (2026-12-07): `test-app.sh --on any …` and `test-core.sh --on any` wait in slot.py's
  `emulator-any`, which ranks the Mac's emulator, `emulator-linux` and `emulator-windows` by their measured time on
  the same 25 tests (`slot.py speed`), skips a lane whose machine is down and gives the top commission first pick.
  For a worker's lane it also holds that machine's `linux` or `windows` slot, so the run takes no slot of its own
  (`on-worker.sh any`, `SLOT_LANE` names the lane it got): a nested `slot.py run linux` would wait on its own run.
  `android/scripts/pick-lane.py` looks first: the Mac's emulator when its slot is free, else the fastest worker whose
  emulator and build slots are both free (taken together), else `emulator-any`, so a free Mac emulator wins over a worker
  whose `linux` slot has check.sh runs waiting (2026-12-08).
  Use it for any run
  that needs no Mac-only pictures; plain `test-app.sh` stays on the Mac (pictures, the release-build check, and the
  worker's own inner run, which must never pick a lane again).
- **A hung test on a worker poisons the next run there** (#208, Windows `crew-test`, 2026-12-07): when a test hangs,
  `mc-exec` kills the run after its hour, but the emulator's instrumentation keeps running, so the next `test-app.sh`
  run on that worker (even on main) runs no test and times out too. Before trusting a comparison run, read the
  logcat timestamps in its result folder, and first stop that worker's emulator with `emulator.sh stop` while holding
  its slot. On Windows a run killed at the hour also went on itself (#267, 2026-12-08): Master Control's
  `taskkill /T` follows Windows' parent links, which Git's `sh` breaks, so Gradle and the tests ran on unseen. There
  `on-worker.sh` now has the run end itself first, under Git's `timeout` (`HDM_RUN_LIMIT`, 3300 s), which stops its whole
  process group, Windows programs too; and each run stops the group the last one left in `/tmp/hdm-android-run.pgid`
  when it's still an Android test run.
- **The test emulator is shared by sessions**: `test-app.sh` and `prove-filter-updates.sh` take the `emulator` slot
  (`slot.py`, first come first served, `slot.py status` shows the queue; `check.sh` and `mutants.sh` take `mac`, `linux`
  and `windows` the same way), but anything a run leaves on
  the phone is shared too. Set phone-wide state (light or dark: `cmd uimode`) inside the test, once the run holds the
  emulator, and put it back after; save pictures in a folder of the run's own (`shots.sh` passes `shotsDir`). Before
  this, another session's picture run switched the phone to light while ours waited, and our "dark" pictures came out
  light (2026-12-02). A run can wait 15 minutes or more for its slot: start it in the background.
- **A run that ran no test fails** (2026-12-05): `test-app.sh` exits 1 when the emulator refuses the install (any
  `INSTALL_FAILED_*` in `build/test-app.log`, named in its last lines) or when the results hold 0 tests, whatever
  Gradle's status: a downgrade refused under a newer build said "0 tests" and exited 0 (#107). An app left by a run
  from a newer main (a higher version code) is uninstalled before the install, and the run says so; the run holds
  the emulator, so it's only an earlier run's leftover. `tests/guard/test-app.test.mjs` proves it with stand-ins.
- **Test filters built from test names**: match digits too (`[A-Za-z0-9]*`). A letters-only pattern cut
  `theHelpersPopUpSavesAWholeMp4AsItsSound` at `Mp`, so that test never ran and the run reported 18 of 19 without failing.
- **Proof pictures for a changed screen** (from pbakaus/impeccable, Apache-2.0, in our words): besides the usual light
  pictures, take one in night mode and one at font scale 1.3. First read both settings (`adb shell cmd uimode night`,
  `adb shell settings get system font_scale`), set them (`cmd uimode night yes`, `settings put system font_scale 1.3`)
  only while the run holds the emulator slot, and put both back after; with several devices attached, pass `-s
  SERIAL` to each. Each picture says whether the emulator or a real phone made it: gestures, refresh rate and speed need
  a phone. The Designer checks them against `design.md` conventions 15 to 17 (`~/.agents/library/owner-preferences/
  references/design.md`): text contrast at least 4.5:1 (3:1 for large text) in light and dark, touch targets at least
  48 dp with 8 dp between them, type in sp, errors that say what broke and what to do next, and busy states whose label
  stays readable and whose width stays put.
- **`ShotsTest` pictures**: the Compose test clock stands still, so a note's seconds never pass and an indeterminate
  bar shows no indicator: clear the note (`model.clearNote`) or advance `rule.mainClock` before the shot. `shots.sh`
  empties `android/app/build/shots` on every run: copy each run's pictures out before the next one.
- **The in-app browser** (Browse, `browser/` and `ui/BrowseScreen.kt`, `ui/FoundSheet.kt`): GeckoView 161 with uBlock
  Origin's signed `.xpi` (`android/scripts/fetch-ubo.sh` fetches it and checks its SHA-256; not in git) and the desktop
  extension (`extension/`) copied unchanged into the assets by Gradle's `browserAssets`, under a manifest made for
  GeckoView and with `src/main/browser/android.js` loaded first. android.js stands in for what GeckoView lacks (the
  downloads API's events, the right-click menu, `action`) and links the extension to the app: its `hdm` requests reach
  the core's `browser_message` (`control::handle_browser`: add, scan, feed, preview), and the app asks what the
  desktop list asks over the port `hdm_ui`. So a fix to the extension's finding or naming reaches Android at the next
  build. GeckoView's native-app names must be word characters and dots (`hdm-ui` is refused). A page's own downloads
  come through `ContentDelegate.onExternalResponse`, not the extension. The per-site ad-blocker switch turns uBlock
  Origin off and on around each page load (`Gecko.setAdBlocker`): an extension can't change uBlock Origin's trusted
  sites, and one page is in sight at a time, so the page in sight decides it for all (a known compromise of tabs). YouTube links in New Download open a page out of sight
  (`browser/YouTube.kt`, `HiddenPages`), muted, whose player youtube.js downloads from, as on the desktop.
- **History, Favorites and Incognito** (layout.md [47–53]): `browser/Places.kt` keeps History and Favorites as JSON in
  the list's data folder (`AppModel.places`; a test's new list starts empty). `Page` records a visit at
  `onLocationChange` and its title at `onTitleChange`, never for `hidden` or `incognito` pages. Incognito tabs are
  `Page(incognito = true)` (`usePrivateMode`); Leave (`Ui.leaveIncognito`, `Browser.leaveIncognito`) closes every one,
  has android.js delete the `firefox-private` cookie store, then closes the private session (Gecko's last private one, which drops its site data and cache). GeckoView keeps an add-on out of private
  sessions until `setAllowedInPrivateBrowsing` (Gecko.kt's `allowIncognito`, for both add-ons; it hands back a new
  `WebExtension`, so the message delegates go on that one). background.js asks for cookies without a store, so
  android.js answers from the private store while the page in sight is incognito. `BrowserHistoryTest` checks all of
  it on Wikipedia and MDN (needs the internet).
- **A tab's page can be stopped under it** (2026-12-03): Android kills the content process of a tab out of sight for
  memory (on hdm-test, MDN's tab while the Vimeo guide played). GeckoView then closes the session itself and calls
  `ContentDelegate.onKill` (`onCrash` for a crash); its chrome window closes, so the extension gets `tabs.onRemoved`
  (`isWindowClosing: false`) and background.js forgets the tab's list, while the app's tab still shows the page. `Page`
  keeps what the page found (`foundBefore`), stops asking the dead tab, and opens the session again when the tab is shown
  (`Page.revive`, from `Browser.show`; a reopened session reports about:blank before its address, ignored meanwhile).
  `BrowseTest.aTabWhosePageWasStoppedKeepsWhatItFound` sends the session GeckoView's `GeckoView:ContentKill` event
  (through its package-private `getEventDispatcher`): `about:crashcontent` loaded in the tab reads as another page, and
  in a session of its own it crashed another content process. Finding it: a probe in background.js recording `tabs.onUpdated`, `tabs.onRemoved` and
  each `setItems`, carried in the `state` reply and printed by the failing test.
- **Passwords on pages** (2026-12-03, my choice): no `autocompleteStorageDelegate` and no login prompts of the
  app's; the GeckoView sets its own `Autofill.Delegate` on the session and hands sign-in fields to Android's autofill
  service (the phone's password manager). Never set `session.autofillDelegate` ourselves: it would take them away.
  `BrowseTest.signInFieldsGoToThePhonesPasswordManagerNotTheApps` reads the fields' hints on GitHub's sign-in page.
- **GeckoView's place on screen** (2026-12-04): GeckoView passes its place to Gecko only from `gatherTransparentRegion`,
  which Compose's `AndroidView` host never calls, so Gecko thought the view began at the screen's top and every
  accessibility place was a status bar too high. `BrowseScreen.kt`'s `keepPlaceOnScreen` calls it after each layout
  of the window and on a session swap. A test reading a page's places through UiAutomator can trust them now
  (`BrowseTest.thePagesAccessibilityPlacesAreWhereItShowsThem`).
- **Touch in GeckoView**: `(pointer: coarse)` can answer false on the phone (W3Schools, MDN's frame, 2026-12-03) while
  `(hover: none)` is true with touch points: content.js takes either as a touch screen. A failed helper test prints the
  button's box, its touch state and what is under the tap (`hdm-probe` `helper`, `tap`).
- **Browser tests** (`BrowseTest`) open real sites' own pages with their real files (2026-12-03, "use real
  sites and not pseudo sites you serve": a page we served around a real player passed while the real site failed),
  so they need the emulator's internet: the University of Oregon's Vimeo and YouTube guides (players framed from
  another site), GNU Hello's release list, MDN (a frame of mdnplay.dev inside web components), Svelte's "Media
  elements" example (a sandboxed srcdoc frame), W3Schools' Tryit editor (a blank frame written with document.write)
  and its ads, Reddit (a video in a shadow root), Wikipedia (Desktop Site). hd-mock's pages (`tools/hd-mock/browse/`,
  on $L, a player on $M1) stay only where no public page shows the case signed out, each test's comment saying why: a
  guard (the page's cookie and Referer, a player's token: they answer 401 without it), Instagram's feed and stories,
  Facebook's stories, WhatsApp's files. A real page found later for one of those replaces it. A move to a real page
  must still fail on the fault it guards (check with the fault put back). ShotsTest's pictures of a loaded page use
  `browse/shots.html`, a page of their own with everything browser.svg draws: change it, not page.html, for a picture
  (cutting page.html to the guards left the pictures waiting for finds that never came, 2026-12-06). Real pages put their videos far down: the
  tests scroll to them as a finger does (`bringIntoView`, slow swipes near the view's edge), and place a video in a
  frame that can't see where it is (another site's, a sandboxed one) by its frame (`videoAt`, `hdm-player`'s
  `iframes`). The ad blocker's test reads whether a page's ad box shows through `hdm-probe`'s `css`. **The helper's button** (content.js's icon on a video) is tested with real taps:
  `tapTheHelper` taps the video (Gecko turns a tap into the mouse move the helper waits for), then the button where
  content.js's `place()` puts it (`helperAt`: level with the middle of what's on screen of the video, its near edge
  48 CSS px right of it, left when there's no room), placed through android.js's `hdm-player` (each video's `rect`, the page's
  `view` in CSS pixels) and the GeckoView's place on screen. Tap a video off its middle when the page or YouTube has
  a play button there. A phone's YouTube page sizes its `<video>` only once the player plays (`hdm-player` gives no
  usable `rect` before): start it with `YouTube.startPlayer` before reading the rect or tapping it (`ShotsTest.helperPictures`).
- **A real site can pass a test for the wrong reason**: phones get a different page (paulgraham.com sends Android a
  page without tables). Put the fault back once and see the test fail; when it doesn't, test on an hd-mock copy of
  the page and say why in the test's comment.
- **YouTube in the in-app browser** (2026-12-02): two things stood between a found video and a finished download.
  (1) On a phone YouTube's player doesn't start by itself (nor from a tap at the page's middle), and youtube.js
  downloads only once it has seen the player's own stream (`ready`; else "Play the video for a moment first").
  `YouTube.startPlayer` starts it through android.js's `hdm-play` (the player's `playVideo()`; muted out of sight,
  with its sound in sight unless Gecko refuses) and waits until `hdm-player` shows `currentTime` moving and
  `ready`: `look()` does it before it returns a Video, the Found sheet before it adds a YouTube item.
  (2) content.js's `base64()` failed every piece youtube.js passed over: in Gecko a content script's
  `new Uint8Array(pageBuffer).subarray()` throws "Permission denied to access property "constructor"" (the view
  lives in the page's compartment behind an Xray wrapper), its `catch {}` turned that into a refused ack, youtube.js
  stopped with no error, and the row stayed at Connecting, 0 bytes. The fix copies the buffer into the script's own
  array first; it is an `extension/` change (desktop Firefox has the same fault), so it goes to the desktop repo.
  How it was found: android.js read youtube.js's `__herbsDmTrace` and the page's `herbsDm*` messages from the MAIN
  world, and repeated content.js's steps in the ISOLATED world (`scripting.executeScript` without `world`), each
  step's error recorded.
  With that patch both YouTube tests pass (2026-12-02); without it they can't. A page `YouTube.look()` opened stays
  out of sight while its download runs (`Hidden.keepUntilDone`, which takes the app's model anew each round: a test's
  new list destroys the old core): BrowseTest closes such pages in `beforeLaunch`, or the next test's Browse never
  opened.
- **uBlock Origin keeps its filter lists current** (proved 2026-12-02 with `sh android/scripts/prove-filter-updates.sh LOG`,
  which turns on Gecko's HTTP log through a debug config file, opens Browse and searches the log): nine seconds after
  its install it fetched EasyList, EasyPrivacy, its own filters, unbreak, quick fixes, badware, Peter Lowe's list and the
  public suffix list from `cdn.jsdelivr.net/gh/uBlockOrigin/uAssetsCDN`, `ublockorigin.github.io` and
  `ublockorigin.pages.dev` (HTTP/2 200); later it checks again on its own schedule (`autoUpdatePeriod`, 37 s after
  each launch). Cosmetic filtering is proved by `BrowseTest.theAdBlockerBlocksAndHidesAndItsSwitchIsPerSite`; uBlock
  Origin applies no generic cosmetic filters to a bare IP address, so that test uses names mapped to the phone.
- **Pictures of the notification shade** (`ShotsTest.shade`, UiAutomator): the progress notification is redrawn twice
  a second, so a found view goes stale (`StaleObjectException`): search again in a `for` loop with `break`
  (`return@repeat` only skips a round, and ten slow shade searches let the downloads finish before the picture). A speed
  limit in Settings keeps them running. Check which pictures a run made before reading them.
- **Background downloads**: `DownloadService.kt` (the specialUse foreground service, `Background` keeps its
  notification; `AppModel.refresh()` calls `Background.update`). Its notifications have groups of their own: Android
  bundles an app's ungrouped ones and folds the progress under Finished. Its channel is default importance without
  sound: a low one puts it folded under "Silent".
- **Android 16's bar of segments in a notification**: `Notification.ProgressStyle` draws at most **10** segments on
  Android 16; with 11 or more it draws one full plain bar, as if the download were done (probed on hdm-test,
  2026-12-02; AOSP main's `MAX_PROGRESS_SEGMENT_LIMIT` says 15, the release doesn't). So `barRuns` cuts the file in
  tenths. A test reading the posted extras can't see this: check the shade's picture.
- **Tapping a notification in a test**: use `Base.sendAndWaitResumed(pendingIntent)`, not `send()` then a Compose
  query. MainActivity is singleTask, so the tap pauses and resumes it, and a query while it's paused throws "No compose
  hierarchies found" or crashes the app in `measureAndLayout` (2026-12-02; catching the exception alone wasn't enough).
- **Check a fix on the release build** (2026-12-04): my phone runs the release APK (not debuggable; not minified, R8 was never on), and four fixes
  that passed the debug tests on the emulator failed on my phone (the crash in Found on this page, Vimeo, YouTube,
  YouTube Music). Before calling an Android fix done, install the release APK on the emulator and try it on the real
  site the fix is for, not on a stand-in page.
- **Compose test traps**: `assertIsDisplayed` passes for a button with only a few pixels left in view (15 of 140 in a
  squeezed list, 2026-12-06): to prove it's in reach, compare its `boundsInRoot.height` with its `size.height`. a `testTag` on a child of a `combinedClickable` row is found only with
  `useUnmergedTree = true`. A Material tooltip left up makes `onAllNodes(isRoot())` fail with "No compose
  hierarchies": tap elsewhere and wait for its text to go before the next picture. Material3's `Badge` keeps its count
  `Text` for TalkBack even with `clearAndSetSemantics` on its modifier: wrap the Badge in a `Box` with
  `clearAndSetSemantics`, clear the Text too, and assert the node has no Text or ContentDescription. To scroll a
  `TopAlertDialog`, find its scroller with `useUnmergedTree = true` (the card is clickable, so its texts merge into
  it) and use the `ScrollBy` semantics action: a swipe on the list behind or on a text taller than the screen does
  nothing or fails with "Failed to inject touch input".
  On a real phone the soft keyboard can push a sheet's buttons out of sight, and `performClick` on an off-screen node silently does nothing, so a test green on the emulator fails there: call `inSight()` (Base.kt: `performScrollTo()` where the node scrolls) before tapping a sheet button (PR 322). New download's buttons are a fixed foot under its scrolling body, above the navigation bar (A3), so `performScrollTo()` on them fails with "no parent layout with a Scroll SemanticsAction".
- **Text cut off at large font sizes** (2026-12-05): a screenshot shows it; in a test set `Base.fontScale(2f)` and check
  each `TextLayoutResult` with `MainScreenTest.assertWhole`. Its `didOverflowWidth` says yes of whole words, so the
  lines' own widths are compared. Words picked with `Words.pick` mid-screen leave rows in the old language until
  `relaunch()`.
- **Debug pictures go stale**: the app's external files folder is wiped with the app, and a reinstalled app can't
  overwrite pictures an earlier install left in shared Download, so stale pictures read as new. Delete the folder over adb before each run, and check the clock in the picture.
- **Driving the emulator by hand**: hold `~/Library/Application Support/hdm-android/hdm-test-emulator.lock` (env.sh's `HDM_CACHE`; not `~/Library/Caches`, which a cleaner app empties) the way `test-app.sh` does (mkdir,
  and the pid of a `sleep` that holds it), and tap buttons by their label (`uiautomator dump`, its bounds), never by
  fixed coordinates.
- **The published APK and its key** (2026-12-17; the key of 2026-12-09 named me in its certificate and was replaced
  with the new app ID, which no old copy updates to anyway): `scripts/release.sh` builds `assembleRelease` on the Mac and
  publishes `Herbs-Download-Manager-<version>-Android.apk` only if it carries the certificate in
  `android/release-cert.sha256`. The key is `~/.config/herbs-download-manager/android-release.jks` (password in
  `android-release.password` beside it), on my Mac only; I keep its backup. Never copy either into the
  repository, a log, a message or a worker. A phone takes an update only from the key its copy was installed with, so
  a lost key means every phone must uninstall first. Where the key file is missing (the workers, GitHub) a release
  build takes the debug key: fine for a test, never for a phone that has the published app. On the Mac debug builds
  (the tests) carry the release key too, so a run on my phone installs over my copy and keeps its data. A copy
  signed with another key refuses the install (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`): on an emulator `test-app.sh`
  uninstalls it and tries once more; on the phone it stops and says so, and nothing is uninstalled. A branch from
  before this change builds with the debug key and is refused the same way: rebase it on main.
