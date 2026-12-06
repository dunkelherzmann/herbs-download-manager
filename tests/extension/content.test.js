// The page's button (extension/content.js, SPECIFICATION.md §13) run in Node with a stand-in page: the button's own
// elements are small stand-ins that keep their classes, attributes and children; the page holds one video (or
// picture) under the pointer; everything else is a do-anything object, so the script loads and its listeners at the
// window can be called as the browser would. `node --test tests/extension`.

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

// An object that answers anything: each property is itself, a call returns itself, and it reads as 0 or "".
function anything() {
  const fn = function () {};
  const proxy = new Proxy(fn, {
    get: (_, key) => {
      if (key === Symbol.toPrimitive) return (hint) => (hint === "number" ? 0 : "");
      if (key === "then") return undefined; // not a promise
      return proxy;
    },
    set: () => true,
    apply: () => proxy,
    construct: () => proxy,
  });
  return proxy;
}

const RECT = { left: 100, top: 100, right: 122, bottom: 122, width: 22, height: 22 };

// An element of the button's shadow root (or an <option>): its classes, attributes, children and text.
class El {
  constructor(tag, id, props = {}) {
    Object.assign(this, { tag, id, parent: null, children: [], hidden: false, textContent: "", title: "", value: "", dataset: {} }, props);
    this.attrs = new Map();
    this.style = { setProperty() {} };
    const classes = new Set();
    this.classList = {
      add: (...c) => c.forEach((x) => classes.add(x)), remove: (...c) => c.forEach((x) => classes.delete(x)),
      contains: (c) => classes.has(c), toggle: (c, on) => ((on ?? !classes.has(c)) ? classes.add(c) : classes.delete(c)),
    };
    Object.defineProperty(this, "className", { set: (v) => { classes.clear(); String(v).split(/\s+/).filter(Boolean).forEach((c) => classes.add(c)); }, get: () => [...classes].join(" ") });
  }
  setAttribute(k, v) { this.attrs.set(k, String(v)); }
  getAttribute(k) { return this.attrs.has(k) ? this.attrs.get(k) : null; }
  hasAttribute(k) { return this.attrs.has(k); }
  removeAttribute(k) { this.attrs.delete(k); }
  toggleAttribute(k, on) { if (on) this.attrs.set(k, ""); else this.attrs.delete(k); }
  // A <select>, as a browser's, takes its first option's value until another is chosen.
  append(...kids) { for (const k of kids) { if (this.tag === "select" && !this.children.length) this.value = k.value; k.parent = this; this.children.push(k); } }
  replaceChildren() { this.children = []; if (this.tag === "select") this.value = ""; }
  contains(x) { for (let e = x; e; e = e.parent) if (e === this) return true; return false; }
  closest(sel) { for (let e = this; e; e = e.parent) if (sel === "button" && e.tag === "button") return e; return null; }
  matches() { return false; }
  addEventListener() {}
  getBoundingClientRect() { return RECT; }
}

