// The extension's background (SPECIFICATION.md §13, §15) run with a stand-in browser: `node --test tests/extension`.

const test = require("node:test");
const assert = require("node:assert/strict");
const { load, headers } = require("./harness.js");

const PAGE = { id: 1, active: true, title: "Song | Band", url: "https://www.example.com/watch" };
const MASTER = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=5000000,RESOLUTION=1920x1080\nhi.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=900000,RESOLUTION=640x360\nlo.m3u8\n";
const VOD = "#EXTM3U\n#EXTINF:2,\ns0.ts\n#EXT-X-ENDLIST\n";
const LIVE = "#EXTM3U\n#EXTINF:2,\ns0.ts\n";
const plain = (o) => JSON.parse(JSON.stringify(o));

test("what a response is: streams, files, pieces and what's left out", () => {
  const b = load();
  const kind = (url, type, h, statusCode = 200) => b.get("kindOf")({ tabId: 1, url, type, statusCode, responseHeaders: headers(h) });
  assert.equal(kind("https://a.com/v/master.m3u8", "xmlhttprequest", {}).kind, "stream");
  assert.equal(kind("https://a.com/play", "xmlhttprequest", { "content-type": "application/vnd.apple.mpegurl" }).kind, "stream");
  assert.equal(kind("https://a.com/m.mpd", "xmlhttprequest", {}).kind, "dash");
  assert.equal(kind("https://a.com/hls/seg-1.ts", "xmlhttprequest", { "content-type": "video/mp2t" }), null, "a stream's piece");
  assert.equal(kind("https://a.com/v.mp4?bytestart=0&byteend=9", "xmlhttprequest", { "content-type": "video/mp4" }), null, "a byte-range piece");
  assert.equal(kind("https://a.com/v.mp4", "media", { "content-type": "video/mp4" }, 404), null, "an error answer");
  assert.equal(kind("https://a.com/click.mp3", "media", { "content-type": "audio/mpeg", "content-length": "1000" }), null, "a short sound");
  assert.equal(kind("https://a.com/small.mp4", "xmlhttprequest", { "content-type": "video/mp4", "content-length": "5000" }), null, "a script's small fetch");
  const film = plain(kind("https://a.com/film.mp4", "media", { "content-type": "video/mp4", "content-length": "90000000" }));
  assert.deepEqual(film, { kind: "video", size: 90000000, mime: "video/mp4", name: "" });
});

test("a file's name comes from its Content-Disposition, and that name can show it's media", () => {
  const b = load();
  const name = b.get("dispositionName");
  assert.equal(name("attachment; filename*=UTF-8''Caf%C3%A9%20Live.mp4; filename=\"x.mp4\""), "Café Live.mp4");
  assert.equal(name("inline; filename=\"Show 1.mp4\""), "Show 1.mp4");
  assert.equal(name(""), "");
  const d = { tabId: 1, url: "https://a.com/dl?id=7", type: "xmlhttprequest", statusCode: 200,
              responseHeaders: headers({ "content-type": "application/octet-stream", "content-length": "5000000", "content-disposition": "attachment; filename=\"Talk.mp3\"" }) };
  assert.deepEqual(plain(b.get("kindOf")(d)), { kind: "audio", size: 5000000, mime: "application/octet-stream", name: "Talk.mp3" });
});

test("an address that hints at a stream is read, and kept only when it is one", async () => {
  const b = load({ tabs: [PAGE], fetch: (url) => (url.endsWith("/master/1") ? { body: VOD } : { body: "{\"not\": \"a playlist\"}" }) });
  const kind = (url, h = {}) => b.get("kindOf")({ tabId: 1, url, type: "xmlhttprequest", statusCode: 200, responseHeaders: headers(h) });
  assert.equal(kind("https://a.com/api/playlist/master/1", { "content-type": "application/json" }).maybe, true);
  assert.equal(kind("https://a.com/hls/video/abc", { "content-type": "text/plain" }).maybe, true);
  assert.equal(kind("https://a.com/page?format=m3u8").maybe, true);
  assert.equal(kind("https://a.com/hls/logo.png", { "content-type": "image/png" }), null);
  assert.equal(kind("https://a.com/x/data.json", { "content-type": "application/json" }), null);
  await b.respond({ url: "https://a.com/api/playlist/master/1", responseHeaders: headers({ "content-type": "application/json" }) });
  await b.respond({ url: "https://a.com/api/playlist/master/2", responseHeaders: headers({ "content-type": "application/json" }) });
  assert.deepEqual((await b.items()).map((i) => i.url), ["https://a.com/api/playlist/master/1"], "the one that wasn't a playlist is dropped");
});

test("at most 20 hinted addresses are read on a page", async () => {
  const b = load({ tabs: [PAGE], fetch: () => ({ body: "{}" }) });
  for (let n = 0; n < 30; n++) await b.respond({ url: `https://a.com/hls/thing/${n}`, responseHeaders: headers({ "content-type": "text/plain" }) });
  assert.equal(b.fetches.length, 20);
});

test("a master playlist hides its qualities, and says whether it's live", async () => {
  const b = load({ tabs: [PAGE], fetch: (url) => ({ body: url.endsWith("master.m3u8") ? MASTER : url.includes("live") ? LIVE : VOD }) });
  await b.respond({ url: "https://cdn.example.com/v/hi.m3u8" });
  await b.respond({ url: "https://cdn.example.com/v/master.m3u8" });
  const items = await b.items();
  assert.deepEqual(items.map((i) => [i.url.split("/").pop(), i.hidden]), [["hi.m3u8", true], ["master.m3u8", false]]);
  const master = items[1];
  assert.deepEqual(plain(master.qualities), [{ lines: 1080, bandwidth: 5000000 }, { lines: 360, bandwidth: 900000 }]);
  assert.equal(master.live, false);
  await b.respond({ url: "https://cdn.example.com/live/index.m3u8" });
  assert.equal((await b.items()).pop().live, true, "a media playlist with no end");
});

test("on a page that plays DASH, files under 20 MB are its pieces", async () => {
  const b = load({ tabs: [PAGE] });
  const file = (url, size) => ({ url, type: "media", responseHeaders: headers({ "content-type": "video/mp4", "content-length": String(size) }) });
  await b.respond(file("https://cdn.example.com/before.mp4", 5_000_000));
  await b.respond({ url: "https://cdn.example.com/m.mpd" });
  await b.respond(file("https://cdn.example.com/after.mp4", 3_000_000));
  await b.respond(file("https://cdn.example.com/whole.mp4", 300_000_000));
  const shown = (await b.items()).filter((i) => !i.hidden).map((i) => i.url.split("/").pop());
  assert.deepEqual(shown, ["m.mpd", "whole.mp4"]);
});

test("the list's order: Smart, Oldest and Newest", async () => {
  const b = load({ tabs: [PAGE] });
  const at = (url, kind, seen, extra = {}) => ({ url, kind, seen, hidden: false, size: 0, ...extra });
  await b.chrome.storage.session.set({ "media-1": [
    at("https://cdn.other.net/ad.mp4", "video", 1),
    at("https://video.example.com/live/master.m3u8", "stream", 2, { live: true }),
    at("https://www.example.com/song.mp3", "audio", 3),
    at("https://cdn.other.net/x/master.m3u8", "stream", 4),
    at("https://video.example.com/vod/master.m3u8", "stream", 5),
    at("https://video.example.com/a.mpd", "dash", 6),
    at("https://www.example.com/clip.mp4", "video", 7),
  ] });
  const order = async (o) => (await b.get("listed")(1, PAGE, o, false)).map((i) => i.seen).join(" ");
  assert.equal(await order("smart"), "6 5 4 2 7 1 3", "DASH, streams (finished, own site first; then live), files (own site first), sounds");
  assert.equal(await order("oldest"), "1 2 3 4 5 6 7");
  assert.equal(await order("newest"), "7 6 5 4 3 2 1");
});

test("the right-click menu lists the active tab's media, each to add to the queue or download now", async () => {
  const b = load({ tabs: [PAGE] });
  await b.chrome.storage.session.set({ "media-1": [{ url: "https://cdn.example.com/v/master.m3u8", kind: "stream", seen: 1, hidden: false, size: 0, qualities: [{ lines: 720 }] }] });
  await b.get("refreshMenu")();
  assert.equal(b.menus.get("hdm-media-0").title, "Song | Band · Video stream · 720p");
  assert.equal(b.menus.get("hdm-media-0-queue").title, "Add to Queue");
  assert.equal(b.menus.get("hdm-media-0-now").title, "Download Now");
  b.chrome.contextMenus.onClicked.fire({ menuItemId: "hdm-media-0-queue" }, PAGE);
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(b.sent.length, 1);
  assert.deepEqual([b.sent[0].urls[0], b.sent[0].stream, b.sent[0].name, b.sent[0].queue], ["https://cdn.example.com/v/master.m3u8", true, "Song | Band.mp4", true]);
  b.chrome.contextMenus.onClicked.fire({ menuItemId: "hdm-media-0-now" }, PAGE);
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(b.sent[1].queue, false, "Download Now starts it at once");
  // A link: Download Now, or Add to Queue.
  b.chrome.contextMenus.onClicked.fire({ menuItemId: "hdm-link-queue", linkUrl: "https://www.example.com/a.zip", pageUrl: PAGE.url }, PAGE);
  b.chrome.contextMenus.onClicked.fire({ menuItemId: "hdm-link", linkUrl: "https://www.example.com/b.zip", pageUrl: PAGE.url }, PAGE);
  await new Promise((r) => setTimeout(r, 20));
  assert.deepEqual(b.sent.slice(2).map((m) => [m.urls[0], m.queue === true]), [["https://www.example.com/a.zip", true], ["https://www.example.com/b.zip", false]]);  // The menu asks for the app: hdm opens it in the background when it isn't running.
  assert.deepEqual(b.sent.map((m) => m.open), [true, true, true, true]);
});

test("a site's rule that takes the sound takes it as an MP3 from the right-click menu, not as AAC (enhancements.md 2026-12-06)", async () => {
  const b = load({ tabs: [PAGE] });
  await b.chrome.storage.local.set({ rules: [{ site: "example.com", pattern: "", replace: [], max: 0, folder: "", action: "sound" }] });
  await b.chrome.storage.session.set({ "media-1": [{ url: "https://cdn.example.com/v/master.m3u8", kind: "stream", seen: 1, hidden: false, size: 0 }] });
  await b.get("refreshMenu")();
  b.chrome.contextMenus.onClicked.fire({ menuItemId: "hdm-media-0-now" }, PAGE);
  await new Promise((r) => setTimeout(r, 20));
  assert.deepEqual([b.sent[0].mp3, b.sent[0].sound_only], [true, undefined]);
  assert.deepEqual([...b.get("ACTIONS").find(([a]) => a === "sound")], ["sound", "Audio as MP3"], "the rule's choice says so");
});

test("a site's naming rule names what's added, gives its sub-folder, and says what a click does", async () => {
  const b = load({ tabs: [PAGE], script: (selector) => `Text of ${selector}` });
  await b.chrome.storage.local.set({ rules: [{ site: "example.com", pattern: "%site - %selector - %title", selector: "h1", replace: [[" | ", " by "]], max: 0, folder: "Music", action: "sound" }] });
  const state = await b.ask({ type: "state", tabId: 1 });
  assert.equal(state.action, "sound");
  assert.equal(state.site, "example.com");
  const item = { url: "https://cdn.example.com/v/master.m3u8", kind: "stream" };
  assert.equal((await b.ask({ type: "name", tabId: 1, item })).name, "example - Text of h1 - Song by Band.mp4");
  await b.ask({ type: "add", tabId: 1, item, mp3: true });
  assert.deepEqual([b.sent[0].name, b.sent[0].subfolder, b.sent[0].mp3], ["example - Text of h1 - Song by Band.mp4", "Music", true]);
  // A name typed in the list wins.
  await b.ask({ type: "add", tabId: 1, item, name: "Mine: 1/2.mp4" });
  assert.equal(b.sent[1].name, "Mine 1 2.mp4");
});

test("without a rule, a stream is named after its page and a file keeps its own name", async () => {
  const b = load({ tabs: [PAGE] });
  await b.ask({ type: "add", tabId: 1, item: { url: "https://cdn.example.com/v/master.m3u8", kind: "stream" }, quality: "720", sound: "de" });
  await b.ask({ type: "add", tabId: 1, item: { url: "https://cdn.example.com/talk.mp3", kind: "audio" } });
  await b.ask({ type: "add", tabId: 1, item: { url: "https://cdn.example.com/dl?id=1", kind: "audio", name: "Talk.mp3" } });
  assert.deepEqual(b.sent.map((m) => [m.name, m.subfolder ?? null]), [["Song | Band.mp4", null], [null, null], ["Talk.mp3", null]]);
  assert.deepEqual([b.sent[0].quality, b.sent[0].sound], ["720", "de"]);
});

