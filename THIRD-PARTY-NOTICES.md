# Third-party code built into Herb's Download Manager

The app is MIT-licensed ([LICENSE](LICENSE)). Two libraries built into it, used only to make an MP3 when MP3 is
chosen (SPECIFICATION.md §15), come under licences of their own:

## LAME (MP3 encoder)

- **What:** LAME 4.0, the MP3 encoder, compiled into the app from the source bundled in the Rust crates
  [mp3lame-sys](https://crates.io/crates/mp3lame-sys) and [mp3lame-encoder](https://crates.io/crates/mp3lame-encoder)
  (by Douman, github.com/DoumanAsh).
- **Licence:** GNU Lesser General Public License (LAME's source carries the LGPL version 2 notice; the crates are
  published under LGPL-3.0). See https://lame.sourceforge.io and https://www.gnu.org/licenses/lgpl-3.0.html.
- **Your rights under it:** you may use, change and share LAME under the LGPL. This app's complete source is public
  (github.com/dunkelherzmann/herbs-download-manager), with the exact versions of both crates in `Cargo.lock`. To use a
  changed LAME, change or replace those crates' source and build the app again (`cargo build`; the README says how
  for each system), and the app links your LAME instead.

## Symphonia (sound decoder)

- **What:** [Symphonia](https://github.com/pdeljanov/Symphonia) 0.6 (symphonia, symphonia-core,
  symphonia-codec-aac, symphonia-format-isomp4 and their parts), pure Rust, decoding AAC sound.
- **Licence:** Mozilla Public License 2.0 (https://mozilla.org/MPL/2.0/). Its source is unchanged and published on
  crates.io and GitHub.
