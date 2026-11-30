# Black-box check of `mct-mcp-server --reindex-delay <VALUE>` (issue #196):
# runs the end-to-end tests in crates\mct-mcp-server\tests\reindex_delay_e2e.rs,
# which spawn the real binary over stdio against a temp project and verify that
# a saved file is indexed after the delay (not before), that `off` never
# auto-updates, and that invalid values / `--reindex-debounce-ms` are rejected.
#
# Usage:
#   scripts\windows\reindex-delay-smoke.ps1            # run the tests
#
# Exit status: 0 when every test passed, 1 otherwise (full log under
# target\script-logs\reindex-delay-smoke.log).

$argv = @($args)
$ScriptPath = $MyInvocation.MyCommand.Path
$ScriptArgs = $args
. (Join-Path $PSScriptRoot 'lib.ps1')

if ($argv.Count -gt 0) {
  if ($argv[0] -eq '-h' -or $argv[0] -eq '--help') { Show-Help; exit 0 }
  Stop-Usage "unknown argument: $($argv[0]) (see --help)"
}

$log = "$LogDir/reindex-delay-smoke.log"
New-Log $log
$code = Invoke-Logged $log 'cargo' @('test', '-p', 'mct-mcp-server', '--test', 'reindex_delay_e2e')
$lines = Get-Lines $log
if ($code -eq 0) {
  $result = @($lines | Where-Object { $_ -like 'test result:*' })
  if ($result.Count -gt 0) { Write-Host $result[-1] }
  Write-Host 'reindex-delay smoke ok'
  exit 0
}
Write-Capped (Select-WithContext $lines '^test |panicked|error' 0) 30 $log
Write-Host "reindex-delay smoke FAILED - see $log"
exit 1
