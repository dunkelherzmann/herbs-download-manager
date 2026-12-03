# Android layout (phone, portrait)

A rough mockup: arrangement and proportions only. The greys stand in for the final colours, which follow the
phone's light or dark setting in the colours of Android's own Files app (taken from a real phone when it's built).
The glyphs stand in for Material Symbols, one colour. Numbers in brackets are rows of `references.md`.
`sh design/android/render.sh` draws the SVGs (`mockups.py`) and renders the PNGs. Every picture comes in light
(`NAME.png`) and dark (`NAME-dark.png`; the main screen is `main-light.png` and `main-dark.png`).

## Herbert's decisions for the Android version (2026-12-02)

1. **No Keep on Top on a phone.** "The pin to stay on top is for desktop apps, we don't want HDM to compete with the
   phone's browser." There is no 📌 button and no floating progress window on any Android screen; the
   notification shows progress outside the app. This differs from `design.md` convention 2 and 9 (📌 in every app's
   toolbar), which are desktop rules; see `references.md` for the note to change.
2. **Deleting a file goes to a Trash inside the app**, as File Manager+ (com.alphainventor.filemanager) has, not to
   Android's own trash: ☰ ▸ Trash lists what was deleted, with Restore and Delete Forever.
3. **The app has its own browser** that does the desktop extension's work: it finds every file, video and sound a
   page loads or plays, takes the page's downloads, and blocks ads with uBlock Origin's filters. "Incorporate a
   browser into the app to allow the app to fully scan file download sources, combine the functionality of the app
   and the extension into the android app by having it use its own browser, incorporate ublock origin into that
   browser to prevent adds."

4. **Colours match Android's own Files app** (com.google.android.documentsui), pictured on the phone in light and dark,
   not the wallpaper's colours (2026-12-02, asked whether to follow the emulator's Files app or Files by Google's
   wallpaper colours: "match the files app"). A fixed light and dark scheme taken from those pictures
   (`ShotsTest` saves `files-app-light.png` and `files-app-dark.png`).

## Every full screen ends its header the same way

The main screen, Search, selection mode, the Download screen, Add Links, Settings, Trash and the browser all end
their header row with ☰ Main Menu, framed, at the far right [1, 2]. Nothing sits to the right of ☰. A screen's own
commands go in a row of their own under the header [36] or in ☰ ▸ Tasks, never in a ⋮ beside ☰.

## Main screen (`main-light.png`, `main-dark.png`, `main-end.png`, `main-empty.png`)

Top to bottom:

1. Android's status bar, in the header's colour, with the app's small icon while anything downloads [39].
2. **Header row** [1]: "Herb's DM", then **Browse** [41] (a globe with its word: the way into the in-app browser), 🔍 Search [32], ☰ Main Menu [2] (framed, at the right end).
3. **Filter chips** [4]: All · Downloading · Paused · Finished · Unfinished, each with its count. The row scrolls sideways and remembers the chosen chip.
4. **Download list** [5]: one row per download, newest first, as on the desktop.
   - Each row holds the file-type icon, the name, a slim bar of segments while unfinished, and one line of secondary text.
   - Pause / Resume / Retry sits at the right end [6].
   - Tap a finished download to open it, or an unfinished one for its Download screen. Long press selects [7].
   - **The list ends with empty room** [35] as tall as the + button and 16 dp above and below it (88 dp), so the last row's Pause / Resume scrolls clear of + (`main-end.png`, left).
5. **+ New Download** [8]: the round button at the bottom right, above the footer.
6. **Footer** [9]: "2 active · 9.3 MB/s · Queue running, 2 waiting" and the queue button.
   - While the queue runs, the button is **Stop Queue** (a circle with a small square, spec §3 `stop.circle`).
   - While it's stopped, it's **Start Queue** (three lines with a small play before the first, spec §3) (`main-end.png` right, `main-empty.png`).
   - A short note replaces the status line for a few seconds after an action ("Added as a mirror of “file.zip”", "2 removed" with Undo).
