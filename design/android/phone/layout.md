# Android phone layout, redrawn from phone apps (rough draft, 2026-12-06)

My rule of 2026-12-06 (`owner-preferences/references/design.md`, "Phone design comes from phone apps"):
each phone screen takes what the best-rated phone apps in its niche do most efficiently, adjusted to my preferences,
not the desktop's or Edge's grammar. `README.md` here has the survey and what changed screen by screen; this file lists
each screen's parts, the ☰ menu, the ways back and the sizes. Numbers in brackets are rows of the Elements table in
`README.md` (the orange numbers in the pictures).

What this draft does **not** change: every behaviour, wording and per-element decision of `../layout.md` (the
approved one) not named below. Where a screen here says "as before", that file's section holds. Where the two differ,
this file is the proposal. `SPECIFICATION.md` Part III and `../layout.md` are untouched until I approve it.

`sh render.sh` draws the SVGs (`mockups.py`) and renders the PNGs (headless Edge, twice the size). Every picture comes
light (`NAME.png`) and dark (`NAME-dark.png`; Downloads: `main-light.png`, `main-dark.png`). Greys stand in for the
colours of Android's own Files app (my decision 4, taken from the phone when built); glyphs stand in for Material
Symbols, one colour.

## The grammar: two homes, pushed screens, sheets

1. **Two home screens, each with a bottom row** [4, 20]: **Downloads** and **a web page** (a tab of the browser).
   48 dp, 24 dp Material Symbols with ~20 dp glyphs (Facebook's top-bar size, my request of 2026-12-03), no frames,
   equal slots, the tab button next to last and ☰ last:
   - Downloads, five slots: **+ New download · Start or Stop queue (▶ or ■) · Browser (the globe) · the tab button ·
     ☰**, every slot plain (2026-12-10; `downloads-bar.png`). Search is a 🔍 in the top app bar, as ADM,
     1DM, FDM and Files by Google have it.
   - A page, five slots: **‹ Back · › Forward · Downloads · the tab button · ☰** (as approved; Edge, Samsung
     Internet, Opera).
   - The globe on Downloads and Downloads on a page share the middle slot. The tab button and ☰ end both rows, so a
     thumb finds them at the right on either.
2. **Every other full screen is pushed** [10] over the screen it was opened from: Android's top app bar (52 dp, ← and
   the title, or the title over one line), the content, and its commands at the foot as icons over words [11]. No
   button row, no tab: ← or Android's Back returns to where it came from. Settings, Trash, History, Favorites, a
   download's screen, Add links, Language and Site permissions are pushed screens.
3. **Only web pages are tabs** [24]. Tabs lists pages, in one mode at a time (PR #177: tap the tab button for Tabs,
   hold it to switch normal ↔ incognito, with a haptic tick and a note; the circles Close all / + New tab and Close
   Incognito Tabs / + New incognito tab). Downloads is no longer a row of Tabs: it is the home, one tap away from every
   page (the middle slot).
4. **Short forms and menus are sheets** rising from the bottom (New download, ☰, Found on this page, long-press
   menus); **questions are dialogs** near the top, Cancel the filled default where nothing can be undone; **notes**
   (snackbars) with Undo float just above the bottom row or the screen's foot [14].

## Sizes (dp)

| Part | Size |
|---|---|
| Bottom row (homes only) | 48 dp; five equal slots on both (72 dp on a 360 dp phone, 82 on my 412 dp one); 24 dp icons, ~20 dp glyphs; the whole slot is the touch target |
| + New download | a plain slot like the others (the filled pill went on 2026-12-10) |
| Tab button | 22 dp rounded square, the count in 12 sp bold (10.5 sp for two digits, ∞ past 99) |
| Top app bar | 52 dp, more at large text; ← 24 dp at 16 dp from the edge; title 20 sp bold, or 17 sp bold over 12.5 sp |
| Commands at a pushed screen's foot | 58 dp, more at large text: a 20 dp icon over an 11.5 sp word; a long word wraps, six commands go 3 + 3 when a word has no room |
| Address bar, search fields | 40 dp, fully rounded, 8 dp from the sides |
| Sheets | handle 32 × 4 dp; ☰'s grid tiles 44 × 36 dp with an 11 sp name; text rows 40 dp, 15 sp; a sheet ends at its last line |
| Notes | 48 dp, 8 dp over the bottom row or the commands; Found on this page and Tabs' circles ride above them |
| List rows | downloads 76 dp, taller when a long name wraps; pages and tabs 64 dp; 15 sp over 12.5 sp |

