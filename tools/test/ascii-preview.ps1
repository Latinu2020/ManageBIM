<#
.SYNOPSIS
  Prints a PNG as a coarse character map, so the layout of a window can be inspected
  without opening the image (brightness -> " .:-=+*#%@").
.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\ascii-preview.ps1 -Path C:\temp\clashmap.png -Cols 150
#>
param(
    [Parameter(Mandatory)][string]$Path,
    [int]$Cols = 150,
    [int]$Rows = 60,
    ## optional crop (pixels of the source image)
    [int]$X = 0,
    [int]$Y = 0,
    [int]$W = 0,
    [int]$H = 0
)
Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Bitmap]::new($Path)
if ($W -gt 0 -and $H -gt 0) {
    $bmp = [System.Drawing.Bitmap]::new($W, $H)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.DrawImage($src, [System.Drawing.Rectangle]::new(0, 0, $W, $H), [System.Drawing.Rectangle]::new($X, $Y, $W, $H), [System.Drawing.GraphicsUnit]::Pixel)
    $g.Dispose()
    $src.Dispose()
} else {
    $bmp = $src
}
$ramp = ' .:-=+*#%@'
$cw = $bmp.Width / $Cols
$ch = $bmp.Height / $Rows
$sb = [System.Text.StringBuilder]::new()
for ($r = 0; $r -lt $Rows; $r++) {
    for ($c = 0; $c -lt $Cols; $c++) {
        $x = [int]($c * $cw); $y = [int]($r * $ch)
        $x = [Math]::Min($x, $bmp.Width - 1); $y = [Math]::Min($y, $bmp.Height - 1)
        $p = $bmp.GetPixel($x, $y)
        $lum = (0.299 * $p.R + 0.587 * $p.G + 0.114 * $p.B) / 255.0
        $i = [int][Math]::Min($ramp.Length - 1, [Math]::Floor($lum * $ramp.Length))
        [void]$sb.Append($ramp[$i])
    }
    [void]$sb.AppendLine()
}
$bmp.Dispose()
$sb.ToString()
