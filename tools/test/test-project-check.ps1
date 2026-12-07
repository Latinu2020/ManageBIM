<#
.SYNOPSIS
  Verifies a real project through MCP on a separate instance with a temporary profile:
  opens the project, runs the clash tests and reports the texture / material errors.
  Also measures how long the model + materials take to be ready.
.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\test-project-check.ps1 -Project "$env:USERPROFILE\Documents\project.bimr"
#>
param(
    [string]$Exe = (Join-Path (Split-Path -Parent (Split-Path -Parent $PSScriptRoot)) 'target\release\ManageBIM.exe'),
    [string]$Project = (Join-Path $env:USERPROFILE 'Documents\project.bimr'),
    [int]$Port = 8791,
    [string]$Out = (Join-Path $env:TEMP 'bim-project-check'),
    ## 0=512 1=1K 2=2K 3=4K 4=8K ; empty = whatever the user has
    [string]$TexRes = ''
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Exe)) { throw "Executable not found: $Exe" }
if (-not (Test-Path $Project)) { throw "Project not found: $Project" }

$profile = Join-Path $Out 'profile'
$appdata = Join-Path $profile 'AppData\Roaming'
$local = Join-Path $profile 'AppData\Local'
$cfg = Join-Path $appdata 'ManageBIM'
New-Item -ItemType Directory -Force $cfg, $local, $Out | Out-Null

# the user's real settings (so tex_res / materials are the same), with MCP enabled in the copy only
$src = Join-Path $env:APPDATA 'ManageBIM\settings.json'
if (Test-Path $src) { $settings = Get-Content $src -Raw | ConvertFrom-Json } else { $settings = [PSCustomObject]@{ } }
if (-not $settings.PSObject.Properties['mcp']) {
    $settings | Add-Member -NotePropertyName mcp -NotePropertyValue ([PSCustomObject]@{ enabled = $false; port = 8765; token = ''; allow_edit = $true })
}
$settings.mcp.enabled = $true
$settings.mcp.port = $Port
$settings.mcp.token = [guid]::NewGuid().ToString('N')
$settings.mcp.allow_edit = $true
if ($TexRes -ne '') { $settings.tex_res = [int]$TexRes }
[IO.File]::WriteAllText((Join-Path $cfg 'settings.json'), ($settings | ConvertTo-Json -Depth 12), (New-Object Text.UTF8Encoding $false))
"tex_res (tier) = $($settings.tex_res)  -> $(@(512,1024,2048,4096,8192)[[int]$settings.tex_res]) px"

$token = $settings.mcp.token
$url = "http://127.0.0.1:$Port/mcp"
$headers = @{ 'Content-Type' = 'application/json'; 'Accept' = 'application/json'; 'Authorization' = "Bearer $token" }
$id = 1
function Mcp([string]$method, [hashtable]$params = @{}, [int]$timeout = 60) {
    $body = @{ jsonrpc = '2.0'; id = $id++; method = $method }
    if ($params.Count) { $body.params = $params }
    return Invoke-RestMethod -Uri $url -Method Post -Headers $headers -Body ($body | ConvertTo-Json -Compress -Depth 10) -TimeoutSec $timeout
}
function Text([string]$name, [hashtable]$arguments = @{}, [int]$timeout = 90) {
    $r = Mcp 'tools/call' @{ name = $name; arguments = $arguments } $timeout
    if ($r.error) { throw "MCP error: $($r.error.message)" }
    if ($r.result.isError) { throw "Tool $name failed: $($r.result.content[0].text)" }
    return ($r.result.content | Where-Object type -eq 'text' | Select-Object -First 1).text
}

$proc = $null
try {
    $oldA = $env:APPDATA; $oldL = $env:LOCALAPPDATA
    $env:APPDATA = $appdata; $env:LOCALAPPDATA = $local
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $proc = Start-Process -FilePath $Exe -PassThru
    $env:APPDATA = $oldA; $env:LOCALAPPDATA = $oldL

    $deadline = (Get-Date).AddSeconds(60)
    do { Start-Sleep -Milliseconds 400; try { $init = Mcp 'initialize' @{ protocolVersion = '2025-06-18'; clientInfo = @{ name = 'proj-check'; version = '1' } } 5; break } catch { } } while ((Get-Date) -lt $deadline)
    if (-not $init) { throw 'MCP server did not start' }
    "MCP: $($init.result.serverInfo.name) $($init.result.serverInfo.version)"

    $tOpen = [Diagnostics.Stopwatch]::StartNew()
    $null = Text 'open_model' @{ path = $Project } 300
    $tOpen.Stop()
    "open_model answered in {0:N1} s" -f $tOpen.Elapsed.TotalSeconds
    $deadline = (Get-Date).AddSeconds(180)
    do {
        Start-Sleep -Milliseconds 700
        $info = Text 'get_model_info' @{} 300 | ConvertFrom-Json
    } while ($info.models.Count -eq 0 -and (Get-Date) -lt $deadline)
    $sw.Stop()
    if ($info.models.Count -eq 0) { throw 'The project did not load' }
    foreach ($m in $info.models) { "Model: $($m.name) - $($m.elements) elements" }
    "Load time (start -> models ready): {0:N1} s" -f $sw.Elapsed.TotalSeconds

    # how long until the materials / textures settle (no new log lines for 1.5 s)
    $settle = [Diagnostics.Stopwatch]::StartNew()
    $prev = -1; $stable = 0
    while ($settle.Elapsed.TotalSeconds -lt 90) {
        Start-Sleep -Milliseconds 400
        $n = @((Text 'get_log' @{ limit = 500 } 15 | ConvertFrom-Json).log).Count
        if ($n -eq $prev) { $stable++ } else { $stable = 0; $prev = $n }
        if ($stable -ge 4) { break }
    }
    $settle.Stop()
    "Materials / textures settled in {0:N1} s (log lines: $prev)" -f $settle.Elapsed.TotalSeconds
    $perf = Text 'get_performance' @{} 15 | ConvertFrom-Json
    "Performance: fps=$($perf.fps) elements=$($perf.draw.elements) drawn=$($perf.draw.elements_drawn) triangles=$($perf.draw.triangles_drawn)"

    $log = Text 'get_log' @{ limit = 200 } 20 | ConvertFrom-Json
    $lines = @($log.log)
    "Log: $($lines.Count) lines"
    $texErr = @($lines | Where-Object { $_ -match 'Too many textured materials|Too many image textures' })
    "Texture-limit errors: $($texErr.Count)"
    if ($texErr.Count) { $texErr | Select-Object -First 3 | ForEach-Object { "  $_" } }
    $other = @($lines | Where-Object { $_ -match 'ERROR|error' } | Select-Object -First 8)
    foreach ($o in $other) { "  log: $o" }

    $tests = Text 'list_clash_tests' @{} 20 | ConvertFrom-Json
    $tn = @($tests.tests)
    "Clash tests: $($tn.Count)"
    foreach ($t in $tn) { "  $($t.name)" }
    'PASS - project opened through MCP'
} finally {
    if ($proc -and -not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
}
