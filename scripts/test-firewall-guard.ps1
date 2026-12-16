# Keeps Windows' firewall prompt ("Seguridad de Windows: Firewall de Windows Defender bloqueó algunas características")
# from showing for the test programs cargo builds for this repo's checks and mutation runs. Windows asks once for each
# program path. Every mutants chunk builds its tests in a new temporary folder, so the same tests asked again and again
# while dunkelherzmann used the machine: nine prompts on 2026-12-11, and 28 leftover rules (bugs.d/fix-windows-firewall-prompts.md).
# The tests talk over loopback only, which the firewall never filters, so each new test program gets an inbound Block
# rule the moment it is linked. That is the prompt's Cancelar given in advance, and no prompt shows. Rules are in the group
# "HDM test programs". The ones whose program is gone, ours and those an earlier prompt left, are removed when the
# guard starts, every 10 minutes while it runs, and when it stops. A prompt it misses is pressed Permitir by
# scripts/firewall-prompt-net.sh on the Mac.
#   powershell -ExecutionPolicy Bypass -File scripts\test-firewall-guard.ps1 -Ensure -Run NAME   (check.sh, mutants.sh)
#       starts the guard unless this version of it is running, and holds it for run NAME at least 2 hours from now
#       (-Hours); a guard from another version of this script is replaced
#   ... -Stop -Run NAME   lets go of run NAME's hold (when that run ends); the guard stops once no run holds it, and
#       the rules whose program is gone are removed
#   ... -Clean      removes the rules whose test program is gone, and stops
#   ... -Watch      the guard itself (-Ensure starts it hidden, from its copy under %USERPROFILE%\.cache)
param([switch]$Ensure, [switch]$Clean, [switch]$Stop, [switch]$Watch, [string]$Run = 'manual', [double]$Hours = 2)
$ErrorActionPreference = 'Stop'
$home_ = Join-Path $env:USERPROFILE '.cache\hdm-firewall-guard'
New-Item -ItemType Directory -Force $home_ | Out-Null
$log = Join-Path $home_ 'guard.log'
$pidFile = Join-Path $home_ 'pid'
# One file per run that holds the guard, holding the time its hold ends: runs on several branches overlap.
$holds = Join-Path $home_ 'holds'
New-Item -ItemType Directory -Force $holds | Out-Null
$hold = Join-Path $holds ($Run -replace '[^A-Za-z0-9._-]', '-')
function Held { foreach ($f in @(Get-ChildItem $holds -File)) { try { if ([datetime](Get-Content $f.FullName) -gt (Get-Date)) { return $true } } catch { } }; $false }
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
    # The guard itself, not another PowerShell that got its pid after a reboot or a kill.
    $id = [int](Get-Content $pidFile)
    $c = Get-CimInstance Win32_Process -Filter "ProcessId=$id" -ErrorAction SilentlyContinue
    if ($c -and $c.CommandLine -like '*test-firewall-guard.ps1*-Watch*') { Get-Process -Id $id -ErrorAction SilentlyContinue } else { $null }
}

if ($Clean) { Remove-Stale; exit 0 }

if ($Stop) {
    # Never fails the run that asks either.
    try {
        Remove-Item -Force $hold -ErrorAction SilentlyContinue
        $p = Running
        if ($p -and -not (Held)) { $p | Stop-Process -Force; Remove-Item -Force $pidFile -ErrorAction SilentlyContinue; Say "stopped (pid $($p.Id)): $Run was the last run" }
        elseif ($p) { Say "$Run let go; other runs keep it (pid $($p.Id))" }
        Remove-Stale
    } catch { Say "didn't stop cleanly: $($_.Exception.Message)" }
    exit 0
}

