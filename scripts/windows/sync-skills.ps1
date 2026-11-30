# Makes every project-local skill available in a worktree. Worktrees only get
# what is committed, so a skill that is untracked in the main checkout (or a
# worktree cut from an older commit) would be missing for any agent working
# there. This copies the missing skills from the primary checkout's
# .agents\skills and makes sure .claude\skills points at them.
#
# Never overwrites a file the target already has, never deletes anything, and
# skips caches. Safe to run repeatedly.
#
# Usage:
#   scripts\windows\sync-skills.ps1              # this checkout
#   scripts\windows\sync-skills.ps1 <worktree>   # another worktree
#
# Windows difference: .claude\skills is a directory junction, not a symbolic
# link, because creating a symbolic link needs Developer Mode or admin rights.
# Exit status: 0 on success, 2 on usage or a missing source.

$argv = @($args)
$ScriptPath = $MyInvocation.MyCommand.Path
$ScriptArgs = $args
. (Join-Path $PSScriptRoot 'lib.ps1')

$usage = 'usage: scripts\windows\sync-skills.ps1 [worktree]'
if ($argv.Count -gt 1) { Stop-Usage $usage }
if ($argv.Count -eq 1 -and ($argv[0] -eq '-h' -or $argv[0] -eq '--help')) { Show-Help; exit 0 }

$target = $Root
if ($argv.Count -eq 1) { $target = Get-AbsPath $argv[0] }
if (-not (Test-Path -LiteralPath $target -PathType Container)) { Stop-Usage "not a directory: $target" }
$target = [IO.Path]::GetFullPath($target).TrimEnd('\')

# The primary checkout is the first entry of `git worktree list`.
$primary = ''
foreach ($line in @((Invoke-Captured 'git' @('worktree', 'list', '--porcelain')).Out -split '\r?\n')) {
  if ($line -like 'worktree *') { $primary = $line.Substring(9); break }
}
if ($primary -eq '') { Stop-Usage 'git worktree list shows no primary checkout' }
$sourceDir = [IO.Path]::GetFullPath((Join-Path $primary '.agents\skills')).TrimEnd('\')
if (-not (Test-Path -LiteralPath $sourceDir -PathType Container)) { Stop-Usage "no skills in the primary checkout: $sourceDir" }

$targetSkills = [IO.Path]::GetFullPath((Join-Path $target '.agents\skills')).TrimEnd('\')
[void](New-Item -ItemType Directory -Force -Path $targetSkills)

if ($sourceDir -ine $targetSkills) {
  Get-ChildItem -LiteralPath $sourceDir -Recurse -File -Force |
    Where-Object { $_.FullName -notlike '*\__pycache__\*' -and $_.Name -ne '.DS_Store' } |
    ForEach-Object {
      $rel = $_.FullName.Substring($sourceDir.Length).TrimStart('\')
      $dest = Join-Path $targetSkills $rel
      if (-not (Test-Path -LiteralPath $dest)) {
        [void](New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dest))
        Copy-Item -LiteralPath $_.FullName -Destination $dest
      }
    }
}

# .claude\skills -> ..\.agents\skills, unless something is already there.
$claudeDir = Join-Path $target '.claude'
[void](New-Item -ItemType Directory -Force -Path $claudeDir)
$link = Join-Path $claudeDir 'skills'
if (-not (Get-Item -LiteralPath $link -Force -ErrorAction SilentlyContinue)) {
  [void](New-Item -ItemType Junction -Path $link -Target $targetSkills)
}

$count = @(Get-ChildItem -LiteralPath $targetSkills -Directory |
  Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'SKILL.md') -PathType Leaf }).Count
Write-Host "skills available in ${target}: $count (.agents\skills, .claude\skills)"
