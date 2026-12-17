A download manager for macOS, Linux and Windows, and for Android phones. It downloads a file over many connections at once, from one server or from several mirrors, and pauses and resumes without losing what it has. It also has a queue and a scheduler. It joins HLS and DASH streams into one MP4 without re-encoding them, finds the files on a web page, and has a browser extension and a command line and MCP server (`hdm`).

This is a testing app in early development (0.x), shared as is: no support is promised or given. What's reported and what's done is tracked in [bugs.md](https://github.com/dunkelherzmann/herbs-download-manager/blob/main/bugs.md) and [enhancements.md](https://github.com/dunkelherzmann/herbs-download-manager/blob/main/enhancements.md).

## What's new since 0.2.1488

- **New app IDs.** The app is `com.dnklhrzmnn.HerbsDownloadManager` on macOS and
  `com.dnklhrzmnn.herbsdownloadmanager` on Android. Android installs this APK next to an earlier one instead of over
  it: keep the earlier copy until you no longer need its queue or settings. Earlier releases were retired
  ([docs/releases-retired.md](https://github.com/dunkelherzmann/herbs-download-manager/blob/main/docs/releases-retired.md)).
- **Signed files.** Every file here has a minisign signature, and the app checks it before it updates itself.
- Everything else done since 0.2.1488 is in
  [enhancements.md](https://github.com/dunkelherzmann/herbs-download-manager/blob/main/enhancements.md) and
  [bugs.md](https://github.com/dunkelherzmann/herbs-download-manager/blob/main/bugs.md).

## Install

**macOS** (15 or later, Apple silicon): download `Herbs-Download-Manager-VERSION-macOS.zip`, open it, and move **Herb's Download Manager** to Applications. It isn't notarized by Apple, so the first time, right-click it and choose **Open**, then **Open** again. If macOS still refuses, go to System Settings ▸ Privacy & Security and click **Open Anyway**.

**Linux** (Flatpak, x86_64): download `Herbs-Download-Manager-VERSION-Linux.flatpak`, then run:

```sh
flatpak install --user Herbs-Download-Manager-VERSION-Linux.flatpak
flatpak run org.herbsdownloadmanager.app
```

This installs the GNOME runtime from Flathub if you don't already have it.

To use it without installing, download `Herbs-Download-Manager-VERSION-Linux-x86_64.tar.gz` instead (any x86_64 Linux with glibc 2.39 or later, such as Ubuntu 24.04, Fedora 40 or Debian 13), then run:

```sh
tar -xzf Herbs-Download-Manager-VERSION-Linux-x86_64.tar.gz
herbs-download-manager-VERSION/herbs-download-manager
```

Keep `herbs-download-manager`, `hdm` and `hdm-pages` in the same folder: `hdm` is what the browser extension talks to, and `hdm-pages` opens YouTube links and pages' players out of sight (it needs WebKitGTK 6.0).

**Windows** (10 or 11, 64-bit): the files aren't code-signed, so the simplest way is the install script. Open PowerShell as administrator (right-click Start ▸ **Terminal (Admin)**) and paste:

```powershell
irm https://github.com/dunkelherzmann/herbs-download-manager/releases/latest/download/install-windows.ps1 | iex
```

It downloads the installer, checks it against `SHA256SUMS.txt`, installs the app for all users and opens it, with no SmartScreen warning (SmartScreen only checks files a browser marked as downloaded, and the script removes the mark; no security setting is changed). It needs administrator rights and asks for them if you didn't start it that way. If Windows 11's Smart App Control is On, it blocks every unsigned program: the script stops and tells you. `install-windows.ps1` is also attached here, to run as `powershell -ExecutionPolicy Bypass -File install-windows.ps1`.

Or download `Herbs-Download-Manager-VERSION-Windows-Setup.exe` and open it: it installs the app for your account only (no administrator password), after SmartScreen's "Windows protected your PC" (click **More info**, then **Run anyway**). Settings ▸ Apps removes it.

**Android** (8 or later, arm64 phones): download `Herbs-Download-Manager-VERSION-Android.apk` on the phone and open it. It isn't on Google Play, so Android asks first to let your browser or Files app install unknown apps: tap **Settings**, turn on **Allow from this source**, go back and tap **Install**.

Android installs `com.dnklhrzmnn.herbsdownloadmanager` separately from builds with the previous app ID.
Keep your earlier installation if you need its queue or settings. Later updates with the same ID and signing
key keep your data.

## Browser extension (EXTENSION)

The extension hands your browser's downloads to the app and lists the media a page plays. It is built into the app: open Settings ▸ Browser extension ▸ **Show Extension Folder**. It is also attached here as `Herbs-DM-extension-EXTENSION.zip`.

- **Edge:** nothing to do. After you open the app once, Edge installs the extension from [Microsoft Edge Add-ons](https://microsoftedge.microsoft.com/addons/detail/claljmehooppmcegokpkiffgknfdknao) at its next start and asks to turn it on.
- **Chrome, Brave, Vivaldi:** open Extensions, turn on Developer mode, click **Load Unpacked**, and choose the folder.
- **Firefox:** open `about:debugging`, then This Firefox ▸ **Load Temporary Add-on**, and choose `manifest.json`.

Open the app once before using the extension, so it can register itself with your browsers.

`SHA256SUMS.txt` has each file's checksum, and each file has a [minisign](https://jedisct1.github.io/minisign/) signature beside it (`.minisig`), which the app checks before it updates itself.
