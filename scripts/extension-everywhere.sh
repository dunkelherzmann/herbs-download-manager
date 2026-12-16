#!/bin/sh
# Puts the merged browser extension (origin/main) in the installed app's "Browser Extension" folder on all three
# machines, the folder Edge loads unpacked, so a Reload in Edge picks it up (dunkelherzmann, 2026-12-07). Run it after merging
# any change to extension/: merges don't install. The folder is kept and its contents replaced; a newer version already
# there is left alone, and the old "Herb's DM extension <version>" folders in Downloads are deleted. On the Mac the Edge store zip goes to ~/Downloads, the older ones there deleted
# (scripts/extension-to-folder.sh). Prints what each machine has now.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# The Linux and Windows machines, by their Master Control names (`mctl machines`): linux and windows, or others from the
# environment or an untracked scripts/hosts.env (HDM_LINUX_HOST=name, HDM_WINDOWS_HOST=name) in this checkout or the main one.
for hosts in "$ROOT/scripts/hosts.env" "$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)/../scripts/hosts.env"; do
    if [ -f "$hosts" ]; then . "$hosts"; break; fi
done
LINUX_MACHINE="${HDM_LINUX_HOST:-linux}"
WINDOWS_MACHINE="${HDM_WINDOWS_HOST:-windows}"
# REF=origin/BRANCH tries a branch's scripts before its merge (fetched first).
REF="${REF:-origin/main}"
git -C "$ROOT" fetch -q origin "${REF#origin/}" || { echo "extension-everywhere: can't fetch $REF" >&2; exit 1; }
VERSION="$(git -C "$ROOT" show "$REF":extension/manifest.json | sed -n 's/^ *"version": *"\([^"]*\)".*/\1/p' | head -1)"
[ -n "$VERSION" ] || { echo "extension-everywhere: no version in extension/manifest.json" >&2; exit 1; }
WORK="$(mktemp -d -t hdm-extension)"
trap 'rm -rf "$WORK"' EXIT
# The extension and the script that places it, both from REF.
TAR="$WORK/extension.tar"
git -C "$ROOT" archive --format=tar "$REF" extension scripts/extension-to-folder.sh scripts/edge-store-package.sh \
    scripts/edge-store-check.py >"$TAR"
failed=0
# Runs a step, its lines marked with the machine's name, keeping its exit status (a pipe to sed would lose it).
step() { label="$1"; shift; out="$("$@" 2>&1)"; s=$?; [ -z "$out" ] || printf '%s\n' "$out" | sed "s/^/$label: /"; return $s; }

# Mac (here).
X="$WORK/mac" && mkdir "$X" && tar -xf "$TAR" -C "$X" && step mac sh "$X/scripts/extension-to-folder.sh" "$X/extension" \
    || { echo "mac: FAILED"; failed=1; }

# Linux: the same script, in a folder of its own there.
mc-exec "$LINUX_MACHINE" --put "$TAR" /tmp/hdm-extension.tar &&
step linux mc-exec "$LINUX_MACHINE" 'W=$(mktemp -d) && tar -xf /tmp/hdm-extension.tar -C "$W" && sh "$W/scripts/extension-to-folder.sh" "$W/extension"; s=$?; rm -rf "$W" /tmp/hdm-extension.tar; exit $s' \
    || { echo "linux: FAILED"; failed=1; }

# Windows: %LOCALAPPDATA%\Herb's Download Manager\Browser Extension (core's default_data_dir). The name has an
# apostrophe, so the steps go in a .ps1 (docs/agents/linux-windows.md).
PS1="$WORK/install.ps1"
cat >"$PS1" <<PS
\$dest = Join-Path \$env:LOCALAPPDATA "Herb's Download Manager\\Browser Extension"
\$tar = Join-Path \$env:USERPROFILE 'hdm-extension.tar'
\$work = Join-Path \$env:TEMP ("hdm-extension-" + [guid]::NewGuid())
New-Item -ItemType Directory \$work | Out-Null
tar -xf \$tar -C \$work
# A failed unpack stops here, before the folder is emptied.
if (\$LASTEXITCODE -ne 0 -or -not (Test-Path (Join-Path \$work 'extension\\manifest.json'))) {
    "windows: FAILED to unpack the extension"; Remove-Item -Recurse -Force \$work -ErrorAction SilentlyContinue; exit 1
}
\$there = \$null
\$m = Join-Path \$dest 'manifest.json'
if (Test-Path \$m) { try { \$there = (Get-Content -Raw \$m | ConvertFrom-Json).version } catch {} }
function Parts(\$v) { \$p = @(\$v.Split('.') | ForEach-Object { [int64]\$_ }); while (\$p.Count -lt 4) { \$p += 0 }; \$p }
\$newer = \$false
if (\$there) {
    \$a = Parts \$there; \$b = Parts '$VERSION'
    for (\$i = 0; \$i -lt 4; \$i++) { if (\$a[\$i] -ne \$b[\$i]) { \$newer = \$a[\$i] -gt \$b[\$i]; break } }
}
if (\$newer) { "windows: Extension \$there left in \$dest (newer than $VERSION)" } else {
    # Copied beside it and swapped in, as extension-to-folder.sh does: a copy that fails partway leaves Edge's whole.
    \$data = Split-Path \$dest
    \$new = Join-Path \$data '.Browser Extension.new'
    \$old = Join-Path \$data '.Browser Extension.old'
    New-Item -ItemType Directory -Force \$data | Out-Null
    # Renames only (Move-Item copies and deletes when a rename fails, leaving half a folder in each).
    # A run stopped between the two moves below left the old copy only in \$old: put it back first.
    if (-not (Test-Path -LiteralPath \$dest) -and (Test-Path -LiteralPath \$old)) { [IO.Directory]::Move(\$old, \$dest) }
    Remove-Item -Recurse -Force -LiteralPath \$new, \$old -ErrorAction SilentlyContinue
    try {
        New-Item -ItemType Directory \$new -ErrorAction Stop | Out-Null
        Copy-Item -Recurse -Force (Join-Path \$work 'extension\\*') \$new -ErrorAction Stop
    } catch {
        Remove-Item -Recurse -Force -LiteralPath \$new -ErrorAction SilentlyContinue
        Remove-Item -Recurse -Force \$work -ErrorAction SilentlyContinue
        "windows: FAILED to copy the extension (\$_); \$dest is unchanged"; exit 1
    }
    try {
        if (Test-Path -LiteralPath \$dest) { [IO.Directory]::Move(\$dest, \$old) }
        try { [IO.Directory]::Move(\$new, \$dest) } catch {
            if (Test-Path -LiteralPath \$old) { [IO.Directory]::Move(\$old, \$dest) }
            throw
        }
    } catch {
        Remove-Item -Recurse -Force -LiteralPath \$new -ErrorAction SilentlyContinue
        Remove-Item -Recurse -Force \$work -ErrorAction SilentlyContinue
        "windows: FAILED to swap in the extension (\$_); \$dest is unchanged"; exit 1
    }
    Remove-Item -Recurse -Force -LiteralPath \$old -ErrorAction SilentlyContinue
    "windows: Extension $VERSION put in \$dest"
}
Remove-Item -Recurse -Force \$work
\$downloads = (New-Object -ComObject Shell.Application).NameSpace('shell:Downloads').Self.Path
Get-ChildItem -Directory -LiteralPath \$downloads -Filter "Herb's DM extension *" | ForEach-Object {
    Remove-Item -Recurse -Force -LiteralPath \$_.FullName
    "windows: Deleted the old copy \$(\$_.Name) in \$downloads"
}
Remove-Item \$tar, (Join-Path \$env:USERPROFILE 'hdm-extension.ps1') -ErrorAction SilentlyContinue
PS
# Master Control copies to absolute paths, so the home folder comes first.
WIN_HOME="$(mc-exec "$WINDOWS_MACHINE" "echo %USERPROFILE%" | tr -d '\r\n')" && [ -n "$WIN_HOME" ] &&
mc-exec "$WINDOWS_MACHINE" --put "$TAR" "$WIN_HOME\\hdm-extension.tar" && mc-exec "$WINDOWS_MACHINE" --put "$PS1" "$WIN_HOME\\hdm-extension.ps1" &&
mc-exec "$WINDOWS_MACHINE" "powershell -NoProfile -ExecutionPolicy Bypass -File \"%USERPROFILE%\\hdm-extension.ps1\"" | tr -d '\r' || { echo "windows: FAILED"; failed=1; }
exit $failed
