// helper.html?sw's service worker: as WhatsApp Web's, it answers its own site's /browse/stream/video?key=… (which the
// network doesn't have) with the video it fetches elsewhere, here MDN's real CC0 clip.
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));
self.addEventListener("fetch", (e) => {
  if (new URL(e.request.url).pathname === "/browse/stream/video") {
    e.respondWith(fetch("https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4"));
  }
});
