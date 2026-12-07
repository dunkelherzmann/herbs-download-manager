# Six features from the misterdownloadmanager study: proposed specification text

Herbert approved these on 2026-12-07 (`enhancements.d/mdm-features.md`). This is the text each build piece adds to
`SPECIFICATION.md`. It stays out of the spec until the piece that builds it lands, so the spec keeps describing the
present. It builds on the five features of the same day (`../pelican-features/spec-proposal.md`): Settings in pages, and
Settings ▸ Browser's sites list (S17, S18), which the takeover rules below join as one feature. New ids continue
after those (S21 on; §19 and §20 are new sections). The wording follows `docs/terms.md` and the apps named in the spec's
appendix. The pictures are in this folder and in `../../android/mdm-features/` (each folder's `README.md`).

Where each goes:

| Feature | Part I (shared core, built once) | Part II (desktop) | Part III (Android) |
|---|---|---|---|
| Rules for which downloads to take over | | §13.1, joined with the sites list | Not used: the in-app browser's downloads always open New Download |
| A pop-up of downloads on the toolbar | | §13.2 | Not used: Downloads is a tab of the same app |
| Torrents | §19 | its windows, and a seventh Settings page, Torrents | its sheet and tabs, and magnet links handed over |
| Unpacking archives | §20 | Settings ▸ Downloads row | Settings ▸ Files row |
| PAC and secure DNS | §9.3 secure DNS | PAC: already there (§9.2), nothing new | §9.2 follows the phone's proxy, PAC included; Settings ▸ Network row |
| Links other apps hand over | | | §5.1 |
| An exact-time scheduler | | | §11.1 |

What already exists and isn't specified again: on the Mac, Linux and Windows every request already follows the system's
proxy, including automatic setup scripts (PAC) and automatic discovery (§9.2, `--pac URL` in a test copy). So for the
desktop the PAC half of that feature is done, and only secure DNS is new. Android has neither yet.

---

## Part II §13.1 Which downloads are taken over (changed: the sites list gains file types and browsers)

Settings ▸ Browser gets one group, **Take over downloads** (`settings-browser-rules`). It holds three rules, and a
download is taken over only when all three let it through:

| Id | Setting | Default |
|---|---|---|
| S17 | From sites | All sites except these |
| S18 | The sites | none |
| S21 | File types | All types except these |
| S22 | The file types | none |
| S23 | From browsers | each browser the extension runs in, ticked |

- **Sites (S17, S18)** as the five features' proposal says (in `../pelican-features/spec-proposal.md`).
- **File types (S21, S22)** work the same way: **All types except these** or **Only these types**, then a list of file
  extensions with + and −, typed without the dot (`pdf`, `zip`); a row may hold several, separated by spaces or commas,
  and each becomes its own row. Case doesn't matter. A download's type is the extension of the name the browser gives
  it; with no extension, its MIME type's usual one (`application/pdf` is `pdf`). A name with neither always counts as
  passing this rule. Empty, with All types except these, every type is taken over, as today. Empty, with Only these
  types, none is, and the list says "No file types yet: no download is taken over".
  The hover text of + is "Add file types: pdf, or several at once: zip rar 7z".
- **Browsers (S23)**: the browsers in which the extension has answered the app (from their first `ping`), each with a
  checkbox, named as the extension names its browser (Chrome, Edge, Brave, Vivaldi, Firefox). Unticked, that browser
  keeps its downloads. This is the same setting as the extension's **Take over downloads** switch in that browser
  (§13). Either one changes it, and the other shows the change the next time it is shown. This replaces §13's "changed
  only by its switch … kept in the browser's storage": the app's value wins when the list opens. The setting lives in the app
  (`settings.json`), and the extension asks for it when its list opens. A browser in which the extension hasn't answered
  in 30 days is dropped from the list. With none yet: "The extension hasn't run in any browser yet."
- The app decides when the extension asks it to take a download (`add` with `takeover`, §13), which now also carries
  the browser's name and the MIME type. Refused by a rule, the browser keeps the download, and the extension's button
  shows "!" for 15 seconds, its hover text naming the rule: "Left to the browser: example.com is on Herb's DM's list",
  "Left to the browser: .pdf files aren't taken over", "Left to the browser: Herb's DM doesn't take over Firefox's
  downloads".
- Only Take over downloads follows these rules. Download Now and Add to Queue from the right-click menu, the extension's
  list and the page's own button are always asked for by the user, and always go to the app.
- Kept in `settings.json` under `takeover`: `mode`, `sites`, `types_mode`, `types`, and `browsers` (name → on, last
  seen).

## Part II §13.2 The downloads pop-up on the browser's toolbar (new)

The extension's list (its toolbar button, §13) gets a segmented row at its top: **This Page** (the list as it is today)
· **Downloads** (`popup-downloads`). The last one shown is remembered.

- **Downloads** lists the app's downloads like the main window's list, in short: first the running ones, then those waiting in
  the queue, then the 20 that ended last (finished, failed or paused). Each row shows the file's icon, its name, a thin
  bar, and under it "12.4 of 38.0 MB · 2.1 MB/s · 0:17 left" (finished: "38.0 MB · Today at 09:14"; failed: its reason
  in red). At the row's right are its buttons (hover texts as in the main window): **Pause** (running or waiting) or **Resume**, and for a
  finished file **Open** and **Show in Finder** (Show in Folder). A click on the row shows it in the app's window.
- The bottom bar: **Start Queue** or **Stop Queue** and **Stop All** on the left; **Open Herb's DM** on the right,
  which brings the main window forward.
- Empty: "No downloads yet". When the app isn't running: "Herb's Download Manager isn't running." with **Open Herb's
  DM**, as items on This Page offer today.
- While Downloads is shown, the extension asks the app once a second (a new `list` command through `hdm`, answered
  only while the list is open). The buttons send a new `control` command (`pause`, `resume`, `open`, `reveal`, `show`,
  `start-queue`, `stop-queue`, `stop-all`) with the download's id. Native messaging passes on these two commands
  too (§13), and they are read only (`list`) or the same as the app's own buttons (`control`).
- In the side panel (Chrome and Edge) the same row is shown, and Downloads works the same way.
- The toolbar button's badge keeps its meaning ("off"). While downloads run and the site's switch is on, it shows how
  many are running ("2"), in the app's blue.

## Part I §19 Torrents (new)

Built in the core with librqbit (`docs/torrents-and-archives.md`), so every platform gets it at once.

- **Adding.** A `magnet:` link, or a link or file ending in `.torrent`, typed, pasted, dropped, imported, or handed
  over by the extension (a `.torrent` the browser downloads is taken over like any other file; Android: §5.1 of Part
  III), opens **New Download for a torrent** (`torrent-add`). A magnet link first says "Getting the torrent's details
  from peers…" (up to 60 seconds, then "No peer sent the torrent's details: try again later", with Cancel). Then the
  window shows the torrent's name, its total size, and its files as a tree with checkboxes, all ticked. Each folder
  shows its size and can be ticked as a whole; under the tree, "12 of 14 files · 3.8 GB". It also has Save to (S1, a
  folder named after the torrent made in it, as other torrent apps do), **Download** and **Add** (queued), as for any
  download.
- **In the list** a torrent is one row: its name, the size of the files chosen, the progress, its download speed in
  Speed and "14 peers (3 sending)" in Connections; the Status cell's hover text and its window's header give the whole
  line, "↓ 2.1 MB/s · ↑ 180 KB/s · 14 peers (3 sending)". It runs and waits in the queue like any download (§11) and takes one of its places.
  Pause, Resume, Delete, Move to Trash and Move To work as for any download. Resume carries on from the pieces it has,
  also after a restart.
- **Its details** (§6) show Info · **Files** · **Peers** · **Trackers** · Options (Connections and Mirrors don't
  apply): **Files** (the tree, where files can be ticked or unticked while it
  runs, each with its progress), **Peers** (address, client, ↓ and ↑ speed, how much of the torrent each has) and
  **Trackers** (address, status, peers it gave, next announce). Info shows the hash (copyable), pieces as "1,204 of
  3,120", and how much it has shared ("Shared 1.2 GB · ratio 0.31").
- **Sharing.** A finished torrent goes on sending to others until it has shared as much as it took (ratio 1.0), then
  stops and reads "Finished · shared 1.0×". The row says "Sharing · ↑ 180 KB/s" meanwhile; **Stop Sharing** is in its context menu and its window. It
  doesn't count against Simultaneous downloads (S4), and it stops when the app quits. Settings ▸ Torrents:

  | Id | Setting | Default |
  |---|---|---|
  | S25 | After a torrent finishes | Share until ratio 1.0; or Stop at once, or Share until stopped |
  | S26 | Upload speed limit | Off (KB/s or MB/s) |

  S5 (the speed limit) also holds for torrents' downloading.
- **Checking.** Every piece is checked against the torrent's hash as it arrives, and a bad piece is asked for again,
  so S8 (checksum files) and mirrors don't apply.
- **Network.** DHT, peer exchange, and HTTP and UDP trackers are always on. The listening port is chosen at random at
  first launch, kept, and opened on the router with UPnP when the router allows it. When the system names a SOCKS
  proxy (§9.2), trackers and peers go through it, as far as librqbit allows (to check before it's built). An HTTP proxy
  carries only HTTPS trackers, so the peers then go directly, and the torrent's Info says so. Secure DNS (§9.3) looks up
  the trackers' names where librqbit lets a resolver be set.
  Peers that take only encrypted connections can't be reached yet. The Peers tab says "Peers that take only
  encrypted connections are left out" under the list.
- **Failures** name the cause: "No peers found yet" (it keeps looking, so not a failure while it runs), "The torrent
  file is damaged", "Not enough space on the disk: 3.8 GB needed, 1.2 GB free" (checked before it starts), "The port
  is blocked: only peers that reach out are used".
- Kept in the download's record (`state.json`) as any download: the torrent's info, the files chosen, and the
  fastresume data in the download's `.hdparts` folder until it finishes.

Part II adds the torrent windows' places (`torrent-add`, `torrent-details`). Part III: New Download for a torrent is a
sheet, and the three tabs join the download's screen. Only on Wi-Fi (Settings ▸ Network) holds for torrents too, and
sharing stops on mobile data.

## Part I §20 Unpacking archives (new)

Settings ▸ Downloads (the desktop) and Settings ▸ Files (Android):

| Id | Setting | Default |
|---|---|---|
| S27 | Unpack archives when they finish | Off |
| S28 | Then the archive | Stays; or goes to the Trash |

- On, a finished `.zip`, `.7z`, `.rar`, `.tar`, `.tar.gz` (`.tgz`), `.tar.bz2`, `.tar.xz` or `.tar.zst` is unpacked
  into a folder beside it with its name ("Photos.zip" into "Photos"; "Photos 2" when that is taken). An archive
  that holds a single folder at its top doesn't get a second one around it. The row says "Unpacking 45%", then
  "Finished · unpacked into Photos"; its **Show in Finder** (Show in Folder) shows that folder. A torrent's archives
  are unpacked the same way, once the torrent finishes downloading.
- Any finished archive can also be unpacked by hand: the download's context menu (and Android's long-press actions)
  has **Unpack**, whatever S27 is.
- Split archives (`.7z.001`, `.part1.rar`; `.z01` only once a real spanned ZIP unpacks in our tests) are unpacked from their first part once all the parts in the same
  folder are finished. Until then the row says "Waiting for parts 3 and 4".
- **Passwords.** An archive that asks for one shows "Photos.zip needs a password" with a field, **Skip** (it stays
  packed) and **Unpack** (the default). A wrong one says "Wrong password" and asks again, at most three times. The
  password is kept only for that archive while the app runs.
- **Safety.** Nothing in an archive can write outside its folder (absolute paths, `..`, drive letters and Windows
  streams are left out). Links inside it aren't made. Unpacking stops when the unpacked size would pass the free space
  on the disk, less 1 GB. It also stops when it passes 100 times the archive's size and more than 10 GB, or 100,000
  entries ("Unpacking stopped: Photos.zip would unpack to more than 10 GB"). What was unpacked is then removed. Every
  file unpacked gets the download's mark as from the internet (Part II §10), as the archive has.
- **Failures** leave the archive as it was and name the cause: "Photos.zip is damaged", "Photos.rar uses a kind of
  compression Herb's DM can't read", "Not enough space to unpack Photos.zip". S28 then keeps the archive, whatever it is
  set to.
- S28's Trash is the app's own on Android (§10 of Part III) and the system's on the desktop, so the archive can be put
  back.

## Part I §9.3 Secure DNS (new)

Settings ▸ Connections (the desktop) and Settings ▸ Network (Android) get one row:

| Id | Setting | Default |
|---|---|---|
| S24 | Secure DNS | Off (the system's DNS) |

- **Off** uses the system's DNS, as today. A VPN's or the network's own DNS server (a company's names, a hotel's sign-in
  page) keeps working. The other choices look up names over HTTPS (DNS over HTTPS) at one provider: **Cloudflare
  (1.1.1.1)**, **Google (8.8.8.8)**, **Quad9 (9.9.9.9)**, or **Custom…**, a field for an `https://` address that
  is checked with one lookup as it is set ("Couldn't reach dns.example.com: it stays Off" if it fails).
- When a name can't be looked up over HTTPS (the provider can't be reached, or it answers with an error), the download
  fails with "Secure DNS (Cloudflare) couldn't look up example.com". It never falls back to the system's DNS without
  being asked, like a browser's strict mode: a quiet fallback would hide the failure. The hover text of
  Off says so: "Off: names are looked up by the system, as other apps do. The others ask that provider over HTTPS, so
  the network can't see or change the names you download from".
  On Android it adds: "Android's Private DNS, when it is on (Settings ▸ Network ▸ Private DNS), already covers
  every app, this one included".