// Loads content.js over a page holding `under` (a video, a picture) at every point. `answers(message)` is what
// background.js answers. Returns the window's listeners, what was sent, the shadow root's parts and `fire`.
function loadContent({ under = "video", answers = () => ({}), userAgent = "Mozilla/5.0 (Macintosh)", hello = {} } = {}) {
  const listeners = {};
  // What background.js sends the page (its onMessage listeners): `tell(message)`.
  const heard = [];
  const sent = [];
  // Each ResizeObserver content.js makes, with what it watches: `resized(el)` runs those watching el.
  const resizers = [];
  const resized = (el) => { for (const r of resizers) if (r.watched.includes(el)) r.cb([{ target: el }]); };
  const parts = {};
  const make = (tag, id, props) => (parts[id] = new El(tag, id, props));
  const ask = make("div", "ask");
  for (const id of ["quality", "formats", "plain"]) ask.append(make("div", id));
  parts.quality.append(make("div", "quality-title"), make("select", "pick"));
  parts.formats.append(make("div", "formats-title"), make("div", "why"));
  // The format buttons content.js writes into its pop-up.
  const formatButtons = [];
  parts.plain.append(make("button", "get"));
  ask.append(make("button", "keep"), make("button", "drop"));
  const button = make("button", "dm");
  const selectors = { "#dm": button, "#ask": ask, "#formats": parts.formats, "#formats .why": parts.why, "#formats .title": parts["formats-title"],
    "#quality": parts.quality, "#quality .title": parts["quality-title"], "#pick": parts.pick, "#plain": parts.plain, "#get": parts.get,
    "#keep": parts.keep, "#drop": parts.drop, img: new El("img", "img") };
  const root = { querySelector: (s) => selectors[s] || anything(), querySelectorAll: (s) => (s === "[data-format]" ? formatButtons : []),
    elementFromPoint: () => parts.pressing, activeElement: null, elementsFromPoint: () => [], append() {} };
  Object.defineProperty(root, "innerHTML", { set(html) {
    for (const [, f] of html.matchAll(/data-format="(\w+)"/g)) formatButtons.push(make("button", f, { dataset: { format: f } }));
    parts.formats.append(...formatButtons);
  } });
  const host = { style: { setProperty() {} }, attachShadow: () => root, isConnected: true, remove() {} };

  class HTMLElement {}
  class HTMLMediaElement extends HTMLElement {}
  class HTMLVideoElement extends HTMLMediaElement {}
  class HTMLAudioElement extends HTMLMediaElement {}
  class HTMLImageElement extends HTMLElement {}
  class HTMLEmbedElement extends HTMLElement {}
  class HTMLObjectElement extends HTMLElement {}
  const big = { left: 0, top: 0, right: 400, bottom: 300, width: 400, height: 300 };
  const element = under === "video"
    ? Object.assign(new HTMLVideoElement(), { currentSrc: "https://example.org/v.m3u8", duration: 30, videoWidth: 1280, videoHeight: 720 })
    : Object.assign(new HTMLImageElement(), { currentSrc: "https://example.org/p.jpg" });
  Object.assign(element, { isConnected: true, getBoundingClientRect: () => big, closest: () => null, querySelector: () => null, parentElement: null });

  const document = new Proxy({
    createElement: (tag) => (tag === "herbs-dm-button" ? host : new El(tag, tag)),
    elementsFromPoint: () => [element], querySelectorAll: () => [], baseURI: "https://example.org/page",
    body: { append() {} }, documentElement: { append() {} },
  }, { get: (t, k) => (k in t ? t[k] : anything()) });
  const window = {
    addEventListener: (type, fn, options) => (listeners[type] ||= []).push({ fn, options }),
    removeEventListener: () => {},
  };
  const chrome = { runtime: { id: "x", getURL: (p) => p, getManifest: () => ({ version: "1" }), onMessage: { addListener: (f) => heard.push(f) },
    sendMessage: async (m) => { sent.push(m); return m.type === "hello" ? { script: "1", ...hello } : answers(m); } } };
  const context = vm.createContext({
    chrome, console, URL, setTimeout, clearTimeout, setInterval, clearInterval, Promise, document,
    HTMLElement, HTMLMediaElement, HTMLVideoElement, HTMLAudioElement, HTMLImageElement, HTMLEmbedElement, HTMLObjectElement,
    location: { href: "https://example.org/page", hostname: "example.org", pathname: "/page", origin: "https://example.org" },
    navigator: { userAgent, maxTouchPoints: 0 },
    getComputedStyle: () => ({ backgroundImage: "", pointerEvents: "auto" }), matchMedia: () => ({ matches: false }),
    requestAnimationFrame: (cb) => { cb(); return 0; }, MutationObserver: function () { return { observe() {}, disconnect() {} }; },
    ResizeObserver: function (cb) { const r = { cb, watched: [] }; resizers.push(r); return { observe: (el) => r.watched.push(el), disconnect() {} }; },
    innerWidth: 1200, innerHeight: 800, postMessage: () => {},
  });
  context.window = context;
  context.top = context;
  context.addEventListener = window.addEventListener;
  context.removeEventListener = window.removeEventListener;
  const file = path.join(__dirname, "..", "..", "extension", "content.js");
  vm.runInContext(fs.readFileSync(file, "utf8"), context, { filename: "content.js" });

  // The browser sending `type` to the window's listeners: a press on `on` (one of the button's parts), or elsewhere.
  const fire = (type, { on = null, isTrusted = true, pointerType = "mouse" } = {}) => {
    parts.pressing = on;
    const event = { type, isTrusted, pointerType, clientX: 110, clientY: 110, key: type === "keydown" ? "Escape" : undefined, stopped: false, prevented: false,
      composedPath: () => (on ? [host] : [element]), stopImmediatePropagation() { this.stopped = true; }, preventDefault() { this.prevented = true; }, stopPropagation() {} };
    for (const l of listeners[type] || []) if (!event.stopped) l.fn(event);
    return event;
  };
  // The person clicks `on`: the pointer goes down, up, then the click.
  const click = (on) => { fire("pointerdown", { on }); fire("mousedown", { on }); fire("pointerup", { on }); fire("mouseup", { on }); return fire("click", { on }); };
  const tell = (message) => heard.forEach((f) => f(message, {}, () => {}));
  return { listeners, sent, host, parts, fire, click, resized, tell };
}

