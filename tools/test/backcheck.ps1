<#
.SYNOPSIS
  Pre-build backcheck (fast, deterministic): refuses to continue if the working tree
  has regression signals — failing tests, clippy warnings, version drift between
  files, uncommitted changes, or missing verification scripts. Run it BEFORE building
  the release / installer.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\test\backcheck.ps1
  powershell -ExecutionPolicy Bypass -File tools\test\backcheck.ps1 -SkipTests
#>
[CmdletBinding()]
param([switch]$SkipTests)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $root
$fail = @()
function Check([string]$name, [scriptblock]$test) {
    try {
        $r = & $test
        # $script: scope - a plain `$fail +=` inside a function only changes a local copy,
        # so failures were never counted and the backcheck always passed
        if ($r -eq $false) { $script:fail += $name; Write-Host "FAIL  $name" -ForegroundColor Red }
        else { Write-Host "OK    $name" -ForegroundColor Green }
    } catch {
        $script:fail += $name
        Write-Host "FAIL  $name - $_" -ForegroundColor Red
    }
}

Write-Host "`n==> Backcheck (pre-build / pre-installer)" -ForegroundColor Cyan

# 1. version consistency across all files that must agree
Check 'version consistency (Cargo, setup, install.ps1)' {
    $v = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
    $s = (Select-String -Path (Join-Path $root 'installers\setup\Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
    $ip = Get-Content (Join-Path $root 'installers\user\install.ps1') -Raw
$im = [regex]::Match($ip, '\$version\s*=\s*''([^'']+)''')
$i = if ($im.Success) { $im.Groups[1].Value } else { 'MISSING' }
    Write-Host "      version=$v setup=$s installer=$i"
    ($v -eq $s) -and ($v -eq $i)
}

# 1b. Cargo.lock files must carry the same version (they lagged one release behind
#     when the version was bumped and committed before cargo rewrote the lock files)
Check 'Cargo.lock versions match Cargo.toml' {
    $v = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
    $ok = $true
    foreach ($p in @(@('Cargo.lock','bimrust'), @('installers\setup\Cargo.lock', $null))) {
        $lock = Get-Content (Join-Path $root $p[0]) -Raw
        $pkg = $p[1]
        if (-not $pkg) {
            $pkg = (Select-String -Path (Join-Path $root 'installers\setup\Cargo.toml') -Pattern '^name = "(.+)"').Matches[0].Groups[1].Value
        }
        $m = [regex]::Match($lock, "name = ""$([regex]::Escape($pkg))""\r?\nversion = ""([^""]+)""")
        $lv = if ($m.Success) { $m.Groups[1].Value } else { 'MISSING' }
        Write-Host "      $($p[0]): $pkg=$lv"
        if ($lv -ne $v) { $ok = $false }
    }
    $ok
}

# 2. required verification scripts exist and are wired into verify-release
Check 'verification scripts present' {
    $need = @('tools\verify-release.ps1','tools\test\test-mcp.ps1','tools\test\test-raytrace.ps1','tools\test\test-ui.ps1','tools\test\test-dashboard.ps1','tools\test\test-render.ps1','tools\test\backcheck.ps1')
    $missing = $need | Where-Object { -not (Test-Path (Join-Path $root $_)) }
    if ($missing) { Write-Host "      missing: $($missing -join ', ')" }
    -not $missing
}

Check 'verify-release wires all smoke tests' {
    $v = Get-Content (Join-Path $root 'tools\verify-release.ps1') -Raw
    $all = @('backcheck.ps1','test-raytrace.ps1','test-mcp.ps1','test-ui.ps1','test-dashboard.ps1','test-render.ps1','--check')
    $missing = $all | Where-Object { $v -notlike "*$_*" }
    if ($missing) { Write-Host "      not wired: $($missing -join ', ')" }
    -not $missing
}

# 3. version string present in docs (release notes updated)
Check 'CHANGELOG has the current version' {
    $v = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
    $c = Get-Content (Join-Path $root 'CHANGELOG.md') -Raw
    $c -match "##\s*$([regex]::Escape($v))"
}

# 4. clean working tree — warning only (local dev may have uncommitted work;
#    CI always runs from a clean checkout)
$s = & git status --porcelain
if ($s) {
    Write-Host "WARN  working tree has uncommitted changes (commit before publishing)" -ForegroundColor Yellow
    $s | ForEach-Object { Write-Host "        $_" }
} else {
    Write-Host "OK    working tree clean" -ForegroundColor Green
}

# 5. tests + clippy baseline
if (-not $SkipTests) {
    Check 'cargo test (lib + integration, test profile without LTO)' {
        # cmd /c: cargo's progress lines ("Compiling ...") go to stderr, which PowerShell would turn into an error
        cmd /c "cargo test 2>&1" | Out-Null
        $LASTEXITCODE -eq 0
    }
}
Check 'clippy baseline (0 warnings)' {
    # use cmd /c so cargo's stderr ("Finished ...") is not wrapped by PowerShell's
    # NativeCommandError, which would look like a failure
    $out = cmd /c "cargo clippy --all-targets 2>&1"
    $code = $LASTEXITCODE
    # build-script notices ("warning: bimrust@x.y.z: OpenCascade not found ...") are not lint warnings
    $warns = @($out | Where-Object { ($_ -match '^warning:' -and $_ -notmatch '^warning: [\w-]+@[\d.]+:') -or $_ -match 'generated \d+ warnings?' -or $_ -match '^error' })
    if ($code -ne 0 -or $warns.Count -gt 0) { $out | ForEach-Object { Write-Host "      $_" }; return $false }
    $true
}

Write-Host ''
if ($fail.Count -gt 0) {
    Write-Host "BACKCHECK FAILED: $($fail.Count) check(s): $($fail -join ', ')" -ForegroundColor Red
    exit 1
}
Write-Host 'BACKCHECK PASSED - safe to build the release and installer' -ForegroundColor Green
