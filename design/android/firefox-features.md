# Firefox for Android's browser features, sorted for Browse (2026-12-03)

dunkelherzmann's request: "add all browser features from the source browser" (Firefox for Android, whose engine,
GeckoView, Browse runs on). The list is from Firefox 161.0.1's own source (its menu, settings and long-press menus) and
GeckoView's documentation; the research is in the session's notes. Each feature is in one of three groups.

## Browse has it already

- Address and search field; Back, Forward, Reload
- History, with Clear History (Firefox's History)
- Favorites (Firefox's Bookmarks)
- Incognito (Firefox's private browsing)
- Downloads: Browse hands every download to Herb's DM's list
- Blocking ads and trackers: uBlock Origin, with a switch per site (does more than Firefox's tracking protection)

## To add

**Being drawn now**
- Tabs: a switcher, New Tab, close a tab, Close All Tabs with Undo; incognito tabs; the open tabs come back after a restart

**Pages that don't work right today** (Browse has no answer for them yet)
- Drop-down lists, date and colour pickers, alerts and confirm boxes on pages, a site's sign-in box (HTTP sign-in)
- Uploading a file to a site (a page's "Choose file")
- Videos in full screen
- Links to other apps (mail, phone, maps, a store's `intent://` link) open those apps

**Firefox's ☰ menu**
- New Tab, New Incognito Tab
- Find in Page
- Desktop Site (per tab)
- Share (the page's address to another app)
- Reader View (the page's text alone, with its font settings)
- Translate (done on the phone; each language pair's model is downloaded once from Mozilla, free, no account: about
  32 MB, e.g. German→English; a pair without English goes through English and takes two, about 65 MB. Sizes from
  Mozilla's Remote Settings `translations-models` records, read 2026-12-03)
- Save as PDF and Print

**Long press on a link, picture or text**
- Link: Open in New Tab, Open in Incognito Tab, Download with Herb's DM, Copy Link, Copy Link Text, Share Link
- Picture: Open in New Tab, Download with Herb's DM, Copy Picture, Copy Picture Address, Share Picture
- Selected text: Copy, Search, Share
- A link a page opens in a new window opens in a new tab

**New tab page**
- Favorites and most-visited sites as shortcuts, instead of a blank page

**Moving around**
- Pull down to reload
- Suggestions from History and Favorites while typing an address

**Settings ▸ Browser** (a new group)
- Search engine (Google, DuckDuckGo, Bing, Startpage, Ecosia, Wikipedia)
- Text size
- Passwords: save and fill sign-ins, kept in Herb's DM's own store behind the Administrator Password (no Keychain, his
  rule)
- Site permissions: location, camera, microphone, notifications, asked per site and remembered (all refused today)
- HTTPS-Only Mode
- Delete Browsing Data (cookies and site data, cache, open tabs)

## Left out, and why

- **Mozilla account, Sync, synced tabs:** an account with an outside service; Herb's DM's data stays on the phone
- **Sponsored shortcuts and stories, weather, the football club widget, wallpapers, Pocket, Fakespot:** ads,
  outside services, or shut down
- **Summarize Page (AI), IP Protection (Mozilla's VPN), Email masks (Firefox Relay), Report Broken Site:** Mozilla's
  online services; the VPN already has its own note in Herb's DM
- **Set as default browser, Add to home screen, home-screen search widgets:** his rule is that Herb's DM doesn't
  compete with the phone's browser
- **Saved credit cards and addresses:** payment details in a download manager are a risk with no gain for downloads
- **Installing other add-ons:** Browse runs uBlock Origin and Herb's DM's own extension only; other add-ons could
  read every page and download
- **Tab groups, inactive tabs, closing tabs after a week, a choice of toolbar top or bottom (Edge's bottom one is the layout), a tab strip for tablets, shake
  gesture:** options over simplicity (his rule); one layout
- **DNS over HTTPS:** Android's own Private DNS (Settings ▸ Network) already covers every app, downloads included;
  Browse's would cover web pages only
- **Firefox Labs, remote debugging, data collection, Gecko logs, language:** developer or Mozilla-only settings; the
  app follows the phone's language