7. Android's gesture bar.

Empty list [12]: the + sign, "No downloads yet", and "Tap + to add a link, Browse to find files on a page, or share a link from another app".
A filter with nothing in it says "Nothing here" with the filter's name.

### VPN note (`vpn.png`, `vpn-dark.png`) [46]

A slim note **just under the filter chips**, above the list, in the theme's soft tint:
(i) · "No VPN is on. Downloads use your own connection." · a text button **VPN Settings** under it (opens the phone's
VPN settings) · **✕** at the right, on that second line.

- **When it shows:** the check is on (Settings ▸ Notifications ▸ Check for a VPN) and no VPN is active. Android reports
  whether any VPN is on; it can't tell which one, so the note names no provider and offers none.
- **Dismiss:** ✕ hides it. It stays hidden until the VPN state changes again: a VPN comes on and later goes off, and
  then the note shows once more. Restarting the app doesn't bring it back while the state is unchanged.
- **It never pauses or blocks a download.** It is a note only; nothing is sold or advertised in it.
- Turning the check off in Settings removes the note and stops asking Android. Turning it off and on again also brings a
  dismissed note back, so it can always be seen again even if no VPN ever comes on.
- Labels: ✕ has the accessible label **Dismiss** and the tooltip "Dismiss: hide this note until the VPN changes again";
  **VPN Settings** is a text button, so its word is its label (it opens the phone's VPN settings).

### Search open (`search.png`) [32]

- 🔍 turns the header into ← · a text field (with ✕ to clear it) · ☰. The keyboard opens.
- The chips count only what matches, and the list shows only the downloads whose name, link or note holds the text, with "2 of 12 downloads hold “ubuntu”" under them.
- ← or Back closes the search and shows every download again.

### Selection mode (`selection.png`) [10, 11, 36]

- **Header:** ✕, "N selected", Select All, ☰. Back or ✕ leaves selection mode. Select All (2026-12-03) selects every
  download the list shows (its chip and search); once all of them are, it reads Deselect All and unselects them.
  ☰ ▸ Tasks ▸ Select All does the same from the list outside selection mode.
- **A row of its own** under the header, in place of the chips: **Resume · Pause · Delete · Share · More**, each an icon over its word. One that doesn't apply is dimmed (Pause on a paused download, Share for an unfinished file).
- **Rows:** a tick in place of the file icon.
- **More** opens a sheet with the rest of the context menu (spec §4.1): Open · Rename… · Move To… · Note… — Add Mirror… · Connections ▸ (Add Connection, Remove Connection) · Restart — Copy Link · Properties.
  - Items that don't apply are hidden (Connections on a finished download) or dimmed (Open, Rename and Move To on an unfinished one).
  - The sheet ends at its last item; only the gesture bar's inset is under it.
- ☰ ▸ Tasks acts on the selection too.
- Paste in the main screen (from ☰ File ▸ Add from Clipboard) opens Add Links, as ⌘V does on the desktop.

## ☰ Main Menu (`main-menu.png`) [2]

A menu drops down from ☰. A submenu replaces it, with ← to go back.

- **File** ▸ New Download… · Browse · Add from Clipboard · Import Links… · Batch Download… · Export Links…
- **Tasks** ▸ (spec §4) Resume · Pause · — · Start Queue · Stop Queue · — · Stop All · — · Add Mirror… · Properties · — · Rename… · Move To… · Note… · — · Delete ▸
  - **Delete** ▸ Selected… · — · All Finished… · All Unfinished… · All Missing Files… · Entire List…
  - They act on the selection, or on the open Download screen's download. Items that need one are dimmed when nothing is selected; Resume with nothing selected starts the waiting downloads (spec T2). Start Queue is dimmed while the queue runs, Stop Queue while it's stopped.
- **Help** ▸ Herb's Download Manager Help (opens `HELP.md` on the desktop app's page: the Android version has no page of its own)
- —
- **Trash** [40]
- Settings
- About Herb's Download Manager
- —
- **Quit Herb's DM** (last). Android has no Quit of its own; this one stops the background service.

