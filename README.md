<p align="center">
  <img src="app/assets/icon-128.png" width="128" height="128" alt="Herb's Download Manager icon: a frosted-white drive with a gray arrow coming down into it, on a blue rounded square">
</p>

<h1 align="center">Herb's Download Manager</h1>

<p align="center">
  <b>A download manager for macOS, Linux and Windows, and for Android phones.</b><br>
  It fetches one file over many connections at once, from one server or from several mirrors of it,<br>
  pauses and resumes without losing what it has, and saves streamed video and audio without re-encoding.
</p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-b7410e?style=flat-square&logo=rust">
  <img alt="macOS · Linux · Windows · Android" src="https://img.shields.io/badge/macOS%20%C2%B7%20Linux%20%C2%B7%20Windows%20%C2%B7%20Android-1f6feb?style=flat-square">
  <a href="https://github.com/dunkelherzmann/herbs-download-manager/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/dunkelherzmann/herbs-download-manager?style=flat-square&label=release&color=3a3a3a"></a>
  <a href="https://github.com/dunkelherzmann/herbs-download-manager/actions/workflows/build.yml"><img alt="Build" src="https://img.shields.io/github/actions/workflow/status/dunkelherzmann/herbs-download-manager/build.yml?branch=main&style=flat-square&label=build"></a>
  <img alt="MIT licence" src="https://img.shields.io/badge/licence-MIT-3a3a3a?style=flat-square">
</p>

<p align="center">
  <a href="https://github.com/dunkelherzmann/herbs-download-manager/releases/latest"><img alt="Get the latest release" src="https://img.shields.io/badge/Get%20the%20latest%20release-1f6feb?style=for-the-badge&logo=github&logoColor=white" height="40"></a>
  <br>
  <sub>The latest release, 0.1.221, is an earlier build; the version pictured below isn't released yet.</sub>
</p>

<p align="center">
  <a href="#downloads"><b>Download Herb's DM</b></a> ·
  <a href="https://github.com/dunkelherzmann/herbs-download-manager/releases">Releases</a> ·
  <a href="HELP.md">Help</a> ·
  <a href="#herbs-apps">Herb's apps</a>
</p>

<br>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="app/tests/snapshots/main_window/list_mac_dark.png">
    <img src="app/tests/snapshots/main_window/list_mac_light.png" alt="Herb's Download Manager's main window on a Mac: a toolbar of icon buttons, the status filters and file kinds on the left, and a list of downloads with their bars of segments, status, size, speed, time left, connections and mirrors" width="100%">
  </picture>
  <br>
  <sub>The main window on a Mac: each download's bar shows its segments filling in, with its speed, time left, connections and mirrors in use. Linux and Windows look the same.</sub>
</p>

<p align="center">
  <a href="#how-it-works">How it works</a> ·
  <a href="#features">Features</a> ·
  <a href="#keyboard-shortcuts">Shortcuts</a> ·
  <a href="#browser-extension">Browser extension</a> ·
  <a href="#command-line-and-mcp-server">Command line</a> ·
  <a href="#on-android">Android</a> ·
  <a href="#downloads">Downloads</a> ·
  <a href="#build-from-source">Build</a> ·
  <a href="#status">Status</a>
</p>

<br>

<table>
  <tr>
    <td width="25%" valign="top">
      <h3>⚡&nbsp;&nbsp;32 connections</h3>
      Up to 32 connections fetch one file at once. A free connection takes over half of the largest piece still to fetch.
    </td>
    <td width="25%" valign="top">
      <h3>🌐&nbsp;&nbsp;Mirrors</h3>
      Give other servers that hold the same file, before, during or after a download, and the connections spread over all of them.
    </td>
    <td width="25%" valign="top">
      <h3>🎬&nbsp;&nbsp;Streams</h3>
      HLS and DASH video and audio, joined into one MP4 in the quality and audio track you choose, never re-encoded.
    </td>
    <td width="25%" valign="top">
      <h3>🧩&nbsp;&nbsp;Extension</h3>
      The extension hands your browser's downloads to the app, with their cookies, and lists the media a page plays.
    </td>
  </tr>
</table>

<br>

## How it works

1. **Add:** paste a link, drop links or a page on the window, add a batch, or let the browser extension hand a
   download over.
2. **Split:** the app asks the server for the file's size and whether it sends parts, then opens more connections,
   each fetching its own range, from the main link and every mirror.
3. **Share out:** each new or freed connection takes the second half of the largest range left. A connection that
   stalls for 20 seconds is closed and its range goes back to the others.
4. **Done:** every byte is written in place, and the file gets its final name once it is complete (and its checksum
   matches, if you gave one). The queue starts the next waiting download.