- Through a proxy (§9.2), the proxy looks up the name, so secure DNS applies only to direct connections. The row's
  hover text says "Not used for downloads that go through a proxy: the proxy looks up their names".
- This computer's own addresses (localhost, `.local`, private networks typed as numbers) never go to the provider.
- Kept in `settings.json` under `dns` (`off`, `cloudflare`, `google`, `quad9`, or the custom address).

## Part III §9.2 The phone's proxy (changed: today the Android app sets no proxy)

- The core follows the proxy Android gives the app's network: the Wi-Fi network's proxy (fixed, or by PAC address)
  and a VPN's. It is read again whenever the network changes. A fixed proxy is used as on the desktop, with its
  exceptions. A PAC script is run by Android itself: for each address the app asks Android's own PAC resolver, the one
  its browsers use.
- With no proxy, downloads go directly, as today.

## Part III §5.1 Links other apps hand over (new)

- Herb's DM appears in Android's **Open with** for web links (`http`, `https`), for `magnet:` links, and for `.torrent`
  files (`application/x-bittorrent`). It never makes itself the default: Android keeps the browser for web links, so
  Herb's DM is only in the list when it is asked (a browser's long-press "Open with", or a file manager), and Android's
  own "Open with" panel for a magnet link or a torrent.
- A web link handed over is checked as Add Links checks it. If it is a file, New Download opens as a sheet with its name
  and size. If it is a page, the page opens in a new tab of the app's browser. A magnet link or a `.torrent` file opens
  New Download for a torrent (§19).