const settle = () => new Promise((r) => setTimeout(r, 0));
const pageButtons = (sent) => sent.filter((m) => m.type === "page-button" && !m.check);

test("a press the page made up (not the person's) on the button is ignored: no download, and the page still sees it", () => {
  const { listeners, sent, fire, parts } = loadContent();
  fire("mousemove");
  for (const type of ["click", "pointerdown", "pointerup", "contextmenu", "touchend"]) {
    const captured = (listeners[type] || []).filter((l) => l.options && l.options.capture);
    assert.ok(captured.length, `content.js listens for ${type} at the window's capture`);
    const fake = fire(type, { on: parts.dm, isTrusted: false });
    assert.equal(fake.stopped, false, `a script's ${type} goes on to the page as any other event`);
  }
  assert.equal(parts.ask.classList.contains("open"), false, "a made-up click opens nothing");
  assert.deepEqual(pageButtons(sent), [], "nothing was asked of background.js");
  // The person's own press is taken by the button and goes no further.
  assert.equal(fire("click", { on: parts.dm }).stopped, true, "a real click is the button's");
});

test("a click on the button over a video opens its pop-up with Quality and Download as, and downloads nothing", async () => {
  const answers = (m) => (m.type === "page-formats"
    ? { ok: true, formats: { mp4: true, mkv: true, aac: true, mp3: false }, qualities: [{ lines: 1080, bandwidth: 4.2e6 }, { lines: 720, bandwidth: 2.5e6 }] }
    : { ok: true });
  const { sent, parts, fire, click } = loadContent({ answers });
  fire("mousemove");
  assert.ok(parts.dm.classList.contains("shown"), "the button shows over the video");
  click(parts.dm);
  await settle();
  assert.ok(parts.ask.classList.contains("open"), "the click opened the pop-up");
  assert.deepEqual(pageButtons(sent), [], "and started no download");
  assert.equal(parts.formats.hidden, false, "Download as is offered");
  assert.equal(parts.quality.hidden, false, "Quality is offered for a stream with more than one");
  assert.deepEqual(parts.pick.children.map((o) => [o.value, o.textContent]),
    [["highest", "Highest"], ["1080", "1080p · 4.2 Mb/s"], ["720", "720p · 2.5 Mb/s"]]);
  assert.equal(parts.pick.value, "highest", "Highest is the one chosen at first (enhancements.md 2026-12-06)");
  assert.deepEqual(parts.formats.children.filter((c) => c.tag === "button").map((b) => b.dataset.format), ["mp4", "mp3"],
    "Download as: MP4 video and MP3 sound only (enhancements.md 2026-12-06)");
  assert.equal(parts.mp3.getAttribute("aria-disabled"), "true", "a format it can't have is dimmed");
  assert.equal(parts.plain.hidden, true, "no plain Download beside the formats");

  // MP4 in 720p: downloaded in that format and quality, and the pop-up closes.
  parts.pick.value = "720";
  click(parts.mp4);
  await settle();
  await settle();
  assert.equal(parts.ask.classList.contains("open"), false);
  assert.deepEqual(pageButtons(sent).map((m) => [m.format, m.quality]), [["mp4", "720"]]);
});

test("Android's helper keeps its four formats: MP4 and MKV video, AAC and MP3 sound", async () => {
  const answers = (m) => (m.type === "page-formats" ? { ok: true, formats: { mp4: true, mkv: true, aac: true, mp3: true } } : { ok: true });
  const { sent, parts, fire, click } = loadContent({ answers, userAgent: "Mozilla/5.0 (Android 16; Mobile; rv:146.0) Gecko/146.0 Firefox/146.0" });
  fire("mousemove");
  click(parts.dm);
  await settle();
  assert.deepEqual(parts.formats.children.filter((c) => c.tag === "button").map((b) => b.dataset.format), ["mp4", "mkv", "aac", "mp3"]);
  click(parts.aac);
  await settle();
  await settle();
  assert.deepEqual(pageButtons(sent).map((m) => m.format), ["aac"]);
});

test("a sound format is downloaded with no quality: the sound has only one", async () => {
  const answers = (m) => (m.type === "page-formats"
    ? { ok: true, formats: { mp4: true, mkv: true, aac: true, mp3: true }, qualities: [{ lines: 1080 }, { lines: 720 }] } : { ok: true });
  const { sent, parts, fire, click } = loadContent({ answers });
  fire("mousemove");
  click(parts.dm);
  await settle();
  parts.pick.value = "720";
  click(parts.mp3);
  await settle();
  await settle();
  assert.deepEqual(pageButtons(sent).map((m) => [m.format, m.quality]), [["mp3", ""]]);
});

