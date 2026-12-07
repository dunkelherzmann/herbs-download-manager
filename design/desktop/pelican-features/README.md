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
| `settings-queue` | Queue: Downloads at once (moved from Connections), the Scheduler, Failed downloads |
| `settings-browser`, `settings-browser-empty` | Browser: Take over downloads from, the sites list with + and −, the extension folder |
| `update-available` | The Software Update window when a newer version is found |
| `update-progress` | The same window while it updates, and the alert when the SHA-256 doesn't match |
| `update-flatpak` | Linux Flatpak only: the app can't replace itself, so it downloads the checked `.flatpak` |
| `main-retry` | The footer and the failed rows between retry rounds |
| `main-update` | The footer's "Version 0.2.40 is out" with Update…, and ☰ ▸ Help ▸ Check for Updates… |

## The parts, where each comes from, and their hover texts

The last column names apps with the same idea from what we already knew of them; they weren't opened again for
these drafts, so check a credit before building on it.

| P | Part | Hover text | Where the idea comes from |
|---|---|---|---|
| P1 | **Settings pages**: a segmented row of General · Downloads · Connections · Queue · Streamed Video · Browser. The window is as tall as the page shown | General: "Opening at login, notifications, the clipboard and updates". Each other page names its rows the same way | Pages along the top are common: Mac apps' Settings toolbars (Safari, Transmission), the page switcher at the top of GNOME's preferences windows, and IDM's Options tabs. The Download window already has the same segmented row (`../layout.md`: egui has no native tab view) |
| P2 | **Open at login** (off) | "Opens Herb's DM in the background when you log in, with its icon in the Dock". On Linux: "…in the status area". On Windows: "…in the notification area" | macOS calls it Open at Login (the Dock icon's Options menu); IDM has "Launch IDM on startup" in General |
| P3 | **Check for updates** (on), **Check Now**, and the dim line "Last checked today at 09:14 · up to date (0.2.31)". While it checks, the line says "Checking…" | "Asks GitHub once a day whether a newer version is out; nothing else is sent". Check Now: "Check Now: ask GitHub at once whether a newer version is out" | Mac apps that use Sparkle put "Check for updates automatically" and Check Now in General |
| P4 | **Retry failed downloads** (on), **Rounds** 1–10 (3), **Wait between rounds** 1, 2, 5, 10, 15, 30 or 60 minutes (5), under the Scheduler | Retry failed downloads: "When the queue is done, downloads that failed for a reason that may pass (the network, a busy server) go back in the queue, up to this many times". Rounds: "How many times failed downloads go back in the queue (1–10)". Wait between rounds: "How long after the queue is done the failed downloads go back in it". Both pickers are dimmed while the checkbox is off | IDM's scheduler has a number of retries for each failed file. Not the same as Retries per source (Connections), which retries one source within a download |
| P5 | **Take over downloads from**: All sites except these / Only these sites, then the sites list with + and − under it (as lists are in macOS's settings). Double-click a site to edit it. Empty: "No sites yet: every site's downloads are taken over" (with Only these sites: "No sites yet: no site's downloads are taken over") | Popup: "Take over downloads from: All sites except these sends the browser's downloads to Herb's DM from every site but the listed ones; Only these sites, from the listed ones only". +: "Add a site: example.com also covers its subdomains". −: "Remove the selected site" (dimmed: "Select a site first") | IDM's list of sites it shouldn't take downloads from, and FDM's browser-integration site list. The site rule (subdomains covered, www. ignored) is the one the extension's This site switch and Naming Rules already use (spec §13) |
| P6 | **Software Update** window: the icon, bold "Herb's Download Manager 0.2.40 is out", "You have 0.2.31…", What's New (scrolls), then **Skip This Version** at the left, **Later** · **Update** (default) at the right. On Flatpak: **Later** · **Download** (default) | Skip This Version: "Skip This Version: don't tell me about 0.2.40 again; a later version is still offered". Later: "Later: close; the footer keeps a reminder until you update". Update: "Update: download 0.2.40 from GitHub, check its SHA-256, replace this copy and restart (Return)". Download (Flatpak): "Download: save the checked .flatpak of 0.2.40 to Downloads and show it (Enter)" | Sparkle's update window, which most Mac apps use (Skip This Version, Remind Me Later, Install Update, with the release notes). JDownloader also asks before it updates |
| P7 | **While updating**: the bar, "12.4 of 38.0 MB", the steps Downloading · Checking SHA-256 · Replacing · Restarting (the current one bold), a line saying running downloads pause and go on after the restart, and **Cancel**. **Failure alert**: "The update couldn't be checked", then Show Release Page · **OK** (default) | Cancel: "Cancel: stop updating; this copy stays as it is (Esc)". Show Release Page: "Show Release Page: open the 0.2.40 page on GitHub in the browser" | Sparkle's progress then "Install and Relaunch". The alert follows our alert rules (`../layout.md`, Alerts) |
| P8 | **Retry rounds in the main window**: the footer says "Queue done · 2 failed · round 2 of 3 in 4:12" followed by **Retry Now** and **Stop**. Each failed row's Status says "Failed · retry 2 of 3 in 4:12" | Retry Now: "Retry Now: start round 2 of 3 now instead of waiting". Stop: "Stop: no more rounds; the 2 downloads stay failed". Status cell: the reason, then "Retry 2 of 3 starts in 4:12" | The footer chips work like today's Undo (`../layout.md`, Footer). The Status column is widened for the longer text |
| P9 | **An update waiting**: the footer says "Version 0.2.40 is out" followed by **Update…**, shown after Later and kept until the app updates or quits. ☰ ▸ Help gets **Check for Updates…** (also in the Mac menu bar's app menu, where Sparkle apps put it) | Update…: "Update…: show what's new in 0.2.40 and update". Check for Updates…: "Check for Updates: ask GitHub now whether a newer version is out" | VS Code and Notepad++ put Check for Updates under Help; Sparkle apps put it in the app menu |

FTP needs no setting: ftp:// links work like any other link, so none is drawn.

## Moved, and still open

- Moved rows: **Show a notification** and **Watch the clipboard** go from Downloads to General, because they are things
  the app does in the background. **Downloads at once** goes from Connections to Queue (spec S4 says "(queue)"). Every
  other row stays in the page named after its old group.
- The queue counts as done for "When the queue is done" (Quit, Sleep, Shut down) only after the last round.
- Stop Queue and Stop All also end the rounds.