- Handed over while the app was closed, it opens on Downloads with the sheet over it. Back closes the sheet and leaves
  the app on Downloads.

## Part III §11.1 The scheduler starts on time (changed)

- The start and stop times (Q1, Q2) set an exact alarm with Android (`AlarmManager.setExactAndAllowWhileIdle`), so
  the queue starts and stops at its minute even when the app is closed or the phone is idle (Doze). When the alarm
  goes off, the app starts its download service in the background, and the queue starts (or stops) as at the time on
  the desktop. The next alarm is set each time the schedule changes, after each alarm, after the phone restarts, and
  after the app is updated.
- Android lets an app set exact alarms only with the **Alarms & reminders** permission. While it isn't given and a start or stop time is on, Settings ▸ Scheduler shows a row under the times:
  "Start on time: not allowed", with **Allow…** opening Android's page for it. Without it, the app sets an inexact alarm, which Android may deliver up to an hour late
  while the phone is idle, and Android may not let the app start downloading from the background then: the queue
  starts the next time the app is opened. The row's hover text says so. The row is gone once it is allowed.
- The Downloads status line says "Queue starts at 01:00" as today. When the time comes and the network is
  missing or only mobile data while Only on Wi-Fi is on, the queue starts and its downloads wait, as when started by
  hand.

---

## Calls the Overlord settled (2026-12-07, APPROVED)

- **Secure DNS on Android: included**, off by default. Herbert's "Add these" of 2026-12-07 lists Android for it, and
  comes after the 2026-12-03 decision in `design/android/layout.md` to leave it to Android's Private DNS. On Android,
  the hover text of Off adds that Android's Private DNS, when it is on, already covers every app.
- **The browsers list and the extension's switch are one setting** shown in two places (Settings ▸ Browser, and
  each browser's own Take over downloads switch). One alone would be either out of reach in the browser or scattered
  over five browsers.
- **Settings gets a seventh page, Torrents.** The window is drawn wider so the row of pages fits.
- **RAR** goes in only if `rars` unpacks our test set of real RAR files. Otherwise RAR is left out at first, and Unpack
  says "Photos.rar uses a kind of compression Herb's DM can't read".
- **The main window's Status column** grows from 132 to 196 for the torrent and unpacking texts, so the window first
  opens 1265 wide (today 1200). On a screen narrower than 1265 plus 40, it first opens 40 narrower than the screen, so
  it keeps a margin and its borders on a 1280-wide screen.
