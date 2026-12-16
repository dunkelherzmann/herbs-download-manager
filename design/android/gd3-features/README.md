# The Ghost-Downloader-3 features of 2026-12-07, on Android: rough phone mockups

**Approved by the Overlord on 2026-12-10, with two decisions shown to dunkelherzmann, his to change before the code pieces start:** (1) Language as a group on Settings ▸ General instead of the plan's own page "Settings ▸ Language"; (2) "Move finished files into their category's folder" on by default (Android: Auto-categorize on). <!-- humanize: ok -->

Rough mockups in the style of the approved phone redraw (`../phone/`, its `layout.md` and Sizes): `mockups.py`
imports `../phone/mockups.py` and draws with its greys, glyphs and screens. They draw the four features of
`enhancements.md`'s GD3 entries ("All six", 2026-12-07) that name Android, and the parts of unpacking (Part I §20)
that `../mdm-features` doesn't draw (it has Settings ▸ Files' two rows and the password asked after an automatic
unpack). `sh design/android/gd3-features/render.sh` draws the SVGs and renders `NAME.png` and `NAME-dark.png`
(headless Edge, twice the size). Orange **P** pills are the rows below; numbers in orange circles are the Elements of
`../phone/README.md`. Ghost-Downloader-3 (GD3) is GPL-3.0: only the features came from it; the arrangements come
from the apps named below, and none of their code, pictures or words were copied.

