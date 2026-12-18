# Android layout (phone, portrait)

This is the Android-only part of the specification in detail: `SPECIFICATION.md` Part I is the shared core both apps
follow, Part III the Android app's own caveats, and this file its screens. The desktop's rules (the 1:1 look of the
Mac, Linux and Windows versions, Keep on Top, the menus and shortcuts of Part II) don't bind it; where the phone
needs a shared feature to work differently, the difference is written here and in Part III, never forced on the
desktop. "spec §N" below is that topic's number, the same in every part of the spec.

A rough mockup: arrangement and proportions only. The greys stand in for the final colours, which follow the
phone's light or dark setting in the colours of Android's own Files app (taken from a real phone when it's built).
The glyphs stand in for Material Symbols, one colour. Numbers in brackets are rows of `references.md`. Sizes are in the Sizes section below.
The pictures named here are in `phone/`, the current mockups: `sh design/android/phone/render.sh` draws the SVGs
(`phone/mockups.py`) and renders the PNGs. Every picture comes in light (`NAME.png`) and dark (`NAME-dark.png`; the
Downloads home is `main-light.png` and `main-dark.png`). `phone/layout.md` has the screens' grammar and sizes.

## My decisions for the Android version (2026-12-02)

1. **No Keep on Top on a phone.** "The pin to stay on top is for desktop apps, we don't want HDM to compete with the
   phone's browser." There is no 📌 button and no floating progress window on any Android screen; the
   notification shows progress outside the app. This differs from `design.md` convention 2 and 9 (📌 in every app's
   toolbar), which are desktop rules; see `references.md` for the note to change.
2. **Deleting a file goes to a Trash inside the app**, as File Manager+ (com.alphainventor.filemanager) has, not to
   Android's own trash: ☰ ▸ Trash lists what was deleted, with Restore and Delete permanently.
3. **The app has its own browser** that does the desktop extension's work: it finds every file, video and sound a
   page loads or plays, takes the page's downloads, and blocks ads with uBlock Origin's filters. "Incorporate a
   browser into the app to allow the app to fully scan file download sources, combine the functionality of the app
   and the extension into the android app by having it use its own browser, incorporate ublock origin into that
   browser to prevent adds."

4. **Colours match Android's own Files app** (com.google.android.documentsui), pictured on the phone in light and dark,
   not the wallpaper's colours (2026-12-02, asked whether to follow the emulator's Files app or Files by Google's
   wallpaper colours: "match the files app"). A fixed light and dark scheme taken from those pictures
   (`ShotsTest` saves `files-app-light.png` and `files-app-dark.png`).

## Two homes and pushed screens, in Edge for Android's look (2026-12-03; redrawn 2026-12-06) [97–105]

2026-12-03: "rebase HDM's for Android's UI based on Edge for Android, toolbar on the bottom, icons same size
as edge uses" (the whole app, I chose), then "the download manager side of the app and the browser side of the app,
and any other full screen section of the app should be treated like tabs are treated in Edge for android", and the
sizes "use facebooks top bar as reference … they're too big for the screen size", "☰ from the app is huge compared
to facebook's top buttons".

