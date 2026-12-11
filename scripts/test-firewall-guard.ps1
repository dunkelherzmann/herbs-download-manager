# Keeps Windows' firewall prompt ("Seguridad de Windows: Firewall de Windows Defender bloqueó algunas características")
# from showing for the test programs cargo builds for this repo's checks and mutation runs. Windows asks once for each
# program path. Every mutants chunk builds its tests in a new temporary folder, so the same tests asked again and again
# while Herbert used the machine: nine prompts on 2026-12-11, and 28 leftover rules (bugs.d/fix-windows-firewall-prompts.md).
# The tests talk over loopback only, which the firewall never filters, so each new test program gets an inbound Block
# rule the moment it is linked. That is the prompt's Cancelar given in advance, and no prompt shows. Rules are in the group
# "HDM test programs". The ones whose program is gone, ours and those an earlier prompt left, are removed when the
# guard starts, every 10 minutes while it runs, and when it stops. A prompt it misses is pressed Permitir by
# scripts/firewall-prompt-net.sh on the Mac.
#   powershell -ExecutionPolicy Bypass -File scripts\test-firewall-guard.ps1 -Ensure   (scripts\check.sh, mutants.sh)
#       starts the guard unless one is running, and keeps it running for 2 hours from now (-Hours) at most
#   ... -Stop       stops it (each run that started it, when it ends) and removes the rules whose program is gone
#   ... -Clean      removes the rules whose test program is gone, and stops
#   ... -Watch      the guard itself (-Ensure starts it hidden, from its copy under %USERPROFILE%\.cache)
param([switch]$Ensure, [switch]$Clean, [switch]$Stop, [switch]$Watch, [double]$Hours = 2)
$ErrorActionPreference = 'Stop'
$home_ = Join-Path $env:USERPROFILE '.cache\hdm-firewall-guard'
New-Item -ItemType Directory -Force $home_ | Out-Null
$log = Join-Path $home_ 'guard.log'
$pidFile = Join-Path $home_ 'pid'
$untilFile = Join-Path $home_ 'until'
$group = 'HDM test programs'
function Say($text) {
    $line = "firewall guard: $text"
    Add-Content -Path $log -Value "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $line"
    Write-Host $line
}

# A test program: an .exe in a cargo target's debug\deps folder under a check's or a mutants run's folder.
function IsTestProgram([string]$path) {
    $p = $path.ToLower()
    $p.EndsWith('.exe') -and $p.Contains('\debug\deps\') -and ($p.Contains('\hdm-mutants-') -or $p.Contains('\hdm-check-'))
}

function Remove-Stale {
    $n = 0
    foreach ($f in @(Get-NetFirewallApplicationFilter | Where-Object { (IsTestProgram $_.Program) -and -not (Test-Path -LiteralPath $_.Program) })) {
        $f | Get-NetFirewallRule | Remove-NetFirewallRule
        $n++
    }
    if ($n) { Say "removed $n rules whose test program is gone" }
}

function Running {
    if (-not (Test-Path $pidFile)) { return $null }
    $p = Get-Process -Id ([int](Get-Content $pidFile)) -ErrorAction SilentlyContinue
    if ($p -and $p.ProcessName -eq 'powershell') { $p } else { $null }
}

if ($Clean) { Remove-Stale; exit 0 }

if ($Stop) {
    # Never fails the run that asks either.
    try {
        Set-Content -Path $untilFile -Value (Get-Date).ToString('o')
        $p = Running
        if ($p) { $p | Stop-Process -Force; Remove-Item -Force $pidFile -ErrorAction SilentlyContinue; Say "stopped (pid $($p.Id))" }
        Remove-Stale
    } catch { Say "didn't stop cleanly: $($_.Exception.Message)" }
    exit 0
}

if ($Ensure) {
    # Never fails the check or the chunk that asks: a guard that can't start is said, and the run goes on.
    try {
        Set-Content -Path $untilFile -Value (Get-Date).AddHours($Hours).ToString('o')
        $p = Running
        if ($p) { Say "running (pid $($p.Id)), kept until $(Get-Date (Get-Content $untilFile) -Format 'HH:mm')"; exit 0 }
        $copy = Join-Path $home_ 'test-firewall-guard.ps1'
        Copy-Item -Force $PSCommandPath $copy
        $p = Start-Process powershell -WindowStyle Hidden -PassThru `
            -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$copy`"", '-Watch'
        Set-Content -Path $pidFile -Value $p.Id
        Say "started (pid $($p.Id)) for $Hours h"
    } catch { Say "didn't start: $($_.Exception.Message)" }
    exit 0
}

if (-not $Watch) { Write-Host 'usage: test-firewall-guard.ps1 -Ensure | -Clean | -Watch [-Hours N]'; exit 1 }

$seen = @{}
foreach ($f in Get-NetFirewallApplicationFilter) { if (IsTestProgram $f.Program) { $seen[$f.Program.ToLower()] = $true } }
function Block([string]$path) {
    $key = $path.ToLower()
    if ($seen.ContainsKey($key) -or -not (IsTestProgram $path)) { return }
    $seen[$key] = $true
    foreach ($proto in 'TCP', 'UDP') {
        New-NetFirewallRule -DisplayName "HDM test $([IO.Path]::GetFileName($path))" -Group $group -Direction Inbound `
            -Program $path -Protocol $proto -Action Block -Profile Any | Out-Null
    }
    Say "blocked inbound, no prompt: $path"
}

Remove-Stale
$roots = @($env:TEMP, (Join-Path $env:USERPROFILE '.cache')) | Where-Object { Test-Path $_ }
$watchers = foreach ($root in $roots) {
    $w = New-Object IO.FileSystemWatcher $root, '*.exe'
    $w.IncludeSubdirectories = $true
    $w.InternalBufferSize = 65536
    $w.EnableRaisingEvents = $true
    Register-ObjectEvent $w Created -SourceIdentifier "created $root" | Out-Null
    Register-ObjectEvent $w Renamed -SourceIdentifier "renamed $root" | Out-Null
    $w
}
Say "watching $($roots -join ', ') (pid $PID)"
$sweep = (Get-Date).AddMinutes(10)
while ((Get-Date) -lt [datetime](Get-Content $untilFile)) {
    $e = Wait-Event -Timeout 30
    if ($e) {
        try { Block $e.SourceEventArgs.FullPath } catch { Say "couldn't block $($e.SourceEventArgs.FullPath): $($_.Exception.Message)" }
        Remove-Event -EventIdentifier $e.EventIdentifier
    }
    if ((Get-Date) -gt $sweep) {
        $sweep = (Get-Date).AddMinutes(10)
        try { Remove-Stale } catch { Say "couldn't remove stale rules: $($_.Exception.Message)" }
        $seen = @{}
        foreach ($f in Get-NetFirewallApplicationFilter) { if (IsTestProgram $f.Program) { $seen[$f.Program.ToLower()] = $true } }
    }
}
Remove-Stale
Remove-Item -Force $pidFile -ErrorAction SilentlyContinue
Say 'stopped: no check or mutants run kept it going'