The desktop's Edit, View and Window menus aren't here: Android has its own menu for text and has no windows, and
View's two items went elsewhere (Search is in the header, Keep on Top isn't on a phone). The
shortcuts aren't either: a phone has no keyboard. Ctrl+N, Ctrl+V and Ctrl+F still work from a hardware keyboard,
and the menu shows them only when one is attached.

## New Download sheet (`add-sheet.png`) [13–18]

New Download is an **Android bottom sheet** (Material's modal bottom sheet, Android's own pattern for a short form
over the list), not a dialog near the top as convention 13 has it on the desktop. It rises from the bottom, over the
list or over the app that shared the link (`share.png`), so the thumb reaches its buttons and the keyboard pushes it
up. It **ends just under its button row**: only the gesture bar's inset is below the buttons, no empty band. Top to bottom:

1. Drag handle and the title "New Download".
2. **Link** with a Paste button. It is filled from the clipboard when that holds a link.
3. **Mirrors**: one line ("none · other servers with the same file") with **+ Add**. Each added mirror becomes a line of its own with ✕.
4. **Name**.
5. **Save to**: the folder's name, with a folder button that opens Android's folder picker. It defaults to Download.
6. **Connections**: − 32 +.
7. **Size line**: "4.0 GB, resumable · 120 MB downloaded already". It starts early, as on the desktop.
8. **Stream: Only the sound**: a switch, shown only for a stream's link.
9. **Cancel** · **Add to Queue** · **Download** (filled, the default).

With the keyboard open, the sheet rises to the full height and scrolls; the buttons stay above the keyboard.
A name already in use asks the desktop's question (§5.6) in a dialog: Keep Both (default), Skip, Replace.

## Add Links (`add-links.png`) [19]

A full screen, for a pasted or shared text with several links, a web page, Import Links or Batch Download.

- **Header:** ← "Add Links", where the links came from, ☰.
- **Filter field**, then "6 found · 4 checked" and Check All.
- **Rows:** checkbox, name, then size and folder (or "Offline (404 Not Found)" in red).
- **Switches:** "Treat as mirrors of one file" and "Only the sound of streamed videos", each shown only when it applies.
- **Footer:** "4 links checked: 3 downloads, 1 with a mirror", with Cancel, Add to Queue and Download.

## Download screen (`detail.png`, `detail-info.png`) [20–23, 36, 37]

1. **Header:** ←, the file name over its state ("Downloading"), ☰. No ⋮.
2. **Bar of segments** (green done, accent working, grey waiting, empty still to fetch).
3. **Figures:** 47% · 1.9 GB of 4.0 GB, and under it 6.2 MB/s · 6 min left.
4. **A row of its own** [36]: **Pause** (Resume while paused) · **Restart** · **Copy Link** · **Share** · **Delete**, each an icon over its word. Share is dimmed until the file is finished. Add Mirror… is in the Mirrors tab and in ☰ ▸ Tasks.
5. **Tabs:** Info · Connections · Mirrors · Options.
   - **Info:** link, folder, size and resumable, added and finished, checksum and its result, and the Note with ✎.
   - **Connections:** "14 of 32 connections working" with − and +, then one row per connection: source, state, byte range.
   - **Mirrors** [37]: one row per source.
     - Each row has a checkbox (use this source or not), the address, and state · connections · speed. Failed, Different file and File changed show in red.
     - Tap a row to pick it (it's highlighted). Under the list: **Make Main Link** and **Remove** act on the picked source; **Add Mirror…** adds one. Remove is dimmed for the main link (Make another one main first).
   - **Options:** the download's connections, speed limit (switch, number, unit) and the checksum to verify (algorithm, expected value with Paste).

Back returns to the list. Leaving the screen never stops the download. ☰ ▸ Tasks acts on this download.

## Settings (`settings.png`) [24, 25]

- **Header:** ← "Settings", ☰.
- **One scrolling list in groups.** Each row shows its value as secondary text, and a change applies at once.
  - **Downloads:** Save to · Connections per download · Connections per server · Downloads at once · Speed limit, all downloads · Retries per source · When a file exists
  - **Files:** Look for checksum files · Keep the server's date
  - **Notifications:** When a download finishes · **Check for a VPN** (switch, on by default; its line under it: "Shows a note when no VPN is on") [46]
  - **Streams:** Video quality · Sound language · Subtitles
  - **Scheduler:** Start the queue at · Stop the queue at · Days
  - **Sign-ins and servers:** Sign-ins (opens the list: Add, Edit, Delete, Lock/Unlock, Administrator Password) · Server limits (Forget)
- The picture now has three phones (Settings, scrolled, scrolled to the end) so the new row fits without crowding; the groups and their order are unchanged.
- **Network ▸ Only on Wi-Fi** (accepted by Herbert, 2026-12-02): off by default; when on, downloads wait while the phone is on mobile data and go on by themselves over Wi-Fi.
- **Left out on Android:** Watch the clipboard (Android lets only the app in front read it), and the scheduler's "when the queue is done" (the app can't sleep or shut down the phone).

