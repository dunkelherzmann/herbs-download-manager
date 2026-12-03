# Android: one repository with the desktop app, or a separate project sharing the extension?

*Prime Directive, mode 4 (a choice), 2026-12-03.* Herbert's words: "use prime directive to eval if this fork can be
pushed/merged with the main app or if it should be kept separte while only sharing the browser extension".

**Recommendation: one repository.** Android becomes the fourth host folder (`android/`, beside `macos/`, `linux/`,
`windows/`) of `dunkelherzmann/herbs-download-manager`, with one `core/`, one `extension/` and one set of trackers.
**Carried out (2026-12-03):** Herbert's yes ("sanitize the local repo, get rid of anything unnecessary or private and
then push/merge/commit to the main apps repo as you said"). The desktop's main was merged into the fork (6 conflicts
resolved, the desktop's duplicate tracker entries folded into the fork's ones with their Mac, Linux and Windows boxes),
the finished GeckoView spike (`android/spike-gecko`) removed, and the history rewritten without
`design/android/inspiration/` and the mockup PNGs rendered from SVGs (`.gitignore`), then joined to the desktop
repository through a pull request.

## Criteria (written before the work)

1. What the Android app needs from the desktop repository, measured, not assumed.
2. Whether merging breaks or slows the desktop's build, checks (`scripts/check.sh`, `build.yml`), release
   (`scripts/release.sh`), version number (`scripts/version.sh`) or extension rule.
3. His rules: one set of trackers per project with a box per platform (rule 14); nothing that adds cost; installs
   (rule 4); nothing published without his yes.
4. What each option costs to set up and to keep, and the steps to carry out the one chosen.

## Evidence

Commands run in `~/Projects/herbs-download-manager-android` on 2026-12-03 after `git fetch upstream` and
`git fetch local-desktop`.

