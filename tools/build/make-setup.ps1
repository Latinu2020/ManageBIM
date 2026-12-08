<#
.SYNOPSIS
  Builds ManageBIM-Setup.exe: ONE single file with the application, OpenCascade, the samples and the add-ins
  (Revit, AutoCAD / Plant 3D, Navisworks). Per-user install, no administrator rights.

.DESCRIPTION
  -RequireComplete turns a missing optional component into an error instead of a warning: use it for
  official releases, so a setup that lacks the OCCT runtime, the PBR library, OIDN, Mesa or an add-in
  is never produced silently. The payload DLLs must be built by the C# scripts before the add-in
  installer .exe files are compiled (build.rs embeds them at compile time).

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\build\make-setup.ps1
  powershell -ExecutionPolicy Bypass -File tools\build\make-setup.ps1 -RequireComplete -Out D:\Kit
#>
param(
    [string]$Out = (Join-Path $env:USERPROFILE 'Downloads'),
    [switch]$RequireComplete
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Out | Out-Null
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$rel = Join-Path $root 'target\release'
$pkg = Join-Path $root 'target\setup-package'
if (-not (Test-Path (Join-Path $rel 'ManageBIM.exe'))) { throw 'Build first: cargo build --release' }

$components = [ordered]@{}
function Have([string]$name) { $script:components[$name] = 'OK' }
function Missing([string]$name, [string]$hint) {
    $script:components[$name] = 'MISSING'
    $msg = "$name missing ($hint)"
    if ($RequireComplete) { throw "Incomplete installer: $msg" }
    Write-Warning "$msg - the installer will not contain it."
}

# ------------------------------------------------ the package (the same structure as the backup: install.ps1 + ManageBIM\)
if (Test-Path $pkg) { Remove-Item $pkg -Recurse -Force }
$app = Join-Path $pkg 'ManageBIM'
New-Item -ItemType Directory -Force $app, (Join-Path $app 'AddIns'), (Join-Path $app 'docs') | Out-Null
# install.ps1 with this version: Settings > Apps and the wizard ("installed: x.y.z") read it
$ver = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$ps = (Get-Content (Join-Path $root 'installers\user\install.ps1') -Raw) -replace "(?m)^`$version = '[^']*'", "`$version = '$ver'"
[IO.File]::WriteAllText((Join-Path $pkg 'install.ps1'), $ps, (New-Object Text.UTF8Encoding $true))
Copy-Item (Join-Path $rel 'ManageBIM.exe'), (Join-Path $rel 'bimc-convert.exe') $app
Have 'Application (ManageBIM.exe, bimc-convert.exe)'
if (Test-Path (Join-Path $rel 'occt\mbocct.dll')) {
    Copy-Item (Join-Path $rel 'occt') (Join-Path $app 'occt') -Recurse
    Have 'OpenCascade runtime (STEP / IGES / FCStd / DWG solids)'
} else { Missing 'OpenCascade runtime' 'run tools\build\build-occt.ps1, then rebuild' }
# Intel Open Image Denoise (Render › Denoise) - tools\deps\get-oidn.ps1 downloads it into tools\third_party\oidn
$oidn = Join-Path $root 'tools\third_party\oidn'
if (Test-Path (Join-Path $oidn 'OpenImageDenoise.dll')) {
    Copy-Item $oidn (Join-Path $app 'oidn') -Recurse
    Have 'Intel OIDN (render denoise)'
} else { Missing 'Intel OIDN' 'run tools\deps\get-oidn.ps1' }
# the default PBR library (ambientCG scanned materials, CC0) - cargo run --release --bin fetch_pro_library
$pbr = Join-Path $root 'third_party\pbr-library'
if (Test-Path (Join-Path $pbr 'library.bimmat')) {
    Copy-Item $pbr (Join-Path $app 'materials') -Recurse
    Have 'PBR library (ambientCG scanned materials)'
} else { Missing 'PBR library' 'run cargo run --release --bin fetch_pro_library' }
# Visual C++ runtime next to ManageBIM.exe (app-local, allowed by Microsoft's redistribution terms): Open Image
# Denoise / TBB need it; the Rust programs carry their own C runtime (.cargo\config.toml, crt-static), so a clean
# Windows needs no Visual C++ Redistributable.
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$crt = $null
if (Test-Path $vswhere) {
    foreach ($vs in (& $vswhere -all -products * -property installationPath)) {
        $c = Get-ChildItem (Join-Path $vs 'VC\Redist\MSVC') -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending |
            ForEach-Object { Get-ChildItem (Join-Path $_.FullName 'x64') -Directory -Filter 'Microsoft.VC14*.CRT' -ErrorAction SilentlyContinue } | Select-Object -First 1
        if ($c) { $crt = $c.FullName; break }
    }
}
if ($crt) {
    Get-ChildItem $crt -Filter '*.dll' | Where-Object { $_.Name -match '^(vcruntime140(_1)?|msvcp140(_1|_2|_atomic_wait|_codecvt_ids)?|concrt140)\.dll$' } | Copy-Item -Destination $app
    Have 'Visual C++ runtime (app-local)'
} else { Missing 'Visual C++ runtime' 'install the Visual Studio Build Tools with C++' }
# Mesa software OpenGL (llvmpipe) for PCs without OpenGL 3.3 - tools\deps\get-mesa.ps1 downloads it into tools\third_party\mesa
$mesa = Join-Path $root 'tools\third_party\mesa'
if (Test-Path (Join-Path $mesa 'opengl32.dll')) {
    Copy-Item $mesa (Join-Path $app 'mesa') -Recurse
    Have 'Mesa llvmpipe (software OpenGL)'
} else { Missing 'Mesa llvmpipe' 'run tools\deps\get-mesa.ps1' }
# The add-in installers embed the DLLs produced by the C# scripts at compile time (build.rs). Check both the
# .exe and the payload, and refuse a stale .exe in -RequireComplete mode.
$payloads = @(
    @{ Name = 'Revit add-in'; Dir = 'revit'; Pattern = 'ManageBIM.RevitExporter.*.dll'; Hint = 'run revit-addin\build.ps1' },
    @{ Name = 'AutoCAD / Plant 3D add-in'; Dir = 'acad'; Pattern = 'ManageBIM.AcadExporter.*.dll'; Hint = 'run acad-addin\build.ps1' },
    @{ Name = 'Navisworks add-in'; Dir = 'navisworks'; Pattern = 'ManageBIM.NwExporter.dll'; Hint = 'run navis-addin\build.ps1' }
)
foreach ($p in $payloads) {
    $dlls = @(Get-ChildItem (Join-Path $root "installers\payload\$($p.Dir)") -Recurse -Filter $p.Pattern -ErrorAction SilentlyContinue)
    if (-not $dlls) { Missing "$($p.Name) DLL payload" $p.Hint } else { Have "$($p.Name) DLL payload ($($dlls.Count))" }
}
foreach ($n in 'ManageBIM-Revit-AddIn', 'ManageBIM-AutoCAD-AddIn', 'ManageBIM-Navisworks-AddIn') {
    $f = Join-Path $rel "$n.exe"
    if (-not (Test-Path $f)) { Missing "$n.exe" 'rebuild with cargo build --release --features addins'; continue }
    $newest = @(Get-ChildItem (Join-Path $root 'installers\payload') -Recurse -Filter '*.dll' -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -like '*revit*' -or $_.FullName -like '*acad*' -or $_.FullName -like '*navisworks*' } |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1)
    if ($newest -and (Get-Item $f).LastWriteTime -lt $newest.LastWriteTime) {
        Missing "$n.exe" 'older than the add-in DLLs - rebuild with cargo build --release --features addins'
        continue
    }
    Copy-Item $f (Join-Path $app 'AddIns')
    Have "$n.exe"
}
Copy-Item (Join-Path $root 'installers\AddIns-README.txt') (Join-Path $app 'AddIns\README.txt') -ErrorAction SilentlyContinue
$nbin = Join-Path $root 'navis-addin\bin\nwd2bimc.exe'
if (Test-Path $nbin) {
    $nd = Join-Path $app 'AddIns\Navisworks'
    New-Item -ItemType Directory -Force $nd | Out-Null
    Copy-Item $nbin $nd
    Copy-Item (Join-Path $root 'navis-addin\README.md') $nd -ErrorAction SilentlyContinue
    Have 'nwd2bimc.exe (Navisworks converter)'
} else { Missing 'nwd2bimc.exe' 'run navis-addin\build.ps1' }
if (Test-Path (Join-Path $root 'samples')) { Copy-Item (Join-Path $root 'samples') (Join-Path $app 'examples') -Recurse }
# the example scripts (Rhai) - the console installs them from here into the scripts folder
$exScripts = Join-Path $root 'examples\scripts'
if (Test-Path $exScripts) {
    New-Item -ItemType Directory -Force (Join-Path $app 'examples\scripts') | Out-Null
    Copy-Item (Join-Path $exScripts '*.rhai') (Join-Path $app 'examples\scripts') -Force
}
Copy-Item (Join-Path $root 'README.md'), (Join-Path $root 'BIMC_FORMAT.md'), (Join-Path $root 'CHANGELOG.md'), (Join-Path $root 'THIRD_PARTY.md') (Join-Path $app 'docs')
$size = (Get-ChildItem $pkg -Recurse -File | Measure-Object Length -Sum).Sum

