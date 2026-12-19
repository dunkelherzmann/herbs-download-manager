# The misterdownloadmanager features of 2026-12-07: rough mockups (desktop and extension)

These are rough mockups, like the rest of `design/desktop/`. They show arrangement and proportions only, in the same
greys and helpers (`mockups.py` imports `../mockups.py` and `../pelican-features/mockups.py`). They draw what
`spec-proposal.md` here says, built on the approved Settings pages of `../pelican-features/`. The ideas come from the
apps named below. We took only the ideas: no code, icons, text or look.
`sh design/desktop/mdm-features/render.sh` draws the SVGs and renders `NAME.png` and `NAME-dark.png` (headless Edge,
twice the size). Orange **P** numbers are the rows below; plain numbers are rows of `../references.md`. The pictures
show the Mac. Linux and Windows differ only in the title bar and their own words (`../layout.md`; below).

Round 1 (take-over rules, the extension's Downloads, secure DNS), round 2 (torrents, unpacking archives) and round 3
(the Designer's fixes):

| Picture | What it shows |
|---|---|
| `settings-browser` | Settings ▸ Browser: the Take over downloads group (From sites with its list, File types with its list, From browsers), then the extension folder as today; + of File types with its hover text |
| `settings-browser-states` | Only these types with no types yet ("No file types yet: no download is taken over") and File types' hover text; + pressed with "zip rar 7z" typed in one row; Return, each type its own row; "The extension hasn't run in any browser yet." |
| `extension-button` | The extension's toolbar button with "!" when a rule leaves a download to the browser, with each rule's hover text; rows 1 and 2 in Chrome's toolbar (profile, ⋮ at the end), row 3 in Firefox's (extensions button, ☰ at the end) |
| `popup-downloads` | The extension's list with This Page · Downloads, Downloads shown: running, waiting, finished and failed rows, the bottom bar, Show in Finder's hover text; the button's badge counting running downloads |
| `popup-downloads-states` | Downloads empty ("No downloads yet"); the app not running ("Herb's Download Manager isn't running." with Open Herb's DM) |
| `settings-connections` | Settings ▸ Connections with the Secure DNS row and its hover text |
| `settings-connections-dns` | Secure DNS's menu (Off, Cloudflare, Google, Quad9, Custom…) with Off's hover text; Custom… with an address that can't be reached |
| `torrent-add` | New Download for a torrent: the link, the torrent's name and size, the file tree with checkboxes, "12 of 14 files · 3.8 GB", Save to, Cancel · Add · **Download**; Add's hover text |
| `torrent-add-magnet` | A full magnet link with its trackers, wrapping inside the Link box (never cut with "…"), while "Getting the torrent's details from peers…", and "No peer sent the torrent's details: try again later" with Cancel |
| `torrent-info`, `torrent-files`, `torrent-peers`, `torrent-trackers`, `torrent-options` | A torrent's download window, one tab each: Info (hash with Copy, pieces, shared and ratio), Files (the tree, each file's progress, ticked or skipped), Peers ("Peers that take only encrypted connections are left out" under it), Trackers (a failing one "Not reached"), Options (Speed limit only: no Checksum) |
| `main-torrent` | The main list: a torrent (folder icon) downloading, "Unpacking 45%", "Waiting for parts 3 and 4", "Finished · unpacked into Photos", "Sharing · ↑ 180 KB/s"; the sharing row's context menu open on Stop Sharing, with its hover text. No buttons in the Status column |
| `settings-torrents`, `settings-torrents-menu` | The seventh Settings page, Torrents: After a torrent finishes (S25) and Upload speed limit (S26); its menu open |
| `settings-downloads-unpack`, `settings-downloads-unpack-states` | Settings ▸ Downloads with Unpack archives when they finish (S27) and Then the archive (S28); the menu; S27 off with S28 dimmed |
| `archive-password`, `archive-password-wrong` | "Photos.zip needs a password" near the top of the main window with Skip · **Unpack**; a wrong password, "Wrong password: 2 tries left". The list behind has the same columns as `main-torrent` |

## The parts, where each comes from, and their hover texts

The pictures show some of the hover texts; the others are proposed here, so every control has one.
Findings (`fnd_…`) are in `.investigation/design-refs.cany` (untracked), with the notes they cite in
`.investigation/design-refs/`.

| P | Part | Hover text | Where the idea comes from |
|---|---|---|---|
| P1 | **From sites** (S17, S18) under the new heading **Take over downloads**: the popup and the sites list with + and − | as approved (`../pelican-features`, P5) | Approved 2026-12-07 (`../pelican-features`). IDM keeps its list of sites it doesn't take downloads from on its File Types tab (fnd_1) |
| P2 | **File types** (S21, S22): All types except these / Only these types, then a list of extensions with + and −, "Typed without the dot; several at once: zip rar 7z" under it. A row typed with several becomes one row each. Empty with Only these types: "No file types yet: no download is taken over" | Popup: "File types: All types except these sends every type but the listed ones to Herb's DM; Only these types, the listed ones only". +: "Add file types: pdf, or several at once: zip rar 7z". −: "Remove the selected file type. Dimmed: select a file type first" | IDM's Options ▸ File Types: the extensions it takes over, typed with spaces between (fnd_1). Aria2 Explorer filters capture by file extension as well as by site (fnd_4). The popup and list are drawn the same way as the sites list above them |
| P3 | **From browsers** (S23): a checkbox per browser the extension has answered from, then "Unticked, that browser keeps its downloads. This is each browser's Take over downloads switch in the extension too." None yet: "The extension hasn't run in any browser yet." | Each checkbox: "Chrome: take over Chrome's downloads; the same as the Take over downloads switch in Chrome's extension" | IDM's General tab lists the browsers it takes downloads from, each with a checkbox (fnd_1; the wording on third-party pages only) |
| P4 | The extension's button shows **"!"** for 15 seconds when a rule leaves a download to the browser | "Left to the browser: .pdf files aren't taken over", "Left to the browser: example.com is on Herb's DM's list", "Left to the browser: Herb's DM doesn't take over Firefox's downloads" | Today's "!" with its reason (spec §13) |
| P5 | **This Page · Downloads**: a segmented row under the list's title line; the last one shown is remembered | This Page: "This Page: what this tab played and the files found on it". Downloads: "Downloads: Herb's DM's downloads, to pause, resume and open" | Aria2 Explorer's popup shows the download manager's tasks (fnd_4). I asked for the list "laid out as Video DownloadHelper's" (spec §13): one card per item, a tool bar at the bottom |
| P6 | **A download's card**: the type's icon, the name, a thin bar, "12.4 of 38.0 MB · 2.1 MB/s · 0:17 left" (finished: "2.4 MB · Today at 09:14"; failed: the reason in red); its buttons at the right, **Pause** or **Resume**, and for a finished file **Open** and **Show in Finder**. Running first, then waiting, then the 20 that ended last | as the main window: "Pause: stop downloading, keeping what's downloaded", "Resume: go on downloading", "Open: open the file", "Show in Finder: show the file in its folder" (Show in Folder on Linux and Windows) | The app's own list (`../layout.md`), in short. Aria2 Explorer's active, waiting and completed tasks (fnd_4) |
| P7 | **The bottom bar**: Stop Queue (Start Queue when stopped) and Stop All at the left; **Open Herb's DM** at the right. Dimmed while the app isn't running | Start Queue: "Start Queue: download waiting items one after another". Stop All: "Stop All: pause every download". Open Herb's DM: "Open Herb's DM: bring its window forward" | The extension's tool bar today, and the main window's toolbar |
| P8 | **Empty**: "No downloads yet". **App not running**: "Herb's Download Manager isn't running." with **Open Herb's DM** | Open Herb's DM: "Open Herb's DM: open the app, then show its downloads here" | The list's "isn't running" with Open and Download (spec §13) |
| P9 | The toolbar button's **badge** counts running downloads ("2") in the app's blue; "off" stays as today | none (the button's own hover text, as today) | Aria2 Explorer shows the speed in its badge (fnd_4); a count is shorter and stays readable |
| P10 | **Secure DNS** (S24): a popup, Off by default: Off · Cloudflare (1.1.1.1) · Google (8.8.8.8) · Quad9 (9.9.9.9) · Custom… | Row: "Not used for downloads that go through a proxy: the proxy looks up their names". Off: "Off: names are looked up by the system, as other apps do. The others ask that provider over HTTPS, so the network can't see or change the names you download from" | Chrome's Use secure DNS: named providers and a custom address in one menu; a custom provider never falls back (fnd_2). Firefox's Off, "Use your default DNS resolver" (fnd_3) |
| P11 | **Custom…**: an address field under the popup, checked with one lookup; when it fails, red under it: "Couldn't reach dns.example.com: it stays Off" | Field: "The provider's DNS over HTTPS address, starting with https://" | Chrome's custom provider field with its errors under it (fnd_2) |
| P12 | **New Download for a torrent**: the link; "Torrent:" with the name and "4.6 GB · 14 files"; the file tree (▸/▾, a checkbox, a folder's size, a folder partly ticked shows −; 9 lines, then it scrolls); "12 of 14 files · 3.8 GB"; Save to "~/Downloads/Blender Open Movies" with "A folder named after the torrent, in the folder downloads are saved to"; Cancel · Add · **Download** | Add: "Add: put it in the queue without starting it". Download: "Download: start it now (Return)". A folder's checkbox: "Tick or untick every file in Charge" | qBittorrent's add dialog: size, the tree with checkboxes, a subfolder named after the torrent (fnd_7); our own New Download's buttons (`../layout.md`) |
| P13 | **A magnet link**: the tree's place shows a spinner and "Getting the torrent's details from peers…" over "Up to a minute"; Add and Download dimmed. After 60 seconds: "No peer sent the torrent's details: try again later" with only Cancel | Add dimmed: "Add: dimmed until the torrent's details arrive" | qBittorrent's "Retrieving metadata..." (fnd_7) |
| P14 | **Info** for a torrent: Link, Folder, Size ("3.8 GB chosen of 4.6 GB (12 of 14 files)"), Hash with **Copy**, Pieces ("1,204 of 3,120"), Shared ("Shared 1.2 GB · ratio 0.31") | Copy: "Copy: copy the torrent's hash" | qBittorrent's details: pieces, share ratio, info hash (fnd_7) |
| P15 | **Files**: the same tree with each file's bar and percentage; an unticked file reads "Skipped"; ticking or unticking works while it runs | A file's checkbox: "Tick to download charge-4k.mp4 too; untick a file to stop downloading it" | The add dialog's tree (qBittorrent, fnd_7), kept while it runs |
| P16 | **Peers**: Address, Client, ↓ Speed, ↑ Speed, Has; "Peers that take only encrypted connections are left out" under the list | Has: "How much of the torrent this peer has" | qBittorrent's peer list (fnd_7) |
| P17 | **Trackers**: Address, Status, Peers, Next Announce; DHT and Peer exchange listed as sources too; a failing tracker last, its Status just "Not reached" in red | "Not reached: the tracker didn't answer in 15 seconds; asked again in 2 min" | qBittorrent's trackers list, Transmission's Trackers page (fnd_7) |
| P18 | **A torrent's row**: the folder icon (a torrent of several files), Status "Downloading 38%", Speed the download speed, Connections "14 peers" (its approved width); "(3 sending)" is in the Status hover text and the window's header | Status: "Downloading 38%: ↓ 2.1 MB/s · ↑ 180 KB/s · 14 peers (3 sending)" | Our own list (`../layout.md`); the spec's one-line text goes to the Status hover text and the window's header (see "What didn't fit") |
| P19 | **Sharing**: Status "Sharing · ↑ 180 KB/s"; **Stop Sharing** is in the row's context menu, after Note… (it replaces nothing: the menu shows it only on a sharing row) | "Stop Sharing: stop sending this file to others; it reads Finished · shared 0.4×" | The row's context menu as approved (`../references.md` 12) |
| P20 | **Unpacking**: "Unpacking 45%" with the bar, "Waiting for parts 3 and 4", "Finished · unpacked into Photos". Show in Finder stays in the row's context menu, as for any finished file | Status: "Finished · unpacked into Photos: Show in Finder (context menu) shows the folder" | Ours: the row carries the step, as Downloading and Checking do |
| P21 | **Torrents**, a seventh Settings page: After a torrent finishes (Stop at once · Share until ratio 1.0 · Share until stopped), Upload speed limit (Limit to, KB/s or MB/s), "Torrents' downloading follows Connections ▸ Speed limit." | After a torrent finishes: "Share until ratio 1.0 goes on sending to others until it has shared as much as it took, then stops". Share until stopped: "a finished torrent goes on sending to others until you press Stop Sharing or quit". Upload speed limit: "The most torrents send to others, all together" | qBittorrent's Share Ratio and Upload Limit (fnd_7) |
| P22 | **Archives** on Settings ▸ Downloads: Unpack archives when they finish (off), Then the archive: Stays / Goes to the Trash (dimmed while unpacking is off) | Unpack: "Unpacks a finished .zip, .7z, .rar, .tar, .tar.gz, .tar.bz2, .tar.xz or .tar.zst into a folder beside it with its name. Any archive can also be unpacked from its menu". Goes to the Trash: "once unpacked, the archive is moved to the Trash, so it can be put back. A failed unpack always keeps it". Dimmed: "…Dimmed: turn on Unpack archives when they finish first" | The spec (§20); the setting sits with the other rows about finished files |
| P23 | **Password**: an alert near the top of the main window: "Photos.zip needs a password", "Type it to unpack the archive. Skip leaves it packed.", a password field, Skip · **Unpack**; wrong: the field in red and "Wrong password: 2 tries left" | Skip: "Skip: leave Photos.zip packed; Unpack from its menu tries again (Esc)". Unpack: "Unpack: try this password (Return)" | Our alert rules (`../layout.md`, Alerts); The Unarchiver and 7-Zip weren't opened this session (see below) |
| P24 | **Options** for a torrent: Speed limit only (Limit to, MB/s), then "No checksum to set: every piece is checked against the torrent's hash as it arrives" | Speed limit: "the most this torrent downloads at; Settings ▸ Connections' limit still holds for all downloads together" | The approved Options tab without Checksum (spec); BitTorrent itself checks every piece against the torrent's piece hashes (BEP 3) |

## Words, and where they come from

Take over downloads (the extension, spec §13) · From sites, File types (IDM's File Types tab, fnd_1) · From browsers
(IDM's browser list, fnd_1) · Secure DNS (Chrome's "Use secure DNS", fnd_2; Firefox says "DNS over HTTPS", fnd_3) ·
Off (Chrome and Firefox) · Cloudflare (1.1.1.1), Quad9 (9.9.9.9) (Chrome's provider names, fnd_2) · Google (8.8.8.8)
(the spec; Chrome writes "Google (Public DNS)") · Custom… (Chrome's custom provider, Firefox's Custom) · Files, Peers,
Trackers, Pieces, ratio, hash (qBittorrent and Transmission, fnd_7) · Not reached (ours, the spec's word) · Sharing (the spec; torrent apps say "Seeding",
which is jargon) · Unpack (the spec; The Unarchiver says "Unarchive", 7-Zip "Extract").

## Words per system

Show in Finder is Show in Folder, Return is Enter, and the Trash is the Recycle Bin on Windows ("Goes to the Recycle
Bin"), as in `../layout.md`. The extension's list shows "Show in Folder" outside the Mac.

## What didn't fit the pictures, and what's ours

- **The columns.** Every column keeps its approved width (`../mockups.py` COLS) except Status, which grows from 132
  to 196 for "Finished · unpacked into Photos". The window grows with it (1265 wide instead of 1200), as design.md's
  rule on rows that need room says; no text is cut.
- **The torrent row's line.** The spec gives a torrent row one line, "↓ 2.1 MB/s · ↑ 180 KB/s · 14 peers (3 sending)".
  The desktop list has columns, so the download speed goes in Speed and "14 peers" in Connections; the whole line,
  with "(3 sending)", is the Status hover text and the download window's header.
- **Stop Sharing and Show in Finder** are in the row's context menu, not on the row (round 3).
- **Links** wrap inside their box, a line at a time, and the box grows; nothing is cut with "…".
- **Custom… failing.** The spec says it "stays Off". The popup is drawn reading Custom… with the field in red and the
  message under it, so what was typed can be fixed. Once the window closes, the setting is Off.
- **A waiting download in the extension's list** gets Pause (the spec names only Pause or Resume).
- **Settings ▸ Torrents with its menu open** leaves out the Upload speed limit's help line: the open menu covers it.
- **The section order of the extension's Downloads** (running, waiting, ended) has no headings: the bars and lines
  already tell them apart.
- **Ours, where no app surveyed does it:** the browsers' checkboxes that are also each browser's own switch; the
  unpack steps on the row.

## What wasn't looked at

Free Download Manager's add-on page didn't load and its desktop wasn't run. Motrix has no list of downloads in a
browser add-on. LibreTorrent, The Unarchiver and 7-Zip weren't opened in this session. Their ideas aren't cited above.