test("a playlist is read again with the headers its page sent", async () => {
  const b = load({ tabs: [PAGE], fetch: () => ({ body: VOD }) });
  const url = "https://cdn.example.com/v/index.m3u8";
  b.chrome.webRequest.onSendHeaders.fire({ tabId: 1, url, requestHeaders: headers({
    Referer: "https://www.example.com/watch", Origin: "https://www.example.com", "X-Token": "abc", Cookie: "s=1", Range: "bytes=0-" }) });
  await b.respond({ url });
  const read = b.fetches.find((f) => f.url === url);
  assert.deepEqual(plain(read.options.headers), { "X-Token": "abc" }, "headers a script may set; cookies go with credentials");
  assert.equal(read.options.credentials, "include");
  const rule = b.rules.added.find((r) => r.condition.urlFilter === `|${url}|`);
  assert.deepEqual(plain(rule.action.requestHeaders).map((h) => h.header).sort(), ["Origin", "Referer"]);
  assert.ok(b.rules.removed.includes(rule.id), "the rule goes again");
});

test("a stream a player in an embedded frame fetched is handed over with the player's own Referer", async () => {
  const b = load({ tabs: [PAGE], fetch: () => ({ body: VOD }) });
  const url = "https://cdn.example.net/hls/abc/index.m3u8";
  b.chrome.webRequest.onSendHeaders.fire({ tabId: 1, url, type: "xmlhttprequest", requestHeaders: headers({
    Referer: "https://player.example.org/e/42", Origin: "https://player.example.org", "User-Agent": "Player UA" }) });
  await b.ask({ type: "add", tabId: 1, item: { url, kind: "stream" } });
  const sent = plain(b.sent.find((m) => m.command === "add" && m.urls[0] === url));
  assert.equal(sent.referer, "https://player.example.org/e/42", "the player's frame, not the tab's page");
  assert.equal(sent.user_agent, "Player UA");
  // A stream from a host the tab never asked anything of goes with the tab's page, as before.
  const other = "https://elsewhere.example.com/hls/other/index.m3u8";
  await b.ask({ type: "add", tabId: 1, item: { url: other, kind: "stream" } });
  assert.equal(plain(b.sent.find((m) => m.urls && m.urls[0] === other)).referer, PAGE.url);
});

test("Vimeo's framed player: its own JSON playlist leads to the video's HLS master, listed with the player's Referer", async () => {
  const hls = "https://vod-adaptive-ak.vimeocdn.com/exp=1~acl=%2Fe3%2F%2A~hmac=9/e3/v2/playlist/av/primary/prot/cXNyPTE/playlist.m3u8?omit=opus&pathsig=8c";
  const json = "https://vod-adaptive-ak.vimeocdn.com/exp=1~acl=%2Fe3%2F%2A~hmac=9/e3/v2/playlist/av/primary/prot/cXNyPTE/playlist.json?omit=av1-hevc&pathsig=7d";
  const frames = [];
  const b = load({ tabs: [PAGE], fetch: (url) => ({ body: url === hls ? MASTER : VOD }), script: () => hls });
  b.chrome.scripting.executeScript = async (o) => {
    frames.push(o);
    return [{ result: o.func.name === "vimeoHls" ? { url: hls, seconds: 204 } : "" }];
  };
  b.chrome.webRequest.onSendHeaders.fire({ tabId: 1, frameId: 7, url: json, type: "xmlhttprequest", requestHeaders: headers({
    Referer: "https://player.vimeo.com/", Origin: "https://player.vimeo.com" }) });
  await b.respond({ url: json, frameId: 7, responseHeaders: headers({ "content-type": "application/json" }) });
  await new Promise((r) => setTimeout(r, 0));
  await b.get("noting");
  assert.deepEqual(plain(frames.map((f) => [f.target, f.world])), [[{ tabId: 1, frameIds: [7] }, "MAIN"]], "asked in the player's own frame");
  const items = await b.items();
  assert.deepEqual(items.map((i) => [i.url, i.kind, i.hidden]), [[hls, "stream", false]]);
  assert.deepEqual(plain(items[0].qualities), [{ lines: 1080, bandwidth: 5000000 }, { lines: 360, bandwidth: 900000 }]);
  assert.equal(items[0].seconds, 204, "its length, from the player's settings");
  // Asked once: the player reading its playlist again doesn't ask again.
  await b.respond({ url: json, frameId: 7 });
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(frames.length, 1);
  await b.ask({ type: "add", tabId: 1, item: items[0] });
  const sent = plain(b.sent.find((m) => m.command === "add" && m.urls[0] === hls));
  assert.equal(sent.referer, "https://player.vimeo.com/", "the player's Referer, not the framing page");
  // Another site's playlist.json is no Vimeo player's.
  await b.respond({ url: "https://www.example.com/api/playlist.json", frameId: 0 });
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(frames.length, 1);
});

test("a framed Vimeo player's video is listed once its frame has loaded, before it plays", async () => {
  const hls = "https://vod-adaptive-ak.vimeocdn.com/exp=1~hmac=9/e3/v2/playlist/av/primary/prot/cXNyPTE/playlist.m3u8?pathsig=8c";
  let asked = 0;
  const b = load({ tabs: [PAGE], fetch: (url) => ({ body: url === hls ? MASTER : VOD }) });
  b.chrome.scripting.executeScript = async (o) => {
    asked++;
    // Its settings aren't there on the first look (the frame's text still coming).
    return [{ result: asked < 2 ? null : { url: hls, seconds: 204 } }];
  };
  b.chrome.webRequest.onCompleted.fire({ tabId: 1, frameId: 4, type: "sub_frame", url: "https://player.vimeo.com/video/1008872622?h=3dec58a0f7" });
  for (let i = 0; i < 40 && !(await b.items()).length; i++) await new Promise((r) => setTimeout(r, 100));
  await b.get("noting");
  assert.deepEqual((await b.items()).map((i) => [i.url, i.kind, i.seconds]), [[hls, "stream", 204]]);
  // The tab's own page, or another site's frame, isn't asked.
  b.chrome.webRequest.onCompleted.fire({ tabId: 1, frameId: 0, type: "sub_frame", url: "https://player.vimeo.com/video/1" });
  b.chrome.webRequest.onCompleted.fire({ tabId: 1, frameId: 5, type: "sub_frame", url: "https://player.example.com/video/1" });
  await new Promise((r) => setTimeout(r, 50));
  assert.equal(asked, 2);
});

test("a master playlist the app is refused is read here and handed over as text (Dailymotion)", async () => {
  const master = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360\nhttps://vod.example.net/sec(x)/360/manifest.m3u8\n";
  const url = "https://cdndirector.example.com/manifest/video/x1.m3u8?sec=abc";
  const b = load({ tabs: [PAGE], fetch: () => ({ body: master }),
                   native: (m) => (m.manifest ? { ok: true } : { ok: false, error: `can't download “${url}”: 403 Forbidden` }) });
  const answer = await b.ask({ type: "add", tabId: 1, item: { url, kind: "stream" }, start: true });
  assert.equal(answer.ok, true);
  const adds = b.sent.filter((m) => m.command === "add").map(plain);
  assert.equal(adds.length, 2, "asked once with the address, then with the playlist's text");
  assert.equal(adds[1].manifest, master);
  assert.deepEqual(adds[1].urls, [url], "its address goes too, for the addresses in it");
  // Its token run out (the playlist answers the browser too with 403 now): the copy kept when it was listed goes.
  let reads = 0;
  const d = load({ tabs: [PAGE], fetch: () => (++reads === 1 ? { body: master, headers: { "content-type": "application/vnd.apple.mpegurl" } } : { status: 403, body: "" }),
                   native: (m) => (m.manifest ? { ok: true } : { ok: false, error: `can't download “${url}”: 403 Forbidden` }) });
  await d.respond({ url, responseHeaders: [{ name: "Content-Type", value: "application/vnd.apple.mpegurl" }] });
  const late = await d.ask({ type: "add", tabId: 1, item: { url, kind: "stream" }, start: true, quality: "360" });
  assert.equal(late.ok, true, "added from the kept copy");
  const lateAdds = d.sent.filter((m) => m.command === "add").map(plain);
  assert.equal(lateAdds.at(-1).manifest, master);
  assert.equal(lateAdds.at(-1).quality, "360", "with the quality chosen");
  // Any other failure isn't asked again.
  const c = load({ tabs: [PAGE], fetch: () => ({ body: master }), native: () => ({ ok: false, error: "404 Not Found" }) });
  await c.ask({ type: "add", tabId: 1, item: { url, kind: "stream" }, start: true });
  assert.equal(c.sent.filter((m) => m.command === "add").length, 1);
});

test("a player that sent no Referer is handed over without one, even after the background script slept", async () => {
  const b = load({ tabs: [PAGE], fetch: () => ({ body: VOD }) });
  const url = "https://player.example.org/m3u8/7075342";
  b.chrome.webRequest.onSendHeaders.fire({ tabId: 1, url, type: "xmlhttprequest", requestHeaders: headers({ Origin: "https://player.example.org", "User-Agent": "Player UA",
    Accept: "*/*", "Sec-Fetch-Site": "same-origin", "Sec-Fetch-Mode": "cors", Cookie: "s=1", Range: "bytes=0-", Priority: "u=1, i" }) });
  await b.respond({ url, responseHeaders: headers({ "content-type": "application/vnd.apple.mpegurl" }) });
  // Put to sleep and woken again: what it saw in memory is gone, what it kept with the item isn't.
  b.get("pageHeaders").clear();
  b.get("hostHeaders").clear();
  await b.ask({ type: "add", tabId: 1, item: { url, kind: "stream" } });
  const sent = plain(b.sent.at(-1));
  assert.equal(sent.referer, "", "none, as the player sent none: not the tab's page");
  assert.equal(sent.origin, "https://player.example.org");
  assert.equal(sent.user_agent, "Player UA");
  // The rest of what it sent, for every piece: not its cookies or the transfer's own lines.
  assert.deepEqual(sent.headers, [["Accept", "*/*"], ["Sec-Fetch-Site", "same-origin"], ["Sec-Fetch-Mode", "cors"]]);
});

test("another page in the tab forgets what the last one played", async () => {
  const b = load({ tabs: [PAGE] });
  await b.respond({ url: "https://cdn.example.com/m.mpd" });
  assert.equal((await b.items()).length, 1);
  b.chrome.tabs.onUpdated.fire(1, { url: "https://www.example.com/next" });
  await b.get("noting");
  assert.equal((await b.items()).length, 0);
});

test("the same page at a tidied address keeps its list: TikTok drops a parameter once its video is fetched", async () => {
  const video = "https://www.tiktok.com/@someone/video/77";
  const b = load({ tabs: [{ ...PAGE, url: video }] });
  const update = async (url) => { b.chrome.tabs.onUpdated.fire(1, { url }); await b.get("noting"); };
  const shown = async () => (await b.items()).filter((i) => !i.hidden);
  await update(`${video}?is_from_webapp=1&sender_device=pc`);
  await b.respond({ url: "https://v16-webapp-prime.tiktok.com/video/tos/a/?mime_type=video_mp4", responseHeaders: headers({ "content-type": "video/mp4", "content-length": "5579165" }) });
  assert.equal((await shown()).length, 1);
  await update(`${video}?is_from_webapp=1`);
  assert.equal((await shown()).length, 1, "a parameter taken off: the same page");
  await update(`${video}?is_from_webapp=1#comments`);
  assert.equal((await shown()).length, 1, "its #part changed: the same page");
  await update(`${video}?is_from_webapp=1#/video/2`);
  assert.equal((await shown()).length, 0, "a #/ route: another page");
  await b.respond({ url: "https://v16-webapp-prime.tiktok.com/video/tos/a/?mime_type=video_mp4", responseHeaders: headers({ "content-type": "video/mp4", "content-length": "5579165" }) });
  await update(`${video}?is_from_webapp=1#/video/2`);
  assert.equal((await shown()).length, 1);
  await update(`${video}?is_from_webapp=1&lang=en`);
  assert.equal((await shown()).length, 0, "a parameter added: another page");
  await b.respond({ url: "https://cdn.example.com/m.mpd" });
  await update("https://www.youtube.com/watch?v=b");
  await b.respond({ url: "https://cdn.example.com/n.mpd" });
  await update("https://www.youtube.com/watch?v=c");
  assert.equal((await shown()).length, 0, "another ?v=: another page");
  await b.respond({ url: "https://cdn.example.com/o.mpd" });
  await update("https://www.tiktok.com/@someone/video/78");
  assert.equal((await shown()).length, 0, "another path: another page");
});

test("a video fetched on the site's last page in the tab stays for the page's button: TikTok's from a profile", async () => {
  const profile = "https://www.tiktok.com/@someone";
  const b = load({ tabs: [{ ...TIKTOK, url: profile }], native: () => ({ ok: true }), fetch: () => ({ status: 206, body: mp4(107.089, 576, 1024) }) });
  const update = async (url) => { b.chrome.tabs.onUpdated.fire(1, { url }); await b.get("noting"); };
  await update(profile);
  await b.respond({ url: clip("v"), responseHeaders: headers({ "content-type": "video/mp4", "content-length": "3326696" }) });
  await b.respond({ url: "https://cdn.example.com/m.mpd" });
  // Its video, opened in the page: the player plays the file it fetched on the profile, and fetches nothing again.
  const video = `${profile}/video/77`;
  b.chrome.tabs.get = async () => ({ ...TIKTOK, url: video });
  await update(video);
  assert.deepEqual((await b.items()).map((i) => [i.kind, i.hidden, i.carried]), [["video", true, true]], "out of sight; the stream is gone");
  const answer = await b.ask({ type: "page-button", player: { src: "blob:https://www.tiktok.com/1", kind: "video", seconds: 107.25, width: 576, height: 1024 } }, { tab: { ...TIKTOK, url: video } });
  assert.equal(answer.ok, true);
  assert.equal(b.sent.find((m) => m.command === "add").urls[0], clip("v"));
  // Fetched again on this page: this page's own, in the list.
  await b.respond({ url: clip("v"), statusCode: 206, responseHeaders: headers({ "content-type": "video/mp4", "content-range": "bytes 1933279-3326695/3326696" }) });
  assert.deepEqual((await b.items()).map((i) => [i.hidden, i.carried]), [[false, undefined]]);
  // Another site: nothing is carried.
  await update("https://www.example.com/watch");
  assert.equal((await b.items()).length, 0);
});

