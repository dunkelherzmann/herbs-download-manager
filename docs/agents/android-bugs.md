# Bugs of the desktop apps, sorted for Android

Generated 2026-12-02 from `bugs.md` (79 entries), brought up to date 2026-12-05 (107 entries: the 28 added since are
under "Entries added to bugs.md since"). Each bug is in exactly one of three groups. "Done on desktop" is `x`
when the bug's main box is ticked in `bugs.md`, `open` when it isn't.

1. **engine**: the fault or its fix lives in `core/`. Android gets the fix for free, because it builds the same core;
   what it needs is the core's test run on the device (`android/scripts/test-core.sh`). The column names the core test
   that covers it. Where the fix also touched the extension or an app screen, the cell says so: Android's own part of
   it belongs in group 2's kind of test.
2. **android-applies**: the bug is about a screen, a behaviour or the extension's job (finding a page's media, taking
   its downloads with the page's cookies and Referer) that the Android app will also have. Android needs its own test;
   the column says what it must check.
3. **desktop-only**: installers, title bars, Dock/tray, Win32, GNOME, Flatpak, Mac-only APIs, desktop browser
   registration. Nothing to test on Android; the column says why.

## 1. engine

| Bug | Done on desktop | Covering test |
|---|---|---|
| Core test: downloads of one file starting together get different names, flaky | x | `core/tests/engine.rs` `downloads_of_one_file_starting_together_get_different_names` |
| A slow mirror kept its connections when the others ran under 2.5 MB/s | x | `core/tests/mirrors.rs` `slow_connections_hand_their_ranges_to_a_faster_source` |
| A Facebook reel added from the extension's list didn't open (a piece of the video) | x | `core/tests/dash_download.rs` `one_file_per_quality_as_facebook_serves_reels` (extension part: never list a ranged piece, see group 2 tests) |
| A streamed film failed with "A piece of the stream failed: 403 Forbidden" | x | `core/tests/control.rs` `a_stream_whose_pieces_want_the_browser_downloads_as_the_browser_asked`; `core/src/media/download.rs` `a_refusal_says_when_the_link_expired_or_is_tied_to_an_address` |
| A YouTube video failed: pieces couldn't be joined (packed AAC; A/V drift; VP9 over H.264) | x | `core/tests/media_join.rs` `packed_audio_joins_the_video`, `sound_only_takes_packed_audio`; `core/src/media/mp4.rs` `each_fragment_starts_where_it_says` (the H.264 preference is in the extension) |
| Add Links' list couldn't be sorted (one ordering, `links::sort_order`) | x | `core/src/links.rs` `sorts_add_links_rows_by_each_column` (the screen's header click is Android's own) |
| Core test: a server that refuses extra connections failed on the macOS runner | x | `core/tests/engine.rs` `a_server_that_refuses_extra_connections_keeps_the_ones_it_accepted` (is the test) |
| The core's tests left scratch folders in the temp folder and filled the disk | x | no test found (the `Scratch` helper in `core/tests/common` is the fix; no test checks it) |
| A download with a bad main link stayed failed although it had a good mirror | x | `core/tests/mirrors.rs` `a_bad_link_with_good_mirrors_still_downloads`, `one_good_mirror_replaces_a_bad_link`; `core/tests/manager.rs` `a_mirror_that_served_the_file_replaces_a_dead_link` |
| A stream failed with "403 Forbidden … ties the stream's link to the browser's network address" (IPv6/IPv4) | x | `core/tests/address_family.rs` `a_refusal_over_one_family_is_asked_again_over_the_other_and_remembered` (and the other two in that file); Referer/headers part: `core/tests/control.rs` `a_stream_whose_player_sent_no_referer_goes_without_one` |
| A stream kept failing although a working mirror was added; Make Main Link did nothing | x | `core/tests/stream_download.rs` `a_stream_whose_link_fails_comes_from_its_mirror` |
| The animeav1 / zilla-networks stream still failed with 403 after extension 1.22 | x | `core/tests/control.rs` `a_stream_whose_player_sent_no_referer_goes_without_one` (the "isn't running" line is a desktop list detail) |
| The zilla-networks stream still failed with 403 after extension 1.23 (fetch headers) | x | `core/tests/control.rs` `a_stream_whose_pieces_want_the_players_fetch_headers_gets_them` |
| YouTube videos no longer download (SABR); YouTube support through the extension | x | `core/tests/feed_download.rs` `a_fed_stream_is_joined_from_the_pieces_the_browser_sends`; `core/src/media/youtube.rs` tests (the player protocol itself is the extension's `youtube.js`: Android's in-app browser must speak it) |
| The Connections and Mirrors columns showed nothing useful (blank, "0 / 1") | x | `core/tests/manager.rs` (`connections_text`, `mirrors_text` asserted at lines 74 to 93); `core/tests/stream_download.rs` (live and done rows); `core/tests/feed_download.rs` ("1", "1 of 1") |
| Core test: a paused stream continues with the pieces it has, flaky | x | `core/tests/stream_download.rs` `a_paused_stream_continues_with_the_pieces_it_has` (is the test) |
| The schedule test failed just before midnight | x | `core/tests/schedule.rs` `the_schedule_starts_and_stops_the_queue_and_says_when_its_done` (is the test) |
| A running download's count stands still while a speed limit holds it back | x | `core/tests/manager.rs` `a_limited_download_s_count_moves_while_it_runs` |
| The name-in-use question says "Trash" on Windows (core's message, `TRASH` constant) | x | `core/tests/control.rs` (asserts `hd_core::manager::TRASH` in the remove message); Android has its own Trash folder, so its wording is an app matter |
| A streaming page the browser extension handles finds no video when its link is pasted | x | `core/tests/page_scan.rs` `a_scan_finds_what_players_hide` (the out-of-sight player run is the platform's web engine: on Android a WebView) |
| Core test: an early download is adopted in another folder without fetching again, flaky on Windows | x | `core/tests/manager.rs` `an_early_download_is_adopted_in_another_folder_without_fetching_again` (is the test) |
| Core test: make_main_link_keeps_what_was_downloaded fails now and then on Windows | x | `core/tests/manager.rs` `make_main_link_keeps_what_was_downloaded` (is the test) |
| `url` 2.5.8 has a known vulnerability, RUSTSEC-2026-0592 | x | no test found (checked by the `cargo audit` step of `scripts/check.sh`) |
| Servers were told the app was version 0.1.0 | x | `core/tests/said_version.rs` `servers_are_told_the_version_this_was_built_as` |

**On the phone** (2026-12-02): `sh android/scripts/test-core.sh` runs all of `hd-core`'s test programs (the library's
and the 18 in `core/tests`) on hdm-test and passes, `said_version` included. It failed there until the script also
copied `version.txt` (written by `build-core.sh`, compiled in by `core/build.rs`) to the phone: without it the test
expected VERSION's `0.1.0+dev` while the build said `0.1.401`. Before 4d701bc the script read an `echo`'s status, so
every run said "passed".

## 2. android-applies

| Bug | Done on desktop | What the Android test must check |
|---|---|---|
| TikTok videos showed no picture or length in the extension's list | x | The in-app browser's list previews a media item asked for as the page would: the site's cookies and the page as Referer |
| About showed version 0.1.0 on Linux and Windows | x | About shows the app's real version (not the crate's 0.1.0); the build writes it for the core |
| An embedded player's stream (`/m3u8/<id>`) failed with 403 | x | A playlist whose address has no `.m3u8` file (`m3u8` or `mpd` as a path part) is recognised, and the player's own last headers for that host are handed to the download |
| "Take downloads" sometimes turned itself off when the tab was reloaded | x | The in-app browser's take-downloads switch stays on through page reloads and repeated messages until the user turns it off |
| The page's download button turned red on an Instagram reel | x | In a feed, a reel playing from a `blob:` address is found through manifests in the page's data replies and downloaded |
| The page's button still turned red on Instagram stories | x | A story is matched by the id in its address before its length; manifests are kept while the tab stays on the site; `<`-escaped replies are read |
| YouTube Shorts don't download | x | A Short is found by asking the player that plays the video the address names, and downloads whole |
| The page's button didn't hand over pictures or videos in embedded content | x | Media in `srcdoc` frames, written `about:blank` frames, shadow roots and YouTube embeds on other sites is found, with the frame's own address as Referer |
| The page's button on a paused Instagram feed video downloaded its cover picture | x | A picture covering most of a video stands for the video: the MP4 is taken, not the cover |
| Linux removed the Administrator Password without asking | x | Leaving both new-password fields blank asks "Remove the Administrator Password?" with Cancel the default |
| Pause in the Windows Download window didn't ask first for a download that can't resume | x | Pausing a download that can't resume asks "will start over. Pause anyway?" from the detail screen and the list alike |
| New Download on Windows kept an old name when the link changed | x | A new link's name replaces the Name field unless the user typed one |
| Add Links on Windows named rows by the raw end of the link | x | Before the server answers, a row shows the last path part, decoded, without the query ("My Movie.mkv") |
| New Download kept the previous link's name when the link changed (Linux) | x | Same as the Windows one: changing the link changes the name unless typed |
| Double-clicking a finished download whose file is gone did nothing | x | Tapping a finished download whose file was deleted opens its detail screen instead of failing to open the file |
| A pasted YouTube link lists the page's thumbnails instead of the video | x | A YouTube link given to New Download or the share sheet lists the video (title, size), not the page's pictures; a live video says it can be downloaded after the broadcast |
| Videos playing on WhatsApp Web couldn't be downloaded | x | When no fetched file matches and a `blob:` address holds a whole file, the page's copy is handed over and kept as it is; a streamed blob is refused (core side: `core/tests/feed_download.rs` `a_whole_file_from_a_page_is_kept_as_it_is`) |

