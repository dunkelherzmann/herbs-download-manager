# The features of 2026-12-07: rough mockups

These are rough mockups, like the rest of `design/desktop/`: they show arrangement and proportions only, in the same
greys and helpers (`mockups.py` imports `../mockups.py`). The ideas were seen in another download manager. We took
the ideas only, never its code or its look.
`sh design/desktop/pelican-features/render.sh` draws the SVGs and renders `NAME.png` and `NAME-dark.png` (headless
Edge, twice the size). Orange **P** numbers are the rows below; plain numbers are rows of `../references.md`. The
pictures show the Mac. Linux and Windows differ only in the title bar and their own words (`../layout.md`).

| Picture | What it shows |
|---|---|
| `settings-pages` | All six pages at a glance, in order, each with what changed |
| `settings-general` | General: Open at login, the notification and clipboard rows (moved from Downloads), Updates |
| `settings-general-checking` | The same while Check Now asks GitHub: Check Now dimmed, "Checking…" beside it |
| `settings-general-test-copy` | Open at login dimmed in a test copy, with why in its hover text |
| `settings-queue` | Queue: Simultaneous downloads (moved from Connections), the Scheduler, Failed downloads |
| `settings-queue-off` | The same with Retry failed downloads off: Retry up to and Wait between retries dimmed |
| `settings-browser`, `settings-browser-empty` | Browser: Take over downloads from, the sites list with + and −, the extension folder |
| `settings-browser-add` | + pressed and the new row typed in place; a name that isn't a site, in red; Only these sites with no sites yet, − dimmed |
| `update-available` | The Software Update window when a newer version is found |
| `update-pause` | Update pressed while downloads run: "Downloads are running. Pause them and update?", Cancel the default, as Quit asks it | <!-- humanize: ok -->
| `update-progress` | The same window while it downloads, then while it checks the SHA-256 (Downloading ticked), then the alert near its top when the SHA-256 doesn't match |
| `update-cant-replace` | The alert near its top when this copy can't replace itself: a folder it can't write, and a Mac copy opened where the browser saved it |
| `update-none` | Check for Updates… when this is the newest version |
| `update-flatpak` | Linux Flatpak only: the app can't replace itself, so it downloads the checked `.flatpak`; a fixed-size dialog with only GNOME's close button |
| `update-portable-linux` | Superseded: the portable Linux binary replaces itself like the others (its archive ships), so it shows `update-available` |
| `systems` | Linux and Windows: their title bars (fixed-size windows keep only close) and their own words in Settings ▸ General and Software Update |
| `main-retry` | The footer and the failed rows while they wait for a retry; a 404 stays failed with no retry |
| `main-update` | The footer's "Version 0.2.40 is available" with Update…, and ☰ ▸ Help ▸ Check for Updates… |

## The parts, where each comes from, and their hover texts

The last column's credits were checked at their sources on 2026-12-07; what couldn't be confirmed was taken out.