## Questions (`delete.png`, `quit.png`) [33, 34]

Both are dialogs near the top that end at their last line, over a dimmed screen.

- **Delete** (from selection mode, the Download screen or ☰ ▸ Tasks ▸ Delete): "Delete 2 downloads?" with two choices:
  - ● **Remove only the entries** (the default): "The files stay in Download".
  - ○ **Also move the files to the Trash**: "Herb's DM's own Trash: ☰ ▸ Trash" (decision 2).
  - Cancel · **Delete** (filled).
  - Then the footer says **"2 removed"** with **Undo** for a few seconds (`delete.png`, right). Undo puts the entries back, and the files too if they went to the Trash; later, ☰ ▸ Trash ▸ Restore does.
- **Quit Herb's DM** while downloads run: "Downloads are running." / "Pause them and quit? They go on the next time you open Herb's DM." with Quit and **Cancel** (filled, the default; spec §10).

## Notifications (`notification.png`) [27, 28, 39]

- **One download running** (`notification.png`, left):
  - The small icon [39], "Herb's DM · 6.2 MB/s" above the file name.
  - "1.9 GB / 4.0 GB · 6 min left" under it, then the bar of segments (Android 16 and later; a plain bar before).
    The file in 10 equal parts, as many coloured as tenths are done (the most-fetched ones): blue where a connection
    works now, green otherwise, the rest the track (the coloured length is what's done, to a tenth):
    Android 16 draws at most 10 segments (11 or more and it draws one full bar, as if done).
  - Buttons: Pause, Stop All. Tapping it opens the Download screen.
- **Two running, folded into one** (`notification.png`, right): one notification, "2 downloading · 42%", "9.3 MB/s · 6 min left", a line per file with its own percentage, one bar, and Pause All and Stop Queue. Tapping it opens the list.
- **Finished:** "Finished: name" with Open. Settings ▸ Notifications turns this off.
- **How the combined figures are computed:** the percentage is bytes done over bytes in all, summed over the running rows: (1.9 GB + 84 MB) / (4.0 GB + 690 MB) = 1.984 / 4.69 = 42%, not an average of 47% and 12%. The speed is the sum (6.2 + 3.1 = 9.3 MB/s). Time left is that of the download that finishes last (ubuntu, 2.1 GB at 6.2 MB/s = 6 min). `mockups.py` computes all three from the rows.
- **No Keep on Top window** (decision 1): the notification is the progress shown outside the app.

## Trash (`trash.png`) [40]

Herb's DM's own Trash (decision 2), from ☰ ▸ Trash.

- **Header:** ← "Trash" over "3 files · 4.1 GB", ☰.
- **A row of its own:** Restore · Delete Forever · Empty Trash. Restore and Delete Forever act on the picked files and are dimmed until one is picked.
- **Rows:** the file's icon (a tick once picked), its name, then size · the folder it came from · when it was deleted. Tap a row to pick it.
- Under the list: "Files stay here until you delete them forever or empty the Trash. Restore puts a file back in its folder and its download back in the list."
- **Empty Trash** asks "Empty the Trash?" / "3 files (4.1 GB) are deleted for good. This can't be undone." with Empty Trash and **Cancel** (the default). **Delete Forever** asks the same way for the picked files.
- How long files stay is not drawn: nothing empties the Trash by itself here (open question).
- **Footer:** none, except for a few seconds after an action, when the note it left shows there as on the main screen ("1 restored", or "2 removed" with Undo when the list was changed just before).

## In-app browser (`browser.png`, `browser-download.png`) [41–45]

Decision 3, taken 2026-12-02: **GeckoView with the uBlock Origin add-on** (its Mozilla-signed `.xpi`), and the desktop
browser extension running unchanged inside it, linked to the app by `android/app/src/main/browser/android.js`.
Words typed in the address field search with Google: Android tells apps no default search engine.

- **How it's reached** [41]: the labelled **Browse** button in the main screen's header (a globe and the word, not an icon alone), and ☰ ▸ File ▸ Browse. The empty list names it too. It opens the last page, or a blank page with the address field focused.
- **Address row** [42]: ← Back · → Forward (dimmed with nothing to go forward to) · the address, with the ad blocker's shield and its count at its right end · ⟳ Reload · ☰. The address field takes a web address or words to search with the phone's default search engine.
- **The page** fills the screen between the address row and the bottom bar.
- **The shield** [43] shows how many items were blocked on this page (12). Tapping it opens a panel near the top: "Ad blocker", "uBlock Origin's filter lists", "12 blocked on this page" (ads, trackers, pop-ups), and a switch **Block ads on releases.example.org**, on by default. Off loads that site's ads and is remembered for that site only (uBlock Origin's own power switch works per site).
- **Bottom bar** [42, 44]: **Downloads** (back to the list) and **Found on this page (5)**, filled, its count growing as the page loads or plays more.
- **Found on this page** [44] opens a bottom sheet that ends at its last line, the desktop extension's popup list:
  - **Played on this page:** a card per video or sound the page played or streams: a picture, the kind's badge (HLS, MP4, MP3), the name, then facts (quality, length, size, server), a quality picker for streams, **Add to Queue** and **Download**.
  - **Files on this page:** a row per file the page links to or loaded, with a checkbox, the name, size · server, and the **At least** size filter.
  - With files ticked: "2 selected" · **Add to Queue** · **Download**.
