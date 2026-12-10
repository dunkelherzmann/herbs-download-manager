# The six features from the Ghost-Downloader-3 comparison, and the desktop's Language settings: proposed specification text

Herbert approved the six on 2026-12-07 ("All six", `enhancements.md`: categories, auto speed-up, files from inside a
zip, proxy per download, speed on the Dock or menu bar, aria2 compatibility). The language file was asked for on
2026-12-03 ("For all apps, add the ability to export the english language file…"). Its core and Android parts are
built; the desktop's Settings rows are drawn here. This is the text each build piece adds to `SPECIFICATION.md`. It
stays out of the spec until the piece that builds it lands, so the spec keeps describing the present. It builds on
`../pelican-features/spec-proposal.md` (Settings in pages) and `../mdm-features/spec-proposal.md` (S21 to S28, §19,
§20). New ids continue from there: S29 on, and §21 to §23 are new sections. Ghost-Downloader-3 is GPL-3.0, so we take
its ideas only and none of its code. The pictures are in this folder (`README.md`). Android's screens for the four
features it shares are drawn separately, from phone apps (design.md).

Where each goes:

| Feature | Part I (shared core, built once) | Part II (desktop) | Part III (Android) |
|---|---|---|---|
| Language settings | §1 Languages (as built) | §9, Settings ▸ General's Language rows (S29) | as built (§9) |
| Categories | §21 | §2.1 sidebar, §9 Settings ▸ Categories (S31, S32) | its own list and settings, drawn apart |
| Auto speed-up | §8 (changed) | §6 Connections tab, one line | the same line on its Connections tab |
| Files from inside a zip | §22 | §5.1 New Download | its add sheet, drawn apart |
| Proxy per download | §9.2 (changed) | §6 Options tab | its Options tab, drawn apart |
| Speed without the window | | §2 (S30) | Not used: the progress notification already shows it |
| aria2 compatibility | §23 | §9 Settings ▸ Connections (S33 to S35) | Not used: no command line, no local server (Part III §12) |

---

## Part II §9 Settings (changed: eight pages, and the new rows)

The window has **eight** pages: General · Downloads · **Categories** · Connections · Queue · Streamed Video · Browser
· Torrents. The window is 908 points wide, so each page name keeps its segment.

- **General** adds two things:
  - **S30 Show the download speed** (on), after Clipboard. The row's label is the system's place: **Dock:** (Mac),
    **Status area:** (Linux), **Notification area:** (Windows). See §2.
  - **S29 Language** last, under Updates: a popup with **Follow the System (English)** (the name in brackets is the
    language it gives now), a line, **English**, **Español**, a line, then each imported language by its own name
    (**Deutsch**, with "Imported" at the menu's right). **Remove** beside it removes the chosen imported language. It
    is dimmed for the built-in ones, with this hover text: "Remove: only an imported language can be removed; English and Español are built
    in". It asks first: "Remove Deutsch?" with "Herb's DM goes back to Follow the System (English). You can import its
    file again any time." and **Cancel** · **Remove** (the default). Under the popup is one line. For Follow the
    System it reads "The system's language when Herb's DM has it, else English". For an imported language it reads
    "Imported · 312 of 340 texts translated, the rest in English". Then come two lines on how to translate, and **Export
    English Language File…** (it saves `Herb's DM - English.json` where the save panel says, always complete for this
    version) and **Import Language File…**. A change applies at once to every window and to the core's texts.
  - The import's result is an alert near the top of Settings. A refused file gets "“NAME” wasn't imported" with the <!-- humanize: ok -->
    reason from the core (`language.error.*`: not JSON, with the line and column, not a list of texts, no
    `language.code`, English, no texts), and only **OK**. An accepted one gets "Deutsch imported" and "312 of 340 texts
    translated; the rest show in English.". The texts it left out follow ("Left out, since their {…} places differ
    from English's:", then the keys in a box that scrolls), then those it skipped ("Skipped, since the app has no such
    text:"), then "Fix them in the file and import it again; until then they show in English." and **OK**. A file
    whose code is already imported replaces it. One with "es" takes Español's place until it is removed (Part I §1).
- **Categories** (new, after Downloads): see §21 of Part I and §2.1 below.
- **Connections** adds the group **aria2 compatibility** after Secure DNS: see §23. S2's hover text becomes
  "Connections per download: the most one download opens. It adds them one at a time while each makes it faster".

## Part II §2 Main window (added: the speed without the window)

While anything downloads and S30 is on, the total download speed shows where the app lives while its window is
closed (§2), as "↓ 2.1 MB/s", updated once a second. When nothing downloads, nothing shows.

- **Mac:** on the Dock icon, a dark label across the icon's lower edge (the Dock tile's own drawing, not the red
  badge, which means "look at me").
