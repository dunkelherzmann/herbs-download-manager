# Android phone mockups, redrawn from phone apps (rough draft, 2026-12-06)

2026-12-06: "mobile app designs should use what makes the most sense and is the most efficient, you can draw
inspiration from the best rated apps within the same niche or similar and adjust them based on my preferences rather
than trying to port app design conventions from the desktop apps into the mobile apps, you can, where it makes sense
but you don't have to force it"; asked whether to redraw the Android mockups: "Yes, redraw both".

This folder redraws every Android screen under that rule and holds the current Android mockups. `layout.md` here lists each screen's parts, the menu, the ways back and the sizes; `mockups.py`
draws every picture light and dark (started from PR #177's `mockups.py`, since removed; git keeps it); `sh render.sh` renders the PNGs (not in
git). Orange numbers in the pictures are the rows of the Elements table below.

## (a) The survey

As shown on each Google Play listing (US), 2026-12-06, with each app's own published screenshots (nothing installed
or run). The evidence is in `.investigation/design-refs.cany` (findings fnd_1–fnd_6) and
`.investigation/design-refs/phone/` (untracked).

| App | Rating | Ratings | Installs | What was taken, for which screen |
|---|---|---|---|---|
| ADM, Advanced Download Manager | 4.1 | 1M | 100M+ | Downloads: status tabs over the list, pause/resume at a row's end, a round + for a new download; Settings as a grouped list; the words Exit, Only on Wi-Fi (as `docs/terms.md`), Browser |
| 1DM | 4.8 | 599K | 50M+ | A download's own pushed screen with tabs and ←; filter tabs with counts; "File(s) detected" with checkboxes (Add links, Found on this page); the words Exit, Clear browsing data |
| 1DM+ | 4.8 | 38.5K | 100K+ | Same app, paid: confirms the above. "IDM+" was its old name; the app named IDM on Play is a small, low-rated one, left out |
| FDM, Free Download Manager | 4.6 | 59.4K | 5M+ | List under All / Active / Completed, + at the bottom right; a download as a pushed screen with Info / Files tabs and ←; the word Connections |
| AB Download Manager | not on Play | | | Source only (GitHub), already used for selection mode and menus as sheets |
| InShot Video Downloader | 4.7 | 2.77M | 100M+ | Browser and downloads one tap apart at the bottom; a found video as a sheet with Download (the page ↔ Downloads switch; Found on this page) |
| Leap Downloader | 4.8 | 578K | 100M+ | Downloads reached from the browser's bottom row and left with ← back to the page; a quality list, then one Download button |
| Edge | 4.6 | 1.65M | 100M+ | The page's bottom row ‹ › middle [tabs] ☰ under the address bar (kept); its search field at the bottom of the screen; the Hub's Downloads, History and Favorites, and Settings, are full screens with Back and their name, not tabs (its APK layouts, finding E6); the word Favorites |
| Samsung Internet | 4.1 | 5.92M | 1B+ | Bottom row with the menu last, the menu as a sheet over it; ad blockers as a pushed screen |
| Opera | 4.8 | 5.56M | 500M+ | Bottom row; ad blocking as a count and one switch (the shield's panel) |
| Brave | 4.8 | 4.09M | 100M+ | Shields: a panel naming the site, one switch and the count (the shield's panel, kept); a tinted private mode |
| Firefox | 4.7 | 6.62M | 500M+ | The browser's features (kept); private tabs as their own mode (PR #177); the words logins, Reader view, HTTPS-Only mode, Site permissions, Close private tabs |
| Chrome | 4.1 | 49.6M | 10B+ | Tabs list only pages; incognito as its own dark space; the words Incognito, Close Incognito tabs, Clear browsing data |
| DuckDuckGo | 4.7 | 2.48M | 50M+ | Fire Button (tabs and data cleared in one tap) agrees with Close incognito tabs; nothing new taken |
| Vivaldi | 4.7 | 125K | 5M+ | Its pictures added nothing to the screens drawn |
| Files by Google | 4.5 | 9.15M | 5B+ | Pushed screens with ← and the title; chips under the bar; selection as a tinted top bar with the count and Select all; the words Trash, Restore, Delete permanently |
| File Manager+ | 4.8 | 1.72M | 100M+ | my choice for the trash: ← top bar, and an item's commands at the foot as icons over words: the commands of every pushed screen and of selection mode |

**Search in the top app bar** (decided 2026-12-06 under my rule that departures be backed by surveyed apps): a 🔍
in Downloads' top app bar, left of Stop/Start queue, as ADM, 1DM, FDM and Files by Google put it; tapping it turns the
bar into the search field. The browsers' search field at the foot (Edge, Samsung Internet, Opera) is their address
field, a different thing, so it backs nothing here. Downloads' bottom row keeps four equal slots.

## (b) Changes from the old mockups, screen by screen

**This redraw reverses one of my requests.** On 2026-12-03 I asked (`enhancements.md`, line 378): "the
download manager side of the app and the browser side of the app, and any other full screen section of the app should
be treated like tabs are treated in Edge for android". The old set did that: Downloads, Settings, Trash, History and
the rest were tabs in Tabs. The redraw makes only web pages tabs and every other full screen a pushed screen with ←,
because the browsers themselves don't treat them as tabs:
- **Chrome**, on phones: History and Downloads open their own activities (Chromium's `HistoryManagerUtils.java` and
  `DownloadUtils.showDownloadManager`: `HistoryActivity`, `DownloadActivity`). On tablets they open as tabs, and with
  Chrome's desktop-WebUI history flag on, History opens as a tab on phones too; so this is Chrome's default on phones.
- **Firefox**: History, Bookmarks, Settings and Downloads are screens of the app's navigation graph beside home and
  the browser (fenix `nav_graph.xml`), not tabs.
- **Edge** adds less than the old wording said. All that remains of its APK study (2026-12-03) are three rows of the
  old `references.md`; the raw E6 notes are lost. Row 102: Edge's own non-page screens (the Hub's Downloads, History
  and Favorites; Settings) "keep a top bar with their name (E6)". Row 96's Back (48 dp) is about Edge's tab page (the
  Hub), and row 104 says Edge keeps the tab page's commands at the foot (HubBottomToolbarView). Nothing in them says
  whether those screens are tabs.

So the pushed-screen grammar rests on Chrome (phones) and Firefox, and on my rule of 2026-12-06 ("use what makes the most sense and is the most efficient … rather than trying to
port app design conventions from the desktop apps") is the later word; the 2026-12-03 entry stays mine to keep or drop.

The old grammar came from the desktop and Edge: every full screen a tab, the same five-slot row with ‹ › on every
screen, Downloads as a row of Tabs, no top-bar buttons. What stays and what goes:

- **Downloads (home)** `main-*`: the 56 dp band "Search downloads + Browse" over the row is gone, and so are ‹ ›,
  which were dimmed on Downloads nearly always: the row is four equal slots, **Browser** (the globe) · + · Tabs · ☰,
  and the list is 56 dp longer. **Search** is a 🔍 in the top app bar (ADM, 1DM, FDM, Files by Google; `search.png`
  opens the field there); the status line drops "Queue running", which the queue button shows. **Browse lost its word**: the globe stands alone in the row, as every slot does, and its name
  (Browser) is its tooltip and TalkBack label. + stays filled in the middle (as Edge's +; a FAB at the bottom right,
  as ADM and FDM, would sit on the rows' Pause buttons).
- (Rows 31, 32 and 34 below supersede this list's long-press menu, Select all and Tasks.)
- **Long press** `row-menu.png`: the row's menu opens (Open file, Share file, Share link, Remove…, Move to trash…,
  Delete…) and nothing is selected [34]. Tapping a row's icon selects it.
- **Selection mode** `selection.png`: the commands **replace** the bottom row (Files by Google, File Manager+);
  **Select all** is the row pinned over the list [31, 34]; **Trash** (plain bin) beside **Delete** (bin with
  lines).
- **Thumbnails** `list-thumbnails.png` (new): Show thumbnails on, with Settings ▸ Files ▸ Show thumbnails (also added
  to `settings.png`).
- **Full screen** `full-screen.png` (new): the tile, the page alone with its ⤡ button, the bars back.
- **Found on this page** `found-files.png` (new): files with thumbnails, the type's badge, ✕ and Delete all.
- **Spanish and large text** `spanish-large.png` (new): Downloads, the trash (a pushed screen with its commands at
  its foot, "Eliminar definitivamente" among them) and selection mode, in Spanish at 100% and at 200% font size;
  long names break after - . _, commands go as many to a row as fit whole (two
  in the trash, three in selection mode) and end above the gesture bar; numbers keep their units (no-break space).
- **☰ ▸ Tasks** `main-menu.png`: **Move to trash ▸** (Selected · All finished · All unfinished · All missing files ·
  Entire list) above Delete ▸, as the approved `../layout.md` has it.
- **Empty trash** has its own glyph (Material's delete_sweep), apart from Delete permanently's bin with ✕.
- **History** `history.png`: 🔍 Search history moves to History's top app bar, as on Downloads (Chrome's and
  Firefox's History keep their search there too); Clear history… stays alone at the foot.
- **Notification** `notification.png`: the folded notification's bar is the accent blue, as I approved on 2026-12-02
  (`design/reviews.md`); the single download's bar keeps the bar of segments.
- **Smaller fixes:** Exit's question is "Exit while downloads run?"; About shows "Version 0.2.N" with "core 0.2.N"
  under it, smaller and grey (as the app's AboutDialog); Full screen's ⤡ has its tooltip ("Leave full screen");
  removing an imported language uses the bin with ✕; the long-press menu sits on a row boundary.
- **Round 5:** "address bar" everywhere (Chrome's and Edge's word); 🔍 dimmed on an empty Downloads, as on an empty
  History; the Spanish trash shows its hint; the full-screen tooltip points at its button; web pages without a video
  carry no copied "release video" block.
- **One form each:** Select all (also in Add links), Username, Empty trash, Follow the phone (`language.png` now has
  it chosen, matching the Settings row); "the trash" lower case in running text, as Files by Google writes it, "Trash"
  only as a name. A finished download's selection dims Resume and Pause and enables Share (`row-menu.png`).
- **Settings, Trash, History, Favorites, Language, Site permissions, Add links, a download's screen**:
  **pushed screens with ← at the top**, no bottom row and no tab. Their own commands stay at the foot, in thumb reach.
  `home-tooltips.png` draws ←'s tooltip ("Navigate up", back to Downloads).
- **A download's screen** `detail*.png`: **Trash** added beside **Delete**, which now has the bin with ✕; the long
  title ends in ….
- **☰**: only on the two homes, still the last slot; its sheet unchanged but for **Exit** and the Full screen tile.
- **Tabs** `tabs*`: PR #177's design kept whole; **Downloads has no row** (Chrome, Firefox, Edge list only
  pages), so the count is pages only. New: "No open tabs" (`tabs-more.png`). Close all's tooltip says "close every
  page tab"; badge 24 moved off the Downloads glyph.
- **Delete** `delete.png`: Trash with Undo and no question; Delete asks, "They can't be brought back. Move to trash
  keeps them instead", Cancel the filled default; "2 deleted" with no Undo.
- **Logins** (2026-12-08, bugs.md H35): no Site logins screen and no Administrator password. A server's login for a
  download is asked for in a box once per session, and every login field, a page's or that box's, is
  filled and saved by Android's autofill, not by Herb's DM (my 2026-12-03 choice); the old "Save password for…?" panel
  is gone (`prompts-more.png`).
- **Words** (the Terms table below, aligned with `docs/terms.md`), in the pictures and in `layout.md`: Quit Herb's DM
  → **Exit**; Downloads at once → **Simultaneous downloads**; Note → **Description**; Sound language → **Audio
  language** (Spanish keeps Sonido); Remove only the entries → **Remove from list only**; Delete Forever →
  **Delete permanently**; Delete Browsing Data → **Clear browsing data**; Leave (incognito) → **Close all** in the strip and **Close incognito tabs** in Tabs; Browse → **Browser**.
- **Android fit** (my rule of 2026-12-06: ideas from any system's apps must fit Android's conventions): each screen
  was checked against Material 3 and Android's own behaviour. They use the top app bar with ← ("Navigate up"),
  Android's Back with predictive back on pushed screens and sheets, bottom sheets for menus and short forms, popup
  menus for long press, filter chips, switches, dialogs for questions, snackbars for Undo, rich tooltips on long press,
  the Sharesheet, autofill for a page's logins, and immersive mode for Full screen (a swipe from an edge also brings
  the bars back; fixed in `full-screen.png` and `layout.md`). No iOS idea was needed. Two departures are my choices
  and stay: Cancel drawn as the filled default in questions (Material 3 draws both as text buttons), and Exit in ☰
  (Android apps rarely have one; ADM and 1DM do, since downloads run on). Labels follow Android's sentence case (Decisions, below).
- **Unchanged, redrawn for consistency**: New download, the notification, Share, About, the icon, the VPN note,
  search, and every browser screen. Their content came from phone apps already (Firefox, Edge, Brave, InShot).

## Terms

My rule of 2026-12-06: words that fit the matching apps or the industry's standard.

Where a word is in `docs/terms.md` (PR #179's approved audit), that file is the source and this table agrees with it.

| Ours (old) | What the apps say | Chosen | Source |
|---|---|---|---|
| Quit Herb's DM | ADM, 1DM: Exit; AB Exit on Windows | Exit | `docs/terms.md` (Quit / Exit, each system's word); ADM, 1DM |
| Downloads at once | FDM, 1DM: simultaneous downloads; AB: Concurrent | Simultaneous downloads | `docs/terms.md` |
| Save to | AB, JD: Save to; IDM: Save To | Save to (kept) | `docs/terms.md` |
| Only on Wi-Fi | 1DM: Wifi only; ADM: only through Wi-Fi | Only on Wi-Fi (kept) | `docs/terms.md` |
| Note | IDM: Description; JD: Comment | Description | `docs/terms.md` |
| Sound language, AAC sound | JD: Audio file | Audio language, AAC audio (Spanish keeps Sonido) | `docs/terms.md` |
| Remove only the entries | FDM: only remove from list | Remove from list only | `docs/terms.md` |
| Browse | AB: Browser; 1DM, ADM: built-in browser | Browser | `docs/terms.md` |
| Favorites | Edge: Favorites; Chrome, Firefox, AB, 1DM, ADM: Bookmarks | Favorites (kept) | `docs/terms.md`; Bookmarks is the other industry term |
| Main menu | AB: Menu | Main menu (kept) | `docs/terms.md` (my name for ☰) |
| Incognito, New tab, History, HTTPS-Only mode | 1DM, Chrome, AB, Firefox | kept | `docs/terms.md` |
| Finished, Connections, Restart, Retry, Add to queue, Start queue, Stop all | AB, JD, IDM | kept | `docs/terms.md` |
| Delete Forever | Files by Google: Delete permanently | Delete permanently | Files by Google (not in `docs/terms.md`) |
| Delete Browsing Data | Chrome, 1DM: Clear browsing data | Clear browsing data | Chrome, 1DM |
| Leave Incognito | Chrome: Close Incognito tabs; Firefox: Close private tabs | Close incognito tabs | Chrome, Firefox |
| Trash, Restore, Empty trash | Files by Google | kept | Files by Google |
| Select all | Files by Google: Select all | Select all (kept) | Files by Google |
| Deselect all | Gmail (web), Files by Google's Trash: Deselect all | Deselect all | my words |
| Remove | the desktop app's Remove; ADM, 1DM: Remove (from list); "change clear to remove" | Remove, Remove… | My choice |
| Move to trash, Trash | Files by Google: Move to trash | Move to trash… (menus), Trash (command row) | Files by Google |
| Delete permanently | Files by Google: Delete permanently | "Delete 2 downloads permanently?"; the button Delete | Files by Google, me ("delete permanently") |
| Find in page, Desktop site, Reader view, Site permissions | Chrome, Firefox | kept | Chrome, Firefox |
| ← tooltip | Android: Navigate up | Navigate up | Android |
| address field | Chrome, Edge: address bar | address bar | Chrome, Edge |
| Watch the clipboard, Take downloads | IDM: clipboard monitoring, take over downloads | Monitor the clipboard for links, Take over downloads | `docs/terms.md` (no phone picture shows them) |

## Elements (the orange numbers)

| # | Element | From | Take / change / leave |
|---|---|---|---|
| 1 | Downloads' top app bar: title over the status line, Stop/Start queue at its end | ADM, 1DM, FDM (title bar over the list); desktop footer | Take; no ← on the home |
| 2 | Filter chips with counts | 1DM, FDM, ADM status tabs; Files by Google chips | Take (as before) |
| 3 | Download row, Pause/Resume at its end, tap to open, long press for its menu, tap the icon to select; thumbnails when on | ADM, FDM; Files by Google (thumbnails); Gmail (the picture selects) | Take; see 34 |
| 4 | Home bottom row: + New download · Start / Stop queue · Browser · Tabs · ☰, five slots (2026-12-10) | Edge (+ in the middle), InShot and Leap (browser and downloads one tap apart) | Change: ‹ › and the Search band gone |
| 5 | Selection: tinted top bar with ✕ and the count; commands replace the row | Files by Google, File Manager+, AB DM | Change: replaces the row; Select all is row 31, not in the bar |
| 6 | ☰ as a sheet, last slot of the homes' row | Edge, Samsung Internet | Take; only on the homes |
| 7 | New download as a bottom sheet | ADM's editor fields; Material sheet | Take (as before) |
| 8 | Add links: a list with checkboxes | 1DM "File(s) detected" | Change: pushed, not a tab |
| 9 | A download's screen with tabs | 1DM, FDM | Change: pushed, not a tab |
| 10 | Pushed screens: ← and the title, Back returns | Edge, Chrome, Files by Google, File Manager+ | Change: replaces "every screen a tab" |
| 11 | A pushed screen's commands at its foot, icon over word | File Manager+ | Take |
| 12 | Settings as one grouped list, Language first, Only on Wi-Fi, Show thumbnails | ADM settings; Android Settings | Take (as before) |
| 13 | The app's own Trash, Restore, Delete permanently, Empty trash | File Manager+ (my choice) | Take, pushed |
| 14 | Questions near the top, notes with Undo | Files by Google; Material snackbar | Take; Delete to my decision |
| 15 | Notification with the bar of segments | Android | Leave as is |
| 16 | Share into the app | Android Sharesheet | Leave as is |
| 17 | About and the app icon | Android | Leave as is |
| 18 | VPN note | a download app's banner, my request | Leave as is |
| 19 | Search: 🔍 in the top app bar, the bar becomes the field | ADM, 1DM, FDM, Files by Google | Change: from the row to the top bar |
| 20 | A page's bars: address bar over ‹ › Downloads Tabs ☰ | Edge, Samsung Internet, Opera | Leave as is |
| 21 | The shield: count and per-site switch | Brave Shields, Opera | Leave as is |
| 22 | Found on this page, its ✕, Delete all, formats, the helper | InShot "Video found", 1DM; the extension | Leave as is |
| 23 | A page's download opens New download | InShot, 1DM | Leave as is |
| 24 | Tabs: pages only, one mode, hold to switch, circles | PR #177; Chrome, Firefox | Change: no Downloads row |
| 25 | Incognito tint and strip with Close all | Firefox, Brave, Chrome | Leave as is |
| 26 | History and Favorites | Chrome, Firefox, Edge | Change: pushed, not tabs |
| 27 | Firefox's features (find, reader, translate, menus, prompts, settings) | Firefox | Leave as is |
| 28 | Logins: a server's asked for once per session, every login field to Android's autofill, no store of the app's own | my decisions (2026-12-03, 2026-12-08) | Change: Site logins and the Administrator password removed |
| 29 | Accessible label and long-press tooltip on every icon-only control | Android, my convention 9 | Take; Search, Browser and ← added |
| 30 | Empty states | Files by Google, Chrome | Take (as before) |
| 31 | Select all as a labelled row over the list: a round box in the rows' own box column and the word Select all (Deselect all once all are); empty, dash, ticked | Samsung One UI (My Files, Gallery: an "All" box with its word over the rows' boxes; Samsung's My Files help: "Tap Edit. Tap All or select individual files"); 1DM's "File(s) detected" and our Add links (a Select all box over the list). Files by Google, ADM and 1DM's lists keep it as an icon in the bar, which I could not find (2026-12-08) | Change: the icon at the bar's end goes; I kept Select all, as in Files by Google, not Samsung's "All" |
| 32 | Remove · Trash · Delete as three commands, each with its own question, Cancel (filled) left of the action; notes with Undo for Remove and Trash | My request (2026-12-08); the desktop's Delete alert words (Remove takes them off the list and leaves the files); Files by Google (Move to trash, Delete permanently) | Take; Share moves into selection's More and Copy link to Info's Link row so six slots stay |
| 33 | Start / Stop queue as the Downloads bar's second slot: ▶ (Start queue) while the queue is stopped, ■ (Stop queue) while it runs; the bar becomes + New download · Start/Stop · Browser · Tabs · ☰, five plain equal slots like a page's bar | My request (2026-12-10); a page's bar as built [20]; ▶ and ■ as every media player's toggle, each showing what a tap does | Change (proposal, `downloads-bar.png`): + loses its accent pill and leaves the middle slot (Edge's place, `layout.md`) for slot 1; the globe takes the middle, so it swaps with Downloads on a page's bar; the outlined queue pill leaves the top app bar, so 🔍 stands alone there [1, 19] |
| 34 | Selecting without a long press (2026-12-18: "make it so that selec/deselect is always present on top of the list of downloads and retire the tap n hold to activate select/deselect"; "tap to open and tap n hold for options is what I meant"): the Select all row [31] always over the list, pinned; each row's icon (or thumbnail) is its selection target and turns into the ticked circle; the rest of the row opens; long press opens the row's menu and selects nothing | **Asked by me.** Gmail for Android: a tap on the sender's picture selects, and its list shows "Select all" at its top once one is selected (Android Central, Sammobile, 2023-24); Gmail on the web keeps its select box over the list at all times. Samsung My Files: "All" over the rows' boxes. ADM: long press opens a download's context menu (fnd_10). AB DM's Android list selects by long press and draws a box beside the icon (`RenderDownloadItem.kt`), which costs the name 36 dp at 360 dp | Take Gmail's picture-as-target (no extra column, so names and status lines keep their width); take Gmail web's always-there box as our row 31; Pause / Resume stay at the rows' ends while selecting, so nothing reflows |
| 35 | Found on this page only as the 40 dp circle (the labelled button retired); a finger moved past touch slop lifts it (1.1x and a shadow) and it drags anywhere over the page; while dragging, its home (12 dp from the right, 8 dp above the bars) shows as a dashed ring with a 64 dp reach; let go inside the reach, it snaps home with a short buzz; let go outside, it stays there; never over the status bar or the bars; the spot is kept for the session, the same in every tab (a restart puts it home); draggable with 0 found too; a tap still opens the sheet; TalkBack reads "Found on this page (N)", with a custom action Put back only while it is away from home; no tooltip | My request (2026-12-18); Android's floating accessibility button and Messenger's chat heads (dragged freely, a target shown only while dragging, a magnetic snap with a buzz) | Take; the home ring is ours: those apps snap to an edge or to a dismiss target, none back to a fixed home (`found-move.png`, `found-move-large.png`) |

## What no app does well, so it stays ours

Mirrors, the bar of segments (list, screen, notification), Connections with − and +, Found on this page per tab with
✕ and Delete all, the shield's per-site switch inside a download manager, and the two homes sharing one row so the
page ↔ Downloads switch, the tab button and ☰ sit in the same places on both.

## Decisions (2026-12-06, from my rules)

- **Sentence case.** Android's own apps and Material 3 write labels, buttons, menu items, settings and titles in
  sentence case, and my rule says ideas must fit Android's conventions: every label in the phone pictures and in
  `layout.md` is in sentence case ("Select all", "Add to queue", "Clear browsing data", "Find in page", "Desktop
  site", "Reader view", "Close incognito tabs", "New tab", "Delete permanently", "Move to trash", "Empty trash").
  The app's name and proper nouns keep their capitals (Herb's Download Manager, Wi-Fi, HTTPS-Only, Nearby Share), and
  so do screen names used as names (Settings, History, Downloads). "The trash" is lower case in running text, as
  Files by Google writes it; "Trash" is the screen's and the menu item's name.
- **Favorites** stays: my own word ("history (viewing/clearing), incognito mode and favorites") and Edge's.
  Bookmarks is the other industry term (Chrome, Firefox, Samsung Internet).
- **Search** is in the top app bar (section a).

## Downloads bar (2026-12-10, approved by the Overlord)

2026-12-10: "make the new download and start/stop downloads buttons the same size as the others the
start/stop button should alternate between play and stop depending on what state it is in they should all be aligned
and in the same size as the ones from the browser tab". `downloads-bar.png` (and `-dark`), drawn by `downloads_bar()`
in `mockups.py`, shows on a 360 dp strip: Downloads' top app bar with 🔍 alone at its end; its bottom bar with the
queue stopped (▶ Start queue) and running (■ Stop queue); and a page's bar under them for comparison. Both bars are
five 72 dp slots, 48 dp high, 24 dp icons in the text colour, no frames (outlined, except ▶ and ■: Material's filled
PlayArrow and Stop), so the middle slot (Browser /
Downloads), the tab button and ☰ sit in the same places on both [33]. With nothing waiting, ▶ stays enabled (as
today); in selection mode the whole row gives way to the selection commands (as today), so no bar shows. Built in `ui/Bars.kt` and
followed by `layout.md`; every Downloads picture (`main-light.png`, `main-end.png`, `main-empty.png`, `home-tooltips.png`,
`list-thumbnails.png`, `spanish-large.png` and the ones drawn under a sheet or a question) was redrawn with this
row and 🔍 alone in the top app bar, ▶ or ■ by each picture's queue state.


## Found on this page as a movable circle (2026-12-18, proposal)

2026-12-18: "The found on this page button should be in the circle form only, retire the bigger expanded version; also
make it so that it can be moved around and make it easy to snap it back to its home/initial position when bringing it
back to it." `found-move.png` (and `-dark`), drawn by `found_move()` in `mockups.py`, shows three phones [22, 34]: at
rest at home; mid-drag, lifted (1.1x and a shadow), with home as a dashed ring inside a faint 64 dp reach; let go
near home, snapped in and the ring gone. `found-move-large.png` (`found_move_large()`) shows it at font scale 1.3
with 99+ found: the circle and glyph keep their dp size, the badge grows with its text. Nothing folds any more: a finger
moved past touch slop starts the drag, and a tap opens the sheet as before. Where it was left is kept for the session, the same
in every tab; a restart puts it home. Let go outside the reach, it stays where it was let go. It drags with 0 found
too. TalkBack reads "Found on this page (N)" and offers the custom action Put back only while it is away from home;
it has no tooltip. A note with Undo still lifts it when it sits at home. Every page picture draws the circle at home
(`edge_bar()`); a glyph on the accent fill is drawn with `on_acc()`: near-black in dark (white gave 2.8:1).