- **A page starts a download** [45] (a tapped download link or a file the page sends): instead of saving it, the browser opens the **New Download sheet** over the page with the link, the name and the size filled in, and the line "From releases.example.org, with its cookies": the page's cookies, its address (the referrer) and the browser's User-Agent go with the download, as the extension sends them (background.js), so guarded links work.
- **Back** goes back a page, and from the first page back to the list. Leaving the browser keeps the page for the next Browse.

**From the desktop extension** (`extension/popup.html`, `popup.js`, `background.js`): the two lists and their
headings ("Videos and sounds played on this page" shortened to "Played on this page", "Files on this page"), each
card's picture, kind badge, name and "facts · host" line, the quality picker, Download and Add to Queue on each
card, the "At least" size filter, the selection bar (N selected · Add to Queue · Download), and taking the
browser's downloads with the page's cookies, referrer and User-Agent (the popup's "Take downloads" switch, always
on here). **Left out** for now: Select All, Delete All, the list's order and Naming Rules (open questions in the
handoff). **New on Android:** the browser itself, its address row and the ad blocker's shield.

## The browser's History, Favorites and Incognito (`browser-menu.png`, `history.png`, `favorites.png`, `incognito.png`, `browser-tooltips.png`) [47–53]

Asked by Herbert (2026-12-02): "I also want the builtin browser to support history (viewing/clearing), incognito mode
and favorites. It should act as a browser." The address row stays exactly as approved in `browser.png`.