test("the page's button never takes a live stream for a video with a length", async () => {
  const b = load({ tabs: [TIKTOK] });
  await b.chrome.storage.session.set({ "media-1": [{ url: "https://pull.example.com/live/index.m3u8", kind: "stream", live: true, size: 0, seen: 1, hidden: false }] });
  const player = { src: "blob:https://www.tiktok.com/1", kind: "video", seconds: 88.16, width: 1080, height: 1920 };
  assert.deepEqual(plain(await b.ask({ type: "page-formats", player }, { tab: TIKTOK })), { ok: false });
  const answer = await b.ask({ type: "page-button", player, format: "mp4" }, { tab: TIKTOK });
  assert.equal(answer.ok, false);
  assert.match(answer.error, /play it first/);
  assert.equal(b.sent.filter((m) => m.command === "add").length, 0, "nothing handed to the app");
  // A live player (no length) still gets it.
  const live = await b.ask({ type: "page-formats", player: { ...player, seconds: 0 } }, { tab: TIKTOK });
  assert.equal(live.ok, true);
});

// A track as a DASH player fetches it (TikTok's media-video and media-audio): a fragmented MP4 whose index (sidx)
// follows its moov; `width` 0 is a sound track.
function track(seconds, width = 720, height = 1280) {
  const box = (type, ...parts) => {
    const body = Buffer.concat(parts);
    const head = Buffer.alloc(8);
    head.writeUInt32BE(body.length + 8);
    head.write(type, 4, "latin1");
    return Buffer.concat([head, body]);
  };
  const mvhd = Buffer.alloc(100);
  mvhd.writeUInt32BE(1000, 12);
  mvhd.writeUInt32BE(Math.round(seconds * 1000), 16);
  const tkhd = Buffer.alloc(84);
  tkhd.writeUInt32BE(width << 16, 76);
  tkhd.writeUInt32BE(height << 16, 80);
  const head = Buffer.concat([box("ftyp", Buffer.from("iso50000")), box("moov", box("mvhd", mvhd), box("trak", box("tkhd", tkhd)))]);
  return new Uint8Array(Buffer.concat([head, box("sidx", Buffer.alloc(36)), box("moof", Buffer.alloc(8)), box("mdat", Buffer.alloc(16))]));
}

test("a script's ranged fetch names its whole file when the answer gives the file's size", () => {
  const b = load();
  const kind = (url, h, statusCode = 206) => b.get("kindOf")({ tabId: 1, url, type: "xmlhttprequest", statusCode, responseHeaders: headers(h) });
  // TikTok's player, opened from a profile: the rest of a video it had fetched there, from byte 1933279.
  assert.deepEqual(plain(kind("https://v16.tiktok.com/v/a/?mime_type=video_mp4", { "content-type": "video/mp4", "content-range": "bytes 1933279-3326695/3326696" })),
    { kind: "video", size: 3326696, mime: "video/mp4", name: "" });
  assert.equal(kind("https://a.com/v.mp4", { "content-type": "video/mp4", "content-range": "bytes 0-99/*" }), null, "no size: a piece");
  assert.equal(kind("https://a.com/v.mp4", { "content-type": "video/mp4", "content-range": "bytes 0-99/500000" }), null, "a small file");
  // A sound track of a picture's (TikTok's media-audio): kept out of sight, for its picture's track.
  assert.deepEqual(plain(kind("https://v16.tiktok.com/a/media-audio-und-mp4a/?x=1", { "content-type": "audio/mp4", "content-range": "bytes 196608-740578/740579" })),
    { kind: "audio", size: 740579, mime: "audio/mp4", name: "", track: true });
  assert.equal(kind("https://a.com/ding.m4a", { "content-type": "audio/mp4", "content-length": "30000" }, 200), null, "a short sound");
});

const TRACK = (n) => `https://v16-webapp-prime.tiktok.com/video/tos/alisg/${n}/?mime_type=video_mp4&a=1&b=2`;

test("the page's button joins a picture-only track with the sound track of its length", async () => {
  const files = { pic: track(74.434), snd: track(74.444, 0, 0), other: track(31, 0, 0) };
  const b = load({ tabs: [TIKTOK], cookies: [{ name: "tt_chain_token", value: "secret" }], native: () => ({ ok: true }),
                   fetch: (url) => ({ status: 206, body: files[url.split("/")[6]] }) });
  const range = (n) => `bytes 638976-${n - 1}/${n}`;
  await b.respond({ url: TRACK("other"), responseHeaders: headers({ "content-type": "audio/mp4", "content-range": range(500000) }) });
  await b.respond({ url: TRACK("pic"), responseHeaders: headers({ "content-type": "video/mp4", "content-range": range(5940907) }) });
  await b.respond({ url: TRACK("snd"), responseHeaders: headers({ "content-type": "audio/mp4", "content-range": range(740579) }) });
  assert.deepEqual((await b.items()).map((i) => [i.kind, i.hidden]), [["audio", true], ["video", false], ["audio", true]], "sound tracks out of sight");
  const player = { src: "blob:https://www.tiktok.com/1", kind: "video", seconds: 74.47, width: 720, height: 1280 };
  assert.equal((await b.ask({ type: "page-formats", player }, { tab: TIKTOK })).formats.mp3, true);
  const answer = await b.ask({ type: "page-button", player, format: "mp4" }, { tab: TIKTOK });
  assert.equal(answer.ok, true);
  const add = b.sent.find((m) => m.command === "add");
  // Handed over as a manifest of the two, with the picture's address for the site's cookie and the page's headers.
  assert.equal(add.urls[0], TRACK("pic"));
  assert.equal(add.cookies, "tt_chain_token=secret");
  assert.equal(add.stream, true);
  assert.equal(add.name, "Funny dog | TikTok.mp4");
  const at = (xml, url) => xml.indexOf(`<BaseURL>${url.replace(/&/g, "&amp;")}</BaseURL>`);
  assert.ok(at(add.manifest, TRACK("pic")) > 0 && at(add.manifest, TRACK("snd")) > 0, "both tracks");
  assert.equal(at(add.manifest, TRACK("other")), -1, "not a sound of another length");
  // Each track's init section and index, where they lie in its file.
  const head = (8 + 8) + (8 + (8 + 100) + (8 + (8 + 84))); // ftyp, then moov(mvhd, trak(tkhd))
  assert.match(add.manifest, new RegExp(`<SegmentBase indexRange="${head}-${head + 43}"><Initialization range="0-${head - 1}"/>`));
});

test("a picture-only track with no sound of its length is saved as it is", async () => {
  const b = load({ tabs: [TIKTOK], native: () => ({ ok: true }), fetch: () => ({ status: 206, body: track(74.434) }) });
  await b.respond({ url: TRACK("pic"), responseHeaders: headers({ "content-type": "video/mp4", "content-length": "5940907" }) });
  const answer = await b.ask({ type: "page-button", player: { src: "blob:https://www.tiktok.com/1", kind: "video", seconds: 74.47, width: 720, height: 1280 } }, { tab: TIKTOK });
  assert.equal(answer.ok, true);
  const add = b.sent.find((m) => m.command === "add");
  assert.deepEqual([add.urls[0], add.manifest], [TRACK("pic"), undefined]);
});

// ---- Refresh (§15) ----------------------------------------------------------------------------------------------

// A tiny MP4 whose index comes first: `seconds` long, its picture `width` × `height`.
function mp4(seconds, width = 720, height = 1280) {
  const box = (type, ...parts) => {
    const body = Buffer.concat(parts);
    const head = Buffer.alloc(8);
    head.writeUInt32BE(body.length + 8);
    head.write(type, 4, "latin1");
    return Buffer.concat([head, body]);
  };
  const mvhd = Buffer.alloc(100);
  mvhd.writeUInt32BE(1000, 12); // timescale
  mvhd.writeUInt32BE(Math.round(seconds * 1000), 16); // duration
  const tkhd = Buffer.alloc(84);
  tkhd.writeUInt32BE(width << 16, 76);
  tkhd.writeUInt32BE(height << 16, 80);
  const sound = Buffer.alloc(84); // a sound track: no picture size
  const moov = box("moov", box("mvhd", mvhd), box("trak", box("tkhd", sound)), box("trak", box("tkhd", tkhd)));
  return new Uint8Array(Buffer.concat([box("ftyp", Buffer.from("isom0000")), moov, box("mdat", Buffer.alloc(16))]));
}

const TIKTOK = { id: 1, active: true, title: "Funny dog | TikTok", url: "https://www.tiktok.com/foryou" };
const clip = (n) => `https://v16-webapp-prime.tiktok.com/video/tos/${n}/?mime_type=video_mp4&tk=tt_chain_token`;

test("an MP4's length and picture size are read from its index", () => {
  const b = load();
  assert.deepEqual(plain(b.get("mp4Facts")(mp4(12.5))), { seconds: 12.5, width: 720, height: 1280, sound: true });
  assert.equal(b.get("mp4Facts")(new Uint8Array(64)), null, "no index: unknown");
});

test("the page's button downloads the element's own file, or matches a blob: video by its length", async () => {
  const lengths = { a: 10, b: 12.5, c: 30 };
  const b = load({
    tabs: [TIKTOK],
    cookies: [{ name: "tt_chain_token", value: "secret" }],
    fetch: (url) => ({ status: 206, body: mp4(lengths[url.split("/")[5]]) }),
  });
  await b.chrome.storage.session.set({ "media-1": ["a", "b", "c"].map((n, i) => ({ url: clip(n), kind: "video", size: 33e6, seen: i + 1, hidden: false })) });
  // A blob: player playing the 12.5-second video: that file, started at once and the app opened if need be.
  const answer = await b.ask({ type: "page-button", player: { src: "blob:https://www.tiktok.com/1", kind: "video", seconds: 12.52, width: 720, height: 1280 } }, { tab: TIKTOK });
  assert.equal(answer.ok, true);
  const add = b.sent.find((m) => m.command === "add");
  assert.deepEqual([add.urls[0], add.queue, add.open], [clip("b"), false, true]);
  // Each file's start was read as its page would ask: the site's cookie and the page as Referer.
  const rule = b.rules.added.find((r) => r.condition.urlFilter === `|${clip("a")}|`);
  assert.deepEqual(plain(rule.action.requestHeaders), [
    { header: "cookie", operation: "set", value: "tt_chain_token=secret" },
    { header: "referer", operation: "set", value: TIKTOK.url },
  ]);
  assert.equal(b.fetches.find((f) => f.url === clip("a")).options.headers.Range, "bytes=0-524287");
});

test("the page's button on a picture or sound hands over its own address, named by its link", async () => {
  const b = load({ tabs: [PAGE], native: () => ({ ok: true }) });
  await b.chrome.storage.local.set({ rules: [{ site: "example.com", pattern: "%title", action: "download" }] });
  await b.ask({ type: "page-button", player: { src: "https://img.example.com/p/harbour.jpg", kind: "image" } }, { tab: PAGE });
  await b.ask({ type: "page-button", player: { src: "https://cdn.example.com/talk.mp3", kind: "audio", seconds: 60 } }, { tab: PAGE });
  const [picture, sound] = b.sent.filter((m) => m.command === "add");
  assert.deepEqual([picture.urls[0], picture.name, picture.stream], ["https://img.example.com/p/harbour.jpg", null, false], "a picture keeps its own name");
  assert.equal(sound.urls[0], "https://cdn.example.com/talk.mp3");
  assert.match(sound.name, /^Song.*Band\.mp3$/, "a sound follows the site's rule");
  // A link to a file: its own address and name, whatever the site's rule.
  await b.ask({ type: "page-button", player: { src: "https://dl.example.com/setup.zip", kind: "file" } }, { tab: PAGE });
  const zip = b.sent.filter((m) => m.command === "add")[2];
  assert.deepEqual([zip.urls[0], zip.name, zip.stream], ["https://dl.example.com/setup.zip", null, false]);
  // A blob: picture or a video with nothing listed: nothing to hand over.
  const none = await b.ask({ type: "page-button", player: { src: "blob:https://www.example.com/2", kind: "video", seconds: 8 } }, { tab: PAGE });
  assert.deepEqual([none.ok, /play it first/.test(none.error)], [false, true]);
});

