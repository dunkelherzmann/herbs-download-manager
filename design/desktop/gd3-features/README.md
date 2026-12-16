# The Ghost-Downloader-3 features of 2026-12-07, and the desktop's Language settings: rough mockups

**Approved by the Overlord on 2026-12-10, with two decisions shown to dunkelherzmann, his to change before the code pieces start:** (1) Language as a group on Settings ▸ General instead of the plan's own page "Settings ▸ Language"; (2) "Move finished files into their category's folder" on by default (Android: Auto-categorize on). <!-- humanize: ok -->

These are rough mockups, like the rest of `design/desktop/`. They show arrangement and proportions only, in the same
greys and helpers (`mockups.py` imports `../mockups.py`, `../pelican-features/mockups.py` and
`../mdm-features/mockups.py`). They draw what `spec-proposal.md` here says, built on the approved Settings pages of
`../pelican-features/` and the main list of `../mdm-features/` (`main-torrent`). Ghost-Downloader-3 is GPL-3.0, so we
take its ideas only (the six dunkelherzmann approved), never its code or its look. The other apps named below gave ideas too.
`sh design/desktop/gd3-features/render.sh` draws the SVGs and renders `NAME.png` and `NAME-dark.png` (headless Edge,
twice the size). Orange **P** numbers are the rows below; plain numbers are rows of `../references.md`. The pictures
show the Mac. Linux and Windows differ only in the title bar and their own words (`../layout.md`; below).

