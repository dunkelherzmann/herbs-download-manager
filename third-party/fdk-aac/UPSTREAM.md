# Fraunhofer FDK AAC, Rust version

Everything in this folder except this file is the `rust/` folder of https://github.com/mstorsjo/fdk-aac (the
upstream of Android's `external/aac`) at commit `ec82feb39662ac77e24ee9b324d5962e91bc79c5` (2026-11-13), copied
unchanged: `Cargo.toml`, `build.rs`, `src/`, `NOTICE`, `README.md` and `rustfmt.toml` (its `ffi/`, `framework/`,
`bitstreams/`, `.cargo/` and `Android.bp` are left out). It is the Fraunhofer FDK AAC Codec Library's decoder, rewritten in Rust
by Fraunhofer, under the licence in `NOTICE`.

Herb's Download Manager uses it in `core/src/media/mp3.rs` to decode AAC (AAC-LC, HE-AAC v1 and v2) before LAME
encodes an MP3. The root `Cargo.toml` keeps it out of the workspace, so its own tests and lints don't run with ours.

To update it, copy the same files from a newer commit over these, change the commit above, and run the MP3 tests
(`cargo test -p hd-core mp3`).