test("the page's button in an embedded frame hands over that frame's address as the Referer", async () => {
  const b = load({ tabs: [PAGE], native: () => ({ ok: true }) });
  // Another frame of the tab asked the same host, with its own page as Referer: not this picture's.
  b.chrome.webRequest.onSendHeaders.fire({ tabId: 1, url: "https://img.example.com/other.jpg", type: "xmlhttprequest",
    requestHeaders: [{ name: "Referer", value: "https://ads.example.net/frame.html" }] });
  const embed = "https://embed.example.org/post/7";
  await b.ask({ type: "page-button", player: { src: "https://img.example.com/p/harbour.jpg", kind: "image", page: embed } }, { tab: PAGE, frameId: 3, url: embed });
  // A frame written by its page (srcdoc, about:blank) names its page's address.
  await b.ask({ type: "page-button", player: { src: "https://img.example.com/p/bay.jpg", kind: "image", page: PAGE.url } }, { tab: PAGE, frameId: 4, url: "about:srcdoc" });
  // On the tab's own page, as before.
  await b.ask({ type: "page-button", player: { src: "https://img.example.com/p/cove.jpg", kind: "image", page: PAGE.url } }, { tab: PAGE, frameId: 0, url: PAGE.url });
  const [framed, written, top] = b.sent.filter((m) => m.command === "add");
  assert.deepEqual([framed.urls[0], framed.referer], ["https://img.example.com/p/harbour.jpg", embed]);
  assert.deepEqual([written.urls[0], written.referer], ["https://img.example.com/p/bay.jpg", PAGE.url]);
  assert.deepEqual([top.urls[0], top.referer], ["https://img.example.com/p/cove.jpg", "https://ads.example.net/frame.html"]);
});

test("the page's button on a streamed video takes the tab's stream", async () => {
  const b = load({ tabs: [PAGE], fetch: () => ({ body: VOD }) });
  await b.respond({ url: "https://cdn.example.com/v/index.m3u8" });
  await b.ask({ type: "page-button", player: { src: "blob:https://www.example.com/3", kind: "video", seconds: 95 } }, { tab: PAGE });
  const add = b.sent.find((m) => m.command === "add");
  assert.deepEqual([add.urls[0], add.stream], ["https://cdn.example.com/v/index.m3u8", true]);
});

test("the page's button on one of several streamed players takes the stream as long as it", async () => {
  const b = load({ tabs: [PAGE], native: () => ({ ok: true }) });
  const short = { url: "https://cdn.example.com/a/playlist.m3u8", kind: "stream", seconds: 27, hidden: false, seen: 1 };
  const long = { url: "https://cdn.example.com/b/playlist.m3u8", kind: "stream", seconds: 204, hidden: false, seen: 2 };
  await b.get("setItems")(1, [short, long]);
  await b.ask({ type: "page-button", player: { src: "blob:https://player.vimeo.com/9", kind: "video", seconds: 204.42 } }, { tab: PAGE });
  assert.equal(b.sent.filter((m) => m.command === "add").pop().urls[0], long.url);
  await b.ask({ type: "page-button", player: { src: "blob:https://player.vimeo.com/8", kind: "video", seconds: 27.3 } }, { tab: PAGE });
  assert.equal(b.sent.filter((m) => m.command === "add").pop().urls[0], short.url);
});

// A player that hasn't loaded its length yet, on a page of several streams: nothing tells which is pressed, so it
// asks to play it first rather than save the first one listed (Vimeo's guide saved its 0:27 background clip for the
// 3:24 video, bugs.md 2026-12-07). With one stream there is nothing to tell apart.
test("the page's button asks to play it first when several streams and no length leave it unsure", async () => {
  const b = load({ tabs: [PAGE], native: () => ({ ok: true }) });
  const short = { url: "https://cdn.example.com/a/playlist.m3u8", kind: "stream", seconds: 27, hidden: false, seen: 1 };
  const long = { url: "https://cdn.example.com/b/playlist.m3u8", kind: "stream", seconds: 204, hidden: false, seen: 2 };
  await b.get("setItems")(1, [short, long]);
  const player = { src: "blob:https://player.vimeo.com/9", kind: "video", seconds: 0, width: 0, height: 0 };
  assert.deepEqual(plain(await b.ask({ type: "page-formats", player }, { tab: PAGE })), { ok: false });
  const answer = await b.ask({ type: "page-button", player }, { tab: PAGE });
  assert.equal(answer.ok, false);
  assert.match(answer.error, /several videos: play this one first/);
  assert.equal(b.sent.filter((m) => m.command === "add").length, 0, "nothing handed to the app");
  // Once it plays, its length picks the stream.
  await b.ask({ type: "page-button", player: { ...player, seconds: 204.42 } }, { tab: PAGE });
  assert.equal(b.sent.filter((m) => m.command === "add").pop().urls[0], long.url);
  // A page of one stream: that one.
  await b.get("setItems")(1, [short]);
  await b.ask({ type: "page-button", player }, { tab: PAGE });
  assert.equal(b.sent.filter((m) => m.command === "add").pop().urls[0], short.url);
  // A live player (endless, so 0 s too) beside a finished stream listed first: the live stream, never "play it first".
  const onAir = { url: "https://cdn.example.com/live/index.m3u8", kind: "stream", live: true, hidden: false, seen: 3 };
  await b.get("setItems")(1, [short, onAir]);
  const answer2 = await b.ask({ type: "page-button", player: { ...player, live: true } }, { tab: PAGE });
  assert.equal(answer2.ok, true);
  assert.equal(b.sent.filter((m) => m.command === "add").pop().urls[0], onAir.url);
});

// Download as: MP4, or the sound alone as MP3 (dunkelherzmann, 2026-12-06: "Simplify the extension download as MP4 and MP3
// only"; 2026-12-10, the phone's helper still offered MKV and AAC).
test("a streamed video can be saved as MP4 or its sound as an MP3, and nothing else", async () => {
  const aac = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=900000,RESOLUTION=640x360,CODECS=\"avc1.4d401e,mp4a.40.2\"\nlo.m3u8\n";
  const b = load({ tabs: [PAGE], native: () => ({ ok: true }), fetch: (url) => ({ body: url.endsWith("aac.m3u8") ? aac : VOD }) });
  await b.respond({ url: "https://cdn.example.com/v/aac.m3u8" });
  const player = { src: "blob:https://www.example.com/3", kind: "video", seconds: 95 };
  const formats = await b.ask({ type: "page-formats", player }, { tab: PAGE });
  assert.deepEqual(plain(formats.formats), { mp4: true, mp3: true });
  // MP3 of AAC sound: the app converts it at the sound's own quality (§15), asked for as `mp3`.
  await b.ask({ type: "page-button", player, format: "mp3" }, { tab: PAGE });
  let add = b.sent.filter((m) => m.command === "add").pop();
  assert.deepEqual([add.stream, add.mp3, add.sound_only, add.mkv], [true, true, undefined, undefined]);
  // A format no longer offered is refused, and adds nothing.
  const adds = b.sent.filter((m) => m.command === "add").length;
  for (const format of ["mkv", "aac"]) assert.equal((await b.ask({ type: "page-button", player, format }, { tab: PAGE })).ok, false, format);
  // Only asking why adds nothing.
  await b.ask({ type: "page-button", player, format: "mp4", check: true }, { tab: PAGE });
  assert.equal(b.sent.filter((m) => m.command === "add").length, adds);
  // Nor does the list's add take MKV or the sound as AAC.
  await b.ask({ type: "add", tabId: 1, item: { url: "https://cdn.example.com/v/aac.m3u8", kind: "stream" }, start: true, mkv: true, soundOnly: true });
  add = b.sent.filter((m) => m.command === "add").pop();
  assert.deepEqual([add.mkv, add.sound_only, add.mp3], [undefined, undefined, undefined]);
});

test("a whole MP4 file can be saved as its sound in MP3, the app taking it out once downloaded", async () => {
  const b = load({ tabs: [PAGE], native: () => ({ ok: true }) });
  const player = { src: "https://cdn.example.com/clip.mp4", kind: "video", seconds: 12 };
  assert.deepEqual(plain((await b.ask({ type: "page-formats", player }, { tab: PAGE })).formats), { mp4: true, mp3: true });
  await b.ask({ type: "page-button", player, format: "mp3" }, { tab: PAGE });
  let add = b.sent.filter((m) => m.command === "add").pop();
  assert.deepEqual([add.urls[0], add.stream, add.mp3], [player.src, false, true]);
  // As the list adds it too (Found on this page): a file the page played, by its type when its address has none.
  await b.respond({ url: "https://cdn.example.com/play?id=7", type: "media", responseHeaders: headers({ "content-type": "video/mp4", "content-length": "90000000" }) });
  const listed = (await b.get("itemsOf")(1)).find((i) => i.url === "https://cdn.example.com/play?id=7");
  assert.deepEqual(plain(b.get("formatsOf")(listed)), { mp4: true, mp3: true });
  await b.ask({ type: "add", tabId: 1, item: listed, start: true, mp3: true });
  add = b.sent.filter((m) => m.command === "add").pop();
  assert.deepEqual([add.urls[0], add.mp3], [listed.url, true]);
});

test("any other whole video file is saved as the site sent it: no other format", async () => {
  const b = load({ tabs: [PAGE], native: () => ({ ok: true }) });
  const player = { src: "https://cdn.example.com/clip.webm", kind: "video", seconds: 12 };
  assert.deepEqual(plain((await b.ask({ type: "page-formats", player }, { tab: PAGE })).formats), { mp4: true, mp3: false });
  const refused = await b.ask({ type: "page-button", player, format: "mp3" }, { tab: PAGE });
  assert.deepEqual([refused.ok, /whole file/.test(refused.error)], [false, true]);
  assert.equal(b.sent.filter((m) => m.command === "add").length, 0);
  // Nor from the list: what it can't be is left out of the add.
  await b.ask({ type: "add", tabId: 1, item: { url: player.src, kind: "video", size: 0, mime: "video/webm" }, start: true, mp3: true });
  const add = b.sent.filter((m) => m.command === "add").pop();
  assert.deepEqual([add.mkv, add.sound_only, add.mp3], [undefined, undefined, undefined]);
});

test("the page's button on a file the page holds itself (WhatsApp Web) has the page send its copy", async () => {
  const WHATSAPP = { id: 1, url: "https://web.whatsapp.com/", title: "WhatsApp" };
  const b = load({ tabs: [WHATSAPP], native: () => ({ ok: true }), tabMessage: () => ({ ok: true }) });
  // What the tab fetched is the encrypted file, never listed; the page plays its decrypted copy at a blob: address.
  await b.respond({ url: "https://mmg.whatsapp.net/v/t62.7161-24/1_2_n.enc?ccb=11-4&mms3=true", type: "xmlhttprequest",
    responseHeaders: [{ name: "content-type", value: "application/octet-stream" }, { name: "content-length", value: "4000000" }] });
  assert.equal((await b.items()).length, 0, "the encrypted file isn't listed");
  const player = { src: "blob:https://web.whatsapp.com/5f2c", kind: "video", seconds: 21, blob: { size: 3876543, type: "video/mp4" } };
  const answer = await b.ask({ type: "page-button", player }, { tab: WHATSAPP, frameId: 0 });
  assert.equal(answer.ok, true);
  const add = b.sent.find((m) => m.command === "add");
  assert.match(add.feed, /^file-/, "a whole-file feed, kept as it is");
  assert.deepEqual([add.size, add.queue, add.urls, /\.mp4$/.test(add.name)], [3876543, false, undefined, true]);
  // The page is asked to send that blob, on the feed the app made.
  const ask = b.toTabs.find((m) => m.type === "blob-download");
  assert.deepEqual([ask.feed, ask.src], [add.feed, player.src]);
  // Its pieces and end go on to the app.
  await b.ask({ type: "feed-piece", feed: add.feed, track: 0, init: false, data: "AAEC" }, { tab: WHATSAPP });
  await b.ask({ type: "feed-end", feed: add.feed, failed: null }, { tab: WHATSAPP });
  const fed = b.sent.filter((m) => m.command === "feed");
  assert.deepEqual(fed.map((m) => [m.feed, m.track, m.data, !!m.end]), [[add.feed, 0, "AAEC", false], [add.feed, undefined, undefined, true]]);
  // A sound the page holds is named by its type.
  await b.ask({ type: "page-button", player: { src: "blob:https://web.whatsapp.com/77", kind: "audio", seconds: 9, blob: { size: 9000, type: "audio/ogg" } } }, { tab: WHATSAPP });
  assert.match(b.sent.filter((m) => m.command === "add")[1].name, /\.ogg$/);
});

test("a status's picture at a blob: address, and a video its service worker serves, come from the page's copy (WhatsApp)", async () => {
  const WHATSAPP = { id: 1, url: "https://web.whatsapp.com/", title: "WhatsApp" };
  const b = load({ tabs: [WHATSAPP], native: () => ({ ok: true }), tabMessage: () => ({ ok: true }) });
  const picture = { src: "blob:https://web.whatsapp.com/9a1", kind: "image", seconds: 0, blob: { size: 120000, type: "image/jpeg" } };
  assert.equal((await b.ask({ type: "page-button", player: picture }, { tab: WHATSAPP, frameId: 0 })).ok, true);
  const add = b.sent.filter((m) => m.command === "add").at(-1);
  assert.deepEqual([add.size, add.name], [120000, "WhatsApp.jpg"]);
  assert.equal(b.toTabs.at(-1).src, picture.src, "the page sends its copy");
  // A picture the page holds whose size can't be read isn't offered.
  const none = await b.ask({ type: "page-button", player: { ...picture, blob: null } }, { tab: WHATSAPP, frameId: 0 });
  assert.equal(none.ok, false);
  // Its own site's address the network answers 404 (its service worker plays it): asked for first, then, refused, the
  // page's copy.
  const video = { src: "https://web.whatsapp.com/stream/video?key=false_status@broadcast_3AB7", kind: "video", seconds: 30,
                  blob: { size: 2000000, type: "video/mp4" } };
  const w = load({ tabs: [WHATSAPP], tabMessage: () => ({ ok: true }),
                   native: (m) => (m.urls ? { ok: false, error: `can't download “${m.urls[0]}”: 404 Not Found` } : { ok: true }) });
  assert.equal((await w.ask({ type: "page-button", player: video }, { tab: WHATSAPP, frameId: 0 })).ok, true);
  const adds = w.sent.filter((m) => m.command === "add").map(plain);
  assert.deepEqual(adds[0].urls, [video.src], "its address first");
  assert.deepEqual([adds[1].urls, adds[1].size], [undefined, 2000000], "then the page's copy");
  assert.equal(w.toTabs.at(-1).src, video.src);
});