test("YouTube's qualities are listed with their sizes, the best first and chosen, with no Auto", async () => {
  const answers = (m) => (m.type === "page-formats"
    ? { ok: true, youtube: true, formats: { mp4: true, mkv: true, aac: true, mp3: false }, qualities: [{ lines: 1080, size: 52e6 }, { lines: 360, size: 9e6 }] } : {});
  const { parts, fire, click } = loadContent({ answers });
  fire("mousemove");
  click(parts.dm);
  await settle();
  assert.deepEqual(parts.pick.children.map((o) => [o.value, o.textContent]), [["1080", "1080p · 52 MB"], ["360", "360p · 9 MB"]]);
});

test("over a picture the pop-up offers a plain Download, Cancel and Hide; Download hands it over", async () => {
  const { sent, parts, fire, click } = loadContent({ under: "image", answers: () => ({ ok: true }) });
  fire("mousemove");
  click(parts.dm);
  await settle();
  assert.ok(parts.ask.classList.contains("open"));
  assert.equal(parts.plain.hidden, false, "Download is offered");
  assert.equal(parts.formats.hidden, true, "no formats for a picture");
  assert.equal(parts.quality.hidden, true, "no quality for a picture");
  assert.deepEqual(sent.filter((m) => m.type === "page-formats"), [], "a picture asks background.js nothing until it's chosen");
  click(parts.get);
  await settle();
  await settle();
  assert.deepEqual(pageButtons(sent).map((m) => [m.player.kind, m.format, m.quality]), [["image", "", ""]]);
});

test("a right-click on the button no longer hides it: it opens the same pop-up, and the browser's menu stays shut", async () => {
  const { sent, parts, fire } = loadContent({ under: "image" });
  fire("mousemove");
  fire("pointerdown", { on: parts.dm });
  const menu = fire("contextmenu", { on: parts.dm });
  await settle();
  assert.equal(menu.prevented, true, "the browser's own menu doesn't open");
  assert.ok(parts.dm.classList.contains("shown"), "the button is still there");
  assert.ok(parts.ask.classList.contains("open"), "its pop-up opened");
  assert.deepEqual(pageButtons(sent), []);
});

test("a long press on a touch screen opens the pop-up, and the tap that ends it leaves it open", async () => {
  const { parts, fire } = loadContent({ under: "image" });
  fire("mousemove");
  fire("pointerdown", { on: parts.dm, pointerType: "touch" });
  fire("contextmenu", { on: parts.dm, pointerType: "touch" });
  fire("pointerup", { on: parts.dm, pointerType: "touch" });
  fire("click", { on: parts.dm, pointerType: "touch" });
  await settle();
  assert.ok(parts.ask.classList.contains("open"));
});

test("Cancel, a second click on the button, a press elsewhere and Escape each close the pop-up; Hide takes the button away", async () => {
  const { parts, fire, click } = loadContent({ under: "image" });
  fire("mousemove");
  const isOpen = () => parts.ask.classList.contains("open");
  click(parts.dm);
  assert.ok(isOpen());
  click(parts.keep);
  assert.equal(isOpen(), false, "Cancel");
  click(parts.dm);
  click(parts.dm);
  assert.equal(isOpen(), false, "a second click on the button");
  click(parts.dm);
  fire("pointerdown");
  assert.equal(isOpen(), false, "a press elsewhere on the page");
  click(parts.dm);
  fire("keydown");
  assert.equal(isOpen(), false, "Escape");
  click(parts.dm);
  click(parts.drop);
  assert.equal(isOpen(), false);
  assert.equal(parts.dm.classList.contains("shown"), false, "Hide took the button away");
  fire("mousemove");
  assert.equal(parts.dm.classList.contains("shown"), false, "and it stays off that picture");
});

