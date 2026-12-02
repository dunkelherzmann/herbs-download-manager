# Design reviews

One line per Designer verdict and per approval by Herbert, newest last, written by
`~/.agents/library/herberts-preferences/scripts/review-log.py`. The commit is the one the review judged
(`+changes`: uncommitted work on top of it, committed together with this line).

- 2026-12-02 · Android phone mockups (design/android, 2026-12-02) and the GeckoView engine with uBlock Origin · Herbert APPROVED · @ 07242aa
- 2026-12-02 · Android notifications (shade-one, shade-two; DownloadService.kt) · Designer FAIL, 1 high · round 5 · @ 6ee56e7 · only high: plain bar instead of the approved bar of segments, awaiting Herbert
- 2026-12-02 · Android notification bar: plain bar (interim) · Herbert REJECTED · @ fb4c07e+changes · "No, fix segments"
- 2026-12-02 · Android notifications, bar of segments in tenths (shade-one, shade-two) · Designer PASS, 0 high · round 8 · @ 61eb63d · lows: folded bar in accent, not green (Herbert's call); light track heavy
- 2026-12-02 · Android folded notification's bar in the system accent (blue), not the mockup's green · Herbert APPROVED · @ 7aff826
- 2026-12-02 · Android built screens round 2 (ShotsTest pictures, light and dark, hdm-test emulator), after the 17-finding fix (commits 571e8f2..5463cc4) · Designer FAIL, 4 high · round 2 · @ 5463cc4 · folder paths cut Trash and Add Links rows; footer empty speed '1 active · · '; colours differ from the emulator's Files app; 15 low (Mirrors plural, bold titles, tabs grey, About OK filled, chip check, empty tile, menu dim, ☰ frame dark, margins, bar gap, switch labels, missing pictures)
- 2026-12-02 · Android built screens round 3 (ShotsTest pictures, light and dark, hdm-test emulator) after the round-2 fixes (fa4d177..40654aa) @ 40654aa · Designer FAIL, 1 high · round 3 · @ 40654aa · More sheet in two background colours; 7 low: Settings Save to and Info Folder show the full path; header repeats the percentage; Trash note bar not in the mockup; Options differs from the mockup; Info lacks a Checksum row; menu 8 dp from the edge; pictures missing (main-end, paused/waiting/failed rows, notification)
- 2026-12-02 · Android built screens round 4 (ShotsTest pictures, light and dark, hdm-test emulator) after the round-3 fixes @ 27c1212 · Designer FAIL, 1 high · round 4 · @ c43d0e2 · Trash and Add Links rows show the test folder 'files' (mockup: 'from Download' / 'Download'); 6 low: Waiting row has Pause (mockup Resume); Failed wording 'Failed: 404 Not Found' and no bar; Download screen big % figures and Mirrors hint under the buttons; Add Mirror for finished downloads (spec M3); pictures missing: Settings end (Only on Wi-Fi), More sheet for an unfinished download, Empty the Trash? question
