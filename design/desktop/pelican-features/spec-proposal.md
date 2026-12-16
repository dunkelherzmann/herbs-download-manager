# Five features from the pelican-down study: proposed specification text

dunkelherzmann approved these on 2026-12-07 (`enhancements.d/pelican-features.md`). This is the text each build piece adds to
`SPECIFICATION.md`, in sections of their own (§16 is taken by Part III's Android app, so the new ones are §17 and §18); the pictures are in this folder (`README.md`). Not in the spec until the
piece that builds it lands, so the spec keeps describing the present. Wording follows `docs/terms.md` and the apps
named in the spec's appendix.

Where each goes: retry rounds and FTP are built once in the core (Part I) and so reach Android with no new screen;
the site lists, Open at login and updating itself are the desktop's (Part II). Android keeps its own caveats apart
(Part III gets one line for FTP and one for retry rounds, nothing else).

---

## Part I §11.2 Retrying failed downloads (new)

Settings ▸ Queue gains a **Failed downloads** group under the Scheduler:

| Id | Setting | Default | Range |
|---|---|---|---|
| Q5 | Retry failed downloads | Off | |
| Q6 | Retry up to … times | 3 | 1–10 |
| Q7 | Wait between retries | 5 minutes | 1, 2, 5, 10, 15, 30 or 60 minutes |

- When the queue is done (§11.1) and Q5 is on, the downloads that failed **for a reason that may pass** wait Q7, then
  go back in the queue in the order they were added and run as any waiting download, while fewer than Q6 retries have
  been made. Each time is a round. A reason that may pass: the network (no connection, a name that didn't resolve, a dropped or refused
  connection, a timeout) or a busy server (408, 429, 500, 502, 503, 504, and FTP's 421 and 4xx replies). Not one that
  won't: a missing file (404, 410), a refusal (401, 403, a sign-in asked for, §9.1), *File changed on the server*,
  a checksum that doesn't match, a full disk, a name the system refuses, or a stop by the user.
- Each round is the queue's own: S6 (retries per source) still applies inside every attempt, and a round is counted
  per download, so one added after round 1 starts at round 1.
- While waiting, the footer says "Queue done · 3 failed, 2 to retry · retry 2 of 3 in 4:12" (a failure
  that won't pass is counted, not retried), with **Retry Now** (start the round
  at once) and **Stop Retrying** (no more rounds; the failed stay failed). A failed download's status reads "Failed · retry 2
  of 3 in 4:12". A download the user resumes, restarts or deletes leaves the rounds; Stop Queue and Stop All stop them
  too.
- After the last round the failed stay failed, with their last reason, and the queue is done; Q4 (When the queue is done:
  quit, sleep or shut down) waits until then, so it never runs while a round is still due.
- A round due while the app was closed or the computer slept runs when the app next looks, once (like §11.1's times).
  Kept in `queue.json` (each download's round and when the next is due) and `settings.json` under `schedule.retry`.

Part III gets: "§11.2's retries of failed downloads work as on the desktop, set in Settings' Failed downloads group."

## Part I §17 FTP (new)

- `ftp://` and `ftps://` links download like web links, from every place a link comes in (New Download, Add Links,
  Batch, Import Links, the clipboard, the browser's right-click menu; a browser no longer starts FTP downloads itself).
  `ftp://` asks the server for TLS first (explicit FTPS, `AUTH TLS`) and goes on in plain text when the server has
  none, as FileZilla's default does; `ftps://` is FTP over TLS from the first byte (implicit, port 990) and never plain.
  Certificates are checked as for `https://`.
- Passive mode only (`EPSV`, then `PASV`), binary (`TYPE I`). The size comes from `SIZE`, the date from `MDTM`
  (S12), and the name from the path, as for web links.
- **Several connections**: each segment (§8) is its own login and data connection, resumed with `REST`. FTP servers
  often allow few logins per address: a refusal for too many (421, 530 "too many users") lowers that server's
  connections and is kept as a server limit (§7.4), shown in S10 like any other.
- **Resume** with `REST` from the bytes saved; a changed file is found by `SIZE` and `MDTM`, as `ETag` and
  `Last-Modified` find it on the web (§10).
- **Sign-ins**: without a user name in the link, `anonymous` is tried first. A server that wants one asks for it in
  §9.1's alert; a user name and password in the link (`ftp://user:pass@host/file`) are used as they are and never
  shown in the list or exported (§5.8 writes the link without them).
- **Mirrors**: an FTP link can be a mirror of a web download and the other way round (§7), when sizes match.
- A link to a folder (a path ending in `/`, or one the server lists as a folder) fails with *This is a folder, not a
  file*. There is no folder browser.
- **Proxies**: FTP goes through a SOCKS proxy when the system names one (§9.2), else directly; an HTTP proxy can't
  carry it.

Part III gets: "FTP links (§17) download as on the desktop."

---

## Part II §9 Settings in pages (changed; to approve by name: it changes the approved one-window layout)

With three new groups Settings no longer fits one column without scrolling, so it gets a segmented row of pages, as
the Download window has (`settings-pages`): **General** (Open at login, Show a notification, Watch the clipboard,
Check for updates) · **Downloads** · **Connections** · **Queue** (Simultaneous downloads, the Scheduler, Failed downloads)
· **Streamed Video** · **Browser** (Take over downloads from, the extension folder). Show a notification and Watch the
clipboard move from Downloads to General, Simultaneous downloads from Connections to Queue; every other row stays under
its old group's name. The window is as tall as the page shown, and the last page shown is remembered.

## Part II §13.1 Which sites are taken over (new)

Settings ▸ Browser:

| Id | Setting | Default |
|---|---|---|
| S17 | Take over downloads from | All sites except these |
| S18 | The sites | none |

- S17 is **All sites except these** or **Only these sites**. S18 is a list edited in place: **+** adds a row to type
  a site in, **−** removes the selected ones, a double-click edits one. A site covers its subdomains, and `www.` is
  left out (`www.example.com` is kept as `example.com`); a full link pasted in keeps only its site. Empty, with All
  sites except these, every site's downloads are taken over, as today; empty, with Only these sites, none is, and the
  list says so.
- A browser download is matched by the site of its link and the site of the page it came from: either one listed
  counts. Not taken, the browser keeps it, and the extension's button shows "!" with "Left to the browser:
  example.com is on Herb's DM's list" (as for any download the app doesn't take, §13).
- Only Take over downloads (§13) follows the list. Right-clicking a link to Download Now or Add to Queue, the
  extension's list and the page's own button are asked for by the user and always go to the app; the extension's
  **This site** switch keeps its own meaning (nothing captured on that site).
- This page is also where the other rules of "Rules for which downloads to take over" (by file type and by browser,
  `enhancements.d/mdm-features.md`) go when they're built.
- Kept in `settings.json` under `takeover` (`mode`, `sites`).

## Part II §1.1 Open at login (new)

| Id | Setting | Default |
|---|---|---|
| S19 | Open at login | Off |

- On, the app opens when the user logs in, in the background as `--background` does (§13): minimized, without the
  focus, its icon in the Dock, the notification area or the status area (minimized where the desktop shows no
  status icons, Part II §2), the queue running if it was at quit.
- Each system's own way, so its own settings show and can turn it off: on the Mac a login item for the app
  (`SMAppService.mainApp`), listed in System Settings ▸ General ▸ Login Items; on Windows a `Run` entry for the user
  (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`), listed in Settings ▸ Apps ▸ Startup and Task Manager; on Linux
  the desktop's Background portal in the Flatpak (`RequestBackground` with autostart), and an autostart entry
  (`~/.config/autostart/`) for the portable binary.
- The checkbox shows what the system has, read each time Settings opens: turned off in the system's settings, it
  shows off. An entry that names another copy of the app (a portable copy moved, an older one) shows off, and turning
  it on points it at this copy.
- A test copy (`HD_DATA_DIR` set) dims the checkbox, with the hover text "A test copy can't open at login", so a test
  never changes the computer's login items.

## Part II §18 Updating itself (new)

Settings ▸ General:

| Id | Setting | Default |
|---|---|---|
| S20 | Check for updates | On |

- **Where from.** GitHub Releases only (`docs/self-update.md`): the newest release through GitHub's API, once a day
  and at **Check Now** (beside S20, with "Last checked today at 09:14 · up to date (0.2.31)" under it) or ☰ ▸ Help ▸
  **Check for Updates…**. A request whose answer hasn't changed is answered "not modified" and costs nothing. Only
  the address and a User-Agent naming the app and its version are sent. A test copy (`HD_DATA_DIR` set) never checks
  by itself.
- **Newer only.** A release is newer when its tag's version is higher than this copy's; every other release, the
  older apps' `v0.1.*` among them, counts as up to date, so a check before the first 0.2.N release says "up to
  date", never an error. Only the SHA-256 GitHub publishes and `SHA256SUMS.txt` are trusted; both were seen on
  v0.1.221's files and are to be proven again on the first 0.2.N release.
- **Found.** A newer version (by its tag, `v0.2.40`) opens the **Software Update** window (`update-available`): "Herb's DM 0.2.40 is available",
  "You have 0.2.31.", the release's notes under "What's new", and **Skip This Version** · **Later** ·
  **Update** (the default; **Download** on the Flatpak, `update-flatpak`, which can't replace itself; **Show
  Release Page** on the portable Linux binary until its archive is published). So Linux replaces nothing in place
  today. Later leaves a footer note "Version 0.2.40 is available" with **Update…** until the app quits;
  Skip This Version doesn't ask again until a newer one. A check started by hand that finds nothing says "Herb's DM
  0.2.31 is the newest version."
- **Update** downloads this copy's own file from the release (the Mac zip, the Windows installer or zip, the Flatpak bundle, or the Linux binary's
  archive once `release.sh` publishes it: until then the portable Linux binary's window offers **Show Release Page** in place of
  Update, `update-portable-linux`), shows its progress ("12.4 of 38.0 MB") with Cancel, and checks it against
  the SHA-256 GitHub publishes for it and the release's `SHA256SUMS.txt`: both must be there and match. A mismatch
  throws the file away and says "The update couldn't be checked: the downloaded file's SHA-256 doesn't match the one
  GitHub publishes, so it was thrown away and this copy is unchanged." with **Show Release Page** · **OK**.
- **Replacing** (only copies that replace themselves; a download-only copy leaves running downloads alone).
  Downloads running are paused first, asked as Quit asks (§10): "Downloads are running. Pause them
  and update?" with **Cancel** (the default, as for Quit) and **Pause and Update**. Then each copy replaces itself and
  opens again, the downloads resuming as after any quit: on the Mac the new app takes the old one's place (the old
  one to the Trash); on Windows the installer runs silently for an installed copy (asking for administrator rights
  only for an all-users install), and a portable `.exe` is swapped; the portable Linux binary is swapped once its archive is published.
- **Can't replace itself.** The Flatpak, a Mac copy opened from where the browser saved it (translocated) and a copy in
  a folder the user can't write: the checked file goes to Downloads and the alert "Herb's DM 0.2.40 was downloaded and
  checked" says what to do ("Open it from Downloads to install it over this copy.", "Move the checked 0.2.40 from
  Downloads to Applications, in place of this copy, and open it."), with **Show in Finder** (Show in Folder).
- Kept in `settings.json` under `updates` (`check`, `skipped`, `last_checked`, `etag`).
