# Feature tests for the egui app on Windows: tests\features.scenario run by the built app (a test copy with its own data
# and downloads folders), every step through the window's own code. Prints one PASS or FAIL line per feature.
#   powershell -ExecutionPolicy Bypass -File windows\scripts\features.ps1     (builds target\debug first; needs version.txt)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
# Where cargo builds: CARGO_TARGET_DIR when set (the workers' kept build folders), as in features.sh.
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$work = Join-Path $env:TEMP 'hdm-egui-features'
if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Force $work | Out-Null
cargo build -q --manifest-path (Join-Path $root 'Cargo.toml') -p hd-mock -p hdm-app
if ($LASTEXITCODE -ne 0) { exit 2 }
$port = 20000 + (Get-Random -Maximum 20000)
$mockOut = Join-Path $work 'mock.txt'
$mock = Start-Process -FilePath (Join-Path $target 'debug\hd-mock.exe') -ArgumentList '--features', '--port', $port `
    -RedirectStandardOutput $mockOut -PassThru -WindowStyle Hidden
try {
    # hd-mock prints its sha256 line last, once every server listens; a debug build takes several seconds to make its
    # test files, and the old 5 s limit carried on with $sum empty (as features.sh, 2026-12-11). Wait while it runs, up
    # to 120 s, and stop with the cause rather than test without the checksum.
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while (-not ((Test-Path $mockOut) -and (Select-String -Path $mockOut -Pattern '^sha256' -Quiet))) {
        if ($mock.HasExited -or $sw.Elapsed.TotalSeconds -ge 120) {
            $last = if (Test-Path $mockOut) { Get-Content $mockOut -Tail 1 } else { '' }
            Write-Error "features.ps1: hd-mock printed no sha256 line after $([int]$sw.Elapsed.TotalSeconds) s on ports $port-$($port + 3): $last" -ErrorAction Continue
            exit 2
        }
        Start-Sleep -Milliseconds 100
    }
    $sum = ((Select-String -Path $mockOut -Pattern '^sha256').Line -split ' ')[2]
    if (-not $sum) { Write-Error "features.ps1: hd-mock's sha256 line has no checksum" -ErrorAction Continue; exit 2 }
    $env:HD_DATA_DIR = Join-Path $work 'data'
    # The scenario's steps read the app's English words: the test copy speaks English whatever the system's language
    # (Settings' pick, kept in its data folder; this Spanish Windows failed 9 features, 2026-12-11).
    New-Item -ItemType Directory -Force $env:HD_DATA_DIR | Out-Null
    Set-Content -Path (Join-Path $env:HD_DATA_DIR 'language') -Value 'en' -NoNewline
    $env:HD_DOWNLOADS_DIR = Join-Path $work 'dl'
    $report = Join-Path $work 'report.txt'
    $exe = if ($env:APP) { $env:APP } else { Join-Path $target 'debug\herbs-download-manager.exe' }
    $arguments = @('--features', $(if ($env:SCENARIO) { $env:SCENARIO } else { Join-Path $root 'tests\features.scenario' }), $report,
        "L=http://127.0.0.1:$port", "M1=http://127.0.0.1:$($port + 1)", "M2=http://127.0.0.1:$($port + 2)", "F=ftp://127.0.0.1:$($port + 3)",
        "DL=$($env:HD_DOWNLOADS_DIR)", "SMALL_SHA256=$sum")
    # The app's own build folder is the test's (it checks it can write beside itself).
    # The master-control skill watches the run when it's installed (HD_NO_OBSERVE=1 skips it): a crash, a hang, or a
    # change to the real app's data, the browsers' native-host registration or the startup programs fails the run.
    $observer = Join-Path $HOME '.agents\library\master-control\scripts\observer.py'
    if ((Test-Path $observer) -and -not $env:HD_NO_OBSERVE) {
        $ErrorActionPreference = 'Continue'  # the verdict comes on stderr, which 'Stop' would throw
        $verdict = @(& python $observer run --out (Join-Path $work 'observer') --name features --timeout 300 --allow (Split-Path $exe) `
            --guard "$env:LOCALAPPDATA\Herb's Download Manager" --guard 'HKCU\Software\Google\Chrome\NativeMessagingHosts' `
            --guard 'HKCU\Software\Microsoft\Edge\NativeMessagingHosts' --guard 'HKCU\Software\Mozilla\NativeMessagingHosts' `
            --guard 'HKCU\Software\Microsoft\Windows\CurrentVersion\Run' -- $exe @arguments 2>&1 | ForEach-Object { "$_" })
        $code = $LASTEXITCODE
    } else {
        $code = (Start-Process -FilePath $exe -PassThru -Wait -ArgumentList $arguments).ExitCode
        $verdict = @()
    }
    if (Test-Path $report) { Get-Content $report | Write-Host } else { Write-Host 'the app wrote no report' }
    $verdict | Where-Object { $_ -like 'observer: *' } | Write-Host
    exit $code
} finally {
    Stop-Process -Id $mock.Id -Force -ErrorAction SilentlyContinue
}
