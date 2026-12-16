// Herb's Download Manager for Chrome, Edge, Brave, Vivaldi and Firefox (SPECIFICATION.md §13): hands each new
// download to the app through native messaging (the app's `hdm`), and the browser keeps any download the app
// doesn't take: when the app isn't open, the link doesn't work for it, or the window is private. It also notes the
// videos and sounds each tab plays (§15), which the toolbar button's list (popup.js) adds to the app's queue.

// The naming rules (naming.js): loaded first by Firefox from the manifest, here by Chrome's service worker.
if (typeof nameByRule === "undefined" && typeof importScripts === "function") importScripts("naming.js");

const api = globalThis.browser ?? chrome;
const HOST = "org.herbsdownloadmanager.hdm";
// This script's own version, the same as manifest.json's (a test checks it). Edge can go on running an extension's
// old background script from its cache after the extension's files were replaced by a newer version: the page's
// button and the list then got no answer (bugs.md, 2026-11-16). The extension's pages and the page's button ask
// "hello" first, and restart the extension (fresh.js) when no answer comes or it names another version.
const SCRIPT_VERSION = "1.62";
const NAME = "Herb's Download Manager";

async function isOn() {
  const { on } = await api.storage.local.get({ on: true });
  return on && !(await steppedAside());
}

// This browser, named as the app's Settings ▸ Browser names it (§13.1, S23).
const BROWSER = /\bEdg\//.test(navigator.userAgent) ? "Edge" : /\bVivaldi\//.test(navigator.userAgent) ? "Vivaldi"
  : navigator.brave ? "Brave" : /\bFirefox\//.test(navigator.userAgent) ? "Firefox" : "Chrome";

// Take over downloads is one setting with the app's From browsers box for this browser: the app keeps it. Told the
// switch's new state (`on`), or asked for its own (the app's wins); quietly nothing when the app can't be reached.
async function syncBrowser(on) {
  const answer = await Promise.race([
    api.runtime.sendNativeMessage(HOST, { command: "browser", browser: BROWSER, ...(on === undefined ? {} : { on: on !== false }) }).catch(() => null),
    new Promise((done) => setTimeout(() => done(null), 1500)),
  ]);
  if (!answer || !answer.ok || typeof answer.on !== "boolean") return;
  const { on: kept } = await api.storage.local.get({ on: true });
  if (kept !== answer.on) {
    await api.storage.local.set({ on: answer.on });
    await showState();
  }
}

// Edge can hold two copies at once: the one from Edge Add-ons, which the app registers (§13), and one loaded unpacked
// (its manifest's key gives it the Chrome id). Both would hand over each download and add their menu and the page's
// button. While both run with their switch on, the older version steps aside, the unpacked one when they're the same.
const STORE_ID = "claljmehooppmcegokpkiffgknfdknao";
const UNPACKED_ID = "clhikpnhhffblbcgfcpebhiholmchidg";
const OTHER_COPY = { [STORE_ID]: UNPACKED_ID, [UNPACKED_ID]: STORE_ID }[api.runtime.id];
function versionOrder(a, b) {
  const x = String(a).split(".").map(Number), y = String(b).split(".").map(Number);
  for (let i = 0; i < Math.max(x.length, y.length); i++) if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) - (y[i] || 0);
  return 0;
}
let aside = { at: 0, value: false };
async function steppedAside() {
  if (!OTHER_COPY) return false;
  if (Date.now() - aside.at < 10000) return aside.value;
  const other = await Promise.race([
    api.runtime.sendMessage(OTHER_COPY, { type: "hdm-copy" }).catch(() => null),
    new Promise((done) => setTimeout(() => done(null), 1500)),
  ]);
  const order = other && other.on ? versionOrder(other.version, SCRIPT_VERSION) : -1;
  aside = { at: Date.now(), value: order > 0 || (order === 0 && api.runtime.id === UNPACKED_ID) };
  return aside.value;
}
// The other copy asks whether this one runs, and as which version (its own switch, not whether it steps aside).
if (api.runtime.onMessageExternal) {
  api.runtime.onMessageExternal.addListener((message, sender, reply) => {
    if (!OTHER_COPY || sender.id !== OTHER_COPY || !message || message.type !== "hdm-copy") return false;
    api.storage.local.get({ on: true }).then(({ on }) => reply({ version: SCRIPT_VERSION, on }));
    return true;
  });
}

async function showState() {
  const on = await isOn();
  await api.action.setBadgeText({ text: on ? "" : "off" });
  await api.action.setTitle({ title: on ? NAME : (await steppedAside()) ? `${NAME}: its other copy in this browser takes the downloads`
    : `${NAME}: the browser keeps its downloads` });
  await showBrowserDownloads();
}

// The list's second switch, for the tab's site (dunkelherzmann, 2026-12-06: "some pages I don't want it capturing anything
// from"): a site turned off (its host without "www.", kept in `offSites`) gets nothing noted in the list, no button
// on its pages, no page scan and no media in the right-click menu, and its tabs show "off" on the toolbar button.
// "Take over downloads" is apart: the browser's downloads from it still go to the app while that switch is on.
function hostOf(url) {
  try {
    return web(url) ? new URL(url).hostname.replace(/^www\./, "") : "";
  } catch {
    return "";
  }
}
const offSitesSetting = async () => (await api.storage.local.get({ offSites: [] })).offSites;
async function siteOff(url) {
  const host = hostOf(url);
  return !!host && (await offSitesSetting()).includes(host);
}
async function tabOff(tabId) {
  const tab = await api.tabs.get(tabId).catch(() => null);
  return !!tab && (await siteOff(tab.url));
}

// Sets the tab's site on or off (to the switch's own state, never flipped). Turned off, what its tabs listed goes;
// each of its tabs is told, so the page's button goes or comes back at once.
async function setSite(tabId, on) {
  const tab = await api.tabs.get(tabId).catch(() => null);
  const host = tab ? hostOf(tab.url) : "";
  if (!host) return true; // a tab with no web page has no site to turn off
  const off = (await offSitesSetting()).filter((h) => h !== host);
  if (on === false) off.push(host);
  await api.storage.local.set({ offSites: off });
  const tabs = (await api.tabs.query({}).catch(() => [])).filter((t) => hostOf(t.url) === host);
  if (!tabs.some((t) => t.id === tab.id)) tabs.push(tab);
  for (const t of tabs) {
    if (on === false) {
      await (noting = noting.then(() => setItems(t.id, [])).catch(() => {}));
      await api.storage.session.remove([`manifests-${t.id}`, `manifests-site-${t.id}`]).catch(() => {});
    }
    await api.tabs.sendMessage(t.id, { type: "site-state", off: on === false }).catch(() => {});
    await countFor(t.id).catch(() => {});
  }
  await refreshMenu().catch(() => {});
  return on !== false;
}

// "Take over downloads" is changed only by its switch: set to the switch's own state, never flipped, so a message that
// arrives twice (or from a list that showed an old state) can't turn it off.
async function setOn(on) {
  await api.storage.local.set({ on: on !== false });
  await showState();
  await syncBrowser(on !== false);
}

// The browser's own downloads panel (Chrome, Edge: `downloads.setUiOptions`) stays hidden while the app takes the
// downloads, so a download it takes goes straight to it; it shows again while the browser keeps one (the app closed,
// a private window, a page's own blob: file) until that one ends. Kept in session storage, as the background script
// can be put to sleep while a download runs.
const keptKey = "kept-downloads";
async function keptDownloads() {
  return (await api.storage.session.get({ [keptKey]: [] }))[keptKey];
}
async function showBrowserDownloads() {
  if (!api.downloads.setUiOptions || (await steppedAside())) return;
  const shown = !(await isOn()) || (await keptDownloads()).length > 0;
  await api.downloads.setUiOptions({ enabled: shown }).catch(() => {});
}
async function browserKeeps(id) {
  const kept = await keptDownloads();
  if (!kept.includes(id)) await api.storage.session.set({ [keptKey]: [...kept, id].slice(-50) });
  await showBrowserDownloads();
}
if (api.downloads.onChanged) {
  api.downloads.onChanged.addListener(async (delta) => {
    const state = delta.state && delta.state.current;
    if (state !== "complete" && state !== "interrupted") return;
    const kept = await keptDownloads();
    if (!kept.includes(delta.id)) return;
    await api.storage.session.set({ [keptKey]: kept.filter((k) => k !== delta.id) });
    await showBrowserDownloads();
  });
}

// A short sign on the button when the app didn't take a download, with the reason in its hover text.
// `left`: the browser's own download that the app turned down; its reason names the rule (§13.1).
async function tell(reason, left = false) {
  await api.action.setBadgeText({ text: "!" });
  await api.action.setTitle({ title: left ? `Left to the browser: ${reason}` : `${NAME}: the browser kept the last download. ${reason}` });
  setTimeout(async () => {
    await showState();
    const [tab] = await api.tabs.query({ active: true, currentWindow: true }).catch(() => []);
    if (tab) await countFor(tab.id);
  }, 15000);
}

const web = (url) => /^https?:/i.test(url || "");

// The cookies the browser would send with the link, as a Cookie header. `store`: the tab's or download's cookie store
// (Firefox's containers each keep their own sign-ins; Chrome and Edge have none to name), else the default one.
async function cookiesFor(url, store) {
  try {
    const all = await api.cookies.getAll(store ? { url, storeId: store } : { url });
    return all.map((c) => `${c.name}=${c.value}`).join("; ");
  } catch {
    return "";
  }
}

// The page as the browser shows it, for the app's scan: every frame's text after its scripts ran (players fill in
// their media then), each with its own cookies, and the addresses the frames already fetched. A page that can't be
// read (the browser's own pages) gives nothing, and the app reads it itself.
const SCAN_TEXT_MAX = 16 * 1024 * 1024;
function pageForScan() {
  const resources = performance.getEntriesByType("resource").map((e) => e.name).filter((n) => /^https?:/.test(n)).slice(-600);
  return { url: location.href, html: document.documentElement ? document.documentElement.outerHTML : "", resources };
}
async function pagesForScan(tabId, store) {
  let results = [];
  try {
    results = await api.scripting.executeScript({ target: { tabId, allFrames: true }, func: pageForScan });
  } catch {
    return { pages: [], resources: [] };
  }
  const pages = [];
  const resources = new Set();
  let total = 0;
  for (const r of results || []) {
    const frame = r && r.result;
    if (!frame || !web(frame.url) || !frame.html) continue;
    for (const u of frame.resources || []) resources.add(u);
    if (total + frame.html.length > SCAN_TEXT_MAX) continue;
    total += frame.html.length;
    pages.push({ url: frame.url, html: frame.html, cookies: await cookiesFor(frame.url, store) });
  }
  return { pages, resources: [...resources].slice(-1500) };
}

// Asks the app to download the link; resolves to its answer ({ok, error, message}). `extra`: queue, stream, name, and
// `store`, the cookie store of the download (else its tab's).
// Previews already made, by link (or manifest): the newest 60.
const previews = new Map();

async function send(url, referer, { store, ...extra } = {}, tabId = -1, frame = "") {
  if (!store && tabId >= 0) store = ((await api.tabs.get(tabId).catch(() => null)) || {}).cookieStoreId;
  // As the browser asks: its User-Agent and the page, which guarded streams want with every piece. When the browser
  // saw the player fetch this address, exactly what the player sent goes instead of the tab's page: its own Referer
  // and Origin, or none when it sent none (a player in an embedded frame often sends its frame's address, or nothing
  // at all, and the stream's server refuses anything else with 403). Kept with the listed item too, so a background
  // script that was put to sleep since still knows them.
  let seen = pageHeaders.get(url);
  if (!seen && tabId >= 0) {
    const item = (await itemsOf(tabId)).find((i) => i.url === url && i.asked);
    if (item) seen = item.asked;
  }
  let exact = Boolean(seen);
  // (Not for the page's button on an element in a frame of its own: that frame's address beats a guess by host.)
  if (!seen && !frame) try { seen = hostHeaders.get(`${tabId} ${new URL(url).host}`); } catch {}
  const header = (name) => seen && (seen.headers.find((h) => h.name.toLowerCase() === name) || {}).value;
  const message = {
    command: "add", urls: [url], referer: exact ? header("referer") || "" : header("referer") || frame || referer || "",
    cookies: await cookiesFor(url, store), check: true, user_agent: header("user-agent") || navigator.userAgent, ...extra,
  };
  // The Origin the player sent (none for a request to its own site); without it the app derives one from the Referer.
  if (exact) message.origin = header("origin") || "";
  // The rest of what the player sent, as it sent it: the app asks for every piece with them.
  const rest = seen && (seen.all || []).filter((h) => !/^(referer|origin|user-agent)$/i.test(h.name) && h.value !== undefined);
  if (rest && rest.length) message.headers = rest.map((h) => [h.name, h.value]);
  try {
    return await api.runtime.sendNativeMessage(HOST, message);
  } catch {
    return { ok: false, error: `${NAME} isn't set up for this browser, or isn't installed.` };
  }
}

