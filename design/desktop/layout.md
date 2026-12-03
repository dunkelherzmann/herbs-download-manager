# Desktop layout in egui (Mac, Linux, Windows): rough draft, 2026-12-03, revised 2026-12-04

A rough mockup: arrangement and proportions only. Greys stand in for each system's own light and dark colours
(taken from Finder, File Explorer and the desktop's file manager on each machine when it's built), the glyphs for the
final icon set. Numbers in brackets are rows of `references.md`, and the orange badges in the pictures.
`sh design/desktop/render.sh` draws the SVGs (`mockups.py`) and renders the PNGs (headless Edge, twice the size);
every picture comes light (`NAME.png`) and dark (`NAME-dark.png`).

The goal is today's Mac app in a new toolkit: the same windows, controls, commands and shortcuts, one look on the
Mac, Linux and Windows. Only the title bar and its window buttons differ per system (`title-bars.png`).

| Picture | What it shows |
|---|---|
| `main` | The main window: title bar, header row, sidebar, list, footer; Keep on Top's hover text |
| `main-menu` | ☰ open, with Tasks ▸ Delete ▸ open; Keep on Top on (pin filled) |
| `main-context` | Two downloads selected, the context menu with Pause's hover text |
| `main-search` | The find bar with "ubuntu"; the footer's note "2 removed from the list" with Undo and its hover text |
| `main-empty` | No downloads yet |
| `main-drop` | Links dragged over the window |
| `new-download`, `add-links`, `batch` | The three ways to add |
| `download-info`, `-connections`, `-mirrors`, `-options` | A download's own window, one per tab |
| `settings`, `sign-ins` | Settings and its Sign-ins window |
| `dialogs` | The alerts and sheets, each as it sits near the top of its window |
| `about`, `crash-report` | About; the crash report at the next start |
| `titlebar-compare` | **Choose A or B**: the whole main window with each option on macOS, Linux and Windows, the costs under each |
| `title-bars` | Option A's title bar on macOS, Linux (GNOME's round tiles) and Windows 11 (maximize a square) over the same header row |
| `system-words` | The words and keys that differ per system: the ☰ menu's end, the context menu, the Delete alert |
| `backup` | Proposal: Back Up and Restore in ☰ File, with their dialogs |
| `system-menus` | What stays the system's own: the Mac menu bar's app menu, Linux's and Windows' icon menus, the notification |

## What egui changes, and its limits that shape the layout

- **The title bar: A or B** [1] (`titlebar-compare.png`), both possible in egui. **A**: the system's own title bar,
  the toolbar in a row under it (Herb's Contacts Optimizer). **B**: the toolbar inside the title bar, as today's Mac;
  Herb's Terminal ships it in egui: on the Mac a full-size content view with the title bar hidden (macOS keeps its
  three lights), on Linux its own top of the frame with GNOME's round buttons where GNOME's layout puts them and
  moving and resizing by hand, on Windows its own caption row with Windows' 46-wide buttons over Windows' frame.
  A costs one row (about 40 points) and looks different from today; B costs that hand-drawn frame top and buttons on
  Linux and Windows, Windows' snap menu over maximize built by hand, and the app's name drawn by us. Every other
  picture shows A until Herbert chooses; with B only the top row changes.
- **No native menus** [4, 12]: ☰ and the context menus are egui popups. They can't leave the window: a submenu that
  would cross the right edge opens to the left, and a long menu in a small window scrolls. The smallest window
  (760 × 420 today) still fits ☰ with Tasks ▸ Delete ▸ open. Shortcuts are read by the app itself
  (`consume_shortcut`), from any of its windows, and shown at the right of each item.
- **The macOS menu bar** keeps its app menu [25] through a little Mac-only code (muda or AppKit), since macOS always
  shows one; it holds nothing the ☰ menu doesn't.
- **No native table** [6]: `egui_extras::TableBuilder` gives resizable, sortable columns and a header context menu;
  it has no column dragging (see Gaps) and no type-to-select.