| Picture | What it shows |
|---|---|
| `settings-general-language` | Settings ▸ General with the Download speed row (Dock:) and the Language rows: the popup at Follow the System (English), Remove dimmed, the line under it, how to translate, Export English Language File… and Import Language File…; Export's hover text. The page row has eight pages, Categories third |
| `settings-general-language-states` | The Language menu open (Follow the System (English) ticked, English, Español, Deutsch marked Imported) with Follow the System's hover text; Deutsch chosen ("Imported · 312 of 340 texts translated, the rest in English") with Remove's hover text; Remove pressed: "Remove Deutsch?" | <!-- humanize: ok -->
| `language-import` | The import's two results near the top of Settings: a file that isn't JSON ("wasn't imported", the line and column, OK); "Deutsch imported" with the texts whose placeholders (such as {name}) differ from English's in a box that scrolls, the one skipped, OK |
| `speed-systems` | Where the speed shows without the window, with no hover needed: the Mac's Dock icon with "↓ 2.1 MB/s" across its lower edge; GNOME's top bar with the symbolic (monochrome) status icon and "2.1 MB/s" as its label; KDE's panel and Windows' notification area with the icon drawn as the number alone, "2.1", in a 4×7 pixel font made for 16 px, shown at 4× and at 1× at 16, 20 and 24 px. Each with its Settings row |
| `speed-settings-systems` | Settings ▸ General on the Mac, Linux and Windows: the row's label (Dock, Status area, Notification area) and each one's hover text |
| `main-categories` | The main list (as `main-torrent`) with the sidebar's categories under All, in dunkelherzmann's order: Music, Videos, Pictures, Documents, Programs, Archives, then his own (Courses, tag icon), Other last. Courses right-clicked: Show in Finder, Edit Category…, New Category…, with Edit Category's hover text |
| `settings-categories` | Settings ▸ Categories: Move finished files into their category's folder (on), the list in the sidebar's order with + and −, Courses chosen (Name, Folder with Choose…, File types empty, Websites), the order line; the Websites hover text |
| `settings-categories-states` | + pressed (Podcasts named in place after Courses, before Other; its folder already named after it); a file type already in Music, in red; Move finished files off (only Folder dimmed: categories still group the list) |
| `zip-pick` | New Download for a zip on a server that sends ranges: Zip with its size and count, Filter by name, the tree with checkboxes, "4 of 1,204 files · 100 MB to download", Save to, Cancel · Add · **Download** with its hover text |
| `zip-states` | Reading the zip's list (spinner; Add and Download stay live and take the whole zip, Download's hover text says so); a server that sends only whole files: New Download as today, Connections dimmed at 1, the line saying the whole zip is downloaded |
| `download-proxy` | The Download window's Options tab with Proxy: Custom and its address, the line about changing it while it runs; the address field's hover text |
| `download-proxy-states` | The Proxy menu (System proxy, No proxy, Custom) with No proxy's hover text; an address that isn't one, in red; changed while it runs: "Reconnecting through 127.0.0.1:1080…" in the header |
| `download-connections-auto` | The Connections tab with "6 of 32 connections in use: a 7th made it no faster" (auto speed-up's only line) and +'s hover text |
| `settings-connections-aria2` | Settings ▸ Connections with the aria2 compatibility group: the switch, Port, Address and Secret token in fields of one width so both Copy buttons line up, New Token, the local-only line; New Token's hover text |
| `settings-connections-aria2-states` | Off (as it starts) with the rows dimmed and the switch's hover text; a port taken by another app; New Token's question |

## The parts, where each comes from, and their hover texts

The pictures show some of the hover texts. The others are given here, so every control has one. Sources were read on
2026-12-10.

| P | Part | Hover text | Where the idea comes from |
|---|---|---|---|
| P1 | **Language** on Settings ▸ General, a popup: Follow the System (English), English, Español, then imported ones by their own name, "Imported" at the menu's right. The line under it says what the choice gives. **A departure from the plan** (enhancements.md 2026-12-03 says "Settings ▸ Language"), approved by the Overlord and shown to dunkelherzmann, his to change | Popup: "Language: the words of every window; the whole app changes at once". Follow the System: "Follow the System: the system's language when Herb's DM has it, else English. The whole app changes at once" | dunkelherzmann's plan of 2026-12-03 named Settings ▸ Language with these items. Drawn as **a group on General instead of a page**: qBittorrent puts its Language combo box at the top of its first Options page (`optionsdialog.ui`, "Language:"), and Firefox's Language group is under its General settings, both as a popup. Settings already has seven pages and gains Categories, and General is where the pelican pages put what applies to the whole app. Android gave Language its own page because a phone shows one list per screen, not a popup |
| P2 | **Remove** beside the popup, live only for an imported language; dimmed for built-in ones | Dimmed: "Remove: only an imported language can be removed; English and Español are built in". Live: "Remove Deutsch: stop offering it; Herb's DM goes back to Follow the System. Its file can be imported again any time" | Android's built page (`languages.remove.*` in `core/languages/en.json`) |
| P3 | **Export English Language File…** and **Import Language File…**, after two lines on how to translate ("…keeping each key and every placeholder such as {name} as written…") | Export: "Export English Language File: save every text Herb's DM shows, in English, as “Herb's DM - English.json”, to translate 1:1". Import: "Import Language File: add a translated file; what it can't use is named after the import" <!-- humanize: ok --> | dunkelherzmann's words: "export the english language file and change 1:1 the text entries … then import that language file into the app". The how-to is Android's `languages.howTo`, with "{…} place" put in plain words (it changes there too) |
| P4 | **The import's result**, an alert near the top of Settings: refused ("“Herb's DM - Deutsch.json” wasn't imported" with the core's reason) or accepted ("Deutsch imported", the count, the keys left out "since their placeholders (such as {name}) differ from English's" in a box that scrolls, the keys skipped, "Fix them in the file and import it again…"), OK only | OK: "OK (Return)" | The core's messages as built (`language.error.*`, `language.imported.*`, its "{…} places" put in plain words); our alert rules (`../layout.md`, Alerts; ../references.md 21). The box follows design.md rule 14: the keys can be many | <!-- humanize: ok -->
| P5 | **Remove's question**: "Remove Deutsch?", Cancel · **Remove** | Remove: "Remove: stop offering Deutsch (Return)" | Android's `languages.remove.title` and `.body`, as built |
| P6 | **Show the download speed** (on) on General. The label is the system's place: Dock (Mac), Status area (Linux), Notification area (Windows) | Mac: "Show the download speed: while anything downloads, the Dock icon shows the total speed, as ↓ 2.1 MB/s". Linux: "…the total speed shows beside the status icon as 2.1 MB/s (GNOME), or as the icon itself, in MB/s (other desktops)". Windows: "…the notification area icon shows the total speed in MB/s, as 2.1" | qBittorrent's "Show speed in Dock" checkbox (`optionsdialog.ui`, macOS); Transmission's "Badge Dock icon with: Total download rate" (`macosx/Base.lproj/PrefsWindow.xib`). dunkelherzmann: "It can be turned off in Settings" |
| P7 | **The speed itself, seen without hovering**: a dark label across the Dock icon's lower edge (Mac); on GNOME the symbolic status icon with "2.1 MB/s" as its label (the top bar's icons are monochrome); on KDE Plasma and Windows the icon drawn as the number alone, "2.1" in MB/s (one decimal under 10, whole from 10, up to 999), white in a 4×7 pixel font on the app icon's blue, in place of the app's picture while anything downloads. Its hover text: "Herb's Download Manager · ↓ 2.1 MB/s · 2 downloading" | the hover text, as left | Transmission and qBittorrent draw the rates on the Dock icon (qBittorrent's `macosdockbadge`, Transmission's badge of rates). Network-speed meters for Windows draw the number into their tray icon, and qBittorrent's tray hover text gives "DL speed: …" (`mainwindow.cpp`). **The icon, not the taskbar button**: the button is gone while the window is closed, and the notification area icon is where the app lives then, as the Dock is on the Mac. KDE shows no label beside a status icon, so it draws the Windows icon; GNOME shows labels and wants monochrome icons, so it gets the label |
| P8 | **Move finished files into their category's folder** (on by default) on Settings ▸ Categories | "Move finished files into their category's folder: on, a Music file moves to ~/Downloads/Music once it finishes; off, files stay where they were saved" | dunkelherzmann's words: "finished files sort themselves into folders". IDM gives each category "a default download directory" (IDM's help, "How to use Internet Download Manager") |
| P9 | **The categories list** in the sidebar's order, with + and − (− dimmed on a built-in one); "Other: stays in ~/Downloads" at its foot | +: "Add a category: name it, then give it file types, websites or both. Its folder is named after it, in ~/Downloads". − on one's own: "Remove Podcasts: its files stay where they are; new ones go by the other categories". − dimmed: "Remove: dimmed for the six built-in categories; change their folder or file types instead" | IDM's categories ("a name, a default download directory and a list of associated file types", added, edited and deleted from the category's menu). Lists with + and − under them as on the Browser page (`../mdm-features`, P1, P2) |
| P10 | **A category's details**: Name, Folder (Choose…), File types ("Without the dot, with spaces between: mp3 m4a"), Websites ("A download from these sites comes here, whatever its type; example.com covers its subdomains"); the order line under it all | Websites: "Websites: downloads from learn.example.edu or courses.example.org go to Courses, a PDF as much as a video". Folder's Choose…: "Choose: pick the folder Courses' downloads go to". Dimmed while P8 is off: "…Dimmed: turn on Move finished files into their category's folder first" | IDM's category option "Automatically put in this category the files from the following sites only". dunkelherzmann: "a rule by website comes before the type". Types typed with spaces, as IDM and our Browser page take them | <!-- humanize: ok -->
| P11 | **A type in two categories**: the field in red, "mp3 and m4a are in Music too: a file type belongs to one category" | none (the line says it) | Ours: one type, one category, so the order never needs a second rule |
| P12 | **The sidebar's categories** under each filter: Music, Videos, Pictures, Documents, Programs, Archives (dunkelherzmann's order), then his own alphabetically (Courses, tag icon), Other last; counts as today. `.iso` is in Programs | A category: "Courses: downloads from learn.example.edu and courses.example.org, whatever their type, in ~/Courses" | The approved sidebar (../references.md 5; ABDM's categories); IDM's category tree. dunkelherzmann's names and order (Archives and Videos, not Compressed and Video) |
| P13 | **A category's menu**: Show in Finder (its folder), Edit Category…, New Category… | Show in Finder: "Show in Finder: open ~/Courses". Edit Category: "Edit Category: open Settings ▸ Categories with Courses chosen". New Category: "New Category: open Settings ▸ Categories with a new one named in place" | IDM's right-click menu on a category (add, edit, delete) |
| P14 | **New Download for a zip** on a range-capable server: Zip (name, size unpacked, count), Filter by name, the tree with checkboxes and sizes, "4 of 1,204 files · 100 MB to download", Save to (a folder named after the zip), the line on what is saved, Cancel · Add · **Download** | Download: "Download: fetch only the ticked files' parts of the zip, each unpacked as it arrives (Return)". A folder's checkbox: "Tick to download every file in raw (204 files, 308 MB)". Filter: "Filter by name: show only the files whose name holds this text; ticks stay as they are" | Ghost-Downloader-3 (dunkelherzmann's ask). The tree is the approved torrent picker's (`../mdm-features/torrent-add`, P12), and the filter is Add Links' (../references.md 15), since a zip can hold thousands of files |
| P15 | **Reading the list**: a spinner, "Reading the zip's list of files…", "Only the end of the zip is fetched for it"; Add and Download stay live and take the whole zip | Download: "Download: download the whole zip now, without waiting for its list (Return)". Add: "Add: put the whole zip in the queue, without waiting for its list" | The magnet link's wait (`../mdm-features`, P13), with the buttons left live so nobody waits on a slow server |
| P16 | **No ranges**: New Download as today, Connections dimmed at 1, and "This server sends the zip only whole, so its files can't be picked: the whole zip is downloaded." | Connections dimmed: "Connections: dimmed; this server sends a file in one piece only" | dunkelherzmann: "A server without ranges downloads the whole zip, as now" |
| P17 | **Proxy** on the Download window's Options tab: System proxy · No proxy · Custom with an address field; only its format is checked (nothing is tested); the line "Changed while it runs, it reconnects through the new one and goes on from where it was" | Popup: "Proxy: the proxy this download goes through; Settings' default is the system's". Field: "Proxy address: socks5://, socks5h:// or http://, then host:port; a user name and password as user:password@ before the host" | aria2's per-download `all-proxy` option (aria2's manual), changeable on a running download with `aria2.changeOption`. The address format is the one Motrix's proxy field asks for ("[http://][USER:PASSWORD@]HOST[:PORT]", `Advanced.vue`) |
| P18 | **The Proxy menu**: System proxy (ticked), No proxy, a line, Custom | System proxy: "System proxy: the proxy this computer is set to use, or none". No proxy: "No proxy: this download connects straight to its servers, whatever the system is set to" | Firefox's connection settings say "No proxy" and "Use system proxy settings" |
| P19 | **A wrong address**: the field in red, "Not a proxy address: type one like socks5://host:1080 or http://host:8080"; the download keeps its proxy until it's right | none (the line says it) | Our Custom… DNS field (`../mdm-features`, P11) |
| P20 | **Reconnecting**: the header (the core's status) says "Reconnecting through 127.0.0.1:1080…", "Reconnecting without a proxy…" or "Reconnecting through the system's proxy…" with a spinner, then the speed again. A proxy that can't be reached fails that source like any network error (Retries per source) | none | dunkelherzmann: "changing it mid-download reconnects and resumes, as swapping a link does" |
| P21 | **Auto speed-up's one line** on the Connections tab: "6 of 32 connections in use: a 7th made it no faster" (while adding: "…adding while each makes it faster") | +: "Add a connection now; from then on this download keeps the number you set". −: "Close a connection now; from then on this download keeps the number you set" | The approved tab's "4 of 32 connections in use" (../references.md 18). No Settings row: dunkelherzmann's entry keeps "the connection cap already in Settings", and S2's hover text calls it a ceiling |
| P22 | **Accept downloads from apps made for aria2** (off) heading the group **aria2 compatibility** on Settings ▸ Connections | "Accept downloads from apps made for aria2: browser add-ons and tools that send to aria2 can send to Herb's DM instead, at the address below". Dimmed rows: "…Dimmed: turn on Accept downloads from apps made for aria2 first" | Motrix's RPC group (port and secret) sits on its Advanced page with its other network settings (`Advanced.vue`), so ours goes with Connections. aria2 listens on this computer only unless told otherwise (`--rpc-listen-all` is off by default) |
| P23 | **Port** (6800) and **Address** (`http://localhost:6800/jsonrpc`, mono, in a read-only field as wide as the token's) with **Copy** | Port: "Port: where the aria2 address listens on this computer; 6800 is aria2's own". Copy: "Copy: copy the address, to paste into an app made for aria2" | aria2's defaults (port 6800, path /jsonrpc); AriaNg and Aria2 Explorer ask for exactly this address |
| P24 | **Secret token** (shown, mono) with **Copy** and **New Token** | Copy: "Copy: copy the secret token". New Token: "New Token: make a new secret token; apps given this one can't send downloads until they're given the new one" | aria2's `--rpc-secret` ("token:" before each call); Motrix's dice button makes a new random secret |
| P25 | **Port in use**: the field in red, "Port 6800 is in use by another app: type another, such as 6801"; nothing listens until changed | none | Ours (aria2 itself, if running, holds 6800) |
| P26 | **New Token's question**: "Make a new secret token?", **Cancel** (the default) · New Token | Cancel: "Cancel: keep the current token (Esc)" | Our alert rules; Cancel is the default because the new token breaks every app given the old one |
| P27 | **Settings in eight pages**: General · Downloads · Categories · Connections · Queue · Streamed Video · Browser · Torrents; the window 908 wide | Categories: "Categories: which folder each kind of file and each website's downloads go to, and the sidebar's groups" | The approved segmented row (`../pelican-features`, P1), one more page |

## Auto speed-up: no window of its own

It needs no setting and no new control. Connections per download (S2) becomes its ceiling, and S2's hover text says so.
Its one visible trace is the line under the Connections tab's list (P21). The main list's Connections column already
shows how many are open.

## Words, and where they come from

Language, Follow the System (dunkelherzmann's plan; macOS and Firefox say "system") · Export, Import, Remove (dunkelherzmann's plan;
Android as built) · Imported (Android as built) · Show the download speed (qBittorrent's "Show speed in Dock") · Dock,
Status area, Notification area (each system's own name, `../layout.md`) · Categories, Archives, Documents, Music,
Pictures, Programs, Videos, Other (dunkelherzmann's words and order; IDM says Compressed and Video) · Move finished files (his "finished files sort themselves") · File types (IDM's and our Browser
page's) · Websites (IDM's "sites"; ours says Websites where it's a field of its own) · Edit Category…, New Category…
(IDM's add and edit) · Filter by name (Add Links' Filter) · Proxy, System proxy, No proxy, Custom (Firefox's "No
proxy" and "Use system proxy settings"; Custom as on our Secure DNS) · Reconnecting (ours) · aria2 compatibility
(dunkelherzmann's words) · Port, Secret token (aria2's `--rpc-listen-port` and `--rpc-secret`, "secret authorization token";
Motrix says RPC Secret) · Address (ours: aria2 says "RPC URI") · New Token (ours; Motrix uses a dice button with no
word).

## Words per system

Show in Finder is Show in Folder, Return is Enter, and the speed row is Dock (Mac), Status area (Linux) or Notification
area (Windows), as `speed-settings-systems` shows. On Windows the hover text says "notification area icon".

## What didn't fit the pictures, and what's ours

- **"999" fills the 16 px tile** with about a pixel to spare (Designer, scoped recheck at 8fafbc0f): the build piece judges it at real 1x and, if cramped, uses 3-px digits for three-digit values or shows "99+" with the exact figure in the hover text.
- **Language is a group, not a page: a departure from the plan** ("Settings ▸ Language", enhancements.md
  2026-12-03), approved by the Overlord and shown to dunkelherzmann, his to change before the code pieces start. See P1: qBittorrent and Firefox keep it in a popup on their general
  page, and a ninth page would widen Settings past 1,000 points.
- **aria2 sits on Connections, not Browser.** Browser's page is already its tallest (three lists). Adding the group
  there would make the window about 820 points tall, too tall for a 13-inch screen. aria2's address is a network
  setting, as Motrix files it.
- **Windows and KDE draw the speed into the icon; GNOME shows it as a label.** Windows shows no text beside a
  notification area icon and KDE shows no label, so the number goes into the icon itself: the number alone ("2.1",
  in MB/s), in a 4×7 pixel font made for 16 px, since a unit or a second line can't be read at that size. The unit
  and the rest are in the hover text. GNOME's top bar takes monochrome (symbolic) icons and shows a status icon's
  label, so there the symbolic icon carries "2.1 MB/s" beside it, as in round 1.
- **The Dock label is not the red badge.** macOS's red badge means "look at me" (Mail's unread count). A speed
  isn't something to act on, so it gets a dark label, as Transmission draws its rates.
- **Files move when they finish** (dunkelherzmann's words), not while they download, so a file being downloaded is always
  in its Save to folder. A file no category takes (Other) stays there.
- **Categories' Folder is the only row dimmed when Move finished files is off**: types and websites still decide the sidebar's
  groups.
- **A built-in category can't be removed** (− dimmed); its folder and types can change. One of one's own is removed
  without a question, since no file moves.
- **Proxy isn't in New Download**, to keep that window as approved. It is set on Options once added, or by aria2's
  `all-proxy`.
- **Ours, where no app surveyed does it well:** a zip's files picked before downloading (Ghost-Downloader-3 has it;
  no other app surveyed shows it); the Language group's imported counts and the result alert's scrolling list of
  keys left out; the categories' one-type-one-category rule.

## What wasn't looked at

No third-party app was run, and Ghost-Downloader-3's own windows and source weren't opened (GPL-3.0; dunkelherzmann's
summary of its features was the brief). IDM's category dialog was read in its online help, not seen. Free Download
Manager, JDownloader, Motrix's running windows and AriaNg weren't opened. Motrix was read only in its `Advanced.vue`
source. The Craft investigation wasn't written this round, since the brief limited the work to this folder. The
sources are named in the table above instead.

Built (G4): the Proxy menu marks its pick with egui's highlight, not a tick, and its hover texts open under the item, as every other pop-up in the app does (design/reviews.md, R1 #403); P18's tick and side placement were left for that reason.
