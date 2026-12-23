<#
.SYNOPSIS
  Prepares a clone for development; run it once. Enables the pre-push hook in .githooks and changes only
  this clone's git configuration.

.PARAMETER Runtimes
  Also downloads Open Image Denoise and Mesa (about 120 MB) into tools\third_party, needed by make-setup.ps1.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\setup-dev.ps1
  powershell -ExecutionPolicy Bypass -File tools\setup-dev.ps1 -Runtimes
#>
[CmdletBinding()]
param([switch]$Runtimes)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

$current = & git -C $root config --get core.hooksPath
if ($current -and $current -ne '.githooks') {
    throw "core.hooksPath is already set to '$current'; nothing was changed. To use the hooks of this repository: git config core.hooksPath .githooks"
}
& git -C $root config core.hooksPath .githooks
if ($LASTEXITCODE -ne 0) { throw 'git config failed' }
Write-Host 'pre-push hook enabled (undo: git config --unset core.hooksPath)' -ForegroundColor Green
if (-not (Get-Command rustfmt -ErrorAction SilentlyContinue)) {
    Write-Warning 'rustfmt not found: the hook skips its check until Rust is installed (https://rustup.rs)'
}

if ($Runtimes) {
    & (Join-Path $PSScriptRoot 'deps\get-oidn.ps1')
    & (Join-Path $PSScriptRoot 'deps\get-mesa.ps1')
}
