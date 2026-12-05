<#
.SYNOPSIS
  Applies the recommended ManageBIM settings to THIS machine (a backup is made first).
  Use it after installing on a new computer, so the texture size is the one that keeps the
  application fast and lets every material load.
  The settings live in %APPDATA%\ManageBIM\settings.json and are NOT in git (they are per machine),
  which is why this script exists.
.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\set-recommended-settings.ps1
  powershell -ExecutionPolicy Bypass -File tools\set-recommended-settings.ps1 -TexRes 3   # 4K
#>
param(
    ## 0=512 1=1K 2=2K 3=4K 4=8K
    [ValidateRange(0, 4)][int]$TexRes = 2
)
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:APPDATA 'ManageBIM'
$path = Join-Path $dir 'settings.json'
if (-not (Test-Path $path)) {
    Write-Host "No settings file yet: $path"
    Write-Host 'Start ManageBIM once (it creates the file), close it, then run this script again.'
    exit 1
}
Copy-Item $path "$path.bak" -Force
$j = Get-Content $path -Raw | ConvertFrom-Json
$j.tex_res = $TexRes
[IO.File]::WriteAllText($path, ($j | ConvertTo-Json -Depth 20), (New-Object Text.UTF8Encoding $false))
$px = @(512, 1024, 2048, 4096, 8192)[$TexRes]
"Texture size set to $px px (tier $TexRes)."
"Backup of the previous settings: $path.bak"
'Start ManageBIM again to use it.'
