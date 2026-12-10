// A stand-in browser for looking at the list outside the browser (not shipped). Media on 127.0.0.1 are the samples
// serve.sh serves, so thumbnails load; those on example.* never do, so they show their kind's mark.
const SAMPLES = "http://127.0.0.1:8765/samples";
const items = [
  { kind: "youtube", url: "https://www.youtube.com/watch?v=8jPQjjsBbIc", videoId: "8jPQjjsBbIc", title: "How to stay calm when you know you'll be stressed | Daniel Levitin | TED",
    author: "TED", seconds: 740, quality: "720p", qualities: [{ lines: 720, size: 99903265 }, { lines: 480, size: 43436061 }, { lines: 360, size: 21378523 }], sound: 11984389 },
  { kind: "stream", url: "https://cdn.example.net/hls/feed/master.m3u8", seconds: 5011,
    qualities: [{ lines: 1080, bandwidth: 5200000 }, { lines: 798, bandwidth: 2600000 }, { lines: 480, bandwidth: 900000 }],
    sounds: [{ language: "en", name: "English" }, { language: "es", name: "Español" }] },
  { kind: "page-dash", manifest: "<MPD/>", quality: "720p", seconds: 127, sound: true },
  { kind: "video", url: `${SAMPLES}/pier.mp4`, name: "Evening at the pier.mp4", size: 15000 },
  { kind: "video", url: "https://media.example.org/clips/Morning%20walk%20by%20the%20river.mp4", size: 48200000 },
  { kind: "audio", url: "https://media.example.org/talks/interview.mp3", size: 7300000 },
];
// The list's This site switch (`?site=off` starts it off).
let siteOn = new URLSearchParams(location.search).get("site") !== "off";
// The app's words: `?lang=es` answers with Spanish (the language files serve.sh copies), else none (English).
const lang = new URLSearchParams(location.search).get("lang");
const appWords = async () => {
  if (!lang) return {};
  const files = [`extension-pages.${lang}.json`, `extension-menu.${lang}.json`];
  return Object.assign({}, ...(await Promise.all(files.map((f) => fetch(`languages/${f}`).then((r) => r.json())))));
};
// The list's Downloads (§13.2): `?view=downloads` opens on it, `&app=closed` shows the app closed, `&downloads=none` empty.
const params = new URLSearchParams(location.search);
const now = Math.floor(Date.now() / 1000);
const downloads = params.get("downloads") === "none" ? [] : [
  { id: 1, name: "Big Buck Bunny.mp4", state: "downloading", status: "Downloading 33%", downloaded: 12400000, size: 38000000, speed: 2100000 },
  { id: 2, name: "ubuntu-24.04-desktop-amd64.iso", state: "downloading", status: "Downloading 47%", downloaded: 2800000000, size: 5900000000, speed: 9100000 },
  { id: 3, name: "setup-tools.dmg", state: "waiting", status: "Waiting", downloaded: 0, size: 88000000, speed: 0 },
  { id: 4, name: "report.pdf", state: "finished", status: "Finished", downloaded: 2400000, size: 2400000, speed: 0, finished: now - 600 },
  { id: 5, name: "podcast-ep12.mp3", state: "failed", status: "Failed: 404 Not Found", downloaded: 0, size: null, speed: 0 },
  { id: 6, name: "photos-2026.zip", state: "finished", status: "Finished", downloaded: 1000000000, size: 1000000000, speed: 0, finished: now - 3600 },
];
// The Naming Rules page's rules (options.html).
const rules = [{ site: "youtube.com", pattern: "%site - %title", selector: "", replace: [["(Official Video)", ""]], max: 0, folder: "Music", action: "sound" }];
globalThis.chrome = {
  runtime: { getManifest: () => ({ version: "1.30" }), sendMessage: async (m) => {
    if (m.type === "state") return { on: true, action: "download", order: "smart", panelOffered: true, panel: false, items: siteOn ? items : [], site: "example.com", siteOn };
    if (m.type === "set-site") return { siteOn: (siteOn = m.on !== false) };
    if (m.type === "scan") return { ok: true, found: [
      { url: "https://example.com/files/guide.pdf", name: "Travel guide.pdf", size: 2400000, kind: "Document", stream: false },
      { url: `${SAMPLES}/harbour.jpg`, name: "Harbour at dawn.jpg", size: 380000, kind: "Picture", stream: false },
      { url: "https://example.com/files/missing.png", name: "Old map.png", size: 900000, kind: "Picture", stream: false },
      { url: `${SAMPLES}/pier.mp4`, name: "Pier at night.mp4", size: 15000, kind: "Video", stream: false },
      { url: "https://example.com/files/setup.zip", name: "Setup files.zip", size: 152000000, kind: "Archive", stream: false },
    ] };
    if (m.type === "set-on") return { on: m.on };
    if (m.type === "name") return { name: "Feed 2026.mp4" };
    if (m.type === "preview") return { ok: false };
    if (m.type === "words") return { words: await appWords() };
    if (m.type === "downloads") return params.get("app") === "closed" ? { ok: false, error: "Herb's Download Manager isn't running." }
      : { ok: true, downloads, queue: downloads.some((d) => d.state === "waiting") };
    if (m.type === "control" || m.type === "open") return { ok: true };
    return { ok: true };
  } },
  tabs: { query: async () => [{ id: 1, url: "https://www.example.com/watch/feed", title: "Feed 2026 — Watch Online" }],
          onActivated: { addListener() {} }, onUpdated: { addListener() {}, removeListener() {} } },
  storage: {
    session: { get: async (d) => d, onChanged: { addListener() {} } },
    local: { get: async () => ({ rules, newRuleSite: "", "popup-view": params.get("view") || "page" }), set: async () => {}, remove: async () => {} },
  },
};
