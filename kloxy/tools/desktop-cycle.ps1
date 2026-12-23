# Exercise two independently pinned offline distributions in a fresh test directory.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Package,
    [Parameter(Mandatory)][string]$Id,
    [Parameter(Mandatory)][string]$PreviousPackage,
    [Parameter(Mandatory)][string]$PreviousId,
    [string]$OutputDirectory = (Join-Path $env:TEMP ("kloxy-cycle-" + [guid]::NewGuid()))
)
$ErrorActionPreference = 'Stop'
if ($Id -eq $PreviousId) { throw 'Two distinct package identities required.' }
$Id = $Id.ToLowerInvariant()
$PreviousId = $PreviousId.ToLowerInvariant()
$root = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
Write-Output $root
$install = Join-Path $root 'Test Installation'
$evidence = Join-Path $root 'Desktop'
$report = [ordered]@{
    format = 1
    kind = 'scriptedReplay'
    release = 'open'
    status = 'failed'
    previous = $PreviousId
    package = $Id
    steps = @()
}
function Invoke-InstallStep($Action,$Identity,$Source) {
    $result = & (Join-Path $PSScriptRoot 'desktop-install.ps1') -Root $install -Action $Action -Id $Identity -Package $Source | ConvertFrom-Json
    if ($Action -eq 'Preview') {
        if ($result.active -cne $PreviousId -or $result.proposed -cne $Id -or $result.userDataChanges.Count) { throw 'Unexpected migration.' }
    } elseif ($result.active -cne $Identity) { throw 'Wrong build selected.' }
    $report.steps += [ordered]@{action=$Action;id=$Identity;version=$result.version}
    return $result
}
function Read-SavedProject($Build) {
    $project = Join-Path $evidence 'Replay\Delivery\Project.kxp'
    $json = & (Join-Path $Build.directory 'kloxy-cli.exe') open $project --json
    if ($LASTEXITCODE -ne 0 -or !$json) { throw 'Cannot reopen delivery.' }
    return $json
}
try {
    $old = Invoke-InstallStep Install $PreviousId $PreviousPackage
    [void](Invoke-InstallStep Preview $Id $Package)
    [void](Invoke-InstallStep Install $Id $Package)
    $current = Invoke-InstallStep Verify $Id $Package
    $report.versionChanged = $current.version -ne $old.version
    & (Join-Path $PSScriptRoot 'desktop-access.ps1') -Exe (Join-Path $current.directory 'kloxy.exe') -Cli (Join-Path $current.directory 'kloxy-cli.exe') -ReplayId $Id -OutputDirectory $evidence
    $access = Get-Content -LiteralPath (Join-Path $evidence 'access.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($access.status -ne 'passed' -or $access.keyboard -ne 'passed' -or $access.termination) { throw 'Desktop did not complete cleanly.' }
    $saved = Read-SavedProject $current
    $rollback = Invoke-InstallStep Rollback $PreviousId $PreviousPackage
    if ((Read-SavedProject $rollback) -cne $saved) { throw 'Rollback project mismatch.' }
    [void](Invoke-InstallStep Install $Id $Package)
    $again = Invoke-InstallStep Verify $Id $Package
    if ((Read-SavedProject $again) -cne $saved) { throw 'Reinstall project mismatch.' }
    $report.status = 'passed'
} finally {
    $report | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $root 'cycle.json') -Encoding utf8
}
