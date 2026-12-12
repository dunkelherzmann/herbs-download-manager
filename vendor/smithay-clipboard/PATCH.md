# smithay-clipboard 0.7.3, shared and taking drops

A copy of smithay-clipboard 0.7.3 (MIT, https://github.com/smithay/smithay-clipboard) used through `[patch.crates-io]`
in the workspace's Cargo.toml, so egui-winit's clipboard is this one. Four changes: two for drops on Wayland
(`app/src/drop_target.rs`, SPECIFICATION.md §5.4), one for pasting a copied part of a page, one so that a paste never waits for good:

- `src/lib.rs`: every `Clipboard` on one display shares one worker thread, which ends with the last of them (the
  window closed and opened again gets a new one). egui-winit
  makes a clipboard for each window, and each made its own data device. GNOME (Mutter) keeps one data device per
  client: making one unlinks the one before for good (no paste, no drags), and a drag goes to whichever of the
  client's devices comes first in a list that keyboard focus reorders. With one device, pastes from other apps and
  drags over any of the app's windows both reach it.
- `src/lib.rs`, `src/state.rs`: `set_drop_handler` puts in a `DropHandler`; the data device's enter, leave, drop and
  source-actions and motion events go to it (motion for the row a drag is over) (upstream ignores them). `sctk` is re-exported so the app names the same types.

When egui moves to a newer smithay-clipboard, copy the new one here and make the same four changes again.
- `src/lib.rs`, `src/worker.rs`, `src/state.rs`, `src/mime.rs`: `load_kind` reads the clipboard's data of one kind
  (`text/html`, `chromium/x-source-url`, `text/x-moz-url-priv`) as UTF-8 or UTF-16 text, for pasting a copied part of
  a web page with its relative links counted against the page (`app/src/drop_target.rs`, SPECIFICATION.md §5.2).
- `src/lib.rs`, `src/worker.rs`, `src/state.rs`: a load gives up on a clipboard owner that stays silent (`read_all`,
  `READ_LIMIT`, 2 s: the pipe is closed and the read answers `TimedOut`), and every load carries a number its reply
  goes back with, so `ask` never takes a late reply for the next load (bugs.md, #451). `ask` waits at most 3 s for the whole read
  (`wait_for_reply`), as the window waits on it: a copy that streams in more slowly than that fails the paste.
