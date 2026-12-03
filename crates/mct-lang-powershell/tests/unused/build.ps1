Import-Module ./Tools.psm1

$version = Get-Version
Write-Log "building $version"
& Invoke-Hidden
$builder = [Builder]::new()
$builder.Build()
