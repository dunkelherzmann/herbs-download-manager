// The page's button (extension/content.js, SPECIFICATION.md §13) run in Node with a stand-in page: every element,
// the window and the document are one do-anything object, so the script loads and its listeners can be called
// directly. `node --test tests/extension`.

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

// Loads content.js: the window's listeners, by type, and what it sent the extension.
function loadContent() {
  const page = anything();
  const listeners = {};
  const sent = [];
  const window = {
    addEventListener: (type, fn, options) => (listeners[type] ||= []).push({ fn, options }),
    removeEventListener: () => {},
  };
  const chrome = { runtime: { id: "x", getURL: (p) => p, sendMessage: async (m) => { sent.push(m); return {}; }, onMessage: { addListener: () => {} } } };
  const context = vm.createContext({
    chrome, console, URL, setTimeout, clearTimeout, setInterval, clearInterval, Promise,
    document: page, location: page, navigator: page, getComputedStyle: () => page, matchMedia: () => ({ matches: false }),
    requestAnimationFrame: () => 0, MutationObserver: function () { return { observe() {}, disconnect() {} }; },
    ResizeObserver: function () { return { observe() {}, disconnect() {} }; },
    innerWidth: 400, innerHeight: 800, postMessage: () => {},
  });
  context.window = context;
  context.addEventListener = window.addEventListener;
  context.removeEventListener = window.removeEventListener;
  const file = path.join(__dirname, "..", "..", "extension", "content.js");
  vm.runInContext(fs.readFileSync(file, "utf8"), context, { filename: "content.js" });
  return { listeners, sent, host: page };
}

// A press at the window's capture whose path runs through the button's host.
function press(type, host, isTrusted) {
  const event = { type, isTrusted, stopped: false, composedPath: () => [host], stopImmediatePropagation() { this.stopped = true; },
    preventDefault() {}, stopPropagation() {} };
  return event;
}

test("a press the page made up (not the person's) on the button is ignored: no download, and the page still sees it", () => {
  const { listeners, sent, host } = loadContent();
  for (const type of ["click", "pointerdown", "pointerup", "contextmenu", "touchend"]) {
    const captured = (listeners[type] || []).filter((l) => l.options && l.options.capture);
    assert.ok(captured.length, `content.js listens for ${type} at the window's capture`);
    const fake = press(type, host, false);
    for (const l of captured) l.fn(fake);
    assert.equal(fake.stopped, false, `a script's ${type} goes on to the page as any other event`);
  }
  assert.deepEqual(sent.filter((m) => m.type === "page-button"), [], "nothing was asked of background.js");
  // The person's own press is taken by the button and goes no further.
  const real = press("click", host, true);
  for (const l of listeners.click.filter((l) => l.options && l.options.capture)) {
    try { l.fn(real); } catch { /* the stand-in page can't play the press out */ }
  }
  assert.equal(real.stopped, true, "a real click is the button's");
});
