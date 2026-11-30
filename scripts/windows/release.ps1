# The scriptable steps of RELEASING.md, in three commands run in order. The
# CHANGELOG entry and the PR review stay human; crates.io is never touched.
#
# Usage:
#   scripts\windows\release.ps1 bump <x.y.z|patch|minor|major>  # on a clean tree
#   scripts\windows\release.ps1 dry-run [x.y.z]   # on the release branch
#   scripts\windows\release.ps1 publish [x.y.z]   # after the PR is merged
#
# patch/minor/major count from the current workspace version (0.2.0 -> 0.2.1 /
# 0.3.0 / 1.0.0); any explicit x.y.z is accepted as given. Without a version,
# dry-run uses the checkout's and publish uses origin/main's.
#
# bump     Sets the workspace version, every internal dependency version and
#          the README badge, refreshes Cargo.lock and the crates\*\fuzz
#          lockfiles (workspace packages only) and commits. On main it first
#          creates the branch release-<x.y.z>.
# dry-run  Checks the dated CHANGELOG section, runs check.ps1, pushes the branch
#          and opens its PR (publish-branch.ps1), then runs the Release workflow
#          by hand and waits: build and package only, no tag, no release.
# publish  Fetches origin/main, checks its version, CHANGELOG section and CI,
#          tags it v<x.y.z>, pushes the tag and waits for the Release run, then
#          checks the release has its twelve assets. Pushing the tag is what
#          publishes the GitHub Release.
#
# Windows difference: dry-run skips the installer test. scripts\unix\tests\
# test_install.py tests install.sh, and no Windows installer test exists yet.
#
# Needs gh, authenticated, for dry-run and publish. Exit status: 0 ok,
# 1 a check or a step failed, 2 usage.

$argv = @($args)
$ScriptPath = $MyInvocation.MyCommand.Path
$ScriptArgs = $args
. (Join-Path $PSScriptRoot 'lib.ps1')

$Repo = 'Zubiarka8/mini-consumes-tokens'
$usage = 'usage: scripts\windows\release.ps1 bump <x.y.z|patch|minor|major> | dry-run|publish [x.y.z]'

function Stop-Failed([string]$Message) {
  [Console]::Error.WriteLine("failed: $Message")
  exit 1
}

if ($argv.Count -eq 0) { Stop-Usage $usage }
if ($argv[0] -eq '-h' -or $argv[0] -eq '--help') { Write-Host $usage; exit 0 }
if ($argv.Count -gt 2) { Stop-Usage $usage }
$cmd = $argv[0]
$v = ''
if ($argv.Count -eq 2) { $v = $argv[1] }
if ($cmd -notin @('bump', 'dry-run', 'publish')) { Stop-Usage $usage }
if ($cmd -eq 'bump' -and $v -eq '') { Stop-Usage $usage }

# The version of the mct-cli package: `cargo pkgid` ends with #<version> or @<version>.
function Get-WorkspaceVersion {
  $out = (Invoke-Captured 'cargo' @('pkgid', '-p', 'mct-cli')).Out.Trim()
  return ($out -replace '^.*[#@]', '')
}

# The first `version = "..."` line of a Cargo.toml text.
function Get-VersionLine([string]$Text) {
  foreach ($line in @($Text -split '\r?\n')) {
    if ($line -match '^version = "(.*)"$') { return $Matches[1] }
  }
  return ''
}

switch ($cmd) {
  'dry-run' {
    if ($v -eq '') { $v = Get-WorkspaceVersion }
  }
  'publish' {
    [void](Invoke-Captured 'git' @('fetch', '-q', 'origin', 'main'))
    if ($v -eq '') {
      $remoteToml = (Invoke-Captured 'git' @('show', 'origin/main:Cargo.toml')).Out
      $v = Get-VersionLine $remoteToml
    }
  }
  'bump' {
    if ($v -in @('patch', 'minor', 'major')) {
      $parts = (Get-WorkspaceVersion) -split '\.'
      $maj = [int]$parts[0]
      $min = [int]$parts[1]
      $pat = [int]$parts[2]
      if ($v -eq 'patch') { $v = "$maj.$min.$($pat + 1)" }
      elseif ($v -eq 'minor') { $v = "$maj.$($min + 1).0" }
      else { $v = "$($maj + 1).0.0" }
    }
  }
}
if ($v -notmatch '^\d+\.\d+\.\d+$') { Stop-Usage $usage }
$tag = "v$v"

# True when the text has a dated `## [x.y.z] - YYYY-MM-DD` heading for this version.
function Test-ChangelogText([string]$Text) {
  $pattern = '^## \[' + [regex]::Escape($v) + '\] - \d{4}-\d{2}-\d{2}$'
  foreach ($line in @($Text -split '\r?\n')) {
    if ($line -match $pattern) { return $true }
  }
  return $false
}

