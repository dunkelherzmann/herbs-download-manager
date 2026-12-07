// The list's and the Naming Rules page's words (extension/words.js, core/languages/extension-pages.*.json): every text
// those pages show has a key, its English in the page matches the language file's, and the app's words replace it.

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "../..");
const read = (file) => fs.readFileSync(path.join(root, file), "utf8");
const json = (file) => JSON.parse(read(file));
const languages = path.join(root, "core/languages");
const area = (code) => Object.assign({}, ...fs.readdirSync(languages)
  .filter((f) => f.startsWith("extension-") && f.endsWith(`.${code}.json`))
  .map((f) => json(`core/languages/${f}`)));
const english = { ...json("core/languages/en.json"), ...area("en") };
const pages = json("core/languages/extension-pages.en.json");
const spanish = json("core/languages/extension-pages.es.json");

// The keyed texts written in a page: [key, English as the page has it].
function keyedInHtml(html) {
  const found = [];
  const attribute = (tag, name) => {
    const m = tag.match(new RegExp(`\\s${name}="([^"]*)"`));
    return m ? m[1] : null;
  };
  for (const m of html.matchAll(/<([a-z0-9]+)\b((?:[^>"]|"[^"]*")*)>/g)) {
    const [whole, name, attrs] = m;
    const tag = ` ${attrs}`;
    const text = attribute(tag, "data-word");
    if (text) {
      const rest = html.slice(m.index + whole.length);
      const inner = rest.slice(0, rest.indexOf(`</${name}>`));
      found.push([text, inner.replace(/<code>(.*?)<\/code>/g, "`$1`").replace(/<[^>]+>/g, "").replace(/\s+/g, " ").trim()]);
    }
    for (const [data, attr] of [["data-word-title", "title"], ["data-word-label", "aria-label"], ["data-word-placeholder", "placeholder"]]) {
      const key = attribute(tag, data);
      if (key) found.push([key, attribute(tag, attr)]);
    }
  }
  return found;
}

test("every keyed text in the list and the Naming Rules page has its key, with the same English", () => {
  for (const file of ["extension/popup.html", "extension/options.html"]) {
    const keyed = keyedInHtml(read(file));
    assert.ok(keyed.length > 10, `${file} has keyed texts`);
    for (const [key, text] of keyed) {
      assert.ok(key in english, `${file}: ${key} is in the language files`);
      assert.equal(text, english[key], `${file}: ${key}'s English is the language file's`);
    }
  }
});

test("every say(…) in the pages' scripts has its key, with the same English", () => {
  let calls = 0;
  for (const file of ["extension/popup.js", "extension/options.js"]) {
    for (const [, key, text] of read(file).matchAll(/say\("([^"]+)",\s*"((?:[^"\\]|\\.)*)"/g)) {
      calls += 1;
      assert.ok(key in english, `${file}: ${key} is in the language files`);
      assert.equal(JSON.parse(`"${text}"`), english[key], `${file}: ${key}'s English is the language file's`);
    }
  }
  assert.ok(calls > 50, "the scripts' texts go through say");
});

test("the click actions' words match naming.js's English", () => {
  const { ACTIONS } = require("../../extension/naming.js");
  for (const [value, label] of ACTIONS) assert.equal(pages[`extension.options.action.${value}`], label);
});

test("Spanish has every one of the pages' texts, with the same places", () => {
  const places = (t) => [...t.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(",");
  const code = (t) => [...t.matchAll(/`([^`]*)`/g)].map((m) => m[1]).join(",");
  assert.deepEqual(Object.keys(spanish).sort(), Object.keys(pages).sort());
  for (const [key, text] of Object.entries(pages)) {
    assert.notEqual(spanish[key].trim(), "", key);
    assert.equal(places(spanish[key]), places(text), `${key}: the same {places}`);
    assert.equal(code(spanish[key]), code(text), `${key}: the same code parts`);
  }
  assert.equal(pages["extension.options.notice"], english["about.notice"], "the as-is notice is the About window's short form");
});

// A stand-in page: elements with dataset, attributes and children, enough for words.js.
function element(tag, { dataset = {}, attrs = {}, children = [] } = {}) {
  const el = {
    nodeName: tag.toUpperCase(),
    dataset,
    attrs: { ...attrs },
    childNodes: children,
    getAttribute: (n) => (n in el.attrs ? el.attrs[n] : null),
    setAttribute: (n, v) => { el.attrs[n] = v; },
    replaceChildren: (...nodes) => { el.childNodes = nodes; },
    get textContent() { return el.childNodes.map((c) => c.textContent).join(""); },
    set textContent(t) { el.childNodes = [{ nodeName: "#text", textContent: t }]; },
  };
  return el;
}
const textNode = (t) => ({ nodeName: "#text", textContent: t });

function loadWordsJs(elements, chromeApi) {
  global.document = {
    querySelectorAll: () => elements,
    createTextNode: textNode,
    createElement: (tag) => element(tag),
  };
  global.chrome = chromeApi;
  delete require.cache[require.resolve("../../extension/words.js")];
  return require("../../extension/words.js");
}

test("the pages show the app's words, English until it answers, and follow a new language", async () => {
  const heading = element("h1", { dataset: { word: "extension.options.heading" }, children: [textNode("Naming Rules")] });
  const help = element("p", { dataset: { word: "extension.options.help" },
    children: [textNode("In the name: "), element("code", { children: [textNode("%title")] }), textNode(" the title.")] });
  const scan = element("button", { dataset: { wordTitle: "extension.popup.scanTip", wordLabel: "extension.popup.scan" },
    attrs: { title: "Find Files on This Page: look", "aria-label": "Find Files on This Page" } });
  let answer = null;
  let stored = {};
  const w = loadWordsJs([heading, help, scan], {
    storage: { session: { get: async () => ({ "app-words": stored }) } },
    runtime: { sendMessage: async () => answer },
  });

  // No app and nothing kept: the page's English stays.
  let changed = 0;
  let ready = 0;
  await w.loadWords(() => { changed += 1; }, () => { ready += 1; });
  assert.equal(heading.textContent, "Naming Rules");
  assert.equal(scan.getAttribute("aria-label"), "Find Files on This Page");
  assert.deepEqual([ready, changed], [1, 0], "drawn at once; nothing to redraw");

  // The app answers in Spanish: texts, hover texts, labels and code parts change; the page redraws its own texts.
  answer = { words: {
    "extension.options.heading": "Reglas de nombres",
    "extension.options.help": "En el nombre: `%title` el título.",
    "extension.popup.scanTip": "Buscar archivos",
    "extension.popup.scan": "Buscar",
  } };
  await w.loadWords(() => { changed += 1; }, () => { ready += 1; });
  assert.equal(heading.textContent, "Reglas de nombres");
  assert.equal(help.childNodes[1].nodeName, "CODE", "code stays code, never HTML from the file");
  assert.equal(help.childNodes[1].textContent, "%title");
  assert.equal(help.textContent, "En el nombre: %title el título.");
  assert.deepEqual([scan.getAttribute("title"), scan.getAttribute("aria-label")], ["Buscar archivos", "Buscar"]);
  assert.equal(changed, 1);

  // The app doesn't answer (closed, or hdm failing): the kept Spanish stays.
  stored = answer.words;
  answer = { words: {} };
  await w.loadWords(() => { changed += 1; }, () => {});
  assert.equal(heading.textContent, "Reglas de nombres", "no answer keeps the words kept");
  assert.equal(changed, 1);

  // Back to English (a language without these keys): each text goes back to the English it was written with.
  answer = { words: { "extension.ask.hide": "Hide" } };
  await w.loadWords(() => { changed += 1; }, () => {});
  assert.equal(heading.textContent, "Naming Rules");
  assert.equal(w.keyedText(help), "In the name: `%title` the title.");
  assert.equal(scan.getAttribute("title"), "Find Files on This Page: look");
  assert.equal(changed, 2);
});

test("say fills a text's places, in the app's order, and keeps English for a missing key", () => {
  const w = loadWordsJs([], {});
  w.setWords({ "extension.popup.selected": "seleccionados: {count}" });
  assert.equal(w.say("extension.popup.selected", "{count} selected", { count: 3 }), "seleccionados: 3");
  assert.equal(w.say("extension.popup.reload", "Reload"), "Reload");
  assert.equal(w.say("extension.popup.version", "Version {version}", {}), "Version {version}", "an unknown place stays");
});
