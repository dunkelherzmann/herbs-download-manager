# Torrents and unpacking archives: what they take in Rust

dunkelherzmann approved both on 2026-12-07 (`enhancements.d/mdm-features.md`). This note sets out what each one needs in the
core (Part I, so the Mac, Linux, Windows and Android all get it at once). It keeps to his product rules: self-contained,
nothing from PATH or Homebrew, no paid service, and media never re-encoded. The spec text is
`design/desktop/mdm-features/spec-proposal.md` §19 and §20. The facts were checked at their sources on 2026-12-07; a
version named here must be checked again before it's built.

## Torrents

**Library: [librqbit](https://github.com/ikatson/rqbit) 9.1.0** (2026-10-29, Apache-2.0). It is the one maintained
BitTorrent library in Rust that can be built into another program. The others are cratetorrent (stopped in 2020: HTTP
trackers only, no DHT or magnet links, Linux only) and mtorrent (0.10, little used).

What it has, from its README and releases:

- Magnet links (BEP 9), DHT (BEP 5), peer exchange (BEP 11), HTTP and UDP trackers (BEP 3, 15), choosing files
  (BEP 53, and by pattern), resuming after a restart (fastresume), speed limits, UPnP port mapping, and SOCKS proxies
  (`socks5h://`, the proxy looks up names). Hybrid v1/v2 torrents (BEP 52) can be added since 9.1.0.
- uTP (BEP 29) is there, but off unless turned on; we leave it off at first.
- It runs on tokio with reqwest, as our core does, so it shares the core's runtime.
- Its maintainer has run it on Android "with no major issues" (issue #518).

What it lacks or needs care:

- **No encrypted connections (MSE).** A pull request is open (#633). Until it lands, peers that accept only encrypted
  connections can't be reached. Most swarms still allow plain ones, so the spec says so instead of waiting.
- **TLS on Android.** With its `rust-tls` feature, HTTPS trackers panic on Android until rustls's platform verifier is
  set up (#722, open). Our core already installs its own rustls provider (`ring`). We pin a librqbit commit with that
  fix, or set the verifier up ourselves before starting a session.
- **Its own HTTP client.** It makes its own reqwest client. Until a client can be handed in (#692, open), its tracker
  requests don't pass through ours. So we give it the system's proxy (§9.2) and secure DNS (§9.3) through its own
  options. Whether peer connections (not only trackers) go through its SOCKS setting must be checked when it's built.
- **The licence is Apache-2.0, not MIT.** That's fine for an MIT app: its notice goes in `THIRD-PARTY-NOTICES.md` with
  the others.
- Its API still changes between versions (a field of `PeerConnectionOptions` changed in 9.1.0), so pin the version.

How it fits the app: a torrent is one download in the list, with its own **Files**, **Peers** and **Trackers** in its
details (the spec's §19). The pieces are checked by their hashes as they arrive, so S8 (checksum files) doesn't apply.
Mirrors don't apply either. A `.torrent` file the browser downloads, or a `magnet:` link, opens New Download for a
torrent instead of being saved as a file.

## Unpacking archives

All the readers below are pure Rust or have pure-Rust choices, so nothing has to be installed beside the app.

| Format | Crate | Version (2026-12-07) | Licence | Notes |
|---|---|---|---|---|
| ZIP, zip64 | [`zip`](https://docs.rs/zip) | 9.9.0 | MIT | AES and ZipCrypto passwords. Pin **9.7.1 or later**: 9.4.1 and older let names escape the folder, and 9.7.0 and older had a symlink race (GHSA-9gvv-6cg2-w8vv, GHSA-h3x5-6x3j-3qm9). Names not in UTF-8 are read as CP437, the ZIP default, or as the system's code page |
| 7z | [`sevenz-rust2`](https://github.com/hasenbanck/sevenz-rust2) | 0.27.0 | Apache-2.0 | LZMA, LZMA2, BZIP2, PPMD, BCJ filters, AES passwords |
| RAR (4 and 5) | [`rars`](https://github.com/bitplane/rars) | 0.13.3 | Apache-2.0 | Pure Rust, with volumes (`.part1.rar`). It's new, so it goes in only once it unpacks a set of real RAR files in our tests. Otherwise RAR is left out at first |
| tar | [`tar`](https://docs.rs/tar) | 0.4.46 | MIT or Apache-2.0 | Pin 0.4.45 or later (a symlink-following chmod, RUSTSEC-2026-0067) |
| .gz, .bz2, .xz, .zst | `flate2` (miniz_oxide), `bzip2` (its pure-Rust backend), `lzma-rs`, `ruzstd` | | MIT or Apache-2.0 | Pure-Rust readers, so no C library is built in |

**Not UnRAR.** The `unrar` crate wraps RARLAB's UnRAR source. Its licence forbids using it to make a RAR-compatible
archiver, and Fedora counts it as non-free. That's a condition no other part of the app carries, so we don't use it.

**Safety, done by us on top of the crates:**

- Every entry's path is checked: no absolute paths, no `..` that leaves the folder, no drive letters, and no Windows
  alternate data streams (`name:stream`). The `zip` crate's `enclosed_name` does part of this. We check every format the
  same way.
- Links inside an archive (symlinks, hard links) aren't made. They are listed in the result as left out.
- Archive bombs: unpacking stops when the unpacked size would pass the free space on the disk, less 1 GB. It also stops
  when it passes 100 times the archive's size and more than 10 GB, or 100,000 entries. Half-unpacked files are removed,
  and the message names the reason.
- A password is asked for at most three times. It's kept only for that archive, while the app runs.

**Split archives.** `name.7z.001`, `.002`…, `name.zip` with `.z01`, `.z02`…, and `name.part1.rar`, `.part2.rar`… are
unpacked once every part is finished in the same folder, from the first part. A 7z set is one stream cut in pieces,
so it's read as its parts joined in order; RAR volumes are read by `rars`. A spanned ZIP isn't: its directory counts
offsets per part, which the `zip` crate doesn't read, so it needs a reader of our own that adds each part's offset.
Until one passes a test with a real spanned ZIP, `.z01` sets are left packed.
