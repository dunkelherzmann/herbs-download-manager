// The toolbar button's list (SPECIFICATION.md §13, §15): whether the browser's downloads go to the app, the videos
// and sounds this tab played and the files found on the page, each added to the app with a click, or several at once
// by selecting them. background.js does the work.

const api = globalThis.browser ?? chrome;
const $ = (id) => document.getElementById(id);
const ask = (message) => api.runtime.sendMessage(message);

// A kind's name, in the app's language (words.js), as the right-click menu names it.
const KIND = {
  stream: () => say("extension.menu.kind.stream", "Video stream"),
  dash: () => say("extension.menu.kind.stream", "Video stream"),
  "page-dash": () => say("extension.menu.kind.video", "Video"),
  youtube: () => say("extension.popup.kind.youtube", "YouTube video"),
  video: () => say("extension.menu.kind.video", "Video"),
  audio: () => say("extension.menu.kind.audio", "Audio"),
};
// The kind a page's scan gave a file (hdm names it in English: control.rs), in the app's language.
const FOUND_KIND = {
  "Video stream": () => say("extension.menu.kind.stream", "Video stream"),
  Video: () => say("extension.menu.kind.video", "Video"),
  Audio: () => say("extension.menu.kind.audio", "Audio"),
  Picture: () => say("extension.popup.kind.picture", "Picture"),
  Archive: () => say("extension.popup.kind.archive", "Archive"),
  Document: () => say("extension.popup.kind.document", "Document"),
  Program: () => say("extension.popup.kind.program", "Program"),
  File: () => say("extension.menu.kind.file", "File"),
};

// "2:07", "1:02:03".
function length(seconds) {
  if (!seconds) return "";
  const s = Math.round(seconds);
  const hms = [Math.floor(s / 3600), Math.floor((s % 3600) / 60), s % 60];
  return hms[0] ? `${hms[0]}:${String(hms[1]).padStart(2, "0")}:${String(hms[2]).padStart(2, "0")}` : `${hms[1]}:${String(hms[2]).padStart(2, "0")}`;
}

function size(bytes) {
  if (!bytes) return "";
  const units = ["B", "KB", "MB", "GB"];
  let n = bytes;
  let u = 0;
  while (n >= 1000 && u < units.length - 1) {
    n /= 1000;
    u += 1;
  }
  return `${u ? n.toFixed(1) : n} ${units[u]}`;
}

