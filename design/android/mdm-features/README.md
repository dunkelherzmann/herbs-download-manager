# The misterdownloadmanager features of 2026-12-07: rough phone mockups

Rough mockups in the style of the approved phone redraw (`../phone/`, its `layout.md` and Sizes): `mockups.py`
imports `../phone/mockups.py` and draws with its greys, glyphs and screens. They draw what
`../../desktop/mdm-features/spec-proposal.md` says for Android (Part III §5.1, §11.1; Part I §9.3, §19, §20).
`sh design/android/mdm-features/render.sh` draws the SVGs and renders `NAME.png` and `NAME-dark.png` (headless Edge,
twice the size). Orange **P** pills are the rows below; numbers in orange circles are the Elements of
`../phone/README.md`. The ideas come from the apps named below; we took only the ideas.

| Picture | What it shows |
|---|---|
| `open-with` | A browser's Open with on a file link: Android's own panel listing Herb's DM (Just once · Always), the whole link wrapping under its title; then New download as a sheet over Downloads, the Link field growing to show the whole link |
| `settings-scheduler` | Settings scrolled to Scheduler with Start the queue at 01:00, and the row "Start on time: not allowed" with **Allow…**; Android's Alarms & reminders page it opens; back in Settings once allowed, the row gone (the Network group ends with Secure DNS, as in `settings-network`) |
| `settings-network` | Settings ▸ Network with Secure DNS (Off by default); its choices as a dialog (Off, Cloudflare (1.1.1.1), Google (8.8.8.8), Quad9 (9.9.9.9), Custom…), Off's line saying Android's Private DNS already covers every app when it's on; Custom… with an address that can't be reached |
| `torrent-sheet` | New download for a full magnet link with its trackers, wrapping inside the Link field (never cut with "…"), while "Getting the torrent's details from peers…"; then for the torrent: its name and size, the files with checkboxes, "12 of 14 files · 3.8 GB", Save to, Cancel · Add to queue · **Download** |
| `torrent-files` | A torrent's screen ▸ Files: the bar of pieces, 38% with "↓ 2.1 MB/s · ↑ 180 KB/s · 14 peers", the tabs Info · Files · Peers · Trackers · Options, the tree with each file's progress or "Skipped", the commands at the foot |
| `torrent-options` | The same screen ▸ Options: Speed limit only, no Checksum, and the line saying why |
| `archive-password` | A finished archive asks for its password: a dialog near the top over Downloads, whose Photos.zip row is the archive asking, the keyboard open; a wrong password, the field in red and "Wrong password: 2 tries left" |
| `settings-files` | Settings ▸ Files with Unpack archives when they finish (on) and Then the archive (Stays); its dialog: Stays · Goes to the trash |

## The parts and where each comes from

Findings (`fnd_…`) are in `.investigation/design-refs.cany` (untracked).

| P | Part | What it says | Where the idea comes from |
|---|---|---|---|
| P1 | **Open with**: Android's own panel (a sheet with the item, the apps that open it, Just once · Always) lists Herb's DM by its icon and name | Android's own words | AOSP's resolver panel: "Open with", "Just once", "Always" (fnd_6); the Sharesheet already lists Herb's DM the same way (`../phone`, `share`) |
| P2 | **New download** for a file link handed over: the approved sheet (`../phone`, `add-sheet`), over Downloads; Back closes it and leaves Downloads | as the approved sheet | Approved New download sheet [7] |
| P3 | **Start on time: not allowed**, under the times while a start or stop time is on: a bell in red, the line, "Without it, Android may start the queue up to an hour late, or only when you next open the app" (the spec's words), **Allow…** (a tonal button) | Allow…: long-press tooltip "Allow" over "open Android's Alarms & reminders page for Herb's DM" | Google's guidance: explain in the app first, then open the Alarms & reminders page (fnd_5) |
| P4 | Android's **Alarms & reminders** page with "Allow setting alarms and reminders" (Android draws it; drawn only to show the way) | Android's own words | fnd_5 |
| P5 | **Secure DNS** row in Network, Off by default, its value under it; a tap opens a single-choice dialog. Off's line: "Names are looked up by Android, as other apps do (encrypted when Android's Private DNS is on, which covers every app). The others ask that provider over HTTPS" | as the dialog | Chrome's Use secure DNS and its providers (fnd_2); Android's Private DNS covers every app's lookups system-wide (the 2026-12-03 decision), so the line says so rather than competing with it |
| P6 | **Custom secure DNS**: an Address field (a long address wraps after a slash); when the lookup fails, the field turns red and "Couldn't reach dns.example.com: it stays Off" shows under it; Cancel · **OK** | as drawn | Chrome's custom provider field and its errors (fnd_2) |
| P7 | **New download for a torrent**: a magnet link first shows the spinner, "Getting the torrent's details from peers…" and "Up to a minute", Add to queue and Download dimmed; then the torrent's name, "4.6 GB · 14 files", the tree (▸/▾, checkbox, type tile, name over size), "12 of 14 files · 3.8 GB", Save to "Download/Blender Open Movies"; the sheet rises nearly to the top | as drawn | qBittorrent's add dialog and its "Retrieving metadata..." (fnd_7); the approved sheet's buttons |
| P8 | **A torrent's screen** ▸ **Files**: five tabs, each as wide as its name, so all fit 360 dp; each file with its bar and "1.8 GB · 60%", unticked ones "Skipped" | Tabs as the approved screen | The approved download screen [9]; the files as in the add sheet |
| P9 | **Unpack archives when they finish** (a switch, "Zip, 7z, rar and tar files, into a folder beside them with their name") and **Then the archive** (Stays; Goes to the trash, "Herb's DM's own trash, so it can be put back. A failed unpack always keeps it") | as drawn | The spec (§20, S27 and S28); a switch with its line under it, as Check for a VPN |
| P10 | **Options** on a torrent's screen: Speed limit (a switch, Limit to and Unit, as the approved Options tab) and "No checksum to set: every piece is checked against the torrent's hash as it arrives." | as drawn | The approved Options tab [9] without Checksum (spec); BitTorrent checks every piece against the torrent's piece hashes (BEP 3) |
| P11 | **The archive's password**: the approved dialog style (`../phone`, dialogs) near the top so the keyboard leaves it in sight: "Photos.zip needs a password", "Type it to unpack the archive. Skip leaves it packed.", a Password field with the show-password eye, Skip · **Unpack**; wrong: the field red, "Wrong password: 2 tries left" under it | as drawn | The desktop's alert (`../../desktop/mdm-features`, P23); Material's outlined field with its error line under it |

## Words, and where they come from

Open with, Just once, Always (AOSP, fnd_6) · Alarms & reminders, Allow setting alarms and reminders (Android, fnd_5) ·
Secure DNS, Custom… (Chrome, fnd_2) · Private DNS (Android's own setting) ·
Files, Peers, Trackers (qBittorrent, Transmission, fnd_7) · "the trash" in
running text, lower case (`../phone/layout.md`).

## What didn't fit, and what wasn't looked at

- **The scheduler's line** uses the spec's words (an hour late, or at the next open), which match Android's page
  on inexact alarms (fnd_5).
- **Settings ▸ Scheduler** is groups of one Settings list on the phone, not pages. The pictures scroll
  the list to them.
- **Back from New download** (§5.1): drawn as the approved sheet over Downloads. Nothing new is needed.
- **Links** wrap inside their field a line at a time and the field grows; nothing is cut with "…".
- **Not looked at:** LibreTorrent and Google Clock weren't opened (no app was run). Android's Alarms & reminders page is
  drawn from Google's documentation, not from a phone.
