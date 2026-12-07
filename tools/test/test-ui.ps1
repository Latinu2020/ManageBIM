<#
.SYNOPSIS
  UI smoke test: launches ManageBIM with a temporary profile and the screenshot hooks,
  then asserts that a non-blank PNG is produced for (a) the first-run welcome dialog
  and (b) the Settings window filtered by a search query. Nothing is published.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\test-ui.ps1
#>
param(
    [string]$Exe = (Join-Path (Split-Path -Parent (Split-Path -Parent $PSScriptRoot)) 'target\release\ManageBIM.exe'),
    [string]$Out = (Join-Path $env:TEMP 'bim-ui-test'),
    [int]$TimeoutSec = 30
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Exe)) { throw "Executable not found: $Exe" }
New-Item -ItemType Directory -Force $Out | Out-Null

# use an isolated APPDATA so the user's settings are not touched
$profile = Join-Path $Out 'profile'
$appdata = Join-Path $profile 'AppData\Roaming'
$cfg = Join-Path $appdata 'ManageBIM'
New-Item -ItemType Directory -Force $cfg | Out-Null
$savedAppData = $env:APPDATA
$env:APPDATA = $appdata
try {

function Shot([string]$name, [hashtable]$extra) {
    $png = Join-Path $Out "$name.png"
    if (Test-Path $png) { Remove-Item $png }
    $env:MANAGEBIM_SCREENSHOT = $png
    $env:MANAGEBIM_SCREENSHOT_SECS = '3'
    Remove-Item Env:\MANAGEBIM_TEST_OPEN_SETTINGS -ErrorAction SilentlyContinue
    Remove-Item Env:\MANAGEBIM_TEST_SETTINGS_SEARCH -ErrorAction SilentlyContinue
    foreach ($k in $extra.Keys) { Set-Item Env:\$k -Value $extra[$k] }
    & $Exe | Out-Null
    if (-not (Test-Path $png)) { throw "No screenshot produced: $png" }
    $bytes = [IO.File]::ReadAllBytes($png)
    if ($bytes.Length -lt 20000) { throw "Screenshot looks blank ($($bytes.Length) bytes): $png" }
    Write-Host "OK  $name  $($bytes.Length) bytes"
}

Write-Host "`n==> welcome dialog (fresh profile)"
# fresh profile: first_run defaults to true, so the welcome dialog shows
Shot 'welcome' @{}

Write-Host "`n==> Settings window with search filter"
$settings = Join-Path $cfg 'settings.json'
if (Test-Path $settings) {
    $j = Get-Content $settings -Raw | ConvertFrom-Json
} else {
    $j = [PSCustomObject]@{ recent = @() }
}
$j.first_run = $false
[IO.File]::WriteAllText($settings, ($j | ConvertTo-Json -Depth 12), (New-Object Text.UTF8Encoding $false))
Shot 'settings-search' @{ MANAGEBIM_TEST_OPEN_SETTINGS = '1'; MANAGEBIM_TEST_SETTINGS_SEARCH = 'workspace' }
} finally {
    $env:APPDATA = $savedAppData
    Remove-Item Env:\MANAGEBIM_SCREENSHOT, Env:\MANAGEBIM_SCREENSHOT_SECS, Env:\MANAGEBIM_TEST_OPEN_SETTINGS, Env:\MANAGEBIM_TEST_SETTINGS_SEARCH -ErrorAction SilentlyContinue
}

Write-Host "UI smoke test passed - screenshots in $Out"