## Features

- **Pause and resume** across quits, crashes, restarts and power cuts. A link that expired carries on from where it
  stopped once you add a working mirror.
- **A queue and a scheduler:** waiting downloads start oldest first, a few at a time, by hand or at set times and days.
- **Find the files on a web page:** paste or drop a page's address and pick from what it holds.
- **Site logins** for servers that ask for a user name and password, kept by the app.
- **A simple window**, light or dark to match your system: a toolbar, status filters with file kinds, and the
  download list, with every menu under one ☰ button. **Keep on Top** (📌) keeps it above other windows.
- **Delete goes to the Trash,** so a deleted download's files can come back.
- **A command line and an MCP server**, `hdm`, so scripts and AI assistants can list, add, pause, resume and remove
  downloads while the app runs.
- **English and Spanish** in the Android app, and a language file anyone can translate and import.

How each part works is in [SPECIFICATION.md](SPECIFICATION.md); the guide is [HELP.md](HELP.md).

## Keyboard shortcuts

⌘ on a Mac, Ctrl on Linux and Windows (⇧⌘N is Ctrl+Shift+N). The ☰ menu shows each one beside its command.

| Keys | Does |
|---|---|
| ⌘N, ⇧⌘N | New Download, Batch Download |
| ⇧⌘V (⌘V in the main window) | Add the links you copied |
| ⇧⌘O, ⇧⌘E | Import Links, Export Links |
| ⌘R, ⌘. | Resume, Pause the selected downloads |
| ⇧⌘R, ⌥⌘. | Start Queue, Stop All |
| ⌥⌘M | Add a mirror to the selected download |
| ⌘O, ⌘I | Show the download's window, Properties |
| ⌘⌫ (Delete on Linux and Windows) | Delete the selected downloads |
| ⌘F | Search the list |
| ⌃⌘S | Show or hide the sidebar |
| ⌃⌘T | Keep on Top (Ctrl+Alt+T on Windows, Ctrl+Super+T on Linux) |
| ⌘, | Settings |
| ⌘? (F1 on Linux and Windows) | Help |
| ⌘W, ⌘Q | Close the window (downloads go on), Quit |

## Browser extension

The extension in `extension/` hands Chrome's, Edge's, Brave's, Vivaldi's and Firefox's downloads to the app, with the
browser's cookies for them; the browser keeps any download the app doesn't take (it isn't running, or the link doesn't
work for it). Right-click a link for **Download Now** or **Add to Queue**; the toolbar button turns it off and on.

The app registers itself with the browsers each time it opens, so open it once first. Then:

- **Edge:** nothing to do. Edge installs the extension from Microsoft Edge Add-ons at its next start and asks to
  turn it on.
- **Chrome, Brave, Vivaldi:** open Settings ▸ Browser extension ▸ **Show Extension Folder** in the app, then in the
  browser Extensions ▸ turn on Developer mode ▸ **Load Unpacked**, and choose that folder.
- **Firefox:** `about:debugging` ▸ This Firefox ▸ **Load Temporary Add-on**, and choose `manifest.json` in that
  folder (until Mozilla signs the extension, Firefox forgets it when it quits).

## Command line and MCP server

Each desktop app carries `hdm` (SPECIFICATION.md Part II §12). While the app is open:

```sh
hdm add https://example.com/big.iso --folder ~/Downloads/isos
hdm list
hdm pause 3
hdm note 3 for the old laptop
```

Where it is: `/Applications/Herb's Download Manager.app/Contents/MacOS/hdm` on a Mac, `hdm.exe` beside the app on
Windows, and `flatpak run --command=hdm org.herbsdownloadmanager.app` on Linux.

For an AI assistant, `hdm mcp` is an MCP server on standard input and output. In Claude Code, for example:

```sh
claude mcp add herbs-download-manager -- \
  "/Applications/Herb's Download Manager.app/Contents/MacOS/hdm" mcp
```

## On Android

<table align="right"><tr><td><img src="design/android/list-thumbnails.png" alt="Herb's Download Manager on an Android phone: the Downloads list with filter chips, file thumbnails and Search downloads above a bottom row with Browse and a round + button" width="220"></td></tr></table>

The Android app shares the desktop app's Rust core: the same engine, mirrors, queue, streams and browser extension.
Its screens follow the best phone download managers and browsers, not the desktop window.

- **Downloads** is the home screen: filter chips with their counts, one row per download with its thumbnail and a
  slim bar of segments, and Search downloads at the foot.
