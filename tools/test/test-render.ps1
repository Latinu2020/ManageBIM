<#
.SYNOPSIS
  Final render smoke test above 2K: ManageBIM opens the sample models (temporary profile), renders
  them WITH materials at the requested size (MANAGEBIM_TEST_WINDOW=render), saves the PNG and exits.
  Fails when the render does not finish within the time limit or the PNG is missing / wrong size.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\test-render.ps1
  powershell -ExecutionPolicy Bypass -File tools\test-render.ps1 -Size 3840x2160 -Samples 64 -MaxSec 60
#>
param(
    [string]$Exe = (Join-Path (Split-Path -Parent (Split-Path -Parent $PSScriptRoot)) 'target\release\ManageBIM.exe'),
    [string]$Out = (Join-Path $env:TEMP 'bim-render-test'),
    [string]$Size = '3840x2160',
    [int]$Samples = 32,
    # the whole run, including start-up and model loading
    [int]$MaxSec = 120
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not (Test-Path $Exe)) { throw "Executable not found: $Exe" }
Remove-Item -Recurse -Force $Out -ErrorAction SilentlyContinue
$cfg = Join-Path $Out 'profile\AppData\Roaming\ManageBIM'
New-Item -ItemType Directory -Force $cfg | Out-Null
[IO.File]::WriteAllText((Join-Path $cfg 'settings.json'), '{"first_run": false, "recent": []}')
$png = Join-Path $Out "render_$Size.png"
$err = Join-Path $Out 'stderr.txt'

$saved = $env:APPDATA
$env:APPDATA = Join-Path $Out 'profile\AppData\Roaming'
$env:MANAGEBIM_TEST_WINDOW = 'render'
$env:MANAGEBIM_TEST_RENDER = "${Size}x$Samples"
$env:MANAGEBIM_TEST_RENDER_OUT = $png
$t0 = Get-Date
try {
    $models = @('samples\Block_A_Architecture_Structure.ifc', 'samples\Block_A_MEP.ifc') | ForEach-Object { "`"$(Join-Path $root $_)`"" }
    $p = Start-Process -FilePath $Exe -ArgumentList $models -PassThru -RedirectStandardError $err
    if (-not $p.WaitForExit($MaxSec * 1000)) { $p.Kill(); throw "Render $Size did not finish in $MaxSec s" }
} finally {
    $env:APPDATA = $saved
    Remove-Item Env:\MANAGEBIM_TEST_WINDOW, Env:\MANAGEBIM_TEST_RENDER, Env:\MANAGEBIM_TEST_RENDER_OUT -ErrorAction SilentlyContinue
}
$secs = ((Get-Date) - $t0).TotalSeconds
$line = Select-String -Path $err -Pattern 'render test' | Select-Object -Last 1
if (-not (Test-Path $png)) { throw "No PNG written ($($line.Line))" }
Add-Type -AssemblyName System.Drawing
$img = [Drawing.Image]::FromFile($png)
$wh = "$($img.Width)x$($img.Height)"
$img.Dispose()
if ($wh -ne $Size) { throw "PNG is $wh, expected $Size" }
"$($line.Line)  (whole run $([int]$secs) s)"
"PASS - $Size render with materials finished and saved: $png"
