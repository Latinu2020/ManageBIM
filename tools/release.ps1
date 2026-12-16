# Publishes a ManageBIM release: checks everything first, then creates the tag v<version> and pushes it.
# GitHub (.github/workflows/ci.yml) builds the installer and the packages and publishes the Release.
#
#   powershell -ExecutionPolicy Bypass -File tools\release.ps1             # checks only, changes nothing on GitHub
#   powershell -ExecutionPolicy Bypass -File tools\release.ps1 -Publish    # checks, then tag + push
#
# The version comes from Cargo.toml. -SkipClippy leaves out the slowest check; -SkipDeps leaves out cargo deny / audit
# (they need cargo-deny and cargo-audit installed, and the internet for the advisory database).
# -SkipReference leaves out the reference models (tests/reference/README.md; they run only where the folder exists).
param([switch]$Publish, [switch]$SkipClippy, [switch]$SkipDeps, [switch]$SkipReference)

$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$problems = @()

function Test-Step([bool]$ok, [string]$what, [string]$fix) {
    if ($ok) { Write-Host "  OK    $what" -ForegroundColor Green }
    else {
        Write-Host "  FAIL  $what" -ForegroundColor Red
        Write-Host "        $fix"
        $script:problems += $what
    }
}

$m = Select-String -Path Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1
if (-not $m) { Write-Host 'No version in Cargo.toml' -ForegroundColor Red; exit 1 }
$version = $m.Matches[0].Groups[1].Value
$tag = "v$version"
$v = [regex]::Escape($version)
Write-Host "ManageBIM $version  (tag $tag)`n"

# ---- the version is the same everywhere and the release notes exist
Test-Step ([bool](Select-String -Path installers\setup\Cargo.toml -Pattern "^version = `"$v`"")) `
    'installers\setup\Cargo.toml has the same version' "set version = `"$version`""
Test-Step ([bool](Select-String -Path installers\user\install.ps1 -Pattern "^\`$version = '$v'")) `
    'installers\user\install.ps1 has the same version' "set `$version = '$version'"
Test-Step ([bool](Select-String -Path CHANGELOG.md -Pattern "^## $v( |$)")) `
    "CHANGELOG.md has a '## $version' section" 'add it: it becomes the release notes'

# ---- git: a clean, up to date main and a free tag
$branch = git rev-parse --abbrev-ref HEAD
Test-Step ($branch -eq 'main') "on branch main (now: $branch)" 'merge the work into main first, then: git switch main'
Test-Step (-not (git status --porcelain)) 'no uncommitted changes' 'commit or stash them (git status)'
git fetch --quiet --tags origin
if ($LASTEXITCODE -ne 0) {
    Test-Step $false 'GitHub is reachable' 'git fetch failed: check the connection / sign-in'
} else {
    $behind = git rev-list --count HEAD..origin/main
    Test-Step ($behind -eq '0') "nothing on origin/main is missing here ($behind commit(s) behind)" 'git pull'
    $local = git tag --list $tag
    $remote = git ls-remote --tags origin "refs/tags/$tag"
    Test-Step (-not $local -and -not $remote) "tag $tag is free" 'this version is already tagged: raise the version'
}

# ---- the same quality gate as CI (limited to 4 cores, low priority, so the computer stays usable)
# Git's own bash: "bash" on the PATH can be WSL
# git.exe can sit in cmd\, bin\, mingw64\bin or ucrt64\bin: go up until a bin\bash.exe is found
$bash = $null
$dir = Split-Path (Get-Command git).Source -Parent
for ($i = 0; $i -lt 4 -and $dir; $i++) {
    $cand = Join-Path $dir 'bin\bash.exe'
    if (Test-Path $cand) { $bash = $cand; break }
    $dir = Split-Path $dir -Parent
}
if (-not $bash) { $bash = Join-Path (Split-Path (Split-Path (Get-Command git).Source -Parent) -Parent) 'bin\bash.exe' }
if (-not (Test-Path $bash)) {
    Test-Step $false 'Git Bash found' "not at $bash - install Git for Windows"
} else {
    (Get-Process -Id $PID).PriorityClass = 'BelowNormal'
    $env:CARGO_BUILD_JOBS = '4'
    $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
    if ($SkipClippy) { $env:QUALITY_FMT_ONLY = '1' }
    # base = the previous release, so every file added since then is checked
    $base = git describe --tags --abbrev=0 --match 'v*' 2>$null
    & $bash packaging/ci/quality.sh "$base"
    $quality = $LASTEXITCODE
    Remove-Item Env:QUALITY_FMT_ONLY -ErrorAction SilentlyContinue
    Remove-Item clippy.log -ErrorAction SilentlyContinue
    $name = 'clippy and rustfmt'
    if ($SkipClippy) { $name = 'rustfmt (clippy skipped)' }
    Test-Step ($quality -eq 0) $name 'see the messages above'
}

# ---- reference models: the same elements / points, and no slower or hungrier than the baseline
$refDir = $env:MB_REFERENCE_DIR
if (-not $refDir) { $refDir = Join-Path $env:USERPROFILE 'Documents\Sample' }
if ($SkipReference -or -not (Test-Path $refDir)) {
    Write-Host '  skip  reference models' -ForegroundColor Yellow
} else {
    cargo test --test reference_models -- --ignored --nocapture reference_models
    Test-Step ($LASTEXITCODE -eq 0) 'reference models' 'see the table above (tests/reference/README.md)'
}

# ---- dependencies: advisories, licences, sources (cargo-deny) and known vulnerabilities (cargo-audit)
# warnings (unmaintained or yanked crates, duplicate versions) do not stop a release; errors do
if ($SkipDeps) {
    Write-Host '  skip  dependency checks (-SkipDeps)' -ForegroundColor Yellow
} else {
    $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
    foreach ($tool in @(@{ cmd = 'deny'; args = @('check'); name = 'cargo deny (advisories, licences, sources)' },
                        @{ cmd = 'audit'; args = @(); name = 'cargo audit (known vulnerabilities)' })) {
        cargo $tool.cmd --version 2>$null | Out-Null
        if ($LASTEXITCODE -ne 0) {
            Test-Step $false $tool.name "not installed: cargo install cargo-$($tool.cmd) --locked  (or -SkipDeps)"
            continue
        }
        cargo $tool.cmd @($tool.args) 2>$null | Out-Null
        Test-Step ($LASTEXITCODE -eq 0) $tool.name "run it for the details: cargo $($tool.cmd) $($tool.args -join ' ')"
    }
}

Write-Host ''
if ($problems.Count) {
    Write-Host "$($problems.Count) problem(s). Nothing was tagged or pushed." -ForegroundColor Red
    exit 1
}
if (-not $Publish) {
    Write-Host "All checks passed. To publish: powershell -ExecutionPolicy Bypass -File tools\release.ps1 -Publish"
    exit 0
}

git tag -a $tag -m "ManageBIM $version"
if ($LASTEXITCODE -ne 0) { exit 1 }
# --atomic: main and the tag arrive together or not at all
git push --atomic origin main $tag
if ($LASTEXITCODE -ne 0) {
    git tag -d $tag | Out-Null
    Write-Host 'Push failed. The local tag was removed; nothing was published.' -ForegroundColor Red
    exit 1
}
Write-Host "`n$tag pushed. GitHub now builds and publishes it (about an hour):"
Write-Host '  https://github.com/Latinu2020/ManageBIM/actions'
Write-Host '  https://github.com/Latinu2020/ManageBIM/releases'
