# Focused test run over several packages: one integration test target (or all
# their tests) in each named package, one summary line per run, with the CI
# toolchain. Use it for refactors that touch the same test file in many
# crates. `check.ps1 -p` takes a single crate and runs every test. Full cargo
# output goes to target\script-logs\test-crates.log.
#
# Usage:
#   scripts\windows\test-crates.ps1 [--toolchain T] [--isolated-target] [--test NAME]... <package>...
#   scripts\windows\test-crates.ps1 --test overrides mct-lang-csharp mct-lang-java
#
#   --test NAME         run only that test target in each package (repeatable);
#                       without it, every test of each package runs
#   --toolchain T       Rust toolchain (default 1.96.0, the CI pin)
#   --isolated-target   build into target\test-crates instead of target\, so a
#                       parallel build in this checkout does not share a lock
#
# Exit status: 0 every run passed, 1 a run failed, 2 usage error.

$argv = @($args)
$ScriptPath = $MyInvocation.MyCommand.Path
$ScriptArgs = $args
. (Join-Path $PSScriptRoot 'lib.ps1')

$toolchain = '1.96.0'
$isolated = $false
$tests = @()
$packages = @()
$i = 0
while ($i -lt $argv.Count) {
  switch ($argv[$i]) {
    '--toolchain' {
      if ($i + 1 -ge $argv.Count) { Stop-Usage '--toolchain needs a value' }
      $toolchain = $argv[$i + 1]
      $i += 2
    }
    '--isolated-target' { $isolated = $true; $i += 1 }
    '--test' {
      if ($i + 1 -ge $argv.Count) { Stop-Usage '--test needs a test target name' }
      $tests += $argv[$i + 1]
      $i += 2
    }
    '-h' { Show-Help; exit 0 }
    '--help' { Show-Help; exit 0 }
    default {
      if ($argv[$i].StartsWith('-')) { Stop-Usage "unknown argument: $($argv[$i]) (see --help)" }
      $packages += $argv[$i]
      $i += 1
    }
  }
}

if ($packages.Count -eq 0) { Stop-Usage 'give at least one package name (see --help)' }

# A .ps1 runs in the caller's session, so the environment is restored at the end.
$savedToolchain = $env:RUSTUP_TOOLCHAIN
$savedTargetDir = $env:CARGO_TARGET_DIR
if ($isolated) { $env:CARGO_TARGET_DIR = Get-RepoPath 'target\test-crates' }
$env:RUSTUP_TOOLCHAIN = $toolchain

$log = "$LogDir/test-crates.log"
New-Log $log
$failed = $false

# One package (and optionally one of its test targets): runs cargo, prints a
# status line, and appends the run's output to the log.
function Invoke-OneRun([string]$Package, [string]$Test) {
  $cargoArgs = @('test', '-p', $Package)
  $label = $Package
  if ($Test -ne '') {
    $cargoArgs += @('--test', $Test)
    $label = "$Package/$Test"
  }
  $r = Invoke-Captured 'cargo' $cargoArgs
  $output = @(($r.Out + "`n" + $r.Err) -split '\r?\n')
  Add-Utf8Line (Get-RepoPath $log) ''
  Add-Utf8Line (Get-RepoPath $log) ('# cargo ' + ($cargoArgs -join ' '))
  foreach ($line in $output) { Add-Utf8Line (Get-RepoPath $log) $line }

  $c = Get-TestCounts $output
  $counts = "$($c.Passed) passed, $($c.Failed) failed"
  if (-not ($output | Where-Object { $_ -like 'test result:*' })) { $counts = 'no test result' }
  if ($r.ExitCode -eq 0) {
    Write-Host ('{0,-52} ok      {1}' -f $label, $counts)
    return
  }
  $script:failed = $true
  Write-Host ('{0,-52} FAILED  {1}  (full log: {2})' -f $label, $counts, $log)
  # The first compiler errors, then the names of the failing tests.
  foreach ($line in @($output | Where-Object { $_ -match '^error(\[E\d+\])?:' } | Select-Object -First 3)) {
    Write-Host "      $line"
  }
  foreach ($line in @($output | Where-Object { $_ -match '^---- .* stdout ----$' } | Select-Object -First 12)) {
    $name = $line -replace '^---- ', '' -replace ' stdout ----$', ''
    Write-Host "      x $name"
  }
}

try {
  foreach ($package in $packages) {
    if ($tests.Count -eq 0) {
      Invoke-OneRun $package ''
    } else {
      foreach ($test in $tests) { Invoke-OneRun $package $test }
    }
  }
} finally {
  $env:RUSTUP_TOOLCHAIN = $savedToolchain
  $env:CARGO_TARGET_DIR = $savedTargetDir
}

if ($failed) { exit 1 }
exit 0
