# Windows' scripts/start-to-window.sh: starts the built app up to its window and quits it. The window must draw frames
# and answer a step in one, so startup past --self-check (data folder, settings, the list, the window and its graphics)
# is proved. A test copy, its data and downloads in a scratch folder; the app runs a one-feature scenario through
# --features (app/src/features.rs), each step waiting for the window's next frame, then quits itself as Quit does and
# exits 0. A window that never draws hangs the step, so a time limit fails it.
#   powershell -NoProfile -File scripts\start-to-window.ps1 -App target\debug\herbs-download-manager.exe [-Seconds 120]
param(
    [Parameter(Mandatory = $true)][string]$App,
    [int]$Seconds = 120
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $App)) { Write-Error "start-to-window: no app at $App"; exit 2 }
$work = Join-Path ([IO.Path]::GetTempPath()) ("hdm-start-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path "$work\data", "$work\dl" | Out-Null
try {
    # English whatever the system speaks (the Windows worker is Spanish): the report's words are matched below.
    [IO.File]::WriteAllText("$work\data\language", 'en')
    [IO.File]::WriteAllText("$work\start.scenario", "feature The window opens and answers`ndo start-queue`ndo stop-queue`n")
    $env:HD_DATA_DIR = "$work\data"
    $env:HD_DOWNLOADS_DIR = "$work\dl"
    $p = Start-Process -FilePath (Resolve-Path $App) -ArgumentList @('--features', "`"$work\start.scenario`"", "`"$work\report.txt`"") `
        -RedirectStandardOutput "$work\out.txt" -RedirectStandardError "$work\err.txt" -PassThru
    # Without the handle taken now, ExitCode reads empty once the process has gone.
    $null = $p.Handle
    $clock = [Diagnostics.Stopwatch]::StartNew()
    if (-not $p.WaitForExit($Seconds * 1000)) {
        Stop-Process -Id $p.Id -Force
        Write-Host "start-to-window: the window answered nothing in $Seconds s; the app's output:"
        Get-Content "$work\out.txt", "$work\err.txt" -ErrorAction SilentlyContinue
        exit 1
    }
    $p.WaitForExit()
    $report = if (Test-Path "$work\report.txt") { Get-Content "$work\report.txt" -Raw } else { '' }
    if ($p.ExitCode -ne 0 -or $report -notmatch '(?m)^PASS  The window opens and answers') {
        Write-Host "start-to-window: the app exited $($p.ExitCode); its report and output:"
        Write-Host $report
        Get-Content "$work\out.txt", "$work\err.txt" -ErrorAction SilentlyContinue
        exit 1
    }
    $took = [int]$clock.Elapsed.TotalSeconds
    Write-Host "start-to-window: the window opened, answered and quit in $took s"
    exit 0
} finally {
    Remove-Item Env:HD_DATA_DIR, Env:HD_DOWNLOADS_DIR -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
