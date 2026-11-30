# What hasn't reached origin yet: local branches with commits missing from their
# upstream (or from every remote branch, when they have no upstream), diverged
# branches, worktrees with uncommitted changes, and stashes. Only `git fetch`
# touches the remote; nothing is pushed or changed.
#
# Usage:
#   scripts\windows\branches-status.ps1          # only branches with pending work
#   scripts\windows\branches-status.ps1 --all    # every local branch, one line each
#
# "new vs main" counts the branch's commits whose change is not already on
# origin/main; publish-branch.ps1 refuses a branch where that is zero.
# Exit status: 0 (this script reports, it does not check).

$argv = @($args)
$ScriptPath = $MyInvocation.MyCommand.Path
$ScriptArgs = $args
. (Join-Path $PSScriptRoot 'lib.ps1')

$all = $false
$usage = 'usage: scripts\windows\branches-status.ps1 [--all]'
if ($argv.Count -gt 1) { Stop-Usage $usage }
if ($argv.Count -eq 1) {
  if ($argv[0] -eq '--all') { $all = $true }
  elseif ($argv[0] -eq '-h' -or $argv[0] -eq '--help') { Show-Help; exit 0 }
  else { Stop-Usage $usage }
}

# stdout of a git command, or '' when it fails.
function Get-GitOut([string[]]$Arguments) {
  $r = Invoke-Captured 'git' $Arguments
  if ($r.ExitCode -ne 0) { return '' }
  return $r.Out
}

# Number of lines of $Text that match the wildcard $Pattern.
function Get-LineCount([string]$Text, [string]$Pattern) {
  $n = 0
  foreach ($line in @($Text -split '\r?\n')) { if ($line -like $Pattern) { $n++ } }
  return $n
}

$fetch = Invoke-Captured 'git' @('fetch', '--all', '--prune', '--quiet')
if ($fetch.ExitCode -ne 0) { Stop-Usage 'git fetch failed' }

Write-Host 'branches:'
$branchNames = @((Get-GitOut @('for-each-ref', '--format=%(refname:short)', 'refs/heads')) -split '\r?\n' | Where-Object { $_ -ne '' })
foreach ($b in $branchNames) {
  # A branch cut from main and tracking it has no remote of its own.
  $up = ''
  $u = Invoke-Captured 'git' @('rev-parse', '--abbrev-ref', ($b + '@{upstream}'))
  if ($u.ExitCode -eq 0) { $up = $u.Out.Trim() }
  if ($up -eq 'origin/main') { $up = '' }
  $newMain = Get-LineCount (Get-GitOut @('cherry', 'origin/main', $b)) '+*'

  $state = ''
  if ($up -ne '') {
    $counts = (Get-GitOut @('rev-list', '--left-right', '--count', ($b + '...' + $up))).Trim() -split '\s+'
    $ahead = 0
    $behind = 0
    if ($counts.Count -ge 2) { $ahead = [int]$counts[0]; $behind = [int]$counts[1] }
    if ($ahead -gt 0 -and $behind -gt 0) { $state = "diverged from ${up}: $ahead ahead, $behind behind" }
    elseif ($ahead -gt 0) { $state = "$ahead commit(s) not on $up" }
  } else {
    $unpushedText = (Get-GitOut @('rev-list', '--count', $b, '--not', '--remotes')).Trim()
    $unpushed = 0
    if ($unpushedText -ne '') { $unpushed = [int]$unpushedText }
    if ($unpushed -gt 0) { $state = "no remote branch; $unpushed commit(s) on no remote" }
  }

  if ($state -eq '') {
    if (-not $all) { continue }
    $state = 'nothing pending'
  }
  Write-Host ('  {0,-48} {1} (new vs main: {2})' -f $b, $state, $newMain)
}

Write-Host 'worktrees with uncommitted changes:'
# One entry per worktree block of `git worktree list --porcelain`.
$entries = New-Object System.Collections.ArrayList
$path = ''
$branch = ''
foreach ($line in @((Get-GitOut @('worktree', 'list', '--porcelain')) -split '\r?\n')) {
  if ($line -like 'worktree *') {
    if ($path -ne '') { [void]$entries.Add([pscustomobject]@{ Path = $path; Branch = $(if ($branch) { $branch } else { 'detached' }) }) }
    $path = $line.Substring(9)
    $branch = ''
  } elseif ($line -like 'branch *') {
    $branch = $line.Substring(7) -replace '^refs/heads/', ''
  }
}
if ($path -ne '') { [void]$entries.Add([pscustomobject]@{ Path = $path; Branch = $(if ($branch) { $branch } else { 'detached' }) }) }

$dirty = $false
foreach ($e in $entries) {
  $changed = @((Get-GitOut @('-C', $e.Path, 'status', '--porcelain')) -split '\r?\n' | Where-Object { $_ -ne '' }).Count
  if ($changed -gt 0) {
    Write-Host ("  {0} ({1}): {2} changed" -f $e.Path, $e.Branch, $changed)
    $dirty = $true
  }
}
if (-not $dirty) { Write-Host '  none' }

$stashes = @((Get-GitOut @('stash', 'list')) -split '\r?\n' | Where-Object { $_ -ne '' }).Count
Write-Host "stashes: $stashes"