test("a same-site file on a page with a service worker keeps its address and its own name (reviewer)", async () => {
  const SITE = { id: 1, url: "https://pwa.example.com/gallery", title: "Gallery" };
  const b = load({ tabs: [SITE], native: () => ({ ok: true }), tabMessage: () => ({ ok: true }) });
  const photo = { src: "https://pwa.example.com/uploads/IMG_1234.jpg", kind: "image", seconds: 0, blob: { size: 90000, type: "image/jpeg" } };
  assert.equal((await b.ask({ type: "page-button", player: photo }, { tab: SITE, frameId: 0 })).ok, true);
  const adds = b.sent.filter((m) => m.command === "add").map(plain);
  assert.equal(adds.length, 1, "downloaded as itself, no page's copy");
  assert.deepEqual(adds[0].urls, [photo.src]);
  assert.equal(b.toTabs.filter((m) => m.type === "blob-download").length, 0);
});

test("Take over downloads is set to the switch's state, never flipped", async () => {
  const b = load({ tabs: [PAGE] });
  assert.equal((await b.ask({ type: "set-on", on: true, tabId: 1 })).on, true);
  assert.equal((await b.ask({ type: "set-on", on: true, tabId: 1 })).on, true, "the same message twice leaves it on");
  assert.equal((await b.ask({ type: "set-on", on: false, tabId: 1 })).on, false);
  assert.equal((await b.ask({ type: "state", tabId: 1 })).on, false);
  assert.equal((await b.ask({ type: "set-on", on: true, tabId: 1 })).on, true);
});

test("the browser's downloads panel stays hidden while the app takes downloads, and shows for one the browser keeps", async () => {
  let running = true;
  const b = load({ tabs: [PAGE], native: () => (running ? { ok: true } : { ok: false, error: "Herb's Download Manager isn't running." }) });
  b.chrome.downloads.search = async ({ id }) => [{ id, state: "in_progress" }];
  await b.get("showBrowserDownloads")();
  assert.equal(b.ui.at(-1), false, "on: hidden");
  await Promise.all(b.chrome.downloads.onCreated.fire({ id: 1, url: "https://a.com/f.zip", state: "in_progress" }));
  assert.equal(b.ui.at(-1), false, "taken by the app: still hidden");
  running = false;
  await Promise.all(b.chrome.downloads.onCreated.fire({ id: 2, url: "https://a.com/g.zip", state: "in_progress" }));
  assert.equal(b.ui.at(-1), true, "kept by the browser: shown");
  await Promise.all(b.chrome.downloads.onChanged.fire({ id: 2, state: { current: "complete" } }));
  assert.equal(b.ui.at(-1), false, "once it's done: hidden again");
  await Promise.all(b.chrome.downloads.onCreated.fire({ id: 3, url: "blob:https://a.com/x", state: "in_progress" }));
  assert.equal(b.ui.at(-1), true, "a page's own blob: file stays with the browser, shown");
  await b.ask({ type: "set-on", on: false, tabId: 1 });
  assert.equal(b.ui.at(-1), true, "off: shown");
});

test("Delete All takes every item off the list and keeps found files out until Reload", async () => {
  const b = load({ tabs: [PAGE], fetch: () => ({ body: VOD }) });
  await b.respond({ url: "https://cdn.example.com/v/index.m3u8" });
  await b.respond({ url: "https://cdn.example.com/film.mp4", type: "media", responseHeaders: headers({ "content-type": "video/mp4", "content-length": "9000000" }) });
  assert.equal((await b.ask({ type: "state", tabId: 1 })).items.length, 2);
  await b.ask({ type: "remove-all", tabId: 1, urls: ["https://example.com/files/guide.pdf"] });
  const state = await b.ask({ type: "state", tabId: 1 });
  assert.deepEqual([state.items.length, plain(state.gone)], [0, ["https://example.com/files/guide.pdf"]]);
  await b.ask({ type: "look-again", tabId: 1 });
  assert.deepEqual(plain((await b.ask({ type: "state", tabId: 1 })).gone), [], "Reload brings them back");
});

test("the smallest size to show is kept", async () => {
  const b = load({ tabs: [PAGE] });
  assert.equal((await b.ask({ type: "state", tabId: 1 })).minSize, 0);
  await b.ask({ type: "set-min-size", minSize: 1000000 });
  assert.equal((await b.ask({ type: "state", tabId: 1 })).minSize, 1000000);
});

test("a file's preview in the list is asked for with the page's cookies and address", async () => {
  const b = load({ tabs: [TIKTOK], cookies: [{ name: "tt_chain_token", value: "secret" }] });
  await b.ask({ type: "media-access", url: clip("a"), page: TIKTOK.url });
  const [rule] = b.rules.added;
  // The list's own fetch of the file's start too: the browser sends a <video>'s request in an extension page without
  // the rule's Referer, and TikTok answers that 403 (dunkelherzmann, 2026-12-06: no thumbnails).
  assert.deepEqual(plain(rule.condition), { urlFilter: `|${clip("a")}|`, resourceTypes: ["media", "image", "xmlhttprequest"] });
  assert.deepEqual(plain(rule.action.requestHeaders).map((h) => [h.header, h.operation]), [["cookie", "set"], ["referer", "set"]]);
});

test("a picture's thumbnail in the list is asked for as its page would, like a video's preview", async () => {
  const b = load({ tabs: [PAGE], cookies: [{ name: "session", value: "s1" }] });
  const photo = "https://example.com/files/photo.jpg";
  await b.ask({ type: "media-access", url: photo, page: PAGE.url });
  const [rule] = b.rules.added;
  assert.ok(plain(rule.condition).resourceTypes.includes("image"), "an <img> in the list gets the rule too");
  assert.deepEqual(plain(rule.action.requestHeaders).slice(0, 2), [
    { header: "cookie", operation: "set", value: "session=s1" }, { header: "referer", operation: "set", value: PAGE.url }]);
});

// ---- Removing from the list (×) ---------------------------------------------------------------------------------

test("a removed item stays out of the list, even when the page fetches it again, until the tab goes elsewhere", async () => {
  const b = load({ tabs: [PAGE] });
  await b.chrome.storage.session.set({ "media-1": [
    { url: "https://cdn.example.com/a.mp4", kind: "video", size: 5e6, seen: 1, hidden: false },
    { url: "https://cdn.example.com/b.mp4", kind: "video", size: 5e6, seen: 2, hidden: false },
  ] });
  await b.ask({ type: "remove", tabId: 1, item: { kind: "video", url: "https://cdn.example.com/a.mp4" } });
  const shown = async () => plain((await b.get("listed")(1, PAGE, "oldest", false)).map((i) => i.url));
  assert.deepEqual(await shown(), ["https://cdn.example.com/b.mp4"]);
  await b.respond({ url: "https://cdn.example.com/a.mp4", type: "media", responseHeaders: headers({ "content-type": "video/mp4", "content-length": "5000000" }) });
  assert.deepEqual(await shown(), ["https://cdn.example.com/b.mp4"], "fetched again: still out");
  b.chrome.tabs.onUpdated.fire(1, { url: "https://www.example.com/next" });
  await b.get("noting");
  assert.deepEqual(await b.items(), [], "another page: a fresh list");
});

test("a video from the page's own data can be removed too", async () => {
  const mpd = (n) => `<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" mediaPresentationDuration="PT${n}S"><Period><AdaptationSet contentType="video"><Representation id="v" bandwidth="1" width="1280" height="720" codecs="avc1"><BaseURL>https://cdn.example.com/v${n}.mp4</BaseURL></Representation></AdaptationSet></Period></MPD>`;
  const b = load({ tabs: [PAGE], script: () => [mpd(24), mpd(1239)] });
  const shown = async () => plain((await b.get("listed")(1, PAGE, "smart")).filter((i) => i.kind === "page-dash").map((i) => i.seconds));
  assert.deepEqual(await shown(), [1239, 24]);
  await b.ask({ type: "remove", tabId: 1, item: { kind: "page-dash", manifest: mpd(24) } });
  assert.deepEqual(await shown(), [1239]);
});

test("Find Files hands the app every frame of the page as the browser shows it, with its cookies", async () => {
  const frames = [
    { url: "https://www.example.com/watch", html: "<html><iframe src=\"https://player.example.net/e/1\"></iframe></html>", resources: ["https://cdn.example.net/v/master.m3u8", "data:x"] },
    { url: "https://player.example.net/e/1", html: "<script>setup({file:\"https://cdn.example.net/v/master.m3u8\"})</script>", resources: ["https://cdn.example.net/v/master.m3u8"] },
    { url: "about:blank", html: "<html></html>", resources: [] },
  ];
  const b = load({ tabs: [PAGE], native: () => ({ ok: true, found: [] }), cookies: [{ name: "s", value: "1" }] });
  b.chrome.scripting.executeScript = async ({ target }) => (target.allFrames ? frames.map((result) => ({ result })) : []);
  const answer = await b.ask({ type: "scan", tabId: 1 });
  assert.equal(answer.ok, true);
  const sent = plain(b.sent.find((m) => m.command === "scan"));
  assert.deepEqual(sent.urls, [PAGE.url]);
  assert.deepEqual(sent.pages.map((p) => p.url), ["https://www.example.com/watch", "https://player.example.net/e/1"], "the browser's own blank frame is left out");
  assert.ok(sent.pages.every((p) => p.cookies === "s=1" && p.html.length > 0));
  assert.deepEqual(sent.resources, ["https://cdn.example.net/v/master.m3u8", "data:x"]);
});

test("Download Section hands the app the stream's from and to", async () => {
  const b = load({ tabs: [PAGE] });
  const url = "https://cdn.example.net/hls/long/master.m3u8";
  await b.ask({ type: "add", tabId: 1, item: { url, kind: "stream" }, start: true, from: "1:02:00", to: "1:10:00" });
  const sent = plain(b.sent.find((m) => m.command === "add"));
  assert.deepEqual([sent.from, sent.to, sent.stream, sent.queue], ["1:02:00", "1:10:00", true, false]);
  // A whole file isn't split: no section goes with it.
  await b.ask({ type: "add", tabId: 1, item: { url: "https://cdn.example.net/v.mp4", kind: "video" }, from: "0:10" });
  assert.equal(plain(b.sent.at(-1)).from, undefined);
});

test("a player's playlist named by a path part (/m3u8/<id>) goes with the player's own Referer", async () => {
  const b = load({ tabs: [PAGE] });
  const url = "https://player.example.org/m3u8/7075342";
  b.chrome.webRequest.onSendHeaders.fire({ tabId: 1, url, type: "xmlhttprequest", requestHeaders: headers({ Referer: "https://player.example.org/e/7" }) });
  await b.ask({ type: "add", tabId: 1, item: { url, kind: "stream" } });
  assert.equal(plain(b.sent.at(-1)).referer, "https://player.example.org/e/7");
  // One whose own address wasn't seen asked: the last headers its host was asked with in the tab.
  b.chrome.webRequest.onSendHeaders.fire({ tabId: 1, url: "https://cdn.example.org/seg/1.ts", type: "xmlhttprequest", requestHeaders: headers({ Referer: "https://player.example.org/e/8" }) });
  await b.ask({ type: "add", tabId: 1, item: { url: "https://cdn.example.org/play/abc", kind: "stream" } });
  assert.equal(plain(b.sent.at(-1)).referer, "https://player.example.org/e/8");
});


// A DASH manifest as Instagram's feed sends one in its GraphQL replies: its length and best picture.
const feedManifest = (seconds, id) => `<?xml version="1.0"?><MPD xmlns="urn:mpeg:dash:schema:mpd:2011" mediaPresentationDuration="PT${seconds}S"><Period><AdaptationSet contentType="video"><Representation id="${id}" width="720" height="1280"><BaseURL>https://scontent.cdninstagram.com/${id}.mp4</BaseURL></Representation></AdaptationSet><AdaptationSet contentType="audio"><Representation id="${id}a"><BaseURL>https://scontent.cdninstagram.com/${id}a.mp4</BaseURL></Representation></AdaptationSet></Period></MPD>`;
const FEED = { id: 1, active: true, title: "Instagram", url: "https://www.instagram.com/" };

