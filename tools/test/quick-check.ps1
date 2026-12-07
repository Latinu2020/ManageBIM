<#
.SYNOPSIS
  Fast health check of ManageBIM during development: one summary with green / red and the time of each stage.
  Nothing is built for release, nothing is installed, nothing is published.

  Stages:
    1. clippy         cargo clippy --release --all-targets  (the baseline is 0 warnings)
    2. unit tests     cargo test --release --lib            (seconds)
    3. all tests      cargo test --release --no-fail-fast   (every test binary runs, also after a failure)
    4. smoke (MCP)    tools\test-mcp.ps1 on a separate instance with a temporary profile (needs target\release\ManageBIM.exe)

.PARAMETER Fast
  Stages 1 and 2 only (1 - 3 minutes): after every change.
.PARAMETER Smoke
  Adds stage 4 (the real application, a model, the checks, the cost report).
.PARAMETER Test
  Runs one integration test binary instead of stage 3, e.g. -Test ids_conformance.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\quick-check.ps1 -Fast
  powershell -ExecutionPolicy Bypass -File tools\quick-check.ps1
  powershell -ExecutionPolicy Bypass -File tools\quick-check.ps1 -Smoke
  powershell -ExecutionPolicy Bypass -File tools\quick-check.ps1 -Test cad_properties
#>
param(
    [switch]$Fast,
    [switch]$Smoke,
    [string]$Test = ''
)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $root
$results = New-Object System.Collections.Generic.List[object]

# runs a command, keeps its output in a log, returns $true when it exits with 0
function Stage($name, $log, [scriptblock]$run) {
    Write-Host "`n==> $name" -ForegroundColor Cyan
    $t = [Diagnostics.Stopwatch]::StartNew()
    $logFile = Join-Path $env:TEMP "quick-check-$log.log"
    & $run *> $logFile
    $ok = ($LASTEXITCODE -eq 0)
    $t.Stop()
    $secs = [math]::Round($t.Elapsed.TotalSeconds, 1)
    $detail = ''
    $text = Get-Content $logFile -ErrorAction SilentlyContinue
    if ($log -eq 'clippy') {
        $w = @($text | Where-Object { $_ -match '^warning:' -and $_ -notmatch 'generated \d+ warning' }).Count
        $detail = "$w warning(s)"
        if ($w -gt 0) { $ok = $false }
    } elseif ($log -like 'tests*' -or $log -eq 'lib') {
        $p = 0; $f = 0
        foreach ($l in $text) { if ($l -match '^test result: .*?(\d+) passed; (\d+) failed') { $p += [int]$Matches[1]; $f += [int]$Matches[2] } }
        $detail = "$p passed, $f failed"
        if ($f -gt 0) { $ok = $false }
    }
    $results.Add([pscustomobject]@{ Stage = $name; Ok = $ok; Seconds = $secs; Detail = $detail; Log = $logFile })
    if ($ok) { Write-Host "    OK   $secs s  $detail" -ForegroundColor Green }
    else {
        Write-Host "    FAIL $secs s  $detail  (log: $logFile)" -ForegroundColor Red
        # the lines that matter
        $text | Where-Object { $_ -match '^(error|warning:)|FAILED|panicked|^---- ' } | Select-Object -First 15 | ForEach-Object { Write-Host "      $_" -ForegroundColor Yellow }
    }
}

Stage 'clippy (0 warnings)' 'clippy' { cargo clippy --release --all-targets }
Stage 'unit tests' 'lib' { cargo test --release --lib }

if (-not $Fast) {
    if ($Test) {
        Stage "integration test: $Test" 'tests-one' { cargo test --release --test $Test }
    } else {
        Stage 'all tests (no fail-fast)' 'tests' { cargo test --release --no-fail-fast }
    }
}

if ($Smoke -and -not $Fast) {
    $exe = Join-Path $root 'target\release\ManageBIM.exe'
    if (Test-Path $exe) {
        Stage 'smoke test (MCP, separate instance)' 'smoke' { powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'test-mcp.ps1') -Exe $exe }
    } else {
        Write-Host "`nSmoke test skipped: $exe not found (cargo build --release)." -ForegroundColor Yellow
    }
}

Write-Host "`n================ SUMMARY ================" -ForegroundColor Cyan
foreach ($r in $results) {
    $mark = if ($r.Ok) { 'OK  ' } else { 'FAIL' }
    $col = if ($r.Ok) { 'Green' } else { 'Red' }
    Write-Host ("{0}  {1,-34} {2,7} s   {3}" -f $mark, $r.Stage, $r.Seconds, $r.Detail) -ForegroundColor $col
}
$bad = @($results | Where-Object { -not $_.Ok }).Count
$total = [math]::Round(($results | Measure-Object Seconds -Sum).Sum, 1)
if ($bad -eq 0) { Write-Host "All stages passed in $total s." -ForegroundColor Green; exit 0 }
Write-Host "$bad stage(s) failed (total $total s). The logs are in $env:TEMP\quick-check-*.log" -ForegroundColor Red
exit 1