| Picture | What it shows |
|---|---|
| `unpack-command` | A finished Photos.zip long-pressed: selected, its menu with **Unpack** under Open file; its own screen ▸ Info with the Archive row, "Zip · not unpacked" and **Unpack**; a locked archive's password, asked from Unpack (Cancel · **Unpack**), the keyboard open; the screen while "Unpacking 45% · into Photos" |
| `unpack-rows` | Downloads with trip-videos.7z.001 "500 MB · Waiting for parts 3 and 4" while part 4 downloads, Photos.zip "2.2 GB · Unpacking 45%" with its bar, Scans.zip "310 MB · Finished · unpacked into Scans"; later, the set "500 MB · Finished · unpacked into trip-videos" and Photos.zip's row in red, "Not enough space to unpack"; the notification "Finished: Photos.zip" with "Not enough space to unpack Photos.zip" |
| `categories` | Downloads with a **Category ▾** chip before the status chips; tapped, a sheet: All categories 12, Music 1, Videos 1, Pictures 0, Documents 2, Programs 3 (the .iso files), Archives 4, Lectures 1, Other 0 (empty ones dimmed), Edit categories…; Archives picked: the chip says Archives and is tinted, the status chips count only its 4 downloads |
| `settings-categories` | Settings ▸ Files with Categories ("On · 7 categories, each with its own folder") above the unpack rows; the Categories screen: Auto-categorize downloads (on, the default), each category over its folder (Lectures also over its website), Other last ("Stays in Download: what fits no category"), New category at the foot; Music's screen: Name, Folder, File types, Websites, and no Delete (a built-in category); Lectures, his own, with Delete category and "pdf" in red, "pdf is already in Documents" |
| `zip-sheet` | New download for a zip on a server that sends parts: the approved fields plus **Files inside**, "All 1,204 files, as one zip", **Choose…**; Choose… raises the sheet to the zip's tree with checkboxes, "3 of 1,204 files · 86 MB", the line saying only those are downloaded, already unpacked, and Save to "Download/photos-2026" |
| `zip-states` | The same sheet while "Reading the zip's list of files…" (a spinner in Choose…'s place); a server that can't send parts: "Only the whole zip: this server can't send parts of it", Choose… dimmed, Connections 1, "2.2 GB, not resumable" |
| `proxy` | A running download's screen ▸ Options with **Proxy** ("Phone's proxy") under Connections; its single-choice dialog (Phone's proxy · No proxy · Manual…); Manual proxy with Type, Hostname and a Port of 70000 in red, "A port is a number from 1 to 65535"; a proxy picked while it runs, "Reconnecting through proxy.example.net:3128…" with Undo |
| `speed-up` | A running download's screen ▸ Connections: "6 of 32 connections in use: a 7th made it no faster", the six connections under it |

## The parts and where each comes from

| P | Part | What it says | Where the idea comes from |
|---|---|---|---|
| P1 | **Unpack** in a finished archive's long-press menu, under Open file (the file's own commands first, then Share, then Remove, Trash, Delete). Shown only for an archive §20 reads; whatever "Unpack archives when they finish" is | Unpack; tooltip-free (a menu item with its word) | `../../desktop/mdm-features/spec-proposal.md` §20 ("the download's context menu (and Android's long-press actions) has **Unpack**"); ZArchiver and Files by Google open an archive's commands from the file itself; the approved long-press menu [3] |
| P2 | **Archive** row at the end of Info: "Zip · not unpacked", a tonal **Unpack** at its end; after: "Unpacked into Photos" | as drawn | The approved Info tab [9], where Copy link sits beside its row: the six commands at the foot stay as approved, so Unpack lives beside the fact it acts on |
| P3 | **The password, asked from Unpack**: the approved dialog (`../mdm-features`, P11) with its first line only (the second spoke of Skip) and **Cancel** in Skip's place (he asked for it, so nothing is being skipped); wrong: the field red, "Wrong password: 2 tries left", as there | as drawn | `../mdm-features` P11; Material's dialog with Cancel and the action |
| P4 | **Unpacking** on the download's screen: the title row's line says "Unpacking 45%", the Archive row "Unpacking 45%" over a slim bar (the folder isn't known until it's made: Part III); no Unpack button meanwhile | as drawn | The spec's progress text (§20); the row's slim bar [3] |
| P5 | **The row's steps**: "2.2 GB · Unpacking 45%" over the slim bar in the accent; "500 MB · Waiting for parts 3 and 4" on a split set's first part; "310 MB · Finished · unpacked into Scans" | §20's words | Spec §20; the desktop's P20 (`../../desktop/mdm-features`): the row carries the step, as Downloading does |
| P6 | **A failed unpack**: the row's line in red, "Not enough space to unpack" (§20's other causes the same way, without the file's name, which the row already shows); it still counts as Finished in the chips. The notification says it failed ("Couldn't unpack: Photos.zip") with that line, all of it when expanded, and the step it names: Restart for a damaged archive (the app asks first), else Open | §20's words | Spec §20 and Part III §10 (Failed rows in red, the finished notification [15]); the archive stays, so nothing to undo |
| P7 | **Category ▾**, the first chip of Downloads' row, before the approved status chips; once a category is picked it shows that name, tinted | Category; TalkBack "Category: all categories" | Google Drive's Type chip on Android (a chip with ▾ that opens a list of kinds, before its other filters); AB Download Manager's Android home (a category over its status filter, `android/.../home/FilterStatusIndicator.kt`, `RenderStatusFilterMenu.kt`); Files by Google's chips [2] |
| P8 | **The Category sheet**: single choice, All categories first, then the built-in six (Music, Videos, Pictures, Documents, Programs, Archives), his own A to Z, **Other** last, each with its count, empty ones dimmed; **Edit categories…** opens Settings ▸ Categories | as drawn | AB DM's category panel with counts; the approved sheets [6, 7]; Other for what fits no category (decided for both platforms, 2026-12-10) |
| P9 | **A category picked**: only its downloads; the status chips count inside it; All categories in the sheet clears it | as drawn | AB DM (category and status combine); spec Part III §2 (the chips count only what matches, as Search does) |
| P10 | **Categories** in Settings ▸ Files, a row with its state ("On · 7 categories, each with its own folder") that opens its own screen, as Language does | as drawn | The approved Settings list [12]; spec Part III §9 (Site permissions and Language open over it the same way) |
| P11 | **Categories**: Auto-categorize downloads (a switch, on by default, "Finished files go into their category's folder"), then each category over its folder (and website, if it has one) in the sheet's order, **Other** last ("Stays in Download: what fits no category"); **New category** at the foot. No Restore defaults: the built-in ones can't be deleted | as drawn | AB DM ("Auto Categorize Downloads", Add Category, `en_US.properties`); Gopeed ("Auto-categorize by file type"); the foot's commands, icon over word [11] | <!-- humanize: ok -->
| P12 | **A category's screen**: Name, Folder (folder picker), File types (endings with spaces, the field wraps), Websites, with a line under it: a file from these comes here whatever its type; **Delete category** at the foot only for one of his own (the built-in six can be changed, not deleted). Each change applies at once, as in Settings | as drawn | AB DM's category sheet (Category Name, Category Download Location, Category file types, URL Patterns; `CategorySheet.kt`); its defaults are Download/<name> (`DefaultCategories.kt`); the entry in `enhancements.md`: a rule by website comes before the type |
| P13 | **A type in two categories**: the field red, "pdf is already in Documents" under it; the type stays where it was | as drawn | Gopeed ("{extension} is already used by {category}"); Material's error line under the field |
| P14 | **Files inside** in New download, after Save to, for a .zip on a server that sends parts: "All 1,204 files, as one zip" and **Choose…**; Back from the list returns here with "3 of 1,204 files · 86 MB, unpacked" and the Name without .zip | as drawn | Ours (no phone app picks files inside a zip that is still online); the row is built like Mirrors (line under, outlined button at the end) |
| P15 | **Choose…**: the sheet rises nearly to the top with the zip's name and size, its tree (▸/▾, checkbox, type tile, name over size), "3 of 1,204 files · 86 MB", the line "Only these are downloaded, already unpacked, into a folder with the zip's name.", Save to "Download/photos-2026" and the sheet's buttons | as drawn | The approved torrent sheet (`../mdm-features`, P7: qBittorrent's add dialog); ZArchiver and Files by Google list an archive as folders and files with checkboxes |
| P16 | **Reading the list**: "Reading the zip's list of files…", a spinner where Choose… goes; Download works meanwhile (the whole zip) | as drawn | The torrent sheet's wait (`../mdm-features`, P7), kept small since it takes a second, not a minute |
| P17 | **No parts**: "Only the whole zip: this server can't send parts of it", Choose… dimmed, Connections 1 (dimmed − +), "2.2 GB, not resumable" | as drawn | The enhancement ("A server without ranges downloads the whole zip, as now"); the approved sheet's size line |
| P18 | **Proxy** on a download's Options tab, under Connections: its choice under the label; a tap opens the choices. Changeable while it runs | Proxy | Gopeed's per-download proxy (follow settings, none, custom; `create_task_window_page.dart`); AB DM's proxy words; the approved Options tab [9] |
| P19 | **Proxy for this download**, a single-choice dialog: **Phone's proxy** ("The proxy the phone's Wi-Fi or VPN gives, or none", the default: the core follows the phone's proxy, spec Part III §9.2), **No proxy** ("Straight to the server") and **Manual…** ("A proxy of your own, for this download only"); Cancel | as drawn | Gopeed's per-download proxy (follow settings, none, custom); Android's own Wi-Fi proxy (None, Manual); the approved choice dialog (`../mdm-features`, Secure DNS) |
| P20 | **Manual proxy**: Type (HTTP, SOCKS5), Hostname, Port; OK checks only the format (nothing is tried): a port out of range turns Port red with "A port is a number from 1 to 65535" under it; Cancel · **OK**. A proxy that can't be reached fails that source like any network error, with its retries | as drawn | Android's Wi-Fi proxy fields (Proxy hostname, Proxy port); AB DM's Proxy type; Material's error line under the field |
| P21 | **Changed while it runs**: the row shows the new proxy, and the core's text in Android's snackbar, "Reconnecting through proxy.example.net:3128…" (or "Reconnecting without a proxy…"), on two lines when it needs them, with **Undo** (back to the one before) | as drawn | The enhancement ("changing it mid-download reconnects and resumes, as swapping a link does"); the approved notes with Undo [14] |
| P22 | **Auto speed-up on Connections**: the line over the list says how many are in use and why it stopped adding: "6 of 32 connections in use: a 7th made it no faster"; − and + still set the cap | as drawn | The approved Connections tab [9]; the enhancement (it adds while each makes it faster, within the cap) |