// Pages and frames the browser asked for with a form's POST, by address, for two minutes: a download that comes from
// one stays with the browser, as the app would ask for it again with a plain GET and get the form or its login page
// in place of the file, while the browser's own copy was erased.
const posted = new Map();
if (api.webRequest && api.webRequest.onBeforeRequest) {
  api.webRequest.onBeforeRequest.addListener(
    (d) => {
      if (d.method !== "POST" || !web(d.url)) return;
      const now = Date.now();
      for (const [k, at] of posted) if (now - at > 2 * 60 * 1000) posted.delete(k);
      if (posted.size > 100) posted.delete(posted.keys().next().value);
      posted.set(d.url, now);
    },
    { urls: ["<all_urls>"], types: ["main_frame", "sub_frame"] },
  );
}

// The name the browser chose for each download (a page's download="…" among what it weighs), by id: Chrome and Edge
// settle it here, just after the download starts. The listener only notes it, so the browser goes on choosing.
const browserNames = new Map();
if (api.downloads.onDeterminingFilename) {
  api.downloads.onDeterminingFilename.addListener((item) => {
    if (item && item.filename) browserNames.set(item.id, item.filename);
    if (browserNames.size > 50) browserNames.delete(browserNames.keys().next().value);
  });
}
// A path's last part, from either kind of slash ("C:\Users\h\Downloads\a.zip" or "/home/h/a.zip").
const lastPart = (path) => String(path || "").split(/[\\/]/).pop();

api.downloads.onCreated.addListener(async (item) => {
  const url = item.finalUrl || item.url;
  if (!(await isOn())) return;
  // Another extension's download is that extension's to finish; a form's answer is the browser's (above).
  const fresh = (u) => posted.has(u) && Date.now() - posted.get(u) <= 2 * 60 * 1000;
  const fromForm = fresh(item.url) || fresh(url);
  if (item.incognito || item.state !== "in_progress" || !web(url) || item.byExtensionId || fromForm) {
    if (item.state === "in_progress") await browserKeeps(item.id);
    return;
  }
  // Paused while the app looks at the link, so neither side downloads it twice. One that finished before it could
  // pause (a small file on a fast line) stays with the browser.
  await api.downloads.pause(item.id).catch(() => {});
  const [paused] = await api.downloads.search({ id: item.id });
  // (Firefox reports a paused download as "interrupted".)
  if (!paused || paused.state === "complete") {
    await showBrowserDownloads();
    return;
  }
  // The browser's name for it goes along: Firefox gives it at once as a whole path, Chrome and Edge a moment later.
  const name = lastPart(paused.filename) || lastPart(item.filename) || lastPart(browserNames.get(item.id));
  browserNames.delete(item.id);
  // `takeover`: the app refuses a web page in this file's place, so the browser keeps its download.
  // Its browser and MIME type go too: Settings ▸ Browser's rules decide by browser, site and file type (§13.1).
  const answer = await send(url, item.referrer, { takeover: true, store: item.cookieStoreId, browser: BROWSER, ...(name ? { name } : {}), ...(item.mime ? { mime: item.mime } : {}) });
  const [now] = await api.downloads.search({ id: item.id });
  if (answer && answer.ok) {
    await api.downloads.cancel(item.id).catch(() => {});
    await api.downloads.erase({ id: item.id }).catch(() => {});
    watchRunning();
  } else {
    if (now && now.state !== "complete") {
      await browserKeeps(item.id);
      await api.downloads.resume(item.id).catch(() => {});
    }
    await tell((answer && answer.error) || `${NAME} didn't answer.`, Boolean(answer && answer.error));
  }
});

// Right-click a link: download it now with Herb's Download Manager, or add it to the queue.
// Its words are the app's, in its language (core/languages/extension-menu.*.json); English when it doesn't answer.
async function makeMenu() {
  const say = await menuWords(true);
  await api.contextMenus.removeAll();
  if (await steppedAside()) return;
  const contexts = ["link", "image", "video", "audio"];
  api.contextMenus.create({ id: "hdm-link", title: say("extension.menu.downloadNowWith", "Download Now with Herb's Download Manager"), contexts });
  api.contextMenus.create({ id: "hdm-link-queue", title: say("extension.menu.addToQueueIn", "Add to Queue in Herb's Download Manager"), contexts });
}
// `ask`: ask the app (when the menu is made); else the words it last gave, as the media part is made again on every
// tab switch and note, too often to ask each time. Kept in session storage, as the background script can sleep.
async function menuWords(ask = false) {
  const words = ask ? await appWords() : (await api.storage.session.get({ "app-words": {} }))["app-words"];
  return (key, english) => words[key] || english;
}
api.runtime.onInstalled.addListener((details) => { makeMenu(); showState(); applyPanel(); addToOpenTabs(details).catch(() => {}); syncBrowser(); watchRunning(); });

// After the extension is installed, updated or reloaded, the tabs already open still run the old copy of its page
// scripts, which can't reach it any more: the page's button turned red until the page was loaded again (bugs.md,
// 2026-11-16). The current ones are put into every frame of each open web page; the old copy steps aside.
async function addToOpenTabs(details) {
  if (!api.scripting || !["install", "update"].includes(details && details.reason)) return;
  for (const tab of await api.tabs.query({})) {
    if (!web(tab.url) || tab.discarded) continue;
    const target = { tabId: tab.id, allFrames: true };
    await api.scripting.executeScript({ target, files: ["content-main.js"], world: "MAIN", injectImmediately: true }).catch(() => {});
    await api.scripting.executeScript({ target, files: ["content.js"], injectImmediately: true }).catch(() => {});
  }
}
api.runtime.onStartup.addListener(() => { makeMenu(); showState(); applyPanel(); syncBrowser(); watchRunning(); });
// Each time the background script starts (after sleeping too): the browser's downloads panel as the switch says.
showBrowserDownloads().catch(() => {});

api.contextMenus.onClicked.addListener(async (info, tab) => {
  // A listed item's Download Now (…-now) or Add to Queue (…-queue).
  const pick = /^hdm-media-(\d+)-(now|queue)$/.exec(String(info.menuItemId));
  if (pick) {
    const chosen = menuItems[Number(pick[1])];
    if (!chosen) return;
    // The site's rule says what choosing it does; "ask" has no field here, so it adds under the rule's name.
    const rule = ruleFor(await rulesSetting(), chosen.tab.url);
    const action = (rule && rule.action) || "download";
    if (action === "copy" && chosen.item.url) {
      await api.scripting.executeScript({ target: { tabId: chosen.tab.id }, func: (t) => navigator.clipboard.writeText(t), args: [chosen.item.url] }).catch(() => {});
      return;
    }
    // The right-click menu is a request for the app: it's opened in the background when it isn't running (§13).
    const answer = await addItem(chosen.tab, chosen.item, { mp3: action === "sound", start: pick[2] === "now", open: true });
    if (!(answer && answer.ok)) await tell((answer && answer.error) || `${NAME} didn't answer.`);
    return;
  }
  if (info.menuItemId !== "hdm-link" && info.menuItemId !== "hdm-link-queue") return;
  const url = info.linkUrl || info.srcUrl;
  if (!web(url)) return;
  // The right-click menu is a request for the app: it's opened in the background when it isn't running (§13).
  const store = tab && tab.cookieStoreId;
  const answer = await send(url, info.pageUrl, info.menuItemId === "hdm-link-queue" ? { queue: true, open: true, store } : { open: true, store });
  if (!(answer && answer.ok)) await tell((answer && answer.error) || `${NAME} didn't answer.`);
});

// ---- the media a tab plays (§15) ----------------------------------------------------------------------------
//
// What each tab loaded that can be downloaded, in the order seen: stream playlists (HLS .m3u8, DASH .mpd; a master
// playlist hides the quality playlists it lists) and whole video and sound files. Stream pieces, partial ranges a
// player fetches, small files and a page's own short sounds are left out. Kept in session storage, so it survives
// the background script being put to sleep, and forgotten when the tab goes to another page or closes.

const SEGMENT = /\.(ts|m4s|m4f|cmfv|cmfa|aac)$/i;
const MEDIA_EXT = /\.(mp4|m4v|webm|mkv|mov|avi|flv|3gp|ogv|mp3|m4a|ogg|oga|opus|flac|wav)$/i;
const FETCHED_MIN = 1 << 20; // a player's own fetch of a whole file, from 1 MB
const SOUND_MIN = 64 << 10; // shorter sounds a page plays are clicks and chimes
const MAX_ITEMS = 40;

