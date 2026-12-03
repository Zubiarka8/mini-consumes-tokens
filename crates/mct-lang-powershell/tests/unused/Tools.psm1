function Write-Log {
    param([string]$Message)
    Write-Host $Message
}

function Get-Version {
    return (Get-Content -Path "VERSION")
}

function Invoke-Hidden {
    Write-Log "hidden"
}

function Remove-Unused {
    Write-Host "never called"
}

function Export-Report {
    param([string]$Path)
    Write-Log "report $Path"
}

class Builder {
    [string] Build() { return "ok" }
}

class UnusedBuilder {
    [string] Build() { return "no" }
}

Export-ModuleMember -Function Export-Report
