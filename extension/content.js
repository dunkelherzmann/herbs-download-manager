// The Herb's DM button on the files a page shows (SPECIFICATION.md §13, §15): while the pointer is over a sound, a
// picture (a background picture too), a video, an embedded document or a link to a file, a small button with the
// app's icon shows right of its middle (beside a link too small to hold it); a click or a tap opens its pop-up, which
// downloads that file with Herb's Download Manager (background.js finds it and hands it over), in the quality and
// format chosen there, or hides the button. Runs in every page and frame.

(() => {
  const api = globalThis.browser ?? chrome;
  // One copy per frame. A copy left from before the extension was updated or restarted can't reach it any more: the
  // new copy (put into open tabs by background.js) takes over, and the old one takes its button away.
  const alive = () => { try { return !!api.runtime.id; } catch { return false; } };
  const before = globalThis.__herbsDmButton;
  if (before === true || (typeof before === "function" && before())) return;
  globalThis.__herbsDmButton = alive;
  // Listeners on the window and the document, kept so they can be added again: a page that writes a frame of its own
  // (an about:blank frame filled with document.open and write) erases them, while this script stays (§15).
  const listeners = [];
  const on = (target, type, fn, options) => {
    listeners.push([target, type, fn, options]);
    target.addEventListener(type, fn, options);
  };
  // Adding a listener that's still there changes nothing; document.open empties the document, which this sees.
  const relisten = new MutationObserver(() => {
    for (const [target, type, fn, options] of listeners) target.addEventListener(type, fn, options);
  });
  relisten.observe(document, { childList: true });
  // Once the extension is gone (updated, restarted, turned off), this copy stops and takes its button away.
  // Or while the browser's other copy of the extension does the work (background.js, steppedAside).
  let aside = false;
  function orphaned() {
    if (alive() && !aside) return false;
    relisten.disconnect();
    for (const [target, type, fn, options] of listeners) target.removeEventListener(type, fn, options);
    host.remove();
    return true;
  }
  api.runtime.sendMessage({ type: "hello" }).then((a) => { if (a && a.aside) { aside = true; orphaned(); } }).catch(() => {});
  // A finger needs more than a pointer: on a touch screen the button is as big as a phone app's toolbar buttons
  // (Herbert, Android, 2026-12-03: "way too small to tap on it with a finger").
  // Asked when the button is placed. Firefox's engine on a phone can answer "(pointer: coarse)" false (W3Schools' pages
  // on Android, top page and frame alike, got the desktop's 22 px button, 2026-12-03), while "(hover: none)" and the
  // touch points still say a finger: either is a touch screen. A laptop's touch screen has a mouse's hover, and keeps
  // the small button.
  const touch = () =>
    typeof matchMedia === "function" && (matchMedia("(pointer: coarse)").matches || (matchMedia("(hover: none)").matches && navigator.maxTouchPoints > 0));
  let SIZE = touch() ? 44 : 22;
  // How far right of the middle of a picture or video the button's near edge sits: players centre a play button of
  // up to about 68 px there (YouTube's, on a phone and a computer alike), so this leaves a gap of 14 px or more.
  const BESIDE = 48;
  // Pictures smaller than this (icons, avatars, spacers) get no button.
  const PICTURE_MIN = 48;

  // The button lives in its own shadow root, so the page's styles can't reach it. The host itself is a custom element
  // the page never defines, and a page may hide those until they're defined (Reddit's `:not(:defined)` rule made the
  // button invisible and untappable, 2026-12-03): its own style, marked important, outranks every rule of the page.
  const host = document.createElement("herbs-dm-button");
  host.style.setProperty("all", "initial", "important");
  const root = host.attachShadow({ mode: "closed" });
  root.innerHTML = `<style>
    :host { all: initial; }
    #dm { position: fixed; z-index: 2147483647; width: 22px; height: 22px; padding: 0; margin: 0;
      border: 1px solid rgba(255,255,255,0.7); border-radius: 6px; background: rgba(28,28,30,0.78);
      box-shadow: 0 1px 4px rgba(0,0,0,0.4); cursor: pointer; display: none; place-items: center; }
    #dm.shown { display: grid; }
    /* Only where a pointer really hovers: a finger's tap left the button blue on a phone. */
    @media (hover: hover) { #dm:hover { background: rgba(0,122,255,0.95); } }
    #dm:focus-visible, #ask button.keys, #ask select:focus-visible { outline: 2px solid #0a84ff; outline-offset: 1px; }
    img { width: 16px; height: 16px; display: block; pointer-events: none; }
    span { display: none; color: #fff; font: 700 13px/1 system-ui, -apple-system, "Segoe UI", sans-serif; }
    #dm[data-touch] { width: 44px; height: 44px; } #dm[data-touch] img { width: 30px; height: 30px; }
    #dm[data-touch] span { font-size: 24px; }
    #dm.ok { background: #248a3d; } #dm.bad { background: #d70015; }
    #dm.ok img, #dm.bad img { display: none; } #dm.ok .ok, #dm.bad .bad { display: block; }
    #dm.busy img { opacity: 0.5; }
    #ask { position: fixed; z-index: 2147483647; display: none; gap: 6px; padding: 6px; border-radius: 8px;
      background: rgb(28,28,30); border: 1px solid rgba(255,255,255,0.22); box-shadow: 0 2px 8px rgba(0,0,0,0.45);
      color-scheme: dark; }
    #ask.open { display: flex; flex-direction: column; }
    /* A short frame (a framed player, 200 px high on a phone) can't hold the whole pop-up: it scrolls rather than
       cutting off Cancel and Hide, and a reason shown takes the title's place. */
    #ask { max-height: calc(100vh - 8px); overflow-y: auto; box-sizing: border-box; }
    #ask > *, #formats > *, #quality > * { flex-shrink: 0; }
    #formats.explained .title { display: none; }
    /* Still too tall for its frame (a framed player with qualities: Cancel and Hide were cut off, 2026-12-05), it
       drops its two titles; Quality's list keeps its name in its hover text and for screen readers. */
    #ask.compact .title { display: none; }
    /* And with a dimmed format's reason shown it still overflows (Vimeo's frame, 2026-12-05): the reason takes
       Quality's place until the pop-up closes; the quality picked stays the one downloaded. */
    #ask.terse #quality { display: none; }
    /* Two buttons a row, each as wide as the widest label (a Spanish one too) on one line; the texts wrap to that. */
    #ask .row { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
    #ask .title, #ask .why { color: rgba(255,255,255,0.75); font: 500 12px/1.3 system-ui, -apple-system, "Segoe UI", sans-serif; width: 0; min-width: 100%; }
    #ask .why:empty, #ask [hidden] { display: none; }
    #formats, #quality, #plain { display: flex; flex-direction: column; gap: 6px; }
    #formats, #plain { padding-bottom: 6px; border-bottom: 1px solid rgba(255,255,255,0.25); }
    #quality select { box-sizing: border-box; width: 0; min-width: 100%; height: 36px; padding: 0 6px; border: 1px solid rgba(255,255,255,0.55);
      border-radius: 6px; background: rgb(44,44,46); color: #fff; font: 600 13px/1 system-ui, -apple-system, "Segoe UI", sans-serif; cursor: pointer; }
    #ask button[aria-disabled="true"] { opacity: 0.45; }
    #formats button { font-size: 13px; }
    #ask button { box-sizing: border-box; min-width: 72px; height: 36px; padding: 0 10px; white-space: nowrap; border: 1px solid rgba(255,255,255,0.55);
      border-radius: 6px; background: rgb(44,44,46); color: #fff; font: 600 14px/1 system-ui, -apple-system, "Segoe UI", sans-serif; cursor: pointer; }
  </style><button type="button" id="dm"><img alt=""><span class="ok">✓</span><span class="bad">!</span></button>
  <div id="ask" role="dialog" aria-label="Download with Herb's Download Manager, or hide its button here"><div id="quality" hidden><label class="title" for="pick">Quality</label><select id="pick" aria-label="Quality" title="Quality to download (Auto: as in Settings)"></select></div><div id="formats" hidden><div class="title">Download as</div><div class="why" role="status"></div><div class="row"><button type="button" data-format="mp4" title="MP4 video">MP4 video</button><button type="button" data-format="mkv" title="MKV video">MKV video</button></div><div class="row"><button type="button" data-format="aac" title="AAC sound">AAC sound</button><button type="button" data-format="mp3" title="MP3 sound">MP3 sound</button></div></div><div id="plain" hidden><button type="button" id="get">Download</button></div><div class="row"><button type="button" id="keep">Cancel</button><button type="button" id="drop">Hide</button></div></div>`;
  const button = root.querySelector("#dm");
  button.toggleAttribute("data-touch", SIZE === 44);
  const ask = root.querySelector("#ask");
  root.querySelector("img").src = api.runtime.getURL("icons/icon-32.png");

  const FORMAT_WORDS = {
    mp4: ["extension.format.mp4", "MP4 video"],
    mkv: ["extension.format.mkv", "MKV video"],
    aac: ["extension.format.aac", "AAC sound"],
    mp3: ["extension.format.mp3", "MP3 sound"],
  };
  // Each format's hover text.
  const FORMAT_TIPS = {
    mp4: ["extension.format.mp4Tip", "Save the video as MP4"],
    mkv: ["extension.format.mkvTip", "Save the video as MKV: the same picture and sound, never re-encoded"],
    aac: ["extension.format.aacTip", "Save only its sound, as AAC"],
    mp3: ["extension.format.mp3Tip", "Save only its sound as an MP3, converted at the sound's own quality when it isn't MP3"],
  };
  // The extension's texts in the app's language (languages/*.json, `extension.*`), English until the app answers or
  // when it doesn't: a phone set to Spanish showed the long-press pop-up in English (Herbert, 2026-12-04).
  let appWords = {};
  const say = (key, english) => appWords[key] || english;
  const speak = () => {
    ask.setAttribute("aria-label", say("extension.ask.label", "Download with Herb's Download Manager, or hide its button here"));
    root.querySelector("#keep").textContent = say("extension.ask.cancel", "Cancel");
    root.querySelector("#keep").title = say("extension.ask.cancelTip", "Close this without downloading");
    root.querySelector("#drop").textContent = say("extension.ask.hide", "Hide");
    root.querySelector("#drop").title = say("extension.ask.hideTip", "Take the button off this until the page loads again");
    root.querySelector("#get").textContent = say("extension.ask.download", "Download");
    root.querySelector("#get").title = say("extension.ask.downloadTip", "Download it with Herb's Download Manager");
    root.querySelector("#formats .title").textContent = say("extension.format.title", "Download as");
    root.querySelector("#quality .title").textContent = say("extension.quality.title", "Quality");
    root.querySelector("#pick").title = say("extension.quality.tip", "Quality to download (Auto: as in Settings)");
    root.querySelector("#pick").setAttribute("aria-label", say("extension.quality.title", "Quality"));
    for (const b of root.querySelectorAll("[data-format]")) {
      b.textContent = say(...FORMAT_WORDS[b.dataset.format]);
      b.title = say(...FORMAT_TIPS[b.dataset.format]);
    }
  };
  api.runtime.sendMessage({ type: "words" }).then((answer) => {
    if (answer && answer.words) {
      appWords = answer.words;
      speak();
    }
  }).catch(() => {});

  // Manifests the page received in its data replies (content-main.js), handed to background.js.
  on(window, "message", (e) => {
    if (e.source !== window || !e.data || !Array.isArray(e.data.herbsDmManifests) || orphaned()) return;
    const manifests = e.data.herbsDmManifests.filter((m) => m && typeof m.xml === "string")
      .map((m) => ({ xml: m.xml, ids: (Array.isArray(m.ids) ? m.ids : []).map(String).slice(0, 20) }));
    if (manifests.length) api.runtime.sendMessage({ type: "page-manifests", manifests }).catch(() => {});
  });

  const base64 = (buffer) => {
    // A buffer from the page's world (youtube.js's pieces) is copied into this world first: in Firefox a view of the
    // page's buffer can't be cut (subarray reads its constructor through the page's wrapper: "Permission denied").
    const view = new Uint8Array(buffer);
    const bytes = new Uint8Array(view.length);
    try { bytes.set(view); } catch { for (let i = 0; i < view.length; i++) bytes[i] = view[i]; }
    let s = "";
    for (let i = 0; i < bytes.length; i += 32768) s += String.fromCharCode.apply(null, bytes.subarray(i, i + 32768));
    return btoa(s);
  };

  // A whole file the page holds at a blob: address (a video it decrypted itself, as WhatsApp Web plays them): its
  // size and type, or null when it isn't one (a stream's MediaSource can't be read). Only its start is fetched.
  async function blobFacts(src) {
    const stop = new AbortController();
    try {
      const r = await fetch(src, { signal: stop.signal });
      const size = Number(r.headers.get("content-length")) || 0;
      return r.ok && size > 0 ? { size, type: (r.headers.get("content-type") || "").split(";")[0].trim().toLowerCase() } : null;
    } catch {
      return null;
    } finally {
      stop.abort();
    }
  }

  // An address only the page can read: its own blob:, or one of its own site's that its service worker answers
  // (WhatsApp Web plays a status from web.whatsapp.com/stream/video?key=…, which the network answers 404).
  function pageOnly(src) {
    if (/^blob:/.test(src)) return true;
    try {
      return new URL(src).origin === location.origin && !!(navigator.serviceWorker && navigator.serviceWorker.controller);
    } catch {
      return false;
    }
  }

  // Sends that file to the app, a piece at a time (background.js passes each on before the next is read).
  const PIECE = 1 << 20;
  async function feedBlob(feed, src) {
    let failed = null;
    try {
      const reader = (await fetch(src)).body.getReader();
      let held = [];
      let length = 0;
      const send = async () => {
        const piece = new Uint8Array(length);
        let at = 0;
        for (const part of held) {
          piece.set(part, at);
          at += part.length;
        }
        held = [];
        length = 0;
        const answer = await api.runtime.sendMessage({ type: "feed-piece", feed, track: 0, init: false, data: base64(piece) });
        if (!(answer && answer.ok)) throw new Error((answer && answer.error) || "stopped");
      };
      for (;;) {
        const { done, value } = await reader.read();
        if (value) {
          held.push(value);
          length += value.length;
        }
        if (length >= PIECE || (done && length)) await send();
        if (done) break;
      }
    } catch (e) {
      // Stopped in the app: nothing more to say to it.
      if (e && e.message === "stopped") return;
      failed = "The page's copy of the file couldn't be read: play it again and download anew.";
    }
    api.runtime.sendMessage({ type: "feed-end", feed, failed }).catch(() => {});
  }
  api.runtime.onMessage.addListener((message, sender, reply) => {
    if (message.type !== "blob-download") return false;
    feedBlob(message.feed, message.src);
    reply({ ok: true });
    return false;
  });

  // YouTube (youtube.js, in the page's world): what the page plays, and downloads it streams piece by piece. Asked by
  // background.js; each piece goes to it (and on to the app) before the page sends the next.
  if (/(^|\.)youtube(-nocookie)?\.com$/.test(location.hostname)) {
    const pending = new Map();
    const askPage = (type, extra = {}) => new Promise((resolve) => {
      const id = `${type}-${Date.now()}-${Math.random().toString(36).slice(2)}`;
      pending.set(id, resolve);
      window.postMessage({ herbsDmYouTubeAsk: { ...extra, type, id } }, location.origin);
      setTimeout(() => { if (pending.delete(id)) resolve(null); }, 3000);
    });
    const feeds = new Map();
    on(window, "message", async (e) => {
      const a = e.source === window && e.data && e.data.herbsDmYouTubeAnswer;
      if (!a) return;
      if (a.type === "describe") {
        const done = pending.get(a.id);
        pending.delete(a.id);
        if (done) done(a.video);
      } else if (a.type === "piece") {
        const feed = feeds.get(a.id);
        let ok = false;
        try {
          const answer = await api.runtime.sendMessage({ type: "yt-piece", feed, track: a.track, init: a.init, data: base64(a.data) });
          ok = !!(answer && answer.ok);
        } catch {}
        window.postMessage({ herbsDmYouTubeAck: { id: a.ack, ok } }, location.origin);
      } else if (a.type === "done") {
        const feed = feeds.get(a.id);
        feeds.delete(a.id);
        if (feed && !a.stopped) api.runtime.sendMessage({ type: "yt-end", feed, failed: a.error || null }).catch(() => {});
      }
    });
    api.runtime.onMessage.addListener((message, sender, reply) => {
      if (message.type === "yt-describe") {
        askPage("describe").then(reply);
        return true;
      }
      if (message.type === "yt-download") {
        // The download's id in the page is the app's feed id.
        feeds.set(message.feed, message.feed);
        window.postMessage({ herbsDmYouTubeAsk: { type: "download", id: message.feed, options: message.options || {} } }, location.origin);
        reply({ ok: true });
      }
      return false;
    });
  }

  let target = null;
  let hideTimer = 0;
  let resetTimer = 0;

  // What a link's or a file's address is, by its extension (as the app's page scan sorts files), or "" for none.
  const EXT = {
    video: "mp4 m4v webm mkv mov avi wmv flv f4v 3gp ogv mpg mpeg m2ts mts vob rmvb divx",
    audio: "mp3 m4a m4b aac ogg oga opus flac wav wma aiff mka ac3 ape",
    image: "jpg jpeg png gif webp avif heic tif tiff bmp",
    stream: "m3u8 mpd",
    file: "zip rar 7z tar gz tgz bz2 xz zst iso dmg img pdf doc docx xls xlsx ppt pptx odt ods odp epub rtf csv exe msi pkg deb rpm appimage apk flatpakref torrent",
  };
  const KIND_OF_EXT = new Map(Object.entries(EXT).flatMap(([kind, list]) => list.split(" ").map((e) => [e, kind])));
  const web = (url) => /^https?:/i.test(url || "");
  function kindOfUrl(url) {
    try {
      const last = new URL(url).pathname.split("/").pop();
      const ext = (/\.([a-z0-9]{2,9})$/i.exec(last) || [])[1];
      return (ext && KIND_OF_EXT.get(ext.toLowerCase())) || "";
    } catch {
      return "";
    }
  }
  const VIDEO = ["extension.button.video", "Download this video with Herb's Download Manager"];
  const LABEL = {
    video: VIDEO,
    stream: VIDEO,
    audio: ["extension.button.sound", "Download this sound with Herb's Download Manager"],
    image: ["extension.button.picture", "Download this picture with Herb's Download Manager"],
  };
  const label = (t) => say(...(LABEL[t.kind] || ["extension.button.file", "Download this file with Herb's Download Manager"]));

  function sourceOf(el) {
    if (el.currentSrc || el.src) return el.currentSrc || el.src;
    const source = el.querySelector && el.querySelector("source[src]");
    return source ? source.src : "";
  }

  // A link to a file: its address names a file type, or the link says it downloads.
  function fileLink(el) {
    const a = el.closest && el.closest("a[href]");
    if (!a || !web(a.href)) return null;
    const kind = kindOfUrl(a.href) || (a.hasAttribute("download") ? "file" : "");
    if (!kind) return null;
    // Placed by the bigger of the link and what's under the pointer inside it (an inline link around a picture
    // is only a line of text tall).
    const area = (e) => { const r = e.getBoundingClientRect(); return r.width * r.height; };
    return { el: el !== a && area(el) > area(a) ? el : a, src: a.href, kind, link: true };
  }

  // A picture drawn as an element's background (not the page's own, nor a gradient).
  function backgroundOf(el) {
    if (el === document.body || el === document.documentElement) return null;
    const url = /url\(["']?([^"')]+)["']?\)/.exec(getComputedStyle(el).backgroundImage || "");
    if (!url) return null;
    const src = new URL(url[1], document.baseURI).href;
    return web(src) ? { el, src, kind: "image" } : null;
  }

  // Everything under the point, a web component's own elements included (its shadow root, open or closed): what's
  // under the point inside a shadow root comes before its host. Each shadow root is looked into once. A closed one is
  // reached through chrome.dom in Chromium, and in Firefox through the element's own openOrClosedShadowRoot, which
  // there is a property, not a method (Android's helper found nothing in a closed shadow root, 2026-12-02).
  const shadowOf = (el) => {
    if (el.shadowRoot) return el.shadowRoot;
    if (api.dom && api.dom.openOrClosedShadowRoot) return api.dom.openOrClosedShadowRoot(el);
    const own = el.openOrClosedShadowRoot;
    return typeof own === "function" ? own.call(el) : own || null;
  };
  function elementsAt(scope, x, y, out = [], seen = new Set([root])) {
    seen.add(scope);
    for (const el of scope.elementsFromPoint(x, y)) {
      if (el === host || out.includes(el)) continue;
      const inner = shadowOf(el);
      if (inner && !seen.has(inner) && seen.size < 50) elementsAt(inner, x, y, out, seen);
      if (!out.includes(el)) out.push(el);
    }
    return out;
  }

  // The file under the point: a link to a file first (a thumbnail that opens its full picture gives that picture),
  // then a sound, picture or video, an embedded document, then a background picture.
  // Pictures and videos whose box holds the point although the point finds them not: a page may make them ignore the
  // pointer (`pointer-events: none`, as Facebook's stories do), and then elementsFromPoint leaves them out. Shown ones
  // only, the last in the page's order first (drawn on top, as a rule).
  function coveredAt(x, y) {
    const out = [];
    for (const el of document.querySelectorAll("video, img")) {
      const r = el.getBoundingClientRect();
      if (x < r.left || x > r.right || y < r.top || y > r.bottom || r.width < SIZE + 8 || r.height < SIZE + 8) continue;
      const style = getComputedStyle(el);
      // Only what the point can't find because it ignores the pointer: a hidden slide or a picture under a dialog
      // doesn't (the point finds what's over it).
      if (style.pointerEvents !== "none" || style.visibility === "hidden" || style.display === "none" || Number(style.opacity) === 0) continue;
      out.unshift(el);
    }
    return out;
  }

  function fileAt(x, y) {
    const hit = elementsAt(document, x, y);
    // What the point finds comes first; what it can't find (see coveredAt) after it.
    const els = [...hit, ...coveredAt(x, y).filter((el) => !hit.includes(el))];
    // Whether a picture covers most of a video (at least 80% of it).
    const covers = (pic, video) => {
      const a = pic.getBoundingClientRect();
      const b = video.getBoundingClientRect();
      const w = Math.min(a.right, b.right) - Math.max(a.left, b.left);
      const h = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
      return w > 0 && h > 0 && w * h >= 0.8 * b.width * b.height;
    };
    const big = (el, min) => {
      const r = el.getBoundingClientRect();
      return r.width >= min && r.height >= min;
    };
    for (const el of els) {
      const link = fileLink(el);
      if (link) return link;
      if (el instanceof HTMLVideoElement || el instanceof HTMLAudioElement) {
        if (big(el, SIZE + 8)) return { el, src: sourceOf(el), kind: el instanceof HTMLVideoElement ? "video" : "audio" };
      } else if (el instanceof HTMLImageElement) {
        // A picture in YouTube's player stands for what it plays: YouTube Music shows a song's cover there while only
        // its sound plays, its video hidden (Herbert's helper saved the cover, 2026-12-04).
        const player = /(^|\.)youtube\.com$/.test(location.hostname) && el.closest("ytmusic-player, #movie_player, .html5-video-player");
        const playing = player && player.querySelector("video");
        if (playing && sourceOf(playing)) return { el, src: sourceOf(playing), kind: "video" };
        // A picture laid over a video (its cover before it plays, as Instagram's feed does) stands for the video.
        const video = els.find((v) => v instanceof HTMLVideoElement && covers(el, v));
        if (video && big(video, SIZE + 8)) return { el: video, src: sourceOf(video), kind: "video" };
        // A picture the page holds itself (a blob: address, as WhatsApp's statuses) too: the page sends its copy.
        const pic = el.currentSrc || el.src;
        if (big(el, PICTURE_MIN) && (web(pic) || /^blob:/.test(pic))) return { el, src: pic, kind: "image" };
      } else if (el instanceof HTMLEmbedElement || el instanceof HTMLObjectElement) {
        const src = el.src || el.data || "";
        if (big(el, PICTURE_MIN) && web(src)) return { el, src, kind: kindOfUrl(src) || "file" };
      }
    }
    for (const el of els) {
      if (!big(el, PICTURE_MIN)) continue;
      const bg = backgroundOf(el);
      if (bg) return bg;
    }
    return null;
  }

  // Right of the middle of what's on screen of the element; beside a link too small to hold it.
  // While the pop-up is open, the button's place is the pop-up's to set (it may move beside it): placeAsk.
  let placing = false;
  function place() {
    if (!placing && ask.classList.contains("open")) return placeAsk();
    if (!target || !target.el.isConnected) return hide(true);
    SIZE = touch() ? 44 : 22;
    button.toggleAttribute("data-touch", SIZE === 44);
    const r = target.el.getBoundingClientRect();
    if (r.bottom < 0 || r.top > innerHeight || r.right < 0 || r.left > innerWidth) return hide(true);
    let left;
    let top;
    if (r.height < SIZE + 12 || r.width < SIZE + 12) {
      left = r.right + 4;
      top = r.top + (r.height - SIZE) / 2;
    } else {
      // Level with the middle of what's on screen of it, where a finger or the pointer is (a corner held players'
      // own ✕), and a fixed distance right of it, clear of the play button players centre there, wide or tall
      // (Herbert, 2026-12-03). Left of the middle when the right has no room, in the middle when neither has.
      const l = Math.max(r.left, 0);
      const rr = Math.min(r.right, innerWidth);
      const middle = (l + rr) / 2;
      if (middle + BESIDE + SIZE <= rr - 4) left = middle + BESIDE;
      else if (middle - BESIDE - SIZE >= l + 4) left = middle - BESIDE - SIZE;
      else left = middle - SIZE / 2;
      top = (Math.max(r.top, 0) + Math.min(r.bottom, innerHeight)) / 2 - SIZE / 2;
    }
    button.style.left = `${Math.max(0, Math.min(left, innerWidth - SIZE))}px`;
    button.style.top = `${Math.max(0, Math.min(top, innerHeight - SIZE))}px`;
  }

  function show(found) {
    clearTimeout(hideTimer);
    const same = target && target.el === found.el && target.src === found.src;
    // While a click is being handed over, or its pop-up is open, the button stays with its element.
    if (!same && (button.classList.contains("busy") || ask.classList.contains("open"))) return;
    if (!same) {
      target = found;
      button.className = "";
      button.title = label(found);
      button.setAttribute("aria-label", label(found));
    }
    if (!host.isConnected) (document.body || document.documentElement).append(host);
    button.classList.add("shown");
    place();
  }

  function hide(now) {
    clearTimeout(hideTimer);
    const go = () => {
      if (button.matches(":hover") || button.classList.contains("busy") || ask.classList.contains("open")) return;
      button.classList.remove("shown");
      target = null;
    };
    if (now) go();
    else hideTimer = setTimeout(go, 800);
  }

  // Looked for at most once a frame while the pointer moves; players often lay their controls over the video, so
  // everything under the pointer is checked, not just the top element.
  let pending = false;
  const lookAt = (e) => {
    if (pending || orphaned()) return;
    pending = true;
    requestAnimationFrame(() => {
      pending = false;
      if (e.composedPath().includes(host)) return;
      const found = fileAt(e.clientX, e.clientY);
      if (found && !dismissed.has(found.el)) show(found);
      else if (target) hide(false);
    });
  };
  on(window, "mousemove", lookAt, { passive: true, capture: true });
  // A finger's tap is a mouse move only when the page lets it be one: Vimeo's player cancels a tap's mouse events, so
  // a tap on its video showed nothing (2026-12-04). The touch's own pointer event comes whatever the page does.
  on(window, "pointerup", (e) => e.pointerType === "touch" && lookAt(e), { passive: true, capture: true });
  on(window, "scroll", () => target && place(), { passive: true, capture: true });
  on(window, "resize", () => target && place(), { passive: true });
  on(document, "mouseleave", () => target && hide(false));
  // The manifests the page received before this copy started (it was put into an open tab after an update): the
  // page's own script (content-main.js) keeps them and sends them again.
  window.postMessage({ herbsDmReplay: true }, location.origin === "null" ? "*" : location.origin);

  // What the page names around a video, for telling apart videos of the same length: the parts of its address
  // (`/stories/<user>/<id>/`) and of the links to posts near the video (`/p/<code>/`, `/reel/<code>/`).
  function hintsFor(el) {
    const parts = (path) => path.split("/").filter((p) => /^[\w-]{6,}$/.test(p));
    const hints = new Set(parts(location.pathname));
    let box = el;
    for (let up = 0; box && up < 12; up++, box = box.parentElement || (box.getRootNode && box.getRootNode().host)) {
      const links = box.querySelectorAll ? box.querySelectorAll('a[href*="/p/"], a[href*="/reel/"], a[href*="/reels/"], a[href*="/videos/"]') : [];
      if (links.length) {
        for (const a of [...links].slice(0, 10)) for (const p of parts(new URL(a.href, location.href).pathname)) hints.add(p);
        break;
      }
    }
    return [...hints].slice(0, 30);
  }

  // Whether the background script answers as this version (fresh.js has why it might not). When it doesn't, a hidden
  // frame of the extension's restart page restarts the extension, which loads its files anew.
  const STALE = () => say("extension.button.restarted", "Herb's Download Manager's extension was restarted to load its new version: click again.");
  async function current() {
    const answer = await Promise.race([
      api.runtime.sendMessage({ type: "hello" }).catch(() => null),
      new Promise((done) => setTimeout(() => done(null), 4000)),
    ]);
    if (answer && answer.script === api.runtime.getManifest().version) return true;
    const frame = document.createElement("iframe");
    frame.src = api.runtime.getURL("restart.html");
    frame.style.cssText = "display:none";
    frame.setAttribute("aria-hidden", "true");
    root.append(frame);
    return false;
  }

  // The button's pop-up (Herbert, 2026-12-04: "make the menu the default when tapping on media"): a click, or a tap on
  // a touch screen, opens it on a computer and a phone alike. Over a video it offers the stream's Quality (when it has
  // more than one) and Download as (MP4 or MKV, or its sound alone as AAC or MP3; a format it can't have is dimmed,
  // and pressing it says why); over a picture, a sound or another file a plain Download; then Cancel (first) and
  // Hide, which takes the button off that element until the page loads again.
  const dismissed = new WeakSet();
  // A long press (a touch screen's contextmenu) opens it too, and the click that ends the press then leaves it open.
  let heldOpen = false;
  // What had the keys before the pop-up took them: given back when it closes.
  let keysBefore = null;
  // The choice the keys are on, ringed. It is kept here, not only as the browser's focus: TikTok takes the focus
  // straight back to its own player whenever it leaves (2026-12-06), and the keys still have to move and press.
  let lit = null;
  function light(el) {
    if (lit) lit.classList.remove("keys");
    lit = el;
    if (!el) return;
    el.classList.add("keys");
    try { el.focus({ preventScroll: true }); } catch {}
  }
  function closeAsk() {
    ask.classList.remove("open");
    light(null);
    if (ask.contains(root.activeElement)) {
      root.activeElement.blur();
      if (keysBefore && keysBefore.isConnected && keysBefore !== document.body) {
        try { keysBefore.focus({ preventScroll: true }); } catch {}
      }
    }
    keysBefore = null;
    if (target) place();
  }
  function dismiss() {
    if (target) dismissed.add(target.el);
    closeAsk();
    button.classList.remove("shown");
    target = null;
  }
  const formats = root.querySelector("#formats");
  const why = root.querySelector("#formats .why");
  const quality = root.querySelector("#quality");
  const pick = root.querySelector("#pick");
  const plain = root.querySelector("#plain");
  // What the pop-up's choices were made for: a press on them for another element downloads nothing.
  let choicesFor = null;
  // A stream's qualities as background.js lists them: Auto (the quality Settings asks for) first, then Highest and
  // each one with its bit rate; YouTube's with their sizes, the best first (Found on this page's Quality, the list's).
  function fillQualities(answer) {
    const qualities = (answer && Array.isArray(answer.qualities)) ? answer.qualities : [];
    pick.replaceChildren();
    if (qualities.length < 2) return false;
    const mb = (n) => (n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(n / 1e6))} MB`);
    const choices = answer.youtube
      ? qualities.map((q) => [String(q.lines), `${q.lines}p${q.size ? ` · ${mb(q.size)}` : ""}`])
      : [["", say("extension.quality.auto", "Auto quality")], ["highest", say("extension.quality.highest", "Highest")],
         ...qualities.map((q) => [String(q.lines), `${q.lines}p${q.bandwidth ? ` · ${(q.bandwidth / 1e6).toFixed(1)} Mb/s` : ""}`])];
    for (const [value, text] of choices) {
      const option = document.createElement("option");
      option.value = value;
      option.textContent = text;
      pick.append(option);
    }
    return true;
  }
  async function offerChoices() {
    const asked = target;
    formats.hidden = true;
    quality.hidden = true;
    plain.hidden = true;
    why.textContent = "";
    formats.classList.remove("explained");
    choicesFor = null;
    if (!asked) return;
    if (asked.kind !== "video" && asked.kind !== "stream") {
      choicesFor = asked;
      plain.hidden = false;
      takeKeys();
      return;
    }
    let answer = null;
    try {
      answer = await api.runtime.sendMessage({ type: "page-formats", player: playerOf(asked) });
    } catch {}
    if (target !== asked || !ask.classList.contains("open")) return;
    choicesFor = asked;
    if (answer && answer.ok && answer.formats) {
      for (const b of root.querySelectorAll("[data-format]")) b.setAttribute("aria-disabled", String(!answer.formats[b.dataset.format]));
      quality.hidden = !fillQualities(answer);
      formats.hidden = false;
      ask.setAttribute("aria-label", say("extension.ask.formatsLabel", "Download this video as, or hide Herb's Download Manager's button here"));
    } else {
      // Nothing found for it yet: Download says why when pressed ("play it first").
      plain.hidden = false;
    }
    placeAsk();
    takeKeys();
  }
  // The pop-up's choices in order, as the keys go through them: its formats (or Download), Cancel, Hide. A dimmed
  // format is one too: Return on it says why.
  const formatButtons = [...root.querySelectorAll("[data-format]")];
  const choices = () => [...(formats.hidden ? [] : formatButtons), ...(plain.hidden ? [] : [root.querySelector("#get")]),
    root.querySelector("#keep"), root.querySelector("#drop")];
  // The keys go to its first choice once its choices are known, unless they are in it already (Herbert, 2026-12-06:
  // arrow keys and Return did nothing, and on TikTok the arrows went on to the next video).
  function takeKeys() {
    if (!ask.classList.contains("open") || ask.contains(root.activeElement) || choices().includes(lit)) return;
    keysBefore = document.activeElement;
    light(choices()[0]);
  }
  // Tab moves the focus as anywhere, and the ring goes with it.
  on(ask, "focusin", () => {
    const el = root.activeElement;
    if (!el || el === lit) return;
    if (choices().includes(el)) light(el);
    else light(null);
  });
  function openAsk() {
    clearTimeout(hideTimer);
    if (!target || button.classList.contains("busy")) return;
    ask.setAttribute("aria-label", say("extension.ask.label", "Download with Herb's Download Manager, or hide its button here"));
    ask.classList.add("open");
    sharpen();
    offerChoices();
    placeAsk();
  }
  // On a phone the app's own Found on this page button floats over the page's foot (above the address field, folded or
  // not), where the page can't see it: the pop-up keeps clear of it in the top frame (the Designer, 2026-12-04).
  const ANDROID = /Android/.test(navigator.userAgent);
  const FOOT = 56;
  // A pop-up whose size changes while it's open is placed again: the Spanish one grew after it was placed and met
  // its button in Vimeo's frame (the Designer, 2026-12-05). Its own compact switch ends at the size it had.
  if (typeof ResizeObserver === "function") {
    new ResizeObserver(() => {
      if (!placing && ask.classList.contains("open")) placeAsk();
    }).observe(ask);
  }
  function placeAsk() {
    placing = true;
    try {
      place();
    } finally {
      placing = false;
    }
    if (!target || !ask.classList.contains("open")) return;
    const b = button.getBoundingClientRect();
    const height = ANDROID && window === window.top ? Math.max(innerHeight - FOOT, b.bottom + 6) : innerHeight;
    ask.classList.remove("compact", "terse");
    let a = ask.getBoundingClientRect();
    if (a.height > height - 16) {
      ask.classList.add("compact");
      a = ask.getBoundingClientRect();
    }
    if (a.height > height - 16 && formats.classList.contains("explained")) {
      ask.classList.add("terse");
      a = ask.getBoundingClientRect();
    }
    // 8 px from the edges where there's room (design/android/helper-formats.svg).
    const edge = (room, size) => Math.min(8, Math.max(0, (room - size) / 2));
    const x = edge(innerWidth, a.width);
    const y = edge(height, a.height);
    const fit = (v, size, room, margin) => Math.max(margin, Math.min(v, room - margin - size));
    const below = b.bottom + 6 + a.height <= height - y;
    const above = b.top - 6 - a.height >= y;
    const right = b.right + 6 + a.width <= innerWidth - x;
    const left = b.left - 6 - a.width >= x;
    if (!below && !above && (right || left)) {
      // A frame too short for it above or below (a framed player, 200 px high on a phone): beside the button, right
      // or else left, level with its middle as far as the frame allows (it was drawn over the button, 2026-12-04).
      ask.style.left = `${right ? b.right + 6 : b.left - 6 - a.width}px`;
      ask.style.top = `${fit(b.top + b.height / 2 - a.height / 2, a.height, height, y)}px`;
      return;
    }
    if (!below && !above && a.width + 6 + b.width <= innerWidth - 2 * x) {
      // A frame too small for it anywhere around the button (MDN's output frame) but wide enough for both side by side: against the frame's
      // side with more room, and the button moves beside it while it's open, so neither covers the other (the pop-up
      // hid its own button, 2026-12-04; it goes back when the pop-up closes).
      const atLeft = b.left >= innerWidth - b.right;
      const popLeft = atLeft ? x : innerWidth - x - a.width;
      ask.style.left = `${popLeft}px`;
      button.style.left = `${atLeft ? popLeft + a.width + 6 : popLeft - 6 - b.width}px`;
      ask.style.top = `${fit(b.top + b.height / 2 - a.height / 2, a.height, height, y)}px`;
      return;
    }
    // Otherwise centred on the button: under it, above it, or in a frame too narrow for the pop-up and the button
    // side by side (under about 270 px), over it until it closes.
    ask.style.left = `${fit(b.left + b.width / 2 - a.width / 2, a.width, innerWidth, x)}px`;
    // Below the button, else above it, else as far up as it fits (all of it in sight, scrolled when taller).
    ask.style.top = `${fit(below ? b.bottom + 6 : above ? b.top - 6 - a.height : 0, a.height, height, y)}px`;
  }
  async function pickFormat(b) {
    if (!choicesFor || choicesFor !== target) return closeAsk();
    // A dimmed format says why instead (the extension's reason, in the app's language).
    if (b.getAttribute("aria-disabled") === "true") {
      const answer = await api.runtime.sendMessage({ type: "page-button", player: playerOf(target), format: b.dataset.format, check: true }).catch(() => null);
      why.textContent = (answer && answer.error) || "";
      formats.classList.toggle("explained", !!why.textContent);
      placeAsk();
      return;
    }
    const format = b.dataset.format;
    // The quality is the picture's: a sound format has only one.
    const lines = quality.hidden || format === "aac" || format === "mp3" ? "" : pick.value;
    closeAsk();
    download(format, lines);
  }
  function pressButton(e) {
    if (e.type === "pointerdown") {
      heldOpen = false;
    } else if (e.type === "contextmenu") {
      // Neither the browser's menu nor the page's: a long press or a right-click opens the pop-up as a click does.
      e.preventDefault();
      if (!ask.classList.contains("open")) {
        heldOpen = true;
        openAsk();
      }
    } else if (e.type === "click") {
      e.preventDefault();
      if (heldOpen) {
        heldOpen = false;
        return;
      }
      // A second click closes it, as a menu's button does.
      if (ask.classList.contains("open")) closeAsk();
      else openAsk();
    }
  }
  function pressAsk(e, el) {
    if (e.type === "contextmenu") e.preventDefault();
    if (e.type !== "click") return;
    const b = el && el.closest("button");
    if (!b) return;
    e.preventDefault();
    if (b.dataset.format) pickFormat(b);
    else if (b.id === "get") {
      if (choicesFor !== target) return closeAsk();
      closeAsk();
      download("", "");
    } else if (b.id === "keep") closeAsk();
    else if (b.id === "drop") dismiss();
  }
  // A press anywhere else, or Escape, closes it, as a menu closes.
  on(window, "pointerdown", (e) => {
    if (e.isTrusted && ask.classList.contains("open") && !e.composedPath().includes(host)) closeAsk();
  }, { capture: true, passive: true });
  // While it's open its keys are its own, as a menu's are, and the page never sees them: the arrows (and Home, End)
  // move between its choices, Return or Space presses the one that has the keys, Escape closes it. Tab moves as
  // anywhere; on the Quality list the arrows are the list's.
  const MOVES = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1, Home: "first", End: "last" };
  on(window, "keydown", (e) => {
    if (!e.isTrusted || !ask.classList.contains("open") || e.altKey || e.ctrlKey || e.metaKey) return;
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopImmediatePropagation();
      closeAsk();
      return;
    }
    const focused = ask.contains(root.activeElement) ? root.activeElement : null;
    if (focused === pick && /^Arrow/.test(e.key)) return;
    const all = choices();
    // The choice the keys are on: the focused one, or the one ringed when the page has taken the focus away.
    const here = focused || (all.includes(lit) ? lit : null);
    const move = MOVES[e.key];
    const pressing = (e.key === "Enter" || e.key === " ") && here && here.closest("button");
    if (move === undefined && !pressing) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (pressing) {
      if (!e.repeat) pressAsk({ type: "click", preventDefault() {} }, here);
      return;
    }
    const at = all.indexOf(here);
    const next = move === "first" ? 0 : move === "last" ? all.length - 1
      : at < 0 ? (move > 0 ? 0 : all.length - 1) : (at + move + all.length) % all.length;
    if (!here) keysBefore = document.activeElement;
    light(all[next]);
  }, { capture: true });
  // A key let go on it is its own too: Space presses a button as it's let go, which was done on the way down.
  on(window, "keyup", (e) => {
    if (!e.isTrusted || !ask.classList.contains("open") || !(lit || ask.contains(root.activeElement))) return;
    if (e.key === " " || e.key === "Enter" || MOVES[e.key] !== undefined) {
      if (e.key === " " || e.key === "Enter") e.preventDefault();
      e.stopImmediatePropagation();
    }
  }, { capture: true });
  // Every press on the button or its pop-up is handled here, at the window's capture, and goes no further: the page
  // never sees it, so a tap doesn't also play, pause or open what's under it, and a long press doesn't also open the
  // page's own menu (Vimeo's framed player opened its menu, "View keyboard shortcuts", behind the pop-up, from a
  // contextmenu listener on its document, 2026-12-04). This content script starts before the page's scripts, so its
  // listener here comes first; one on the button itself runs only after the page's listeners at the window and the
  // document have had the press.
  // Seen from the window, the press's path ends at the host (the shadow root is closed): what it pressed inside is
  // what's at its point, or for a click from the keyboard (no point) what has the focus.
  // Only the person's own presses: a page's script can send the host made-up ones (dispatchEvent, el.click()), which
  // would start a download, open the pop-up or hide the button without anyone touching it. Those go on to the page.
  const pressed = (e) => {
    const p = (e.changedTouches && e.changedTouches[0]) || e;
    return ((p.clientX || p.clientY) && root.elementFromPoint(p.clientX, p.clientY)) || root.activeElement;
  };
  for (const type of ["pointerdown", "pointerup", "pointercancel", "touchstart", "touchend", "touchcancel", "mousedown", "mouseup", "click", "dblclick", "contextmenu"]) {
    on(window, type, (e) => {
      if (!e.isTrusted || !e.composedPath().includes(host)) return;
      e.stopImmediatePropagation();
      const el = pressed(e);
      if (el && button.contains(el)) pressButton(e);
      else if (el && ask.contains(el)) pressAsk(e, el);
    }, { capture: true });
  }

  // A picture may have been found by the tap that opened a player over it (YouTube Music's Play button, on its search
  // card's picture): a video or sound under the button now is what was meant (the helper saved the search card's
  // picture, 2026-12-04).
  function sharpen() {
    if (!target || target.kind !== "image") return;
    const b = button.getBoundingClientRect();
    const now = fileAt(b.left + b.width / 2, b.top + b.height / 2);
    if (now && (now.kind === "video" || now.kind === "audio")) {
      target = now;
      button.title = label(target);
      button.setAttribute("aria-label", label(target));
    }
  }

  // What the button stands for, as background.js reads it.
  function playerOf(t) {
    const { el, src, kind } = t;
    return {
      // A video's or sound's address as it plays now (it may have changed since the pointer came).
      src: el instanceof HTMLMediaElement ? sourceOf(el) : src,
      kind,
      seconds: el instanceof HTMLMediaElement && Number.isFinite(el.duration) ? el.duration : 0,
      width: el instanceof HTMLVideoElement ? el.videoWidth : 0,
      height: el instanceof HTMLVideoElement ? el.videoHeight : 0,
      hints: hintsFor(el),
      // The page that holds it: this frame's (a frame written by its page, about:blank or srcdoc, has its page's).
      page: web(location.href) ? location.href : document.baseURI,
    };
  }

  // Downloads what the button stands for, in `format` (MP4, MKV, AAC, MP3; "" for the usual) and `lines` of picture
  // ("720", "highest"; "" for the quality Settings asks for).
  async function download(format, lines) {
    if (!target || button.classList.contains("busy")) return;
    const player = playerOf(target);
    // A file the page holds itself: background.js takes the page's copy when it finds no file of its own for it.
    if (pageOnly(player.src)) player.blob = await blobFacts(player.src);
    clearTimeout(resetTimer);
    button.className = "shown busy";
    let answer;
    try {
      answer = (await current()) ? await api.runtime.sendMessage({ type: "page-button", player, format, quality: lines || "" }) : { ok: false, error: STALE() };
    } catch {
      answer = { ok: false, error: say("extension.button.updated", "Herb's Download Manager's extension was updated: load the page again.") };
    }
    const ok = answer && answer.ok;
    button.className = `shown ${ok ? "ok" : "bad"}`;
    const words = ok ? say("extension.button.downloading", "Downloading with Herb's Download Manager") : (answer && answer.error) || say("extension.button.noAnswer", "Herb's Download Manager didn't answer.");
    button.title = words;
    button.setAttribute("aria-label", words);
    resetTimer = setTimeout(() => {
      button.className = target ? "shown" : "";
      if (target) {
        button.title = label(target);
        button.setAttribute("aria-label", label(target));
      }
      if (!button.matches(":hover")) hide(false);
    }, ok ? 2000 : 5000);
  }
})();