if ($Ensure) {
    # Never fails the check or the chunk that asks: a guard that can't start is said, and the run goes on.
    # One -Ensure at a time, so two runs starting together start one guard.
    $mutex = New-Object Threading.Mutex($false, 'Global\hdm-firewall-guard')
    try {
        try { $null = $mutex.WaitOne(60000) } catch [Threading.AbandonedMutexException] { }
        # Never shortens a longer hold the same run asked for.
        $until = (Get-Date).AddHours($Hours)
        if (Test-Path $hold) { try { $was = [datetime](Get-Content $hold); if ($was -gt $until) { $until = $was } } catch { } }
        Set-Content -Path $hold -Value $until.ToString('o')
        $p = Running
        $copy = Join-Path $home_ 'test-firewall-guard.ps1'
        $same = (Test-Path $copy) -and (Get-FileHash $copy).Hash -eq (Get-FileHash $PSCommandPath).Hash
        if ($p -and $same) { Say "running (pid $($p.Id)), held by $Run until $($until.ToString('HH:mm'))"; exit 0 }
        # A guard from another version of this script gives way to this one.
        if ($p) { $p | Stop-Process -Force; Say "stopped pid $($p.Id): another version" }
        Copy-Item -Force $PSCommandPath $copy
        $p = Start-Process powershell -WindowStyle Hidden -PassThru `
            -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$copy`"", '-Watch'
        Set-Content -Path $pidFile -Value $p.Id
        Say "started (pid $($p.Id)), held by $Run for $Hours h"
    } catch { Say "didn't start: $($_.Exception.Message)" } finally { try { $mutex.ReleaseMutex() } catch { } }
    exit 0
}

if (-not $Watch) { Write-Host 'usage: test-firewall-guard.ps1 -Ensure -Run NAME [-Hours N] | -Stop -Run NAME | -Clean | -Watch'; exit 1 }

# The folders cargo links test programs into: a check's target, and each mutants copy's (cargo-mutants copies the tree
# into its run's temporary folder). They are listed every second, and at once when an .exe appears under the roots.
# Events alone missed programs: Windows drops a watcher's events when cargo's other files overflow its buffer, and a
# torrent test program got a prompt on 2026-12-11.
$deps = @(
    (Join-Path $env:USERPROFILE '.cache\hdm-check-*\debug\deps'),
    (Join-Path $env:TEMP 'hdm-mutants-*\*\target\debug\deps'),
    (Join-Path $env:TEMP 'hdm-check-*\target\debug\deps')
)
$seen = @{}
function Seen { $script:seen = @{}; foreach ($f in Get-NetFirewallApplicationFilter) { if (IsTestProgram $f.Program) { $script:seen[$f.Program.ToLower()] = $true } } }
$policy = New-Object -ComObject HNetCfg.FwPolicy2
function Block([string]$path) {
    $key = $path.ToLower()
    if ($seen.ContainsKey($key) -or -not (IsTestProgram $path)) { return }
    # Through the firewall's COM object: a few milliseconds, where New-NetFirewallRule takes most of a second, and a
    # build links some 40 test programs at once. One rule, every protocol.
    $rule = New-Object -ComObject HNetCfg.FWRule
    $rule.Name = "HDM test $([IO.Path]::GetFileName($path))"
    $rule.Grouping = $group
    $rule.ApplicationName = $path
    $rule.Protocol = 256
    $rule.Direction = 1
    $rule.Action = 0
    $rule.Profiles = 0x7FFFFFFF
    $rule.Enabled = $true
    $policy.Rules.Add($rule)
    # Seen only once its rule is made: a failed one is tried again within the second.
    $seen[$key] = $true
    Say "blocked inbound, no prompt: $path"
}
function Scan {
    foreach ($exe in @(Get-ChildItem -Path $deps -Filter '*.exe' -File -ErrorAction SilentlyContinue)) {
        try { Block $exe.FullName } catch { Say "couldn't block $($exe.FullName): $($_.Exception.Message)" }
    }
}

Remove-Stale
Seen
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
Say "watching $($deps -join ', ') (pid $PID)"
$sweep = (Get-Date).AddMinutes(10)
while (Held) {
    $e = Wait-Event -Timeout 1
    while ($e) {
        try { Block $e.SourceEventArgs.FullPath } catch { Say "couldn't block $($e.SourceEventArgs.FullPath): $($_.Exception.Message)" }
        Remove-Event -EventIdentifier $e.EventIdentifier
        $e = Get-Event | Select-Object -First 1
    }
    Scan
    if ((Get-Date) -gt $sweep) {
        $sweep = (Get-Date).AddMinutes(10)
        try { Remove-Stale } catch { Say "couldn't remove stale rules: $($_.Exception.Message)" }
        Seen
    }
}
Remove-Stale
if ((Get-Content $pidFile -ErrorAction SilentlyContinue) -eq "$PID") { Remove-Item -Force $pidFile }
Say 'stopped: no run holds it'