**Spanish and large text** (my rule; nothing cut off, nothing drawn over anything): titles and rows wrap to more lines
rather than cut (a long file name breaks after - . _); the top app bar and the command rows grow, a title that won't
fit beside its command takes the line under it; the bottom row has no words to cut (labels are tooltips).
"Descargas" and "Papelera" fit the title at 20 sp; "Eliminar definitivamente" (Delete permanently) wraps to two
lines in a command row rather than shrink, and at 200% the commands go as many to a row as fit whole, so that no word is cut (a number and its unit,
and "2 seleccionadas", are held together by no-break spaces; a title too wide beside ✕ or ← moves under it whole); the
foot rows always end above the gesture bar. `spanish-large.png` draws Downloads, the trash (a pushed screen with its
commands at its foot) and selection mode in Spanish, at 100% and at the phone's largest font size (200%). The Select
all row reads **Seleccionar todo** (**Deseleccionar todo** once all are) and wraps rather than cut; selection's <!-- humanize: ok -->
commands are **Reanudar · Pausar · Quitar · Papelera · Eliminar · Más**, going 3 + 3 at 200%.

## Downloads, the home (`main-light.png`, `main-dark.png`, `main-end.png`, `main-empty.png`, `home-tooltips.png`) [1–4]

Top to bottom:

1. Android's status bar, with the app's small icon while anything downloads [15].
2. **Top app bar** [1], no ←: "Downloads" over the status line ("2 active · 9.3 MB/s · 2 waiting"; "Queue stopped"
   when it is: the queue button shows which), then **🔍 Search** [19] alone at its right end (Start / Stop queue moved
   to the bottom row on 2026-12-10).
3. **Filter chips** with counts [2] (as before).
4. **Select all row** [31, 34]: 48 dp, always there, pinned under the chips (under the VPN note when it shows); the
   list scrolls under it (`main-end.png`). Its round box sits in the rows' icon column: empty with nothing selected,
   a dash with some, ticked with all, the word then reading **Deselect all**. The whole row is its target. No row
   over an empty list.