# Waits for the first run of that workflow and event created at or after $Since
# (UTC, ISO 8601) to complete. Exits 1 unless it succeeded.
function Wait-Run([string]$Workflow, [string]$Event, [string]$Since) {
  $id = ''
  $jq = '[.[] | select(.createdAt >= "' + $Since + '")] | last | .databaseId // empty'
  for ($i = 0; $i -lt 30; $i++) {
    $id = (Invoke-Captured 'gh' @('run', 'list', '-R', $Repo, '--workflow', $Workflow, '--event', $Event,
      '--limit', '5', '--json', 'databaseId,createdAt', '--jq', $jq)).Out.Trim()
    if ($id -ne '') { break }
    Start-Sleep -Seconds 10
  }
  if ($id -eq '') { Stop-Failed "no $Workflow run started after $Since" }
  Write-Host "waiting for https://github.com/$Repo/actions/runs/$id"
  $watch = Invoke-Captured 'gh' @('run', 'watch', $id, '-R', $Repo, '--exit-status')
  if ($watch.ExitCode -ne 0) { Stop-Failed "run $id did not succeed - scripts\windows\ci-failures.ps1 $id" }
  Write-Host "run ${id}: success"
}

# Runs one of this folder's scripts with its output shown; returns its exit code.
function Invoke-ChildScript([string]$Script, [string[]]$Arguments) {
  $shell = Get-Command powershell.exe -ErrorAction SilentlyContinue
  if ($shell) { $exe = $shell.Source } else { $exe = (Get-Command pwsh -ErrorAction Stop).Source }
  & $exe -NoProfile -ExecutionPolicy Bypass -File $Script @Arguments
  return $LASTEXITCODE
}

function Test-CleanTree {
  if ((Invoke-Captured 'git' @('diff', '--quiet', 'HEAD')).ExitCode -ne 0) {
    Stop-Failed 'the working tree has uncommitted changes'
  }
}

function Invoke-Bump {
  Test-CleanTree
  $old = Get-WorkspaceVersion
  if ($old -eq $v) { Stop-Failed "the workspace is already at $v" }
  $branch = (Invoke-Captured 'git' @('rev-parse', '--abbrev-ref', 'HEAD')).Out.Trim()
  if ($branch -eq 'main') {
    if ((Invoke-Captured 'git' @('switch', '-c', "release-$v")).ExitCode -ne 0) { Stop-Failed "cannot create release-$v" }
  }

  # Only `version = "<old>"` on its own line ([workspace.package]) and in the
  # `mct-* = { path = "crates/...", version = ... }` dependency lines.
  $oldEsc = [regex]::Escape($old)
  $cargoPath = Get-RepoPath 'Cargo.toml'
  $cargo = [IO.File]::ReadAllText($cargoPath)
  $cargo = [regex]::Replace($cargo, '(?m)^(version = )"' + $oldEsc + '"(\r?)$', ('${1}"' + $v + '"${2}'))
  $cargo = [regex]::Replace($cargo, '(?m)^(mct-[a-z0-9-]+ = \{ path = "crates/[^"]+", version = )"' + $oldEsc + '"', ('${1}"' + $v + '"'))
  [IO.File]::WriteAllText($cargoPath, $cargo, $Utf8NoBom)

  $readmePath = Get-RepoPath 'README.md'
  $readme = [IO.File]::ReadAllText($readmePath)
  $readme = [regex]::Replace($readme, 'badge/version-' + $oldEsc + '-', ('badge/version-' + $v + '-'))
  [IO.File]::WriteAllText($readmePath, $readme, $Utf8NoBom)

  if ([regex]::IsMatch($cargo, '(?m)^mct-.*version = "' + $oldEsc + '"')) { Stop-Failed "Cargo.toml still pins mct-* crates to $old" }
  if (-not $readme.Contains("badge/version-$v-")) { Stop-Failed 'README version badge not updated' }

  $log = "$LogDir/release-bump.log"
  New-Log $log
  if ((Invoke-Logged $log 'cargo' @('update', '--workspace')) -ne 0) { Stop-Failed "cargo update --workspace - see $log" }
  $add = @('add', 'Cargo.toml', 'Cargo.lock', 'README.md')
  foreach ($d in @(Get-ChildItem -LiteralPath (Get-RepoPath 'crates') -Directory)) {
    $manifest = Join-Path $d.FullName 'fuzz\Cargo.toml'
    if (-not (Test-Path -LiteralPath $manifest -PathType Leaf)) { continue }
    if ((Invoke-Logged $log 'cargo' @('update', '--workspace', '--manifest-path', $manifest)) -ne 0) {
      Stop-Failed "cargo update in $($d.Name)\fuzz - see $log"
    }
    $lock = Join-Path $d.FullName 'fuzz\Cargo.lock'
    if (Test-Path -LiteralPath $lock -PathType Leaf) { $add += ('crates/' + $d.Name + '/fuzz/Cargo.lock') }
  }
  $now = Get-WorkspaceVersion
  if ($now -ne $v) { Stop-Failed "cargo still reports $now" }

  if ((Invoke-Captured 'git' $add).ExitCode -ne 0) { Stop-Failed 'git add failed' }
  if ((Invoke-Captured 'git' @('commit', '-q', '-m', "chore(release): bump the workspace to $v")).ExitCode -ne 0) {
    Stop-Failed 'git commit failed'
  }
  $current = (Invoke-Captured 'git' @('rev-parse', '--abbrev-ref', 'HEAD')).Out.Trim()
  Write-Host "bumped $old -> $v on $current"
  Write-Host ("next: write the dated '## [$v] - " + (Get-Date).ToString('yyyy-MM-dd') + "' CHANGELOG section, commit it, then")
  Write-Host '      scripts\windows\release.ps1 dry-run'
}

