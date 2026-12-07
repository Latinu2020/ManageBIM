<#
.SYNOPSIS
  Dashboard report smoke test: ManageBIM opens the two sample models (temporary profile - your
  settings are not touched), runs the first clash test, exports the Dashboard PDF with its clash
  images (MANAGEBIM_TEST_WINDOW=dashboard-export) and exits. The test then checks every clash image:
  the two clashing elements (red A / green B) must be clearly visible, i.e. the camera framed the
  clash and nothing stood in front of it.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\test-dashboard.ps1
#>
param(
    [string]$Exe = (Join-Path (Split-Path -Parent (Split-Path -Parent $PSScriptRoot)) 'target\release\ManageBIM.exe'),
    [string]$Out = (Join-Path $env:TEMP 'bim-dashboard-test'),
    [int]$TimeoutSec = 240,
    # share of the image that must be clash colour (A red + B green); a far / hidden clash is ~0.1 %
    [double]$MinCoverage = 0.01,
    # a filtered report, e.g. 'status=New,Active;severity=Critical' (the Dashboard filter): only those clashes get a sheet
    [string]$Filter = ''
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not (Test-Path $Exe)) { throw "Executable not found: $Exe" }
Remove-Item -Recurse -Force $Out -ErrorAction SilentlyContinue
$cfg = Join-Path $Out 'profile\AppData\Roaming\ManageBIM'
New-Item -ItemType Directory -Force $cfg | Out-Null
[IO.File]::WriteAllText((Join-Path $cfg 'settings.json'), '{"first_run": false, "recent": []}')
$pdf = Join-Path $Out 'dashboard.pdf'

$saved = @{ APPDATA = $env:APPDATA }
$env:APPDATA = Join-Path $Out 'profile\AppData\Roaming'
$env:MANAGEBIM_TEST_WINDOW = 'dashboard-export'
$env:MANAGEBIM_TEST_DASH_OUT = $pdf
if ($Filter) { $env:MANAGEBIM_TEST_DASH_FILTER = $Filter }
try {
    $models = @('samples\Block_A_Architecture_Structure.ifc', 'samples\Block_A_MEP.ifc') | ForEach-Object { Join-Path $root $_ }
    $p = Start-Process -FilePath $Exe -ArgumentList ($models | ForEach-Object { "`"$_`"" }) -PassThru -RedirectStandardError (Join-Path $Out 'stderr.txt')
    if (-not $p.WaitForExit($TimeoutSec * 1000)) { $p.Kill(); throw "Dashboard export did not finish in $TimeoutSec s" }
} finally {
    $env:APPDATA = $saved.APPDATA
    Remove-Item Env:\MANAGEBIM_TEST_WINDOW, Env:\MANAGEBIM_TEST_DASH_OUT, Env:\MANAGEBIM_TEST_DASH_FILTER -ErrorAction SilentlyContinue
}
if (-not (Test-Path $pdf) -or (Get-Item $pdf).Length -lt 10000) { throw "No dashboard PDF: $pdf" }
$imgs = Get-ChildItem (Join-Path $Out 'dashboard.images') -Filter *.jpg -ErrorAction SilentlyContinue
if (-not $imgs) { throw 'The export produced no clash images' }

# clash colour coverage of every image (red A or green B, as Clash Detective draws them)
Add-Type -AssemblyName System.Drawing
$bad = @()
foreach ($f in $imgs) {
    $bmp = [Drawing.Bitmap]::FromFile($f.FullName)
    $hit = 0; $n = 0
    for ($y = 0; $y -lt $bmp.Height; $y += 4) {
        for ($x = 0; $x -lt $bmp.Width; $x += 4) {
            $c = $bmp.GetPixel($x, $y); $n++
            $red = $c.R -gt 120 -and $c.R -gt $c.G * 1.6 -and $c.R -gt $c.B * 1.6
            $green = $c.G -gt 100 -and $c.G -gt $c.R * 1.4 -and $c.G -gt $c.B * 1.3
            if ($red -or $green) { $hit++ }
        }
    }
    $bmp.Dispose()
    $cov = $hit / [Math]::Max($n, 1)
    if ($cov -lt $MinCoverage) { $bad += ('{0} ({1:P1})' -f $f.Name, $cov) }
}
# every capture is in the PDF, byte for byte (the report carries the pictures that were taken, none missing or swapped)
$pdfText = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($pdf))
$missing = @()
foreach ($f in $imgs) {
    $jpg = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($f.FullName))
    if (-not $pdfText.Contains($jpg)) { $missing += $f.Name }
}
if ($Filter) {
    if (-not $pdfText.Contains('Filtered view:')) { throw 'The filtered report does not say what it is filtered by' }
}
"Dashboard: $((Get-Item $pdf).Length) bytes, $($imgs.Count) clash images" + $(if ($Filter) { " (filter: $Filter)" } else { '' })
if ($missing) { throw "Picture(s) not found in the PDF: $($missing -join ', ')" }
if ($bad) { throw "Clash not visible in $($bad.Count) image(s): $($bad -join ', ')" }
"PASS - every clash image shows the clashing elements (>= $('{0:P0}' -f $MinCoverage) of the frame) and is in the PDF"