5. **The list** [3] (icon or thumbnail, name, slim bar of segments, one line, Pause / Resume / Retry at the right
   end). The list runs down to the bottom row.
   - **Tap the icon** (or thumbnail) [34]: selects the row (Gmail's sender picture); it turns into the ticked circle on
     the selection tint. Its target is the icon's 48 dp column, the row's height. TalkBack names it Select NAME, or Unselect NAME once selected.
   - **Tap the rest**: a finished download opens its file, an unfinished one its screen, even while
     something is selected.
   - **Long press** (`row-menu.png`) [5, 34]: the row shows pressed and its menu opens beside it, selecting nothing:
     **Open file · Share file · Share link | Remove… · Move to trash… · Delete…** [32] (Open file and Share file
     dimmed until the file is there; Remove… with the list and ✕, Move to trash… the plain bin, Delete… the bin
     with ✕; each asks first, `delete.png`). Closed with nothing chosen, nothing changes.
   - **Show thumbnails** (`list-thumbnails.png`, Settings ▸ Files) [3, 12]: pictures, videos and songs show a small
     picture in place of the type's icon; off, the type's icon.
6. **The VPN note** under the chips, over the Select all row, when no VPN is on [18] (`vpn.png`).
7. **The bottom row** [4], five equal plain slots: **+ New download** (opens the sheet) · **Start / Stop queue** (a
   solid ▶ while stopped, ■ while it runs) · **Browser** (the globe: the page last in sight, or a new tab with the
   address bar focused) · **the tab button** (Tabs; hold for incognito tabs) · **☰** [6].
8. Android's gesture bar.

Empty [30] (`main-empty.png`): the + sign, "No downloads yet", "Tap + to add a link, the globe to find files on a
page, or share a link from another app."; the tab button reads 0. A filter with nothing in it says "Nothing here".

**Back** on Downloads leaves the app as before (downloads go on in the background).

### Search (`search.png`) [19]
🔍 in the top app bar turns the bar into the search field (Files by Google, ADM): ← closes it, ✕ clears the text,
the keyboard opens under the list, the chips count what matches, "2 of 12 downloads hold "ubuntu""; Back closes it.
With nothing matching, "Nothing here", the filter's name and the result line start under the chips, not centred in
what the keyboard leaves, and scroll when taller: at the largest text on a narrow phone the result line stays whole
above the keyboard (the second phone, drawn 360 dp wide; at 320 dp the line wraps further, still under the chips).
Taller than what the keyboard leaves, the column rests at its end: the result line stays whole and its heading
scrolls out of view above.
The result line keeps the theme's secondary text colour (onSurfaceVariant); the mockup's light grey only stands in for it.

### Selection mode (`selection.png`) [5, 31, 32]
- Starts with the first download selected (its icon, or Select all) and ends with the last one unselected.
- **Top app bar** in the tint: ✕ (Close selection) and "2 selected", nothing more: Select all is the row over the
  list. Back or ✕ unselects all and leaves.
- **Select all row** [31] (item 4 above), unchanged in place: a dash while some are selected, ticked with **Deselect
  all** once all are. It acts on the downloads the chip and search show.
- **Rows:** the ticked circle in place of the icon, on the tint; Pause / Resume / Retry stay at their ends, so the
  list never reflows.
- **The bottom row gives way** to the commands, icons over words, six slots (60 dp on a 360 dp phone): **Resume ·
  Pause · Remove · Trash · Delete · More** [32]: Remove (the list with ✕), Trash (the plain bin) and Delete (the bin
  with ✕) side by side, mildest first (my decision of 2026-12-08). One that doesn't apply is dimmed.
- **More** opens the sheet with the rest of the context menu, **Share** now among it (second, after Open): Open ·
  Share · Rename… · Move to… · Description… | Add mirror… · Connections ▸ (while it runs) · Restart | Copy link · Properties.

### Remove, Trash and Delete (`delete.png`, `delete-done.png`) [14, 32]
Three commands (2026-12-08), each asking first. A question names the count ("1 download" for one); its
buttons are **Cancel** (filled, the default, on the left) and the action as a text button on the right:

| Command | Title | Body | Action | Then the note |
|---|---|---|---|---|
| Remove | Remove 2 downloads from the list? | Their files stay in Download. | Remove | 2 removed from the list · Undo |
| Trash | Move 2 downloads to the trash? | Their files go to the trash (☰ ▸ Trash), where you can restore them. | Move to trash | 2 moved to the trash · Undo |
| Delete | Delete 2 downloads permanently? | Their files are erased from the phone. This can't be undone. | Delete | 2 deleted (no Undo) |

The old Delete question with its two choices (Delete the files for good / Remove from list only) is gone.

## ☰ Main menu (`main-menu.png`, `browser-menu.png`) [6]

☰ is only on the two homes (the bottom row's last slot). One sheet, as approved: a grid of labelled icons, then the
app's menu as text rows, ending at Exit.
- **Grid, first row everywhere:** New tab · New incognito tab · Favorites · History. **On a page, three more rows:**
  Add to favorites (Remove from favorites) · Find in page · Share · Desktop site | Reader view · Translate · Save as
  PDF · Print | Full screen (dimmed on a blank tab; `full-screen.png`).
- **Text rows:** File ▸ · Tasks ▸ · Help ▸ | Trash · Settings · About Herb's Download Manager | **Exit**.
- **Tasks ▸** (as approved, `main-menu.png`): Select all | Resume · Pause | Start queue · Stop queue | Stop all | Add mirror… ·
  Properties | Rename… · Move to… · Description… | **Remove ▸** · **Move to trash ▸** · **Delete ▸** [32], each
  holding Selected… | All finished… · All unfinished… · All missing files… · Entire list…; every item asks its
  command's question (`delete.png`; `main-menu.png` draws Remove ▸).
- Trash, Settings, History and Favorites **push their screen** over the home (Back returns). A submenu takes the
  sheet's place with ← and its name. Drag down, Back or a tap outside closes it.

## New download (`add-sheet.png`) [7]
As before: a bottom sheet over the screen in sight or the app that shared, ending at Cancel · Add to queue ·
**Download**. A page's download opens it over the page with "From SITE, with its cookies" [23].

## Add links (`add-links.png`) [8]
A **pushed screen** (was a tab): ← "Add links" over where the links came from, the filter, "5 found · 3 checked" with
Select all, the rows with checkboxes, the switches, and at the foot the summary over **Cancel · Add to queue ·
Download**. Any of the three, or ←, returns to the screen it came from.

## A download's screen (`detail.png`, `detail-info.png`) [9]
A **pushed screen** (was a tab): ← the file name over its state; the bar of segments; the figures; the tabs **Info ·
Connections · Mirrors · Options** (as before); at the foot **Pause · Restart · Share · Remove · Trash · Delete** [32],
icons over words, Remove, Trash and Delete side by side. **Copy link** moved to the Info tab, a copy icon at the Link
row's end (tooltip "Copy link"), as the Description row has its pencil. A long name ends in … in the bar. Tapping the
notification of one download opens it over Downloads, so Back shows the list.

## Settings (`settings.png`, `language.png`, `settings-browser.png`, `settings-browser-more.png`) [12, 27, 28]
A **pushed screen**: ← "Settings", one scrolling list in groups, as `settings.png` draws them:
- **Language** (first): Follow the phone (English).
- **Downloads:** Save to · Connections per download · Connections per server · Simultaneous downloads ·
  Speed limit (Off, all downloads) · Retries per source · When a file exists.
- **Files:** Look for checksum files · Keep the server's date · Show thumbnails.
- **Notifications:** When a download finishes · Check for a VPN.
- **Streams:** Video quality · Audio language · Subtitles.
- **Scheduler:** Start the queue at · Stop the queue at · Days.
- **Servers:** Server limits.
- **Network:** Only on Wi-Fi.
- **Browser** (last): Search engine · Text size · Passwords · Site permissions · HTTPS-Only mode · Clear browsing data.

Language (`language.png`: Follow the phone chosen, as the Settings row says) and Site permissions push
their own pages (← back to Settings).
- **Passwords** (Browser group): "Filled and saved by the phone's password manager"; it opens Android's "Passwords,
  passkeys & autofill" page (my choice, 2026-12-03).
- **Servers** group: Server limits. No Site logins and no Administrator password (bugs.md H35): a server's login for a
  download is asked for in a box [28] once per session and kept in memory until the app quits (`server-login.png`:
  normal, refused, and at the largest text in Spanish, where the heading and text scroll with a scroll bar above fields
  that stay in view). A page's login form is filled by Android's autofill (`prompts-more.png`).

## Questions and notes (`delete.png`, `quit.png`) [14]
- **Remove, Trash and Delete** each ask their own question, Cancel (filled, the default) left of the action: the
  table under Selection mode above (`delete.png`), then a note (`delete-done.png`), with Undo for Remove and Trash.
- **Exit** while downloads run asks "Exit while downloads run?" ("They pause, and go on the next time you open
  Herb's DM."), Cancel the default.

## Trash (`trash.png`) [13]
A **pushed screen** (was a tab), as File Manager+'s recycle bin (my decision 2): ← "Trash" over "3 files · 4.1 GB",
then the **Select all row** [31] under the title and over the files, as Downloads' selection (box empty, dash or
ticked; **Select all**, **Deselect all** once every file is picked; no icon in the title row, 2026-12-08); rows with the size, the folder it came from and when; tap to pick; at the foot **Restore · Delete permanently · Empty
trash**; Empty trash and Delete permanently ask, Cancel (filled, the default) left of the action. Glyphs: Restore the bin with an arrow up
(Material's restore_from_trash; ↻ is Restart's), Delete permanently the bin with ✕ (as Delete everywhere); a command left alone on its row is centred, Empty trash its own (Material's delete_sweep: lines sweeping into a bin).
**Wording:** "the trash" in running text, lower case, as Files by Google writes it ("Move to trash", "2 moved to the
trash"); "Trash" only as the screen's and the menu item's name.

## History and Favorites (`history.png`, `favorites.png`) [26]
**Pushed screens** (were tabs): History with ← "History" over "7 pages" and **🔍 Search history** at the top app bar's
end (the bar becomes the field, as on Downloads; Chrome, Firefox), by day, ✕ per row with Undo, and at its foot
**Clear history…** alone; Favorites with ✎ per row and nothing at its foot. A tap on a row opens
the page in a tab and shows it.

## The browser (`browser.png`, `browser-download.png`, `found-format.png`, `helper-formats.png`, `incognito.png`, `find-reader.png`, `translate.png`, `long-press.png`, `prompts.png`, `prompts-more.png`, `new-tab.png`, `browse-more.png`, `bar-tooltips.png`, `browser-tooltips.png`) [20–25, 27]
As approved, unchanged: the page to the status bar, Found on this page floating (folds with a long press), the address
field with the shield and its count and ⟳, the mode strip (Incognito with Close all, Reader view, translating), the bottom
row ‹ › Downloads [tabs] ☰, and every Firefox feature (find, reader, translate, long-press menus, prompts, new-tab
page, pull to reload). GeckoView with uBlock Origin; the shield's panel holds the per-site switch.
- **Found on this page** (`found-files.png`) [22]: a checkbox, a 40 dp thumbnail (else the type's icon), the type's
  badge before the name, size · server, ✕ per row; Delete all at the top; the At least filter; Add to queue ·
  Download at the foot.
- **Full screen** (`full-screen.png`) [27]: ☰ ▸ Full screen hides the address bar and the bottom row; one small
  ⤡ button floats at the right edge (drag it up or down; its tooltip "Leave full screen" over "show the address bar
  and the buttons again"); ⤡, Back, or Android's swipe from an edge (immersive
  mode, as a video in full screen) brings the bars back.

## Tabs (`tabs.png`, `tabs-more.png`, `tabs-modes.png`, `tabs-modes-more.png`) [24]
PR #177's Tabs, with one change: **only web pages are listed** (no Downloads row). So:
- The tab button counts pages (3), or incognito pages on an incognito page; 0 with none, on Downloads.
- **Close all** closes every page and shows Downloads, "3 tabs closed" with Undo; dimmed with no page open.
- With no page open, Tabs shows "No open tabs" and + New tab (`tabs-more.png`).
- Close all's tooltip: "close every page tab (Undo brings them back)"; Close incognito tabs': "close every
  incognito tab and delete their cookies (no Undo)".
- Hint: "Tap a tab to show it. Hold the tab button for incognito tabs. Your tabs come back after a restart."
- Holding the tab button works on Downloads too.

## Notification, Share, About, icon (`notification.png`, `share.png`, `about.png`, `icon.png`) [15–17]
As before. The notification shows the progress (no Keep on Top or floating window, decision 1); tapping it opens that
download's screen over Downloads (two or more: Downloads). Share: one link opens its page in a new tab, in sight;
several open Add links. About is a dialog over the screen in sight.

## Ways back

- **Pushed screens:** ← or Back returns to the screen that opened them; nothing is lost. Back is Android's
  predictive back: during the gesture the screen shrinks and the one under it shows, as in Settings; a sheet slides down
  with it, a dialog fades.
- **A page:** Back goes back a page; at a tab's first page it closes a tab another tab opened and shows that one, else
  shows Downloads and the tab stays open.
- **Data:** as `../layout.md` "Ways back", with Trash's Undo and Delete's question above.

## Icon-only controls

Every one has an accessible label and a long-press tooltip, the label over what it does, as `../layout.md`'s table,
plus Downloads' (`home-tooltips.png`): **🔍 Search** in the top app bar, "Search downloads" over "show only the downloads whose name,
link or description holds a text"; **Browser** over "the page last in sight, or a new tab to find files on a page"; **←**
"Navigate up" over "back to SCREEN". The tab button has no tooltip on either home: its hold is the switch to incognito
tabs (PR #177); TalkBack reads "Tabs, 3 open" with the action "Switch to incognito tabs".

## Command line and MCP

As before: no `hdm` on a phone; sharing a link covers `hdm add`.
