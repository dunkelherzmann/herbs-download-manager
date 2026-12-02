// Herb's DM for Android: tells the app which extension tab this page is in (each of the app's browser pages is one
// GeckoView session), so it can ask the extension about that page. The top frame only.
(() => {
  const api = globalThis.browser;
  api.runtime.sendMessage({ type: "hdm-my-tab" })
    .then((r) => r && api.runtime.sendNativeMessage("hdm_tab", { tab: r.tab, url: location.href }))
    .catch(() => {});
})();
