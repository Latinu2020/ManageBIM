<#
.SYNOPSIS
  One-command local release verification: tests -> clippy/rustfmt gate -> release build (with add-ins) ->
  Windows setup -> interactive Ray Trace smoke test -> SHA256 manifest. Nothing is published.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\verify-release.ps1
  powershell -ExecutionPolicy Bypass -File tools\verify-release.ps1 -SkipTests -Out D:\Kit
#>
[CmdletBinding()]
param(
    [string]$Out = (Join-Path $env:USERPROFILE 'Downloads'),
    [switch]$SkipTests,
    [switch]$SkipInstaller
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
function Step($m) { Write-Host "`n==> $m" -ForegroundColor Cyan }
function Run([string]$exe, [string[]]$cmdArgs) {
    Write-Host "> $exe $($cmdArgs -join ' ')"
    & $exe @cmdArgs
    if ($LASTEXITCODE -ne 0) { throw "$exe failed (exit $LASTEXITCODE)" }
}

Step 'pre-build backcheck (version, scripts, cleanliness, clippy)'
Run 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'tools\test\backcheck.ps1', '-SkipTests')

if (-not $SkipTests) {
    Step 'cargo test (test profile: no LTO, all tests)'
    Run 'cargo' @('test')
}

Step 'clippy / rustfmt gate'
$bash = (Get-Command bash.exe -ErrorAction SilentlyContinue).Source
if (-not $bash) { $bash = Join-Path ${env:ProgramFiles} 'Git\bin\bash.exe' }
if (Test-Path $bash) {
    Run $bash @('packaging/ci/quality.sh', '')
} else {
    Write-Warning 'bash not found - quality.sh skipped (clippy baseline not checked)'
}

Step 'release build (application + three add-in installers)'
Run 'cargo' @('build', '--release', '--features', 'addins', '--bin', 'ManageBIM', '--bin', 'bimc-convert', '--bin', 'ManageBIM-Revit-AddIn', '--bin', 'ManageBIM-AutoCAD-AddIn', '--bin', 'ManageBIM-Navisworks-AddIn')

if (-not $SkipInstaller) {
    Step 'ManageBIM-Setup.exe'
    Run 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'tools\build\make-setup.ps1', '-RequireComplete', '-Out', $Out)
}

Step 'headless --check (CI entry point: JSON report + exit code)'
$checkModel = Join-Path $root 'tests\fixtures\demo_arhitectura.ifc'
$checkOut = Join-Path $env:TEMP 'bim-verify-check.json'
& (Join-Path $root 'target\release\ManageBIM.exe') --check $checkModel --out $checkOut | Out-Null
# exit 1 is expected (the demo model has quality failures); 2 = usage/load error
if ($LASTEXITCODE -eq 2) { throw "headless --check failed with exit $LASTEXITCODE" }
if (-not (Test-Path $checkOut)) { throw 'headless --check did not write the JSON report' }
$report = Get-Content $checkOut -Raw | ConvertFrom-Json
if ($report.version -ne $version) { throw "headless --check reported version $($report.version), expected $version" }
Write-Host "check: $($report.failed) failure(s), exit $LASTEXITCODE (1 = failures, as expected)"

Step 'interactive Ray Trace smoke test'
Run 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'tools\test\test-raytrace.ps1', '-Out', (Join-Path $env:TEMP 'bim-verify-raytrace'))

Step 'MCP test tools + 5D cost smoke test'
Run 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'tools\test\test-mcp.ps1', '-Out', (Join-Path $env:TEMP 'bim-verify-mcp'))

Step 'UI screenshot smoke test (welcome + Settings search)'
Run 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'tools\test\test-ui.ps1', '-Out', (Join-Path $env:TEMP 'bim-verify-ui'))

Step 'Dashboard report: every clash image shows the clash'
Run 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'tools\test\test-dashboard.ps1', '-Out', (Join-Path $env:TEMP 'bim-verify-dashboard'))

Step 'Final render above 2K with materials (4K UHD)'
Run 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'tools\test\test-render.ps1', '-Out', (Join-Path $env:TEMP 'bim-verify-render'))

Step "SHA256 manifest for $Out"
$files = Get-ChildItem $Out -Filter "ManageBIM-Setup-$version.exe" -ErrorAction SilentlyContinue
if ($files) {
    $lines = foreach ($f in $files) { "{0}  {1}" -f (Get-FileHash $f.FullName -Algorithm SHA256).Hash, $f.Name }
    $sum = Join-Path $Out "SHA256SUMS-$version.txt"
    [IO.File]::WriteAllLines($sum, $lines)
    Get-Content $sum
} else {
    Write-Warning "No installer $Out\ManageBIM-Setup-$version.exe (skip installer with -SkipInstaller?)"
}

if (-not $SkipInstaller) {
    Step 'installer sanity + silent install into a temp profile'
    $setup = Join-Path $Out "ManageBIM-Setup-$version.exe"
    if (-not (Test-Path $setup)) { throw "Installer missing: $setup" }
    $sb = Get-Item $setup
    if ($sb.Length -lt 50MB) { throw "Installer suspiciously small: $($sb.Length) bytes" }
    Write-Host "installer: $($sb.Length) bytes, $version"

    # silent install into an isolated profile (same switches used by the 0.29.5 verification)
    $testRoot = Join-Path $env:TEMP 'bim-verify-install'
    $testAppData = Join-Path $testRoot 'AppData\Roaming'
    $testLocal = Join-Path $testRoot 'AppData\Local'
    New-Item -ItemType Directory -Force $testAppData, $testLocal | Out-Null
    $oldAppData = $env:APPDATA
    $oldLocal = $env:LOCALAPPDATA
    try {
        $env:APPDATA = $testAppData
        $env:LOCALAPPDATA = $testLocal
        & $setup /S /NoAddins | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "silent install failed (exit $LASTEXITCODE)" }
        $installed = Get-ChildItem $testLocal -Filter 'ManageBIM.exe' -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
        if (-not $installed) { throw 'silent install did not place ManageBIM.exe' }
        $installedVer = (Get-Item $installed.FullName).VersionInfo.ProductVersion
        Write-Host "installed app: $($installed.FullName) (version $installedVer)"
        if ($installedVer -and $installedVer -ne $version) { throw "installed version $installedVer, expected $version" }
        Write-Host 'Installer verified: silent install OK, application version matches'
    } finally {
        $env:APPDATA = $oldAppData
        $env:LOCALAPPDATA = $oldLocal
    }
}

Step 'Done - nothing was published'
