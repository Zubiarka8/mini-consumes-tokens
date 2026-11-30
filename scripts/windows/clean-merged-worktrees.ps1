# Runs `cargo clean` in every linked worktree whose branch is already merged
# into origin/main (or main, when there is no origin/main). Each worktree keeps
# its own target\ folder, which is where the gigabytes go on a contributor
# machine (10-22 GB each). Sources, branches and the primary checkout are not
# touched.
#
# Skipped, with the reason printed: the primary checkout, detached HEAD, the
# main branch, branches not merged yet, folders that are missing, worktrees
# without Cargo.toml, and worktrees with a running process in them.
#
# Windows difference: the busy check looks at running processes whose
# executable lives in the worktree or whose command line names it (Win32_Process).
# It cannot see a shell whose current directory is the worktree, which the Unix
# script catches with lsof. If the process list cannot be read, the worktree is
# skipped.
#
# "Merged" is a plain ancestor check against the last fetched base, so run
# `git fetch` first; a stale base only skips more worktrees. Squash-merged
# branches are not ancestors of main, so they are skipped too. Nothing is
# fetched, pushed or deleted here.
#
# Usage:
#   scripts\windows\clean-merged-worktrees.ps1            # clean the merged worktrees
#   scripts\windows\clean-merged-worktrees.ps1 --dry-run  # list what would be cleaned
# Exit status: 0 when every merged, idle worktree was cleaned or would be; 1 when
# a `cargo clean` failed (its output is in the log).

$argv = @($args)
$ScriptPath = $MyInvocation.MyCommand.Path
$ScriptArgs = $args
. (Join-Path $PSScriptRoot 'lib.ps1')

$usage = 'usage: scripts\windows\clean-merged-worktrees.ps1 [--dry-run]'
$dry = $false
if ($argv.Count -gt 1) { Stop-Usage $usage }
if ($argv.Count -eq 1) {
  if ($argv[0] -eq '--dry-run') { $dry = $true }
  elseif ($argv[0] -eq '-h' -or $argv[0] -eq '--help') { Show-Help; exit 0 }
  else { Stop-Usage $usage }
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { Stop-Usage 'cargo not found on PATH' }
# With a shared target dir, `cargo clean` in each worktree would empty that one
# folder, which is not the per-worktree cleanup this script promises.
if ($env:CARGO_TARGET_DIR) { Stop-Usage 'CARGO_TARGET_DIR is set; unset it so each worktree cleans its own target\' }

$base = 'origin/main'
if ((Invoke-Captured 'git' @('rev-parse', '--verify', '--quiet', 'origin/main^{commit}')).ExitCode -ne 0) { $base = 'main' }
if ((Invoke-Captured 'git' @('rev-parse', '--verify', '--quiet', ($base + '^{commit}'))).ExitCode -ne 0) {
  Stop-Usage 'neither origin/main nor main exists'
}

$log = "$LogDir/clean-merged-worktrees.log"
New-Log $log

# True when a process (other than this one) runs from the worktree or names it
# in its command line. A process list that cannot be read counts as busy.
function Test-WorktreeBusy([string]$Wt) {
  $prefix = $Wt.TrimEnd('\') + '\'
  try {
    $procs = Get-CimInstance -ClassName Win32_Process -ErrorAction Stop
  } catch {
    return $true
  }
  foreach ($p in $procs) {
    if ($p.ProcessId -eq $PID) { continue }
    $exe = [string]$p.ExecutablePath
    $cmd = [string]$p.CommandLine
    if ($exe.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) { return $true }
    if ($cmd -ne '' -and $cmd.IndexOf($Wt, [StringComparison]::OrdinalIgnoreCase) -ge 0) { return $true }
  }
  return $false
}

# Size of a folder in KB; 0 when it does not exist.
function Get-SizeKb([string]$Path) {
  if (-not (Test-Path -LiteralPath $Path -PathType Container)) { return [long]0 }
  $sum = (Get-ChildItem -LiteralPath $Path -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object -Property Length -Sum).Sum
  if ($null -eq $sum) { return [long]0 }
  return [long][Math]::Floor($sum / 1024)
}

function Format-Kb([long]$Kb) {
  $inv = [Globalization.CultureInfo]::InvariantCulture
  if ($Kb -ge 1048576) { return ([double]$Kb / 1048576).ToString('F1', $inv) + ' GB' }
  return ([double]$Kb / 1024).ToString('F0', $inv) + ' MB'
}

# One row per worktree; the first one git lists is the primary checkout.
$rows = New-Object System.Collections.ArrayList
$cur = $null
foreach ($line in @((Invoke-Captured 'git' @('worktree', 'list', '--porcelain')).Out -split '\r?\n')) {
  if ($line -like 'worktree *') {
    if ($cur) { [void]$rows.Add($cur) }
    $cur = [pscustomobject]@{ Path = $line.Substring(9); Branch = 'detached'; Prunable = $false }
  } elseif ($cur -and $line -like 'branch *') {
    $cur.Branch = $line.Substring(7) -replace '^refs/heads/', ''
  } elseif ($cur -and $line -like 'prunable*') {
    $cur.Prunable = $true
  }
}
if ($cur) { [void]$rows.Add($cur) }

Write-Host "worktrees merged into ${base}:"
$freedKb = [long]0
$failed = $false
for ($i = 1; $i -lt $rows.Count; $i++) {
  $row = $rows[$i]
  $wt = [IO.Path]::GetFullPath($row.Path)
  $wtb = $row.Branch

  if ($row.Prunable -or -not (Test-Path -LiteralPath $wt -PathType Container)) {
    Write-Host "  skipped  ${wt}: folder missing"
    continue
  }
  if ($wtb -eq 'detached') { Write-Host "  skipped  ${wt}: detached HEAD"; continue }
  if ($wtb -eq 'main') { Write-Host "  skipped  ${wt}: main branch"; continue }
  if ((Invoke-Captured 'git' @('merge-base', '--is-ancestor', $wtb, $base)).ExitCode -ne 0) {
    Write-Host "  skipped  ${wt} (${wtb}): not merged into $base"
    continue
  }
  if (-not (Test-Path -LiteralPath (Join-Path $wt 'Cargo.toml') -PathType Leaf)) {
    Write-Host "  skipped  ${wt} (${wtb}): no Cargo.toml"
    continue
  }
  if (Test-WorktreeBusy $wt) {
    Write-Host "  skipped  ${wt} (${wtb}): a process is running in it"
    continue
  }

  $targetDir = Join-Path $wt 'target'
  $before = Get-SizeKb $targetDir
  if ($dry) {
    Write-Host "  would clean  ${wt} (${wtb}): $(Format-Kb $before) of target\"
    continue
  }
  $code = Invoke-Logged $log 'cargo' @('clean', '--manifest-path', (Join-Path $wt 'Cargo.toml'))
  if ($code -ne 0) {
    Write-Host "  failed   ${wt} (${wtb}): cargo clean failed, see $log"
    $failed = $true
    continue
  }
  $after = Get-SizeKb $targetDir
  $freedKb += ($before - $after)
  Write-Host "  cleaned  ${wt} (${wtb}): freed $(Format-Kb ($before - $after))"
}

if ($dry) { Write-Host 'dry run: nothing was cleaned' }
else { Write-Host ("freed {0} in total" -f (Format-Kb $freedKb)) }
if ($failed) { exit 1 }
exit 0
