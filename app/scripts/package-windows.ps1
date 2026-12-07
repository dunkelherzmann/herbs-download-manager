# Packages the egui app for Windows (SPECIFICATION.md section 1), on the Windows machine, from the repository root:
#   powershell -ExecutionPolicy Bypass -File app\scripts\package-windows.ps1 [-Test]
# Writes dist\: HerbsDownloadManager.exe and hdm.exe (the portable app: they stay side by side, hdm is the
# browser's native host), Herbs-Download-Manager-<version>-Windows.zip (both, with install-windows.ps1 and its
# caveats), and the installer Herbs-Download-Manager-<version>-Windows-Setup.exe (Inno Setup 6). -Test makes the
# installer a test copy's instead (...-Windows-Test-Setup.exe: its own id, name and folder), which installs beside the
# real app and never updates it.
# Plain ASCII on purpose: Windows PowerShell 5.1 misreads other characters in a file without a byte order mark.
param([switch]$Test)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
Set-Location $root
# The version as scripts/version.sh gives it, through Git's own sh (Windows has none of its own); else version.txt.
$sh = @((Get-Command sh.exe -ErrorAction SilentlyContinue).Source, "$env:ProgramFiles\Git\bin\sh.exe") | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
$version = if ($sh) { & $sh scripts/version.sh } else { $null }
if (-not $version) { $version = (Get-Content version.txt -Raw -ErrorAction SilentlyContinue) }
if (-not $version) { throw 'no version: scripts/version.sh gave nothing and version.txt is missing' }
$version = $version.Trim()
# The package goes on Herbert's machines: only a commit with a full check on all three machines
# (scripts/full-check-gate.sh). A test copy's installer and the release workflow's build (release.sh checked it) don't ask.
if (-not $Test -and $env:GITHUB_ACTIONS -ne 'true') {
    if (-not $sh) { throw "no Git sh to run scripts/full-check-gate.sh" }
    & $sh scripts/full-check-gate.sh
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
# Named parameters: given by position after -NoNewline, Windows PowerShell 5.1 took them the other way round and
# wrote a file called after the version, so the app was built as 0.2.0.
Set-Content -Path version.txt -Value $version -NoNewline
cargo build -q --release -p hdm-app -p hd-core --bin herbs-download-manager --bin hdm
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$out = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item target\release\herbs-download-manager.exe (Join-Path $out 'HerbsDownloadManager.exe') -Force
Copy-Item target\release\hdm.exe (Join-Path $out 'hdm.exe') -Force
# The licences of the app and of the third-party code built into it go with every package.
Copy-Item LICENSE, THIRD-PARTY-NOTICES.md $out -Force
# The portable zip.
$zip = Join-Path $out "Herbs-Download-Manager-$version-Windows.zip"
Remove-Item $zip -ErrorAction SilentlyContinue
Compress-Archive -Path (Join-Path $out 'HerbsDownloadManager.exe'), (Join-Path $out 'hdm.exe'), 'app\packaging\windows\install-windows.ps1', 'LICENSE', 'THIRD-PARTY-NOTICES.md' -DestinationPath $zip
# The installer.
$iscc = @(
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source,
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 is missing: winget install JRSoftware.InnoSetup' }
$defines = @("/DAppVersion=$version", "/DSourceDir=$out", "/DOutDir=$out")
if ($Test) { $defines += '/DTest' }
& $iscc /Q @defines (Join-Path $root 'app\packaging\windows\installer\HerbsDownloadManager.iss')
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Get-ChildItem $out -File | ForEach-Object { "{0}  {1:N1} MB" -f $_.Name, ($_.Length / 1MB) }
