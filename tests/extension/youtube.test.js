// youtube.js (§15) in a stand-in page: what it changes in YouTube's own answers before its player reads them.
const test = require("node:test");
const assert = require("node:assert");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const SOURCE = fs.readFileSync(path.join(__dirname, "../../extension/youtube.js"), "utf8");

// A page with just what youtube.js reaches for as it starts; `answers` are what the page's fetch gives back by address.
function page(answers = {}) {
  const window = {
    location: { href: "https://music.youtube.com/watch?v=abc", origin: "https://music.youtube.com", search: "?v=abc", pathname: "/watch" },
    addEventListener() {},
    postMessage() {},
    document: { getElementById: () => null, querySelectorAll: () => [] },
    fetch: async (input) => new Response(answers[typeof input === "string" ? input : input.url] || "{}"),
    XMLHttpRequest: function () {},
    JSON: { parse: JSON.parse, stringify: JSON.stringify },
    Response, Request, URL, URLSearchParams, TextEncoder, TextDecoder, Uint8Array, ArrayBuffer, BigInt, Map, Set, Promise,
    Object, Array, Number, String, Error, Math, Date, atob,
  };
  window.XMLHttpRequest.prototype = { open() {}, send() {} };
  window.window = window;
  window.globalThis = window;
  vm.createContext(window);
  vm.runInContext(SOURCE, window);
  return window;
}

// A player's answer as YouTube sends it to YouTube Music's site on a phone: the streaming protocol's address and
// settings, and the switch that tells the player not to use them.
const answer = (extra = {}) => ({
  videoDetails: { videoId: "abc" },
  streamingData: { serverAbrStreamingUrl: "https://rr1.googlevideo.com/videoplayback?n=x", adaptiveFormats: [] },
  playerConfig: { mediaCommonConfig: { useServerDrivenAbr: false, mediaUstreamerRequestConfig: { videoPlaybackUstreamerConfig: "AAAA" } } },
  ...extra,
});
const sabr = (value) => value.playerConfig.mediaCommonConfig.useServerDrivenAbr;

test("a player told to stream with plain requests is told to use the streaming protocol instead", async () => {
  const w = page({ "https://music.youtube.com/youtubei/v1/player?prettyPrint=false": JSON.stringify(answer()) });
  // The page's first answer, read from its text…
  assert.equal(sabr(w.JSON.parse(JSON.stringify(answer()))), true);
  // …or given to it whole…
  w.ytInitialPlayerResponse = answer();
  assert.equal(sabr(w.ytInitialPlayerResponse), true);
  // …and the player's later requests for one, read as JSON or as text.
  const fetched = await w.fetch("https://music.youtube.com/youtubei/v1/player?prettyPrint=false", { method: "POST" });
  assert.equal(sabr(JSON.parse(await fetched.clone().text())), true);
  assert.equal(sabr(await fetched.json()), true);
});

test("an answer without the protocol's address or settings, and other JSON, are left as they are", async () => {
  const w = page();
  const noAddress = answer({ streamingData: { adaptiveFormats: [] } });
  assert.equal(sabr(w.JSON.parse(JSON.stringify(noAddress))), false);
  const noSettings = answer();
  delete noSettings.playerConfig.mediaCommonConfig.mediaUstreamerRequestConfig;
  assert.equal(sabr(w.JSON.parse(JSON.stringify(noSettings))), false);
  assert.deepEqual(w.JSON.parse('{"a":[1,2]}'), { a: [1, 2] });
  assert.equal(w.JSON.parse("3"), 3);
});