| P | Part | Hover text | Where the idea comes from |
|---|---|---|---|
| P1 | **Settings pages**: a segmented row of General · Downloads · Connections · Queue · Streamed Video · Browser. The window is as tall as the page shown | General: "Opening at login, notifications, the clipboard and updates". Each other page names its rows the same way | Transmission's Settings is a toolbar of pages (its 3.00 source). The Download window already has the same segmented row (`../layout.md`: egui has no native tab view) |
| P2 | **Open at login** (off) | "Opens Herb's DM in the background when you log in, with its icon in the Dock". On Linux: "…in the status area, or minimized where the desktop shows no status icons". In a test copy it's dimmed: "Opens Herb's DM in the background when you log in. Dimmed: a test copy can't open at login". On Windows: "…in the notification area" | macOS calls it Open at Login (the Dock icon's Options menu); IDM's Options ▸ General has automatic startup |
| P3 | **Check for updates** (on), **Check Now**, and the dim line "Last checked today at 09:14 · up to date (0.2.31)". While it checks, Check Now is dimmed and "Checking…" shows beside it | "Asks GitHub once a day whether a newer version is available; nothing else is sent". Check Now: "Check Now: ask GitHub at once whether a newer version is available" | Sparkle, the usual Mac updater, suggests the label "Automatically check for updates" |
| P4 | **Retry failed downloads** (off by default; drawn on), **Retry up to** 1–10 (3) **times**, **Wait between retries** 1, 2, 5, 10, 15, 30 or 60 minutes (5), under the Scheduler | Retry failed downloads: "Retry failed downloads: when the queue is done, downloads that failed for a reason that may pass (the network, a busy server) go back in it, up to the number of times set below". Retry up to: "Retry up to: how many times failed downloads go back in the queue (1–10)". Wait between retries: "Wait between retries: how long after the queue is done the failed downloads go back in it". Both pickers are dimmed while the checkbox is off, their hover text adding "Dimmed: turn on Retry failed downloads first" | IDM's scheduler has "Number of retries for each file if downloading failed". Not the same as Retries per source (Connections), which retries one source within a download |
| P5 | **Take over downloads from**: All sites except these / Only these sites, then the sites list with + and − under it (as lists are in macOS's settings). Double-click a site to edit it. Empty: "No sites yet: every site's downloads are taken over" (with Only these sites: "No sites yet: no site's downloads are taken over") | Popup: "Take over downloads from: All sites except these sends the browser's downloads to Herb's DM from every site but the listed ones; Only these sites, from the listed ones only". +: "Add a site: example.com also covers its subdomains"; it adds a row typed in place, and a name that isn't a site turns it red with "Not a site: type a name like example.com" under it. −: "Remove the selected site. Dimmed: select a site first" | IDM's Options ▸ File Types has a list of sites it doesn't start downloading from by itself. The site rule (subdomains covered, www. ignored) is the one the extension's This site switch and Naming Rules already use (spec §13) |
| P6 | **Software Update** window: the icon, bold "Herb's DM 0.2.40 is available", "You have 0.2.31." (Flatpak: "You have 0.2.31. Download saves the checked .flatpak to Downloads."; the portable Linux binary: "You have 0.2.31. Download it from its release page on GitHub."), What's New (scrolls), then **Skip This Version** at the left, **Later** · **Update** (default) at the right. On Flatpak the same three in the same places, with **Download** (default) in place of Update; on the portable Linux binary, **Show Release Page** (default) | Skip This Version: "Skip This Version: don't tell me about 0.2.40 again; a later version is still offered". Later: "Later: close; the footer keeps a reminder until Herb's DM quits". Update: "Update: download 0.2.40 from GitHub, check it against the SHA-256 GitHub publishes, replace this copy and restart (Return)". Download (Flatpak): "Download: save the checked .flatpak of 0.2.40 to Downloads and show it (Enter)" | Sparkle's update alert shows the release notes |
| P7 | **Before replacing**, when downloads run: "Downloads are running. Pause them and update?" with **Cancel** (default) · Pause and Update, as Quit asks it (spec Part I §10). **While updating**: the bar, "12.4 of 38.0 MB", the steps Downloading · Checking SHA-256 · Replacing · Restarting (done ones ticked, the current one bold), and **Cancel**. Alerts near the top of the same window: "The update couldn't be checked" with Show Release Page · **OK** (default); "Herb's DM 0.2.40 was downloaded and checked" when this copy can't replace itself ("Open it from Downloads to install it over this copy." for a folder it can't write or the Flatpak; "Move the checked 0.2.40 from Downloads to Applications, in place of this copy, and open it." for a Mac copy opened where the browser saved it (Show in Finder shows that file)) with OK · **Show in Finder** (Show in Folder; default); "Herb's DM 0.2.31 is the newest version" with **OK** | Pause and Update: "Pause and Update: pause the 2 running downloads, update and restart; they go on after it". Cancel: "Cancel: stop updating; this copy stays as it is (Esc)". Show Release Page: "Show Release Page: open the 0.2.40 page on GitHub in the browser". Show in Finder: "Show in Finder: show the checked 0.2.40 in Downloads (Return)" | The alert follows our alert rules (`../layout.md`, Alerts) | <!-- humanize: ok -->
| P8 | **Retries in the main window**: the footer says "Queue done · 3 failed, 2 to retry · retry 2 of 3 in 4:12" followed by **Retry Now** and **Stop Retrying**. Each failed row that will be retried says "Failed · retry 2 of 3 in 4:12"; one that won't pass (404) keeps "Failed (404 Not Found)" | Retry Now: "Retry Now: start retry 2 of 3 now instead of waiting". Stop Retrying: "Stop Retrying: no more retries; the 2 downloads stay failed". Status cell: the reason, then "Retry 2 of 3 starts in 4:12" | The footer chips work like today's Undo (`../layout.md`, Footer). The Status column is widened for the longer text |
| P9 | **An update waiting**: the footer says "Version 0.2.40 is available" followed by **Update…** (no dot before it, the gap the Undo note has), shown after Later and kept until the app quits. ☰ ▸ Help gets **Check for Updates…** (also in the Mac menu bar's app menu, where Sparkle apps put it) | Update…: "Update: show what's new in 0.2.40 and update". Check for Updates…: "Check for Updates: ask GitHub now whether a newer version is available" | Sparkle has apps put "Check for Updates…" in the application menu |

FTP needs no setting: ftp:// links work like any other link, so none is drawn.

## Moved, and still open

- Moved rows: **Show a notification** and **Watch the clipboard** go from Downloads to General, because they are things
  the app does in the background. **Simultaneous downloads** goes from Connections to Queue (spec S4 says "(queue)"). Every
  other row stays in the page named after its old group.
- The queue counts as done for "When the queue is done" (Quit, Sleep, Shut down) only after the last retry.
- Stop Queue and Stop All also end the retries.
- Hover texts stay inside their window, under their control, or above it where the window ends.
- Words per system (`systems`): Open at login's hover ends "…in the Dock" (Mac), "…in the status area, or minimized where the desktop shows no status icons" (Linux),
  "…in the notification area" (Windows); Show in Finder is Show in Folder and Return is Enter on Linux and Windows.
