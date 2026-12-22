<#
.SYNOPSIS
  Coverage-guided fuzzing of the file readers (nightly + cargo-fuzz, not part of the normal CI).
  Corpus and crashes stay in fuzz\corpus / fuzz\artifacts (git-ignored).

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\test\fuzz.ps1 -Target hdri -Seconds 120
#>
param(
    [ValidateSet('hdri', 'bimc', 'las', 'all')]
    [string]$Target = 'all',
    [int]$Seconds = 300
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location (Join-Path $root 'fuzz')

if (-not (Get-Command cargo-fuzz -ErrorAction SilentlyContinue)) {
    throw 'cargo-fuzz is missing. Install it with: cargo install cargo-fuzz'
}
$toolchain = (& rustc +nightly --version 2>$null)
if (-not $toolchain) {
    throw 'The nightly toolchain is missing. Install it with: rustup toolchain install nightly'
}
"Using $toolchain"

# The ASAN runtime (clang_rt.asan_dynamic-x86_64.dll) ships with Visual Studio; without it on PATH the
# fuzz target exits with 0xc0000135 (DLL not found) before it fuzzes anything.
if ($IsWindows -or $env:OS -eq 'Windows_NT') {
    $asan = Get-ChildItem 'C:\Program Files*\Microsoft Visual Studio' -Recurse -Filter 'clang_rt.asan_dynamic-x86_64.dll' -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match 'Hostx64[\\/]x64' } | Select-Object -First 1
    if ($asan) { $env:PATH = "$($asan.DirectoryName);$env:PATH" }
    else { Write-Warning 'clang_rt.asan_dynamic-x86_64.dll not found: install "C++ AddressSanitizer" in the Visual Studio installer.' }
}

$targets = if ($Target -eq 'all') { @('hdri', 'bimc', 'las') } else { @($Target) }
foreach ($t in $targets) {
    Write-Host "`n==> fuzzing $t for $Seconds s" -ForegroundColor Cyan
    & cargo +nightly fuzz run $t -- `"-max_total_time=$Seconds`" -rss_limit_mb=4096
    if ($LASTEXITCODE -ne 0) { throw "cargo-fuzz found a crash in $t (see fuzz\artifacts)" }
}
