- [ ] **Links dropped on an unfinished row don't become its mirrors** (*found in design review* 2026-12-07, fix/open-with-and-drop). The spec (§2, Part II) and design/desktop/layout.md (`main-drop`) say links dragged over an unfinished download highlight only that row ("Drop to add as mirrors") and, dropped, become its mirrors (§7.1), with a note in the footer. The desktop has no code for it: a drop anywhere dims the whole window and opens Add Links. Fix: hit-test the drop point against the list's rows (each system's drop target has it), highlight the row and add the links as its mirrors, with pictures.
  - [ ] Mac
  - [ ] Linux
  - [ ] Windows
- [x] **Links dropped on the Add Links window itself aren't taken on the Mac and Windows** (*found in testing* 2026-12-07, fix/open-with-and-drop). Add Links is a window of its own there, and only the main window has a drop target, so a link dropped on Add Links does nothing; dropped on the main window it joins Add Links' list, as §5.3 says. Fixed: every window of the app gets the same drop target as it opens (`drop_target::cover_windows`); on the Mac, text dropped on Add Links joined its list in a live test; on Windows, selected text from Edge and a file
  from Explorer dropped on Add Links joined its list, with the window dimmed and "Drop links to add them" while dragged.
  On GNOME (Wayland) a drag went to whichever data device Mutter listed first, often egui's clipboard of another
  window, and the app's own device left pasting from other apps broken: the app now has one data device, the
  clipboard's, shared by every window (vendor/smithay-clipboard/PATCH.md). Live on Ubuntu: a links file from Files
  dropped on the main window opened "Add 2 Links", an Edge link dropped on Add Links joined its list (dimmed and
  "Drop links to add them" while dragged), and Ctrl+V of text copied in another app still pasted.
  - [x] Mac
  - [x] Linux
  - [x] Windows
- [ ] **Quit leaves the app running while Add Links or New Download is open on Windows** (*found in testing* 2026-12-07, fix/open-with-and-drop). Ctrl+Q closes the main window, but an open Add Links or New Download window stays on screen, no longer drawn, and the process keeps running until it is ended in Task Manager. The installed 0.2.389 does the same, so it predates this branch. Fix: Quit closes every window of the app before the main one (or ends the process once the main window closes), with a test; check the Mac and Linux too.
  - [ ] Windows
- [ ] **Add Links on GNOME opens too short: its summary and Cancel · Add · Download are below the window's edge** (*found in design review* 2026-12-07, fix/open-with-and-drop). Live on Ubuntu, Add Links (its own window) ends at the Save to row; on Windows and the Mac the buttons show. This branch doesn't change the window's size or its one-time grow to fit (`app/src/windows/mod.rs`), so it likely predates it (not yet checked on `main`). Fix: make the grow to fit work under GNOME, or open Add Links at a height that fits, with a live picture.
  Likely cause, found 2026-12-07: Add Links gave its list a guessed height 8 points too tall, so its content ended below the window; the window grew once by that much and the list took the new room, leaving the buttons still below the edge. The list now takes only the room left as measured (5cc3a545); not yet checked live on GNOME, so the box stays open.
  - [ ] Linux
- [ ] **On GNOME without a status-area icon, a second launch doesn't bring back the minimized window** (*found in testing* 2026-12-07, fix/open-with-and-drop). Closing the window minimizes it there (no AppIndicator host); launching the app again hands over to the running copy ("already open with this list"), GNOME sends the window an activated configure, but it stays out of sight. The show path (`desktop_native.rs` `show`, `Minimized(false)`) isn't changed by this branch, so it likely predates it (not yet checked on `main`). Fix: bring the window back with an activation token (xdg-activation) or bring it back from minimized another way GNOME honours, with a live check.
  - [ ] Linux
- [x] **The drop picture test failed on GitHub's Windows runner about half the time** (*found in CI* 2026-12-07, fix/open-with-and-drop). Add Links drawn inside the main window (as in the tests) grew 8 points every frame until it reached the main window's bottom, so the picture depended on how many frames the link check took. Its list now takes only the room left (`app/src/windows/add_links.rs`); `add_links_keeps_its_height_frame_after_frame` failed before the fix (444 to 604 points over 20 frames) and passes now. A failed CI picture test now keeps its new image and difference as an artifact.
  - [x] Mac
  - [x] Linux
  - [x] Windows
- [ ] **A second launch given a relative path hands the running copy a path it can't find** (*found in review* 2026-12-07, fix/open-with-and-drop, low). `drops::file_args` checks the path against the new launch's folder and sends it unchanged; the running copy reads it against its own. Open With, `%F` and a drop on the icon give full paths, so only a path typed in a terminal is hit. Fix: make each path absolute in `file_args`, with a test.
  - [ ] Mac
  - [ ] Linux
  - [ ] Windows