function title(item, tab) {
  // The server's own name for it (Content-Disposition) when it gave one.
  if (item.name) return item.name;
  const last = decodeURIComponent(item.url.split(/[?#]/)[0].split("/").pop() || "");
  // A link with no file's name in it (TikTok's end in "/"): its page, as the app names it.
  if (!/\.[a-z0-9]{2,5}$/i.test(last) && tab && tab.title) return tab.title;
  return last || new URL(item.url).hostname;
}

// The tab it's about: the window's active one; with `?page=ADDRESS` (the popup opened in a tab of its own, for tests
// and pictures), the tab showing that address.
async function currentTab() {
  const page = new URLSearchParams(location.search).get("page");
  if (page) return (await api.tabs.query({})).find((t) => t.url === page);
  const [tab] = await api.tabs.query({ active: true, currentWindow: true });
  return tab;
}

// In the side panel (`?panel=1`) the list follows the window's active tab.
const inPanel = new URLSearchParams(location.search).has("panel");
if (inPanel) document.body.classList.add("panel");

// An icon button at work: its icon turns, and it can't be pressed again meanwhile.
function busy(button, on) {
  button.disabled = on;
  button.classList.toggle("busy", on);
}

// Small monochrome icons, drawn for this list (16 × 16, a line in the text's color).
const ICON = {
  pencil: '<path d="M10.8 2.7l2.5 2.5-7.6 7.6-3.2.7.7-3.2z"/><path d="M9.4 4.1l2.5 2.5"/>',
  down: '<circle cx="8" cy="8" r="6.2"/><path d="M8 4.6v6.2M5.4 8.4L8 11l2.6-2.6"/>',
  chevron: '<path d="M4 6l4 4 4-4"/>',
  close: '<path d="M4 4l8 8M12 4l-8 8"/>',
  play: '<path d="M5 3.5v9l7.5-4.5z"/>',
  sound: '<path d="M3 6.2h2.4L8.6 3.4v9.2L5.4 9.8H3z"/><path d="M11 5.6a3.4 3.4 0 0 1 0 4.8M12.8 4a5.6 5.6 0 0 1 0 8"/>',
  file: '<path d="M4 1.8h5.2L12.4 5v9.2H4z"/><path d="M9 1.8V5h3.4"/>',
  video: '<rect x="1.8" y="3.4" width="12.4" height="9.2" rx="1.2"/><path d="M6.6 6v4l3.4-2z"/>',
  picture: '<rect x="1.8" y="2.8" width="12.4" height="10.4" rx="1.2"/><circle cx="5.6" cy="6.2" r="1.1"/><path d="M2 11.6l3.6-3.4 2.6 2.4 2-1.8 3.8 3.2"/>',
};
function icon(name) {
  const box = document.createElement("span");
  box.innerHTML = `<svg viewBox="0 0 16 16" aria-hidden="true">${ICON[name]}</svg>`;
  return box.firstChild;
}

// The kind's short badge before a name, as video players label their formats: HLS, DASH, MP4, MP3…
function badge(item, label) {
  if (item.kind === "stream") return "HLS";
  if (item.kind === "youtube") return "YOUTUBE";
  if (item.kind === "dash" || item.kind === "page-dash") return "DASH";
  const ext = (label.match(/\.([a-z0-9]{2,5})$/i) || [])[1];
  return ext ? ext.toUpperCase() : item.kind === "audio" ? "AUDIO" : item.kind === "video" ? "VIDEO" : "FILE";
}

// The items as last shown, so a refresh that changes nothing leaves the list (and its pickers) alone.
let shownKey = "";
// What a click on an item does on this site (its naming rule's action, §13).
let siteAction = "download";

async function show() {
  const tab = await currentTab();
  if (!tab) return;
  // Once a list: the app's From browsers box for this browser wins over the switch kept here (§13.1).
  const state = await ask({ type: "state", tabId: tab.id, sync: !synced }).catch(() => null);
  synced = true;
  if (!state) return;
  // The switch sets "Take over downloads" to its own state (never flips it), and isn't redrawn while that's under way.
  if (!switching) $("on").checked = state.on;
  $("on").disabled = !!state.aside;
  $("aside-note").hidden = !state.aside;
  $("on").onchange = async () => {
    switching = true;
    const answer = await ask({ type: "set-on", on: $("on").checked, tabId: tab.id }).catch(() => null);
    switching = false;
    if (answer) $("on").checked = answer.on;
  };
  // The tab's site's own switch: off, nothing on this site is captured (no list, no page button, no scan).
  $("site-row").hidden = !state.site;
  if (!switchingSite) $("site-on").checked = state.siteOn !== false;
  $("site-row").title = state.siteOn === false
    ? say("extension.popup.siteOffTip", "Off on {site}: nothing on this site is captured. Turn it on to list what its pages play and show the download button on them", { site: state.site })
    : say("extension.popup.siteOnTip", "On for {site}: list what its pages play and show the download button on them. Turn it off to capture nothing on this site", { site: state.site });
  $("site-on").setAttribute("aria-label", say("extension.popup.siteLabel", "Capture on {site}", { site: state.site }));
  $("site-on").onchange = async () => {
    switchingSite = true;
    await ask({ type: "set-site", on: $("site-on").checked, tabId: tab.id }).catch(() => null);
    switchingSite = false;
    shownKey = "";
    scannedUrl = "";
    lastFound = [];
    $("found").replaceChildren();
    $("found-heading").hidden = true;
    $("scan-note").hidden = true;
    show();
  };
  $("site-off-note").hidden = state.siteOn !== false;
  $("site-off-note").textContent = say("extension.popup.siteOff", "Off on {site}: nothing on this site is captured.", { site: state.site });
  gone = state.gone || [];
  $("min-size").value = String(state.minSize || 0);
  $("min-size").onchange = async () => {
    await ask({ type: "set-min-size", minSize: Number($("min-size").value) });
    showFound(tab);
  };
  siteAction = state.action || "download";
  $("rules").onclick = () => ask({ type: "rules", site: state.site }).then(() => window.close());
  $("order").value = state.order;
  $("order").onchange = async () => {
    await ask({ type: "set-order", order: $("order").value });
    shownKey = "";
    show();
  };
  $("panel-row").hidden = !state.panelOffered;
  $("panel").checked = state.panel;
  $("panel").onchange = async () => {
    await ask({ type: "set-panel", on: $("panel").checked });
  };
  // Reload: the tab loads again (the list starts afresh), and once it has, the page is looked through again.
  $("reload").onclick = async () => {
    const b = $("reload");
    b.disabled = true;
    b.textContent = say("extension.popup.reloading", "Reloading…");
    $("found").replaceChildren();
    $("found-heading").hidden = true;
    $("scan-note").hidden = true;
    lastFound = [];
    const loaded = loadedAgain(tab.id);
    await ask({ type: "look-again", tabId: tab.id });
    await loaded;
    b.disabled = false;
    b.textContent = say("extension.popup.reload", "Reload");
    shownKey = "";
    scannedUrl = "";
    show();
  };
  // Select All (Select None once all are), and Delete All: every item off the list.
  $("select-all").onclick = () => {
    const boxes = [...document.querySelectorAll(".card .pick input")];
    const all = boxes.length > 0 && boxes.every((b) => b.checked);
    for (const b of boxes) b.checked = !all;
    selectionChanged();
  };
  $("delete-all").onclick = async () => {
    const urls = lastFound.map((f) => f.url);
    $("items").replaceChildren();
    $("found").replaceChildren();
    $("found-heading").hidden = true;
    $("scan-note").hidden = true;
    $("empty").hidden = false;
    selectionChanged();
    await ask({ type: "remove-all", tabId: tab.id, urls });
  };
  $("scan").disabled = state.siteOn === false;
  const key = `${tab.id}|${state.siteOn}|${state.order}|${siteAction}|${state.items.map((i) => i.url || i.manifest.length).join("|")}`;
  if (key === shownKey) return;
  shownKey = key;
  const list = $("items");
  list.replaceChildren();
  $("empty").hidden = state.items.length > 0 || state.siteOn === false;
  for (const item of state.items) {
    const streamed = ["stream", "dash", "page-dash", "youtube"].includes(item.kind);
    const facts = item.kind === "page-dash"
      ? [item.sound ? say("extension.popup.kind.videoWithAudio", "Video with audio") : KIND.video(), item.quality, length(item.seconds)]
      : item.kind === "youtube" ? [KIND.youtube(), item.author, length(item.seconds)]
        : [KIND[item.kind] && KIND[item.kind](), size(item.size)];
    const label = item.kind === "youtube" ? item.title : streamed ? tab.title || title(item, tab) : title(item, tab);
    list.append(row(tab, item, label, facts));
  }
  selectionChanged();
  $("scan").onclick = async () => {
    busy($("scan"), true);
    const note = $("scan-note");
    note.className = "note";
    note.textContent = say("extension.popup.looking", "Looking through the page…");
    note.hidden = false;
    note.parentElement.querySelectorAll(":scope > button.open").forEach((b) => b.remove());
    const answer = await ask({ type: "scan", tabId: tab.id });
    busy($("scan"), false);
    note.hidden = true;
    const found = $("found");
    found.replaceChildren();
    $("found-heading").hidden = true;
    if (answer && answer.not_running) {
      // The app reads the page: offer to open it, then look again.
      note.className = "note not-running";
      note.textContent = say("extension.popup.notRunning", "Herb's Download Manager isn't running.");
      note.hidden = false;
      note.after(openButton(say("extension.popup.openAndLook", "Open and Look Again"), async () => {
        const opened = await ask({ type: "open" });
        if (opened && opened.ok) {
          note.hidden = true;
          $("scan").click();
        }
        return opened;
      }, note));
      return;
    }
    if (!answer || !answer.ok) {
      note.className = "note bad";
      note.textContent = (answer && answer.error) || say("extension.popup.noAnswer", "Herb's Download Manager didn't answer.");
      note.hidden = false;
      return;
    }
    lastFound = answer.found || [];
    showFound(tab);
  };
  // The page is looked through as soon as the list opens (and in the side panel, whenever its tab shows another
  // page), so its files and media are found without playing anything first.
  if (tab.url !== scannedUrl && /^https?:/.test(tab.url || "") && state.siteOn !== false) {
    scannedUrl = tab.url;
    $("scan").click();
  }
}
let scannedUrl = "";
// The files the page's last scan found, what was deleted from the list, and whether the switch is being set.
let lastFound = [];
let gone = [];
let switching = false;
let switchingSite = false;

// The files found on the page (the search results), without those deleted from the list or smaller than the size
// chosen beside their heading (a file of unknown size always shows).
function showFound(tab) {
  const found = $("found");
  const note = $("scan-note");
  found.replaceChildren();
  const min = Number($("min-size").value) || 0;
  const files = lastFound.filter((f) => !gone.includes(f.url));
  const shown = files.filter((f) => !min || !f.size || f.size >= min);
  $("found-heading").hidden = !files.length;
  note.hidden = shown.length > 0;
  note.className = "note";
  note.textContent = files.length
    ? say("extension.popup.noneThatBig", "No files of {size} or more on this page.", { size: $("min-size").selectedOptions[0].text })
    : say("extension.popup.noneFound", "No files or media found on this page.");
  for (const f of shown) {
    const item = { url: f.url, name: f.name, size: f.size || 0, kind: f.stream ? "stream" : "file", stream: f.stream, found: f.kind };
    found.append(row(tab, item, f.name, [FOUND_KIND[f.kind] ? FOUND_KIND[f.kind]() : f.kind, size(f.size)]));
  }
  selectionChanged();
}

// Resolves once the tab has loaded again (at most 30 s).
function loadedAgain(tabId) {
  return new Promise((done) => {
    let started = false;
    const finish = () => {
      api.tabs.onUpdated.removeListener(watch);
      clearTimeout(timer);
      done();
    };
    const watch = (id, change) => {
      if (id !== tabId) return;
      if (change.status === "loading") started = true;
      if (change.status === "complete" && started) finish();
    };
    const timer = setTimeout(finish, 30000);
    api.tabs.onUpdated.addListener(watch);
  });
}

// The bar of what's selected: how many, Add to Queue and Download; Select All says Select None once all are.
function selectionChanged() {
  const boxes = [...document.querySelectorAll(".card .pick input")];
  const picked = boxes.filter((b) => b.checked);
  $("selection").hidden = !picked.length;
  $("selected-count").textContent = say("extension.popup.selected", "{count} selected", { count: picked.length });
  const all = boxes.length > 0 && picked.length === boxes.length;
  $("select-all").textContent = all ? say("extension.popup.selectNone", "Select None") : say("extension.popup.selectAll", "Select All");
  $("select-all").title = all
    ? say("extension.popup.selectNoneTip", "Select None: untick every item in the list (⌘A, Ctrl+A)")
    : say("extension.popup.selectAllTip", "Select All: tick every item in the list (⌘A, Ctrl+A)");
  $("select-all").disabled = !boxes.length;
  $("delete-all").disabled = !$("page-view").querySelector(".card");
}
const pickedCards = () => [...$("page-view").querySelectorAll(".card")].filter((c) => c.querySelector(".pick input").checked);
$("download-selected").onclick = () => {
  for (const card of pickedCards()) card.addNow({ start: true });
};
$("queue-selected").onclick = () => {
  for (const card of pickedCards()) card.addNow({});
};
// ⌘A / Ctrl+A selects all (outside a text field), ⌘R / Ctrl+R reloads the tab rather than the list.
document.addEventListener("keydown", (e) => {
  if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey || $("page-view").hidden) return;
  const typing = /^(INPUT|TEXTAREA)$/.test(e.target.tagName) && e.target.type !== "checkbox";
  const k = e.key.toLowerCase();
  if (k === "a" && !typing) {
    e.preventDefault();
    $("select-all").click();
  } else if (k === "r") {
    e.preventDefault();
    if (!$("reload").disabled) $("reload").click();
  }
});

// A stream's quality and sound pickers, when it offers a choice: Highest first (chosen), then each lower quality
// (picture lines and bit rate); "As in Settings" first, then each sound language. `chosen()` gives what to send with the stream.
function pickers(item) {
  const box = document.createElement("div");
  box.className = "pickers";
  const list = (label, options) => {
    const select = document.createElement("select");
    select.className = "chip";
    select.setAttribute("aria-label", label);
    select.title = label;
    for (const [value, text] of options) select.append(new Option(text, value));
    box.append(select);
    return select;
  };
  const qualities = item.qualities || [];
  const sounds = item.sounds || [];
  // A YouTube video's qualities with their sizes (the best first, chosen by default); a stream's with its bit rate.
  const qualityLabel = say("extension.popup.quality", "Quality to download");
  const quality = qualities.length > 1 && (item.kind === "youtube"
    ? list(qualityLabel, qualities.map((q) => [String(q.lines), `${q.lines}p${q.size ? ` · ${size(q.size)}` : ""}`]))
    : list(qualityLabel, [["highest", say("extension.popup.highest", "Highest")],
      ...qualities.map((q) => [String(q.lines), `${q.lines}p${q.bandwidth ? ` · ${(q.bandwidth / 1e6).toFixed(1)} Mb/s` : ""}`])]));
  const sound = sounds.length > 1 && list(say("extension.popup.audio", "Audio to download (Auto: as in Settings)"), [
    ["*", say("extension.popup.autoAudio", "Auto audio")], ["", say("extension.popup.ownAudio", "The stream's own audio")],
    ...sounds.map((s) => [s.language, s.name === s.language ? s.language : `${s.name} (${s.language})`])]);
  const chosen = () => {
    const c = {};
    if (quality && quality.value) c.quality = quality.value;
    if (sound && sound.value !== "*") c.sound = sound.value;
    return c;
  };
  return { box: quality || sound ? box : null, chosen, chips: [quality, sound].filter(Boolean) };
}

// What an item is, for its picture: a picture (by its kind, the scan's kind, its type or its name), a whole video
// file, or something else.
const PICTURE_EXT = /\.(jpe?g|png|gif|webp|avif|bmp|svg|ico|tiff?|heic|heif|jxl)$/i;
const VIDEO_EXT = /\.(mp4|m4v|webm|mov|mkv|ogv|avi|wmv|flv|3gp)$/i;
const nameOf = (item) => {
  try { return [item.name || "", decodeURIComponent(new URL(item.url).pathname)]; } catch { return [item.name || ""]; }
};
// (A scan's "File" is a kind it couldn't tell, so the name decides.)
const named = (item, ext) => item.kind === "file" && (!item.found || item.found === "File") && nameOf(item).some((n) => ext.test(n));
const isPicture = (item) => item.kind === "image" || item.found === "Picture" || /^image\//.test(item.mime || "") || named(item, PICTURE_EXT);
const isVideoFile = (item) => item.kind === "video" || (item.kind === "file" && (item.found === "Video" || /^video\//.test(item.mime || "")))
  || named(item, VIDEO_EXT);

// A kind's mark in the picture's place: a sound, a file, or a video or picture that couldn't be shown.
function mark(box, name) {
  box.classList.add("mark");
  box.prepend(icon(name));
  return box;
}

// A picture's own image, asked for as its page would (cookies, Referer); its mark when it can't be loaded or is too
// big to load just for this (over 20 MB).
function pictureThumb(tab, item) {
  const box = document.createElement("span");
  box.className = "thumb";
  box.setAttribute("aria-hidden", "true");
  if (item.size > 20e6 || !item.url) return mark(box, "picture");
  ask({ type: "media-access", url: item.url, page: tab.url }).catch(() => null).then(() => {
    const img = document.createElement("img");
    img.alt = "";
    img.decoding = "async";
    img.onerror = () => { img.remove(); mark(box, "picture"); };
    img.src = item.url;
    box.prepend(img);
  });
  return box;
}

// A video's preview beside its name (§15), so several found on one page can be told apart: one picture and its
// length. A stream's picture comes from hdm (its smallest quality's first piece, three asked at a time); a whole
// video file's the browser reads itself. Without one, the video's mark.
let previewsRunning = 0;
const previewsWaiting = [];

function thumbnail(tab, item, streamed) {
  const box = document.createElement("span");
  box.className = "thumb";
  box.setAttribute("aria-hidden", "true");
  const time = document.createElement("span");
  time.className = "time";
  // Its length over the picture, after a play mark, as players show it.
  const overlay = document.createElement("span");
  overlay.className = "overlay";
  const play = document.createElement("span");
  play.className = "play";
  play.append(icon("play"));
  overlay.append(play, time);
  const show = (src, seconds, failed = () => mark(box, "video")) => {
    const video = document.createElement("video");
    video.muted = true;
    video.preload = "metadata";
    video.playsInline = true;
    video.onloadedmetadata = () => {
      if (!seconds && Number.isFinite(video.duration)) time.textContent = length(video.duration);
    };
    video.onerror = () => { video.remove(); failed(); };
    video.src = src;
    box.prepend(video);
    if (seconds) time.textContent = length(seconds);
  };
  box.append(overlay);
  // YouTube's own picture of the video, and its length.
  if (item.kind === "youtube") {
    const img = document.createElement("img");
    img.src = `https://i.ytimg.com/vi/${encodeURIComponent(item.videoId)}/mqdefault.jpg`;
    img.alt = "";
    img.onerror = () => { img.remove(); mark(box, "video"); };
    box.prepend(img);
    if (item.seconds) time.textContent = length(item.seconds);
    return box;
  }
  if (!streamed) {
    // Asked for as its page would (cookies, Referer): TikTok's server refuses its files to anyone without its cookie.
    // The browser sends the <video>'s own request from this page without the rule's Referer, and TikTok refuses it:
    // then its first 2 MB are fetched (which the rule reaches) and shown from here.
    const start = async () => {
      try {
        const r = await fetch(item.url, { cache: "no-store", headers: { Range: "bytes=0-2097151" } });
        if (!r.ok) throw new Error(String(r.status));
        show(`${URL.createObjectURL(await r.blob())}#t=1`, item.seconds);
      } catch {
        mark(box, "video");
      }
    };
    ask({ type: "media-access", url: item.url, page: tab.url }).catch(() => null).then(() => show(`${item.url}#t=1`, 0, start));
    return box;
  }
  if (item.seconds) time.textContent = length(item.seconds);
  const run = async () => {
    previewsRunning += 1;
    const answer = await ask({ type: "preview", tabId: tab.id, item }).catch(() => null);
    previewsRunning -= 1;
    if (previewsWaiting.length) previewsWaiting.shift()();
    if (!(answer && answer.ok && answer.preview)) return mark(box, "video");
    const bytes = Uint8Array.from(atob(answer.preview.mp4), (c) => c.charCodeAt(0));
    show(URL.createObjectURL(new Blob([bytes], { type: "video/mp4" })), answer.preview.seconds || item.seconds);
  };
  if (previewsRunning < 3) run();
  else previewsWaiting.push(run);
  return box;
}

// One item as a card (§13): its picture with its length, a badge for its kind, its name, what it is (size, site) or
// how adding it went; then ✏ (name it first), its quality and sound, and Download with ▾ for the other ways (Add to
// Queue, Audio as MP3, Copy Address). × takes it off the list.
function row(tab, item, label, facts) {
  const li = document.createElement("li");
  li.className = "card";
  const pick = item.kind === "stream" || item.kind === "youtube" ? pickers(item) : { chosen: () => ({}), chips: [] };
  const streamed = ["stream", "dash", "page-dash", "youtube"].includes(item.kind);
  // The picture: videos and streams get a preview, pictures their own image; a sound or another file, its kind's mark.
  let thumb;
  if (streamed || isVideoFile(item)) {
    thumb = thumbnail(tab, item, streamed);
  } else if (isPicture(item)) {
    thumb = pictureThumb(tab, item);
  } else {
    thumb = document.createElement("span");
    thumb.className = "thumb";
    thumb.setAttribute("aria-hidden", "true");
    mark(thumb, item.kind === "audio" || item.found === "Audio" ? "sound" : "file");
  }
  const body = document.createElement("div");
  body.className = "body";
  const name = document.createElement("span");
  name.className = "title";
  const tag = document.createElement("span");
  tag.className = "badge";
  tag.textContent = badge(item, label);
  name.append(tag, document.createTextNode(label));
  name.title = item.url || label;
  const detail = document.createElement("span");
  detail.className = "detail";
  const host = (() => { try { return item.url ? new URL(item.url).hostname : ""; } catch { return ""; } })();
  detail.textContent = [...facts, host].filter(Boolean).join(" · ");
  const tools = document.createElement("div");
  tools.className = "tools";
  body.append(name, detail, tools);
  // Its checkbox, over the picture's corner, for Select All and the selection's Download.
  const tick = document.createElement("label");
  tick.className = "pick";
  tick.title = say("extension.popup.selectItemTip", "Select this item");
  const box = document.createElement("input");
  box.type = "checkbox";
  box.setAttribute("aria-label", say("extension.popup.selectItem", "Select {name}", { name: label }));
  box.onchange = selectionChanged;
  tick.append(box);
  li.append(tick, thumb, body);
  // Everything that adds it, disabled while it is being added.
  const controls = [];
  const enable = (on) => controls.forEach((c) => { c.disabled = !on; });
  // Adds it (`extra`: start at once, sound only, a name), and says how that went in the card's second line.
  const add = async (extra) => {
    enable(false);
    detail.className = "detail";
    detail.textContent = say("extension.popup.adding", "Adding…");
    // Download and Add are a request for the app: it's opened in the background when it isn't running (§13).
    const answer = await ask({ type: "add", tabId: tab.id, item, ...pick.chosen(), ...extra, open: true });
    if (answer && answer.ok) {
      detail.className = "detail ok";
      detail.textContent = extra.start ? say("extension.popup.downloading", "Downloading") : say("extension.popup.added", "Added to the queue");
      appAnswered();
    } else if (answer && answer.not_running) {
      // The app isn't open: offer to open it, then download this at once.
      detail.className = "detail";
      detail.textContent = say("extension.popup.notRunning", "Herb's Download Manager isn't running.");
      body.append(openButton(say("extension.popup.openAndDownload", "Open and Download"), async () => {
        detail.textContent = say("extension.popup.opening", "Opening Herb's Download Manager…");
        const opened = await ask({ type: "open" });
        if (!(opened && opened.ok)) return opened;
        detail.textContent = say("extension.popup.adding", "Adding…");
        const added = await ask({ type: "add", tabId: tab.id, item, ...pick.chosen(), ...extra, start: true });
        if (added && added.ok) {
          detail.className = "detail ok";
          detail.textContent = say("extension.popup.downloading", "Downloading");
          appAnswered();
        }
        return added;
      }, detail));
    } else {
      detail.className = "detail bad";
      detail.textContent = (answer && answer.error) || say("extension.popup.noAnswer", "Herb's Download Manager didn't answer.");
      enable(true);
    }
  };
  // The selection's Download and Add to Queue: added as it is (its site's rule still names it).
  li.addNow = (extra) => {
    if (!main.disabled) add(extra);
  };
  // A name first: the one it would get, to change, then Download or Add.
  const nameFirst = async (start) => {
    if (body.querySelector(".naming")) return;
    const { name: proposed } = await ask({ type: "name", tabId: tab.id, item });
    const form = document.createElement("form");
    form.className = "naming";
    const field = document.createElement("input");
    field.value = proposed || "";
    field.setAttribute("aria-label", say("extension.popup.nameLabel", "Name to save it under"));
    const ok = document.createElement("button");
    ok.type = "submit";
    ok.textContent = start ? say("extension.popup.download", "Download") : say("extension.popup.add", "Add");
    const cancel = document.createElement("button");
    cancel.type = "button";
    cancel.textContent = say("extension.popup.cancel", "Cancel");
    cancel.onclick = () => form.remove();
    form.append(field, ok, cancel);
    form.onsubmit = (e) => {
      e.preventDefault();
      form.remove();
      add({ ...(start ? { start: true } : {}), name: field.value.trim() || proposed });
    };
    tools.before(form);
    field.focus();
    field.setSelectionRange(0, Math.max(0, field.value.lastIndexOf(".")));
  };
  // Download Section: From and To (H:MM:SS), To filled in with its length when known; then Download.
  const section = () => {
    if (body.querySelector(".section")) return;
    const form = document.createElement("form");
    form.className = "naming section";
    const time = (label, value) => {
      const field = document.createElement("input");
      field.className = "time-field";
      field.value = value;
      field.placeholder = "0:00:00";
      field.inputMode = "numeric";
      field.setAttribute("aria-label", label);
      field.title = say("extension.popup.timeTip", "{label} (hours, minutes and seconds: 1:02:30)", { label });
      const words = document.createElement("label");
      words.className = "time-label";
      words.textContent = label;
      words.append(field);
      form.append(words);
      return field;
    };
    const clock = (s) => { const t = Math.round(s); return `${Math.floor(t / 3600)}:${String(Math.floor(t / 60) % 60).padStart(2, "0")}:${String(t % 60).padStart(2, "0")}`; };
    const from = time(say("extension.popup.from", "From"), "0:00:00");
    const to = time(say("extension.popup.to", "To"), item.seconds ? clock(item.seconds) : "");
    const ok = document.createElement("button");
    ok.type = "submit";
    ok.textContent = say("extension.popup.download", "Download");
    const cancel = document.createElement("button");
    cancel.type = "button";
    cancel.textContent = say("extension.popup.cancel", "Cancel");
    cancel.onclick = () => form.remove();
    form.append(ok, cancel);
    const valid = (t) => /^\d{1,6}(:[0-5]?\d){0,2}$/.test(t.trim());
    form.onsubmit = (e) => {
      e.preventDefault();
      const [a, b] = [from.value.trim(), to.value.trim()];
      const bad = [from, to].find((f) => f.value.trim() && !valid(f.value));
      if (bad) {
        detail.className = "detail bad";
        detail.textContent = say("extension.popup.badTime", "“{time}” isn't a time: give hours, minutes and seconds, such as 1:02:30", { time: bad.value });
        bad.focus();
        return;
      }
      form.remove();
      add({ start: true, from: a || "0:00:00", ...(b ? { to: b } : {}) });
    };
    tools.before(form);
    from.focus();
    from.select();
  };
  // What Download does on this site (its naming rule's action, §13): download it, ask for a name first, take only
  // the sound, or copy the address. `start`: Download now; otherwise it waits its turn in the queue.
  const action = siteAction === "sound" && !streamed ? "download" : siteAction === "copy" && !item.url ? "download" : siteAction;
  const choose = async (start) => {
    const when = start ? { start: true } : {};
    if (action === "sound") return add({ ...when, mp3: true });
    if (action === "copy") return copy();
    if (action === "ask") return nameFirst(start);
    return add(when);
  };
  const copy = async () => {
    await navigator.clipboard.writeText(item.url).catch(() => {});
    detail.className = "detail ok";
    detail.textContent = say("extension.popup.copied", "Address copied");
  };
  // ✏ Name it first.
  const pencil = document.createElement("button");
  pencil.className = "tool";
  pencil.append(icon("pencil"));
  pencil.title = say("extension.popup.nameFirstTip", "Name it first: change the name it's saved under, then download it");
  pencil.setAttribute("aria-label", say("extension.popup.nameFirstLabel", "Name {name} first, then download it", { name: label }));
  pencil.onclick = () => nameFirst(true);
  controls.push(pencil);
  tools.append(pencil);
  // Its quality and sound (a stream that offers a choice), or what it is: format and quality or size.
  if (pick.chips.length) {
    for (const chip of pick.chips) {
      controls.push(chip);
      tools.append(chip);
    }
  } else {
    const what = document.createElement("span");
    what.className = "chip static";
    const format = document.createElement("span");
    format.className = "format";
    format.textContent = streamed ? "MP4" : badge(item, label);
    what.append(format, document.createTextNode(item.quality || size(item.size) || length(item.seconds) || ""));
    tools.append(what);
  }
  // Download, with ▾ for the other ways.
  const split = document.createElement("span");
  split.className = "split";
  const main = document.createElement("button");
  main.className = "main";
  main.append(icon("down"), document.createTextNode(action === "copy" ? say("extension.popup.copyAddress", "Copy Address") : say("extension.popup.download", "Download")));
  main.title = {
    ask: say("extension.popup.askTip", "Name it, then download it now"),
    sound: say("extension.popup.soundTip", "Download only its audio now (.aac, or .mp3), as the site sends it"),
    copy: say("extension.popup.copyTip", "Copy its address"),
  }[action] || say("extension.popup.downloadTip", "Download it now");
  main.setAttribute("aria-label", `${main.title}: ${label}`);
  main.onclick = () => choose(true);
  const more = document.createElement("button");
  more.className = "more";
  more.append(icon("chevron"));
  more.title = say("extension.popup.moreTip", "More ways: Add to Queue, Audio as MP3, Copy Address");
  more.setAttribute("aria-label", say("extension.popup.moreLabel", "More ways to add {name}", { name: label }));
  more.setAttribute("aria-haspopup", "menu");
  more.setAttribute("aria-expanded", "false");
  const menu = document.createElement("div");
  menu.className = "menu";
  menu.setAttribute("role", "menu");
  menu.hidden = true;
  const entry = (text, help, run) => {
    const b = document.createElement("button");
    b.textContent = text;
    b.title = help;
    b.setAttribute("role", "menuitem");
    b.onclick = () => {
      close();
      run();
    };
    menu.append(b);
  };
  entry(say("extension.popup.addToQueue", "Add to Queue"), say("extension.popup.queueTip", "Add it to the queue, to download in its turn"), () => choose(false));
  if (action !== "download") {
    entry(say("extension.popup.downloadNow", "Download Now"), say("extension.popup.downloadNowTip", "Download it now, as it is"), () => add({ start: true }));
  }
  // A streamed video's sound alone, as an MP3; a page's video with no sound gets none.
  if (streamed && !(item.kind === "page-dash" && item.sound === false)) {
    // Its sound as an MP3: kept as it came when it is MP3, else converted by the app at the sound's own quality.
    entry(say("extension.popup.mp3", "Audio as MP3"),
      say("extension.popup.mp3Tip", "Download only its audio as an MP3, converted by the app at the audio's own quality when it isn't MP3"),
      () => add({ start: true, mp3: true }));
  }
  // A part of a long stream: from and to (HLS streams, whose pieces say their length).
  if (item.kind === "stream") {
    entry(say("extension.popup.section", "Download Section…"),
      say("extension.popup.sectionTip", "Download only a part of it: from one time to another (hours, minutes, seconds)"), () => section());
  }
  if (item.url && action !== "copy") entry(say("extension.popup.copyAddress", "Copy Address"), say("extension.popup.copyTip", "Copy its address"), copy);
  const close = () => {
    menu.hidden = true;
    more.setAttribute("aria-expanded", "false");
    document.removeEventListener("click", outside, true);
  };
  const outside = (e) => { if (!split.contains(e.target)) close(); };
  more.onclick = () => {
    if (!menu.hidden) return close();
    menu.hidden = false;
    more.setAttribute("aria-expanded", "true");
    document.addEventListener("click", outside, true);
    menu.firstChild.focus();
  };
  // The keyboard: ↑ ↓ (and Tab, ⇧Tab) move through the items, wrapping round, Home and End go to the ends, Return
  // runs the item, Esc closes the menu.
  menu.onkeydown = (e) => {
    const items = [...menu.querySelectorAll("button")];
    const at = items.indexOf(document.activeElement);
    const go = (i) => { e.preventDefault(); items[(i + items.length) % items.length].focus(); };
    if (e.key === "Escape") {
      e.preventDefault();
      close();
      more.focus();
    } else if (e.key === "ArrowDown" || (e.key === "Tab" && !e.shiftKey)) go(at + 1);
    else if (e.key === "ArrowUp" || (e.key === "Tab" && e.shiftKey)) go(at - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(items.length - 1);
  };
  // ↓ on ▾ opens the menu, as on a menu button.
  more.onkeydown = (e) => {
    if (e.key === "ArrowDown" && menu.hidden) {
      e.preventDefault();
      more.click();
    }
  };
  split.append(main, more, menu);
  controls.push(main, more);
  tools.append(split);
  // ×: off the list (until the tab goes to another page).
  const remove = document.createElement("button");
  remove.className = "remove";
  remove.append(icon("close"));
  remove.title = say("extension.popup.removeTip", "Remove from this list");
  remove.setAttribute("aria-label", say("extension.popup.removeLabel", "Remove {name} from this list", { name: label }));
  remove.onclick = async () => {
    li.remove();
    selectionChanged();
    if (item.found) gone.push(item.url);
    await ask({ type: "remove", tabId: tab.id, item: { kind: item.kind, url: item.url, manifest: item.manifest } });
    if (!item.found && !document.querySelector("#items li")) $("empty").hidden = false;
  };
  li.append(remove);
  return li;
}

// A button under an item or a note that opens the app and carries on (`then`): it goes once done, and a failure is
// written into `detail`.
// The app answered after all (opened from the list): a scan that found it closed looks again, so "isn't running"
// doesn't stay under a download it just took.
function appAnswered() {
  const note = $("scan-note");
  if (note.hidden || !note.classList.contains("not-running")) return;
  note.hidden = true;
  note.parentElement.querySelectorAll(":scope > button.open").forEach((b) => b.remove());
  $("scan").click();
}

function openButton(label, then, detail) {
  const open = document.createElement("button");
  open.className = "text-button open";
  open.textContent = label;
  open.onclick = async () => {
    open.disabled = true;
    const answer = await then();
    if (answer && answer.ok) {
      open.remove();
    } else {
      detail.className = detail.className.replace(/\b(ok)\b/, "") + " bad";
      detail.textContent = (answer && answer.error) || say("extension.popup.noAnswer", "Herb's Download Manager didn't answer.");
      open.disabled = false;
    }
  };
  return open;
}

let synced = false;

// ---- Downloads (§13.2): the app's own list, in short, asked for once a second while shown ------------------------

const isMac = /Mac/.test(navigator.platform);
const FILE_ICON = {
  video: /\.(mp4|m4v|mkv|webm|mov|avi|ts)$/i,
  audio: /\.(mp3|m4a|aac|flac|wav|ogg|opus)$/i,
  picture: /\.(jpe?g|png|gif|webp|heic|avif|svg)$/i,
  archive: /\.(zip|rar|7z|tar|gz|xz|bz2|iso|dmg)$/i,
};
const DOWNLOAD_ICON = {
  ...ICON,
  audio: '<path d="M6 12.2V3.4l7-1.4v8.6"/><circle cx="4.3" cy="12.2" r="1.7"/><circle cx="11.3" cy="10.6" r="1.7"/>',
  archive: '<path d="M4 1.8h8.4v12.4H4z"/><path d="M8 1.8v1.4M8 4.4v1.4M8 7v1.4"/><rect x="6.8" y="9.4" width="2.4" height="2.4" rx="0.4"/>',
  pause: '<path d="M5.6 3.5v9M10.4 3.5v9"/>',
  resume: '<path d="M5 3.2v9.6l7.6-4.8z" fill="currentColor"/>',
  open: '<path d="M9.5 2.5h4v4M13.5 2.5L8 8M12 9.5v4H2.5V4h4"/>',
  reveal: '<path d="M1.8 4.2c0-.8.6-1.4 1.4-1.4h3l1.4 1.6h5.2c.8 0 1.4.6 1.4 1.4v6.4c0 .8-.6 1.4-1.4 1.4H3.2c-.8 0-1.4-.6-1.4-1.4z"/>',
};
const downloadIcon = (name) => {
  const box = document.createElement("span");
  box.innerHTML = `<svg viewBox="0 0 16 16" aria-hidden="true">${DOWNLOAD_ICON[name]}</svg>`;
  return box.firstChild;
};
const kindOf = (name) => Object.keys(FILE_ICON).find((k) => FILE_ICON[k].test(name)) || "file";
const RUNNING_STATES = ["connecting", "downloading", "finishing"];

// ["12.4", "38.0 MB"]: the first unit goes when both share it ("900 KB", "1.2 MB" keep both).
function sizeOf(done, total) {
  const a = size(done) || "0 B";
  const b = size(total);
  const unit = (t) => t.split(" ")[1];
  return [unit(a) === unit(b) ? a.split(" ")[0] : a, b];
}

// "12.4 of 38.0 MB · 2.1 MB/s · 0:17 left", "Waiting · 88 MB", "38.0 MB · Today at 09:14", or its failure.
function downloadFacts(d) {
  if (d.state === "failed") return d.status;
  if (d.state === "finished") {
    const at = d.finished ? new Date(d.finished * 1000) : null;
    let when = "";
    if (at) {
      // The clock as the app's list writes it, 24-hour ("Today at 09:14"), in the app's language, not the browser's.
      const locale = say("extension.popup.locale", "en");
      const clock = { hour: "2-digit", minute: "2-digit", hourCycle: "h23" };
      const time = at.toLocaleTimeString(locale, clock);
      when = at.toDateString() === new Date().toDateString() ? say("extension.popup.downloads.today", "Today at {time}", { time })
        : at.toLocaleString(locale, { day: "numeric", month: "short", year: "numeric", ...clock });
    }
    return [size(d.size || d.downloaded), when].filter(Boolean).join(" · ");
  }
  if (d.state === "waiting") return [say("extension.popup.downloads.waiting", "Waiting"), size(d.size)].filter(Boolean).join(" · ");
  const [part, whole] = d.size ? sizeOf(d.downloaded, d.size) : [];
  const doneOf = d.size ? say("extension.popup.downloads.of", "{done} of {size}", { done: part, size: whole }) : size(d.downloaded) || "0 B";
  if (d.state === "paused") return [say("extension.popup.downloads.paused", "Paused"), doneOf].join(" · ");
  if (d.state !== "downloading") return d.status;
  const speed = size(d.speed) || "0 B";
  if (!d.size) return say("extension.popup.downloads.progressNoSize", "{done} · {speed}/s", { done: size(d.downloaded) || "0 B", speed });
  const left = d.speed ? length((d.size - d.downloaded) / d.speed) : "";
  const text = say("extension.popup.downloads.progress", "{done} of {size} · {speed}/s · {left} left", { done: part, size: whole, speed, left });
  return left ? text : text.replace(/ · [^·]*$/, "");
}

function downloadButton(name, label, tip, action, d) {
  const b = document.createElement("button");
  b.append(downloadIcon(name));
  b.title = tip;
  b.setAttribute("aria-label", label);
  b.onclick = async (e) => {
    e.stopPropagation();
    b.disabled = true;
    const answer = await ask({ type: "control", action, id: d.id }).catch(() => null);
    b.disabled = false;
    if (!(answer && answer.ok)) showDownloadError(d.id, (answer && answer.error) || say("extension.popup.noAnswer", "Herb's Download Manager didn't answer."));
    refreshDownloads();
  };
  return b;
}

// A button's refusal ("report.pdf isn't in its folder any more") stays under its download until the list changes.
const downloadErrors = new Map();
function showDownloadError(id, text) {
  downloadErrors.set(id, text);
  downloadsKey = "";
}

let downloadsKey = "";
function showDownloads(answer) {
  const running = answer && answer.ok;
  const list = running ? answer.downloads || [] : [];
  $("app-closed").hidden = running;
  $("downloads-empty").hidden = !running || list.length > 0;
  $("open-app").hidden = !running;
  const queue = $("queue");
  const started = running && answer.queue;
  queue.disabled = !running;
  queue.dataset.started = started ? "1" : "";
  queue.textContent = started ? say("extension.popup.downloads.stopQueue", "Stop Queue") : say("extension.popup.downloads.startQueue", "Start Queue");
  queue.title = started ? say("extension.popup.downloads.stopQueueTip", "Stop Queue: stop starting new items from the queue")
    : say("extension.popup.downloads.startQueueTip", "Start Queue: download waiting items one after another");
  $("stop-all").disabled = !running || !(started || list.some((d) => RUNNING_STATES.includes(d.state)));
  const key = JSON.stringify(list.map((d) => [d.id, d.state, d.status, d.downloaded, d.speed, d.size, d.finished, d.name])) + [...downloadErrors].join();
  if (key === downloadsKey) return;
  downloadsKey = key;
  const shown = new Set(list.map((d) => d.id));
  for (const id of downloadErrors.keys()) if (!shown.has(id)) downloadErrors.delete(id);
  $("downloads").replaceChildren(...list.map(downloadCard));
}

function downloadCard(d) {
  const card = document.createElement("li");
  card.className = "card download";
  card.tabIndex = 0;
  card.title = say("extension.popup.downloads.showTip", "{name}: show it in Herb's DM's window", { name: d.name });
  const tile = document.createElement("span");
  tile.className = "tile";
  tile.append(downloadIcon(kindOf(d.name)));
  const body = document.createElement("div");
  body.className = "body";
  const name = document.createElement("span");
  name.className = "name";
  name.textContent = d.name;
  body.append(name);
  if (!["finished", "failed"].includes(d.state)) {
    const bar = document.createElement("div");
    bar.className = "bar";
    const fill = document.createElement("span");
    fill.style.width = d.size ? `${Math.min(100, (100 * d.downloaded) / d.size).toFixed(1)}%` : "0";
    bar.append(fill);
    body.append(bar);
  }
  const facts = document.createElement("span");
  const error = downloadErrors.get(d.id);
  facts.className = d.state === "failed" || error ? "detail bad" : "detail";
  facts.textContent = error || downloadFacts(d);
  body.append(facts);
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  if (d.state === "finished") {
    buttons.append(downloadButton("open", say("extension.popup.downloads.open", "Open"), say("extension.popup.downloads.openTip", "Open: open the file with its app"), "open", d));
    buttons.append(isMac
      ? downloadButton("reveal", say("extension.popup.downloads.showInFinder", "Show in Finder"), say("extension.popup.downloads.showInFinderTip", "Show in Finder: show the file in its folder"), "reveal", d)
      : downloadButton("reveal", say("extension.popup.downloads.showInFolder", "Show in Folder"), say("extension.popup.downloads.showInFolderTip", "Show in Folder: show the file in its folder"), "reveal", d));
  } else if (d.state === "paused" || d.state === "failed") {
    buttons.append(downloadButton("resume", say("extension.popup.downloads.resume", "Resume"), say("extension.popup.downloads.resumeTip", "Resume: continue this download"), "resume", d));
  } else {
    buttons.append(downloadButton("pause", say("extension.popup.downloads.pause", "Pause"), say("extension.popup.downloads.pauseTip", "Pause: stop this download, keeping what's downloaded"), "pause", d));
  }
  card.append(tile, body, buttons);
  const showIt = () => ask({ type: "control", action: "show", id: d.id }).catch(() => null);
  card.onclick = showIt;
  card.onkeydown = (e) => {
    if (e.key === "Enter" && e.target === card) showIt();
  };
  return card;
}

let downloadsTimer = null;
async function refreshDownloads() {
  showDownloads(await ask({ type: "downloads" }).catch(() => null));
}

// Which half is shown; the last one shown comes back (kept in the extension's storage).
async function showView(view, keep = true) {
  const downloads = view === "downloads";
  $("tab-page").setAttribute("aria-selected", String(!downloads));
  $("tab-downloads").setAttribute("aria-selected", String(downloads));
  $("page-view").hidden = downloads;
  $("page-bar").hidden = downloads;
  $("downloads-view").hidden = !downloads;
  $("downloads-bar").hidden = !downloads;
  if (downloads) $("selection").hidden = true;
  else selectionChanged();
  clearInterval(downloadsTimer);
  downloadsTimer = null;
  if (downloads) {
    downloadsKey = "";
    refreshDownloads();
    downloadsTimer = setInterval(refreshDownloads, 1000);
  }
  if (keep) await api.storage.local.set({ "popup-view": downloads ? "downloads" : "page" }).catch(() => {});
}
$("tab-page").onclick = () => showView("page");
$("tab-downloads").onclick = () => showView("downloads");
const barAction = (action) => async () => {
  await ask({ type: "control", action }).catch(() => null);
  refreshDownloads();
};
$("queue").onclick = async () => barAction($("queue").dataset.started ? "stop-queue" : "start-queue")();
$("stop-all").onclick = barAction("stop-all");
const openApp = async () => {
  await ask({ type: "open" }).catch(() => null);
  refreshDownloads();
};
$("open-app").onclick = openApp;
$("open-app-now").onclick = openApp;
api.storage.local.get({ "popup-view": "page" }).then(({ "popup-view": view }) => showView(view, false)).catch(() => showView("page", false));

// The extension's version beside Naming Rules ("Version 1.17").
const version = api.runtime.getManifest && api.runtime.getManifest().version;
const showVersion = () => { $("version").textContent = version ? say("extension.popup.version", "Version {version}", { version }) : ""; };
// The app's words first (the last ones it gave, at once); when it answers with others, the list is drawn again in them.
loadWords(async () => {
  showVersion();
  shownKey = "";
  show();
  // Downloads' rows too: they are drawn again only when the app's list changes.
  downloadsKey = "";
  if (!$("downloads-view").hidden) refreshDownloads();
  const tab = await currentTab();
  if (tab && lastFound.length) showFound(tab);
}, () => {
  showVersion();
  show();
});
// What the tab finds while the list is open (after Look Again, say) joins it; in the side panel, so does another tab.
api.storage.session.onChanged.addListener(() => show());
if (inPanel) {
  api.tabs.onActivated.addListener(() => show());
  api.tabs.onUpdated.addListener((id, change) => {
    if (change.status === "complete" || change.title) show();
  });
}