const headerOf = (d, name) => ((d.responseHeaders || []).find((h) => h.name.toLowerCase() === name) || {}).value || "";
const pathOf = (url) => url.split(/[?#]/)[0];

async function itemsOf(tabId) {
  const key = `media-${tabId}`;
  return (await api.storage.session.get({ [key]: [] }))[key];
}

async function setItems(tabId, items) {
  await api.storage.session.set({ [`media-${tabId}`]: items });
  await countFor(tabId, items);
  await refreshMenu().catch(() => {});
}

// The button's number: what the tab has to download (or "off" while the hand-over is off, or the tab's site is).
async function countFor(tabId, items) {
  if (!(await isOn())) return;
  if (await tabOff(tabId)) {
    await api.action.setBadgeText({ tabId, text: "off" }).catch(() => {});
    return;
  }
  // While the app downloads, how many run, in its blue (§13.2); else what this tab has to download.
  const { [runningKey]: running } = await api.storage.session.get({ [runningKey]: 0 });
  await badgeColor(tabId, running);
  if (running) {
    await api.action.setBadgeText({ tabId, text: String(running) }).catch(() => {});
    return;
  }
  items = items || (await itemsOf(tabId));
  const n = items.filter((i) => !i.hidden && !i.removed).length;
  await api.action.setBadgeText({ tabId, text: n ? String(n) : "" }).catch(() => {});
}

// The app's running downloads, asked for every 2 seconds while some run (and once when one is handed over, the
// browser starts and the list's Downloads is shown); kept in session storage, as the background script can sleep.
const runningKey = "running-downloads";
const APP_BLUE = "#007aff";
// The tab's own colour comes back as the browser's default one (the button's colour with no tab named).
async function badgeColor(tabId, running) {
  try {
    const color = running ? APP_BLUE : await api.action.getBadgeBackgroundColor({});
    await api.action.setBadgeBackgroundColor({ tabId, color });
  } catch {}
}
const RUNNING = ["connecting", "downloading", "finishing"];
let watching = null;
async function appDownloads() {
  try {
    return await api.runtime.sendNativeMessage(HOST, { command: "list", filter: "recent" });
  } catch {
    return { ok: false, error: `${NAME} isn't set up for this browser, or isn't installed.` };
  }
}
async function noteRunning(answer) {
  const running = answer && answer.ok ? (answer.downloads || []).filter((d) => RUNNING.includes(d.state)).length : 0;
  const { [runningKey]: was } = await api.storage.session.get({ [runningKey]: 0 });
  if (running !== was) {
    await api.storage.session.set({ [runningKey]: running });
    const [tab] = await api.tabs.query({ active: true, currentWindow: true }).catch(() => []);
    if (tab) await countFor(tab.id);
  }
  if (running && !watching) watching = setTimeout(() => { watching = null; watchRunning(); }, 2000);
  return running;
}
async function watchRunning() {
  return noteRunning(await appDownloads());
}

// What a response is: {kind: "stream" | "dash" | "video" | "audio", size}, or null.
// A file's name from its Content-Disposition (`filename*=UTF-8''…` before `filename="…"`), or "".
function dispositionName(header) {
  if (!header) return "";
  const star = /filename\*\s*=\s*([^']*)'[^']*'([^;]+)/i.exec(header);
  if (star) {
    try {
      return decodeURIComponent(star[2].trim().replace(/^"|"$/g, ""));
    } catch {
      // a broken encoding: the plain name below
    }
  }
  const plain = /filename\s*=\s*("([^"]*)"|[^;]+)/i.exec(header);
  return plain ? (plain[2] ?? plain[1]).trim() : "";
}

// An address that names a stream without saying so: a playlist API (`/api/playlist/master/`), `hls` as a part of
// its path, or `m3u8` in its query. Read once to see whether it is one (at most 20 a page).
const MAYBE_STREAM = (url) => {
  const [path, query = ""] = url.split(/[?#]/);
  const pathname = new URL(path).pathname;
  // "/m3u8/<id>", "/hls/…", "…_mpd/…": a playlist named by a path part instead of an extension.
  return /\/api\/playlist\/master\//i.test(path) || /(^|[/_.-])(hls|m3u8|mpd)([/_.-]|$)/i.test(pathname) || /m3u8/i.test(query);
};

function kindOf(d) {
  if (d.tabId < 0 || !web(d.url) || d.url.length > 8192) return null;
  // A piece of a file a player fetches by byte range in its address (Facebook's bytestart/byteend) is never a file
  // of its own: listed, it saved fragments without the file's beginning or its sound (bugs.md).
  if (/[?&](bytestart|byteend|range|byterange)=/i.test(d.url)) return null;
  if (d.statusCode && (d.statusCode < 200 || d.statusCode > 299)) return null;
  const mime = headerOf(d, "content-type").split(";")[0].trim().toLowerCase();
  const path = pathOf(d.url).toLowerCase();
  if (/\.m3u8$/.test(path) || /mpegurl/.test(mime)) return { kind: "stream", size: 0 };
  if (/\.mpd$/.test(path) || /dash\+xml/.test(mime)) return { kind: "dash", size: 0 };
  if (SEGMENT.test(path) || /^(video\/mp2t|video\/iso\.segment|audio\/iso\.segment)$/.test(mime)) return null;
  const typed = /^(video|audio)\//.test(mime) || mime === "application/ogg";
  const untyped = !mime || /^(application|binary)\/octet-stream$/.test(mime);
  const named = dispositionName(headerOf(d, "content-disposition"));
  if (!typed && !untyped && MAYBE_STREAM(d.url) && !/^(image|font)\//.test(mime) && d.type !== "media") return { kind: "stream", size: 0, maybe: true };
  if (!typed && untyped && MAYBE_STREAM(d.url) && !MEDIA_EXT.test(path) && !MEDIA_EXT.test(named)) return { kind: "stream", size: 0, maybe: true };
  if (!typed && !((MEDIA_EXT.test(path) || MEDIA_EXT.test(named)) && untyped)) return null;
  const range = headerOf(d, "content-range");
  const total = /\/\s*(\d+)\s*$/.exec(range);
  const size = total ? Number(total[1]) : d.statusCode === 206 ? 0 : Number(headerOf(d, "content-length")) || 0;
  const audio = mime.startsWith("audio/") || (!mime.startsWith("video/") && /\.(mp3|m4a|ogg|oga|opus|flac|wav)$/i.test(named || path));
  // A <video>'s or <audio>'s own file comes in ranges. So does a script's when the answer gives the whole file's size
  // (TikTok's player fetches a video in ranges, and opened from a profile it asks only for the rest of one it fetched
  // there); a range of no known size, or a small file, is a piece.
  if (d.type !== "media" && ((d.statusCode === 206 || range) && !total)) return null;
  // A short MP4 sound a script fetches is a picture's sound track (TikTok's media-audio): kept out of sight, for the
  // picture's track to be joined with (soundFor).
  if (d.type !== "media" && size < FETCHED_MIN) return mime === "audio/mp4" && size >= SOUND_MIN ? { kind: "audio", size, mime, name: named, track: true } : null;
  if (d.type === "media" && size > 0 && size < SOUND_MIN) return null;
  return { kind: audio ? "audio" : "video", size, mime, name: named };
}

// A tag's attribute, quoted or not: RESOLUTION=1920x1080, LANGUAGE="de".
const attrOf = (line, name) => (new RegExp(`[:,]${name}=("([^"]*)"|[^,]*)`).exec(line) || [])[2] ?? (new RegExp(`[:,]${name}=([^,]*)`).exec(line) || [])[1];

// A playlist's first bytes, fetched again with the site's cookies: a master playlist's quality and sound playlists
// (`urls`, to hide them from the list), its qualities (the most bits a second for each picture size, largest first,
// HDR left out when a standard version exists) and its sound languages. `null` when it isn't a playlist.
async function variantsOf(url) {
  try {
    const r = await fetchAsPage(url);
    const text = (await r.text()).slice(0, 256 * 1024);
    if (!text.trimStart().startsWith("#EXTM3U")) return null;
    const lines = text.split(/\r?\n/).map((l) => l.trim());
    const urls = [];
    const variants = [];
    const sounds = [];
    let audio = "";
    lines.forEach((l, i) => {
      // The sound's codec, as the playlist names it: MP3 (mp4a.40.34, mp4a.6B, mp4a.69) or AAC (other mp4a), for the
      // format choice (an MP3 file only when the sound already is MP3: it's never re-encoded).
      const codecs = (l.startsWith("#EXT-X-STREAM-INF") && attrOf(l, "CODECS")) || "";
      if (!audio && /mp4a\.(40\.34|6b|69)\b/i.test(codecs)) audio = "mp3";
      else if (!audio && /mp4a\./i.test(codecs)) audio = "aac";
      if (l.startsWith("#EXT-X-STREAM-INF") && lines[i + 1] && !lines[i + 1].startsWith("#")) {
        urls.push(new URL(lines[i + 1], url).href);
        const size = /^(\d+)[xX](\d+)$/.exec(attrOf(l, "RESOLUTION") || "");
        variants.push({
          lines: size ? Math.min(Number(size[1]), Number(size[2])) : 0,
          bandwidth: Number(attrOf(l, "BANDWIDTH")) || 0,
          hdr: /^(PQ|HLG)$/.test(attrOf(l, "VIDEO-RANGE") || ""),
          // H.264 or H.265 (every player opens them) is preferred to VP9 or AV1 at the same size, as the app does.
          plays: !/vp0?[89]|av01/i.test(attrOf(l, "CODECS") || ""),
        });
      }
      const uri = /^#EXT-X-MEDIA:.*URI="([^"]+)"/.exec(l);
      if (uri) urls.push(new URL(uri[1], url).href);
      const language = l.startsWith("#EXT-X-MEDIA:") && attrOf(l, "TYPE") === "AUDIO" && uri && attrOf(l, "LANGUAGE");
      if (language && !sounds.some((s) => s.language === language)) sounds.push({ language, name: attrOf(l, "NAME") || language });
    });
    const standard = variants.filter((v) => !v.hdr);
    const qualities = [];
    for (const v of (standard.length ? standard : variants).filter((v) => v.lines).sort((a, b) => b.lines - a.lines || b.plays - a.plays || b.bandwidth - a.bandwidth)) {
      if (!qualities.some((q) => q.lines === v.lines)) qualities.push({ lines: v.lines, bandwidth: v.bandwidth });
    }
    // Live: a media playlist with no end (a master's is its first quality's), read with a 5-second limit.
    const ended = (t) => /#EXT-X-ENDLIST|#EXT-X-PLAYLIST-TYPE:VOD/.test(t);
    let live = !variants.length && !ended(text);
    if (variants.length) {
      try {
        const first = await fetchAsPage(urls[0], AbortSignal.timeout(5000));
        live = !ended((await first.text()).slice(0, 256 * 1024));
      } catch {
        live = false;
      }
    }
    // A master's own text, kept with the item: Dailymotion's answers no one but its player, and only for a while
    // (bugs.md 2026-12-03), so the app may need this copy when it's added later.
    return { urls, qualities, sounds, live, audio, master: variants.length && text.length <= 16 * 1024 ? text : undefined };
  } catch {
    return { urls: [], qualities: [], sounds: [], live: false };
  }
}

// The headers the page sent for a stream's playlist or a media file, kept an hour: it is fetched again as the page
// asked for it (its tokens, its Referer and Origin), and the app downloads it so too, or a site that checks them
// answers with an error.
const pageHeaders = new Map();
const hostHeaders = new Map();
const SKIP_HEADERS = /^(cookie|host|content-length|connection|accept-encoding|sec-|priority|upgrade-insecure-requests|range)/i;
// What the app is handed to ask as the player asked (Accept, Accept-Language, Sec-Fetch-*, Sec-Ch-Ua*, its own
// tokens): servers behind Cloudflare refuse a stream's pieces to a request that doesn't look like the player's
// (bugs.md, 2026-11-11). Cookies go apart; the transfer's own lines (Host, Range, lengths) are the app's.
const FORWARD_SKIP = /^(cookie|host|content-length|connection|accept-encoding|range|if-|priority|upgrade-insecure-requests|:)/i;
const forwardable = (headers) => (headers || []).filter((h) => !FORWARD_SKIP.test(h.name));
const FORBIDDEN = /^(referer|origin|user-agent)$/i;
if (api.webRequest && api.webRequest.onSendHeaders) {
  const spec = ["requestHeaders"];
  // Chrome hides Referer and Origin from extensions unless asked with "extraHeaders"; Firefox has no such option.
  if (api.webRequest.OnSendHeadersOptions && api.webRequest.OnSendHeadersOptions.EXTRA_HEADERS) spec.push("extraHeaders");
  api.webRequest.onSendHeaders.addListener(
    (d) => {
      if (d.tabId < 0 || !web(d.url)) return;
      const path = pathOf(d.url).toLowerCase();
      // The last headers each host was asked with in this tab: a stream whose own address the browser didn't see
      // asked (found by a scan, or by its type only) goes with its player's headers all the same.
      try {
        hostHeaders.delete(`${d.tabId} ${new URL(d.url).host}`);
        hostHeaders.set(`${d.tabId} ${new URL(d.url).host}`, { headers: (d.requestHeaders || []).filter((h) => !SKIP_HEADERS.test(h.name)), all: forwardable(d.requestHeaders) });
      } catch {}
      if (hostHeaders.size > 300) hostHeaders.delete(hostHeaders.keys().next().value);
      if (!/\.(m3u8|mpd)$/.test(path) && !MAYBE_STREAM(d.url) && d.type !== "media") return;
      const now = Date.now();
      for (const [k, v] of pageHeaders) if (now - v.at > 60 * 60 * 1000) pageHeaders.delete(k);
      if (pageHeaders.size > 500) pageHeaders.delete(pageHeaders.keys().next().value);
      pageHeaders.set(d.url, { at: now, headers: (d.requestHeaders || []).filter((h) => !SKIP_HEADERS.test(h.name)), all: forwardable(d.requestHeaders) });
    },
    { urls: ["<all_urls>"], types: ["xmlhttprequest", "media", "other"] },
    spec,
  );
}

// Fetches a playlist with the site's cookies and the headers its page sent for it. Headers a script may set go with
// the request; Referer, Origin and User-Agent, which it may not, are set by a browser rule for this one address,
// taken away again after.
let ruleId = 9000;
async function fetchAsPage(url, signal) {
  const kept = pageHeaders.get(url);
  const headers = {};
  const forced = [];
  for (const h of (kept && kept.headers) || []) {
    if (FORBIDDEN.test(h.name)) forced.push({ header: h.name, operation: "set", value: h.value });
    else headers[h.name] = h.value;
  }
  const dnr = api.declarativeNetRequest;
  const id = (ruleId = ruleId >= 9999 ? 9000 : ruleId + 1);
  if (forced.length && dnr && dnr.updateSessionRules) {
    await dnr.updateSessionRules({
      removeRuleIds: [id],
      addRules: [{ id, priority: 1, action: { type: "modifyHeaders", requestHeaders: forced },
                   condition: { urlFilter: `|${url}|`, resourceTypes: ["xmlhttprequest"] } }],
    }).catch(() => {});
  }
  try {
    return await fetch(url, { credentials: "include", headers, signal });
  } finally {
    if (forced.length && dnr && dnr.updateSessionRules) await dnr.updateSessionRules({ removeRuleIds: [id] }).catch(() => {});
  }
}

// ---- The button on a page's sounds, pictures and videos (§15) ----------------------------------------------------
//
// content.js puts a small Herb's DM button in the corner of the file under the pointer (a sound, picture, video,
// embedded document or link to a file); a click downloads that file. A file it plays from its own address is added as it is. A video played through
// a blob: address (a stream, or a file fetched by a script, as TikTok's) is matched against what the tab fetched: a
// file by its length (within half a second; the closest wins) and picture size, read from its index in its first
// 512 KB with the page's cookies; a video in the page's own data by its length; else the tab's stream.

// Fetches `url` as its page would (the site's cookies and the page as Referer, set by a browser rule for this one
// address, as a server like TikTok's refuses a file to anyone without its cookie).
async function fetchForPage(url, page, init = {}, store) {
  const forced = [];
  const cookies = await cookiesFor(url, store);
  if (cookies) forced.push({ header: "cookie", operation: "set", value: cookies });
  if (page) forced.push({ header: "referer", operation: "set", value: page });
  const dnr = api.declarativeNetRequest;
  const id = (ruleId = ruleId >= 9999 ? 9000 : ruleId + 1);
  if (forced.length && dnr && dnr.updateSessionRules) {
    await dnr.updateSessionRules({
      removeRuleIds: [id],
      addRules: [{ id, priority: 1, action: { type: "modifyHeaders", requestHeaders: forced },
                   condition: { urlFilter: `|${url}|`, resourceTypes: ["xmlhttprequest"] } }],
    }).catch(() => {});
  }
  try {
    return await fetch(url, init);
  } finally {
    if (forced.length && dnr && dnr.updateSessionRules) await dnr.updateSessionRules({ removeRuleIds: [id] }).catch(() => {});
  }
}

// A preview in the list (a <video> or <img> in the extension's own page, or its fetch of a video's start) asks for the
// file as its page would, for two minutes: the rule stays while the browser reads the picture and length.
let mediaRuleId = 10000;
async function mediaAccess(url, page) {
  const dnr = api.declarativeNetRequest;
  if (!web(url) || !dnr || !dnr.updateSessionRules) return;
  const forced = [];
  // The list asks for its own tab's page: that tab's cookie store (the active one first, for a page open twice).
  const tabs = (await api.tabs.query({}).catch(() => [])).filter((t) => t.url === page).sort((a, b) => Number(!!b.active) - Number(!!a.active));
  const cookies = await cookiesFor(url, tabs.length ? tabs[0].cookieStoreId : undefined);
  if (cookies) forced.push({ header: "cookie", operation: "set", value: cookies });
  if (page && web(page)) forced.push({ header: "referer", operation: "set", value: page });
  if (!forced.length) return;
  const id = (mediaRuleId = mediaRuleId >= 10099 ? 10000 : mediaRuleId + 1);
  await dnr.updateSessionRules({
    removeRuleIds: [id],
    addRules: [{ id, priority: 1, action: { type: "modifyHeaders", requestHeaders: forced },
                 condition: { urlFilter: `|${url}|`, resourceTypes: ["media", "image", "xmlhttprequest"] } }],
  }).catch(() => {});
  const timer = setTimeout(() => dnr.updateSessionRules({ removeRuleIds: [id] }).catch(() => {}), 120000);
  // (In the tests' Node, the timer mustn't keep the run alive.)
  if (timer && timer.unref) timer.unref();
}

// An MP4 file's length and picture size, from its index when it comes first (as a player wants it): null when the
// first 512 KB don't hold it.
async function fileFacts(url, page, store) {
  let bytes;
  try {
    const r = await fetchForPage(url, page, { headers: { Range: "bytes=0-524287" }, signal: AbortSignal.timeout(8000) }, store);
    if (!r.ok) return null;
    bytes = new Uint8Array(await r.arrayBuffer());
  } catch {
    return null;
  }
  return mp4Facts(bytes);
}

function mp4Facts(b) {
  const u32 = (i) => ((b[i] << 24) >>> 0) + (b[i + 1] << 16) + (b[i + 2] << 8) + b[i + 3];
  const type = (i) => String.fromCharCode(b[i + 4], b[i + 5], b[i + 6], b[i + 7]);
  // The boxes from `from` to `to`: [type, start of contents, end].
  const boxes = (from, to) => {
    const out = [];
    for (let i = from; i + 8 <= to;) {
      let size = u32(i);
      let head = 8;
      if (size === 1) {
        size = u32(i + 8) * 2 ** 32 + u32(i + 12);
        head = 16;
      } else if (size === 0) size = to - i;
      if (size < head) break;
      out.push([type(i), i + head, Math.min(i + size, to)]);
      i += size;
    }
    return out;
  };
  const top = boxes(0, b.length);
  const moov = top.find(([t, , end]) => t === "moov" && end <= b.length);
  if (!moov) return null;
  const inside = boxes(moov[1], moov[2]);
  const mvhd = inside.find(([t]) => t === "mvhd");
  if (!mvhd) return null;
  const at = mvhd[1];
  const v1 = b[at] === 1;
  const scale = u32(at + (v1 ? 20 : 12));
  const duration = v1 ? u32(at + 24) * 2 ** 32 + u32(at + 28) : u32(at + 16);
  let width = 0;
  let height = 0;
  let sound = false;
  for (const [t, start, end] of inside) {
    if (t !== "trak") continue;
    const tkhd = boxes(start, end).find(([k]) => k === "tkhd");
    if (!tkhd) continue;
    // Its last two fields: the picture's width and height (16.16 fixed point); a sound track's are 0.
    const w = u32(tkhd[2] - 8) >>> 16;
    const h = u32(tkhd[2] - 4) >>> 16;
    if (w && h && !width) {
      width = w;
      height = h;
    } else if (!w && !h) sound = true;
  }
  if (!scale) return null;
  const facts = { seconds: duration / scale, width, height, sound };
  // A track as a DASH player fetches it (fragments, their index right after the moov): where its init section and
  // index lie, for a manifest of it (soundFor).
  const sidx = top.find(([t]) => t === "sidx");
  if (sidx && sidx[2] <= b.length && sidx[1] - 8 === moov[2]) {
    facts.init = [0, moov[2] - 1];
    facts.index = [moov[2], sidx[2] - 1];
  }
  return facts;
}

// Files' lengths and picture sizes (`mp4Facts`), by address; null when unknown.
const factsOf = new Map();

const STREAMED = ["stream", "dash", "page-dash", "youtube"];

// `itemForPlayer`'s answer for a player with no length yet on a page of several streams: nothing tells which it plays.
const UNSURE = Object.freeze({ unsure: true });

// The listed item an element of the page plays (`player`: {src, kind, seconds, live, width, height}), or null; UNSURE when
// several streams could be it and the player hasn't loaded its length.
async function itemForPlayer(tab, player, frame = null) {
  const src = player.src || "";
  // A picture the page holds at its own blob: address (WhatsApp's status pictures): the page's copy.
  if (/^blob:/.test(src) && player.kind === "image") return player.blob && player.blob.size > 0 ? pageCopyOf(tab, player, frame) : null;
  if (web(src)) {
    // Its own address: a file as it is (a picture, a sound, a video), named by its link.
    const known = (await itemsOf(tab.id)).find((i) => i.url === src);
    return known || { url: src, kind: player.kind, size: 0, seen: Date.now(), hidden: false };
  }
  // Only a video or sound plays from a blob: address it got from the tab's fetches.
  if (player.kind !== "video" && player.kind !== "audio") return null;
  // YouTube's player: the video its page plays, streamed by the page itself.
  const youtube = await youTubeItem(tab, frame);
  if (youtube) return youtube;
  const page = web(tab.url) ? tab.url : "";
  const items = await listed(tab.id, tab, await orderSetting());
  // What the list shows, then the files carried from the site's last page in this tab.
  const carried = (await itemsOf(tab.id)).filter((i) => i.carried && !i.removed);
  const files = [...items, ...carried].filter((i) => (i.kind === "video" || i.kind === "audio") && i.url);
  const unknown = files.filter((f) => !factsOf.has(f.url));
  await Promise.all(unknown.map(async (f) => factsOf.set(f.url, await fileFacts(f.url, page, tab.cookieStoreId))));
  while (factsOf.size > 200) factsOf.delete(factsOf.keys().next().value);
  const close = (a, b) => a > 0 && b > 0 && Math.abs(a - b) < 0.5;
  const same = files.filter((f) => {
    const facts = factsOf.get(f.url);
    return facts && close(facts.seconds, player.seconds)
      && (!player.width || !facts.width || (facts.width === player.width && facts.height === player.height));
  });
  // The closest in length (a player's own length runs a little over its file's: 10.20 s for 10.08), then the newest.
  const off = (f) => Math.abs(factsOf.get(f.url).seconds - player.seconds);
  const file = same.sort((a, b) => off(a) - off(b) || (b.seen || 0) - (a.seen || 0))[0];
  if (file) return (await soundFor(tab, file, page)) || file;
  // A whole file the page holds itself (content.js read its size): the page's copy, sent to the app by the page. A
  // video WhatsApp Web decrypted is only there: what the tab fetched is encrypted.
  if (player.blob && player.blob.size > 0) {
    return { kind: player.kind, pageFile: true, src: player.src, url: "", size: player.blob.size, mime: player.blob.type || "",
             seconds: player.seconds || 0, frameId: frame && frame.id ? frame.id : 0, seen: Date.now(), hidden: false };
  }
  const streams = items.filter((i) => STREAMED.includes(i.kind));
  const near = (i) => Math.abs((i.seconds || 0) - player.seconds);
  // A video in the page's data whose post or story the page names (its address, or the links around the video):
  // that one (the closest in length when the post holds several).
  const hints = (player.hints || []).map(String);
  const named = streams.filter((i) => i.kind === "page-dash" && (i.ids || []).some((id) => hints.includes(id)));
  if (named.length) return named.sort((a, b) => (player.seconds ? near(a) - near(b) : 0))[0];
  // Else one with this length (within 1.5 s; a page with several players, the Vimeo guides of 0:27 to 3:24 saved the
  // first one listed whichever was pressed, 2026-12-04), else the stream the list shows first. Never a live one for a
  // video with a length: a feed's live preview isn't the video pressed (TikTok's For You). A player with no length yet
  // on a page of several streams is asked to play first: the first listed was the guide's background clip (2026-12-07).
  // A live player (endless, so 0 s too) takes the live stream listed first.
  const live = player.live ? streams.find((i) => i.live) : null;
  if (live) return live;
  if (!player.seconds && !player.live && streams.length > 1) return UNSURE;
  const timed = player.seconds ? streams.filter((i) => i.seconds > 0 && near(i) < 1.5).sort((a, b) => near(a) - near(b)) : [];
  return timed[0] || streams.find((i) => (i.kind !== "page-dash" || !player.seconds) && !(i.live && player.seconds)) || null;
}

// A picture-only track (TikTok's media-video) with the sound track of its length the tab fetched (its media-audio,
// kept out of sight): one item, handed to the app as a DASH manifest of the two, which it downloads and joins. null
// when it has its sound, or none of its length was fetched.
async function soundFor(tab, file, page) {
  const facts = factsOf.get(file.url);
  if (!facts || facts.sound || !facts.width || !facts.index) return null;
  const sounds = (await itemsOf(tab.id)).filter((i) => i.kind === "audio" && i.url && !i.removed);
  await Promise.all(sounds.filter((s) => !factsOf.has(s.url)).map(async (s) => factsOf.set(s.url, await fileFacts(s.url, page, tab.cookieStoreId))));
  const off = (s) => Math.abs(factsOf.get(s.url).seconds - facts.seconds);
  const sound = sounds
    .filter((s) => { const f = factsOf.get(s.url); return f && f.sound && !f.width && f.index && off(s) < 0.5; })
    .sort((a, b) => off(a) - off(b) || Math.abs((a.seen || 0) - (file.seen || 0)) - Math.abs((b.seen || 0) - (file.seen || 0)))[0];
  if (!sound) return null;
  const xml = (text) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
  const rep = (kind, item, f) => {
    const bits = f.seconds > 0 && item.size > 0 ? Math.round((item.size * 8) / f.seconds) : 1;
    const size = f.width ? ` width="${f.width}" height="${f.height}"` : "";
    return `<AdaptationSet contentType="${kind}" mimeType="${kind}/mp4"><Representation id="${kind}" bandwidth="${bits}"${size}>`
      + `<BaseURL>${xml(item.url)}</BaseURL><SegmentBase indexRange="${f.index[0]}-${f.index[1]}"><Initialization range="${f.init[0]}-${f.init[1]}"/></SegmentBase>`
      + "</Representation></AdaptationSet>";
  };
  const manifest = `<?xml version="1.0" encoding="UTF-8"?><MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" profiles="urn:mpeg:dash:profile:isoff-on-demand:2011" mediaPresentationDuration="PT${facts.seconds.toFixed(3)}S">`
    + `<Period>${rep("video", file, facts)}${rep("audio", sound, factsOf.get(sound.url))}</Period></MPD>`;
  return { ...file, kind: "page-dash", manifest, size: file.size + sound.size, seconds: facts.seconds };
}

// The page's own copy of what plays at `player.src` (content.js read its size: `player.blob`), sent by the page.
function pageCopyOf(tab, player, frame) {
  return { kind: player.kind, pageFile: true, src: player.src, url: "", size: player.blob.size, mime: player.blob.type || "",
           seconds: player.seconds || 0, frameId: frame && frame.id ? frame.id : 0, seen: Date.now(), hidden: false,
           name: player.kind === "image" ? pictureName(tab, player.blob.type) : undefined };
}

// A picture the page holds itself, named after its page and its type ("Status.jpg").
function pictureName(tab, type) {
  const ext = { "image/jpeg": "jpg", "image/png": "png", "image/webp": "webp", "image/gif": "gif", "image/avif": "avif" }[type] || "jpg";
  return `${cleanName((tab && tab.title) || "Picture")}.${ext}`;
}

// How many addresses each tab had read to see whether they're streams (MAYBE_STREAM), at most 20.
const probes = new Map();

// A DASH page's own pieces: on a page that plays a DASH stream, files under 20 MB are left out.
const DASH_PIECE = 20 << 20;
const pieceOfDash = (i) => (i.kind === "video" || i.kind === "audio") && i.size > 0 && i.size < DASH_PIECE;

let noting = Promise.resolve();
function note(d, found) {
  // One at a time: two answers at once would both read the old list.
  noting = noting.then(async () => {
    if (await tabOff(d.tabId)) return;
    const items = await itemsOf(d.tabId);
    const known = items.find((i) => i.url === d.url);
    if (known) {
      // Carried from the last page and fetched again on this one: this page's own.
      if (known.carried) {
        delete known.carried;
        known.hidden = Boolean(found.track);
        await setItems(d.tabId, items);
      }
      return;
    }
    if (found.maybe) {
      const n = probes.get(d.tabId) || 0;
      if (n >= 20) return;
      probes.set(d.tabId, n + 1);
    }
    const item = { url: d.url, kind: found.kind, size: found.size || 0, mime: found.mime || "", hidden: false, seen: Date.now() };
    // What the browser sent for it, kept with it: a background script put to sleep forgets pageHeaders (send()).
    const asked = pageHeaders.get(d.url);
    if (asked) item.asked = { headers: asked.all || asked.headers, all: asked.all || [] };
    if (found.name) item.name = found.name;
    if (found.seconds) item.seconds = found.seconds;
    if (found.track) item.hidden = true;
    const dashPage = found.kind === "dash" || items.some((i) => i.kind === "dash");
    if (dashPage && pieceOfDash(item)) item.hidden = true;
    if (found.kind === "dash") for (const i of items) if (pieceOfDash(i)) i.hidden = true;
    if (found.kind === "stream") {
      const found = await variantsOf(d.url);
      if (found === null) return; // not a playlist after all
      const variants = found.urls;
      // A quality playlist of a master already listed is part of it; a master hides the ones seen before it.
      if (items.some((i) => (i.variants || []).includes(d.url))) item.hidden = true;
      item.variants = variants;
      item.qualities = found.qualities;
      item.sounds = found.sounds;
      if (found.audio) item.audio = found.audio;
      item.live = found.live;
      if (found.master) item.master = found.master;
      for (const i of items) if (variants.includes(i.url)) i.hidden = true;
    }
    items.push(item);
    // The masters' texts on the newest 5 only: session storage is small, and a tab may list many.
    let kept = 0;
    for (const i of [...items].reverse()) if (i.master && ++kept > 5) delete i.master;
    await setItems(d.tabId, items.slice(-MAX_ITEMS));
  }).catch(() => {});
}

// Vimeo's player (player.vimeo.com, mostly framed by another site's page) plays from a playlist of its own
// (`…/playlist.json`, DASH written as JSON), which neither the app nor a browser reads. The same player's settings
// (`playerConfig` in its frame) name the video's HLS playlist too, picture and sound in one master, and its length:
// that is listed, once the player's frame has loaded (before it plays) and when it reads its playlist.
const VIMEO_PLAYLIST = /^https:\/\/[^/?#]+\.vimeocdn\.com\/[^?#]*\/playlist\.json([?#]|$)/i;
const VIMEO_PLAYER = /^https:\/\/player\.vimeo\.com\/video\/\d+/i;
const vimeoAsked = new Set();
function vimeoHls() {
  try {
    const config = globalThis.playerConfig;
    const files = config.request.files.hls;
    const cdns = files.cdns || {};
    const cdn = cdns[files.default_cdn] || Object.values(cdns)[0];
    return { url: (cdn && cdn.url) || "", seconds: Number(config.video && config.video.duration) || 0 };
  } catch {
    return null;
  }
}
async function vimeoStream(tabId, frameId, key, tries = 1) {
  key = `${tabId} ${frameId} ${key}`;
  if (vimeoAsked.has(key)) return;
  vimeoAsked.add(key);
  if (vimeoAsked.size > 200) vimeoAsked.delete(vimeoAsked.values().next().value);
  for (let i = 0; i < tries; i++) {
    // (Its settings come with its page's text: a frame still loading has none yet.)
    if (i) await new Promise((r) => setTimeout(r, 1000));
    const [result] = await api.scripting.executeScript({ target: { tabId, frameIds: [frameId] }, world: "MAIN", func: vimeoHls }).catch(() => []);
    const found = result && result.result;
    if (found && typeof found.url === "string" && /^https:\/\/[^/?#]+\.vimeocdn\.com\//i.test(found.url)) {
      note({ tabId, frameId, url: found.url }, { kind: "stream", size: 0, seconds: found.seconds > 0 ? found.seconds : undefined });
      return;
    }
  }
}
if (api.webRequest && api.webRequest.onCompleted) {
  api.webRequest.onCompleted.addListener(
    (d) => {
      if (d.tabId >= 0 && d.frameId > 0 && VIMEO_PLAYER.test(d.url)) vimeoStream(d.tabId, d.frameId, pathOf(d.url), 5).catch(() => {});
    },
    { urls: ["https://player.vimeo.com/video/*"], types: ["sub_frame"] },
  );
}

if (api.webRequest && api.webRequest.onResponseStarted) {
  api.webRequest.onResponseStarted.addListener(
    (d) => {
      const found = kindOf(d);
      if (found) note(d, found);
      else if (d.tabId >= 0 && VIMEO_PLAYLIST.test(d.url)) vimeoStream(d.tabId, d.frameId || 0, "playlist").catch(() => {});
    },
    { urls: ["<all_urls>"], types: ["xmlhttprequest", "media", "other"] },
    ["responseHeaders"],
  );
}
api.tabs.onRemoved.addListener((id) => {
  probes.delete(id);
  api.storage.session.remove([`media-${id}`, `removed-${id}`, `manifests-${id}`, `manifests-site-${id}`, `page-${id}`]).catch(() => {});
});
// The same page at a tidied address: only query parameters taken off, or its #part changed. TikTok drops
// `&sender_device=pc` from a video's address a moment after its player fetched the video, which emptied the list and
// left its button nothing to download (dunkelherzmann, 2026-12-06). A parameter added or changed (YouTube's ?v=), or a #/ route,
// is another page.
function samePage(before, now) {
  try {
    const a = new URL(before);
    const b = new URL(now);
    if (a.origin !== b.origin || a.pathname !== b.pathname) return false;
    // A #part that is a route of the page's own (#/video/2) names another page.
    if (a.hash !== b.hash && (a.hash.startsWith("#/") || b.hash.startsWith("#/"))) return false;
    for (const key of new Set(b.searchParams.keys())) {
      if (String(a.searchParams.getAll(key)) !== String(b.searchParams.getAll(key))) return false;
    }
    return true;
  } catch {
    return false;
  }
}
// Another page in the tab: what the last one played goes. Manifests from the page's data replies stay while the tab
// stays on the same site: a site that changes its address as you move on (Instagram's stories, one address each)
// received the next ones' before they show.
api.tabs.onUpdated.addListener((id, change) => {
  if (change.url) {
    // The address it was at is kept with the tab, as a background script put to sleep forgets.
    const at = `page-${id}`;
    noting = noting.then(async () => {
      const before = (await api.storage.session.get({ [at]: "" }))[at];
      await api.storage.session.set({ [at]: change.url });
      if (samePage(before, change.url)) return;
      probes.delete(id);
      // Another page of the same site may play what the last one fetched: TikTok's player, moving from a profile to
      // one of its videos, plays the file it fetched there and fetches nothing again (dunkelherzmann, 2026-12-06). Its video
      // and sound files stay, out of sight, for the page's button only.
      let carried = [];
      try {
        if (before && new URL(before).origin === new URL(change.url).origin) {
          // Only what this page fetched itself: a file it got carried was the last page's, and carried again it could
          // stand for a later video of nearly the same length that isn't listed (bugs.d/fix-tiktok-ranges.md).
          carried = (await itemsOf(id)).filter((i) => (i.kind === "video" || i.kind === "audio") && i.url && !i.removed && !i.carried)
            .map((i) => ({ ...i, hidden: true, carried: true })).slice(-MAX_ITEMS);
        }
      } catch {
        // an address that isn't one
      }
      await setItems(id, carried);
      await api.storage.session.remove(`removed-${id}`);
    }).catch(() => {});
    keeping = keeping.then(async () => {
      const key = `manifests-site-${id}`;
      const site = (await api.storage.session.get({ [key]: "" }))[key];
      if (site !== siteOf(change.url)) await api.storage.session.remove([`manifests-${id}`, key]);
    }).catch(() => {});
  }
});
api.tabs.onActivated.addListener(({ tabId }) => {
  countFor(tabId).catch(() => {});
  refreshMenu().catch(() => {});
});

// DASH manifests a page carries in its data instead of loading them (Facebook's reels: "dash_manifest" in the page's
// JSON; Instagram's first stories): read from the tab's scripts when the list opens, each listed once as a video with
// its sound. Each comes with the ids of the post or story that holds it (its `pk`, `id` and `code`), which the page's
// address or links name, so the page's button can tell apart videos of the same length.
function manifestsInPage() {
  const found = [];
  const seen = new Set();
  const keep = (xml, ids = []) => {
    const text = xml.trim();
    if (!text.includes("<MPD") || text.length > 2 * 1024 * 1024) return;
    const key = text.replace(/\s+/g, "").slice(0, 4000);
    if (seen.has(key)) return;
    seen.add(key);
    found.push({ xml: text, ids });
  };
  const idsOf = (o) => [o.pk, o.id, o.code].filter((v) => typeof v === "string" || typeof v === "number").flatMap((v) => [String(v), String(v).split("_")[0]]);
  // Every object holding a manifest, with its own ids and those of the objects around it (a carousel's post).
  const walk = (o, depth, around = []) => {
    if (!o || typeof o !== "object" || depth > 80 || found.length >= 30) return;
    const ids = Array.isArray(o) ? around : [...idsOf(o), ...around];
    for (const v of Array.isArray(o) ? o : Object.values(o)) {
      if (typeof v === "string" && v.includes("<MPD")) keep(v, ids);
      else if (v && typeof v === "object") walk(v, depth + 1, ids);
    }
  };
  for (const script of document.scripts) {
    const t = script.textContent || "";
    if (!t.includes("MPD")) continue;
    try {
      walk(JSON.parse(t), 0);
      continue;
    } catch {}
    // In a script's text: a string holding the manifest, its < written as \u003C (or \u003c).
    for (const m of t.matchAll(/"((?:[^"\\]|\\.)*?(?:\\u003[cC]|<)MPD(?:[^"\\]|\\.)*?)"/g)) {
      try { keep(JSON.parse(`"${m[1]}"`)); } catch {}
    }
    // As it is.
    for (const m of t.matchAll(/<\?xml[^>]*>\s*<MPD[\s\S]*?<\/MPD>|<MPD[\s\S]*?<\/MPD>/g)) keep(m[0]);
    if (found.length >= 30) break;
  }
  return found;
}

// A manifest as kept: its text and the ids of what holds it (a bare text has none).
const entryOf = (m) => (typeof m === "string" ? { xml: m, ids: [] } : m && typeof m.xml === "string" ? { xml: m.xml, ids: (m.ids || []).map(String) } : null);

// What a manifest says about the video: its length and best picture.
function describeManifest(xml) {
  const duration = /mediaPresentationDuration="PT(?:(\d+)H)?(?:(\d+)M)?(?:([\d.]+)S)?"/.exec(xml);
  const seconds = duration ? (Number(duration[1] || 0) * 3600 + Number(duration[2] || 0) * 60 + Number(duration[3] || 0)) : 0;
  const heights = [...xml.matchAll(/<Representation[^>]*\sheight="(\d+)"/g)].map((m) => Number(m[1]));
  const widths = [...xml.matchAll(/<Representation[^>]*\swidth="(\d+)"/g)].map((m) => Number(m[1]));
  const best = heights.length ? Math.max(...heights.map((h, i) => Math.min(h, widths[i] || h))) : 0;
  return { seconds, quality: best ? `${best}p` : "", sound: /contentType="audio"|mimeType="audio\//.test(xml), protected: /<ContentProtection/.test(xml) };
}

// Manifests a page received in its data replies (a feed's reels, the next stories), kept for the tab until it shows
// another site: the newest 30, at most 4 MB in all.
async function keptManifests(tabId) {
  const key = `manifests-${tabId}`;
  return (await api.storage.session.get({ [key]: [] }))[key].map(entryOf).filter(Boolean);
}
let keeping = Promise.resolve();
function keepManifests(tabId, manifests, url = "") {
  keeping = keeping.then(async () => {
    if (await siteOff(url)) return;
    const siteKey = `manifests-site-${tabId}`;
    const site = siteOf(url);
    if ((await api.storage.session.get({ [siteKey]: "" }))[siteKey] !== site) {
      await api.storage.session.set({ [`manifests-${tabId}`]: [], [siteKey]: site });
    }
    const kept = await keptManifests(tabId);
    const keys = new Set(kept.map((e) => manifestKey(e.xml)));
    for (const e of manifests.map(entryOf)) {
      if (!e || !e.xml.includes("<MPD") || e.xml.length > 2 * 1024 * 1024 || keys.has(manifestKey(e.xml))) continue;
      keys.add(manifestKey(e.xml));
      kept.push(e);
    }
    let list = kept.slice(-30);
    while (list.length > 1 && list.reduce((n, e) => n + e.xml.length, 0) > 4 * 1024 * 1024) list = list.slice(1);
    await api.storage.session.set({ [`manifests-${tabId}`]: list });
    await countFor(tabId).catch(() => {});
  }).catch(() => {});
  return keeping;
}

async function pageManifests(tabId) {
  try {
    const [result] = await api.scripting.executeScript({ target: { tabId }, func: manifestsInPage });
    return ((result && result.result) || []).map(entryOf).filter(Boolean);
  } catch {
    return []; // a page the extension may not read (the browser's own pages)
  }
}

// A file name for an item: a stream after its page, a file after its link (or its page, when the link's name says
// nothing).
function nameFor(item, title) {
  const page = (title || "").trim() || "Video";
  if (item.kind === "youtube") return `${item.title || page}.mp4`;
  if (["stream", "dash", "page-dash"].includes(item.kind)) return `${page}.mp4`;
  // A picture or another file: the app names it from its link (and the server's own name).
  if (item.kind !== "video" && item.kind !== "audio") return null;
  const last = decodeURIComponent(pathOf(item.url).split("/").pop() || "");
  if (MEDIA_EXT.test(last)) return null; // the app names it from the link
  return `${page}.${extensionFor(item)}`;
}

// The extension's own texts in the app's language (the helper's button and its pop-up), asked of the app
// at most once a minute, as its language can change; none (English) when it doesn't answer. On Android the app answers
// in the same process, so it's asked every time: a minute's copy showed the last language's buttons beside the new
// one's reason after a change (2026-12-04).
let wordsAsked = null;
async function appWords() {
  const phone = typeof navigator === "object" && /Android/.test(navigator.userAgent || "");
  if (!phone && wordsAsked && Date.now() - wordsAsked.at < 60000) return wordsAsked.words;
  let words = null;
  try {
    const answer = await api.runtime.sendNativeMessage(HOST, { command: "words" });
    if (answer && answer.ok && answer.words && Object.keys(answer.words).length) words = answer.words;
  } catch {}
  const before = (await api.storage.session.get({ "app-words": null }).catch(() => ({})))["app-words"];
  // No answer (hdm missing or failing): the words the app last gave stay, so the list doesn't turn English.
  if (!words) {
    words = before || {};
    wordsAsked = { at: Date.now(), words };
    return words;
  }
  wordsAsked = { at: Date.now(), words };
  // The right-click menu is made again when they changed (the app's language, or the app answering at last).
  await api.storage.session.set({ "app-words": words }).catch(() => {});
  if (before && JSON.stringify(before) !== JSON.stringify(words)) makeMenu().then(refreshMenu).catch(() => {});
  return words;
}

// The popup's questions.
api.runtime.onMessage.addListener((message, sender, reply) => {
  (async () => {
    if (message.type === "hello") {
      // The page's button asks too: `off` while its tab's site is turned off.
      reply({ script: SCRIPT_VERSION, aside: await steppedAside(), ...(sender.tab ? { off: await siteOff(sender.tab.url) } : {}) });
    } else if (message.type === "words") {
      reply({ words: await appWords() });
    } else if (message.type === "state") {
      if (message.sync) await syncBrowser();
      const tab = await api.tabs.get(message.tabId).catch(() => null);
      const order = await orderSetting();
      const rule = tab ? ruleFor(await rulesSetting(), tab.url) : null;
      reply({ on: await isOn(), aside: await steppedAside(), items: await listed(message.tabId, tab, order), order, panel: await panelSetting(), panelOffered: !!api.sidePanel,
              minSize: await minSizeSetting(), gone: (await removedOf(message.tabId)).filter((k) => /^https?:/.test(k)),
              action: (rule && rule.action) || "download", site: tab ? hostOf(tab.url) : "", siteOn: !(tab && (await siteOff(tab.url))) });
    } else if (message.type === "name") {
      // The name an item would get, for "Ask for a name first".
      const tab = await api.tabs.get(message.tabId).catch(() => null);
      const rule = tab ? ruleFor(await rulesSetting(), tab.url) : null;
      const item = message.item;
      const last = decodeURIComponent(pathOf(item.url || "").split("/").pop() || "");
      reply({ name: rule ? await ruleName(rule, item, tab) : item.name || nameFor(item, tab && tab.title) || last || "video.mp4" });
    } else if (message.type === "rules") {
      // "Naming Rules…": the page opens on this site's rule.
      if (message.site) await api.storage.local.set({ newRuleSite: message.site });
      await api.runtime.openOptionsPage();
      reply({ ok: true });
    } else if (message.type === "set-order") {
      await api.storage.local.set({ order: message.order });
      await refreshMenu();
      reply({ ok: true });
    } else if (message.type === "set-panel") {
      await api.storage.local.set({ panel: !!message.on });
      await applyPanel();
      reply({ ok: true, panel: await panelSetting() });
    } else if (message.type === "remove") {
      await remove(message.tabId, message.item);
      reply({ ok: true });
    } else if (message.type === "remove-all") {
      await removeAll(message.tabId, message.urls || [], true);
      reply({ ok: true });
    } else if (message.type === "set-min-size") {
      await api.storage.local.set({ minSize: Math.max(0, Number(message.minSize) || 0) });
      reply({ ok: true });
    } else if (message.type === "yt-piece" || message.type === "feed-piece") {
      // A piece of a YouTube video its page streams, or of a file a page holds (content.js): on to the app, asked
      // again while the app starts.
      reply(await feedApp({ command: "feed", feed: message.feed, track: message.track, init: !!message.init, data: message.data }));
    } else if (message.type === "yt-end" || message.type === "feed-end") {
      reply(await feedApp({ command: "feed", feed: message.feed, end: true, failed: message.failed || null }));
    } else if (message.type === "page-manifests") {
      // Manifests the page received in its data replies (content-main.js): kept for the tab, as its own videos.
      if (sender.tab) await keepManifests(sender.tab.id, message.manifests || [], sender.tab.url);
      reply({ ok: true });
    } else if (message.type === "page-button") {
      // The button on a page's sound, picture or video (content.js): that element's file, downloaded now.
      const tab = sender.tab;
      if (!tab || (await siteOff(tab.url))) {
        reply({ ok: false, error: `${NAME} is turned off on this site.` });
        return;
      }
      const item = await itemForPlayer(tab, message.player || {}, { id: sender.frameId || 0, url: sender.url || "" });
      // What the tap found, in the browser's console (Android's log): why a button turned red is otherwise unseen.
      const p = message.player || {};
      console.info(`page-button: ${p.kind} ${String(p.src || "").slice(0, 80)} ${Math.round(p.seconds || 0)} s ${p.width || 0}x${p.height || 0}`
        + ` blob ${p.blob ? `${p.blob.size} ${p.blob.type}` : "none"} -> ${item === UNSURE ? "unsure: several streams" : item ? item.kind + (item.pageFile ? " (page's copy)" : "") : "nothing"}`);
      if (!item || item === UNSURE) {
        const say = await menuWords();
        reply({ ok: false, error: item === UNSURE
          ? say("extension.menu.severalPlayFirst", "This page has several videos: play this one first, so its length shows which to save.")
          : say("extension.menu.playFirst", "Nothing to download yet: play it first.") });
        return;
      }
      // Fetched as its own frame fetched it: a picture or video embedded from another site goes with that frame's
      // address as its Referer when the browser didn't see the request itself.
      const page = message.player && message.player.page;
      const frame = !sender.frameId ? "" : web(page) ? page : web(sender.url) ? sender.url : "";
      // A format chosen in the button's pop-up: one the item can't have is refused, saying why.
      const format = message.format || "";
      if (format && !formatsOf(item)[format]) {
        reply({ ok: false, error: await formatRefusal() });
        return;
      }
      // Only asked why a format is dimmed: nothing is added.
      if (message.check) {
        reply({ ok: true });
        return;
      }
      // The quality chosen there (a stream's or YouTube's picture lines, or "highest"); "" for Settings' own.
      const quality = /^(\d+|highest)$/.test(message.quality || "") ? message.quality : "";
      let answer = await addItem(tab, item, { start: true, open: true, frame, quality, ...formatOptions(format) });
      // Its own site's address the app is refused, which the page reads (WhatsApp's statuses play from
      // web.whatsapp.com/stream/video?key=…, which its service worker answers and the network answers 404): the page's
      // copy. Only then: a same-site file that downloads keeps its address and its own name.
      if (!(answer && answer.ok) && web(p.src || "") && p.blob && p.blob.size > 0) {
        const copy = pageCopyOf(tab, p, { id: sender.frameId || 0 });
        console.info(`page-button: refused (${(answer && answer.error) || "no answer"}), the page's copy instead`);
        answer = await addItem(tab, copy, { start: true, open: true, frame });
      }
      reply(answer);
    } else if (message.type === "page-formats") {
      // The button's pop-up on a page's video: which formats it can be saved in and which qualities it offers (a
      // stream's or YouTube's, each with its bit rate or size), before one is chosen.
      const tab = sender.tab && !(await siteOff(sender.tab.url)) ? sender.tab : null;
      const found = tab && await itemForPlayer(tab, message.player || {}, { id: sender.frameId || 0, url: sender.url || "" });
      const item = found === UNSURE ? null : found;
      const qualities = ((item && item.qualities) || []).map((q) => ({ lines: q.lines, size: q.size || 0, bandwidth: q.bandwidth || 0 }));
      reply(item ? { ok: true, formats: formatsOf(item), qualities, youtube: item.kind === "youtube" } : { ok: false });
    } else if (message.type === "media-access") {
      // A file's own preview in the list: the browser asks for it as the page would (§15).
      await mediaAccess(message.url, message.page);
      reply({ ok: true });
    } else if (message.type === "look-again") {
      // Reload: the page loads again, so its player fetches its media again and the list fills as it does; what was
      // deleted from the list comes back.
      await setItems(message.tabId, []);
      await api.storage.session.remove(`removed-${message.tabId}`).catch(() => {});
      await api.tabs.reload(message.tabId).catch(() => {});
      reply({ ok: true });
    } else if (message.type === "preview") {
      // A stream's first picture and length (§15), made by hdm with the browser's cookies; kept while the browser
      // runs, so the list shows it at once next time.
      const item = message.item;
      const key = item.url || item.manifest;
      if (previews.has(key)) {
        reply(previews.get(key));
        return;
      }
      const tab = await api.tabs.get(message.tabId).catch(() => null);
      const page = tab && web(tab.url) ? tab.url : "";
      const request = item.kind === "page-dash"
        ? { command: "preview", manifest: item.manifest, referer: page, cookies: page ? await cookiesFor(page, tab.cookieStoreId) : "" }
        : { command: "preview", urls: [item.url], referer: page, cookies: await cookiesFor(item.url, tab && tab.cookieStoreId) };
      let answer;
      try {
        answer = await api.runtime.sendNativeMessage(HOST, request);
      } catch {
        answer = { ok: false, error: `${NAME} isn't set up for this browser, or isn't installed.` };
      }
      if (answer && answer.ok) {
        previews.set(key, answer);
        if (previews.size > 60) previews.delete(previews.keys().next().value);
      }
      reply(answer || { ok: false });
    } else if (message.type === "downloads") {
      // The list's Downloads (§13.2): the app's running, waiting and last ended downloads; the badge's count with them.
      const answer = await appDownloads();
      await noteRunning(answer);
      reply(answer);
    } else if (message.type === "control") {
      // Its buttons: the same as the app's own (pause, resume, open, reveal, show, start-queue, stop-queue, stop-all).
      try {
        reply(await api.runtime.sendNativeMessage(HOST, { command: "control", action: message.action, ...(message.id === undefined ? {} : { ids: [message.id] }) }));
      } catch {
        reply({ ok: false, error: `${NAME} isn't set up for this browser, or isn't installed.` });
      }
      watchRunning();
    } else if (message.type === "set-site") {
      reply({ siteOn: await setSite(message.tabId, message.on) });
    } else if (message.type === "set-on") {
      await setOn(message.on);
      await countFor(message.tabId);
      reply({ on: await isOn() });
    } else if (message.type === "scan") {
      // The app reads the page (with the browser's cookies for it) and checks every file it mentions.
      const tab = await api.tabs.get(message.tabId).catch(() => null);
      if (!tab || !web(tab.url)) {
        reply({ ok: false, error: "This tab has no web page to look through." });
        return;
      }
      if (await siteOff(tab.url)) {
        reply({ ok: false, error: `${NAME} is turned off on this site.` });
        return;
      }
      try {
        const cookies = await cookiesFor(tab.url, tab.cookieStoreId);
        const { pages, resources } = await pagesForScan(tab.id, tab.cookieStoreId);
        reply(await api.runtime.sendNativeMessage(HOST, { command: "scan", urls: [tab.url], cookies, referer: tab.url, user_agent: navigator.userAgent, pages, resources }));
      } catch {
        reply({ ok: false, error: `${NAME} isn't set up for this browser, or isn't installed.` });
      }
    } else if (message.type === "open") {
      // "Open and Download": the app is opened by hdm, which waits until it answers.
      try {
        reply(await api.runtime.sendNativeMessage(HOST, { command: "open" }));
      } catch {
        reply({ ok: false, error: `${NAME} isn't set up for this browser, or isn't installed.` });
      }
    } else if (message.type === "add") {
      const tab = await api.tabs.get(message.tabId).catch(() => null);
      reply(await addItem(tab, message.item, message));
    }
  })();
  return true; // answers later
});

// The formats a found video can be saved in, each true or false (dunkelherzmann, 2026-12-06: "Simplify the extension download
// as MP4 and MP3 only", on a computer and a phone alike): MP4, or its sound alone as MP3 (kept as it came when it is
// MP3, else converted by the app at the sound's own quality, §15) from a stream or a whole MP4 file. Any other whole
// file (WebM, a page's own copy) is saved as the site sent it.
function formatsOf(item) {
  const stream = STREAMED.includes(item.kind) || item.stream === true;
  return { mp4: true, mp3: stream || wholeMp4(item) };
}

// A whole MP4 video file at its own address (not a stream, nor a copy the page holds): the app downloads it, then
// takes its sound out as an MP3 when that's chosen.
function wholeMp4(item) {
  const stream = STREAMED.includes(item.kind) || item.stream === true;
  return !stream && item.kind === "video" && !item.pageFile && web(item.url) && ["mp4", "m4v"].includes(extensionFor(item));
}

// Why `item` can't be saved as `format` (MP3 of a whole file that isn't MP4), in the app's language.
async function formatRefusal() {
  const words = await appWords();
  return words["extension.format.wholeFile"] || "This video is one whole file: it's saved as the site sent it.";
}

// A format choice as add options: `mp3` (`mp4`, or none, is the default).
function formatOptions(format) {
  return { mp3: format === "mp3" };
}

// Adds a listed item to the app (from the list or the right-click menu): `message` carries start, quality, sound
// and mp3.
async function addItem(tab, item, message) {
  // A file the app found on the page comes with its name; what the tab played is named here, by the site's rule when
  // it has one, or as asked in the list.
  // Naming rules are for a site's videos and sounds: a picture or another file keeps its own name.
  const named = [...STREAMED, "video", "audio"].includes(item.kind) || item.stream === true;
  const rule = tab && named ? ruleFor(await rulesSetting(), tab.url) : null;
  // A site's rule wins over the server's own name (Content-Disposition) or the one a page scan found.
  const name = message.name ? cleanName(message.name) : rule ? await ruleName(rule, item, tab) : item.name || nameFor(item, tab && tab.title);
  // Added to the queue; right after opening the app ("Open and Download"), started at once.
  const options = { queue: !message.start, stream: ["stream", "dash", "page-dash"].includes(item.kind) || item.stream === true, name };
  // A stream's quality and sound chosen in the list (S13, S14 otherwise).
  if (message.quality) options.quality = message.quality;
  if (message.sound !== undefined) options.sound = message.sound;
  // Its sound as an MP3: kept as it came when it is MP3, else converted by the app at its own quality (§15); a whole
  // MP4 file's once it's downloaded.
  if (message.mp3 && (options.stream || wholeMp4(item))) options.mp3 = true;
  // Only a section of it (H:MM:SS), for a long stream.
  if (options.stream && message.from) options.from = message.from;
  if (options.stream && message.to) options.to = message.to;
  // The rule's sub-folder, inside the folder Settings saves to.
  if (rule && rule.folder) options.subfolder = rule.folder;
  // From the right-click menu: open the app first when it isn't running.
  if (message.open) options.open = true;
  let answer;
  if (item.pageFile) {
    // A file the page holds itself: the page sends it, the app keeps it as it is.
    answer = await addPageFile(tab, item, options);
  } else if (item.kind === "youtube") {
    // YouTube: the page streams it and hands it over piece by piece; the app makes the download and joins it.
    answer = await addYouTube(tab, item, options, message);
  } else if (item.kind === "page-dash" && item.url) {
    // A picture's track joined with its sound's (soundFor): handed over with the picture's address, so the app has
    // the site's cookie and the player's headers for both.
    answer = await send(item.url, tab && tab.url, { ...options, manifest: item.manifest }, tab ? tab.id : -1, message.frame);
  } else if (item.kind === "page-dash") {
    // A manifest from the page itself: the app keeps it and downloads the video and its sound from it.
    try {
      answer = await api.runtime.sendNativeMessage(HOST, { command: "add", manifest: item.manifest, referer: tab && tab.url, ...options });
    } catch {
      answer = { ok: false, error: `${NAME} isn't set up for this browser, or isn't installed.` };
    }
  } else {
    answer = await send(item.url, tab && tab.url, options, tab ? tab.id : -1, message.frame);
    // A master playlist that refuses anyone but its player (Dailymotion's, bugs.md 2026-12-03), whose quality and
    // sound playlists don't: read here as the player read it, and handed over as text the app downloads from.
    if (answer && answer.ok === false && options.stream && item.kind === "stream" && REFUSED.test(answer.error || "")) {
      // Read again for fresh tokens, else the copy kept when it was listed (its own token may have run out).
      const kept = tab ? (await itemsOf(tab.id)).find((i) => i.url === item.url) : null;
      const text = (await masterText(item.url)) || item.master || (kept && kept.master);
      if (text) answer = await send(item.url, tab && tab.url, { ...options, manifest: text }, tab ? tab.id : -1, message.frame);
    }
  }
  return answer || { ok: false, error: `${NAME} didn't answer.` };
}

// The app's words for a server that refused it (403, or a sign-in it asked for).
const REFUSED = /\b40[13]\b|user name and password/;

// A master playlist's text as the page's player gets it (its cookies and headers), or null when it isn't one.
async function masterText(url) {
  try {
    const r = await fetchAsPage(url);
    const text = r.ok ? await r.text() : "";
    return text.trimStart().startsWith("#EXTM3U") && text.includes("#EXT-X-STREAM-INF") && text.length <= 4 * 1024 * 1024 ? text : null;
  } catch {
    return null;
  }
}

// ---- YouTube (§15) -----------------------------------------------------------------------------------------------
//
// YouTube streams a video only through its own player's protocol, so youtube.js downloads it in the page itself and
// content.js hands each piece here, on to the app, which keeps them in a download with an `hdm-feed:` link and joins
// the picture and sound at the end. The tab must stay open while it runs.

const YOUTUBE_PAGE = /^https:\/\/(www\.|m\.|music\.)?youtube\.com\/(watch|shorts\/|live\/)/;
// YouTube's player embedded in another site's page, in a frame of its own.
const YOUTUBE_EMBED = /^https:\/\/(www\.)?youtube(-nocookie)?\.com\/embed\/[\w-]{6,}/;

// The video a YouTube tab shows, or a YouTube player embedded in one of its frames (`frame`: its id and address), as
// a list item, or null.
async function youTubeItem(tab, frame = null) {
  const frameId = frame && frame.id ? frame.id : 0;
  if (!tab || !(frameId ? YOUTUBE_EMBED.test(frame.url || "") : YOUTUBE_PAGE.test(tab.url || ""))) return null;
  let video = null;
  try {
    video = await api.tabs.sendMessage(tab.id, { type: "yt-describe" }, { frameId });
  } catch {
    return null;
  }
  if (!video || !video.id || video.live) return null;
  const best = video.qualities[0];
  return {
    kind: "youtube", url: `https://www.youtube.com/watch?v=${video.id}`, videoId: video.id, title: video.title, author: video.author,
    seconds: video.seconds, quality: best ? `${best.lines}p` : "", qualities: video.qualities.map((q) => ({ lines: q.lines, size: q.size })),
    sizes: video.qualities.map((q) => [q.lines, q.size]), sound: video.sound, ready: video.ready, size: (best ? best.size : 0) + (video.sound || 0), seen: 1,
    // YouTube's MP4 sound is AAC.
    audio: "aac", frameId,
  };
}

// Sends a feed message to the app; while it's starting (the download not running yet), asks again for a minute.
async function feedApp(message) {
  const until = Date.now() + 60000;
  for (;;) {
    let answer;
    try {
      answer = await api.runtime.sendNativeMessage(HOST, message);
    } catch {
      return { ok: false, error: `${NAME} isn't set up for this browser, or isn't installed.` };
    }
    if (!(answer && !answer.ok && answer.error === "waiting" && Date.now() < until)) return answer || { ok: false };
    await new Promise((r) => setTimeout(r, 500));
  }
}

// Adds a YouTube video: the app makes the download (started at once: the page streams it now), then the page starts
// streaming. `message.quality`: the picture's lines ("720"), else the best.
async function addYouTube(tab, item, options, message) {
  if (!tab) return { ok: false, error: "The YouTube tab is gone." };
  const lines = /^\d+$/.test(message.quality || "") ? Number(message.quality) : 0;
  // MP3: the page streams only the sound, and the app converts it (YouTube's sound is AAC).
  const mp3 = !!message.mp3;
  const soundOnly = mp3;
  const picture = soundOnly ? 0 : ((item.sizes || []).find(([l]) => !lines || l <= lines) || [0, 0])[1];
  const feed = `yt-${item.videoId}-${Date.now().toString(36)}`;
  const name = soundOnly ? options.name.replace(/\.mp4$/i, ".mp3") : options.name;
  let answer;
  try {
    answer = await api.runtime.sendNativeMessage(HOST, { command: "add", feed, size: picture + (item.sound || 0), name, referer: item.url,
      subfolder: options.subfolder, open: options.open, queue: false, ...(mp3 ? { mp3 } : {}) });
  } catch {
    return { ok: false, error: `${NAME} isn't set up for this browser, or isn't installed.` };
  }
  if (!(answer && answer.ok)) return answer;
  try {
    await api.tabs.sendMessage(tab.id, { type: "yt-download", feed, options: { lines: lines || undefined, soundOnly } }, { frameId: item.frameId || 0 });
  } catch {
    await feedApp({ command: "feed", feed, end: true, failed: "The YouTube tab couldn't be reached: load it again and download anew." });
    return { ok: false, error: "The YouTube tab couldn't be reached: load it again." };
  }
  return answer;
}

// Adds a file the page holds at a blob: address (`itemForPlayer`): the app makes a download fed as one whole file
// (its id starts with "file-"), started at once, then the page sends it.
async function addPageFile(tab, item, options) {
  if (!tab) return { ok: false, error: "The tab is gone." };
  const feed = `file-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
  let answer;
  try {
    answer = await api.runtime.sendNativeMessage(HOST, { command: "add", feed, size: item.size, name: options.name, referer: tab.url,
      subfolder: options.subfolder, open: options.open, queue: false });
  } catch {
    return { ok: false, error: `${NAME} isn't set up for this browser, or isn't installed.` };
  }
  if (!(answer && answer.ok)) return answer;
  try {
    await api.tabs.sendMessage(tab.id, { type: "blob-download", feed, src: item.src }, { frameId: item.frameId || 0 });
  } catch {
    await feedApp({ command: "feed", feed, end: true, failed: "The tab couldn't be reached: play it again and download anew." });
    return { ok: false, error: "The tab couldn't be reached: load it again." };
  }
  return answer;
}

// ---- naming rules (§13) -------------------------------------------------------------------------------------

const rulesSetting = async () => (await api.storage.local.get({ rules: [] })).rules;

// The extension a name gets: a stream's MP4, or the file's own (from its link, else its type).
function extensionFor(item) {
  if (STREAMED.includes(item.kind)) return "mp4";
  const last = decodeURIComponent(pathOf(item.url || "").split("/").pop() || "");
  const own = /\.([a-z0-9]{2,5})$/i.exec(last);
  if (own && MEDIA_EXT.test(last)) return own[1].toLowerCase();
  const mime = item.mime || "";
  if (/webm/.test(mime)) return "webm";
  if (/ogg|opus/.test(mime)) return "ogg";
  if (/quicktime/.test(mime)) return "mov";
  return item.kind === "audio" ? (/mpeg/.test(mime) ? "mp3" : "m4a") : "mp4";
}

// The name a site's rule gives an item, the selector's text read from the page when the pattern uses it.
async function ruleName(rule, item, tab) {
  let selected = "";
  if (rule.selector && /%selector/.test(rule.pattern || "")) {
    try {
      const [result] = await api.scripting.executeScript({
        target: { tabId: tab.id },
        func: (selector) => (document.querySelector(selector)?.textContent || "").trim().slice(0, 300),
        args: [rule.selector],
      });
      selected = (result && result.result) || "";
    } catch {
      selected = "";
    }
  }
  return `${nameByRule(rule, { title: tab.title, url: tab.url, selected })}.${extensionFor(item)}`;
}

// ---- the list's order, the right-click menu and the side panel (§13, §15) -------------------------------------

const orderSetting = async () => (await api.storage.local.get({ order: "smart" })).order;
// The smallest file the list shows, in bytes (0: every file); files of unknown size and streams always show.
const minSizeSetting = async () => (await api.storage.local.get({ minSize: 0 })).minSize;
const panelSetting = async () => !!api.sidePanel && (await api.storage.local.get({ panel: false })).panel;

// A site's name without its subdomains: the last two labels of the host (www.youtube.com → youtube.com).
function siteOf(url) {
  try {
    return new URL(url).hostname.split(".").slice(-2).join(".");
  } catch {
    return "";
  }
}

// ---- Removing an item from the list (×) ---------------------------------------------------------------------------
//
// A removed item stays out of the list while the tab shows the page (fetched again, it isn't listed again); a video
// read from the page's own data, which is read afresh each time the list opens, is noted by its manifest.

const manifestKey = (manifest) => `${manifest.length}:${manifest.slice(0, 200)}:${manifest.slice(-200)}`;

async function removedOf(tabId) {
  const key = `removed-${tabId}`;
  return (await api.storage.session.get({ [key]: [] }))[key];
}

async function remove(tabId, item) {
  if (item.kind === "page-dash" && item.manifest) {
    const gone = await removedOf(tabId);
    gone.push(manifestKey(item.manifest));
    await api.storage.session.set({ [`removed-${tabId}`]: gone.slice(-400) });
    return;
  }
  await removeAll(tabId, [item.url]);
}

// Delete All (`every`) and × on one: the items go, and a file a scan found (`urls`) stays out of its results while
// the tab shows the page (its address noted with the removed manifests). Delete All takes every item the tab has,
// the videos in the page's own data too.
async function removeAll(tabId, urls, every = false) {
  const gone = await removedOf(tabId);
  if (every) for (const e of await pageManifests(tabId)) gone.push(manifestKey(e.xml));
  for (const url of urls) if (url && !gone.includes(url)) gone.push(url);
  await api.storage.session.set({ [`removed-${tabId}`]: gone.slice(-400) });
  await (noting = noting.then(async () => {
    const items = await itemsOf(tabId);
    for (const i of items) if (every || urls.includes(i.url)) i.removed = true;
    await setItems(tabId, items);
  }).catch(() => {}));
}

// The tab's items as the list shows them, in the order chosen: Smart puts DASH, then HLS streams, then video files,
// then sounds; a finished stream before a live one; the page's own site before others; else the order found.
// Oldest and Newest go by when each was found.
async function listed(tabId, tab, order, page = true) {
  if (tab && (await siteOff(tab.url))) return [];
  const items = (await itemsOf(tabId)).filter((i) => !i.hidden && !i.removed);
  const gone = await removedOf(tabId);
  const seenKeys = new Set();
  for (const { xml: manifest, ids } of [...(page ? await pageManifests(tabId) : []), ...(await keptManifests(tabId))]) {
    const key = manifestKey(manifest);
    if (seenKeys.has(key)) continue;
    seenKeys.add(key);
    const about = describeManifest(manifest);
    if (!about.protected && !gone.includes(key)) items.unshift({ kind: "page-dash", manifest, ids, url: "", size: 0, seen: 0, ...about });
  }
  // YouTube's video, from its page (the list only: asking the page takes a moment).
  if (page && tab) {
    const youtube = await youTubeItem(tab);
    if (youtube && !gone.includes(youtube.url)) items.unshift(youtube);
  }
  const found = (i) => i.seen || 0;
  if (order === "oldest") return items.sort((a, b) => found(a) - found(b));
  if (order === "newest") return items.sort((a, b) => found(b) - found(a));
  const site = tab ? siteOf(tab.url) : "";
  const rank = (i) => [
    { youtube: 0, "page-dash": 0, dash: 0, stream: 1, video: 2, file: 2, audio: 3 }[i.kind] ?? 2,
    i.live ? 1 : 0,
    i.url && siteOf(i.url) === site ? 0 : i.kind === "page-dash" ? 0 : 1,
    found(i),
  ];
  return items.sort((a, b) => {
    const [x, y] = [rank(a), rank(b)];
    for (let k = 0; k < x.length; k++) if (x[k] !== y[k]) return x[k] - y[k];
    return 0;
  });
}

// The right-click menu's list of the active tab's media, in the list's order (its first 20; videos a page carries in
// its data are read only when the list opens, so they aren't here): each one's Download Now or Add to Queue.
let menuItems = [];
async function refreshMenu() {
  if (!api.contextMenus) return;
  const [tab] = await api.tabs.query({ active: true, lastFocusedWindow: true }).catch(() => []);
  const items = tab ? (await listed(tab.id, tab, await orderSetting(), false)).slice(0, 20) : [];
  menuItems = items.map((item) => ({ tab, item }));
  await new Promise((done) => api.contextMenus.remove("hdm-media", () => { void api.runtime.lastError; done(); }));
  if (!items.length) return;
  const say = await menuWords();
  const contexts = ["page", "frame", "video", "audio", "selection"];
  api.contextMenus.create({ id: "hdm-media", title: say("extension.menu.media", "Herb's Download Manager: media on this page"), contexts });
  items.forEach((item, i) => {
    const streamed = ["stream", "dash", "page-dash"].includes(item.kind);
    const name = streamed ? (tab.title || "Video") : decodeURIComponent(pathOf(item.url).split("/").pop() || item.url);
    const kinds = { stream: ["extension.menu.kind.stream", "Video stream"], dash: ["extension.menu.kind.stream", "Video stream"],
                    "page-dash": ["extension.menu.kind.video", "Video"], video: ["extension.menu.kind.video", "Video"], audio: ["extension.menu.kind.audio", "Audio"] };
    const kind = say(...(kinds[item.kind] || ["extension.menu.kind.file", "File"]));
    const quality = item.quality || (item.qualities && item.qualities[0] ? `${item.qualities[0].lines}p` : "");
    api.contextMenus.create({ id: `hdm-media-${i}`, parentId: "hdm-media", title: [name.slice(0, 60), kind, quality].filter(Boolean).join(" · "), contexts });
    api.contextMenus.create({ id: `hdm-media-${i}-now`, parentId: `hdm-media-${i}`, title: say("extension.menu.downloadNow", "Download Now"), contexts });
    api.contextMenus.create({ id: `hdm-media-${i}-queue`, parentId: `hdm-media-${i}`, title: say("extension.menu.addToQueue", "Add to Queue"), contexts });
  });
}

// "Open in the side panel" (Chrome, Edge): the toolbar button opens the list there instead of as a popup.
async function applyPanel() {
  if (!api.sidePanel) return;
  const on = await panelSetting();
  await api.sidePanel.setPanelBehavior({ openPanelOnActionClick: on }).catch(() => {});
  await api.action.setPopup({ popup: on ? "" : "popup.html" }).catch(() => {});
}