- **A browser of its own** (Mozilla's GeckoView, with uBlock Origin), with tabs, incognito tabs, History, Favorites,
  Reader View, Translate and Find in Page. The extension runs inside it, and **Found on this page** lists each
  page's files and streams.
- **Downloads go on in the background,** with a progress notification; **Only on Wi-Fi** keeps them waiting on
  mobile data.
- **Its own Trash,** with Restore, Delete Forever and Empty Trash.

It isn't published yet: build it from this repository (below).

<br clear="right">

## Downloads

Prebuilt desktop files are on the [Releases](https://github.com/dunkelherzmann/herbs-download-manager/releases/latest)
page, with `SHA256SUMS.txt` to check them. They aren't signed or notarized; how to open each is below.

### macOS

`Herbs-Download-Manager-<version>-macOS.zip`, for macOS 15 or later on Apple silicon. Open it and move **Herb's
Download Manager** to Applications. Apple hasn't notarized it, so the first time macOS refuses to open it: go to
System Settings ▸ Privacy & Security and click **Open Anyway**, or run once in Terminal:

```sh
sudo xattr -cr "/Applications/Herb's Download Manager.app"
```

### Linux

`Herbs-Download-Manager-<version>-Linux.flatpak`, for x86_64. Install and open it with:

```sh
flatpak install --user Herbs-Download-Manager-<version>-Linux.flatpak
flatpak run org.herbsdownloadmanager.app
```

This installs the GNOME runtime from Flathub if you don't already have it.

### Windows

The Windows files aren't code-signed, so the simplest way to install is the install script. Open PowerShell as
administrator (right-click Start ▸ **Terminal (Admin)**) and paste:

```powershell
irm https://github.com/dunkelherzmann/herbs-download-manager/releases/latest/download/install-windows.ps1 | iex
```

It downloads the latest installer, checks it against the release's `SHA256SUMS.txt` and installs the app for all users
in Program Files, then opens it. Windows SmartScreen doesn't step in, because it only checks files a browser marked as
downloaded from the internet, and the script removes that mark. It changes no security setting. Run it again to
update. If you'd rather run a saved copy, download `install-windows.ps1` from the Releases page and run
`powershell -ExecutionPolicy Bypass -File install-windows.ps1` as administrator (`-Installer PATH` installs a Setup.exe
you already have, once it matches its release's checksum).

- **Administrator rights are needed.** If you start it without them, Windows asks (the UAC prompt).
- **Smart App Control** (Windows 11) blocks every unsigned program. If it's On, the script stops and says so. It
  doesn't turn it off for you.

| File | For |
|---|---|
| `Herbs-Download-Manager-<version>-Windows-Setup.exe` | Installs for your account only, no administrator password. SmartScreen stops it the first time with "Windows protected your PC": click **More info**, then **Run anyway**. |
| `Herbs-Download-Manager-<version>-Windows.zip` | Runs without installing. Keep `HerbsDownloadManager.exe` and `hdm.exe` in the same folder. |

Either installer's copy is removed in Settings ▸ Apps.

## Build from source

Every version builds from this repository with Rust (rustup).

**macOS** (Apple silicon, the Xcode Command Line Tools):

```sh
# build dist/Herb's Download Manager.app and copy it to /Applications
app/scripts/build-mac.sh --install
# Rust tests, then the app's self-check and feature tests
scripts/test.sh
# local test server: a 64 MiB file and two mirrors
cargo run -p hd-mock
```

**Linux** (a Flatpak; needs `org.flatpak.Builder`, the GNOME 49 SDK and its Rust extension:
`flatpak install --user flathub org.flatpak.Builder org.gnome.Sdk//49 org.freedesktop.Sdk.Extension.rust-stable//25.08`):

```sh
sh app/scripts/build-linux.sh --install   # then: flatpak run org.herbsdownloadmanager.app
```

**Windows** (the Visual Studio Build Tools and Inno Setup 6: `winget install JRSoftware.InnoSetup`): puts the app and
`hdm.exe` in `dist\`, with the portable zip and the installer.

```powershell
powershell -ExecutionPolicy Bypass -File app\scripts\package-windows.ps1
```

**Android** (on a Mac: JDK 21, the Android SDK with platform 36 and NDK 28.2, `cargo-ndk` and the Rust target
`aarch64-linux-android`; `android/scripts/env.sh` sets them up for each command). Gradle builds the core first:

```sh
cd android/app && ./gradlew assembleDebug
```

## Status

> [!IMPORTANT]
> - **Works today:** the desktop app on macOS, Linux and Windows, with many connections, mirrors, resume, the queue
>   and scheduler, streams, page scans, the browser extension and `hdm`; the Android app on the emulator.
> - **Partly there:** Keep on Top on Linux needs GNOME; the language files cover the Android app, and the desktop
>   app's texts join them next; the newest desktop builds (0.2) aren't on the Releases page yet.
> - **Not yet:** the Android app's first release, Safari, and the Firefox extension signed by Mozilla.

Herb's Download Manager is a testing app, shared publicly so others can benefit from it. It is provided as is: no
support is promised or given. What has been reported and what's done is tracked in the open: [bugs.md](bugs.md) and
[enhancements.md](enhancements.md).

## Privacy

The app connects only to the addresses you give it: the files, pages and links you add, paste or drop (and links you
copy while Monitor the clipboard is on), their mirrors, and the sites you sign in to through it. It has no update
check, no analytics, no crash reports and no account. When it opens, it tells Microsoft Edge where to find its
extension on Edge Add-ons, and Edge downloads it from Microsoft. The browser extension's own privacy policy is
[PRIVACY.md](PRIVACY.md).

---

## Herb's apps

Apps by dunkelherzmann, each for macOS, Linux and Windows unless it says otherwise.

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | App | What it's for | Status |
|:-:|---|---|---|
| <img src="app/assets/icon-128.png" alt="" width="40" height="40"> | **Herb's Download Manager** | Downloads over many connections and mirrors, with an Android app | [Available](https://github.com/dunkelherzmann/herbs-download-manager/releases/latest) |
| <img src="https://raw.githubusercontent.com/dunkelherzmann/herbs-terminal/main/app/assets/icon-256.png" alt="" width="40" height="40"> | **[Herb's Terminal](https://github.com/dunkelherzmann/herbs-terminal)** | A terminal for administrators: every tab pairs a shell with a file explorer that follows it over SSH | [Available](https://github.com/dunkelherzmann/herbs-terminal/releases/latest) |
| <img src="https://raw.githubusercontent.com/dunkelherzmann/ptz-control/main/linux/res/icons/128.png" alt="" width="40" height="40"> | **[PTZ Control](https://github.com/dunkelherzmann/ptz-control)** | Reads and sets pan, tilt and zoom on ONVIF and Axis cameras | [Available](https://github.com/dunkelherzmann/ptz-control/releases/latest) |
| <img src="https://raw.githubusercontent.com/dunkelherzmann/herbs-contacts-optimizer/main/app/assets/icon-256.png" alt="" width="40" height="40"> | **[Herb's Contacts Optimizer](https://github.com/dunkelherzmann/herbs-contacts-optimizer)** | Cleans up address books: duplicates, merges, repairs and country codes | [Available](https://github.com/dunkelherzmann/herbs-contacts-optimizer/releases/latest) |
| <img src="https://raw.githubusercontent.com/dunkelherzmann/gallery-syncer/main/app/assets/icon-256.png" alt="" width="40" height="40"> | **[Gallery Syncer](https://github.com/dunkelherzmann/gallery-syncer)** | Moves photos and videos, with their metadata, between a folder, Immich, iCloud Photos, Google Photos and Google Drive | [Available](https://github.com/dunkelherzmann/gallery-syncer/releases/latest) |
| <img src="https://raw.githubusercontent.com/dunkelherzmann/master-control/main/app/assets/icon.png" alt="" width="40" height="40"> | **[Master Control](https://github.com/dunkelherzmann/master-control)** | Lets AI coding agents see and drive a computer, and watch what an app does | [Available](https://github.com/dunkelherzmann/master-control/releases/latest) |
| <img src="https://raw.githubusercontent.com/dunkelherzmann/remixer/main/icon/preview/icon-192.png" alt="" width="40" height="40"> | **[Herb's Remixer](https://github.com/dunkelherzmann/remixer)** | Splits, identifies and tags music (Android) | In early work |

## Credits

The core is built with [Tokio](https://tokio.rs), [reqwest](https://github.com/seanmonstar/reqwest) and
[rustls](https://github.com/rustls/rustls); the desktop window with [egui](https://github.com/emilk/egui), the
Android app with Jetpack Compose and [UniFFI](https://github.com/mozilla/uniffi-rs), and its browser with Mozilla's
[GeckoView](https://mozilla.github.io/geckoview/) and [uBlock Origin](https://github.com/gorhill/uBlock). To make
MP3s it carries Fraunhofer FDK AAC (its own licence), LAME (LGPL) and Symphonia (MPL-2.0); the Linux and Windows apps
carry the Inter font (SIL OFL 1.1). Each one's licence is in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

MIT licence: use it, change it, share it. See [LICENSE](LICENSE). By dunkelherzmann
(github.com/dunkelherzmann).

<p align="center">
  <img src="app/assets/icon-128.png" alt="" width="28"><br>
  <sub>Herb's Download Manager, one of Herb's apps.</sub>
</p>
