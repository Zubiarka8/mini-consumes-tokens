# Pushes a local branch to origin and opens a PR against main. Refuses (exit 1)
# when the push would need a force, or when the branch has no commits whose
# change is missing from main. If a PR is already open for the branch, it only
# pushes. Needs gh, authenticated.
#
# Usage:
#   scripts\windows\publish-branch.ps1 <branch> [--title <title>] [--dry-run]
#
# The remote branch is the branch's upstream when that is on origin (so a branch
# tracking an older name keeps it), otherwise the same name. Default title: the
# branch's last commit subject. The PR body lists the branch's commits and ends
# with the Claude Code footer. Exit status: 0 ok, 1 refused or failed, 2 usage.

$argv = @($args)
$ScriptPath = $MyInvocation.MyCommand.Path
$ScriptArgs = $args
. (Join-Path $PSScriptRoot 'lib.ps1')

$usage = 'usage: scripts\windows\publish-branch.ps1 <branch> [--title <title>] [--dry-run]'
function Stop-Refused([string]$Message) {
  [Console]::Error.WriteLine("refused: $Message")
  exit 1
}

if ($argv.Count -eq 0) { Stop-Usage $usage }
if ($argv[0] -eq '-h' -or $argv[0] -eq '--help') { Write-Host $usage; exit 0 }
$branch = $argv[0]

$title = ''
$dry = $false
$i = 1
while ($i -lt $argv.Count) {
  switch ($argv[$i]) {
    '--title' {
      if ($i + 1 -ge $argv.Count) { Stop-Usage $usage }
      $title = $argv[$i + 1]
      $i += 2
    }
    '--dry-run' { $dry = $true; $i += 1 }
    default { Stop-Usage $usage }
  }
}

if ((Invoke-Captured 'git' @('rev-parse', '--verify', '--quiet', ('refs/heads/' + $branch))).ExitCode -ne 0) {
  Stop-Usage "no local branch $branch"
}
if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { Stop-Usage 'needs gh' }
if ((Invoke-Captured 'git' @('fetch', 'origin', '--quiet')).ExitCode -ne 0) { Stop-Usage 'git fetch origin failed' }

$up = ''
$u = Invoke-Captured 'git' @('rev-parse', '--abbrev-ref', ($branch + '@{upstream}'))
if ($u.ExitCode -eq 0) { $up = $u.Out.Trim() }
if ($up -eq 'origin/main') { $up = '' }
$head = $branch
if ($up -like 'origin/*') { $head = $up.Substring(7) }

# Fast-forward only: origin's branch must already be an ancestor of ours.
if ((Invoke-Captured 'git' @('rev-parse', '--verify', '--quiet', ('refs/remotes/origin/' + $head))).ExitCode -eq 0) {
  if ((Invoke-Captured 'git' @('merge-base', '--is-ancestor', ('origin/' + $head), $branch)).ExitCode -ne 0) {
    Stop-Refused "origin/$head has commits $branch lacks; pushing would need a force. Rebase $branch onto it, or publish under another name."
  }
}

$cherry = (Invoke-Captured 'git' @('cherry', 'origin/main', $branch)).Out
$new = @($cherry -split '\r?\n' | Where-Object { $_ -like '+*' }).Count
if ($new -le 0) { Stop-Refused "$branch has no commits whose change is missing from main; nothing to open a PR for" }

$pr = ''
$prRes = Invoke-Captured 'gh' @('pr', 'list', '--head', $head, '--state', 'open', '--json', 'number', '--jq', '.[0].number')
if ($prRes.ExitCode -eq 0) { $pr = $prRes.Out.Trim() }

if ($title -eq '') { $title = (Invoke-Captured 'git' @('log', '-1', '--format=%s', $branch)).Out.Trim() }

if ($dry) {
  Write-Host "dry run: would push $branch to origin/$head ($new commit(s) new vs main)"
  if ($pr -ne '') { Write-Host "dry run: PR #$pr is already open; would only push" }
  else { Write-Host "dry run: would open a PR from $head into main, titled: $title" }
  exit 0
}

$push = Invoke-Captured 'git' @('push', '-u', 'origin', ($branch + ':refs/heads/' + $head))
if ($push.ExitCode -ne 0) { Stop-Refused "git push failed: $($push.Err.Trim())" }

if ($pr -ne '') {
  Write-Host "pushed $branch to origin/$head; PR #$pr is already open"
  exit 0
}

$commits = (Invoke-Captured 'git' @('log', '--format=- %s', ('origin/main..' + $branch))).Out.Trim()
$footer = [char]::ConvertFromUtf32(0x1F916) + ' Generated with [Claude Code](https://claude.com/claude-code)'
$body = "Commits:`n" + $commits + "`n`n" + $footer + "`n"

$pc = Invoke-Captured 'gh' @('pr', 'create', '--base', 'main', '--head', $head, '--title', $title, '--body', $body)
if ($pc.ExitCode -ne 0) {
  Stop-Refused "gh pr create failed (the branch is pushed; open the PR by hand or re-run): $($pc.Err.Trim())"
}

Write-Host "pushed $branch to origin/$head ($new commit(s) new vs main)"
Write-Host ('PR: ' + $pc.Out.Trim())