**Auto speed-up needs no control of its own.** The core adds connections while each makes the download faster, within
the cap Connections already sets (the − 32 + on New download and on Options) and the server's own limit. Only the
Connections tab's line changes (`speed-up`, P22).

**Speed on the Dock or tray and aria2** are desktop only (the entries name Mac, Linux and Windows): not drawn.

## Words, and where they come from

Unpack (the spec, §20; ZArchiver and Files by Google say Extract, the desktop proposal chose Unpack) ·
Categories, Category, Music, Videos, Pictures, Documents, Programs (AB DM's `DefaultCategories.kt` and dunkelherzmann's
list), Archives (dunkelherzmann's word; AB says Compressed) · Auto-categorize downloads (AB: Auto Categorize Downloads;
Gopeed: Auto-categorize by file type) · Folder (AB: Category Download Location) · File types (AB: Category file types;
Gopeed: Associated Extensions) · Websites (dunkelherzmann's "by website"; AB: URL Patterns, jargon) · New category, Delete
category (AB: Add Category, Delete Category; "New" as the approved New download, New tab) · Other (decided for both
platforms, 2026-12-10) · Proxy (AB, Gopeed), Phone's proxy (ours, as Gopeed's "follow settings"), No proxy (AB, Gopeed), Manual… (Android's own Wi-Fi proxy; AB and Gopeed say No Proxy,
Manual Proxy, Custom Proxy), Manual proxy as the dialog's title · Type (AB: Proxy type), Hostname, Port
(Android's Wi-Fi proxy) · Files inside, Choose… (ours: no surveyed app names it) · sentence case throughout
(`../phone/README.md`, Decisions).

## What didn't fit, and what wasn't looked at

- **"Files inside" is ours.** No phone app was found that lists a zip still on a server; GD3 does it on the
  desktop, and only its feature was taken. The list itself is the approved torrent sheet's.
- **Categories sort at the finish**, as the entry says ("finished files sort themselves into folders"), so New
  download's Save to stays Download and the file moves to Download/Music when it finishes. AB DM instead puts the
  category's folder into Save to when the download is added; that would show the folder before it starts, but a rule
  by website can't always be known then (a link that redirects).
- **The category chip and the status chips share one row.** A second row of chips would cost 48 dp of list on every
  visit for a filter used now and then; the row already scrolls sideways.
- **`../mdm-features/settings-files` says "Zip, 7z, rar and tar files"**, but §20 says `.rar` isn't read. Here the row
  says "Zip, 7z and tar files"; the mdm-features picture should change to match (not touched here).
- **Proxy login** (a username and password for a proxy that asks) isn't drawn: neither the entry nor Android's own
  proxy fields have one. If needed it goes under Port in Manual proxy, marked for autofill as the server login is.
- **Proxy in New download** isn't drawn: the entry places it on the download ("for one download, changeable while
  it runs"), and Options is where the running download's settings already are. Gopeed has it in its add dialog's
  Advanced options; it could be added there later.
- **Unpacking's own notification** (progress while the app is out of sight) is the download service's notification,
  as for a download; not drawn again.
- **Not looked at:** no app was run. Google Drive's Type chip, ZArchiver and Files by Google are drawn from how they
  ship as remembered and their store listings, not from fresh pictures; AB DM and Gopeed from their source in
  `.investigation/src/` (AB DM f15b691). GD3 wasn't opened (GPL: ideas only, and the entries describe the features).
  No Craft investigation was written: this job was limited to this folder.
