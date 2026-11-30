# Live compatibility tests of review decisions: this checkout's `mct-cli web`
# and an older one (default e68aec9, origin/main before shared review
# decisions) save decisions in the same temporary project, at the same time.
# Runs crates\mct-cli\tests\review_compat.rs, which is ignored by default.
#
# The older binary is built once from a `git archive` of the commit under
# target\review-compat\<commit>\ (never a worktree, never this checkout's
# index or review files) and reused by later runs. Needs `tar.exe`, which
# ships with Windows 10 and later.
#
# Usage:
#   scripts\windows\review-compat.ps1             # against e68aec9
#   scripts\windows\review-compat.ps1 <commit>    # against another commit
#
# Exit status: 0 when every test passed, 1 when one failed, 2 on usage or
# build errors.

$argv = @($args)
$ScriptPath = $MyInvocation.MyCommand.Path
$ScriptArgs = $args
. (Join-Path $PSScriptRoot 'lib.ps1')

$usage = 'usage: scripts\windows\review-compat.ps1 [<commit>]'
if ($argv.Count -gt 1) { Stop-Usage $usage }
if ($argv.Count -eq 1 -and ($argv[0] -eq '-h' -or $argv[0] -eq '--help')) { Show-Help; exit 0 }
if ($argv.Count -eq 1 -and $argv[0].StartsWith('-')) { Stop-Usage $usage }

$base = 'e68aec9'
if ($argv.Count -eq 1) { $base = $argv[0] }
$verify = Invoke-Captured 'git' @('rev-parse', '--verify', '--quiet', ($base + '^{commit}'))
if ($verify.ExitCode -ne 0) { Stop-Usage "unknown commit: $base" }

$dirRel = "target\review-compat\$base"
$dir = Get-RepoPath $dirRel
$binary = Join-Path $dir 'target\release\mct-cli.exe'
$log = "$LogDir/review-compat.log"
New-Log $log

if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) {
  Write-Host "building mct-cli at $base (first run only, a few minutes)..."
  $src = Join-Path $dir 'src'
  if (Test-Path -LiteralPath $src) { Remove-Item -LiteralPath $src -Recurse -Force }
  [void](New-Item -ItemType Directory -Force -Path $src)
  $tar = Join-Path $dir 'archive.tar'
  if ((Invoke-Logged $log 'git' @('archive', '-o', $tar, $base)) -ne 0) { Stop-Usage "cannot archive $base" }
  if ((Invoke-Logged $log 'tar' @('-xf', $tar, '-C', $src)) -ne 0) { Stop-Usage "cannot extract the archive of $base" }
  Remove-Item -LiteralPath $tar -Force

  $env:CARGO_TARGET_DIR = Join-Path $dir 'target'
  try {
    $buildCode = Invoke-Logged $log 'cargo' @('build', '--release', '--manifest-path', (Join-Path $src 'Cargo.toml'), '-p', 'mct-cli', '--bin', 'mct-cli')
  } finally {
    Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
  }
  if ($buildCode -ne 0) { Stop-Usage "build of $base failed; see $log" }
}

$env:MCT_COMPAT_MA = $binary
try {
  $testCode = Invoke-Logged $log 'cargo' @('test', '-p', 'mct-cli', '--test', 'review_compat', '--', '--ignored')
} finally {
  Remove-Item Env:MCT_COMPAT_MA -ErrorAction SilentlyContinue
}

foreach ($line in @(Select-WithContext (Get-Lines $log) '^test .* \.\.\. |^test result' 0)) { Write-Host $line }
if ($testCode -eq 0) {
  Write-Host "review compatibility against ${base}: ok (log: $log)"
  exit 0
}
Write-Host "review compatibility against ${base}: FAILED (log: $log)"
exit 1
