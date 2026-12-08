// Herb's DM for Android: the desktop browser extension (extension/, SPECIFICATION.md §13, §15) runs unchanged in the
// in-app browser (GeckoView). This script, loaded before it, links it to the app:
//
// - its `runtime.sendNativeMessage("org.herbsdownloadmanager.hdm", …)` reaches the app through GeckoView's native
//   messaging, and the app answers as `hdm` does on the desktop (add, scan, feed, preview);
// - the app asks what the desktop list (popup.js) asks (state, add, scan, preview, set-min-size…) over the port
//   "hdm_ui", answered by background.js's own listener;
// - what GeckoView lacks is stood in for: the downloads API's events and the right-click menu (the app takes a page's
//   downloads itself, through GeckoView, and has no right-click menu).
(() => {
  const real = globalThis.browser;
  const quiet = { addListener() {}, removeListener() {}, hasListener: () => false };
  // background.js's listeners for the list's questions, which the app's questions go to as well.
  const listeners = [];
  const onMessage = {
    addListener(f) {
      listeners.push(f);
      real.runtime.onMessage.addListener(f);
    },
    removeListener(f) {
      listeners.splice(listeners.indexOf(f), 1);
      real.runtime.onMessage.removeListener(f);
    },
    hasListener: (f) => listeners.includes(f),
  };
  const stand = {
    downloads: { onCreated: quiet, onChanged: quiet, pause: async () => {}, resume: async () => {}, cancel: async () => {},
                 erase: async () => {}, search: async () => [] },
    contextMenus: { create() {}, remove(id, done) { if (done) done(); }, removeAll: async () => {}, onClicked: quiet },
    action: { setBadgeText: async () => {}, setTitle: async () => {}, setPopup: async () => {} },
  };
  // Calls on the real objects keep them as `this`.
  const view = (target, own) => new Proxy(target, {
    get(t, k) {
      if (k in own) return own[k];
      const v = t[k];
      return typeof v === "function" ? v.bind(t) : v;
    },
  });
  // GeckoView's messages can't hold arrays of arrays (a request's headers, [[name, value]]): the app's messages go
  // as JSON text both ways.
  const sendNativeMessage = async (app, message) => {
    const answer = await real.runtime.sendNativeMessage(app, { json: JSON.stringify(message) });
    // (A JSON object can't be its answer either: it comes as text.)
    return typeof answer === "string" ? JSON.parse(answer) : answer;
  };
  // Incognito (Gecko's private browsing): background.js asks for a link's cookies without naming a store, which means
  // the normal one. While the page in sight is incognito its own store answers, so a download or preview from an
  // incognito page goes with that page's cookies and never with the normal ones.
  const PRIVATE = "firefox-private";
  const shownStore = async () => {
    const tabs = await real.tabs.query({ active: true }).catch(() => []);
    return tabs.some((t) => t.incognito) ? PRIVATE : undefined;
  };
  const getAll = async (details = {}) => {
    const store = details.storeId || (await shownStore());
    return real.cookies.getAll(store ? { ...details, storeId: store } : details);
  };
  const api = view(real, {
    runtime: view(real.runtime, { onMessage, sendNativeMessage }),
    cookies: view(real.cookies, { getAll }),
    ...Object.fromEntries(Object.entries(stand).filter(([k]) => !real[k] || (k === "downloads" && !real.downloads.onCreated))),
  });
  Object.defineProperty(globalThis, "browser", { value: api, configurable: true, writable: true });

  // A content script (android-tab.js) asks which tab it is in, and tells the app, so the app knows each page's tab.
  real.runtime.onMessage.addListener((message, sender, reply) => {
    if (!message || message.type !== "hdm-my-tab") return false;
    reply({ tab: sender.tab ? sender.tab.id : -1 });
    return false;
  });

  // The app's questions: {id, json} in (the message as JSON text), {id, json} out (the answer).
  const sender = { id: real.runtime.id, url: location.href };
  const port = real.runtime.connectNative("hdm_ui");
  port.onMessage.addListener(async ({ id, json }) => {
    const message = JSON.parse(json);
    const answer = (a) => port.postMessage({ id, json: JSON.stringify(a === undefined ? null : a) });
    try {
      if (message.type === "hdm-cookies") {
        // The cookies the page's browser would send with a link, as a Cookie header (a download the page started).
        // An incognito page's download: its own store's cookies.
        const all = await real.cookies.getAll(message.private ? { url: message.url, storeId: PRIVATE } : { url: message.url });
        answer({ cookies: all.map((c) => `${c.name}=${c.value}`).join("; ") });
        return;
      }
      if (message.type === "hdm-forget-private") {
        // Leave Incognito: every cookie of the private store goes (its site data and cache go with its last page).
        const all = await real.cookies.getAll({ storeId: PRIVATE, partitionKey: {} }).catch(() => []);
        await Promise.all(all.map((c) => real.cookies.remove({
          url: `http${c.secure ? "s" : ""}://${c.domain.replace(/^\./, "")}${c.path}`, name: c.name, storeId: PRIVATE,
          ...(c.firstPartyDomain ? { firstPartyDomain: c.firstPartyDomain } : {}),
          ...(c.partitionKey ? { partitionKey: c.partitionKey } : {}),
        }).catch(() => null)));
        answer({ removed: all.length });
        return;
      }
      if (message.type === "hdm-private-cookies") {
        // Tests: how many cookies the private store holds.
        const all = await real.cookies.getAll({ storeId: PRIVATE, partitionKey: {} }).catch((e) => String(e));
        answer({ count: Array.isArray(all) ? all.length : -1, error: Array.isArray(all) ? null : all });
        return;
      }
      if (message.type === "hdm-reader") {
        // Reader View (layout.md [70]): Mozilla's Readability, as Firefox's own Reader View uses it, run on the tab's
        // page. `check` asks only whether the page has an article; otherwise the article itself.
        try {
          await real.scripting.executeScript({ target: { tabId: message.tabId },
                                               files: ["readability/Readability-readerable.js", "readability/Readability.js"] });
          const [r] = await real.scripting.executeScript({
            target: { tabId: message.tabId },
            args: [!!message.check],
            func: (check) => {
              if (check) return { readable: isProbablyReaderable(document) };
              // Reader View shows no pictures (readableHtml drops them), so their captions go too: a lone "Film poster"
              // under the title read as the article's first line (Wikipedia's infobox-caption). A table's <caption>
              // is its title and stays.
              const doc = document.cloneNode(true);
              // Only a caption itself: a wrapper whose class says it has captions ("has-captions",
              // "article-with-captions", "captioned"), or one that is a page part or holds a heading, paragraphs or many
              // words, stays: removing it would leave Reader View with nothing (the Reviewer, #118).
              const wordsOf = (name) => name.replace(/([a-z])([A-Z])/g, "$1-$2").toLowerCase().split(/[-_]+/);
              const namesACaption = (name) => {
                const words = wordsOf(name);
                return words.some((w) => w.includes("caption")) && !words.some((w) => /^(with|has|have|no|captioned)$/.test(w));
              };
              // A picture and its caption in one block ("image-with-caption", "photo-caption"): its words are the
              // caption even without a class of their own, so the block goes whole. Not a wrapper that only says
              // whether its pictures have captions ("media-has-captions", "image-no-captions"; #285's Reviewer).
              const namesAPictureWithCaption = (name) => {
                const words = wordsOf(name);
                return words.some((w) => w.includes("caption")) && words.some((w) => /^(image|img|photo|picture|figure|media|thumb|thumbnail)s?$/.test(w))
                  && !words.some((w) => /^(has|have|no|captioned)$/.test(w));
              };
              const pictures = "img, picture, video, svg";
              const headings = "h1, h2, h3, h4, h5, h6";
              const pagePart = (el) => ["caption", "html", "body", "main", "article", "section"].includes(el.localName);
              const short = (el) => el.textContent.trim().split(/\s+/).length <= 60;
              // A slide's caption that is only a heading (Bootstrap's carousel-caption: a slide's picture and its title
              // over it): its class names a slide, all its words are in headings and its picture is beside it. Not a
              // hero's caption, whose heading is the article's title (the Reviewer, #285).
              const onlyHeadings = (el) => {
                if (![...el.classList].some((c) => wordsOf(c).some((w) => /^(carousel|slide|slides|slider|slideshow|gallery)$/.test(w)))) return false;
                const rest = el.cloneNode(true);
                for (const h of rest.querySelectorAll(headings)) h.remove();
                return rest.textContent.trim() === "" && !!el.parentElement?.querySelector(pictures);
              };
              const caption = (el) => el.localName === "figcaption" || (!pagePart(el) && short(el) && !el.querySelector("article, section") && (
                ([...el.classList].some(namesACaption) && (!el.querySelector(`p, ${headings}`) || (!el.querySelector("p") && onlyHeadings(el))))
                || ([...el.classList].some(namesAPictureWithCaption) && !!el.querySelector(pictures) && !el.querySelector(headings))));
              for (const el of doc.querySelectorAll("figcaption, [class*='caption' i]")) if (el.isConnected && caption(el)) el.remove();
              // An infobox (Wikipedia's box beside the article: its title, a picture, label and value rows) left its
              // title and rows as loose lines once its picture went: the box goes whole. Only `.infobox`: an older
              // site's layout table around the whole article holds pictures too (paulgraham.com).
              for (const el of doc.querySelectorAll(".infobox")) el.remove();
              const a = new Readability(doc).parse();
              return a ? { title: a.title, siteName: a.siteName, content: a.content, length: a.length } : null;
            },
          });
          answer(r ? r.result : null);
        } catch (e) {
          answer({ error: String(e) });
        }
        return;
      }
      if (message.type === "hdm-select-label") {
        // A drop-down's dialog takes the <select>'s label as its title (layout.md [77]): Gecko's prompt has none.
        // The select being asked about has the focus, in whichever frame it is.
        try {
          const rs = await real.scripting.executeScript({
            target: { tabId: message.tabId, allFrames: true },
            func: () => {
              const el = document.activeElement;
              if (!el || el.localName !== "select") return null;
              const by = (el.getAttribute("aria-labelledby") || "").split(/\s+/).map((id) => document.getElementById(id)?.textContent).filter(Boolean).join(" ");
              return by || el.getAttribute("aria-label") || (el.labels && el.labels[0] && el.labels[0].textContent) || el.title || null;
            },
          });
          const hit = rs.find((r) => r && r.result);
          answer({ label: hit ? hit.result.replace(/\s+/g, " ").trim() : null });
        } catch (e) {
          answer({ error: String(e) });
        }
        return;
      }
      if (message.type === "hdm-youtube") {
        // What YouTube's player in a tab says about its video (youtube.js), live or not: a pasted YouTube link.
        answer(await real.tabs.sendMessage(message.tabId, { type: "yt-describe" }, { frameId: 0 }).catch(() => null));
        return;
      }
      if (message.type === "hdm-youtube-consent") {
        // YouTube's cookie question in the EU, answered "Reject all" (its SOCS cookie) for a page no one can see, so
        // the video opens instead of the question. Only when no answer was given before.
        const had = await real.cookies.get({ url: "https://www.youtube.com/", name: "SOCS" }).catch(() => null);
        if (!had) {
          await real.cookies.set({ url: "https://www.youtube.com/", domain: ".youtube.com", name: "SOCS", value: "CAI",
                                   secure: true, path: "/", expirationDate: Math.floor(Date.now() / 1000) + 365 * 86400 }).catch(() => {});
        }
        answer({ ok: true });
        return;
      }
      if (message.type === "hdm-youtube-reject") {
        // YouTube's cookie page (consent.youtube.com), where a page out of sight may be sent instead of its video:
        // answered "Reject all" (Google's form that sends set_eom=true), as on a page in sight. True when it was.
        const results = await real.scripting.executeScript({
          target: { tabId: message.tabId },
          func: () => {
            if (!/(^|\.)consent\.youtube\.com$/.test(location.hostname)) return false;
            const forms = [...document.forms].filter((f) => /\/save/.test(f.action || ""));
            const form = forms.find((f) => f.querySelector('input[name="set_eom"][value="true"]'))
              || forms.find((f) => /reject|rechaz/i.test(f.textContent || ""));
            if (!form) return false;
            const button = form.querySelector('button, input[type="submit"]');
            if (button) button.click();
            else form.submit();
            return true;
          },
        }).catch(() => null);
        answer(!!(results && results[0] && results[0].result));
        return;
      }
      if (message.type === "hdm-player") {
        // Whether the page's videos really play (their time moves): a page out of sight may not (CLAUDE.md). With each
        // one's place in the top page and the page's size in CSS pixels (`view`), for a test that taps a video; `frames`
        // looks in the page's frames too (a frame of another site counts from its own corner).
        const results = await real.scripting.executeScript({
          target: { tabId: message.tabId, allFrames: !!message.frames },
          world: "MAIN",
          func: () => {
            // A frame's corner in the top page, as far up as its parents can be read (`placed`: all the way up; a
            // frame of another site, or a sandboxed one, counts from its own corner).
            let dx = 0;
            let dy = 0;
            let placed = false;
            try {
              let w = window;
              for (; w.frameElement; w = w.parent) {
                const f = w.frameElement.getBoundingClientRect();
                dx += f.left + w.frameElement.clientLeft;
                dy += f.top + w.frameElement.clientTop;
              }
              // (frameElement is null in a frame its parent can't read.)
              placed = w === window.top;
            } catch {}
            const box = (b) => ({ left: b.left + dx, top: b.top + dy, right: b.right + dx, bottom: b.bottom + dy });
            return {
              top: window === window.top,
              // (Inside open shadow roots too: Reddit's player keeps its video in one.)
              videos: (function all(root) {
                return [...root.querySelectorAll("video"), ...[...root.querySelectorAll("*")].filter((el) => el.shadowRoot).flatMap((el) => all(el.shadowRoot))];
              })(document).map((v) => {
                return { time: v.currentTime, seconds: Number.isFinite(v.duration) ? v.duration : 0, paused: v.paused, muted: v.muted, ready: v.readyState, src: String(v.currentSrc || "").slice(0, 60),
                         rect: box(v.getBoundingClientRect()), placed, frame: window === window.top ? "" : location.href.slice(0, 200) };
              }),
              // The top page's frames, where each is in it: a test taps a video in a frame that couldn't place itself.
              iframes: window !== window.top ? [] : [...document.querySelectorAll("iframe")].map((f) => {
                const b = f.getBoundingClientRect();
                return { src: String(f.getAttribute("src") || "").slice(0, 200), srcdoc: f.hasAttribute("srcdoc"),
                         shown: getComputedStyle(f).visibility !== "hidden" && b.width > 0 && b.height > 0,
                         rect: { left: b.left + f.clientLeft, top: b.top + f.clientTop, right: b.left + f.clientLeft + f.clientWidth, bottom: b.top + f.clientTop + f.clientHeight } };
              }),
              // (And what the page sees: its width and the browser it was told it is.)
              view: { width: innerWidth, height: innerHeight, ua: navigator.userAgent, scrollY,
                      visualTop: window.visualViewport ? visualViewport.pageTop : null },
            };
          },
        }).catch((e) => [{ result: { top: true, error: String(e) } }]);
        const found = (results || []).map((r) => r && r.result).filter(Boolean);
        const top = found.find((f) => f.top) || {};
        answer({ videos: found.flatMap((f) => f.videos || []), iframes: top.iframes || [], view: top.view, error: top.error });
        return;
      }
      if (message.type === "hdm-probe") {
        // A debug build's look at a page (ProbeReceiver): in each frame, what is under a point (`fx`, `fy`: parts of
        // its width and height) and its big pictures, videos and canvases, shadow roots included; with `css` (a list
        // of selectors, for a test of the ad blocker), how many elements each matches and how many of them show; and the
        // helper's button, if it shows (a failed helper test says it); with `find`, the buttons and links whose words
        // are exactly those, each with its place in the top page (`rect`, CSS pixels; `placed` when its frame could
        // tell where it is), for a test that taps one as a person would (a site's cookie question). Read only.
        const results = await real.scripting.executeScript({
          target: { tabId: message.tabId, allFrames: true },
          args: [message.fx ?? -1, message.fy ?? -1, message.css || [], message.find || "", message.tap || null],
          func: (fx, fy, css, find, tap) => {
            const show = (el) => {
              const r = el.getBoundingClientRect();
              const bg = getComputedStyle(el).backgroundImage || "";
              return { tag: el.tagName, cls: String(el.className || "").slice(0, 40), src: String(el.currentSrc || el.src || "").slice(0, 140),
                       obj: el.srcObject ? String(el.srcObject) : undefined, bg: bg === "none" ? undefined : bg.slice(0, 140),
                       secs: el.duration || undefined, rect: [Math.round(r.left), Math.round(r.top), Math.round(r.width), Math.round(r.height)] };
            };
            const big = (el) => { const r = el.getBoundingClientRect(); return r.width >= 100 && r.height >= 100; };
            const media = [];
            const buttons = [];
            const walk = (root) => {
              for (const el of root.querySelectorAll("*")) {
                if (/^(IMG|VIDEO|AUDIO|CANVAS|IMAGE|svg)$/i.test(el.tagName) && big(el)) media.push(show(el));
                if (find && el.matches("button, a, [role=button]") && (el.innerText || el.textContent || "").trim() === find) {
                  const r = el.getBoundingClientRect();
                  if (r.width > 0 && r.height > 0) buttons.push({ left: r.left, top: r.top, right: r.right, bottom: r.bottom });
                }
                const inner = el.shadowRoot || (typeof el.openOrClosedShadowRoot === "function" ? el.openOrClosedShadowRoot() : el.openOrClosedShadowRoot);
                if (inner && typeof inner === "object") walk(inner);
              }
            };
            walk(document);
            const at = fx >= 0 ? document.elementsFromPoint(innerWidth * fx, innerHeight * fy).slice(0, 15).map(show) : [];
            const styles = css.map((sel) => {
              const all = [...document.querySelectorAll(sel)];
              return { sel, n: all.length, shown: all.filter((el) => getComputedStyle(el).display !== "none").length };
            });
            // This frame's corner in the top page, as far up as its parents can be read.
            let dx = 0;
            let dy = 0;
            let placed = false;
            try {
              let w = window;
              for (; w.frameElement; w = w.parent) {
                const f = w.frameElement.getBoundingClientRect();
                dx += f.left + w.frameElement.clientLeft;
                dy += f.top + w.frameElement.clientTop;
              }
              placed = w === window.top;
            } catch {}
            const found = buttons.map((b) => ({ placed, rect: { left: b.left + dx, top: b.top + dy, right: b.right + dx, bottom: b.bottom + dy } }));
            // With `tap` (a point of the top page, CSS pixels), what this frame has there, its own place given.
            const under = tap && placed ? document.elementsFromPoint(tap[0] - dx, tap[1] - dy).slice(0, 6).map((el) => `${el.tagName}#${el.id}`) : undefined;
            return { href: location.href.slice(0, 140), at, media: media.slice(0, 30), css: styles, found, under,
              corner: placed ? [Math.round(dx), Math.round(dy), innerWidth, innerHeight] : undefined,
              // The helper's button (content.js) in this frame: whether it shows, where, for what.
              helper: (() => {
                const host = document.querySelector("herbs-dm-button");
                const b = host && host.openOrClosedShadowRoot && host.openOrClosedShadowRoot.querySelector("button:not(#keep):not(#drop)");
                if (!b) return null;
                const r = b.getBoundingClientRect();
                const mid = document.elementsFromPoint(r.left + r.width / 2, r.top + r.height / 2).slice(0, 4).map((el) => el.tagName);
                const ask = host.openOrClosedShadowRoot.querySelector("#ask");
                return `${b.className} at ${b.style.left},${b.style.top}: ${b.title} (ask ${ask ? ask.className || "closed" : "none"}, box ${Math.round(r.left)},${Math.round(r.top)} ${Math.round(r.width)}×${Math.round(r.height)}, ` +
                  `host ${getComputedStyle(host).display}/${getComputedStyle(host).visibility}, button ${getComputedStyle(b).display}/${getComputedStyle(b).pointerEvents}, at its middle ${mid}, ` +
                  `touch ${b.hasAttribute("data-touch")}: ${["(pointer: coarse)", "(any-pointer: coarse)", "(hover: none)"].map((q) => `${q} ${matchMedia(q).matches}`)} ` +
                  `points ${navigator.maxTouchPoints}, top ${(() => { try { return window.top.matchMedia("(pointer: coarse)").matches; } catch (e) { return String(e).slice(0, 40); } })()})`;
              })(),
              // The helper's pop-up while it's open: each of its buttons (#keep, #drop, #get, or its format) with its
              // box in the top page's CSS pixels and whether it's dimmed, the reason it shows, and its Quality list's
              // choices when it shows one, for tests to tap.
              ask: (() => {
                const host = document.querySelector("herbs-dm-button");
                const root = host && host.openOrClosedShadowRoot;
                const ask = root && root.querySelector("#ask.open");
                if (!ask) return undefined;
                const buttons = [...ask.querySelectorAll("button")].filter((b) => b.getClientRects().length).map((b) => {
                  const r = b.getBoundingClientRect();
                  return { name: b.dataset.format || b.id, text: b.textContent, dimmed: b.getAttribute("aria-disabled") === "true",
                    rect: { left: r.left + dx, top: r.top + dy, right: r.right + dx, bottom: r.bottom + dy } };
                });
                const h = root.querySelector("#dm").getBoundingClientRect();
                const quality = root.querySelector("#quality");
                const qualities = quality && !quality.hidden ? [...quality.querySelectorAll("option")].map((o) => o.textContent) : [];
                return { buttons, why: (root.querySelector("#formats .why") || {}).textContent || "", qualities,
                  // The helper's own button, where it is now (it moves beside the pop-up in a small frame).
                  helper: { left: h.left + dx, top: h.top + dy, right: h.right + dx, bottom: h.bottom + dy },
                  // The pop-up's own box, for the gap between it and the button.
                  box: (() => { const a = ask.getBoundingClientRect(); return { left: a.left + dx, top: a.top + dy, right: a.right + dx, bottom: a.bottom + dy }; })() };
              })(),
              // A player's own context menu while it shows (Vimeo's: "View keyboard shortcuts"), for the test that a
              // press on the helper doesn't open it too.
              menu: [...document.querySelectorAll('[class*="ContextMenu"]')]
                .filter((m) => m.getClientRects().length && getComputedStyle(m).visibility !== "hidden" && getComputedStyle(m).opacity !== "0")
                .map((m) => m.innerText.trim()).filter(Boolean).join(" | "),
            };
          },
        }).catch((e) => [{ result: { error: String(e) } }]);
        answer({ frames: (results || []).map((r) => r && r.result) });
        return;
      }
      if (message.type === "hdm-play") {
        // Starts the page's YouTube player (muted for a page out of sight, `mute`). youtube.js needs the player's own
        // streaming before it can download, as on the desktop where a person plays the video; on a phone YouTube's
        // player doesn't start by itself, and a page out of sight can't be tapped.
        await real.scripting.executeScript({
          target: { tabId: message.tabId, allFrames: true },
          world: "MAIN",
          args: [!!message.mute],
          func: (mute) => {
            const players = [document.getElementById("shorts-player"), document.getElementById("movie_player"), ...document.querySelectorAll(".html5-video-player")];
            for (const p of players) {
              if (!p) continue;
              try { if (mute && typeof p.mute === "function") p.mute(); if (typeof p.playVideo === "function") p.playVideo(); } catch {}
            }
            document.querySelectorAll("video").forEach((v) => { if (mute) v.muted = true; v.play().catch(() => {}); });
          },
        }).catch(() => {});
        answer({ ok: true });
        return;
      }
      if (message.type === "hdm-mute") {
        // A page the app runs out of sight plays without a sound: its players are kept muted.
        await real.scripting.executeScript({
          target: { tabId: message.tabId, allFrames: true },
          world: "MAIN",
          func: () => {
            const hush = () => document.querySelectorAll("video, audio").forEach((m) => { m.muted = true; });
            hush();
            setInterval(hush, 500);
          },
        }).catch(() => {});
        answer({ ok: true });
        return;
      }
      for (const listen of listeners) {
        let replied = false;
        const later = listen(message, sender, (a) => { replied = true; answer(a); });
        if (later === true || replied) return;
      }
      answer(null);
    } catch (e) {
      answer({ ok: false, error: String(e) });
    }
  });
})();
