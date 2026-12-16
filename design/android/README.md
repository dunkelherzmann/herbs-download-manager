# Android mockups

The current mockups are in **`phone/`**: every screen of the Android app, light and dark, redrawn on 2026-12-06 from
the best-rated phone apps (two homes, Downloads and a web page, and every other screen pushed over them) and kept up
to date since. `phone/README.md` has the survey behind them, the elements the orange numbers point to and the
decisions; `phone/layout.md` the grammar and sizes; `sh design/android/phone/render.sh` draws the SVGs from
`phone/mockups.py` and renders the PNGs (not in git).

| File or folder | What it is |
|---|---|
| `phone/` | The mockups the app is built to |
| `layout.md` | The Android-only part of the spec in detail: each screen's parts, the ☰ menu, the ways back, the words that differ from the desktop. Its pictures are `phone/`'s |
| `references.md` | Where each idea comes from: the bracketed numbers in `layout.md` are its rows (the pictures draw them as `phone/README.md`'s elements) |
| `firefox-features.md` | Firefox for Android's browser features, and which ones the app takes |
| `gd3-features/`, `mdm-features/` | Rough mockups of later features, drawn with `phone/mockups.py` |
| `list-thumbnails.png` (`-dark`) | ShotsTest's picture of the Downloads list with thumbnails (`SHOTS_TEST=thumbnailsAndRowMenuPictures sh android/scripts/shots.sh`, scaled to 540 px wide) |
| `readme-downloads.png` (`-dark`) | ShotsTest's picture of a real day's list, every state with believable names and sizes from hd-mock's `/readme/` (`HDM_DEVICE=emulator SHOTS_TEST=readmePictures sh android/scripts/shots.sh`, scaled to 540 px wide), shown in the repository's README |

Inspiration pictures stay in `inspiration/`, which git ignores. Nothing was copied from another app: no icons, text,
colours or control shapes.