- **No native tab view** [18]: a segmented row of buttons.
- **Several windows** (New Download, Add Links, Batch, each Download window, Settings, Sign-ins, About) are egui
  viewports, each a real system window with its own title bar, so Keep on Top, ⌘W, Minimize and the Window menu act
  on them as today. Alerts are `egui::Modal`s near the top of their window.
- **File and folder pickers** stay each system's own (the `rfd` crate): Import, Export, Choose…, Move To….
- **Drag and drop** of links, text and HTML from a browser, the Dock icon, Services, notifications, the status-area
  icon, Open With, one copy at a time, Keep on Top on GNOME: each system's own code under the shared window (the
  enhancement's plan, step 4). egui itself only sees dropped files.
- **Hover texts** are egui tooltips, also the accessible names (AccessKit), so every control in the tables below has one.
- **Icons** [28]: one monochrome set drawn by the app, the same on every system, in place of spec §3's per-system
  symbols.

## Main window (`main`, `main-menu`, `main-context`, `main-search`, `main-empty`, `main-drop`)

Top to bottom:

1. **Title bar** [1]: the system's own, smallest, "Herb's Download Manager" only (option A; with B, items 1 and 2 are
   one row: the window buttons, the name, then the toolbar ending in Search, 📌, ☰, and on Linux and Windows the
   window buttons at the right end).
2. **Header row** [2]: New Download │ Resume, Pause │ Start Queue, Stop Queue │ Stop All │ Delete │ Settings; at the
   right end **Search** [9], **Keep on Top** [3], **☰** [4]. Framed icon buttons, dimmed when they don't apply.
3. **Sidebar** [5] at the left, from under the header row to the footer, resizable by its edge (190–360 wide):
   All, Downloading, Paused, Finished, Unfinished, each with its count and a disclosure triangle that opens its seven
   file-type groups (Compressed, Documents, Music, Pictures, Video, Programs, Other) with their counts.
4. **Download list** [6, 7] to its right: column titles, then one row per download, newest first. While searching,
   the find bar [9] is a strip over the column titles (the search glyph, the field, "2 of 8 shown", Done at its right
   end) and the list moves down under it. Empty: [11].
5. **Footer** [8], full width: "1 selected · 2 active · 10.7 MB/s · Queue running, 1 waiting, stops at 07:00, then
   sleeps", then for a few seconds a notice ("Added as a mirror of “file.zip”", "2 removed from the list" with
   **Undo** [13], "The file couldn't go to the Trash and stays where it is").

Buttons that don't apply are dimmed: with the queue running, Start Queue; with nothing selected, Pause and Delete;
with an empty list and the queue stopped (`main-empty`), Resume, Pause, Stop Queue, Stop All and Delete, so only
New Download, Start Queue, Settings, Search, 📌 and ☰ are live.

Over everything while links are dragged in: the dimmed window and "Drop links here" [10]; over a row, only that row
is highlighted ("Drop to add as mirrors").

### Hover texts (⌘ is Ctrl on Linux and Windows; keys that differ are in "Words per system")