Since the redraw of 2026-12-06 (mobile designs "should use what makes the most sense and is the most
efficient", `phone/README.md`), only web pages are tabs; the rest is pushed (`phone/layout.md`, The grammar):

- **Two homes** [97]: **Downloads** and **a web page**, each with the bottom row. Tabs (the tab button) lists web
  pages only (`tabs.png`). Settings, Trash, History, Favorites, a download's screen, Add links, Language and Site
  permissions are **pushed screens**: a 52 dp top app bar with ← and the title, their commands at the foot as icons
  over words, and no bottom row. One already open comes back to the top instead of opening twice. Sheets and
  questions (New download, ☰, Delete, Exit, About, Found on this page) open over the screen in sight. About stays a
  dialog: it is one OK, not a screen.
- **Downloads is always there and can't be closed** [98]: it is no tab and has no row in Tabs; Close all leaves it,
  and closing the last page shows it. It is the app's home: the notification, the queue and Back lead there, and an
  app that runs downloads in the background needs its list to exist while they run. With no page open the tab button
  reads 0.
- **Back** [100] (‹ on a page, ← on a pushed screen, or Android's Back): on a page it goes back a page, then closes a
  tab another tab opened and shows that one (Firefox's and Chrome's rule [60]), else shows Downloads with the tab
  left open. On a pushed screen it returns to the screen under it (Settings ▸ Site permissions back to Settings). On
  Downloads, Android's Back leaves the app as before (the downloads go on).
- **The bottom bar on both homes** [101], from the foot up: Android's gesture bar; **the button row**, five slots
  sharing the full width (72 dp each on a 360 dp phone, the drawn icon centred in each), icons only:
  **‹ Back · › Forward · the middle slot · the tab button with the count · ☰**. ☰ ends the row on both, with no
  frame, the same size as the other icons. › is dimmed with nothing to go forward to. A page's middle slot is
  **Downloads**. Downloads' own
  row is **+ New download · Start or Stop queue · Browser · the tab button · ☰** (2026-12-10: "the same size
  as the ones from the browser tab … consistent and easy to find without much memorization"; `phone/downloads-bar.png`):
  every slot plain, + without a pill, the globe in the middle slot where a page has Downloads. Start / Stop queue shows
  what a tap does: a solid ▶ while the queue is stopped (still enabled with nothing waiting) and a solid ■ while it runs.
  In selection mode the row gives way to the selection commands. On the Tabs
  page the tab button shows pressed.
- **Over the row, each home's own things** [104], in thumb reach: a web page's address field [63]; Downloads has
  nothing there (🔍 Search is in its top app bar [32], the browser a slot of the row). A pushed screen ends in its own
  commands instead (History's **Clear history…**, a download's commands, Trash's, Add links' Cancel, Add to queue and
  Download); Settings, Favorites and Site permissions have none. Tabs has Close all and + New tab as circles.
- **The title row at the top** [102] (52 dp, taller when the phone's large text needs it, when the line takes more, breaking between its parts with the "·" there left out; the bar's colour, apart from the content as convention 12 asks), only on
  Downloads and the pushed screens: the screen's name in 20 sp bold, or its name over one line (17 sp over 12.5 sp:
  "Trash" over "3 files · 4.1 GB"). Downloads' holds 🔍 Search at its right end (🔍 turns it into the
  search field: ← · the field · ✕); in selection mode it holds ✕ and "2 selected". A web page has
  no top bar (Edge).
- **Incognito** [59]: only web pages can be incognito. Incognito tabs are their own section of Tabs; the tab button
  counts them while one is in sight, in the violet tint. Close all, on their strip, ends all of them.
- **After a restart** [107]: every normal page reopens in its order (`tabs.json`), with the one that was in sight in
  front (a page loads when first shown). Incognito pages and pushed screens never do.

## Sizes (dp; for the build) [101]

Edge's arrangement at Facebook's proportions. Measured in my picture `inspiration/facebook-top-bar-size.png`
(Browse on a 412 dp phone shown 621 px wide, 1 px = 0.66 dp): Facebook's top-bar icons are drawn about 19–20 dp
(friends 19 × 18, messenger 20 × 19, bell 17 × 19), one per 68 dp slot, in a row about 48 dp tall, with no frames.
Ours there: the framed ☰ is a 48 × 48 dp box (its glyph 18 × 12), the address pill about 45 dp tall, Downloads and
Found 48 dp buttons. Edge 158's own row is 52 dp with 24 dp icons (E1), its Hub search field 40 dp (E6).

| Part | Size |
|---|---|
| Bottom button row | 48 dp tall (Facebook's row; Edge's is 52), five equal slots across the width |
| Its icons | 24 dp Material Symbols (the drawn glyph about 18–20 dp, as Facebook's), one colour, no frame or box (☰ included); touch target the whole slot (72 × 48 dp), so Android's 48 dp minimum holds without drawing it |
| Tab button | a 22 dp rounded square (5 dp corners, 1.9 dp line) with the count in 12 sp bold (10.5 sp for two digits) |
| Address field, Search fields | 40 dp tall (a search field more when large text gives its hint two lines), fully rounded (20 dp), 8 dp from the screen's sides, 4 dp over the row; text 14 sp; leading icon 20 dp |
| Shield chip in the address field | 26 dp tall, 44 dp wide, its count 11.5 sp bold |
| Mode strip (Incognito, Reader view, translating) | 36 dp tall; its buttons 26 dp tall, 13 sp bold |
| Downloads' status line | the title row's second line (12.5 sp); 🔍 at the title row's right end, 14 dp from the edge |
| Labelled buttons over the bars (Browse, Clear history…) | 40 dp tall in the field row (more at large text); text 13.5–14 sp bold |
| Found on this page | a 40 dp circle with a 48 dp touch area, 22 dp icon, count badge; home 12 dp from the right, 8 dp above the bars; snap reach 64 dp round home |
| Row of labelled commands (selection, a download's screen, Trash) | 58 dp, more at large text: a 20 dp icon over an 11.5 sp word, always at the phone's text size, a name of several words on more lines where one has no room; when a word has no room in its share, the commands take a second line (six go three and three) |
| Title row | 52 dp, more at large text; 20 sp bold, or 17 sp bold over 12.5 sp |
| ☰ sheet | handle 32 × 4 dp, 12 dp from the top; grid tiles 44 × 36 dp (12 dp corners) with a 20 dp icon over an 11 sp name, 72 dp a grid row; text rows 40 dp, 15 sp |
| Notes (Undo) | 44–48 dp, 8 dp over the bars; Found on this page goes up above a note, never under it |
| List rows | downloads 76 dp, pages and tabs 64 dp; 15 sp over 12.5 sp |

The pictures draw a 360 dp phone; my test phone is 412 dp wide, where the slots are 82 dp and everything else
keeps its dp size.

## Downloads, the home (`main-light.png`, `main-dark.png`, `main-end.png`, `main-empty.png`)

Top to bottom:

1. Android's status bar, in the bar's colour, with the app's small icon while anything downloads [39].
2. **Title row** [102, 9]: "Downloads" over the status line "2 active · 9.3 MB/s · Queue running, 2 waiting", as
   Trash's "3 files · 4.1 GB", with 🔍 at the row's right end. (The desktop's "Herb's DM" header is gone:
   Browse, Search and ☰ moved down.) The status line went up here to give the list the room it took at the foot
   (the controls are too big for the screen).
   - Start / Stop queue is a slot of the button row (item 7), not here.
3. **Filter chips** [4]: All · Downloading · Paused · Finished · Unfinished, each with its count. The row scrolls sideways and remembers the chosen chip.
4. **Select all row** [31] (2026-12-18: "make it so that select/deselect is always present on top of the list of
   downloads"; `main-light.png`): a 48 dp row pinned under the chips (and under the VPN note when it shows), whether
   or not anything is selected; the list scrolls under it. It holds a round check box in the rows' icon column and the
   word **Select all** (bold). The box is empty when nothing is selected, shows a dash when some are, and is ticked
   when every download the list shows (its chip and search) is selected; the word then reads **Deselect all**. The
   whole row is the touch target: a tap selects every download the list shows, or unselects them all once they
   are. An empty list ("No downloads yet", "Nothing here") has no Select all row.
5. **Download list** [5]: one row per download, newest first, as on the desktop.
   - Each row holds the file-type icon, the name, a slim bar of segments while unfinished, and one line of secondary text.
   - Pause / Resume / Retry sits at the right end [6], also while downloads are selected, so the rows never reflow.
   - **Tap the icon** to select the download (Gmail's sender picture): the icon turns into a ticked circle and the
     row takes the selection tint; tap the circle again to unselect it. The icon's whole 48 dp column, the row's
     height, is the target.
   - **Tap the rest of the row** to open it: a finished download opens its file, an unfinished one its own screen.
     It opens even while something is selected; only the icon and the Select all row change the selection.
   - **Long press** opens the download's menu and selects nothing (2026-12-18: "tap to open and tap n hold for
     options"; `row-menu.png`): **Open file** and **Share file** (dimmed until the file is there), **Share link**
     (the download's address, at any time), then **Remove…**, **Move to trash…** and **Delete…**, for that download
     alone. The row shows pressed while the menu is open; closed with nothing chosen, nothing changes.
   - **Thumbnails** (2026-12-03, Settings ▸ Files ▸ Show thumbnails, on): a finished picture, video or song with a
     cover shows a 40 dp picture with rounded corners in place of its icon (`list-thumbnails.png`); the others keep
     their icon, centred in the same 40 dp so the names line up. The picture is the selection target, as an icon is,
     and turns into the ticked circle while selected.
   - The list ends just above the bars (`main-end.png`, left): nothing floats over it any more, so the extra room of [35] is gone.
6. **Notes:** for a few seconds after an action, a note floats just above the bottom bar, as on every screen ("Added as a
   mirror of “file.zip”", "2 removed from the list" with Undo, "4 tabs closed" with Undo). <!-- humanize: ok -->
7. (Search downloads and Browse are no longer here: Search is a 🔍 in the title row, Browser a slot of the row;
   `phone/layout.md`.)
8. **The button row** [101]: **+ New download** [8] · **Start / Stop queue** (▶ or ■) · Browser · the tab button · ☰ (`phone/downloads-bar.png`).
9. Android's gesture bar.

Empty list [12] (`main-empty.png`, a first start: no page is open, so the tab button reads 0, and the queue
is stopped, so its slot shows ▶): the + sign, "No downloads yet", and "Tap + to add a link, the globe to find files on a page, or share a link from another app".
A filter with nothing in it says "Nothing here" with the filter's name.

### VPN note (`vpn.png`, `vpn-dark.png`) [46]

A slim note **just under the filter chips**, above the Select all row and the list, in the theme's soft tint:
(i) · "No VPN is on. Downloads use your own connection." · a text button **VPN settings** under it (opens the phone's
VPN settings) · **✕** at the right, on that second line.

- **When it shows:** the check is on (Settings ▸ Notifications ▸ Check for a VPN) and no VPN is active. Android reports
  whether any VPN is on; it can't tell which one, so the note names no provider and offers none.
- **Dismiss:** ✕ hides it. It stays hidden until the VPN state changes again: a VPN comes on and later goes off, and
  then the note shows once more. Restarting the app doesn't bring it back while the state is unchanged.
- **It never pauses or blocks a download.** It is a note only; nothing is sold or advertised in it.
- Turning the check off in Settings removes the note and stops asking Android. Turning it off and on again also brings a
  dismissed note back, so it can always be seen again even if no VPN ever comes on.
- Labels: ✕ has the accessible label **Dismiss** and the tooltip "Dismiss: hide this note until the VPN changes again";
  **VPN settings** is a text button, so its word is its label (it opens the phone's VPN settings).

### Search (`search.png`) [32]

- 🔍 in the title row turns the row into the field (`phone/search.png`): ← closes it, ✕ clears it; the button row
  goes under the keyboard.
- The chips count only what matches, and the list shows only the downloads whose name, link or note holds the text, with "2 of 12 downloads hold “ubuntu”" under them.
- Back closes the search and shows every download again.

### Selection mode (`selection.png`) [10, 11, 104]

- **Selection mode** starts with the first download selected (its icon tapped, or Select all) and ends with the
  last one unselected.
- **Title row:** ✕ and "N selected", tinted; nothing else, since the Select all row over the list does that job (one
  form of each command). Back or ✕ unselects everything and leaves selection mode. The chips stay.
- **Select all row** (item 4 above) stays where it is, its box showing a dash while some are selected and a tick,
  with the word Deselect all, once all are. ☰ ▸ Tasks ▸ Select all does the same from the menu.
- **At the bottom, over the button row** [104], in the same tint: **Resume · Pause · Remove · Trash · Delete · More**, each an icon over its word. One that doesn't apply is dimmed (Pause on a paused download). Search gives way to it while selecting; the middle slot stays + New download.
- **Rows:** a ticked circle in place of the file icon (or thumbnail), on the selection tint; Pause / Resume / Retry stay
  at their ends. A tap on the icon selects or unselects the row, a tap on the rest still opens it, and a long press still opens its menu.
- **More** opens a sheet with the rest of the context menu (spec §4.1): Open · Share · Rename… · Move to… · Description… — Add mirror… · Connections ▸ (Add connection, Remove connection) · Restart — Copy link · Properties. <!-- humanize: ok -->
  - Items that don't apply are hidden (Connections on a finished download) or dimmed (Open, Rename and Move to on an unfinished one).
  - The sheet ends at its last item; only the gesture bar's inset is under it.
- ☰ ▸ Tasks acts on the selection too.
- Paste on Downloads (from ☰ File ▸ Add from clipboard) opens Add links, as ⌘V does on the desktop.

## ☰ Main menu (`main-menu.png`, `browser-menu.png`) [2, 66, 105]

☰ is the last slot of the button row on both homes, and opens **one sheet everywhere**, Edge's menu sheet [66]: a
handle, a grid of labelled icons, then the app's menu as text rows, ending at its last item.

- **The grid's first row, everywhere:** New tab · New incognito tab · Favorites · History.
- **On a web page's tab, three more rows** (`browser-menu.png`): Add to favorites (Remove from favorites on a saved page)
  · Find in page · Share · Desktop site — Reader view · Translate · Save as PDF · Print — Full screen. On a blank tab they're all <!-- humanize: ok -->
  dimmed (nothing to act on); Reader view is also dimmed on a page with no article.
- **Then the app's menu as text:**
  - **File** ▸ New download… · Browser · Add from clipboard · Import links… · Batch download… · Export links…
  - **Tasks** ▸ (spec §4; `MainMenu.kt`) Select all (Deselect all once all are; on Downloads only) · — · Resume · Pause · — · Start queue · Stop queue · — · Stop all · — · Add mirror… · Properties · — · Rename… · Move to… · Description… · — · Remove ▸ · Move to trash ▸ · Delete ▸ <!-- humanize: ok -->
    - **Remove**, **Move to trash** and **Delete** ▸ each: Selected… · — · All finished… · All unfinished… · All missing files… · Entire list… (each asks first) <!-- humanize: ok -->
    - They act on the selection, or on the download whose screen is open. Items that need one are dimmed when nothing is selected; Resume with nothing selected starts the waiting downloads (spec T2). Start queue is dimmed while the queue runs, Stop queue while it's stopped.
  - **Help** ▸ Herb's Download Manager Help (opens `HELP.md` on the desktop app's page: the Android version has no page of its own)
  - —
  - **Trash** [40] · Settings (each opens over the screen in sight, or comes back to the top if open [99]) · About Herb's Download Manager
  - —
  - **Exit** (last). Android has no Exit of its own; this one stops the background service.
- **A submenu** (File, Tasks, Help, Remove, Move to trash, Delete) takes the sheet's place, with ← and its name at the top; ← goes back.
- Drag down, Back or a tap outside closes it.

The desktop's Edit, View and Window menus aren't here: Android has its own menu for text and has no windows, and
View's two items went elsewhere (Search is 🔍 in Downloads' title row, Keep on Top isn't on a phone). The
shortcuts aren't either: a phone has no keyboard. Ctrl+N, Ctrl+V and Ctrl+F still work from a hardware keyboard,
and the menu shows them only when one is attached.

## New download sheet (`add-sheet.png`) [13–18]

New download (the + at the start of Downloads' row, ☰ ▸ File ▸ New download…, or a page's download [45]) is an
**Android bottom sheet** (Material's modal bottom sheet, Android's own pattern for a short form
over the list), not a dialog near the top as convention 13 has it on the desktop. It rises from the bottom, over the
screen in sight or over the app that shared the link (`share.png`), so the thumb reaches its buttons and the keyboard pushes it
up. It **ends just under its button row**: only the gesture bar's inset is below the buttons, no empty band. Top to bottom:

1. Drag handle and the title "New download".
2. **Link** with a Paste button. It is filled from the clipboard when that holds a link.
3. **Mirrors**: one line ("none · other servers with the same file") with **+ Add**. Each added mirror becomes a line of its own with ✕.
4. **Name**.
5. **Save to**: the folder's name, with a folder button that opens Android's folder picker. It defaults to Download.
6. **Connections**: − 32 +.
7. **Size line**: "4.0 GB, resumable · 120 MB downloaded already". It starts early, as on the desktop.
8. **Stream: Audio only**: a switch, shown only for a stream's link.
9. **Cancel** · **Add to queue** · **Download** (filled, the default).

With the keyboard open, the sheet rises to the full height and scrolls; the buttons stay above the keyboard.
A name already in use asks the desktop's question (§5.6) in a dialog: Keep both (default), Skip, Replace.

## Add links (`add-links.png`) [19]

A pushed screen, for a pasted or shared text with several links, a web page, Import links or Batch download (one per
share or paste; Download, Add to queue or Cancel closes it and shows the screen it came from).

- **Title row:** "Add links" over where the links came from.
- **Filter field**, then "5 found · 3 checked" and Select all.
- **Rows:** checkbox, name, then size and folder (or "Offline (404 Not Found)" in red).
- **Switches:** "Treat as mirrors of one file" and "Audio only, for streamed videos", each shown only when it applies.
- **Over the button row** [104]: "3 links checked: 2 downloads, 1 with a mirror", with Cancel, Add to queue and Download.

## A download's screen (`detail.png`, `detail-info.png`) [20–23, 37, 104]

1. **Title row:** the file name over its state ("Downloading").
2. **Bar of segments** (green done, accent working, grey waiting, empty still to fetch).
3. **Figures:** 47% · 1.9 GB of 4.0 GB, and under it 6.2 MB/s · 6 min left.
4. **Tabs:** Info · Connections · Mirrors · Options.
   - **Info:** link, folder, size and resumable, added and finished, checksum and its result, and the description with ✎.
   - **Connections:** "14 of 32 connections working" with − and +, then one row per connection: source, state, byte range.
   - **Mirrors** [37]: one row per source.
     - Each row has a checkbox (use this source or not), the address, and state · connections · speed. Failed, Different file and File changed show in red.
     - Tap a row to pick it (it's highlighted). Under the list: **Make main link** and **Remove** act on the picked source; **Add mirror…** adds one. Remove is dimmed for the main link (Make another one main first).
   - **Options:** the download's connections, speed limit (switch, number, unit) and the checksum to verify (algorithm, expected value with Paste).
5. **At its foot** [104]: **Pause** (Resume while paused) · **Restart** · **Share** · **Remove** · **Trash** · **Delete**, each an icon over its word. Share is dimmed until the file is finished. Add mirror… is in the Mirrors tab and in ☰ ▸ Tasks.

It opens from a row of the list as a pushed screen [97] (the same row again brings it back to the top). ← or Back
shows the screen it came from [100]; leaving it never stops the download. ☰ ▸ Tasks acts on this download.

## Settings (`settings.png`) [24, 25]

- **A pushed screen** [97]: the top app bar with ← and "Settings", then the list; no bottom row. Site permissions
  opens over it (Back returns to Settings).
- **One scrolling list in groups.** Each row shows its value as secondary text, and a change applies at once.
  - **Language** (2026-12-04, first, above the groups): its value is the language picked, or "Follow the phone (Español)". It opens a page over Settings: Follow the phone, English, Español, then each imported language ("Imported · 312 of 340 texts translated, the rest in English", with a Remove button and its question), a line on how to translate, and the button row **Export English** (saves `Herb's DM - English.json`) · **Import**. The whole app (and the core's texts: statuses, sizes, messages) changes at once; an import's result shows in a dialog that names what it left out. <!-- humanize: ok -->
  - **Downloads:** Save to · Connections per download · Connections per server · Simultaneous downloads · Speed limit, all downloads · Retries per source · When a file exists
  - **Files:** Look for checksum files · Keep the server's date · Show thumbnails
  - **Notifications:** When a download finishes · **Check for a VPN** (switch, on by default; its line under it: "Shows a note when no VPN is on") [46]
  - **Streams:** Video quality · Audio language · Subtitles
  - **Scheduler:** Start the queue at · Stop the queue at · Days
  - **Servers:** Server limits (Forget). No Sign-ins and no Administrator Password (2026-12-08, bugs.md H35): a server's login is asked for once per session [28], and the phone's password manager keeps passwords
  - **Browser** (`settings-browser.png`) [86–95]: Search engine · Text size · Passwords · Site permissions · HTTPS-Only mode · Clear browsing data; the third picture of `settings.png` is now "scrolled further", Browser comes after Network
- The picture now has three phones (Settings, scrolled, scrolled to the end) so the new row fits without crowding; the groups and their order are unchanged.
- **Network ▸ Only on Wi-Fi** (I accepted, 2026-12-02): off by default; when on, downloads wait while the phone is on mobile data and go on by themselves over Wi-Fi.
- **Left out on Android:** Watch the clipboard (Android lets only the app in front read it), and the scheduler's "when the queue is done" (the app can't sleep or shut down the phone).

## Questions (`delete.png`, `quit.png`) [33, 34]

Both are dialogs near the top that end at their last line, over a dimmed screen.

- **Remove, Trash and Delete are three commands** (2026-12-03: "Trash sends the file to the bin, while delete
  deletes it permanently; apply to the entire app"; Remove beside them since 2026-12-08), side by side in selection
  mode, a download's screen, ☰ ▸ Tasks and the long-press menu, mildest first. Each asks first:
  - **Trash** asks, "Move 2 downloads to the trash?" ("Their files go to the trash (☰ ▸ Trash), where you can restore
    them."): **Cancel** · Move to trash. The entries and their files go to ☰ ▸ Trash, and the note says **"2 moved to
    the trash"** with **Undo**; later, ☰ ▸ Trash ▸ Restore puts them back.
  - **Delete** asks, "Delete 2 downloads permanently?" ("Their files are erased from the phone. This can't be
    undone."; `delete.png`): **Cancel** (filled, the default, on the left) · Delete. Nothing goes to the Trash and
    the note says **"2 deleted"**, with no Undo.
  - **Remove** (since 2026-12-08, a third command beside them) asks, "Remove 2 downloads from the list?" ("Their files
    stay in Download."): **Cancel** · Remove; "2 removed from the list" with Undo. The old Delete question with two
    choices is gone (`phone/layout.md`, Remove, Trash and Delete).
- **Exit** while downloads run: "Exit while downloads run?" / "They pause, and go on the next time you open Herb's DM." with **Cancel** (filled, the default, on the left) and Exit (spec §10).

## Notifications (`notification.png`) [27, 28, 39]

- **One download running** (`notification.png`, left):
  - The small icon [39], "Herb's DM · 6.2 MB/s" above the file name.
  - "1.9 GB / 4.0 GB · 6 min left" under it, then the bar of segments (Android 16 and later; a plain bar before).
    The file in 10 equal parts, as many coloured as tenths are done (the most-fetched ones): blue where a connection
    works now, green otherwise, the rest the track (the coloured length is what's done, to a tenth):
    Android 16 draws at most 10 segments (11 or more and it draws one full bar, as if done).
  - Buttons: Pause, Stop all. Tapping it opens that download's screen.
- **Two running, folded into one** (`notification.png`, right): one notification, "2 downloading · 42%", "9.3 MB/s · 6 min left", a line per file with its own percentage, one bar, and Pause all and Stop queue. Tapping it opens the list.
- **Finished:** "Finished: name" with Open. Settings ▸ Notifications turns this off.
- **Failed:** "Failed: name" with the reason (its own channel, Failed downloads); tapping it opens that download. Finished
  and Failed notices are one group with a summary.
- **Waiting for Wi-Fi:** while Only on Wi-Fi holds downloads back, the progress notification says "Waiting for Wi-Fi
  (Settings ▸ Only on Wi-Fi)", without buttons; tapping it opens the list.
- **Notifications off:** Settings ▸ Notifications starts with "Notifications are off" over "Turn them on in Android's
  settings", which opens them; after "Don't allow" at the first add the note says so with Turn on.
- **How the combined figures are computed:** the percentage is bytes done over bytes in all, summed over the running rows: (1.9 GB + 84 MB) / (4.0 GB + 690 MB) = 1.984 / 4.69 = 42%, not an average of 47% and 12%. The speed is the sum (6.2 + 3.1 = 9.3 MB/s). Time left is that of the download that finishes last (ubuntu, 2.1 GB at 6.2 MB/s = 6 min). `mockups.py` computes all three from the rows.
- **No Keep on Top window** (decision 1): the notification is the progress shown outside the app.

## Trash (`trash.png`) [40]

Herb's DM's own Trash (decision 2), from ☰ ▸ Trash: a pushed screen [97].

- **Title row:** "Trash" over "3 files · 4.1 GB".
- **Over the list:** the **Select all** row, which reads **Deselect all** once every file is picked (as on Downloads).
- **At its foot** [104]: Restore · Delete permanently · Empty trash. Restore and Delete permanently act on the picked files and are dimmed until one is picked.
- **Rows:** the file's icon (a tick once picked), its name, then size · the folder it came from · when it was deleted. Tap a row to pick it.
- Under the list: "Files stay here until you delete them permanently or empty the trash. Restore puts a file back in its folder and its download back in the list."
- **Empty trash** asks "Empty the trash?" / "3 files (4.1 GB) are deleted for good. This can't be undone." with Empty trash and **Cancel** (the default). **Delete permanently** asks "Delete permanently?" the same way for the picked files.
- How long files stay is not drawn: nothing empties the Trash by itself here (open question).
- **Notes:** for a few seconds after an action, a note with its way back floats just above the bottom bar ("1 restored", or "2 removed from the list" with Undo when the list was changed just before).

## In-app browser (`browser.png`, `browser-download.png`) [41–45]

Decision 3, taken 2026-12-02: **GeckoView with the uBlock Origin add-on** (its Mozilla-signed `.xpi`), and the desktop
browser extension running unchanged inside it, linked to the app by `android/app/src/main/browser/android.js`.
Words typed in the address field search with Google: Android tells apps no default search engine.

- **How it's reached** [41]: the globe (**Browser**) in Downloads' button row, ☰ ▸ File ▸ Browser, Tabs, and ☰ ▸ New tab. The empty list names it too. Browse shows the page tab last in sight, or opens a new tab showing its Favorites and Most visited [83], the address field unfocused and the keyboard down until a tap on the field; ☰ ▸ New tab focuses it [56].
- **The bars are at the bottom, as in Edge for Android** [62] (2026-12-03; `browser.png`). From the foot up:
  - **The button row** [62, 101]: five slots, as on Downloads, sharing the screen's full width (72 dp each on a 360 dp phone, the icon centred in each; Edge 158 does the same with its 64 × 52 dp buttons), icons only: **‹ Back** · **› Forward** (dimmed with nothing to go forward to) · **Downloads** [42] (the Downloads home; Edge's middle slot, which Edge itself lets people change) · **the tab button** [54] · **☰** [66]. No text under them, as in Edge; each has its tooltip and label (table below; drawn in `bar-tooltips.png`).
  - **The address field** [63], a full-width rounded field over the row: the ad blocker's **shield and count** at its start (where Edge shows the page's info), the **host** ("releases.example.org", the whole of it; the full address shows while editing), **⟳ Reload** at its end. It looks like the search fields: the screen's colour with a thin outline, light and dark (browser.svg); an incognito tab's field takes the tint's own colour with no outline (incognito.svg); while editing it is the darkest, outlined blue (new-tab.svg). Tapping it edits: the field rides on the keyboard with the button row under the keyboard, and History and Favorites suggest as you type [84]. It takes a web address or words to search with the search engine in Settings [87].
  - **A strip** [65] over the field, only when the tab is in a mode: Incognito (with Close all), Reader view (with Aa and Close), translating or translated (with Cancel or Show original).
  - **Found on this page** [64] (2026-12-18: the circle only, the labelled button retired; `found-move.png`): a 40 dp
    round button (48 dp touch area), filled, with a list-and-magnifier icon (not the Downloads slot's arrow) and the
    count in a small badge on its top right corner (99+ past 99; no badge, outlined and dimmed, with nothing found). Its
    **home** is over the page's foot at the right, just above the bars; at home a note with Undo never covers it: it
    rides up above the note while it shows (`browser-menu.png`, `long-press.png`, `incognito.png`). A tap opens the
    sheet. **It moves**: a finger that drags it (with nothing found too) lifts it (1.1x, with a shadow) and carries it
    anywhere over the page, never over the status bar or the bars; while it is dragged its home shows as a faint dashed
    ring. Let go within 64 dp of home, it snaps exactly home with a short buzz; let go farther, it stays there, in every
    tab, until the app restarts (then it is home again). Away from home it stays put when a note shows, and the helper's pop-up keeps clear only of home (the page's foot); a circle moved over a pop-up covers that part of it until moved again. TalkBack reads
    "Found on this page (N)" and, away from home, offers **Put back** as an action. No tooltip.
- **The page** fills the screen from the status bar down to the bars; nothing sits at the top.
- **The shield** [43] shows how many items were blocked on this page (12). Tapping it opens a panel near the top: "Ad blocker", "uBlock Origin's filter lists", "12 blocked on this page" (ads, trackers, pop-ups), and a switch **Block ads on releases.example.org**, on by default. Off loads that site's ads and is remembered for that site only (uBlock Origin's own power switch works per site).
- **Downloads and Found on this page** [42, 44, 64]: Downloads is the middle slot of the button row (it shows Downloads; this page stays open in its tab); Found on this page (5) floats above the bars, its count growing as the page loads or plays more. The shield's panel [43] opens above the bars, over the page's foot.
- **Found on this page** [44] opens a bottom sheet that ends at its last line, the desktop extension's popup list:
  - **Played on this page:** a card per video or sound the page played or streams: a picture, the kind's badge (HLS, MP4, MP3), the name, then facts (quality, length, size, server), a quality picker for streams, **Add to queue** and **Download**. A video's card [108] (2026-12-04, cut to MP4 and MP3 on 2026-12-10; `found-format.png`) puts its pickers on a row of their own, since with the two buttons they don't fit a phone's width: **Quality** at the left, **Format** at the right ("MP4 video ▾", one width for every choice, its right edge in line with Download's), then Add to queue and Download on the next row. Format's menu drops from it: **MP4 video** (the default, ticked when chosen) and **MP3 audio**, as the extension's pop-up offers on a computer (2026-12-06: "Simplify the extension download as MP4 and MP3 only"); MP3 is dimmed with its reason under it [109] for a whole video file other than MP4 ("This video is one whole file: it's saved as the site sent it."; a whole MP4 file offers MP3 like a stream). MP3 is kept as it came when the sound is MP3, else converted by the app at the sound's own quality (Part I §15). MP3 takes the Quality picker away (the sound has one quality); Format stays where it was. A sound's or a picture's card has no Format. Format's label "Format: MP4 video", its tooltip "Save it as MP4 video, or only its audio as MP3. An MP3 made from other audio is re-encoded, at that audio's own quality."
  - **Files on this page:** a row per file the page links to or loaded, with a checkbox, a 40 dp thumbnail (a picture, a video's frame or a song's cover, fetched with the page's cookies; else the type's icon), the type's badge (PNG, ZIP, PDF…) before the name, size · server, and the **At least** size filter (2026-12-03, `found-files.png`).
  - With files ticked: "2 selected" · **Add to queue** · **Download**.
  - **Clearing the list** [106] (2026-12-03: "No option to clear found on this page results like in the
    extension"), as the extension does: **✕** at the top right of each card and at the end of each file's row
    (label "Remove NAME from this list", tooltip "Remove from this list") takes that item off this tab's list; **Delete
    All** at the sheet's top right (its word is its label; tooltip "Delete all" over "take every item off this list
    (they stay off until Reload or another page)", `browser.png`, right) takes every item off. Either way the items stay off until the page is
    reloaded or another page opens; what the page plays or loads afterwards comes in again. Delete all closes the sheet
    and leaves the note "Found list emptied" with **Undo** above the bars (`browser.png`, fourth), Found on this page
    reading (0) above the note; ✕ on one item leaves the sheet open, its count one less, with "Removed from the list" and **Undo**
    just above its selection bar (`browser.png`, fifth). Nothing
    already in the download list is touched.
- **The helper's pop-up** [110] (2026-12-04: a tap opens it, no long press needed; `helper-formats.png`): the helper's button (the extension's, Part I §13; 44 px on a touch screen, level with the middle of the video, its near edge 48 px right of it, as approved 2026-12-03; Herb's DM's own icon in it) opens its pop-up with a tap (a long press does the same), under the button, centred on it and at least 8 px from the screen's edges, its foot clear of Found on this page (the last 56 px of the page's view in the top frame) (above the button when there's no room below; beside it, left or right, in a frame too short for either; in a frame too small for any of those but wide enough for both side by side (about 270 px, as MDN's output frame), against the frame's side with more room, the button moving beside it until the pop-up closes; in a frame narrower still, the pop-up covers the button until it closes), drawn by the page script in its own dark colours on a light or dark page (opaque, rgb 28,28,30, a thin light edge; buttons rgb 44,44,46 with a light edge). Over a video: **Quality** (a small grey title over a drop-down list, the phone's own list when tapped; only when the stream or YouTube video has more than one), **Download as** (a small grey title), a row **MP4 video · MP3 audio** (2026-12-10: MP4 and MP3 only, as on a computer), a divider, then **Cancel · Hide**. Over a picture or a sound: **Download** across the pop-up, a divider, **Cancel · Hide**. Every row is two equal columns as wide as the widest label (10 px each side, a Spanish label too), so no label wraps. A tap on a format downloads the video that way, in the quality chosen (MP3 takes none), at once (the button turns green with ✓). A format it can't make is dimmed [109]; tapping it shows the reason in the title's place ("This video is one whole file: it's saved as the site sent it."), and the pop-up stays open. A pop-up taller than its frame (a framed player with Quality shown, 2026-12-05) drops its two titles, so Cancel and Hide stay in sight; if a reason then still makes it too tall, the reason takes Quality's place until it closes (the quality picked still applies). Cancel closes it, as a tap elsewhere does; Hide takes the button off that video until the page loads again. TalkBack reads it as a dialog; a dimmed button reads as unavailable, with its reason.
- **A page starts a download** [45] (a tapped download link or a file the page sends): instead of saving it, the browser opens the **New download sheet** over the page with the link, the name and the size filled in, and the line "From releases.example.org, with its cookies": the page's cookies, its address (the referrer) and the browser's User-Agent go with the download, as the extension sends them (background.js), so guarded links work.
- **Back** goes back a page; from a tab's first page, as Back [100] says. Going to another tab keeps this one as it was.

**From the desktop extension** (`extension/popup.html`, `popup.js`, `background.js`): the two lists and their
headings ("Videos and sounds played on this page" shortened to "Played on this page", "Files on this page"), each
card's picture, kind badge, name and "facts · host" line, the quality picker, Download and Add to queue on each
card, the "At least" size filter, the selection bar (N selected · Add to queue · Download), and taking the
browser's downloads with the page's cookies, referrer and User-Agent (the popup's "Take over downloads" switch, always
on here). **Left out** for now: Select all, the list's order and Naming Rules (open questions in the
handoff). **New on Android:** the browser itself, its address row and the ad blocker's shield.

## The browser's History, Favorites and Incognito (`browser-menu.png`, `history.png`, `favorites.png`, `incognito.png`, `browser-tooltips.png`) [47–53]

My request (2026-12-02): "I also want the builtin browser to support history (viewing/clearing), incognito mode
and favorites. It should act as a browser." The address row stays exactly as approved in `browser.png`.

- **☰ in the browser** [47, 48] starts with the browser's own items, then the app's menu exactly as on every other
  screen [2]. Text only, one left edge, like the main menu:
  - Now (2026-12-03) the sheet of labelled icons described under "☰ in Browse" below [66]; Add to favorites, Favorites
    and History are in its grid, Incognito became New incognito tab [59].
  - **Desktop site** (2026-12-03, WhatsApp Web turns phones away) is the grid's tile [68]: the page loads again as a
    computer's browser at a computer's page width, the tile tinted (read "On") while it is; again, the phone's site.
  - **Add to favorites** [47] keeps the page you're on, under its title; the item then reads Remove from favorites. Either
    way a short note shows for a few seconds above the bottom bar, with **Undo** [53].
  - **While incognito** the same items show; Close all, on the strip, ends incognito (History shows the pages from before;
    incognito pages are never in it).
  - On the other screens ☰ is unchanged; Browse is the way into the browser, and these items are reached from there.
- **History** [49], a full screen like Trash:
  - A pushed screen [97]. **Top app bar:** ← and "History" over "7 pages".
  - **Title row:** 🔍 opens **Search history** in the top app bar (← · the field · ✕), as Search downloads [32]; dimmed while History is empty.
  - **At the foot:** **Clear history…** [50] alone, a labelled command (icon over word); hidden while searching.
  - **The list:** newest first, grouped by day under "Today", "Yesterday", then the weekday and date. Each row: the
    site's small icon, the page's title, then site · time (at large text the title takes up to two lines, and the time
    its own where one line can't hold both). **Tap** opens the page in the browser. **✕** at the right
    end removes that page at once, with "“Blender 4.3” removed" and **Undo** [53].
  - **Search** works as in Downloads: the field rides on the keyboard with ✕, the list shows only the pages
    whose title or address holds the text, with "3 of 7 pages hold “ubuntu”" under them.
  - Empty (`history.png`, right): a history sign, "No pages yet", "Pages you visit show here, newest first. Incognito
    pages don't."; Search and Clear history… are dimmed.
- **Clear history?** [50], a dialog near the top: "Takes visited pages out of History. Favorites, downloads and
  cookies stay." Then one choice: **Last hour** (the default) · **Today** · **Everything**, each with how many pages
  it takes. **Clear** and **Cancel** (filled, the default). It can't be undone, so it asks; the count says how much.
- **Favorites** [51], a full screen:
  - A pushed screen [97]. **Top app bar:** ← and "Favorites" over "6 pages"; no bottom row. No search: the list is short.
  - **Rows:** the site's small icon, the name, the address, and **✎ Edit** at the right end; no dividers, as in History. Newest added last. **Tap**
    opens the page.
  - **✎** opens **Edit favorite**: the Name field (focused), the address under it, and **Remove** · **Cancel** ·
    **Save** (filled). Remove takes it off at once with "“Ubuntu releases” removed" and Undo [53] (`favorites.png`, right).
  - Under the list: "While browsing, ☰ ▸ Add to favorites keeps the page you're on here."
  - Empty: a star, "No favorites yet", "While browsing, choose ☰ ▸ Add to favorites to keep the page here."
- **Incognito** [52]:
  - **Way in:** ☰ ▸ New incognito tab (since tabs [59]). It opens an empty incognito tab with the address field focused, and a page in the
    middle that says what it means: not in History, not reopened by Browse; Close all deletes its cookies and site data (signed
    out of each site used); downloads still go to the list and favorites are kept.
  - **Looks:** the status bar, address row and bottom bar take a dark violet tint (a stand-in, the same in light and
    dark), and a **strip** just above the address field [65] reads "Incognito · not kept in History" with **Close all**. Everything else
    (Back, Forward, the shield, ⟳, ☰, Downloads, Found on this page) works as usual. On the empty incognito page
    **Found on this page (0)** is outlined and dimmed, as it is on any page with nothing found.
  - **Way out:** **Close all** on the strip, the only one. It deletes the session's cookies, site data, cache and its
    back/forward list, and goes back to the page that was open before, with the note "Incognito tabs closed; cookies
    deleted" [53]. Exit, or Android closing the app, ends it the same way.
  - **While it's on**, going to the list (Downloads, Back from the first page) keeps it: Browse comes back to the
    incognito page, strip and all.
  - **Nothing is remembered:** no History, not the last page, not the ad blocker's per-site switch. Downloads started in it
    go to the list as usual, with the page's cookies sent once for that download (as [45]); the list keeps them.
  - The ad blocker and Found on this page work as usual.

**From** (rows 47–53 of `references.md`): the menu holding History, Favorites and the private mode is every phone
browser's (Firefox, Chrome, Lightning and 1DM, ADM); grouping by day, the search and the time range from Firefox; the
private tint and "deleted when it ends" from Firefox, and "downloads and bookmarks stay" from Chrome; remove one page from
1DM's long-press "Remove from history" made a visible ✕. **Ours:** Add to favorites turning into Remove from
Favorites in the same place, the strip with Close all, and one browser page in place of private tabs.

## Tabs (`tabs.png`, `tabs-more.png`, `tabs-modes.png`, `tabs-modes-more.png`) [54–61, 96–100, 107, 111–115]

My request (2026-12-03): "the browser should support tabs", then the same day every full screen of the app as a
tab (above, [97]). Each web tab is a page of its own, with its own Back and Forward, its own **Found on this page**
list and its own ad-blocker count.

**One mode at a time** (2026-12-06, "Approve as drawn"; `tabs-modes.png`, `tabs-modes-more.png`) [111–115]:
Tabs shows your tabs or the incognito tabs, never both, with no switch at the top.

- **The tab button** [54, 111]: a rounded square holding the number of open pages (Downloads is no tab, so with no
  page open it reads 0), the fourth slot of the button row on both homes, just left of ☰, where Edge puts it. Past 99 the square shows ∞. On an incognito tab, and
  on Tabs showing the incognito tabs, it counts those, in the violet tint (0 with none open). **Tap:** opens Tabs in the
  mode of the tab in sight; again, back to that tab. **Long press**, from any tab: switches normal ↔ incognito both ways
  and shows Tabs in the new mode, with a haptic tick and the note "Incognito tabs · hold again to go back" or "Your
  tabs". It has no tooltip (the hold is the switch). TalkBack: the custom action "Switch to incognito tabs" (or "Switch
  to your tabs").
- **Tabs** [55, 96], Edge's tab page with the app's bar:
  - **At the top:** your tabs start right under the status bar; the incognito tabs under the violet status bar and the
    strip "Incognito · not kept in History", with the bars in the violet tint too (also with none open). No ← and no ☰
    up there: both are in the row.
  - **The list:** every page of the mode in the order they were opened (only web pages are tabs; Downloads has no
    row [98]: it is the middle slot), each with its site's first letter on a grey tile [97] (a globe with no address), its title, a line (site · "N found" [58]), and
    **✕** at the right end. The tab in sight is marked: a tinted card with a bar at its left (TalkBack:
    "current tab"), in the violet tint among the incognito tabs. **Tap** a row shows that tab.
  - Under the list, one line: "Tap a tab to show it. Hold the tab button for incognito tabs. Your tabs come back after
    a restart." (Incognito: "Tap a tab to show it. Hold the tab button to go back to your
    tabs.") The list ends with 72 dp of room under it, so its last row and the hint scroll clear of the circles.
  - **None open:** the tabs icon in a circle, "No open tabs" and "+ New tab opens a page; Downloads is always there,
    from the middle button."
  - **Incognito with none open:** the mask in a circle, "No incognito tabs", "New incognito tabs aren't kept in
    History; closing them deletes their cookies." and "Hold the tab button to go back to your tabs."
  - **Circles over the list's end** [56, 113]: 40 dp round buttons floating just above the bars (a note comes under them
    and lifts them), each with a long-press tooltip, its name over what it does. Your tabs: **Close all** (outlined, at
    the left; two stacked tabs with an ✕, apart from a row's ✕; dimmed with no tab open) and **+ New tab** (filled,
    at the right). Incognito: **Close incognito tabs** (outlined, an exit glyph; dimmed with none open; no Undo) and
    **+ New incognito tab** (filled in violet). The button row's tab button shows pressed; ‹ (or Back) returns to the
    tab in sight.
  - ✕ on a row: "Tab closed" with **Undo** just above Close all (`tabs.png`, right).
  - No thumbnails and no grid: a row reads like History and Favorites.
- **New tab** [56] (☰ ▸ New tab, or Tabs ▸ New tab) opens a blank web tab just after the tab in sight, with the
  address field focused and the keyboard up. **New incognito tab** (☰, or + in the incognito Tabs) does the same in the
  violet tint with the strip. A touch on the tab before the keyboard has come (a hold on the tab button, a tile) leaves
  the field unfocused, so the button row stays under the finger. Downloads' **Browser** (the globe) opening a new tab
  or a blank one leaves the field unfocused and the keyboard down: the tab shows its Favorites and Most visited [83],
  and a tap on the field brings the keyboard.
- **Closing** [57]:
  - **✕** on a row closes that tab at once, with "Tab closed" and **Undo**; Undo puts it back in its place (a page
    loads again and its Found list fills again).
  - Closing the tab in sight shows the one below it in the list (or above, if it was last).
  - **Close all** closes every page and shows Downloads, with "4 tabs closed" and **Undo** over its bottom
    bar (`tabs.png`, fourth); closing the last other tab with ✕ shows Downloads too. Downloads is always there, so no
    blank tab is made for it (as the earlier draft did).
  - **Back** at a tab's first screen closes a tab another tab opened and shows that one [60, 100].
- **Found on this page and the shield follow the tab in sight** [58]: a tab out of sight keeps finding what its page
  loads; closing a tab drops its list (what was added to the queue stays in the list).
- **Incognito tabs** [59]: only web pages.
  - All incognito tabs share one session (one set of cookies), kept apart from the normal tabs.
  - Each keeps the violet tint and the strip "Incognito · not kept in History" with **Close all** (`incognito.png`).
  - **Close all** (on the strip, or Close incognito tabs in the incognito Tabs) closes every incognito tab, deletes their cookies, site
    data and cache, and shows the normal tab that was in sight, with "Incognito tabs closed; cookies deleted".
    Closing the last incognito tab with ✕ does the same. Neither has Undo: the cookies are gone.
  - ✕ on one incognito tab while others stay: "Tab closed" with **Undo**.
  - Switching to a normal tab doesn't end incognito: its tabs wait in the incognito Tabs (hold the tab button) until Close incognito tabs, Exit,
    or Android closing the app.
- **A page's new-window links** [60] (`target=_blank`, `window.open` after a tap) open in a new tab, shown at once,
  in the same mode; `window.close()` from a page closes its tab. Pop-ups a page opens by itself stay blocked.
- **After a restart** [61, 107]: every normal page reopens in its order, with the one that was in sight in
  front and each page's Back and Forward list; a page loads when it's first shown. Incognito tabs are never kept.

**From** (rows 54–61, 96–100 of `references.md`): the count square beside the menu from Firefox, Chrome and Edge; the
switcher as a list with ✕ per tab, "Tab closed" with Undo from Firefox; normal and private tabs as two sections from
Firefox and Edge; Back closing a tab another opened from Firefox and Chrome. **Ours:** pages as tabs with their site's letter, Downloads as the
home that is no tab and never closes, and each page's found count in its row.

## Firefox's browser features in Browse (`browser-menu.png`, `find-reader.png`, `translate.png`, `long-press.png`, `prompts.png`, `prompts-more.png`, `new-tab.png`, `settings-browser.png`, `settings-browser-more.png`) [62–96]

My request (2026-12-03): "add all browser features from the source browser", the source being Firefox for
Android (Browse runs on its engine, GeckoView); the list and what was left out are in `firefox-features.md`. Then the
same day: "rebase HDM's for Android's UI based on Edge for Android, toolbar on the bottom, icons same size as edge
uses": Browse takes Edge's arrangement (bars at the bottom, ☰ as a sheet) and Firefox's list of features. Edge's
Copilot, sign-in, rewards and news feed are left out.

- **☰ in Browse** [66], Edge's menu sheet (a handle, then labelled icons in a grid), ending at its last item:
  - **Grid, four to a row, each an icon over its name:** New tab · New incognito tab · Favorites · History — <!-- humanize: ok -->
    Add to favorites (Remove from favorites on a saved page) · Find in page · Share · Desktop site (a check on its
    tile when on, per tab) — Reader view · Translate · Save as PDF · Print.
  - **Then the app's menu as on every screen** [2], text rows: File ▸ · Tasks ▸ · Help ▸ — Trash · Settings · About
    Herb's Download Manager — Exit.
  - The same items while incognito. On a blank tab the whole page part (Add to favorites, Find in page, Share, Desktop
    Site, Reader view, Translate, Save as PDF, Print) is dimmed (`browser-menu.png`, right); Reader view is dimmed on a
    page with no article. On Downloads the page part isn't shown [105].
  - Drag down, Back or a tap outside closes it.
- **Find in page** [67]: the field ("ubuntu"), "2 of 7" inside its end, **▲** · **▼** · **✕**, riding on the keyboard in
  place of the address field; matches are marked on the page, the current one stronger. Enter or ▼ goes to the next.
  With none: "0 of 0" in red, ▲ and ▼ dimmed (`find-reader.png`, right). ✕ or Back closes it and drops the marks.
- **Desktop site** [68]: the page reloads asking for the desktop version; the check stays on that tab only, and a new tab starts without it.
- **Full screen** (2026-12-03: "a minimal or fullscreen mode on the browser mode to be able to access webpage
  controls without having them obscured by HDM's own ui"; a tile on a row of its own after Print, `browser-menu.png`):
  the address row, the button row, Found on this page and Android's status and navigation bars go, and the page takes
  the whole screen (`full-screen.png`). A round see-through button (40 dp, ⤡) at the right edge, a little above the
  middle, brings them back and can be dragged up or down out of the page's way; Back does the same without leaving the
  page. Per tab; a page's own video full screen [81] works as before.
- **Share** [69]: Android's Sharesheet with the page's title and address.
- **Reader view** [70]: the page's article alone (title, site · minutes to read, text; pictures and their captions
  left out, and an infobox with them), and the strip "Reader view"
  with **Aa** and **Close**. **Aa** opens a sheet: Font Sans serif | Serif, Text size − 100% +, Colours Light | Sepia
  | Dark, each choice filled with its colours; Light follows the app's theme (a dark page in dark mode). Kept for every reader page. Close (or Back) shows the page again. Found on this page keeps working.
- **Translate** [71]: ☰ ▸ Translate opens "Translate this page?" with **From** (the page's language, found by the
  engine) and **To** (the phone's language), the note "German needs a one-time download of about 22 MB from Mozilla
  (free, no account); after that it translates on the phone", and **Not now** · **Translate**. The size is the one
  Gecko reports for the pair (`checkPairDownloadSize`; German → English 22 MB on 2026-12-03, where earlier sources
  said about 32 MB); a pair without English goes through English and takes two, and the note gives their size.
  While its language downloads, the strip says so with a bar and **Cancel** ("Downloading German · about 22 MB": GeckoView reports no progress, so the bar runs without a figure); then "Translated from German" with
  **Show original**. The languages are kept; Clear browsing data can remove them. No offer pops up by itself.
- **Save as PDF** and **Print** [72]: both open **Android's own print sheet** (the system's print service) with the page;
  Save as PDF picks its "Save as PDF" printer, so Android asks where to keep the file. Nothing of ours is drawn for it.
- **Long press** [73, 74, 75], each a sheet ending at its last item, its head naming what was pressed:
  - **On a link** [73]: the link's text and address, then Open in new tab · Open in incognito tab · Download with
    Herb's DM · Copy link · Copy link text · Share link. On an incognito tab, Open in new tab isn't there (Firefox does
    the same): Open in incognito tab is the way.
  - **On a picture** [74]: its picture, name and address, then Open in new tab · Download with Herb's DM · Copy picture ·
    Copy picture address · Share picture. A picture that is also a link adds the link's items under these.
  - **Selected text** [75]: Android's own text bar over the selection: Copy · Search · Share · Select all (and Android's
    ⋮). Search opens the results in a new tab, with the search engine in Settings.
  - Download with Herb's DM opens New download over the page [45]. Open in new tab opens it behind, with "New tab
    opened" and **Show** [76]; the tab button counts it.
- **Page prompts** [77–82], each a dialog near the top over the dimmed page, or Android's own sheet:
  - **Drop-down list** [77]: titled with the list's own label ("Choose" when it has none), the list's options as a choice; tap one to pick it and close; Cancel. A list that allows
    several has checkboxes and OK. **Dates, times and colours** use Android's own pickers (Material's date and time
    pickers), nothing of ours.
  - **Alert and confirm boxes** [78]: "SITE asks" (or "says"), the page's text, **Don't let this page ask again** (after
    a page's second box), and **OK** · **Cancel** (filled, the default) for a confirm; **OK** alone for an alert.
  - **Sign-in box** (a site's HTTP sign-in) [79]: "Sign in to SITE", Username, Password (with the eye), **Cancel** ·
    **Sign in**. Both fields are marked for Android's autofill, so the phone's password manager fills and saves them;
    the app keeps nothing.
  - **A server's login for a download** [28] (spec §9.1, Part III): over any screen, "HOST asks for a username and
    password", "Sign in to download “NAME”. The app keeps this sign-in until it quits and never saves it." (or "… and
    N more from this site"), **Username**, **Password** (autofill as above), **Cancel** · **Sign in** (filled). Refused,
    it asks again with the username filled in, both fields in the error colour and "That username and password
    weren't accepted. Sign in again." under Password. Cancel leaves the download failed.
  - **Choose file** [80]: Android's own sheet (Files, Photos, Camera, as the page asks). The page gets only the picked file.
  - **Full screen** [81]: a page's video fills the phone, the bars and status bar hidden; it turns sideways with the
    phone; a note "Back leaves full screen" for a moment; Back leaves.
  - **A link to another app** [82] (mail, phone, maps, a store's `intent://`): "Open in Maps?" (the app's name),
    "This link opens another app. You leave Herb's DM's browser.", **Open** · **Cancel** (filled, the default). No
    "always" option. A link no app takes opens its fallback page, or shows the note "No app on this phone opens this
    link" above the bars for a few seconds, with nothing to undo (`browse-more.png`, right).
- **New tab page** [83]: Favorites (the first four, in their order) and Most visited (four from History, never from
  incognito tabs) as tiles with their names, the address field ready over the keyboard. Tap a tile to open it. An
  incognito tab shows its explanation instead.
- **Suggestions while typing** [84]: in place of the tiles, rows just above the field, nearest first: the search (the
  text over "Search with Google"), then Favorites and History pages whose title or address holds the text, each marked
  by its icon (star, clock) and its site and word under its title ("releases.ubuntu.com · Favorite").
- **Pull to reload** [85]: pulling the page down from its top shows a round reload sign; letting go reloads.
- **Settings ▸ Browser** [86], a group at the end of Settings (`settings-browser.png`):
  - **Search engine** [87]: Google (as now) · DuckDuckGo · Bing · Startpage · Ecosia · Wikipedia; a choice that
    applies at once.
  - **Text size** [88]: as the phone's (100%) by default. The row opens "Text size" (`settings-browser-more.png`,
    right): a sample line at the size chosen, a slider from 50% to 200% with the value over its knob, pages changing as
    it moves, **As the phone's** (back to 100%) and **Done** (filled).
  - **Passwords** [89, 90] (changed 2026-12-03: "I just don't want the app to use it's own password manager
    but the system's"): Browse has no password store of its own. It never asks to save a password and never fills one
    from a store of its own; a page's sign-in fields go to Android's autofill service, so the phone's password manager (Google,
    Bitwarden, Edge…, whichever is chosen in Android's settings) fills and saves them. The row, "Filled and saved by the
    phone's password manager (Google, Bitwarden…)", opens Android's "Passwords, passkeys & autofill" page (Android 14
    and later; the phone's Settings before). A server that asks for a login gets the box [28] each session; a
    download keeps its page's cookies (encrypted, spec Part III), and pages stay signed in.
  - **Site permissions** [91, 92]: a site that wants the location, camera, microphone or notifications asks first:
    a sheet "Allow SITE to use your location?", **Remember for this site** (on), **Allow** · **Don't allow** (filled,
    the default). Allowed, Android then asks for Herb's DM's own permission if it hasn't it yet. The Settings screen
    lists the sites answered, each with what it was told and ✕ to forget it, with Undo.
  - **HTTPS-Only mode** [93]: a switch, off (as Firefox). On, an address without https is tried over https, and a site
    that can't shows a page of its own in the tab (`browse-more.png`, left): a lock, "Secure site not available",
    "SITE has no secure (https) version. HTTPS-Only mode is on in Settings." and what that risks, **Go back** (filled,
    the default) and **Continue to HTTP site** (text). Continuing is remembered for that site in this tab only.
  - **DNS over HTTPS** isn't in Browse's settings: Android's own Private DNS (Settings ▸ Network) covers every app.
    The app's Settings ▸ Network is to get **Secure DNS** for its downloads (not built yet; off by default; approved 2026-12-07,
    `design/desktop/mdm-features/spec-proposal.md` §9.3, `design/android/mdm-features/settings-network.png`).
  - **Clear browsing data** [95]: a dialog, "Clear browsing data?", with "Favorites, History and
    downloads stay." under its title, then Cookies and site data (on) · Cached pictures and files (on, what it frees) · Open tabs ·
    Site permissions · Translation languages (the ones kept and their size), each with what it means. **Clear data** ·
    **Cancel** (filled, the default). It can't be undone, so it asks; then "Browsing data
    cleared". History has its own Clear history [50].

**From** (rows 62–96 of `references.md`): Edge for Android's arrangement (bars at the bottom, five equal slots, the menu
as a sheet of labelled icons, Tabs as a page with a two-part switch at the top) from its own layouts and my
picture; the features and their wording from Firefox's source (menu, find, reader, translations, long-press menus,
prompts, permissions, app links, settings). **Ours:** Downloads in Edge's middle slot, Found on this page floating above
the bars, the strip for a tab's mode, the app's menu under the grid, no password store of the app's own (the phone's password manager for pages and downloads).

## Share and the Sharesheet (`share.png`) [29]

"Herb's DM" appears in Android's Sharesheet for links and text. One link opens its page in a new tab of Herb's DM's
own browser, in sight, so the page loads as a browser opens it (some links work only that way: a site's cookies, a
player's token) and its files and videos show in Found on this page. Several links open Add links; a text with no
link says so. The Sharesheet ends at its last row.

## About (`about.png`) [30]

A dialog near the top, over the list, ending at its OK button:
- the app's icon (the adaptive icon, as the phone masks it)
- "Herb's Download Manager"
- "Version 0.2.N": the build's version from `scripts/version.sh` at build time (the full string for versionName and the core's compiled-in constant, the number for versionCode), then "core 0.2.N", small and faint, which reads hd-core's own constant, so the two can disagree and show it.
- "A download manager · Many connections · Mirrors · Streams"
- "By dunkelherzmann"
- "The app's home:" and the link **github.com/dunkelherzmann/herbs-download-manager** (opens the browser). The repository is the app's public home: the Android version lives in it (`android/`), and its releases from 0.2.1379 on carry the APK beside the desktop builds.
- The "as is" notice's short form, small and dim (approved by me, 2026-12-03): "Provided as is, without warranty. You're responsible for what you download and for using it lawfully; the author isn't responsible for misuse."
- The link **Licence**, which shows Licence in About's place: the full notice in the app's language, then "The MIT licence" and the repository's `LICENSE` word for word in English (in the app, so it reads offline; its 80-column lines joined so the phone wraps them), scrolling; its OK (or Back) goes back to About.
- OK; About scrolls when large text makes it taller than the screen.

## App icon (`icon.png`) [31, 39]

- **Adaptive icon:** a background layer (the desktop tile's blue) and a foreground layer (the drive and its arrow), each 108 dp. The phone's mask (circle, squircle, rounded square) shows the inner 72 dp and never cuts into the 66 dp safe zone; the logo is 52 dp tall. On the home screen it's 48 dp.
- **Themed icon (Android 13 and later):** a one-colour layer of the same drive and arrow, with the arrow and the drive's light cut out, which the phone tints from the wallpaper.
- **Notification small icon:** a simpler drawing on a 24 dp grid, one colour and alpha only (Android shows it white): the arrow coming down into the drive's base, without the lid, which is too fine at 24 dp. Shown at 24 dp in the status bar and the shade, and at launcher size (48 dp).

## Icon-only buttons: accessible label and long-press tooltip

Every button that shows only an icon has an accessible label (Android's content description, read by TalkBack) and
a plain tooltip shown on long press (and on hover with a mouse) [38]. The tooltip's first line is the label, the
second says what it does in lower case (one style in every tooltip: "Start queue" over "download waiting items one
after another"), from spec §3's hover texts; a hardware keyboard's shortcut is added when one is attached.

| Where | Button | Accessible label | Long-press tooltip |
|---|---|---|---|
| Button row, a page | ‹ | Back | Back: the page before; from the first, the tab that opened this one, or Downloads |
| Button row, a page | › | Forward | Forward: the page after |
| Button row, a page | Downloads (tray) | Downloads | Downloads: the list of downloads; this page stays open in its tab |
| Button row, Downloads | + | New download | New download: add a link to download |
| Button row, Downloads | ■ (queue running) | Stop queue | Stop queue: stop starting new items from the queue |
| Button row, Downloads | ▶ (queue stopped) | Start queue | Start queue: download waiting items one after another |
| Button row, Downloads | Globe | Browser | Browser: the page last in sight, or a new tab to find files on a page |
| Button row, both | Tab button with count | Tabs, N open (incognito: Tabs, N incognito open) | (none: a hold switches normal ↔ incognito) |
| Button row, both | ☰ | Main menu | Main menu: new tabs, Favorites, History, this page's tools, then every command, to Exit |
| Downloads list | a row's file icon, thumbnail or check circle | Select NAME / Unselect NAME (TalkBack also reads Selected or Not selected) | (none: a hold opens the row's menu) |
| Search downloads, Search history | the field (its hint is its label) | Search downloads / Search history | (none: a labelled field) |
| Found on this page, each item | ✕ | Remove NAME from this list | Remove from this list (the extension's words) |
| Find in page bar | ▲ / ▼ / ✕ | Previous result / Next result / Close find | Previous result / Next result: the one before or after on the page · Close find |
| Reader view strip | Aa | Text settings | Reader view text: font, size and colours |
| Reader view text | − | Smaller text | Smaller text in reader view |
| Reader view text | + | Larger text | Larger text in reader view |
| Address field (editing) | ✕ | Clear address | Clear: empty the field |
| Site permissions row | ✕ | Forget SITE's answers | Forget: the site asks again next time (Undo brings it back) |
| Password fields | Eye | Show password | Show password: show what's typed |
| Tabs row | ✕ | Close tab TITLE | Close tab: close “TITLE” (Undo brings it back) | <!-- humanize: ok -->
| Address field | ⟳ | Reload | Reload: load this page again and look through it again |
| Address field | Shield with count | Ad blocker, N blocked | (none: a tap opens its panel) |
| History row | ✕ | Remove PAGE from history | Remove from history: take this page out (Undo brings it back) |
| Favorites row | ✎ | Edit PAGE | Edit favorite: rename this favorite or remove it |
| VPN note | ✕ | Dismiss | Dismiss: hide this note until the VPN changes again |
| Downloads' title row | 🔍 | Search downloads | Search downloads: show only the downloads whose name, link or description holds a text |
| Downloads' search field | ← | Close search | Close search: show every download again |
| Search field | ✕ | Clear search | Clear search: empty the field and show every download |
| Selection title row | ✕ | Leave selection | Leave selection: unselect every download |
| Download row | ⏸ / ▶ / ↻ | Pause NAME / Resume NAME / Retry NAME | Pause: stop this download, keeping what's downloaded · Resume: continue this download · Retry: try this download again |
| New download, Options tab | Paste (clipboard) | Paste link / Paste checksum | Paste: put the clipboard's text in this field |
| New download | Folder | Choose folder | Choose folder: pick where the file is saved |
| New download, Options, Connections tab | − / + | Fewer connections / More connections | Fewer / More connections: from 1 to 32 |
| Info tab | ✎ | Edit description | Edit description: change or clear this download's description |
| Mirrors row | Checkbox | Use SOURCE | (none: a labelled checkbox) |

The tooltips of the button row, ⟳ and the shield are drawn in `bar-tooltips.png`, Start queue's and +'s in
`main-end.png` (drawn before they moved to the row; `downloads-bar.png` shows the row now). The buttons with words (Browse, Clear history…, Delete all "Delete all: take every item off this list
(they stay off until Reload or another page)", the selection row, a download's screen's row) carry the same tooltips
from spec §3 and §4.1, and their word is their label. Tabs' circles read their names (Close all, New tab, Close incognito tabs, New incognito tab), and their tooltips say what each does; the tab button reads "Tabs, 3 open" (or "Tabs, 2 incognito open") and has the action "Switch to incognito tabs" (or "Switch to your tabs").

## Ways back for actions that change data

- **Remove, Trash and Delete** each ask first, Cancel the default. Remove and Move to trash end with a note and **Undo**, and ☰ ▸ Trash ▸ Restore puts a trashed file back. Delete, Delete permanently and Empty trash can't be undone; they're the only steps that erase a file.
  - Removing entries shows "N removed from the list" with **Undo** just above Downloads' bottom bar for a few seconds.
- **Restart:** asks first, Cancel the default.
- **Pause on a download that can't resume:** asks first, Cancel the default.
- **Rename, Move to:** do it again with the old name or folder.
- **Description:** edit it or clear it.
- **Unticking a source:** tick it again. **Removing a source:** add it again with Add mirror….
- **Removing a page from History, adding or removing a favorite:** a note with **Undo** for a few seconds. **Clear history** asks first, Cancel the default; it can't be undone.
- **Close incognito tabs:** deletes that session's cookies and site data at once, by design; there's nothing to bring back.
- **Forgetting a site's permission:** a note with **Undo**. **Clear browsing data:** asks first, Cancel the default; can't be undone.
- **Closing a tab, Close all:** a note with **Undo** for a few seconds ("Tab closed", "4 tabs closed"); Undo reopens them in their places. Downloads can't be closed.
- **Found on this page's ✕ and Delete all:** a note with **Undo** ("Removed from the list", "Found list emptied"); Reload brings the items back too. Nothing in the download list is touched. Close all on the incognito strip (or Close incognito tabs) and closing the last incognito tab have no Undo (above).
- **Settings:** each change can be changed back; nothing is erased.
- **Exit:** asks while downloads run, Cancel the default.

## Words that differ from the desktop

- **Download** (Android's folder) for the desktop's Downloads.
- **Trash** for Herb's DM's own (the desktop moves files to the system's Trash or Recycle Bin).
- **Share** where the desktop has Show in Finder / Show in Folder.
- **Add to queue** for the desktop's Add.
- **"Herb's DM"** in the Sharesheet, the notification and Exit's question; the home is "Downloads".
- **Exit** for the Mac's Quit Herb's DM, as ADM and 1DM word it.

## What is remembered

The chosen filter chip, each download screen's last tab (Info, Connections…), every open normal tab of the app, their order, each page's Back and Forward list and which tab was in sight (never an incognito tab), the browser's History and
Favorites, and each site's ad-blocker switch (not one set while incognito), each site's permission answers, the
Reader view text settings, the downloaded translation languages, and the Browser settings,
the last Save to folder, and every setting. Leaving the app (Back from Downloads, or Home) keeps the app running in the background with
its notification while anything downloads or the queue waits; Exit stops it. Leaving a page for another
screen keeps its tab open.

## Command line and MCP

`hdm` and its MCP server have no place on Android: a phone has no terminal for them and no other app to answer.
This is a gap, kept on purpose. `hdm add` is covered by sharing a link, and the rest by the screens above.