- **☰ in the browser** [47, 48] starts with the browser's own items, then the app's menu exactly as on every other
  screen [2]. Text only, one left edge, like the main menu:
  - **Add to Favorites** (or **Remove from Favorites** when the page is already one) · **Favorites** · **History** ·
    **Incognito** · **Desktop site** — File ▸ · Tasks ▸ · Help ▸ — Trash · Settings · About Herb's Download Manager —
    Quit Herb's DM.
  - **Desktop site** (2026-12-03) loads the page again as a computer's browser, at a computer's page width, with a ✓
    after it while it's on; choosing it again goes back to the phone's site. A note says which. It stays with the page
    until turned off (WhatsApp Web turns phones away; phone browsers offer the same item).
  - **Add to Favorites** [47] keeps the page you're on, under its title; the item then reads Remove from Favorites. Either
    way a short note shows for a few seconds above the bottom bar, with **Undo** [53].
  - **While incognito** the Incognito item is gone (Leave, on the strip, is the one way out); Add to Favorites, Favorites
    and History stay (History shows the pages from before; incognito pages are never in it).
  - On the other screens ☰ is unchanged; Browse is the way into the browser, and these items are reached from there.
- **History** [49], a full screen like Trash:
  - **Header:** ← "History" over "7 pages", 🔍 Search, ☰.
  - **A row of its own:** **Clear History…** [50].
  - **The list:** newest first, grouped by day under "Today", "Yesterday", then the weekday and date. Each row: the
    site's small icon, the page's title, then site · time. **Tap** opens the page in the browser. **✕** at the right
    end removes that page at once, with "“Blender 4.3” removed" and **Undo** [53].
  - **Search** works as in the main screen: the header becomes ← · a field with ✕ · ☰, the list shows only the pages
    whose title or address holds the text, with "3 of 7 pages hold “ubuntu”" under them.
  - Empty (`history.png`, right): a history sign, "No pages yet", "Pages you visit show here, newest first. Incognito
    pages don't."; Search and Clear History… are dimmed.
- **Clear History?** [50], a dialog near the top: "Takes visited pages out of History. Favorites, downloads and
  sign-ins stay." Then one choice: **Last hour** (the default) · **Today** · **Everything**, each with how many pages
  it takes. **Clear** and **Cancel** (filled, the default). It can't be undone, so it asks; the count says how much.
- **Favorites** [51], a full screen:
  - **Header:** ← "Favorites" over "6 pages", ☰. No search: the list is short.
  - **Rows:** the site's small icon, the name, the address, and **✎ Edit** at the right end; no dividers, as in History. Newest added last. **Tap**
    opens the page.
  - **✎** opens **Edit Favorite**: the Name field (focused), the address under it, and **Remove** · **Cancel** ·
    **Save** (filled). Remove takes it off at once with "“Ubuntu releases” removed" and Undo [53] (`favorites.png`, right).
  - Under the list: "While browsing, ☰ ▸ Add to Favorites keeps the page you're on here."
  - Empty: a star, "No favorites yet", "While browsing, choose ☰ ▸ Add to Favorites to keep the page here."
- **Incognito** [52]:
  - **Way in:** ☰ ▸ Incognito. It opens an empty incognito page with the address field focused, and a page in the
    middle that says what it means: not in History, not reopened by Browse; Leave deletes its cookies and site data (signed
    out of each site used); downloads still go to the list and favorites are kept.
  - **Looks:** the status bar, address row and bottom bar take a dark violet tint (a stand-in, the same in light and
    dark), and a **strip** under the address row reads "Incognito · not kept in History" with **Leave**. Everything else
    (Back, Forward, the shield, ⟳, ☰, Downloads, Found on this page) works as usual. On the empty incognito page
    **Found on this page (0)** is outlined and dimmed, as it is on any page with nothing found.
  - **Way out:** **Leave** on the strip, the only one. It deletes the session's cookies, site data, cache and its
    back/forward list, and goes back to the page that was open before, with the note "Incognito ended; its cookies are
    deleted" [53]. Quit Herb's DM, or Android closing the app, ends it the same way.
  - **While it's on**, going to the list (Downloads, Back from the first page) keeps it: Browse comes back to the
    incognito page, strip and all.
  - **Nothing is remembered:** no History, not the last page, not the ad blocker's per-site switch. Downloads started in it
    go to the list as usual, with the page's cookies sent once for that download (as [45]); the list keeps them.
  - The ad blocker and Found on this page work as usual.