**Divergence.** Merge base `66f1b81` (2026-11-30, desktop #87). `git rev-list --left-right --count main...upstream/main`:
**250 ahead, 6 behind** (the fork: 145 commits on 12-02 and 105 on 12-03; the desktop: 6 on 12-03, three of them
copies of the fork's extension). What the fork changed (`git diff --numstat 66f1b81 main`, by top folder):

| Folder | Files | Lines +/- | Whose |
|---|---|---|---|
| `android/` | 90 | +17,374 | Android only (Kotlin, Gradle, scripts; 2.5 GB on disk is the untracked Gradle build) |
| `design/` | 167 | +4,430 (84 binary) | Android mockups: 20 MB of PNGs, 2 MB of SVGs |
| `core/` | 24 | +1,322 −62 | shared: app Trash (`manager/app_trash.rs`, 510 lines + 383 of tests), `trash.rs`, Android certificates in `http.rs`, `test_crate_dir()`, Dailymotion master playlist, time-left rounding, preview temp files |
| `ffi/` | 3 | +166 −16 | shared: Kotlin bindings (`uniffi.toml`), `cdylib` added |
| `extension/` | 3 | +256 −28 | shared: 1.41–1.44 (helper placement, hiding, Reddit) |
| `tools/hd-mock`, `tests/` | 18 | +402 | test pages for the in-app browser |
| `enhancements.md`, `bugs.md`, `SPECIFICATION.md`, `docs/`, `CLAUDE.md` | 6 | +506 −4 | trackers already use Android boxes beside Mac/Linux/Windows ones |

**Android needs the core, not only the extension.** `android/scripts/build-core.sh` builds `hd-ffi` for Android and
the app calls the engine through UniFFI; Gradle's `browserAssets` copies `../../extension` straight into the APK
(`android/app/build.gradle.kts:39-62`). "Sharing only the extension" would leave the Android app with a copy of the
engine of its own.

**The extension already drags the core with it.** The desktop's 1.43 sync (`46378f2`, "sync 1.43 from the Android
fork") had to re-implement the fork's core change for Dailymotion's master playlist by hand in `core/src/control.rs`,
then a reviewer fix followed on the desktop only (`789d6fd`, 16 MB limit). `git cherry` finds no desktop equivalent
of the fork's `476d2dc` (Dailymotion), `ff995a6` (time left never reads 0 s) or `9501fd3` (previews' temp files):
two implementations of the same feature already exist, and desktop fixes are stuck in the fork. A trial merge of
`upstream/main` into the fork (scratch worktree, aborted) conflicts in 6 files: `core/src/control.rs`,
`core/tests/control.rs`, `enhancements.md`, `bugs.md`, `SPECIFICATION.md`, `design/reviews.md`. Small today; it grows
with every sync by copy.

**The desktop's builds are not hurt.** The fork's core changes are mostly behind `cfg(target_os = "android")`
(`trash` crate, `http.rs`'s certificates, `trash.rs`) or plain additions; two reach the desktop on purpose, each with
tests: time left rounds up (`manager.rs`, `div_ceil`) and the delete path goes through `Manager::trash` (the app's own
Trash when set, the system's otherwise). `Cargo.lock` and `.gitignore` changed by a line or two; the workspace's members are unchanged
(`Cargo.toml`: core, ffi, hd-mock, uniffi-bindgen; `android/` is Gradle, outside cargo). `cargo test --workspace
--no-run` on the fork's main (`47f85aa`) compiles on the Mac (exit 0; compile only, the tests weren't run). `build.yml`, `check.sh` and `release.sh` need no
change: they never look in `android/`; release files are the Mac zip, the Linux Flatpak, the two Windows files and the
extension zip (`release.sh:110`), so no APK is published until he asks. `check.sh`'s extension rule (a change raises
the manifest version, and only a real change) is the same rule in both copies today. Not checked: `scripts/check.sh`
on Linux and Windows for the fork's main (it runs when the first PR is made, step 4 below).

**Cost.** The repository is public (`gh api …/herbs-download-manager --jq .private` → `false`), so Actions minutes are
free; no Android job is needed in `build.yml` (the Android tests run on the Mac's emulator, `android/scripts/test-app.sh`),
and one could be added later at no cost. A separate repository would be free only if public too.

**What must not be published.** `design/android/inspiration/facebook-top-bar-size.png` is a picture of his Facebook
notifications with other people's names and faces; `design/android/inspiration/edge-android-home.png` is Microsoft's
store artwork. Both are in the fork's history (`git log --all -- design/android/inspiration`), so a push of the
history publishes them even if a later commit deletes them. Nothing else personal found
(`git grep` for his address, phone numbers, `password =` in `android/`, `tools/`, `docs/`: none; the other screenshots
are emulator shots of test pages and Wikipedia). His name is in the app's id (`com.herbertcisneros.herbsdownloadmanager`)
and in the commits' author line, as in the desktop repository already.

**Side effects of one repository.**
- Version: `version.sh` counts commits on main since `VERSION` changed, so taking the fork in raises the desktop's
  number by about 250 at once, and every Android-only merge raises it again. Harmless (one number for the product,
  as Linux-only and docs-only merges already do), but rule 4 would then call for new desktop installs that differ
  only in their number.
- Size: the repository is 3 MB on GitHub; the Android mockups add 22 MB (20 MB of it PNGs). The desktop keeps no mockups in git
  (`design/` on `upstream/main` is one 590-byte file).

## The options

| | A. One repository (recommended) | B. Separate repository, extension shared | C. Stay a local fork (today) |
|---|---|---|---|
| Core | one; Android changes get the desktop's checks | a copy, or a submodule pinned to a desktop commit (core changes still land in the desktop repo first) | one, until each sync |
| Extension | one folder; the APK takes it at build | submodule, subtree or copy with a check | copied by hand (done twice in a day: 1.43, 1.44) |
| Trackers (rule 14) | one set, platform boxes (as the fork already has) | two sets; shared items (extension, core bugs) live in both | one set in the fork, Desktop boxes ticked by hand upstream |
| Setup | history scrub, one merge of 6 conflicts, a PR | new repo, split history, submodule tooling, two CI setups | none |
| Keep | Android PRs run desktop checks (core touched) | every core or extension change crosses two repos | every sync re-implements by hand; divergence grows |
| Cost | none (public repo) | none if public; Actions cost money if private | none |
| Publishes the Android app | yes, when pushed | yes, when pushed | no |

**Why A:** the Android app is a host over the same engine, exactly as `linux/` and `windows/` are, and the work the
desktop and Android share is mostly the core plus the extension, never the extension alone. B splits one product's
trackers against rule 14 and keeps the hand-copying that has already produced two implementations of one feature.
C is the right state until he wants the Android app public, not a lasting one.

## Steps to carry out A (each waits on the step's own yes where marked)

1. **Now, local, no yes needed:** merge `upstream/main` into the fork on a branch, resolving the 6 conflicts (keep the
   desktop's reviewer fix `789d6fd` in `control.rs`, the fork's tests too), and keep merging upstream each time the
   desktop moves, so the gap never grows.
2. **Before any push:** move `design/android/inspiration/` out of git (to `.investigation/`, already untracked) and
   rewrite the fork's history without it: `git filter-repo --path design/android/inspiration --invert-paths` on a
   fresh clone, checked with `git log --all -- design/android/inspiration` (empty). The rewrite gives all 250 fork commits new
hashes: tracker lines and notes that cite a fork commit by hash (in this fork's trackers, and any desktop note naming
one) are updated in the same step. Decide the mockups' PNGs: keep the
   SVGs and `render.sh` in git and render PNGs locally (22 MB less), or keep both.
3. **Rule changes to make with the merge:** Android-only merges skip the desktop installs of rule 4 (install only when
   `core/`, `ffi/`, `extension/`, `macos/`, `linux/` or `windows/` changed); `check.sh` unchanged; `CLAUDE.md` loses its
   "local fork" section and points Android work at `docs/agents/android.md`.
4. **His yes to publish the Android app**, then: the core and ffi changes first as their own PR to the desktop
   (cfg-gated, they carry the desktop fixes stuck in the fork), checked with `scripts/check.sh` on all three machines
   and `gh pr checks`; then `android/`, `design/android/`, `tools/hd-mock` pages and the tracker entries as a second PR.
   After both merge, `~/Projects/herbs-download-manager-android` becomes a plain worktree area of the one repository
   (or is retired), and the Desktop boxes of the extension entries are ticked once each desktop has 1.44.

If he prefers B anyway: a public repository `herbs-download-manager-android` with the desktop repository as a git
submodule at `desktop/` (Gradle reads `desktop/extension`, cargo-ndk builds `desktop/ffi`), Android-only trackers, and
every core or extension change made as a desktop PR first, then the submodule moved.
