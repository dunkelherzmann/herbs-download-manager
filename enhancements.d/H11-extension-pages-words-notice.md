- [x] **The extension's list and Naming Rules page in the app's language, and the "as is" notice on the Naming Rules page.** *The browser extension's part of "Spanish", "Translate the app with a language file" and "An 'as is' notice" (2026-12-03); the crew's piece H11.* Every text the list (popup and side panel) and the Naming Rules page show, hover texts and accessible labels included, comes from `core/languages/extension-pages.<code>.json` through `hdm`'s `words` answer, as the page's button and the right-click menu already did; each page shows the words the app last gave at once and follows the app's answer, English until it answers. The kinds a page's scan gives (Picture, Archive…) show in the app's language too. The Naming Rules page ends with the short "as is" notice. Extension 1.57.
  - [x] Browser extension
  - **Edge Add-ons listing, drafted for Herbert to post (outward-facing, not done):** in Partner Center ▸ Herb's Download Manager ▸ Store listings ▸ English, the description's last line "Provided as is." becomes the approved short form, and one line tells Spanish speakers they're served:

    > The extension speaks the app's language: English or Spanish, or any language imported into the app.
    >
    > Provided as is, without warranty. You're responsible for what you download and for using it lawfully; the author isn't responsible for misuse.

    Once posted, `docs/edge-add-ons.md`'s Description takes the same two lines.