**From** (rows 47–53 of `references.md`): the menu holding History, Favorites and the private mode is every phone
browser's (Firefox, Chrome, Lightning and 1DM, ADM); grouping by day, the search and the time range from Firefox; the
private tint and "deleted when it ends" from Firefox, and "downloads and bookmarks stay" from Chrome; remove one page from
1DM's long-press "Remove from history" made a visible ✕. **Ours:** Add to Favorites turning into Remove from
Favorites in the same place, the strip with Leave, and one browser page in place of private tabs.

## Share and the Sharesheet (`share.png`) [29]

"Herb's DM" appears in Android's Sharesheet for links and text. One link opens the New Download sheet over the app
that shared it. Several links, or a page, open Add Links. Download or Add to Queue closes the sheet and leaves you
in that app, with a short message ("Downloading ubuntu-….iso"). The Sharesheet ends at its last row.

## About (`about.png`) [30]

A dialog near the top, over the list, ending at its OK button:
- the app's icon (the adaptive icon, as the phone masks it)
- "Herb's Download Manager"
- "Version 0.1.N" is a placeholder. A real build takes its version from `scripts/version.sh` at build time (the full string for versionName and the core's compiled-in constant, the number for versionCode); the "core" line reads hd-core's own constant, so the two can disagree and show it. "A local build, not published" is a build-time fact too: it goes once the Android version is published.
- "A download manager · Many connections · Mirrors · Streams"
- "By dunkelherzmann"
- "Android version: a local build, not published."
- "The app's home (the desktop version):" and the link **github.com/dunkelherzmann/herbs-download-manager** (opens the browser). The desktop repository is the app's public home; this Android fork is local only, with no page of its own, so About doesn't pretend it has one.
- OK

## App icon (`icon.png`) [31, 39]

- **Adaptive icon:** a background layer (the desktop tile's blue) and a foreground layer (the drive and its arrow), each 108 dp. The phone's mask (circle, squircle, rounded square) shows the inner 72 dp and never cuts into the 66 dp safe zone; the logo is 52 dp tall. On the home screen it's 48 dp.
- **Themed icon (Android 13 and later):** a one-colour layer of the same drive and arrow, with the arrow and the drive's light cut out, which the phone tints from the wallpaper.
- **Notification small icon:** a simpler drawing on a 24 dp grid, one colour and alpha only (Android shows it white): the arrow coming down into the drive's base, without the lid, which is too fine at 24 dp. Shown at 24 dp in the status bar and the shade, and at launcher size (48 dp).

## Icon-only buttons: accessible label and long-press tooltip

Every button that shows only an icon has an accessible label (Android's content description, read by TalkBack) and
a plain tooltip shown on long press (and on hover with a mouse) [38]. The tooltip's first line is the label, the
second says what it does, from spec §3's hover texts; a hardware keyboard's shortcut is added when one is attached.

| Where | Button | Accessible label | Long-press tooltip |
|---|---|---|---|
| Main header | 🔍 | Search | Search: show only downloads whose name, link or note contains some text |
| Every other full screen's header | ☰ | Main Menu | Main Menu: every command, from File, Tasks and Help to Trash, Settings and Quit |
| Search, Add Links, Download screen, Settings, Trash | ← | Back | Back: return to the list (closes the search) |
| History, Favorites | ← | Back | Back: return to the browser (in History's search: Back: close the search and show every page) |
| Browser | ← / → | Back / Forward | Back: the page before · Forward: the page after |
| Browser | ⟳ | Reload | Reload: load this page again and look through it again |
| Browser | Shield with count | Ad blocker, N blocked | Ad blocker: N items blocked on this page; turn it off for this site |
| Browser address row | ☰ | Main Menu | Main Menu: Favorites, History, Incognito and every command, to Quit |
| History row | ✕ | Remove PAGE from History | Remove from History: take this page out (Undo brings it back) |
| Favorites row | ✎ | Edit PAGE | Edit Favorite: rename this favorite or remove it |
| History header | 🔍 | Search History | Search History: show only pages whose title or address holds some text |
| VPN note | ✕ | Dismiss | Dismiss: hide this note until the VPN changes again |
| Search field | ✕ | Clear search | Clear search: empty the field and show every download |
| Selection header | ✕ | Leave selection | Leave selection: unselect every download |
| Download row | ⏸ / ▶ / ↻ | Pause NAME / Resume NAME / Retry NAME | Pause: stop this download, keeping what's downloaded · Resume: continue this download · Retry: try this download again |
| Main screen | + | New Download | New Download: add a link to download |
| Footer | Stop Queue (circle and square) | Stop Queue | Stop Queue: stop starting new items from the queue |
| Footer | Start Queue (lines and play) | Start Queue | Start Queue: download waiting items one after another |
| New Download, Options tab | Paste (clipboard) | Paste link / Paste checksum | Paste: put the clipboard's text in this field |
| New Download | Folder | Choose folder | Choose folder: pick where the file is saved |
| New Download, Options, Connections tab | − / + | Fewer connections / More connections | Fewer / More connections: from 1 to 32 |
| Info tab | ✎ | Edit note | Edit note: change or clear this download's note |
| Mirrors row | Checkbox | Use SOURCE | Use this source: turn it off to stop downloading from it |

The buttons with words under their icons (the selection row, the Download screen's row) carry the same tooltips
from spec §3 and §4.1, and their word is their label.

## Ways back for actions that change data

- **Delete:** asks whether to remove only the entry (the default) or also move the file to Herb's DM's own Trash, where ☰ ▸ Trash ▸ Restore puts it back. Delete Forever and Empty Trash ask first, Cancel the default; they're the only steps that erase a file.
  - Removing entries shows "N removed" with **Undo** in the footer for a few seconds.
- **Restart:** asks first, Cancel the default.
- **Pause on a download that can't resume:** asks first, Cancel the default.
- **Rename, Move To:** do it again with the old name or folder.
- **Note:** edit it or clear it.
- **Unticking a source:** tick it again. **Removing a source:** add it again with Add Mirror….
- **Removing a page from History, adding or removing a favorite:** a note with **Undo** for a few seconds. **Clear History** asks first, Cancel the default; it can't be undone.
- **Leave Incognito:** deletes that session's cookies and site data at once, by design; there's nothing to bring back.
- **Settings:** each change can be changed back; nothing is erased.
- **Quit:** asks while downloads run, Cancel the default.

## Words that differ from the desktop

- **Download** (Android's folder) for the desktop's Downloads.
- **Trash** for Herb's DM's own (the desktop moves files to the system's Trash or Recycle Bin).
- **Share** where the desktop has Show in Finder / Show in Folder.
- **Add to Queue** for the desktop's Add.
- **"Herb's DM"** in the header and the Sharesheet.
- **Quit Herb's DM**, as on the Mac.

## What is remembered

The chosen filter chip, the Download screen's last tab, the browser's last page (never an incognito one), its History and
Favorites, and each site's ad-blocker switch (not one set while incognito),
the last Save to folder, and every setting. Leaving the main screen (Back or Home) keeps the app running in the background with
its notification while anything downloads or the queue waits; Quit Herb's DM stops it.

## Command line and MCP

`hdm` and its MCP server have no place on Android: a phone has no terminal for them and no other app to answer.
This is a gap, kept on purpose. `hdm add` is covered by sharing a link, and the rest by the screens above.