test("manifests a feed receives in its data replies are listed, and the page's button picks the one as long as the video", async () => {
  const b = load({ tabs: [FEED] });
  const manifests = [feedManifest(44.2, "r1"), feedManifest(44.666, "r2"), feedManifest(15, "r3")];
  await b.ask({ type: "page-manifests", manifests }, { tab: FEED });
  await b.ask({ type: "page-manifests", manifests: [manifests[0], "not a manifest"] }, { tab: FEED });
  const list = await b.get("listed")(1, FEED, "smart", false);
  assert.deepEqual(plain(list.map((i) => [i.kind, i.seconds]).sort((x, y) => x[1] - y[1])), [["page-dash", 15], ["page-dash", 44.2], ["page-dash", 44.666]], "each once");
  const answer = await b.ask({ type: "page-button", player: { src: "blob:https://www.instagram.com/1", kind: "video", seconds: 44.6666, width: 720, height: 1280 } }, { tab: FEED });
  assert.equal(answer.ok, true);
  const add = b.sent.find((m) => m.command === "add");
  assert.equal(add.manifest, manifests[1], "the closest in length");

});

test("the page's hook passes on manifests in JSON replies and leaves other replies alone", () => {
  const fs = require("node:fs");
  const vm = require("node:vm");
  const posted = [];
  class XHR {
    constructor() { this.listeners = []; this.responseType = ""; }
    addEventListener(type, f) { this.listeners.push(f); }
  }
  XHR.prototype.send = function () { this.listeners.forEach((f) => f()); };
  const heard = [];
  const window = { postMessage: (m) => posted.push(m), addEventListener: (type, f) => type === "message" && heard.push(f) };
  const context = vm.createContext({ XMLHttpRequest: XHR, window, location: { origin: "https://www.instagram.com" }, JSON });
  context.globalThis = context;
  vm.runInContext(fs.readFileSync(require("node:path").join(__dirname, "../../extension/content-main.js"), "utf8"), context);
  const reply = (text) => { const x = new XHR(); x.responseText = text; x.send(); };
  reply(`for (;;);${JSON.stringify({ data: { items: [{ video_dash_manifest: feedManifest(10, "a").replace(/</g, "\\u003C") }] } })}`.replace(/\\\\u003C/g, "\\u003C"));
  reply(JSON.stringify({ data: { text: "nothing here" } }));
  assert.equal(posted.length, 1);
  assert.match(posted[0].herbsDmManifests[0].xml, /^<\?xml/);
  // Instagram's stories: `<` written as a lowercase <, each item with its pk and id, in the user's reel.
  const story = (pk, seconds) => ({ pk, id: `${pk}_42`, video_dash_manifest: feedManifest(seconds, pk) });
  const text = JSON.stringify({ data: { reels_media: [{ id: "42", items: [story("4029997378001864916", 13.003), story("4030015634607606450", 13.003)] }] } })
    .replace(/</g, "\\u003c");
  reply(text);
  const [first, second] = posted[1].herbsDmManifests;
  assert.equal(posted[1].herbsDmManifests.length, 2);
  assert.ok(first.ids.includes("4029997378001864916") && first.ids.includes("42"), "its own ids and its reel's");
  assert.ok(second.ids.includes("4030015634607606450"));
  // A new copy of content.js (put into the open tab after an update) asks again: all three come back, once.
  heard.forEach((f) => f({ source: window, data: { herbsDmReplay: true } }));
  heard.forEach((f) => f({ source: {}, data: { herbsDmReplay: true } }));
  assert.equal(posted.length, 3, "only the page's own window may ask");
  assert.equal(posted[2].herbsDmManifests.length, 3);
});

test("the page's button tells apart stories of the same length by the id the page's address names", async () => {
  const STORY = { id: 1, active: true, title: "Stories • Instagram", url: "https://www.instagram.com/stories/someone/4030015634607606450/" };
  const b = load({ tabs: [STORY] });
  const a = { xml: feedManifest(13.003, "a"), ids: ["4029997378001864916"] };
  const c = { xml: feedManifest(13.003, "c"), ids: ["4030015634607606450"] };
  await b.ask({ type: "page-manifests", manifests: [a, c] }, { tab: STORY });
  const hints = ["stories", "someone", "4030015634607606450"];
  await b.ask({ type: "page-button", player: { src: "blob:https://www.instagram.com/9", kind: "video", seconds: 13.0, hints } }, { tab: STORY });
  assert.equal(b.sent.find((m) => m.command === "add").manifest, c.xml);
  // Moving to the next story (another address on the same site) keeps them; another site forgets them.
  await Promise.all(b.chrome.tabs.onUpdated.fire(1, { url: "https://www.instagram.com/stories/someone/4031/" }));
  await b.get("keeping");
  assert.equal((await b.get("keptManifests")(1)).length, 2);
  await Promise.all(b.chrome.tabs.onUpdated.fire(1, { url: "https://www.example.com/" }));
  await b.get("keeping");
  assert.equal((await b.get("keptManifests")(1)).length, 0);
});

// YouTube (§15): the page streams the video itself (youtube.js) and hands it over piece by piece.
const WATCH = { id: 7, active: true, title: "(3) A Talk - YouTube", url: "https://www.youtube.com/watch?v=abc123XYZ_0" };
const DESCRIBED = { id: "abc123XYZ_0", title: "A Talk", author: "Someone", seconds: 740, live: false, ready: true, sound: 12e6,
  qualities: [{ lines: 1080, codec: "avc1", size: 200e6 }, { lines: 720, codec: "avc1", size: 100e6 }, { lines: 360, codec: "avc1", size: 21e6 }] };
const youtube = (extra = {}) => load({ tabs: [WATCH], tabMessage: (id, m) => (m.type === "yt-describe" ? DESCRIBED : { ok: true }), ...extra });

test("a YouTube page's video is listed first, with its qualities, from its page", async () => {
  const b = youtube();
  const [item] = await b.get("listed")(7, WATCH, "smart");
  assert.deepEqual(plain([item.kind, item.title, item.quality, item.qualities.map((q) => q.lines), item.url]),
    ["youtube", "A Talk", "1080p", [1080, 720, 360], "https://www.youtube.com/watch?v=abc123XYZ_0"]);
  // Other pages aren't asked.
  const other = load({ tabs: [PAGE] });
  assert.equal(await other.get("youTubeItem")(PAGE), null);
});

test("adding a YouTube video makes a fed download of its size, then starts the page streaming at that quality", async () => {
  const b = youtube();
  const tab = WATCH;
  const item = await b.get("youTubeItem")(tab);
  const answer = await b.get("addItem")(tab, item, { start: true, quality: "720", open: true });
  assert.equal(answer.ok, true);
  const add = b.sent.find((m) => m.command === "add");
  assert.match(add.feed, /^yt-abc123XYZ_0-/);
  assert.deepEqual(plain([add.size, add.name, add.queue, add.open]), [112e6, "A Talk.mp4", false, true]);
  const start = b.toTabs.find((m) => m.type === "yt-download");
  assert.deepEqual(plain([start.tabId, start.feed, start.options]), [7, add.feed, { lines: 720, soundOnly: false }]);
  // As MP3: the page streams only the sound, of the sound's size, and the app makes it an MP3 (§15).
  await b.get("addItem")(tab, item, { start: true, mp3: true });
  const song = b.sent.filter((m) => m.command === "add")[1];
  assert.deepEqual(plain([song.size, song.name, song.mp3, "mkv" in song]), [12e6, "A Talk.mp3", true, false]);
  assert.deepEqual(plain(b.toTabs.filter((m) => m.type === "yt-download").pop().options), { soundOnly: true });
});

test("a YouTube video's pieces go on to the app, asked again while its download isn't running yet", async () => {
  let refusals = 2;
  const b = youtube({ native: (m) => (m.command === "feed" && !m.end && refusals-- > 0 ? { ok: false, error: "waiting" } : { ok: true }) });
  const answer = await b.ask({ type: "yt-piece", feed: "yt-x-1", track: 1, init: true, data: "AAEC" }, { tab: WATCH });
  assert.equal(answer.ok, true);
  const pieces = b.sent.filter((m) => m.command === "feed");
  assert.equal(pieces.length, 3, "two refusals, then taken");
  assert.deepEqual(plain(pieces[2]), { command: "feed", feed: "yt-x-1", track: 1, init: true, data: "AAEC" });
  await b.ask({ type: "yt-end", feed: "yt-x-1", failed: "YouTube refused the stream (403)." }, { tab: WATCH });
  assert.deepEqual(plain(b.sent.at(-1)), { command: "feed", feed: "yt-x-1", end: true, failed: "YouTube refused the stream (403)." });
});

test("the page's button on YouTube's player downloads the page's video", async () => {
  const b = youtube();
  const answer = await b.ask({ type: "page-button", player: { src: "blob:https://www.youtube.com/1", kind: "video", seconds: 740 } }, { tab: WATCH });
  assert.equal(answer.ok, true);
  assert.match(b.sent.find((m) => m.command === "add").feed, /^yt-abc123XYZ_0-/);
});

test("the page's button on a YouTube player embedded in another site downloads that player's video", async () => {
  // Only the embed's frame plays it: the tab's own page is another site's.
  const b = load({ tabs: [PAGE], tabMessage: (id, m, o) => (m.type === "yt-describe" && o.frameId === 6 ? DESCRIBED : m.type === "yt-describe" ? null : { ok: true }) });
  const embed = "https://www.youtube-nocookie.com/embed/abc123XYZ_0?rel=0";
  const answer = await b.ask({ type: "page-button", player: { src: "blob:https://www.youtube-nocookie.com/1", kind: "video", seconds: 740, page: embed } }, { tab: PAGE, frameId: 6, url: embed });
  assert.equal(answer.ok, true);
  assert.match(b.sent.find((m) => m.command === "add").feed, /^yt-abc123XYZ_0-/);
  const start = b.toTabs.find((m) => m.type === "yt-download");
  assert.deepEqual(plain([start.tabId, start.frameId]), [PAGE.id, 6], "the embed's own frame streams it");
  // A frame that isn't YouTube's player isn't asked.
  const other = load({ tabs: [PAGE], tabMessage: () => DESCRIBED });
  const none = await other.ask({ type: "page-button", player: { src: "blob:https://ads.example.net/1", kind: "video", seconds: 740 } }, { tab: PAGE, frameId: 2, url: "https://ads.example.net/v" });
  assert.equal(none.ok, false);
  assert.equal(other.toTabs.filter((m) => m.type === "yt-describe").length, 0);
});

test("on a YouTube watch page only the page's own player is asked and streams", async () => {
  const b = youtube();
  await b.ask({ type: "page-button", player: { src: "blob:https://www.youtube.com/1", kind: "video", seconds: 740 } }, { tab: WATCH, frameId: 0, url: WATCH.url });
  assert.deepEqual(plain(b.toTabs.map((m) => [m.type, m.frameId])), [["yt-describe", 0], ["yt-download", 0]]);
});

test("after an update the page scripts go into every open web page, so its button works without loading it again", async () => {
  const b = load({ tabs: [PAGE, { id: 2, url: "chrome://settings/" }, { id: 3, url: "https://www.instagram.com/", discarded: true }] });
  b.chrome.tabs.query = async () => [PAGE, { id: 2, url: "chrome://settings/" }, { id: 3, url: "https://www.instagram.com/", discarded: true }];
  const injected = [];
  b.chrome.scripting.executeScript = async (o) => { injected.push([o.target.tabId, o.target.allFrames, o.files.join(), o.world || "ISOLATED"]); return []; };
  await b.get("addToOpenTabs")({ reason: "update" });
  assert.deepEqual(plain(injected), [[1, true, "content-main.js", "MAIN"], [1, true, "content.js", "ISOLATED"]],
    "only live web pages, every frame; the page's own script first so it can hand over what it kept");
  injected.length = 0;
  await b.get("addToOpenTabs")({ reason: "chrome_update" });
  assert.equal(injected.length, 0, "not when only the browser was updated");
});

test("the background script answers hello with its own version, which is manifest.json's", async () => {
  const manifest = JSON.parse(require("node:fs").readFileSync(require("node:path").join(__dirname, "..", "..", "extension", "manifest.json"), "utf8"));
  const b = load();
  assert.deepEqual(plain(await b.ask({ type: "hello" })), { script: manifest.version, aside: false }, "raise SCRIPT_VERSION in background.js with the manifest's version");
  const resources = manifest.web_accessible_resources.flatMap((r) => r.resources);
  assert.ok(resources.includes("restart.html"), "the page's button opens restart.html in a frame");
  const fs = require("node:fs");
  const ext = require("node:path").join(__dirname, "..", "..", "extension");
  for (const page of ["popup.html", "options.html", "restart.html"]) {
    assert.match(fs.readFileSync(require("node:path").join(ext, page), "utf8"), /<script src="fresh\.js"><\/script>/, `${page} checks the background script`);
  }
});