# ------------------------------------------------ the installer (compressed payload embedded in the exe)
Write-Host ("Package: {0:N1} MB -> compressing into ManageBIM-Setup.exe" -f ($size / 1MB))
$env:MB_PACKAGE_DIR = $pkg
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
& cargo build --release --manifest-path (Join-Path $root 'installers\setup\Cargo.toml') --target-dir (Join-Path $root 'target\setup')
if ($LASTEXITCODE -ne 0) { throw 'Setup build failed' }
$dst = Join-Path $Out "ManageBIM-Setup-$ver.exe"
Copy-Item (Join-Path $root 'target\setup\release\ManageBIM-Setup.exe') $dst -Force
# the checksum next to the installer, in sha256sum format: publish it with the installer on the release page,
# the in-app updater does not install a downloaded setup without it. The name in the .sha256 line is the installer
# the release ships ("ManageBIM-Setup-<v>.exe"), so `sha256sum -c` finds it even if the file was renamed locally.
$hash = (Get-FileHash $dst -Algorithm SHA256).Hash.ToLowerInvariant()
$releaseName = "ManageBIM-Setup-$ver.exe"
[IO.File]::WriteAllText("$dst.sha256", "$hash  $releaseName`n", (New-Object Text.UTF8Encoding $false))

Write-Host "`n==> Components in the package" -ForegroundColor Cyan
foreach ($k in $components.Keys) {
    $c = if ($components[$k] -eq 'OK') { 'Green' } else { 'Red' }
    Write-Host ('   {0,-56} {1}' -f $k, $components[$k]) -ForegroundColor $c
}
Write-Host ("`nSetup: {0}  ({1:N1} MB)" -f $dst, ((Get-Item $dst).Length / 1MB)) -ForegroundColor Green