- **Linux:** as the status icon's label, beside it in GNOME's top bar (the AppIndicator extension shows a
  StatusNotifierItem's label). Where the desktop shows no label (KDE Plasma), the icon's hover text gives it.
- **Windows:** in the notification area icon's hover text, "Herb's Download Manager · ↓ 2.1 MB/s · 2 downloading".
  Windows shows no text beside a notification area icon, so this is the nearest match.

The three stay 1:1 in what they show (the same text, the same switch), and each sits in its system's own place.

## Part II §2.1 Sidebar filters (changed: the groups are categories)

Under each filter, the groups are now the **categories**: the six built in, **Archives**, **Documents**, **Music**,
**Pictures**, **Programs** and **Videos** (renamed from Compressed and Video), and the user's own, in alphabetical
order, then **Other** last. A category's own icon is a tag. Right-clicking a category offers **Show in Finder** (Show in Folder: its folder,
dimmed while S31 is off), **Edit Category…** (opens Settings ▸ Categories with it chosen) and **New Category…**. A
category's hover text says what it takes: "Courses: downloads from learn.example.edu and courses.example.org,
whatever their type, in ~/Courses". The sentence "The groups are fixed; there are no tags and no user labels." is
removed.

## Part I §21 Categories (new)

- A **category** has a name, a folder, file types (extensions without the dot) and websites (a site covers its
  subdomains, and `www.` is ignored, as §13.1's rule does). The six built in start with the usual extensions and
  folders named after them in S1's folder (`~/Downloads/Music`). They can't be removed, but their folder and types can
  change. One of one's own can be removed, and nothing is asked: the files it saved stay where they are.
- **Which category:** the first category whose websites include the download's site (the page it came from when the
  extension sent it, else the link's), then the category whose types include the name's extension, else Other. A
  file type belongs to one category only. Typing one that's taken turns the field red: "mp3 and m4a are in Music
  too: a file type belongs to one category", and it isn't saved until fixed.
- **S31 Save each download to its category's folder** (off): on, a download is saved straight into its category's
  folder once its name is known, before its first byte. Nothing is moved after it finishes. Off, categories only group
  the sidebar. New Download's Save to shows the category's folder, and a folder chosen there wins. Files already saved
  never move.
- **S32 Categories:** the list itself, kept in `settings.json` (name, folder, types, sites; the built-ins by their
  key, so their names translate).
- Settings ▸ Categories: S31's checkbox with "Off, categories only group the sidebar's list, and downloads go to
  ~/Downloads." under it. Then the list of categories at the left (each one's icon and name, "Other: what none takes"
  at its foot), with + and − under it, as lists are in the Browser page. At its right, the chosen category's **Name**,
  **Folder** (Choose…, dimmed while S31 is off), **File types** and **Websites**, each with its help line. Under them:
  "Order: a category's websites first, then its file types. A download that none takes, or one whose Save to was
  changed in New Download, stays where it was saved. Files already saved stay." + adds "New Category", named in place,
  with its folder named after it in S1's folder.

## Part I §8 Connections and segments (changed: auto speed-up)