function Invoke-DryRun {
  Test-CleanTree
  $branch = (Invoke-Captured 'git' @('rev-parse', '--abbrev-ref', 'HEAD')).Out.Trim()
  if ($branch -eq 'main') { Stop-Failed 'run dry-run on the release branch, not main' }
  $workspace = Get-WorkspaceVersion
  if ($workspace -ne $v) { Stop-Failed "the workspace is at $workspace, not $v - run bump first" }
  if (-not (Test-ChangelogText ([IO.File]::ReadAllText((Get-RepoPath 'CHANGELOG.md'))))) {
    Stop-Failed "CHANGELOG.md has no '## [$v] - YYYY-MM-DD' section"
  }

  if ((Invoke-ChildScript (Join-Path $ScriptsDir 'check.ps1') @()) -ne 0) { Stop-Failed 'check.ps1' }
  Write-Host 'installer test: skipped on Windows (it tests install.sh, which is Unix-only)'
  if ((Invoke-ChildScript (Join-Path $ScriptsDir 'publish-branch.ps1') @($branch, '--title', "Release $v")) -ne 0) {
    Stop-Failed 'publish-branch.ps1'
  }

  $since = [DateTime]::UtcNow.ToString('yyyy-MM-dd\THH:mm:ss\Z')
  $run = Invoke-Captured 'gh' @('workflow', 'run', 'release.yml', '-R', $Repo, '--ref', $branch)
  if ($run.ExitCode -ne 0) { Stop-Failed "gh workflow run failed: $($run.Err.Trim())" }
  Wait-Run 'release.yml' 'workflow_dispatch' $since
  Write-Host 'next: get the PR reviewed and merged, then scripts\windows\release.ps1 publish'
}

function Invoke-Publish {
  $tagCheck = Invoke-Captured 'git' @('rev-parse', '-q', '--verify', "refs/tags/$tag")
  if ($tagCheck.ExitCode -eq 0) { Stop-Failed "tag $tag already exists" }
  $sha = (Invoke-Captured 'git' @('rev-parse', 'origin/main')).Out.Trim()
  $toml = (Invoke-Captured 'git' @('show', "${sha}:Cargo.toml")).Out
  if ($toml -notmatch ('(?m)^version = "' + [regex]::Escape($v) + '"\r?$')) { Stop-Failed "origin/main is not at version $v" }
  $changelog = (Invoke-Captured 'git' @('show', "${sha}:CHANGELOG.md")).Out
  if (-not (Test-ChangelogText $changelog)) { Stop-Failed "origin/main's CHANGELOG.md has no dated [$v] section" }
  $ci = (Invoke-Captured 'gh' @('run', 'list', '-R', $Repo, '--workflow', 'ci.yml', '--commit', $sha, '--limit', '1',
    '--json', 'status,conclusion', '--jq', '.[0] | "\(.status) \(.conclusion)"')).Out.Trim()
  if ($ci -ne 'completed success') {
    $shown = $ci
    if ($shown -eq '') { $shown = 'missing' }
    Stop-Failed "CI on origin/main ($sha) is '$shown', not a success"
  }

  $since = [DateTime]::UtcNow.ToString('yyyy-MM-dd\THH:mm:ss\Z')
  if ((Invoke-Captured 'git' @('tag', '-a', $tag, '-m', $tag, $sha)).ExitCode -ne 0) { Stop-Failed "git tag $tag failed" }
  if ((Invoke-Captured 'git' @('push', 'origin', $tag)).ExitCode -ne 0) { Stop-Failed "git push of $tag failed" }
  Wait-Run 'release.yml' 'push' $since

  $assets = (Invoke-Captured 'gh' @('release', 'view', $tag, '-R', $Repo, '--json', 'assets', '--jq', '.assets | length')).Out.Trim()
  if ($assets -ne '12') { Stop-Failed "release $tag has $assets asset(s), expected 12" }
  Write-Host "published https://github.com/$Repo/releases/tag/$tag with 12 assets"
}

switch ($cmd) {
  'bump' { Invoke-Bump }
  'dry-run' { Invoke-DryRun }
  'publish' { Invoke-Publish }
}
exit 0
