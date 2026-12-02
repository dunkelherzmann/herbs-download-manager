// Tells the app about every request a page makes (what it is, its type), and which ones never completed (blocked).
const port = browser.runtime.connectNative("hdmscan");
browser.webRequest.onHeadersReceived.addListener(d => {
  const type = (d.responseHeaders || []).find(h => h.name.toLowerCase() === "content-type");
  port.postMessage({ seen: d.url, kind: d.type, contentType: type ? type.value : "", status: d.statusCode });
}, { urls: ["<all_urls>"] }, ["responseHeaders"]);
browser.webRequest.onErrorOccurred.addListener(d => {
  port.postMessage({ failed: d.url, kind: d.type, error: d.error });
}, { urls: ["<all_urls>"] });
port.postMessage({ ready: true });