A download no longer opens S2's connections at once. It starts with up to 4 and adds one at a time while each added
connection raises its speed by at least 10% over 5 seconds. When one doesn't, it closes that one and stops adding.
It tries again if the speed later drops by a quarter. S2, S3 and each server's own limit (§7.4) are the ceiling. The Download
window's Connections tab says so under the list: "6 of 32 connections in use: a 7th made it no faster" (while it is
still adding: "6 of 32 connections in use: adding while each makes it faster"). Pressing + or − there sets the number
by hand, and auto speed-up stops for that download (+'s hover text: "Add a connection now; from then on this download
keeps the number you set"). It needs no setting.

## Part I §22 Files from inside a zip (new)

- When New Download's link names a `.zip` (by its name or its Content-Type) and the server accepts byte ranges, the
  core reads the zip's end (its central directory, zip64 too) and New Download shows its files in place of Name. It shows
  "Zip: photos-2026.zip · 2.4 GB unpacked · 1,204 files", a **Filter by name** field, and the tree with checkboxes
  (all ticked at first; a folder partly ticked shows −; a closed folder names its count, "raw (204 files)"). Then come
  "4 of 1,204 files · 100 MB to download", Save to (a folder named after the zip, in S1's or the category's folder)
  with "The ticked files, unpacked into a folder named after the zip. With every file ticked, the zip itself is
  saved.", and Cancel · Add · **Download**.
- While it reads: a spinner and "Reading the zip's list of files…" over "Only the end of the zip is fetched for it".
  Add and Download are dimmed.
- Some files ticked: the core fetches only those entries' byte ranges and unpacks each as it arrives, with §20's
  safety and space rules and its password question. The row reads "photos-2026.zip (4 files)", "Unpacking 2 of 4"
  and then "Finished · 4 files in photos-2026". Resuming works per entry.
- A server without ranges, a zip whose list can't be read, or a link that isn't a zip: New Download as today. A server without ranges
  adds the line "This server sends the zip only whole, so its files can't be picked: the whole zip is downloaded."
  with Connections dimmed at 1 (hover text: "Connections: dimmed; this server sends a file in one piece only").

## Part I §9.2 The system's proxy (changed: a download's own proxy)

A download has its own **Proxy** on the Download window's Options tab (and Android's): **System proxy** (the
default, §9.2 as today), **No proxy**, or **Custom** with an address field (`socks5://`, `socks5h://` or `http://`,
then host:port, optionally `user:password@`). The hover text on the field says so. An address that isn't one turns
the field red: "Not a proxy address: type one like socks5://host:1080 or http://host:8080", and the download keeps its
previous proxy. A change while it runs closes its connections and reconnects through the new proxy, going on from
where it was, as swapping a link does. The header reads "Reconnecting through 127.0.0.1:1080…" meanwhile. A
proxy that can't be reached fails that source like any network error (S6's retries). It is kept with the download
and copied to its mirrors. Its line under the field: "Changed while it runs, it reconnects through the new one and goes on from
where it was". Hover texts: "System proxy: the proxy this computer is set to use, or none", "No proxy: this download
connects straight to its servers, whatever the system is set to". It isn't in New Download (to keep that window
short). Set it on Options once the download is added, or from aria2's `all-proxy` (§23).

## Part I §23 aria2 compatibility (new; desktop)

- **S33 Accept downloads from apps made for aria2** (off). **S34 Port** (6800, aria2's own, 1024–65535). **S35
  Secret token** (16 random letters and digits, made when S33 is first turned on).
- On, the app answers aria2's JSON-RPC at `http://localhost:PORT/jsonrpc` (HTTP POST, and WebSocket at the same path).
  It listens on 127.0.0.1 and ::1 only, never the network. Every call must carry `token:SECRET` first, as aria2's
  own `--rpc-secret` does, or it gets aria2's "Unauthorized" error. Calls: `aria2.addUri` (several links of one file
  become mirrors; options `dir`, `out`, `header`, `referer`, `user-agent`, `all-proxy`, `split` as the connection
  count; others are ignored), `aria2.tellStatus`, `tellActive`, `tellWaiting`, `tellStopped`, `pause`, `unpause`,
  `remove`, `getGlobalStat`, `getVersion`, `system.multicall` and `system.listMethods`. A download sent this way shows
  in the list like any other, and with S9 its notification too.
- Settings ▸ Connections, group **aria2 compatibility**: S33's checkbox, **Port**, **Address** (the URL, mono) with
  **Copy**, and **Secret token** (shown, mono) with **Copy** and **New Token**. Then "Only apps on this computer can
  reach it, and only with this token. What they send shows in the list like any other download." While S33 is off,
  the rows below it are dimmed. A port in use turns the field red with "Port 6800 is in use by another app: type
  another, such as 6801" and nothing listens until it's changed. **New Token** asks "Make a new secret token?" with
  "Apps using the current token can't send downloads until they're given the new one." and **Cancel** (the default) ·
  New Token.
- `hdm` gets no new command: the aria2 address is the interface for tools.

## Words per system

Show in Finder is Show in Folder on Linux and Windows, Return is Enter, and the speed row's label is Dock, Status area
or Notification area (above). The rest is the same on all three.
