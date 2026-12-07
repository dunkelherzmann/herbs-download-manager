// The list's and the Naming Rules page's words, in the app's language (core/languages/extension-pages.*.json), as
// the page's button already speaks it: the words the app last gave first (kept by background.js), then the app's
// answer now; English, as written in the page, until the app answers.
//
// A page's own texts carry their key: `data-word` (the text; `code` in it is written `like this` in a translation),
// `data-word-title`, `data-word-label` (aria-label) and `data-word-placeholder`.

let words = {};

// A text in the app's language, with its `{name}` places filled.
function say(key, english, values) {
  const text = words[key] || english;
  return values ? text.replace(/\{(\w+)\}/g, (m, k) => (k in values ? String(values[k]) : m)) : text;
}

// The English each element was written with, so a second language swap starts from it, not from the first one's.
const writtenIn = new WeakMap();
const ATTRIBUTES = { wordTitle: "title", wordLabel: "aria-label", wordPlaceholder: "placeholder" };

// An element's text as a key's English holds it: its `code` parts between backticks, spaces made single.
function keyedText(el) {
  return [...el.childNodes].map((n) => (n.nodeName === "CODE" ? `\`${n.textContent}\`` : n.textContent)).join("").replace(/\s+/g, " ").trim();
}

// Writes a text with its `code` parts back as code elements (never as HTML: a language file is only text).
function writeKeyed(el, text) {
  el.replaceChildren(...text.split("`").map((part, i) => {
    if (i % 2 === 0) return document.createTextNode(part);
    const code = document.createElement("code");
    code.textContent = part;
    return code;
  }));
}

// Puts every keyed text inside `root` (the page, or a copy of a template) in the app's language.
function sayPage(root = document) {
  const all = root.querySelectorAll("[data-word], [data-word-title], [data-word-label], [data-word-placeholder]");
  for (const el of all) {
    if (!writtenIn.has(el)) {
      const english = {};
      if (el.dataset.word) english.text = keyedText(el);
      for (const [data, attribute] of Object.entries(ATTRIBUTES)) if (el.dataset[data]) english[attribute] = el.getAttribute(attribute) || "";
      writtenIn.set(el, english);
    }
    const english = writtenIn.get(el);
    if (el.dataset.word) writeKeyed(el, say(el.dataset.word, english.text));
    for (const [data, attribute] of Object.entries(ATTRIBUTES)) {
      if (el.dataset[data]) el.setAttribute(attribute, say(el.dataset[data], english[attribute]));
    }
  }
}

// Loads the words: the last ones at once (then `ready` runs, so the page is drawn without waiting for the app), then
// the app's own; `changed` runs when the app's differ (its language changed meanwhile), for the texts a page writes
// itself.
async function loadWords(changed, ready) {
  const pageApi = globalThis.browser ?? chrome;
  let last = {};
  try {
    last = await pageApi.storage.session.get({ "app-words": {} });
  } catch {
    // An older browser without session storage: English until the app answers.
  }
  words = (last && last["app-words"]) || {};
  sayPage();
  if (ready) ready();
  let answer = null;
  try {
    answer = await pageApi.runtime.sendMessage({ type: "words" });
  } catch {
    // The extension's background is restarting: the words kept stay.
  }
  // An answer with no words (the app didn't answer) keeps the ones kept.
  if (answer && answer.words && Object.keys(answer.words).length && JSON.stringify(answer.words) !== JSON.stringify(words)) {
    words = answer.words;
    sayPage();
    if (changed) changed();
  }
}

if (typeof module !== "undefined") module.exports = { say, sayPage, loadWords, keyedText, setWords: (w) => { words = w; } };