test("with both copies in Edge, the older one steps aside, the unpacked one when they're the same", async () => {
  const STORE = "claljmehooppmcegokpkiffgknfdknao", UNPACKED = "clhikpnhhffblbcgfcpebhiholmchidg";
  const copy = (id, other) => load({ id, otherCopy: (to, m) => (m.type === "hdm-copy" ? other : undefined) });
  const mine = load().get("SCRIPT_VERSION");
  const steps = async (b) => (await b.ask({ type: "hello" })).aside;
  assert.equal(await steps(copy(UNPACKED, { version: mine, on: true })), true, "unpacked, same version as the store's");
  assert.equal(await steps(copy(STORE, { version: mine, on: true })), false, "the store's, same version");
  assert.equal(await steps(copy(STORE, { version: "99.0", on: true })), true, "the store's, older than the unpacked one");
  assert.equal(await steps(copy(UNPACKED, { version: "1.2", on: true })), false, "unpacked, newer than the store's");
  assert.equal(await steps(copy(UNPACKED, { version: mine, on: false })), false, "the other copy's switch is off");
  assert.equal(await steps(copy(UNPACKED, undefined)), false, "no other copy, or it's turned off in Edge");
  assert.equal(await steps(load()), false, "another browser's id");

  // The copy that steps aside hands nothing over and adds no menu; its popup says why.
  const b = copy(UNPACKED, { version: mine, on: true });
  b.chrome.downloads.onCreated.fire({ id: 5, url: "https://a.com/f.zip", state: "in_progress" });
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(b.sent.length, 0);
  await b.get("makeMenu")();
  assert.equal(b.menus.size, 0);
  const state = await b.ask({ type: "state", tabId: 1 });
  assert.equal(state.on, false);
  assert.equal(state.aside, true);

  // Each copy answers the other with its version and its own switch, and nobody else.
  const s = copy(STORE, undefined);
  const answer = (from) => new Promise((reply) => { if (!s.chrome.runtime.onMessageExternal.fire({ type: "hdm-copy" }, { id: from }, reply)[0]) reply(null); });
  assert.deepEqual(plain(await answer(UNPACKED)), { version: mine, on: true });
  assert.equal(await answer("someoneelse"), null);
});

test("the helper's texts come from the app in its language, English when it doesn't answer", async () => {
  const asked = [];
  const words = { "extension.ask.cancel": "Cancelar", "extension.ask.hide": "Ocultar" };
  const b = load({ native: (m) => { asked.push(m.command); return m.command === "words" ? { ok: true, words } : { ok: true }; } });
  assert.deepEqual(plain(await b.ask({ type: "words" })), { words }, "the app's Spanish, as it gave it");
  await b.ask({ type: "words" });
  assert.deepEqual(asked.filter((c) => c === "words"), ["words"], "asked once a minute at most, not for every page");
  // On Android the app answers in the same process, so it's asked every time: a language just changed shows at once,
  // never the last one's buttons beside the new one's reason (the pop-up mixed Spanish and English, 2026-12-04).
  const phoneAsked = [];
  const phone = load({ userAgent: "Mozilla/5.0 (Android 16; Mobile; rv:146.0) Gecko/146.0 Firefox/146.0",
    native: (m) => { phoneAsked.push(m.command); return { ok: true, words }; } });
  await phone.ask({ type: "words" });
  await phone.ask({ type: "words" });
  assert.deepEqual(phoneAsked.filter((c) => c === "words"), ["words", "words"], "on Android, asked each time");
  const quiet = load({ native: () => { throw new Error("no host"); } });
  assert.deepEqual(plain(await quiet.ask({ type: "words" })), { words: {} }, "none (content.js keeps English) without the app");
  // The app answered once, then stops answering (closed, or hdm failing): the words it gave stay, not English.
  let answering = true;
  const closing = load({ native: (m) => {
    if (!answering) throw new Error("no host");
    return m.command === "words" ? { ok: true, words } : { ok: true };
  } });
  await closing.ask({ type: "words" });
  answering = false;
  closing.get("wordsAsked = null");
  assert.deepEqual(plain(await closing.ask({ type: "words" })), { words }, "the kept words, when the app doesn't answer");
  // content.js shows them in the long-press pop-up and on the button, background.js in its answers to them: every
  // text either shows has its key.
  const read = (file) => require("node:fs").readFileSync(require("node:path").join(__dirname, "..", "..", "extension", file), "utf8");
  const src = read("content.js") + read("background.js");
  // Each language with its area files (core/languages/<area>.<code>.json), as the app merges them.
  const language = (code) => {
    const fs = require("node:fs"), dir = require("node:path").join(__dirname, "..", "..", "core", "languages");
    const files = [`${code}.json`, ...fs.readdirSync(dir).filter((f) => f.endsWith(`.${code}.json`))];
    return Object.assign({}, ...files.map((f) => JSON.parse(fs.readFileSync(require("node:path").join(dir, f), "utf8"))));
  };
  const en = language("en");
  const es = language("es");
  const keys = [...src.matchAll(/"(extension\.[a-zA-Z.]+)"/g)].map((m) => m[1]);
  assert.ok(keys.length >= 11, "content.js names its keys in full");
  for (const key of keys) {
    assert.ok(en[key], `en.json has ${key}`);
    assert.ok(es[key], `es.json has ${key}`);
  }
  // (The list's and the Naming Rules page's own texts are checked against their pages in pages-words.test.js.)
  for (const [key, text] of Object.entries(en).filter(([k]) => k.startsWith("extension.") && !/^extension\.(popup|options)\./.test(k))) {
    assert.ok(src.includes(JSON.stringify(text).slice(1, -1)), `content.js or background.js keeps ${key}'s English as its fallback`);
  }
});


// The button's pop-up (dunkelherzmann, 2026-12-04): a stream's qualities offered beside its formats, the chosen one handed on.
test("the page's button offers a stream's qualities and downloads the one chosen", async () => {
  const master = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=4200000,RESOLUTION=1920x1080,CODECS=\"avc1.640028,mp4a.40.2\"\nhi.m3u8\n"
    + "#EXT-X-STREAM-INF:BANDWIDTH=2500000,RESOLUTION=1280x720,CODECS=\"avc1.4d401f,mp4a.40.2\"\nmid.m3u8\n";
  const b = load({ tabs: [PAGE], native: () => ({ ok: true }), fetch: (url) => ({ body: url.endsWith("master.m3u8") ? master : VOD }) });
  await b.respond({ url: "https://cdn.example.com/v/master.m3u8" });
  const player = { src: "blob:https://www.example.com/3", kind: "video", seconds: 95 };
  const offer = await b.ask({ type: "page-formats", player }, { tab: PAGE });
  assert.deepEqual(plain(offer.qualities), [{ lines: 1080, size: 0, bandwidth: 4200000 }, { lines: 720, size: 0, bandwidth: 2500000 }]);
  assert.equal(offer.youtube, false);
  await b.ask({ type: "page-button", player, format: "mp4", quality: "720" }, { tab: PAGE });
  let add = b.sent.filter((m) => m.command === "add").pop();
  assert.deepEqual([add.quality, add.mp3], ["720", undefined]);
  // Highest, and Auto (nothing: the quality Settings asks for); anything else is left out.
  await b.ask({ type: "page-button", player, format: "mp4", quality: "highest" }, { tab: PAGE });
  assert.equal(b.sent.filter((m) => m.command === "add").pop().quality, "highest");
  for (const quality of ["", "720p; rm -rf", undefined]) {
    await b.ask({ type: "page-button", player, format: "mp4", quality }, { tab: PAGE });
    add = b.sent.filter((m) => m.command === "add").pop();
    assert.equal(add.quality, undefined, `quality ${JSON.stringify(quality)}`);
  }
});

test("the site switch: off, nothing on the tab's site is listed, scanned or offered, while other sites and Take over downloads go on", async () => {
  const OTHER = { id: 2, active: true, title: "Other", url: "https://other.org/v" };
  const SAME = { id: 3, active: false, title: "Same site", url: "https://example.com/another" };
  const b = load({ tabs: [PAGE, OTHER, SAME] });
  const badges = [];
  b.chrome.action.setBadgeText = async (o) => { badges.push(o); };
  const media = (tabId, name) => ({ tabId, url: `https://cdn.example.com/${name}.mp4`, type: "media", statusCode: 200,
    responseHeaders: headers({ "content-type": "video/mp4", "content-length": "5000000" }) });
  await b.respond(media(1, "before"));
  assert.equal((await b.items(1)).length, 1, "listed while the site is on");

  // Turned off, set to the switch's own state: the same message twice leaves it off.
  assert.equal((await b.ask({ type: "set-site", on: false, tabId: 1 })).siteOn, false);
  assert.equal((await b.ask({ type: "set-site", on: false, tabId: 1 })).siteOn, false);
  assert.deepEqual(plain(await b.chrome.storage.local.get({ offSites: [] })).offSites, ["example.com"], "kept once, by host without www.");
  assert.deepEqual(await b.items(1), [], "what it had listed goes");
  assert.deepEqual(b.toTabs.filter((m) => m.type === "site-state").map((m) => [m.tabId, m.off]).slice(0, 2), [[1, true], [3, true]],
    "every tab on the site is told, so its page's button goes");
  assert.ok(badges.some((o) => o.tabId === 1 && o.text === "off"), "its tab's toolbar button says off");

  // Nothing new is noted on it, on any of its tabs; another site still is.
  await b.respond(media(1, "after"));
  await b.respond(media(3, "same"));
  await b.respond(media(2, "other"));
  assert.deepEqual([(await b.items(1)).length, (await b.items(3)).length, (await b.items(2)).length], [0, 0, 1]);
  const state = await b.ask({ type: "state", tabId: 1 });
  assert.deepEqual([state.site, state.siteOn, state.items.length, state.on], ["example.com", false, 0, true], "Take over downloads stays on");
  assert.equal((await b.ask({ type: "state", tabId: 2 })).siteOn, true);

  // No page scan, no page button, no right-click media, no manifests kept.
  const scan = await b.ask({ type: "scan", tabId: 1 });
  assert.equal(scan.ok, false);
  assert.match(scan.error, /turned off on this site/);
  const button = await b.ask({ type: "page-button", player: { kind: "video", src: "https://cdn.example.com/x.mp4" } }, { tab: PAGE });
  assert.equal(button.ok, false);
  assert.equal((await b.ask({ type: "page-formats", player: { kind: "video", src: "https://cdn.example.com/x.mp4" } }, { tab: PAGE })).ok, false);
  assert.deepEqual(b.sent, [], "nothing was asked of the app");
  await b.chrome.storage.session.set({ "media-1": [{ url: "https://cdn.example.com/v/master.m3u8", kind: "stream", seen: 1, hidden: false, size: 0 }] });
  await b.get("refreshMenu")();
  assert.equal(b.menus.has("hdm-media"), false, "no media on this page in the right-click menu");
  await b.ask({ type: "page-manifests", manifests: ["<MPD mediaPresentationDuration=\"PT10S\"></MPD>"] }, { tab: PAGE });
  assert.deepEqual(plain(await b.chrome.storage.session.get({ "manifests-1": [] }))["manifests-1"], []);
  assert.equal((await b.ask({ type: "hello" }, { tab: PAGE })).off, true, "the page's button asks when it starts");
  assert.equal((await b.ask({ type: "hello" }, { tab: OTHER })).off, false);

  // The browser's own downloads still go to the app: Take downloads is its own switch.
  b.chrome.downloads.search = async () => [{ id: 7, state: "in_progress" }];
  await Promise.all(b.chrome.downloads.onCreated.fire({ id: 7, url: "https://www.example.com/file.zip", state: "in_progress", referrer: PAGE.url }));
  assert.deepEqual(b.sent.map((m) => m.urls[0]), ["https://www.example.com/file.zip"]);

  // On again: listed again, and its tabs are told.
  assert.equal((await b.ask({ type: "set-site", on: true, tabId: 1 })).siteOn, true);
  assert.deepEqual(plain(await b.chrome.storage.local.get({ offSites: [] })).offSites, []);
  assert.deepEqual(b.toTabs.filter((m) => m.type === "site-state" && m.tabId === 1).map((m) => m.off), [true, true, false]);
  await b.chrome.storage.session.set({ "media-1": [] });
  await b.respond(media(1, "again"));
  assert.equal((await b.items(1)).length, 1);
});

test("the site switch has nothing to turn off on a tab with no web page", async () => {
  const b = load({ tabs: [{ id: 1, active: true, title: "New Tab", url: "edge://newtab/" }] });
  const state = await b.ask({ type: "state", tabId: 1 });
  assert.deepEqual([state.site, state.siteOn], ["", true]);
  assert.equal((await b.ask({ type: "set-site", on: false, tabId: 1 })).siteOn, true, "nothing to turn off");
  assert.deepEqual(plain(await b.chrome.storage.local.get({ offSites: [] })).offSites, []);
});

// The browser's own downloads the app must not take (bugs.d/fix-addon-takeover.md): asked again as a plain GET, a
// form's answer is the form or its login page, and another extension's download is that extension's to finish.
test("a download from a submitted form or another extension stays with the browser", async () => {
  const b = load();
  const resumed = [];
  b.chrome.downloads.resume = async (id) => { resumed.push(id); };
  b.chrome.downloads.search = async ({ id }) => [{ id, state: "in_progress" }];
  b.chrome.webRequest.onBeforeRequest.fire({ method: "POST", url: "https://bank.example.com/statement", type: "main_frame", tabId: 1 });
  b.chrome.webRequest.onBeforeRequest.fire({ method: "GET", url: "https://a.com/plain.zip", type: "main_frame", tabId: 1 });
  await Promise.all(b.chrome.downloads.onCreated.fire({ id: 1, url: "https://bank.example.com/statement", state: "in_progress" }));
  await Promise.all(b.chrome.downloads.onCreated.fire({ id: 2, url: "https://a.com/x.zip", byExtensionId: "abcdefghijklmnop", state: "in_progress" }));
  assert.deepEqual(b.sent, [], "neither is handed to the app");
  assert.equal(b.ui.at(-1), true, "the browser's panel shows the downloads it keeps");
  await Promise.all(b.chrome.downloads.onCreated.fire({ id: 3, url: "https://a.com/plain.zip", state: "in_progress" }));
  assert.deepEqual(b.sent.map((m) => m.urls[0]), ["https://a.com/plain.zip"], "a link the browser asked for plainly still goes");
  assert.equal(b.sent[0].takeover, true, "the app is told it's the browser's own download, so a page in its place is refused");
  // Two minutes on, a plain link to the form's address goes to the app again.
  const now = b.get("Date").now;
  b.get("Date").now = () => now() + 3 * 60 * 1000;
  await Promise.all(b.chrome.downloads.onCreated.fire({ id: 4, url: "https://bank.example.com/statement", state: "in_progress" }));
  b.get("Date").now = now;
  assert.deepEqual(b.sent.map((m) => m.urls[0]), ["https://a.com/plain.zip", "https://bank.example.com/statement"]);
});

