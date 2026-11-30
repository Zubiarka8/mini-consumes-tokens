# Builds the website of one or more branches and serves each on its own port,
# so several branches can be compared in the browser at the same time. Every
# build uses the same base path the site is deployed under, which avoids the
# unstyled page you get when the build and the server disagree about the
# prefix. Each branch must already have a worktree (see branch-worktree.ps1).
#
# Usage:
#   scripts\windows\preview-branches.ps1 <branch>...
#   scripts\windows\preview-branches.ps1 --no-build <branch>...   # serve the existing out\
#   scripts\windows\preview-branches.ps1 --stop                   # stop every preview started here
#
# Options: --base-path <path> (default /mini-consumes-tokens), --port-start <n> (default 4700).
# Per branch it syncs the local skills, runs `npm ci` when node_modules is
# missing, builds, starts the server, and checks that the page and its CSS
# answer 200 before printing the URL. Exit status: 0 on success, 2 on usage or failure.
#
# Windows difference: each server runs as a hidden node process. Its stdout goes
# to target\script-logs\preview-<slug>.log and its stderr to preview-<slug>.err.log.

$argv = @($args)
$ScriptPath = $MyInvocation.MyCommand.Path
$ScriptArgs = $args
. (Join-Path $PSScriptRoot 'lib.ps1')

$basePath = '/mini-consumes-tokens'
$port = 4700
$build = $true
$stop = $false
$branches = @()
$i = 0
while ($i -lt $argv.Count) {
  switch ($argv[$i]) {
    '--base-path' {
      if ($i + 1 -ge $argv.Count) { Stop-Usage '--base-path needs a value' }
      $basePath = $argv[$i + 1]
      $i += 2
    }
    '--port-start' {
      if ($i + 1 -ge $argv.Count) { Stop-Usage '--port-start needs a value' }
      $port = [int]$argv[$i + 1]
      $i += 2
    }
    '--no-build' { $build = $false; $i += 1 }
    '--stop' { $stop = $true; $i += 1 }
    default {
      if ($argv[$i].StartsWith('-')) { Stop-Usage "unknown option: $($argv[$i])" }
      $branches += $argv[$i]
      $i += 1
    }
  }
}

$pidDir = Get-RepoPath "$LogDir\previews"
[void](New-Item -ItemType Directory -Force -Path $pidDir)

# Stops the process named in a pid file and removes the file.
function Stop-PidFile([string]$File) {
  if (-not (Test-Path -LiteralPath $File -PathType Leaf)) { return }
  $text = ([IO.File]::ReadAllText($File)).Trim()
  $id = 0
  if ([int]::TryParse($text, [ref]$id)) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
  Remove-Item -LiteralPath $File -Force
}

if ($stop) {
  foreach ($f in @(Get-ChildItem -LiteralPath $pidDir -Filter '*.pid' -ErrorAction SilentlyContinue)) { Stop-PidFile $f.FullName }
  Write-Host 'stopped every preview started by this script'
  exit 0
}
if ($branches.Count -lt 1) {
  Stop-Usage 'usage: scripts\windows\preview-branches.ps1 [--no-build] [--base-path P] [--port-start N] <branch>... | --stop'
}

function Test-PortBusy([int]$P) {
  return ($null -ne (Get-NetTCPConnection -State Listen -LocalPort $P -ErrorAction SilentlyContinue))
}

# Worktree folder of a local branch, or '' when none has it checked out.
function Get-WorktreeOf([string]$Branch) {
  $current = ''
  foreach ($line in @((Invoke-Captured 'git' @('worktree', 'list', '--porcelain')).Out -split '\r?\n')) {
    if ($line -like 'worktree *') { $current = $line.Substring(9) }
    elseif ($line -eq ('branch refs/heads/' + $Branch)) { return $current }
  }
  return ''
}

# GET without throwing on error statuses: @{ Code; Content }.
function Get-Http([string]$Uri) {
  try {
    $r = Invoke-WebRequest -UseBasicParsing -Uri $Uri -TimeoutSec 15
    return @{ Code = [int]$r.StatusCode; Content = [string]$r.Content }
  } catch {
    $code = 0
    if ($_.Exception.Response) { $code = [int]$_.Exception.Response.StatusCode }
    return @{ Code = $code; Content = '' }
  }
}

