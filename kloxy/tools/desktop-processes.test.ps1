$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'desktop-processes.ps1')
$sample = @(
    @{ProcessId=3; ParentProcessId=2; CreationDate=12}
    @{ProcessId=2; ParentProcessId=1; CreationDate=11}
    @{ProcessId=1; ParentProcessId=8; CreationDate=10}
    @{ProcessId=4; ParentProcessId=1; CreationDate=9}
    @{ProcessId=5; ParentProcessId=4; CreationDate=14}
    @{ProcessId=6; ParentProcessId=2; CreationDate=10}
)
$tree = Get-StudioProcessTree 1 $sample
if (($tree.Keys | Sort-Object) -join ',' -ne '1,2,3') { throw 'Misattributed work after process ID reuse.' }
