# Android mockups (rough draft, 2026-12-02)

These are rough mockups of Herb's Download Manager on an Android phone, held upright. They show only how the
screens are arranged and in what proportions: the greys stand in for the final colours and the glyphs for the
final icons. The orange numbers point to the rows of `references.md`, which says where each idea comes from.
`layout.md` lists each screen's parts, the ☰ menu, the ways back and the words that differ from the desktop.
`sh render.sh` draws the SVGs from `mockups.py` and renders the PNGs (headless Edge, twice the size).

Every picture comes light and dark: `NAME.png` and `NAME-dark.png` (the main screen: `main-light.png`, `main-dark.png`).

| Picture | What it shows |
|---|---|
| `main-light.png`, `main-dark.png` | The main screen: header row (Herb's DM, Browse, Search, ☰), filter chips, the download list, the + button, the footer with Stop Queue |
| `main-end.png` | The list scrolled to its end, with room under the last row for +; the queue stopped, with Start Queue's long-press tooltip |
| `vpn.png` | The main screen with the VPN note under the chips: "No VPN is on", VPN Settings and ✕ |
| `main-empty.png` | The list with nothing in it |
| `search.png` | Search open in the header |
| `selection.png` | Long press selects; a row of its own holds the actions, More opens the rest of the context menu |
| `main-menu.png` | The ☰ menu (with Trash), ☰ ▸ Tasks and Tasks ▸ Delete |
| `delete.png` | The Delete question, then "2 removed" with Undo |
| `quit.png` | The Quit question while downloads run |
| `add-sheet.png` | New Download as a bottom sheet |
| `add-links.png` | Add Links: the files found on a shared or pasted page |
| `detail.png`, `detail-info.png` | A download's own screen: the bar of segments, its row of commands and the Info, Connections, Mirrors and Options tabs |
| `settings.png` | Settings as one list in groups, three phones; Notifications holds the Check for a VPN switch |
| `notification.png` | The shade with one download running, and with two folded into one notification |
| `trash.png` | Herb's DM's own Trash, and Empty Trash's question |
| `browser.png` | Browse in Edge's arrangement: the page, the address field over ‹ › Downloads [tabs] ☰ at the bottom, Found on this page floating above; the ad blocker's panel; Found on this page's sheet |
| `browser-download.png` | A page starts a download: New Download over the page |
| `browser-menu.png` | Browse's ☰ as a sheet: a grid of labelled icons (New Tab … Print), then the app's menu; the note after Add to Favorites; a saved page with Desktop Site on |
| `history.png` | History by day, Search in it, Clear History's question, and History with nothing in it |
| `favorites.png` | Favorites, Edit Favorite, the empty list, and the note after Remove |
| `incognito.png` | A new incognito tab, browsing incognito (the strip above the field), Leave, and ☰ while incognito |
| `browser-tooltips.png` | Long-press tooltips of History's ✕ and 🔍 and Favorites' ✎ |
| `tabs.png` | Tabs: the tab button in the bottom row, Tabs (← · Tabs \| Incognito · ☰, Close All and + New Tab at the foot), its Incognito section, the new tab after Close All with Undo, and “Tab closed” with Undo |
| `tabs-more.png` | An incognito tab with the tab button's tooltip, the ✕ tooltip in Tabs, and Tabs ▸ Incognito with none open |
| `find-reader.png` | Find in Page on the keyboard; Reader View with its strip; Reader View's Aa sheet |
| `translate.png` | Translate's sheet (from, to, the one-time download), the language downloading, the page translated with Show Original |
| `long-press.png` | Long press on a link and on a picture, Android's bar for selected text, “New tab opened” with Show |
| `prompts.png` | A page's drop-down list, a confirm box, a site's sign-in box, Android's file picker |
| `prompts-more.png` | A video in full screen, “Open in Maps?”, “Save password for …?”, a site asking for the location |
| `new-tab.png` | The new tab page (Favorites, Most visited), suggestions while typing, pull to reload |
| `settings-browser.png` | Settings ▸ Browser, Sign-ins with passwords, Site permissions, Delete Browsing Data |
| `settings-browser-more.png` | Search engine, unlocking Sign-ins, Edit Sign-in, DNS over HTTPS |
| `share.png` | Herb's DM in Android's Sharesheet, and New Download opening over the browser |
| `about.png` | About |
| `icon.png` | The adaptive app icon, its themed one-colour layer and the notification small icon |

## What was borrowed, and why

- **The desktop app** (`SPECIFICATION.md`; the main inspiration is Progressive Downloader, the window AB Download Manager's):
  - everything a download manager here is for: mirrors, connections, the bar of segments, the queue and the Download window's tabs
  - the ☰ menu with its submenus
  - the filters' names
  - About
  
  The phone keeps the same app; it only rearranges it.
- **1DM, ADM and Free Download Manager for Android** (their Play listings and published pictures). All three put:
  - the status filters in a row under the header
  - the name over a slim bar and one line of figures in each row
  - a round + at the bottom right
  
  1DM shows a count on each filter and puts the resume button at the right of the row. ADM opens a finished file on a
  tap, shows the menu on a long press, adds links by Share, has a Paste button on its Link field, and keeps a small
  progress window over other apps (left out: no Keep on Top on a phone). 1DM gives a download its own screen with tabs and labelled fields,
  and lists a page's files with checkboxes (Add Links). All three offer "Only on Wi-Fi"; Herbert accepted it (2026-12-02).
- **AB Download Manager's Android version** (its source code):
  - long press for selection mode, with Resume, Pause, Delete and More
  - menus in a bottom sheet
  - the Start / Stop Queue button at the bottom
  - the add screens opening over the app that shared the link
- **A competing download app's VPN banner** (seen in the emulator, 2026-12-02; Herbert's ask): a strip on the main screen
  saying no VPN is connected, with an ✕. We keep the banner and its ✕ (dismiss), and add a switch in Settings to turn the
  check off. We drop the ad: ours names no provider and sells nothing, only "VPN Settings" opens the phone's own page.
  Android says only whether some VPN is on, so the note says no more than that. (Row 46 of `references.md`, to add.)
- **Firefox, Chrome and Samsung Internet for Android** (Firefox's source, Google's and Samsung's help) for the browser's tabs
  (rows 54–61): the count square beside the menu, a screen of open tabs with ✕ on each, Close All, "Tab closed" with
  Undo, normal and private tabs as two sections, links for a new window opening a tab, and the tabs reopening at start.
- **Microsoft Edge for Android 158** (its APK's own layouts, and Herbert's picture of its start page; his ask, 2026-12-03)
  for Browse's arrangement (rows 62–66, 83, 96): the address field and the five-slot button row at the bottom with their
  sizes, ☰ as a sheet of labelled icons, Tabs as a page with a two-part switch. Its Copilot, sign-in, rewards and news
  are left out. **Firefox for Android** (its source) for the features themselves (rows 66–95; the list is in
  `firefox-features.md`): find, reader view, translation on the phone, the long-press menus, the page prompts, saving
  passwords, site permissions, HTTPS-Only Mode, DNS over HTTPS and Delete Browsing Data.
- **Android itself.** From its download notifications: one per download, several folded into one, and Cancel. Android
  16 draws the notification's bar in segments, which suits the desktop's bar of segments. The Sharesheet lists an app
  by its name and icon. Material 3 supplies the filter chips and bottom sheets.

## What no app does well, so it's ours

- Mirrors on a phone: one folded line in New Download, and the Mirrors tab with Make Main Link.
- The bar of segments in the list, the Download screen and the notification.
- The Connections tab with − and +.
- Keeping ☰ at the right end of every screen's header, as on the desktop, with each screen's own commands in a row of their own. No 📌 on a phone (his decision, 2026-12-02).
- The in-app browser's layout (his ask), with the desktop extension's list and uBlock Origin's count and per-site switch.
- Undo after Delete, the room under the list's end, and the Mirrors tab's Remove.
- Each browser tab keeping its own Found on this page list and count, shown in its row in Tabs, and Leave ending every incognito tab at once.
- Downloads in Edge's middle slot, Found on this page floating over the bars, one strip for a tab's mode, and one Sign-ins store for pages and downloads.

Nothing was copied: no other app's icons, text, colours or control shapes. The study's evidence is kept in
`.investigation/` (untracked).