| Part | Hover text | Current feature |
|---|---|---|
| New Download | New Download: add a link to download (⌘N) | T1 |
| Resume | Resume: continue the selected downloads, or with none selected start the waiting ones (⌘R) | T2 |
| Pause | Pause: stop the selected downloads, keeping what's downloaded (⌘.) | T3 |
| Start Queue | Start Queue: download waiting items one after another (⇧⌘R) | T4 |
| Stop Queue | Stop Queue: stop starting new items from the queue | T5 |
| Stop All | Stop All: stop the queue and pause every running download (⌥⌘.) | T6 |
| Delete | Delete: remove the selected downloads from the list (⌘⌫) | T7 |
| Settings | Settings: the folder, connections, queue, scheduler and the rest (⌘,) | T8 (today only "Settings (⌘,)": a word added) |
| Search | Search: show only downloads whose name, link or note contains some text (⌘F) | T10 |
| Keep on Top | Keep on Top: keep Herb's DM above every other app's windows (⌃⌘T); while on: Keep on Top is on: Herb's DM stays above other apps' windows. Click to turn it off (⌃⌘T) | T11 |
| ☰ | Main Menu: every command, from File, Edit, Tasks, View, Window and Help to Settings and Quit | T9 |
| A disabled button | its hover text, then why: "Select a download first", "The queue is already running" | new (`product.md`: says in its hover text why it can't) |
| Sidebar filter or group | Show only downloading downloads (the filter's meaning); a group: "Show only video files among …" | new (today none) |
| Column title | Sort by Size; click again for the reverse order. Right-click to show or hide columns | today's header behaviour, words new |
| Name cell | the download's link | today |
| Status, Location, Note cells cut short | the whole text | today |
| Segments bar under a name | 47%: 2.8 of 5.9 GB; green parts are done | new |
| Find bar field | Show only downloads whose name, link or note contains this text | today |
| Done (find bar) | Done: hide the search and show every download (Esc) | today |
| Footer | the same line, whole, when it's cut short | new |
| Undo (footer) | Undo: put the 2 downloads back in the list (⌘Z) | new [13] |

### The ☰ Main Menu (`main-menu`)

Top level: **File ▸ · Edit ▸ · Tasks ▸ · View ▸ · Window ▸ · Help ▸ · — · Settings… ⌘, · About Herb's Download
Manager · — · Hide Herb's DM ⌘H · Quit Herb's DM ⌘Q**. Quit is last: **Quit Herb's DM ⌘Q** on the Mac,
**Quit Ctrl+Q** on Linux, **Exit** on Windows (`design.md` 2).

| Menu | Items (as today, `MainMenu.swift`) |
|---|---|
| File | New Download… ⌘N · Import Links… ⇧⌘O · Add from Clipboard ⇧⌘V · Batch Download… ⇧⌘N · Export Links… ⇧⌘E · — · (proposal [30]: Back Up Herb's DM… · Restore from Backup… · —) · Close Window ⌘W |
| Edit | Undo ⌘Z · Redo ⇧⌘Z · — · Cut ⌘X · Copy ⌘C · Paste ⌘V · Select All ⌘A · — · Find ⌘F. Undo also takes back Remove from List [13]; Paste with no text field active opens Add Links (§5.2) |
| Tasks | Resume ⌘R · Pause ⌘. · — · Start Queue ⇧⌘R · Stop Queue · — · Stop All ⌥⌘. · — · Add Mirror… ⌥⌘M · Properties ⌘I · — · Rename… · Move To… · Note… · — · Delete ▸ (Selected ⌘⌫ · All Finished · All Unfinished · All Missing Files · Entire List) |
| View | Show Sidebar / Hide Sidebar ⌃⌘S · Keep on Top ⌃⌘T (ticked while on) · Columns ▸ (every column but Name, ticked when shown) · Show Download Window ⌘O |
| Window | Minimize ⌘M · Zoom · — · Bring All to Front |
| Help | Herb's Download Manager Help ⌘? (F1) |

### Context menu of a download (`main-context`) [12]

Open · Open With ▸ (the system's apps, the default first and marked "(default)"; "No File Yet" / "No Apps";
Choose Another App… on Windows; Choose an App… on Linux) · Show in Finder · Rename… · Move To… · Note… · — · Resume ·
Pause · Restart… · — · Add Mirror… · Connections ▸ (Add Connection · Remove Connection · "14 of 32 connections in use"
· one line per live connection) · — · Copy Link · Properties · — · Delete…. Right-clicking a row outside the
selection selects it first. Items that don't apply are dimmed; Connections is hidden for a finished download.

### Closing, remembering

- **Closing the window** (its close button, ⌘W, Hide Herb's DM) leaves the app running and downloading: in the Dock
  on the Mac, in the notification area on Windows, in the status area on Linux [26]; opening the app again brings it
  back. Quit asks "Downloads are running. Pause them and quit?" (Cancel the default) when any run.
- **Remembered** (in the app's own data folder, a test copy's separately): the window's size and place, the sidebar's
  width and whether it's shown, which sidebar groups are open and the chosen filter, the columns shown, their widths,
  order and the sort; each other window's size and place; Keep on Top. Not remembered: the find bar's text.

## New Download (`new-download`) [14]

Title "New Download". Rows: **Link** (filled from the clipboard when it holds a link) · **Mirrors** (one per line)
· **Name** (from the server, editable) · **Save to** (folder, Choose…) · **Connections** (1–32) · **Size** [29]
("5.9 GB, resumable · 120 MB downloaded already") · **Stream: Only the sound** (dimmed unless the link is a stream).
Buttons at the bottom right: **Cancel** (Esc) · **Add** · **Download** (default, Return).

Hover texts (today's): Link: the address of the file to download · Mirrors: other servers with the same file, one
address per line (optional) · Name: the file name to save as · The folder the file is saved to; Choose… picks another
· Choose the folder to save to · Connections: how many parts of the file download at once (1–32) · For a streamed
video: save just its sound (.m4a, or .mp3), as the site sends it · Close without adding anything (Esc) · Add: put it
in the queue without starting it · Download: start it now (Return).

## Add Links (`add-links`) [15]

Title "Add 6 Links" (the count). Top: **Filter** · **Check All** · **Uncheck All**. The list: tick, Name, Size,
Folder, Link; click a title to sort, again to reverse. Each row's result as it's checked: the real name and size,
"Checking…", "Scanning page…", "Offline (404 Not Found)" in red and unticked, "Needs a sign-in"; a page's row gives way
to the files on it. Under it: **Treat as mirrors of one file** (offered when names or sizes match), **Only the sound
of streamed videos** (offered when a stream is ticked), **Save to** with Choose…. Bottom: the summary ("6 links
checked: 4 downloads, 1 with a mirror"), **Cancel · Add · Download**. Links dropped on it join the list ("Drop
links to add them" while dragging); one already listed is skipped, a beep when none was new; Add or Download with
nothing ticked beeps.

Hover texts (today's): Filter: show links whose name or address contains the text · Tick every link shown · Untick
every link shown · Combine the checked links into one download that uses each of them as a source · Save just the
sound of each checked stream (.m4a, or .mp3), as the site sends it · The folder the files are saved to; Choose… picks
another · Links to the same file (same name and size) are added as one download and its mirrors (summary) · each cell:
its whole text · Sort by name; click again for the reverse order · the three buttons as New Download's, plural.

## Batch Download (`batch`) [16]

Title "Batch Download". The help line ("Put a range where the number or letters change: …"), the pattern field,
the first and last links with "…" between, the count; **Cancel · Continue…** (opens Add Links). Hover texts: Batch
link: a link with a range placeholder · Close without adding anything (Esc) · Show the links in the Add Links window.

## Download window (`download-info`, `download-connections`, `download-mirrors`, `download-options`) [17, 18]

Title: the file's name. One window per download (opening it again brings it forward). Top: the segments bar; under
it the percent (large), "2.8 GB / 5.9 GB · 9.1 MB/s · 5 min left", **Pause** (or Resume) and **Close**. Then the
tabs **Info · Connections · Mirrors · Options**, and the chosen tab's page:

- **Info**: Link, Folder, Size, Resumable, Date Added, Date Finished ("Not yet", dimmed, while unfinished), Checksum (each value selectable, long ones cut in
  the middle with the whole in the hover text).
- **Connections**: Source, Range, Downloaded, Speed, State; under it **+** and **−** and "14 of 32 connections in use".
- **Mirrors**: on/off tick, Address, State (red for Failed, Different file, File changed), Connections, Speed, Served;
  under it **Add Mirror… · Copy Link · Make Main Link · Remove** (Make Main Link and Remove dimmed while the main
  link is selected, their hover text saying why); right-clicking a source offers Copy Link, Make Main
  Link, Remove; ⌘C copies the selected source.
- **Options**: Connections (1–32), Speed limit (Limit to [ ] KB/s or MB/s), Checksum (MD5, SHA-1, SHA-256, SHA-512 and
  the value; a pasted value picks its kind) with the line under it.

Hover texts (today's): The file's ranges: filled parts are downloaded, gaps are still to fetch · Pause: stop, keeping
what's downloaded (⌘.) / Resume: continue (⌘R) · Close this window; the download keeps going · Add a connection now ·
Remove a connection now · Add Mirror: another server with the same file (⌥⌘M) · Copy the selected source's address
(⌘C) · Make Main Link: the selected mirror becomes the download's link, and the link becomes a mirror. What was
downloaded is kept · Remove the selected mirror; the original link can only be turned off · Turn this source off; its
connections move to the others / Turn this source on · Connections for this download (1–32), applied at once · Limit
the download speed of this download · The most this download may download each second · Kilobytes or megabytes a
second · The kind of checksum: MD5, SHA-1, SHA-256 or SHA-512 · The value the site publishes for this file; it's
checked once every byte is in.

Closing it never stops the download. Its tab and size are remembered.

## Settings (`settings`) [19] and Sign-ins (`sign-ins`) [20]

Settings: one window, each change applied at once, no OK. Groups under small headings, in today's order within each:

- **Downloads**: Save downloads to (Choose…, Use Downloads) · When a file exists · Show a notification when a
  download finishes · Keep the server's date for finished files · Look for checksum files next to the link · Watch
  the clipboard for links.
- **Connections**: Connections per download · Connections per server · Downloads at once · Speed limit (Limit to,
  number, KB/s or MB/s) · Retries per source · Server limits ("2 servers limit connections", Forget).
- **Scheduler**: Start the queue at · Stop the queue at · On (Mon … Sun) · When the queue is done.
- **Streamed video**: Video stream quality · Sound language · Subtitles.
- **Sign-ins and browser**: Sign-ins ("3 saved, encrypted", Manage…) · Browser extension (Show Extension Folder, with
  how to load it under it).

Every control keeps today's hover text (`SettingsWindowController.swift`), for example "Watch the clipboard: links
copied in other apps open Add Links (what was copied before this was on is left alone)".

Sign-ins: **Add… · Edit… · Delete** at the left, **Lock / Unlock… · Create / Change Administrator Password…** at the
right; the list (Site, User name, Password hidden, Cookies and referer, Stored); the line on how they're kept.
Double-click edits. Hover texts as today ("Add a site's user name, password, cookies or referer", …).

## Alerts and sheets (`dialogs`) [21, 22]

Each sits near the top of its window: the app's icon, the bold question, its explanation, the buttons side by side,
**Cancel first** (at the left), the default filled, destructive ones in red. Return presses the default, Esc cancels,
Tab and the arrows move between buttons; a text field keeps Tab and arrows.

| Alert | Buttons, left to right (default *in italics*) |
|---|---|
| Delete “x”? / Delete N downloads? | Cancel · *Remove from List* · Move to Trash Too (red). Missing files: Cancel · *Remove from List* |
| A different “x” is already in … (§5.6) | Skip · Replace (red) · *Keep Both*; "Do the same for the rest" when more follow |
| This download can't be resumed and will start over. Pause anyway? | *Cancel* · Pause |
| Restart “x”? | *Cancel* · Restart (red) |
| Downloads are running. Pause them and quit? | *Cancel* · Pause and Quit |
| The queue is done (60 s countdown) [22] | *Cancel* · Quit Now / Sleep Now / Shut Down Now |
| x asks for a user name and password | Cancel · *Sign In*; User name, Password, Remember for example.com |
| Unlock Saved Sign-ins | Cancel · *Unlock*; the password |
| Create an Administrator Password (first save) | Not Now · Store as Plain Text · *Create Administrator Password…* |
| Store saved sign-ins as plain text? | *Cancel* · Store as Plain Text |
| Create / Change Administrator Password | Cancel · *Create Password* / *Change Password* |
| Remove the Administrator Password? | *Cancel* · Remove Password (red) |
| Add a Sign-in / Edit the Sign-in for x | Cancel · *Save* |
| Delete the sign-in for x? | *Cancel* · Delete (red) |
| Note on “x” | Cancel · *Save* |
| Rename “x” | Cancel · *Rename* (the name before its extension selected) |
| Add Mirror | Cancel · *Add* (one address per line) |
| The clipboard has no links. / “x” has no links. / No links found in what was dropped / The links couldn't be saved. / The extension can't be written to the app's folder / an error ("A file named “x” is already there") | *OK* |
| Linux: Log out and back in once to finish Keep on Top / Keep on Top needs GNOME / Keep on Top didn't turn on | *OK* (Log out where offered) |

## About (`about`) [23] and the crash report (`crash-report`) [24]

About: its own small window: the icon, "Herb's Download Manager", "Version 0.1.N (core 0.1.N)", "A download manager ·
Many connections · Mirrors · Streams", "By dunkelherzmann", the project's address as a link, OK.

Crash report, new: at the first start after a crash, over the main window near its top, once per report: the icon,
**Herb's DM closed by mistake last time**, "What happened is saved in crashes/<time>.txt in the app's data folder. It
stays on this computer and is sent nowhere. Your downloads were kept.", the report's first lines in a scrolling
box (version, system, time, the panic and the stack), then **Show in Finder** (Show in Folder) · **Copy Report** ·
*OK*. Hover texts: Show in Finder: show the report file · Copy Report: put the whole report on the clipboard, to paste
for an agent · OK: close; the report stays in the folder. ☰ Help could later list older reports (not drawn).

## System parts (`system-menus`) [25, 26, 27]

- Mac menu bar: **Herb's DM** ▸ About Herb's Download Manager · Settings… ⌘, · Hide Herb's DM ⌘H · Hide Others ⌥⌘H ·
  Show All · Quit Herb's DM ⌘Q. The Dock icon takes dropped links and files; Services ▸ **Download Links with Herb's
  DM**; clicking the Dock icon brings the window back.
- Linux status area: Show Herb's Download Manager · Quit Herb's DM (a click on the icon shows the window).
- Windows notification area: Show Herb's Download Manager · Exit (a click shows the window).
- **Download finished**: the file's name, **Open** and **Show in Finder** (Show in Folder); a click shows the file.

## Title bars per system (`title-bars`, `titlebar-compare`) [1]

| System | Option A | Option B |
|---|---|---|
| macOS | The system's title bar: three lights at the left, the name centred, 28 pt; the header row under it | One row about 52 pt: the lights, the name, the toolbar ending in ☰ (today's Mac) |
| Linux (GNOME) | The desktop's frame through winit: the name centred, round tiles (minimize, maximize, close) at the right as GNOME's layout sets | The app draws the row: the name at the left, the toolbar, then GNOME's round tiles where its layout puts them; moving and resizing from the edges by hand |
| Windows 11 | The app's small icon and name at the left; minimize, maximize (a square), close at the right | The app's icon and name, the toolbar, then Windows' 46-wide minimize, maximize, close over Windows' own frame (shadow, corners, snapping kept); the snap menu over maximize built by hand |

☰ stays at the right end of the toolbar on every system in both (the spec's left corner on Linux is replaced,
references.md 4).

## Back up and restore (`backup`) [30]: a proposal

Not a current feature: drawn because his rules ask it of every app that keeps data; build only if he says yes.
☰ File ▸ **Back Up Herb's DM…**: what goes in (ticks: the download list with notes and mirrors; settings and the
scheduler; sign-ins, kept encrypted as they are), "Downloaded files aren't in it", Cancel · *Back Up…* (then the
system's save panel, "Herb's DM backup 2026-12-03.hdmbackup"). ☰ File ▸ **Restore from Backup…** (the system's
open panel), then "Restore from “…”?": the list, settings and sign-ins are replaced; what's there now is backed up
first beside it, so Restore can be taken back; running downloads are paused first. *Cancel* · Restore. Hover texts:
Back Up: save the download list, settings and sign-ins to one file you can restore on this or another computer ·
Restore: put back the list, settings and sign-ins from a backup file. Way back: the automatic backup made before a
restore.

## Words per system

| Mac | Linux | Windows |
|---|---|---|
| ⌘ (⌘N, ⌘R…) | Ctrl | Ctrl |
| Quit Herb's DM ⌘Q | Quit Ctrl+Q | Exit |
| Hide Herb's DM ⌘H | (none: Close Window) | Hide Herb's DM Ctrl+H (to the notification area) |
| Show in Finder | Show in Folder | Show in Folder |
| Trash, Move to Trash Too | Trash, Move to Trash Too | Recycle Bin, Move to Recycle Bin Too |
| Delete ⌘⌫ | Delete | Delete |
| Rename… (no key) | Rename… F2 | Rename… F2 |
| Help ⌘? | F1 | F1 |
| Keep on Top ⌃⌘T | Ctrl+Super+T | Ctrl+Alt+T |
| Redo ⇧⌘Z | Ctrl+Shift+Z | Ctrl+Y |
| Your Mac will shut down… | The computer will shut down… | The PC will shut down… |
| Open With ▸ apps | Choose an App… (Flatpak) | apps, then Choose Another App… |

## Ways back for each change to data

| Change | Way back |
|---|---|
| Remove from List | **Undo** in the footer and Edit ▸ Undo ⌘Z [13] (new) |
| Move to Trash Too | the files are in the Trash / Recycle Bin, put back from there; Undo brings the entries back (new) |
| Replace (name in use) | the old file is in the Trash |
| Rename…, Move To… | Rename or Move To again; Edit ▸ Undo (new) |
| Restore from Backup (proposal) | the automatic backup made just before it |
| Note… | Note… again, or Edit ▸ Undo (new) |
| Restart… | none: asked first, Cancel the default (the data is gone, as today) |
| Pause, Resume, queue, Stop All | the opposite button |
| A mirror turned off, Make Main Link, Remove a mirror | turn it on; Make Main Link on the old link; Add Mirror… again |
| Settings | change them back; Use Downloads resets the folder |
| A sign-in deleted | none: asked first, Cancel the default (as today) |
| Forget (server limits) | learned again by the next downloads |

## Command line and MCP: where the window offers each

| `hdm` / MCP | In the window |
|---|---|
| `list` (`--filter`, `--search`) / `list_downloads` | the list, the sidebar's filters, Search |
| `add LINK…` (`--folder`, `--queue`, `--sound-only`) / `add_downloads` | New Download or Add Links: Save to, Add (= `--queue`) or Download, Only the sound |
| `add --quality`, `--sound`, `--subtitles` | Settings ▸ Streamed video sets them for every stream; not per link (gap) |
| `add --from --to` (a section of a stream) | none in the app; the extension's Download Section… (gap) |
| `pause`, `resume` / `pause_downloads`, `resume_downloads` | Pause, Resume |
| `remove [--delete-files]` / `remove_downloads` | Delete…: Remove from List, Move to Trash Too |
| `note` / `set_note` | Note… |
| `export` / `export_links` | File ▸ Export Links… |
| `--json` | Properties (the Info tab) shows a download's fields |

## Coverage: every current control and command → its home in the egui draft

"Same" means the same place and words as today's Mac. Linux (L) and Windows (W) entries are what those hosts show.

| Today (Mac unless marked) | egui draft |
|---|---|
| Window title "Herb's Download Manager" | title bar [1] |
| Toolbar T1 New Download … T8 Settings, separators | header row [2], same order |
| T10 Search, T11 Keep on Top, T9 ☰ | header row's right end: Search, 📌, ☰ (📌 and Search swap) |
| Toolbar in the title bar (unified) | option B keeps it; option A puts it in a row under the title bar: Herbert chooses [1] |
| Sidebar: 5 filters, 7 groups each, counts, resize 190–360, collapse | sidebar [5], same |
| List: 11 columns, sort, hide/show (header menu, View ▸ Columns), widths remembered | list [6], same |
| List: drag a column to another place (AppKit) | **gap**: TableBuilder can't; see open questions |
| Double-click: open a finished file, else its Download window | same |
| Name cell bar; hover texts on Name (link), Status, Location, Note | same [7] |
| Empty "No downloads yet" / "No downloads match" | same, with a hint line [11] |
| Find bar: field, Done, Esc; ⌘F focuses | [9]: a strip over the column titles instead of floating over the rows |
| Footer: selected, active, speed, queue text, notice | same [8], plus Undo [13] |
| Drop on window / on a row (mirrors) / overlay | same [10] (system code) |
| ⌘V in the main window → Add Links | same |
| Watch the clipboard (background) | same (Settings) |
| ☰: File, Edit, Tasks, View, Window, Help, Settings…, About, Hide, Quit — every item and shortcut in `MainMenu.swift` | ☰ [4], same items and keys |
| View ▸ Show/Hide Sidebar (title changes) | same |
| Mac menu bar app menu (About, Settings, Hide, Hide Others, Show All, Quit) | same [25], Mac-only code |
| Context menu (all items in `DownloadListViewController.fillContextMenu`, Open With list, Connections list) | same [12] |
| W: Open With ▸ Choose Another App…; L: Choose an App… | same, per system |
| Delete alert, Pause-can't-resume alert, Restart alert, Note, Rename, Move To (folder picker), Add Mirror sheet | dialogs [21]; Move To and pickers stay the system's own |
| Name in use (§5.6) with Do the same for the rest | dialogs [21] |
| Clipboard has no links / file has no links / export failed / error alerts; W/L: No links found in what was dropped | dialogs, OK |
| Import Links (open panel), Export Links (save panel) | system pickers |
| New Download: A1–A7, Choose…, Cancel/Add/Download, Esc/Return, starting early | New Download [14, 29] |
| Add Links: Filter, Check All, Uncheck All, sortable table, row states, Treat as mirrors, Only the sound, Save to, summary, buttons, drop-to-add, beeps | Add Links [15] |
| Batch Download: help, pattern, preview, Cancel, Continue… | Batch [16] |
| Download window: segments bar, numbers, Pause/Resume, Close, 4 tabs and every control in them, sources' right-click menu, ⌘C | Download window [17, 18] |
| Properties ⌘I (Info tab), Show Download Window ⌘O | same |
| Settings: S1–S16, Q1–Q4, Forget, Manage…, Show Extension Folder and its help | Settings [19], grouped |
| L: Settings in groups; sign-ins as a Settings group | groups kept; sign-ins in the Mac's window [20] |
| Sign-ins window and every alert in `SignIns.swift` | Sign-ins [20], dialogs |
| Queue done countdown (Quit/Sleep/Shut Down Now) | dialogs [22] |
| Quit with downloads running | dialogs [21] |
| About panel | About window [23] |
| Keep on Top over every window, remembered; L: GNOME extension and its messages | [3], system code on GNOME; messages in dialogs |
| Finished notification with Open, Show in Finder | [27], system code |
| Dock: drop links/files, reopen; Services "Download Links with Herb's DM"; opening .txt/.html with the app | [25], Mac-only code |
| L: status-area icon (Show, Quit); W: notification-area icon (Show, Exit), Hide Ctrl+H | [26], system code |
| Opened in the background by the extension (`--background`, minimized) | same, no picture |
| One copy at a time; opening again shows the window | same, system code |
| Crash report at the next start (planned) | crash report [24], new |

## Gaps and open points

- **Column order by dragging** (AppKit lets you drag a column title today): `TableBuilder` can't. Options: a
  custom header that reorders (our own code), or View ▸ Columns ▸ Move Left / Move Right. See the reply's questions.
- **Stream options per link** (`hdm add --quality --sound --subtitles --from --to`): no place in the window today
  either, only Settings' defaults and the extension. Not dropped by this move; a gap `design.md` asks to name.
- **Type-to-select** in the list (AppKit selects the row whose name you start typing): egui has none; to build.
- **Backup and restore** of the app's data (his rule for every app): nothing today; drawn as a proposal [30].