# Runs one of this folder's scripts in its own PowerShell; returns its exit code.
function Invoke-ChildScript([string]$Script, [string[]]$Arguments) {
  $shell = Get-Command powershell.exe -ErrorAction SilentlyContinue
  if ($shell) { $exe = $shell.Source } else { $exe = (Get-Command pwsh -ErrorAction Stop).Source }
  & $exe -NoProfile -ExecutionPolicy Bypass -File $Script @Arguments | Out-Null
  return $LASTEXITCODE
}

foreach ($branch in $branches) {
  $dirRaw = Get-WorktreeOf $branch
  if ($dirRaw -eq '') {
    Stop-Usage "no worktree for $branch (create one with scripts\windows\branch-worktree.ps1 $branch [base])"
  }
  $dir = [IO.Path]::GetFullPath($dirRaw)
  $site = Join-Path $dir 'website'
  if (-not (Test-Path -LiteralPath $site -PathType Container)) { Stop-Usage "$dir has no website\ directory" }
  $slug = $branch -replace '/', '-'

  if ((Invoke-ChildScript (Join-Path $ScriptsDir 'sync-skills.ps1') @($dir)) -ne 0) { Stop-Usage "skills sync failed for $dir" }

  if (-not (Test-Path -LiteralPath (Join-Path $site 'node_modules') -PathType Container)) {
    Write-Host "[$branch] npm ci"
    $ciLog = "$LogDir/preview-$slug-ci.log"
    New-Log $ciLog
    if ((Invoke-Logged $ciLog 'npm' @('--prefix', $site, 'ci')) -ne 0) { Stop-Usage "npm ci failed, see $ciLog" }
  }

  if ($build) {
    Write-Host "[$branch] build"
    $buildLog = "$LogDir/preview-$slug-build.log"
    New-Log $buildLog
    $env:NEXT_PUBLIC_BASE_PATH = $basePath
    try {
      $buildCode = Invoke-Logged $buildLog 'npm' @('--prefix', $site, 'run', 'build')
    } finally {
      Remove-Item Env:NEXT_PUBLIC_BASE_PATH -ErrorAction SilentlyContinue
    }
    if ($buildCode -ne 0) { Stop-Usage "build failed for $branch, see $buildLog" }
  }
  if (-not (Test-Path -LiteralPath (Join-Path $site 'out\index.html') -PathType Leaf)) {
    Stop-Usage "$branch has no website\out\index.html (run without --no-build)"
  }

  $pidFile = Join-Path $pidDir ($slug + '.pid')
  Stop-PidFile $pidFile
  while (Test-PortBusy $port) { $port++ }

  $node = (Get-Command node -ErrorAction Stop).Source
  $outLog = Get-RepoPath "$LogDir\preview-$slug.log"
  $errLog = Get-RepoPath "$LogDir\preview-$slug.err.log"
  $env:NEXT_PUBLIC_BASE_PATH = $basePath
  $env:PORT = [string]$port
  try {
    $proc = Start-Process -FilePath $node -ArgumentList 'scripts/preview.mjs' -WorkingDirectory $site `
      -WindowStyle Hidden -RedirectStandardOutput $outLog -RedirectStandardError $errLog -PassThru
  } finally {
    Remove-Item Env:NEXT_PUBLIC_BASE_PATH -ErrorAction SilentlyContinue
    Remove-Item Env:PORT -ErrorAction SilentlyContinue
  }
  [IO.File]::WriteAllText($pidFile, [string]$proc.Id, $Utf8NoBom)
  Start-Sleep -Seconds 1

  $url = "http://localhost:${port}${basePath}/"
  $page = Get-Http $url
  $css = [regex]::Match($page.Content, [regex]::Escape($basePath) + '/_next/static/css/[^"]*\.css').Value
  $cssRes = Get-Http ("http://localhost:${port}" + $css)
  if ($page.Code -eq 200 -and $cssRes.Code -eq 200) {
    Write-Host "[$branch] $url   (page 200, css 200)"
  } else {
    Stop-Usage "[$branch] server on port $port answered page=$($page.Code) css=$($cssRes.Code), see $LogDir\preview-$slug.log"
  }
  $port++
}
