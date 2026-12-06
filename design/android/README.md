# Android mockups (rough draft, 2026-12-02; every screen a tab in Edge's look, 2026-12-03)

These are rough mockups of Herb's Download Manager on an Android phone, held upright. They show only how the
screens are arranged and in what proportions: the greys stand in for the final colours and the glyphs for the
final icons. The orange numbers point to the rows of `references.md`, which says where each idea comes from.
`layout.md` lists each screen's parts, the ☰ menu, the ways back and the words that differ from the desktop.
`sh render.sh` draws the SVGs from `mockups.py` and renders the PNGs (headless Edge, twice the size). The rendered PNGs
aren't in git (only the SVGs are): run `render.sh` before looking at them. Inspiration pictures stay in
`inspiration/`, which git ignores.

Since 2026-12-03 every full screen is a tab, as Edge's tabs: each ends in the same bottom bar (‹ › Downloads or +, the
tab button, ☰), sized to Facebook's top bar as Herbert asked; `layout.md` has the decisions and a Sizes section.

Every picture comes light and dark: `NAME.png` and `NAME-dark.png` (the Downloads tab: `main-light.png`, `main-dark.png`).

| Picture | What it shows |
|---|---|
| `main-light.png`, `main-dark.png` | The Downloads tab: its title over the status line with Stop Queue, the filter chips, the list, and at the foot Search downloads and Browse over the button row with + New Download |
| `main-end.png` | The list scrolled to its end; the queue stopped, with Start Queue's tooltip; + New Download's tooltip |
| `vpn.png` | The Downloads tab with the VPN note under the chips: "No VPN is on", VPN Settings and ✕ |
| `main-empty.png` | The list with nothing in it, Downloads the only tab |
| `search.png` | Search downloads typed: the field on the keyboard |
| `selection.png` | Long press selects; the actions sit over the button row, More opens the rest of the context menu |
| `main-menu.png` | ☰ as the same sheet on every tab (the tab tiles, then the app's menu), ☰ ▸ Tasks and Tasks ▸ Delete |
| `delete.png` | The Delete question, then "2 removed" with Undo |
| `quit.png` | The Quit question while downloads run |
| `add-sheet.png` | New Download as a bottom sheet |
| `add-links.png` | Add Links as a tab: the files found on a shared or pasted page |
| `detail.png`, `detail-info.png` | A download's own tab: the bar of segments, its commands at the bottom and the Info, Connections, Mirrors and Options tabs |
| `settings.png` | Settings as a tab, one list in groups, three phones; Notifications holds the Check for a VPN switch |
| `notification.png` | The shade with one download running, and with two folded into one notification |
| `trash.png` | Herb's DM's own Trash as a tab, and Empty Trash's question |
| `browser.png` | Browse in Edge's arrangement: the page, the address field over ‹ › Downloads [tabs] ☰ at the bottom, Found on this page floating above; the ad blocker's panel; Found on this page's sheet with ✕ on each item and Delete All; the list emptied, with Undo; the sheet after one ✕, with Undo; Delete All's tooltip |
| `browser-download.png` | A page starts a download: New Download over the page |
| `found-format.png` | A streamed video's card in Found on this page: Quality and Format, Format's menu with MP3 dimmed and why, and AAC sound chosen (no Quality) |
| `helper-formats.png` | The helper's pop-up on a tap (Herb's DM icon in the button): Quality and Download as over a stream; a whole WebM file, a tap on the dimmed MKV saying why; a picture's plain Download; Cancel and Hide; a short framed player and a too-small one (the pop-up beside, the button moving) |
| `browser-menu.png` | Browse's ☰ as a sheet: a grid of labelled icons (New Tab … Print), then the app's menu; the note after Add to Favorites; a saved page with Desktop Site on; ☰ on a blank tab |
| `history.png` | History as a tab by day, Search in it, Clear History's question, and History with nothing in it |
| `favorites.png` | Favorites, Edit Favorite, the empty list, and the note after Remove |
| `incognito.png` | A new incognito tab, browsing incognito (the strip above the field), Leave, and ☰ while incognito |
| `browser-tooltips.png` | Long-press tooltips of History's ✕, Found on this page's ✕ and Favorites' ✎ |
| `tabs.png` | Tabs: the tab button, Tabs listing every tab of the app (Downloads first, pages, Settings) with Close All and + New Tab over the button row, its Incognito section, Downloads after Close All with Undo, and “Tab closed” with Undo |
| `tabs-more.png` | An incognito tab with the tab button's tooltip, the ✕ tooltip in Tabs, and Tabs ▸ Incognito with none open |
| `tabs-modes.png` | *Proposed 2026-12-06, awaiting Herbert:* Tabs with no switch, your tabs only, Close All and + New Tab as circles; holding the tab button (violet, a tick), on Tabs and on a page's tab; incognito with none open, with the note; incognito with two open, only those |
| `tabs-modes-more.png` | *Proposed 2026-12-06, awaiting Herbert:* holding the tab button again goes back to your tabs; 13 tabs scrolled to the list's end, clear of the circles; the long-press tooltips of Close All, New Tab, Leave and New Incognito Tab |
| `find-reader.png` | Find in Page on the keyboard; Reader View with its strip; Reader View's Aa sheet; Find with no match (0 of 0) |
| `translate.png` | Translate's sheet (from, to, the one-time download), the language downloading, the page translated with Show Original |
| `long-press.png` | Long press on a link and on a picture, Android's bar for selected text, “New tab opened” with Show |
| `prompts.png` | A page's drop-down list, a confirm box, a site's sign-in box, Android's file picker |
| `prompts-more.png` | A video in full screen, “Open in Maps?”, “Save password for …?” (Not Now the default), a site asking for the location |
| `new-tab.png` | The new tab page (Favorites, Most visited), suggestions while typing, pull to reload |
| `settings-browser.png` | Settings ▸ Browser, Sign-ins with passwords, Site permissions, Delete Browsing Data |
| `settings-browser-more.png` | Search engine, unlocking Sign-ins, Edit Sign-in, Text size's slider |
| `bar-tooltips.png` | Long-press tooltips of the button row's ‹ › Downloads ☰, and of ⟳ and the shield |
| `browse-more.png` | HTTPS-Only Mode's “Secure site not available”, creating the Administrator Password at the first saved password, a link no app opens |
| `share.png` | Herb's DM in Android's Sharesheet, and the shared page opening in a new tab of Herb's DM |
| `about.png` | About, with the "as is" notice and its Licence link; Licence: the full notice and `LICENSE` |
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
  are left out. Since 2026-12-03 every screen is a tab with that bottom bar, sized to **Facebook's top bar** in his
  picture (`inspiration/facebook-top-bar-size.png`: about 20 dp icons in a 48 dp row, no frames). **Firefox for Android** (its source) for the features themselves (rows 66–95; the list is in
  `firefox-features.md`): find, reader view, translation on the phone, the long-press menus, the page prompts, saving
  passwords, site permissions, HTTPS-Only Mode and Delete Browsing Data (DNS over HTTPS is left: Android's Private DNS covers it).
- **Android itself.** From its download notifications: one per download, several folded into one, and Cancel. Android
  16 draws the notification's bar in segments, which suits the desktop's bar of segments. The Sharesheet lists an app
  by its name and icon. Material 3 supplies the filter chips and bottom sheets.

## What no app does well, so it's ours

- Mirrors on a phone: one folded line in New Download, and the Mirrors tab with Make Main Link.
- The bar of segments in the list, the Download screen and the notification.
- The Connections tab with − and +.
- Every screen of the app as a tab (his ask): Downloads as a first tab that never closes, one tab per kind for the app's own screens, each with its kind's icon in Tabs, and ☰ ending the same bottom row on every tab. No 📌 on a phone (his decision, 2026-12-02).
- The in-app browser's layout (his ask), with the desktop extension's list and uBlock Origin's count and per-site switch.
- Undo after Delete, the room under the list's end, and the Mirrors tab's Remove.
- Each browser tab keeping its own Found on this page list and count, shown in its row in Tabs, and Leave ending every incognito tab at once.
- Downloads in Edge's middle slot, Found on this page floating over the bars, one strip for a tab's mode, and one Sign-ins store for pages and downloads.

Nothing was copied: no other app's icons, text, colours or control shapes. The study's evidence is kept in
`.investigation/` (untracked).