### Group 2's Android tests (2026-12-02)

Android has the page's button too: content.js's helper icon shows on a video in GeckoView when it's tapped (a tap
makes the mouse move it waits for). The `theHelper…` tests tap the video and then the helper's button with real taps
(UiAutomator, at the places android.js's `hdm-player` reports) and check the file that arrives, on real sites' own
pages (android.md's Browser tests lists them); hd-mock stands in only where no public page shows the case signed out:
a server that wants the page's cookie, address or a player's token, Instagram's feed and stories, Facebook's stories
and WhatsApp's files. The reel and story tests fail when content.js's hints are switched
off (checked 2026-12-02): the site's reply holds a dead-end post at each end, so a pick that ignores the ids fails.

| Bug | Android test |
|---|---|
| TikTok videos showed no picture or length | `BrowseTest.aGuardedVideosPictureAndLengthComeAsThePageAsks` (the clip answers only with the page's cookie and address; its card shows a picture and 0:06) |
| About showed version 0.1.0 | `AboutTest.aboutShowsTheBuildsVersionForTheAppAndTheCore` |
| An embedded player's stream (`/m3u8/<id>`) failed with 403 | `BrowseTest.aPlaylistNamedByAPathPartIsFoundAndGetsThePlayersHeaders` |
| "Take downloads" turned itself off on reloads | `BrowseTest.aPagesDownloadOpensNewDownloadAndGoesWithItsCookiesThroughReloads` (always on in the app: no switch) |
| Instagram reel button red (manifests in data replies) | `BrowseTest.theHelperFindsAFeedsReelByTheLinkBesideIt` (a reel playing from a MediaSource, matched by the post its link names), `aFeedsManifestIsListedKeptOnTheSiteAndDownloaded` |
| Instagram stories (id in the address; manifests kept on the site; `<`-escaped replies) | `BrowseTest.theHelperFindsAStoryByTheIdInItsAddress`, `aFeedsManifestIsListedKeptOnTheSiteAndDownloaded` |
| YouTube Shorts don't download | `BrowseTest.aYouTubeShortIsFoundFromItsPlayerAndDownloadsWhole` (internet) |
| Embedded content | `BrowseTest.aVideoInAnotherSitesFrameDownloadsWithTheFramesAddress` (another site's frame, its address as Referer), `theHelperFindsAVideoInAFrameThePageWrote` (Svelte's sandboxed `srcdoc` result frame), `theHelperFindsAVideoInABlankFrameThePageWroteInto` (W3Schools' Tryit, a written `about:blank`), `theHelperFindsAVideoInAShadowRoot` (Reddit's player), `theHelperDownloadsAYouTubeEmbedOnAnotherSite` (the University of Oregon's YouTube guide), `whatAPageFoundStaysWithItsTab` (MDN's frame of mdnplay.dev) |
| A paused feed video's cover picture downloaded | `BrowseTest.theHelperOnACoveredPausedVideoTakesTheVideoNotItsCover` (flower.mp4, 1,128,375 bytes, not the picture) |
| Linux removed the Administrator Password without asking | `ScreensTest.leavingBothNewPasswordsBlankAsksBeforeRemovingTheAdministratorPassword` |
| Pause didn't ask first for a download that can't resume | `MainScreenTest.pausingADownloadThatCantResumeAsksFirst` |
| New Download kept an old name when the link changed (Windows, Linux) | `ScreensTest.aNewLinksNameReplacesTheNameUnlessTyped` |
| Add Links named rows by the raw end of the link | `ScreensTest.severalSharedLinksOpenAddLinksNamedFromTheirAddress` |
| A finished download whose file is gone did nothing | `MainScreenTest.tappingAFinishedDownloadWhoseFileIsGoneOpensItsScreen` |
| A pasted YouTube link lists the page's thumbnails | `BrowseTest.aPastedYouTubeLinkListsTheVideoAndDownloadsIt` (internet) |
| WhatsApp Web videos (a page's own `blob:` file) | `BrowseTest.theHelperHandsOverAPagesOwnCopyWhole` (the page decrypts its file and plays it from a `blob:` address; the file kept is the clip byte for byte); core: `core/tests/feed_download.rs` |
| The helper's end to end on a real page | `BrowseTest.theHelpersButtonDownloadsARealPagesVideoWhole` (MDN's video example over HTTPS) |

## 3. desktop-only

| Bug | Done on desktop | Reason |
|---|---|---|
| The window's edges looked unfinished (title bar, sidebar, footer lines) | x | Desktop window chrome: title bar and sidebar |
| The Windows app could crash when the list was rebuilt with downloads selected | x | Win32 list control re-entrancy |
| Quitting on Linux and Windows didn't ask while downloads ran | x | Quit exists only on desktop (Android has no Quit; running downloads at exit are covered by `core/tests/manager.rs` `quitting_pauses_and_the_next_launch_continues`) |
| Mac test copies saved their window size and column layout over the real app's | x | Mac window frame and column layout saved by the desktop host |
| Feature tests failed once under load | x | Timing in the Linux feature script (`app/scripts/features.sh`) |
| Date Added was cut off at the list's right edge | x | Desktop list columns; Android's list has none |
| New extension versions weren't in the Downloads folder | x | Desktop workflow script that copies the extension to the three machines |
| Linux: the download window's Connections and Mirrors tabs showed no buttons | x | GTK window layout (tab heights) |
| Linux: Add Links crashed when a link failed | x | GTK handler run while the list was borrowed |
| A download the app takes still opened the browser's own downloads panel | x | Chrome and Edge `downloads.setUiOptions` of the desktop extension |
| The page's button didn't hand pictures or videos to the app on Linux (cached background.js) | x | Desktop Edge ran a cached extension script; the extension restarts itself when old |
| Instagram videos didn't download from the page's button on the Mac (old tab scripts) | x | Desktop browser tabs kept the old extension's scripts after an update |
| The Windows toolbar's buttons did nothing when clicked | x | Win32 button focus handling |
| A branch build had a higher version than main | x | Version numbering of the desktop builds (`scripts/version.sh`, build scripts) |
| The Windows installer couldn't update a running copy | x | Windows installer and shutdown messages |
| The guard test misses commits in the shared checkout given as a Windows path | x | Windows path in the repository's `tests/guard` script |
| The Linux list sorted by Mirrors at launch instead of Date Added | x | Linux list's column index |
| Redo on Windows undid instead of redoing | x | Windows Edit menu message |
| Linux's accessibility audit read only one control in the main window | x | Linux audit script and GTK's accessibility roles |
| The Windows feature run sometimes stops with "no main window" | x | Win32 message loop and borrowed app state |
| A second launch on Windows started a second copy | x | Windows single-instance handling |
| Linux test copies quit at once while the user's copy runs | x | Linux session-bus name for the Flatpak app |
| The queue's "when done: Quit" only hid Windows' window to the tray | x | Windows tray behaviour |
| The main menu's shortcuts did nothing in Windows' other windows | x | Win32 keyboard accelerators |
| Windows' folder pickers didn't open at the current folder | x | Win32 folder browser dialog |
| Import Links on Windows hid files that aren't of a text type | x | Win32 Open dialog filter |
| Two page scans at once on Windows could remove each other's player folder | x | Windows web-engine profile folder per run |
| Watch the clipboard opened Add Links for the app's own copies | x | Linux desktop clipboard watching |
| Watch the clipboard never saw copies made in other apps (Wayland) | x | Wayland clipboard focus rule |
| Web-page text dragged onto the app lost its links | x | Drag and drop of page text onto desktop windows (the paste reading is `core/src/links.rs` `copied_html_links_count_against_their_page`) |
| With the main window closed, Add Links and questions couldn't be seen | x | Desktop window hidden to the background |
| The Download window's speed-limit controls had no hover text | x | GTK hover text |
| Nothing showed the app was still running once its window was closed | x | Linux status-area icon (StatusNotifierItem), as the Mac's Dock and Windows' tray |
| The Windows find bar took typing but never showed | x | Win32 child window painting (`WS_CLIPSIBLINGS`) |
| Return didn't press the default button in Linux's password, sign-in and New Download fields | x | GTK default-button activation |
| Linux's accessibility audit could end the user's own copy | x | Flatpak kill in the Linux audit script |
| Ctrl+Alt+T, Keep on Top's shortcut on Linux, opened a terminal | x | Ubuntu keyboard shortcut |
| The Main Menu sits in the title bar's left corner on Linux | open | GNOME header-bar layout |

Every desktop fix is in the fork: `git rev-list --count main..upstream/main` and `main..local-desktop/main` are both 0
(2026-12-02, upstream's last commit 66f1b81 of 2026-11-30). The one open line, the Linux Main Menu's place, belongs to
the desktop repository.

## Entries added to bugs.md since

Added 2026-12-02 to 2026-12-05, in `bugs.md`'s order. Group "Android" is group 2 (android-applies), "engine" group 1,
"desktop-only" group 3. Three Android entries other sessions are fixing now are left out (below the table).

| Bug | Group | Test |
|---|---|---|
| The import tests left their folders in the temp folder | engine | `core/tests/import_documents.rs` (its `Scratch` folders); passes on the phone with the rest of the core |
| Android: the notification showed a plain bar, not the bar of segments | Android | `NotificationTest.barRunsAsTheMockupDrawsThem`, `oneDownloadsBarShowsItsSegments` |
| YouTube downloads stayed at Connecting, 0 bytes, in Firefox's engine | Android (and desktop Firefox) | `BrowseTest.aYouTubeShortIsFoundFromItsPlayerAndDownloadsWhole`, `aPastedYouTubeLinkListsTheVideoAndDownloadsIt`; the desktop Firefox box belongs to the desktop repository (the `extension/content.js` fix is here, extension 1.39) |
| Android: the helper's red "!" and the Found sheet's crash | Android | `BrowseTest.theHelperOnAVideoFindsTheExtensionsOwnVersion`, `aRealVideoOverHttpsIsListedAndDownloads`, `aRealStreamsPreviewOverHttpsAnswersAndTheAppStays`, `theHelpersButtonDownloadsARealPagesVideoWhole` |
| Android: a long quality squeezed a Found card's Download button | Android | `BrowseTest.aLongQualityLeavesTheCardsButtonsWhole` |
| `test-core.sh` reported "passed" when a core test failed | Android | the script itself: it fails a run whose test fails, and passes on the phone (above) |
| The helper found nothing in a closed shadow root in Firefox's engine (found by these tests) | Android (and desktop Firefox) | `BrowseTest.theHelperFindsAVideoInAShadowRoot` (failed before extension 1.40: Firefox's `openOrClosedShadowRoot` is a property); the desktop Firefox box belongs to the desktop repository |
| Android: `BrowserHistoryTest` failed between midnight and 2 a.m. | Android | `BrowserHistoryTest` itself (its Yesterday visit is dated yesterday at noon) |
| Android: Found on this page had no way to clear its list | Android | `BrowseTest.foundsRemoveAndDeleteAllWithUndo` |
| A Dailymotion video download failed (master playlist only its player may read) | Android (and engine) | `BrowseTest.aDailymotionVideoDownloadsWhole` (internet); core: `core/tests/control.rs` `a_master_playlist_only_the_browser_may_read_is_downloaded_from_its_text` |
| Downloading from WhatsApp Web statuses didn't work | Android | `BrowseTest.theHelperHandsOverAPicturesPageCopy`, `theHelperHandsOverAVideoOnlyThePagesServiceWorkerServes` |
| No helper on Facebook stories' pictures and videos | Android | `BrowseTest.theHelperFindsAPictureThatIgnoresThePointer`, `theHelperFindsAPlayingVideoThatIgnoresThePointer` |
| Dailymotion: Download with another quality chosen was refused | Android | `BrowseTest.aDailymotionVideoDownloadsWhole` (picks 480p two minutes after the page loaded) |
| The helper's button was too small to tap with a finger | Android | every `BrowseTest.theHelper…` test: they tap the 44 px button where content.js puts it on a touch screen (`helperAt`), so a 22 px one is missed |
| A Vimeo video in another site's page was never listed | Android | `BrowseTest.aStreamFromAPlayerEmbeddedFromAnotherDomainDownloadsWholeAndPlays` (internet) |
| On Reddit the helper's button was invisible and couldn't be tapped | Android (desktop box open) | `BrowseTest.theHelperFindsAVideoInAShadowRoot` (a real Reddit post) |
| Android: on some pages the helper's button was the desktop's small one | Android | `BrowseTest.theHelperFindsAVideoInABlankFrameThePageWroteInto` |
| Android: a tab's Found on this page list emptied itself while the page stayed | Android | `BrowseTest.aTabWhosePageWasStoppedKeepsWhatItFound`, `whatAPageFoundStaysWithItsTab` |
| Extension fixes found on Android that the desktop shares (synced as 1.44) | desktop-only | The desktop's copy of fixes listed here with their Android tests; nothing of its own on the phone |
| YouTube and YouTube Music didn't work in the in-app browser | Android | (1) the player told to stream with plain requests: `BrowseTest.aSongPlayedOnYouTubeMusicDownloads` (new, internet: NCS's "Heroes Tonight" played on music.youtube.com in Browse and downloaded from Found on this page; youtube.js's switch also in `tests/extension/youtube.test.js`); the test starts the player itself, so I still need to test tapping Play on the phone; (2) the card's picture under the player: `theHelperTakesThePlayerATapOpenedOverAPicture`; (3) Sound only: `foundOnThisPageSavesAStreamAsMkvOrItsSoundAsAac`; (4) YouTube's cookie page out of sight: `aPastedYouTubeLinkListsTheVideoAndDownloadsIt`, `aYouTubeShortIsFoundFromItsPlayerAndDownloadsWhole` (they ask it anew; the page shows only in the EU) |
| The helper's long-press pop-up was in English on a phone set to Spanish | Android | `BrowseTest.theHelpersPopUpSpeaksTheAppsLanguage` |
| Android: TalkBack read the site's address twice in Browse's address field | Android | `BrowseTest.theAddressRowOpensAPageAndBackReturnsToTheListKeepingIt` |
| `connections_change_while_running_and_are_remembered` failed once on GitHub's Windows runner (open) | engine | `core/tests/manager.rs` `connections_change_while_running_and_are_remembered` (passed on the phone with the rest of the core, 2026-12-04; the Windows runner's wait is the desktop's to look into) |
| `BrowseTest.theHelpersPopUpSpeaksTheAppsLanguage` failed once in a full app run (open) | Android | `BrowseTest.theHelpersPopUpSpeaksTheAppsLanguage` itself (passed in this PR's full run, 2026-12-04; flaky on a real site, not looked into yet) |
| A made-up MP4 index could make saving a whole MP4 as MKV or its sound take gigabytes of memory | engine | `core/src/media/mp4.rs` `a_sample_count_the_times_and_chunks_dont_hold_is_refused_without_building_it` |

Left out, being fixed now in sessions of their own (2026-12-04): the list's and Trash's footers restarting a note's
seconds, the small differences from the approved mockups, and a web page's accessibility positions off by the status
bar's height. Each gets its test in its own PR.

## Counts

| Group | Bugs |
|---|---|
| 1. engine | 27 |
| 2. android-applies | 38 |
| 3. desktop-only | 39 |
| Left out (other sessions fixing them now) | 3 |
| Total | 107 |

Counts of 2026-12-05: engine is the first table's 24, the import tests, the Windows runner's connections test
and the MP4 index check;
android-applies the second table's 17 and the 21 Android lines added since; desktop-only the third table's 38 and the extension sync.
