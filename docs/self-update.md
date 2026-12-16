# Updating itself from GitHub Releases

dunkelherzmann approved the app updating itself on 2026-12-07 and asked: "See if GitHub can be the source to update from, so
we don't rely on an outside cloud service." This is that evaluation. Sources were opened on 2026-12-07; marks say
what each point rests on: **[doc]** GitHub's, Flatpak's or Inno Setup's own documentation, **[ours]** checked on this
repository or its releases, **[inferred]** reasoned from the others and still to be proven by the build piece.

## Where releases stand

Every published release so far (latest v0.1.221, 2026-11-26) holds the older Swift, GTK and Win32 apps; no release has
been made from the egui app (`VERSION` 0.2) yet [ours: `git ls-tree v0.1.221` has no `app/`]. The checksum evidence
below comes from that pipeline, which `scripts/release.sh` still drives unchanged. The updater needs the first 0.2.N
release in place before it can be tried, and treats any `v0.1.*` tag as older than itself.

## Answer

Yes. GitHub Releases can be the only source for the Mac and Windows copies and for the portable Linux binary: one
free API request finds the newest release, GitHub itself publishes each file's SHA-256, and each of those copies can
replace itself (the Linux binary's archive, `build-linux.sh --portable`, is published with each release [ours]). The Flatpak can't install a file over itself from inside its sandbox, so it downloads the checked
bundle and leaves the install to the user (or, later, a Flatpak repository on GitHub Pages; see the last section).
Nothing costs money and nothing but GitHub is contacted.

## What GitHub gives

- **The newest release.** `GET https://api.github.com/repos/dunkelherzmann/herbs-download-manager/releases/latest`
  returns "the most recent non-prerelease, non-draft release" with its tag, notes and files [doc:
  docs.github.com/en/rest/releases/releases#get-the-latest-release]. The version is the tag (`v0.2.40`).
- **A checksum GitHub computes itself.** Since 2025-06-03 every release file carries a `digest`, a SHA-256 "generated
  at upload time" by GitHub [doc: github.blog/changelog/2025-06-03-releases-now-expose-digests-for-release-assets].
  Our releases have it: v0.1.221's seven files each show `sha256:…` through `gh release view --json assets` [ours].
  The schema allows `null` (files uploaded before June 2025) [doc: docs.github.com/en/rest/releases/assets], so a
  file without one isn't installed.
- **Our own SHA256SUMS.txt**, which `scripts/release.sh` publishes with every release, one
  line per file (`release.sh` writes it from the same list it uploads) [ours]. The app checks the file against both: GitHub's digest and our line must agree, and the downloaded bytes
  must match them.
- **Limits.** Without a sign-in the API allows 60 requests an hour from one address [doc:
  docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api], and a conditional request answered `304
  Not Modified` doesn't count [doc: …/best-practices-for-using-the-rest-api]. One check a day with `If-None-Match`
  is nothing next to that, even behind a shared address. Files may be up to 2 GiB, and there is "no limit on the
  total size of a release, nor bandwidth usage" [doc: …/about-releases]; ours are tens of MB.
- **The download** follows the file's `browser_download_url` to GitHub's file servers; the address it redirects to
  isn't kept, since how long it lives isn't documented [doc: …/releases/assets#get-a-release-asset].

What the checksum proves: the file is the one uploaded to the release, whole and unchanged on the way (a cut-off
download, a proxy that alters it). What it doesn't: that the uploader was us. Anyone who could upload to the release
could also make a matching digest. Two free steps narrow that:

1. **Immutable releases** (GA 2025-10-28): once published, a release's tag and files can't be changed or swapped
   [doc: github.blog/changelog/2025-10-28-immutable-releases-are-now-generally-available]. The repository has it
   off (`gh api repos/…/immutable-releases` → `enabled: false`) [ours]. Turning it on is a repository setting, so it
   waits for dunkelherzmann's yes; `scripts/release.sh` would then have to upload every file before publishing, as the
   Windows files arriving later from the runner can't be added to a published release.
2. **A signature** (minisign, the key kept on the Mac only) proves the files came from us; `self_update`'s own docs
   call a digest check "not a substitute" for one [doc: docs.rs/self_update]. Left out of the first version, and
   added on 2026-12-12 (dunkelherzmann: "if 7 needs no signpath and doesnt cost money but helps then add it to the board", <!-- humanize: ok -->
   on the LibreGet study's item 7): see "The signature" below.

## The signature

Every file of a release is published with a signature beside it, `<file>.minisig`, and so is `SHA256SUMS.txt`. The
app takes an update only when its file's signature was made by a key the app carries. The checksums still say the
file is whole; the signature says it is ours. Someone who could upload to a release, or change what GitHub serves,
can make every SHA-256 match but can't make the signature.

- **Made with** [minisign](https://jedisct1.github.io/minisign/) (free, no service, no account), Ed25519 keys, the
  kind every minisign version reads. `scripts/release.sh` signs on the Mac through `scripts/release-sign.sh`, after
  every file is built and collected, the Windows files from GitHub's runner among them. It reads each signature back
  with the app's public key before anything is published, and checks the key before anything is built
  (`tests/release/release-sign.test.mjs`).
- **The secret keys** are on dunkelherzmann's Mac only, in `~/.config/herbs-download-manager/` beside the Android release
  key, readable by him alone (mode 600): `update-signing-1.key` signs the releases, `update-signing-2.key` is the
  spare. They are never in git, on GitHub (no workflow signs), in a log or in a message, and nothing prints them.
  They have no password, as nobody is there to type one when a release is made. Their backup is dunkelherzmann's, with the
  Android key's: without it, a lost Mac loses both. The spare is worth most kept apart from the Mac (a USB stick, a
  password manager), where whatever takes key 1 doesn't take it too.
- **The public keys** are built into the app: `app/src/update/keys/hdm-update-1.pub` and `hdm-update-2.pub`
  (`app/src/update/signature.rs`). They are meant to be public.
- **What the app checks** (`minisign-verify`, MIT, pure Rust, built in; no program is run):
  1. the release has `<file>.minisig` for this copy's file; if not, nothing is downloaded ("The release has no
     signature for …");
  2. it is a signature by one of the app's keys and its signed words name exactly that file (`file:<name>`), so a
     signature we made for another file, an older version's or another system's, can't stand in; if not, nothing is
     downloaded ("The signature on … isn't from a key this copy knows");
  3. after the download and the SHA-256 check, the file's bytes are the ones signed; if not, the file is thrown away
     ("The downloaded file isn't the one Herb's DM's key signed").
  Nothing replaces this copy until all three pass (`app/tests/update.rs`: good, missing, another key's, another
  file's, changed words, a swapped file whose SHA-256 values match, text that is no signature).
- **What it doesn't stop:** someone who controls what GitHub serves could offer a real, signed release that is
  newer than this copy but not the newest, and so hold a copy back. They can't offer an older one than the copy has,
  nor anything we didn't sign.
- **By hand:** `minisign -Vm <file> -p hdm-update-1.pub`, with the key file from this repository.

### Releases without a signature

Releases up to v0.2.1488 were published before this and carry none. A copy that checks signatures is newer than all
of them, so it never meets one as an update: an older release counts as up to date. Copies installed from those
releases don't check signatures and update to a signed release as before. There is no way around the check: a newer
release without a signature for this copy's file is refused, however right its SHA-256 values are, since accepting
one would let anyone who can strip a file's signature skip the check. That happens only to a release made by hand:
`scripts/release.sh --publish` is the one thing that publishes, and no GitHub workflow can add a file to a release
(`release-windows.yml` builds the Windows files and leaves them for `release.sh`;
`tests/release/release-publish-signed.test.mjs` holds both). The fix is to sign its files on the Mac
(`scripts/release-sign.sh app/src/update/keys <folder> <files>`) and upload the `.minisig` files.

### Changing the key

A copy always goes straight to the newest release, so that release must be signed with a key the old copy already
carries. The app takes a list of keys for this.

- **Key 1 is leaked or lost.** Sign the next release with key 2 (`HDM_UPDATE_KEY=…/update-signing-2.key
  scripts/release.sh`); every copy since the first signed release takes it. In that same release remove
  `hdm-update-1.pub` and add a new spare (`minisign -G -E -W -p app/src/update/keys/hdm-update-3.pub -s
  ~/.config/herbs-download-manager/update-signing-3.key`). A leaked key alone doesn't reach anyone: the attacker
  would also have to put a file into our GitHub release. Copies that haven't updated yet still trust key 1 until
  they do.
- **A planned change.** Add the new public key in a release signed with the old one, and keep signing with the old
  one for as long as copies from before that release should update by themselves.
- **Both keys lost.** No signed update can be made. A release with new keys is refused by every installed copy ("The
  signature on … isn't from a key this copy knows", with **Show Release Page**), and each has to be installed by
  hand once. This is what the backup is for.
- A key leaves the list only in a release signed with a key that stays in it.

## How each kind of install replaces itself

| Install | Release file | How it updates | Rests on |
|---|---|---|---|
| Mac `.app` (in `/Applications` or anywhere the user can write) | `…-macOS.zip` | Unpacks next to the app, checks the new bundle (`codesign --verify --strict`, same bundle id), swaps it in, puts the old one in the Trash, opens the new one and quits | below |
| Windows, installed by the installer | `…-Windows-Setup.exe` | Runs it with `/VERYSILENT /SUPPRESSMSGBOXES /CLOSEAPPLICATIONS /RESTARTAPPLICATIONS`; the app quits for it and comes back | [doc: jrsoftware.org/ishelp/topic_setupcmdline.htm] |
| Windows, installed for all users (`install-windows.ps1`) | `…-Windows-Setup.exe` | The same with `/ALLUSERS`, which asks Windows for administrator rights (the UAC prompt) | [inferred] |
| Windows copy the installer didn't install | `…-Windows-Setup.exe` | Can't install itself: downloads and checks the installer, saves it to Downloads and says to open it | [ours] |
| Linux portable binary | `…-Linux-x86_64.tar.gz` | Moves the running programs aside, puts the new ones (with `hdm` and `hdm-pages`) in their place with an atomic rename, opens the app and quits; the old ones are deleted at the next start | [doc: docs.rs/self-replace] |
| Linux Flatpak | `…-Linux.flatpak` | Can't install itself: downloads and checks the bundle, saves it to Downloads and says to open it (GNOME Software installs it over the old one) | below |

**Mac.** Our app is ad-hoc signed and not notarized (`codesign --sign -` in `macos/scripts/build-mac.sh`) [ours].
Gatekeeper's first-run check and App Translocation both key on the `com.apple.quarantine` mark [doc:
eclecticlight.co/2020/10/29/quarantine-and-the-quarantine-flag, eclecticlight.co/2024/05/14/lost-in-translocation].
A zip fetched without a browser gets no such mark: v0.1.221's Mac zip fetched with `curl` and unpacked with `ditto`
has no quarantine attribute, `codesign` shows `Signature=adhoc`, and `spctl --assess` says "rejected", which only
matters for a quarantined launch [ours, 2026-12-07]. So a copy the app downloads itself should open without a prompt
[inferred: seen with curl, not the app's own client; to prove with a launch test in the build piece]. Two cases can't swap: an app running translocated (opened from
the browser's download without being moved; its path is read-only and random) and an app in a folder the user can't
write. Both download and check the zip, then say what to do: "Move Herb's DM to Applications, then update" or
"Show in Finder". Sparkle, the usual Mac updater, needs our own feed and EdDSA keys and warns against ad-hoc signing
[doc: sparkle-project.org/documentation], so it isn't used.

**Windows.** The installer installs for the user without administrator rights (`PrivilegesRequired=lowest`) and
already has `CloseApplications=yes` and `RestartApplications=yes` (`windows/installer/
HerbsDownloadManager.iss`) [ours], so a per-user update needs no prompt. The app tells which kind it is from its own
path and the installer's uninstall entry. Files aren't code-signed, so SmartScreen may warn on a downloaded installer
run by hand; run by the app, without the "from the internet" mark, it shouldn't [inferred: to prove on Windows].

**Flatpak.** `flatpak install` accepts a bundle file, and a bundle only knows where its updates come from when it was
built with `--repo-url` [doc: docs.flatpak.org/en/latest/flatpak-command-reference.html]; ours isn't
(`flatpak build-bundle` in `linux/scripts/build-linux.sh`) [ours]. The update portal installs updates from a remote
[doc: flatpak's org.freedesktop.portal.Flatpak.xml], and a GitHub release file isn't one. Installing from inside
the sandbox would need `flatpak-spawn --host` and the `org.freedesktop.Flatpak` permission, a way out of the sandbox
[inferred], so it isn't proposed.

## What other updaters do

- `self_update` (Rust): a GitHub backend; checks SHA-256 against GitHub's digest or a `SHA256SUMS` file; never asks
  for administrator rights [doc: docs.rs/self_update]. Its GitHub and checksum parts fit; the swap and relaunch
  per install kind above are ours.
- `self-replace` (Rust): the move-aside swap of a running binary on Windows and Unix [doc: docs.rs/self-replace].
- axoupdater (cargo-dist) and Velopack read GitHub Releases too, but tie in their own installers and receipts, and
  Velopack requires notarization on the Mac [doc: github.com/axodotdev/axoupdater, docs.velopack.io].

## Recommendation

1. **GitHub Releases as the only source**, through the API, once a day and on **Check Now**, with `If-None-Match`.
   No other server.
2. **Check every file against GitHub's digest and our SHA256SUMS.txt**; any mismatch, a missing digest or a missing
   line throws the file away and leaves this copy as it is. Since 2026-12-12 its minisign signature too ("The
   signature").
3. **Turn on immutable releases** for the repository (dunkelherzmann's yes needed: a repository setting), and make
   `release.sh` publish only once every file is uploaded.
4. **Publish the Linux binary's archive** with each release (done: `release.sh` and SHA256SUMS), and **replace in place**
   on the Mac, Windows (both installs) and the portable Linux binary; **download and hand over**
   for the Flatpak, a Windows copy the installer didn't install, and a Mac copy that is translocated or can't be written.
5. **Later, if wanted:** a Flatpak repository on GitHub Pages (free, still GitHub only), built by `build-linux.sh`
   with `--repo-url`, would let the portal and GNOME Software update the Flatpak like any other app. It adds a
   publishing step and a signing key (GPG for the repo), so it's a separate decision.
6. Proved in the build piece, after the first 0.2.N release: a swapped Mac copy opens without a Gatekeeper prompt; Windows runs the downloaded
   installer without SmartScreen; a cut-off and an altered download are
   both refused.

## What's sent

One HTTPS request to `api.github.com` a day (the address, and a User-Agent naming the app and its version), and the
file's download, with its signature and `SHA256SUMS.txt`, when the user chooses Update. Nothing about downloads, settings or the computer. Off with **Check for
updates** in Settings.