test("a pop-up taller than its frame (a framed player with qualities) drops its titles, so Cancel and Hide stay in sight", async () => {
  const answers = (m) => (m.type === "page-formats"
    ? { ok: true, formats: { mp4: true, mkv: true, aac: true, mp3: true }, qualities: [{ lines: 1080, bandwidth: 4.2e6 }, { lines: 720, bandwidth: 2.5e6 }] }
    : { ok: true });
  const { parts, fire, click } = loadContent({ answers });
  // The frame is 800 px high: a pop-up 900 px high doesn't fit, one 300 px high does.
  let tall = true;
  parts.ask.getBoundingClientRect = () => ({ ...RECT, height: tall && !parts.ask.classList.contains("compact") ? 900 : 300 });
  fire("mousemove");
  click(parts.dm);
  await settle();
  assert.ok(parts.ask.classList.contains("compact"), "too tall: compact");
  const source = fs.readFileSync(path.join(__dirname, "..", "..", "extension", "content.js"), "utf8");
  assert.ok(source.includes('<select id="pick" aria-label="Quality"'), "Quality's list keeps its name without its title");
  click(parts.keep);
  tall = false;
  click(parts.dm);
  await settle();
  assert.equal(parts.ask.classList.contains("compact"), false, "room enough: its titles show");
});

test("a dimmed format's reason that still overflows a compact pop-up takes Quality's place; the quality picked still applies", async () => {
  const answers = (m) => (m.type === "page-formats"
    ? { ok: true, formats: { mp4: true, mkv: true, aac: true, mp3: false }, qualities: [{ lines: 1080, bandwidth: 4.2e6 }, { lines: 720, bandwidth: 2.5e6 }] }
    : m.check ? { ok: false, error: "Its sound is AAC" } : { ok: true });
  const { sent, parts, fire, click } = loadContent({ answers });
  // Compact fits until the reason shows; without Quality it fits again.
  parts.ask.getBoundingClientRect = () => ({ ...RECT,
    height: !parts.ask.classList.contains("compact") ? 900 : parts.formats.classList.contains("explained") && !parts.ask.classList.contains("terse") ? 900 : 300 });
  fire("mousemove");
  click(parts.dm);
  await settle();
  assert.ok(parts.ask.classList.contains("compact") && !parts.ask.classList.contains("terse"), "compact, Quality shown");
  parts.pick.value = "720";
  click(parts.mp3);
  await settle();
  await settle();
  assert.equal(parts.why.textContent, "Its sound is AAC");
  assert.ok(parts.ask.classList.contains("terse"), "the reason takes Quality's place");
  assert.ok(fs.readFileSync(path.join(__dirname, "..", "..", "extension", "content.js"), "utf8").includes("#ask.terse #quality { display: none; }"));
  click(parts.mp4);
  await settle();
  await settle();
  assert.deepEqual(pageButtons(sent).map((m) => [m.format, m.quality]), [["mp4", "720"]], "the quality picked before");
});

test("a pop-up that grows while open (the app's words arriving) is placed again, so it keeps its gap from the button", async () => {
  const answers = (m) => (m.type === "page-formats" ? { ok: true, formats: { mp4: true, mkv: true, aac: true, mp3: true } } : { ok: true });
  const { parts, fire, click, resized } = loadContent({ answers });
  let width = 200;
  parts.ask.getBoundingClientRect = () => ({ ...RECT, width, height: 300 });
  fire("mousemove");
  click(parts.dm);
  await settle();
  const before = parts.ask.style.left;
  width = 260;
  resized(parts.ask);
  assert.notEqual(parts.ask.style.left, before, "placed again for its new width");
  click(parts.keep);
  const closed = parts.ask.style.left;
  width = 300;
  resized(parts.ask);
  assert.equal(parts.ask.style.left, closed, "a closed pop-up isn't placed");
});

test("on a site the list's switch turned off the button never shows, and comes back when it's turned on", async () => {
  const { parts, fire, tell } = loadContent({ hello: { off: true } });
  await settle();
  fire("mousemove");
  assert.equal(parts.dm.classList.contains("shown"), false, "off when the page starts");
  tell({ type: "site-state", off: false });
  fire("mousemove");
  assert.ok(parts.dm.classList.contains("shown"), "on again: the button shows over the video");
  tell({ type: "site-state", off: true });
  assert.equal(parts.dm.classList.contains("shown"), false, "turned off while it showed: it goes at once");
  fire("mousemove");
  assert.equal(parts.dm.classList.contains("shown"), false);
});

test("a download in flight when the site is turned off brings no button back: the refusal that follows stays out of sight", async () => {
  let answer;
  const answers = (m) => (m.type === "page-button" ? new Promise((done) => { answer = done; }) : { ok: true });
  const { parts, fire, click, tell } = loadContent({ under: "image", answers });
  fire("mousemove");
  click(parts.dm);
  await settle();
  click(parts.get);
  await settle();
  await settle();
  assert.ok(answer, "the download was asked for");
  tell({ type: "site-state", off: true });
  answer({ ok: false, error: "turned off on this site" });
  await settle();
  assert.equal(parts.dm.classList.contains("shown"), false, "no red button on a site that is off");
});
