// WebKit's page player runs, the Mac's and Linux's (Part II §15): passes on the JSON and plain text bodies the page's
// fetch and XMLHttpRequest get that name a playlist (.m3u8, .mpd), up to 512 KB each, for the app to read the addresses
// from. A player can be given its stream's address and never fetch it: Vimeo's player.js 4.46 throws in WebKitGTK
// before it does, and on the Mac it gets its settings and waits. WebKit keeps no body below the page's scripts for most
// fetches, so this reads them in the page.
(() => {
  if (window.__hdmBodies) return; window.__hdmBodies = 1;
  const MAX = 512 * 1024;
  const readable = type => /^[^;]*[/+]json\s*(;|$)|^\s*text\/plain\s*(;|$)/i.test(type || '');
  const post = (url, type, text) => { try {
    if (!readable(type) || typeof text !== 'string' || text.length > MAX || !/\.(m3u8|mpd)/i.test(text)) return;
    window.webkit.messageHandlers.hdmPlayed.postMessage(JSON.stringify({ hdmBody: text, url: String(url), frame: location.href }));
  } catch (e) {} };
  const f = window.fetch;
  if (f) window.fetch = function () { const p = f.apply(this, arguments);
    p.then(r => { try {
      const type = r.headers.get('content-type');
      if (!readable(type) || Number(r.headers.get('content-length')) > MAX) return;
      r.clone().text().then(t => post(r.url, type, t), () => {});
    } catch (e) {} }, () => {}); return p; };
  const open = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (method, url) {
    this.addEventListener('load', () => { try {
      let text = null;
      if (this.responseType === '' || this.responseType === 'text') text = this.responseText;
      else if (this.responseType === 'json' && this.response != null) text = JSON.stringify(this.response);
      if (text !== null) post(this.responseURL || String(url), this.getResponseHeader('content-type'), text);
    } catch (e) {} });
    return open.apply(this, arguments); };
})();