test("the browser's own name for a download goes with it", async () => {
  // Firefox has it at once, as the whole path; Chrome and Edge settle it a moment later (onDeterminingFilename),
  // with a page's download="…" in it.
  const firefox = load();
  firefox.chrome.downloads.search = async ({ id }) => [{ id, state: "in_progress" }];
  await Promise.all(firefox.chrome.downloads.onCreated.fire({ id: 1, url: "https://a.com/get?id=7", filename: "/home/h/Downloads/Report 2026.pdf", state: "in_progress" }));
  assert.equal(firefox.sent[0].name, "Report 2026.pdf");
  const edge = load();
  edge.chrome.downloads.search = async ({ id }) => [{ id, state: "in_progress", filename: "" }];
  edge.chrome.downloads.onDeterminingFilename.fire({ id: 4, url: "https://a.com/blob/123", filename: "Holiday photos.zip" }, () => {});
  await Promise.all(edge.chrome.downloads.onCreated.fire({ id: 4, url: "https://a.com/blob/123", state: "in_progress" }));
  assert.equal(edge.sent[0].name, "Holiday photos.zip");
  const windows = load();
  windows.chrome.downloads.search = async ({ id }) => [{ id, state: "in_progress", filename: "C:\\Users\\h\\Downloads\\set.iso" }];
  await Promise.all(windows.chrome.downloads.onCreated.fire({ id: 5, url: "https://a.com/d", state: "in_progress" }));
  assert.equal(windows.sent[0].name, "set.iso");
  const none = load();
  none.chrome.downloads.search = async ({ id }) => [{ id, state: "in_progress" }];
  await Promise.all(none.chrome.downloads.onCreated.fire({ id: 6, url: "https://a.com/f.zip", state: "in_progress" }));
  assert.equal(none.sent[0].name, undefined, "no name yet: the app names it from the server");
});

test("a download from a Firefox container tab goes with that container's cookies (bugs.d/mdm-fixes.md)", async () => {
  const BOX = "firefox-container-2";
  const tab = { ...PAGE, cookieStoreId: BOX };
  const b = load({ tabs: [tab], native: () => ({ ok: true, found: [] }) });
  const asked = [];
  b.chrome.cookies.getAll = async (q) => {
    asked.push(q.storeId);
    return [{ name: "s", value: q.storeId === BOX ? "box" : "default" }];
  };
  b.chrome.downloads.search = async ({ id }) => [{ id, state: "in_progress" }];
  // The browser's own download, which names its container.
  await Promise.all(b.chrome.downloads.onCreated.fire({ id: 1, url: "https://www.example.com/f.zip", state: "in_progress", cookieStoreId: BOX }));
  // A link's Download Now from the container's tab.
  b.chrome.contextMenus.onClicked.fire({ menuItemId: "hdm-link", linkUrl: "https://www.example.com/b.zip", pageUrl: PAGE.url }, tab);
  await new Promise((r) => setTimeout(r, 20));
  // An item of the tab's list.
  await b.ask({ type: "add", tabId: 1, item: { url: "https://www.example.com/clip.mp4", kind: "video", seen: 1, hidden: false, size: 0 } });
  // Find Files.
  await b.ask({ type: "scan", tabId: 1 });
  const adds = b.sent.filter((m) => m.command === "add");
  assert.ok(adds.length >= 3, JSON.stringify(b.sent.map((m) => m.command)));
  assert.deepEqual(adds.map((m) => m.cookies), adds.map(() => "s=box"));
  assert.equal(b.sent.find((m) => m.command === "scan").cookies, "s=box");
  // A file's preview in the list, which names only its tab's page.
  await b.ask({ type: "media-access", url: "https://www.example.com/clip.mp4", page: PAGE.url });
  assert.equal(b.rules.added.at(-1).action.requestHeaders.find((h) => h.header === "cookie").value, "s=box");
  assert.ok(asked.every((id) => id === BOX), `every lookup in the container: ${asked}`);
  // Chrome's tabs and downloads have no container: the default store, not asked by name.
  const c = load({ tabs: [PAGE] });
  const plainAsk = [];
  c.chrome.cookies.getAll = async (q) => { plainAsk.push(Object.keys(q)); return []; };
  c.chrome.downloads.search = async ({ id }) => [{ id, state: "in_progress" }];
  await Promise.all(c.chrome.downloads.onCreated.fire({ id: 1, url: "https://www.example.com/f.zip", state: "in_progress" }));
  assert.deepEqual(plainAsk, [["url"]]);
});

test("a TikTok file carried to the site's next page isn't carried again to the one after (bugs.d/fix-tiktok-ranges.md)", async () => {
  const profile = "https://www.tiktok.com/@someone";
  const b = load({ tabs: [{ ...TIKTOK, url: profile }] });
  const update = async (url) => { b.chrome.tabs.onUpdated.fire(1, { url }); await b.get("noting"); };
  await update(profile);
  await b.respond({ url: clip("v"), responseHeaders: headers({ "content-type": "video/mp4", "content-length": "3326696" }) });
  await update(`${profile}/video/77`);
  assert.equal((await b.items()).length, 1, "carried once, to the video opened from the profile");
  await update(`${profile}/video/78`);
  assert.deepEqual(await b.items(), [], "not again: it was the last page's guess, not something it played");
  // One the second page played itself is carried on.
  await update(profile);
  await b.respond({ url: clip("w"), responseHeaders: headers({ "content-type": "video/mp4", "content-length": "3326696" }) });
  await update(`${profile}/video/79`);
  await b.respond({ url: clip("x"), responseHeaders: headers({ "content-type": "video/mp4", "content-length": "3326696" }) });
  await update(`${profile}/video/80`);
  assert.deepEqual((await b.items()).map((i) => i.url), [clip("x")]);
});

test("the right-click menu's words come from the app in its language, English when it doesn't answer", async () => {
  const words = {
    "extension.menu.downloadNowWith": "Descargar ahora con Herb's Download Manager",
    "extension.menu.addToQueueIn": "Añadir a la cola de Herb's Download Manager",
    "extension.menu.media": "Herb's Download Manager: medios de esta página",
    "extension.menu.downloadNow": "Descargar ahora",
    "extension.menu.addToQueue": "Añadir a la cola",
    "extension.menu.kind.stream": "Transmisión de video",
  };
  const b = load({ tabs: [PAGE], native: (m) => (m.command === "words" ? { ok: true, words } : { ok: true }) });
  await b.get("makeMenu")();
  assert.equal(b.menus.get("hdm-link").title, words["extension.menu.downloadNowWith"]);
  assert.equal(b.menus.get("hdm-link-queue").title, words["extension.menu.addToQueueIn"]);
  await b.chrome.storage.session.set({ "media-1": [{ url: "https://cdn.example.com/v/master.m3u8", kind: "stream", seen: 1, hidden: false, size: 0, qualities: [{ lines: 720 }] }] });
  await b.get("refreshMenu")();
  assert.equal(b.menus.get("hdm-media").title, words["extension.menu.media"]);
  assert.equal(b.menus.get("hdm-media-0").title, "Song | Band · Transmisión de video · 720p");
  assert.equal(b.menus.get("hdm-media-0-now").title, "Descargar ahora");
  assert.equal(b.menus.get("hdm-media-0-queue").title, "Añadir a la cola");
  // The app's language changed: the next time its words are asked (the list, the page's button), the menu follows.
  words["extension.menu.downloadNowWith"] = "Download Now, in another language";
  b.get("wordsAsked = null");
  await b.ask({ type: "words" });
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(b.menus.get("hdm-link").title, "Download Now, in another language");
  const english = load({ native: () => { throw new Error("not installed"); } });
  await english.get("makeMenu")();
  assert.equal(english.menus.get("hdm-link").title, "Download Now with Herb's Download Manager");
  assert.equal(english.menus.get("hdm-link-queue").title, "Add to Queue in Herb's Download Manager");
});

// Settings ▸ Browser's rules (§13.1): the app decides by browser, site and file type, so each takeover names its
// browser and MIME type; a download a rule leaves says so on the button.
test("a taken-over download names its browser and MIME type, and one a rule leaves says why on the button", async () => {
  const edge = load({ userAgent: "Mozilla/5.0 (Macintosh) Chrome/131.0 Safari/537.36 Edg/131.0",
    native: () => ({ ok: false, error: ".pdf files aren't taken over" }) });
  edge.chrome.downloads.search = async ({ id }) => [{ id, state: "in_progress" }];
  await Promise.all(edge.chrome.downloads.onCreated.fire({ id: 1, url: "https://a.com/r.pdf", mime: "application/pdf", state: "in_progress" }));
  assert.equal(edge.sent[0].browser, "Edge");
  assert.equal(edge.sent[0].mime, "application/pdf");
  assert.equal(edge.titles.at(-1), "Left to the browser: .pdf files aren't taken over");
  for (const [agent, name] of [["Mozilla/5.0 (X11; Linux x86_64; rv:146.0) Gecko/20100101 Firefox/146.0", "Firefox"],
    ["Mozilla/5.0 (Windows NT 10.0) Chrome/131.0 Safari/537.36 Vivaldi/7.0", "Vivaldi"], ["Mozilla/5.0 (Macintosh) Chrome/131.0 Safari/537.36", "Chrome"]]) {
    const b = load({ userAgent: agent });
    b.chrome.downloads.search = async ({ id }) => [{ id, state: "in_progress" }];
    await Promise.all(b.chrome.downloads.onCreated.fire({ id: 1, url: "https://a.com/f.zip", state: "in_progress" }));
    assert.equal(b.sent[0].browser, name, agent);
    assert.equal("mime" in b.sent[0], false, "no MIME type when the browser gives none");
  }
});

// The switch and the app's From browsers box are one setting (§13.1): the switch tells the app, and the app's wins
// when the list opens.
test("Take over downloads is told to the app, and the app's own value wins when the list opens", async () => {
  let appOn = true;
  const b = load({ tabs: [PAGE], userAgent: "Mozilla/5.0 Chrome/131.0",
    native: (m) => (m.command === "browser" ? { ok: true, on: m.on === undefined ? appOn : (appOn = m.on) } : { ok: true }) });
  await b.ask({ type: "set-on", on: false, tabId: 1 });
  assert.deepEqual(plain(b.kept.at(-1)), { command: "browser", browser: "Chrome", on: false });
  appOn = true;
  assert.equal((await b.ask({ type: "state", tabId: 1 })).on, false, "without sync, what's kept here");
  assert.equal((await b.ask({ type: "state", tabId: 1, sync: true })).on, true, "the app's box ticked again wins");
  assert.deepEqual(plain(b.kept.at(-1)), { command: "browser", browser: "Chrome" }, "asked without a value");
  const closed = load({ tabs: [PAGE], native: () => { throw new Error("no host"); } });
  assert.equal((await closed.ask({ type: "set-on", on: false, tabId: 1 })).on, false, "the switch works with the app closed");
});

// The list's Downloads (§13.2): the app's list and buttons through hdm; the button counts running downloads in blue.
test("the list's Downloads asks the app, its buttons send control, and the button counts the running ones in blue", async () => {
  const downloads = [{ id: 4, name: "a.iso", state: "downloading" }, { id: 5, name: "b.zip", state: "waiting" }, { id: 6, name: "c.pdf", state: "finished" }];
  const b = load({ tabs: [PAGE], native: (m) => (m.command === "list" ? { ok: true, downloads, queue: true } : { ok: true }) });
  const answer = await b.ask({ type: "downloads" });
  assert.deepEqual(plain(b.kept[0]), { command: "list", filter: "recent" });
  assert.equal(answer.downloads.length, 3);
  assert.deepEqual(plain(b.badges.at(-1)), { tabId: 1, text: "1" }, "one running");
  assert.equal(b.colors.at(-1).color, "#007aff", "in the app's blue");
  await b.ask({ type: "control", action: "pause", id: 4 });
  assert.deepEqual(plain(b.kept.find((m) => m.command === "control")), { command: "control", action: "pause", ids: [4] });
  await b.ask({ type: "control", action: "stop-all" });
  assert.deepEqual(plain(b.kept.filter((m) => m.command === "control").at(-1)), { command: "control", action: "stop-all" });
  downloads[0].state = "paused";
  await b.ask({ type: "downloads" });
  assert.deepEqual(plain(b.badges.at(-1)), { tabId: 1, text: "" }, "none running: the tab's own count again");
  assert.deepEqual(b.colors.at(-1).color, [95, 99, 104, 255], "in the browser's own colour");
  const closed = load({ tabs: [PAGE], native: () => { throw new Error("no host"); } });
  assert.equal((await closed.ask({ type: "downloads" })).ok, false, "the app closed: the list says so");
});
