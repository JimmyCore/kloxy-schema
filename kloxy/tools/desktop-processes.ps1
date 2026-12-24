# Windows reuses process IDs. A surviving process can name a former owner of
# the same ID as its parent. Require creation order along every parent chain.
function Get-StudioProcessTree([int]$RootId, $Processes) {
    $tree = @{}
    $rootProcess = $Processes | Where-Object { $_.ProcessId -eq $RootId }
    if (!$rootProcess.CreationDate) { throw "Missing application start time for $RootId" }
    $tree[$RootId] = $rootProcess.CreationDate
    do {
        $count = $tree.Count
        foreach ($proc in $Processes) {
            $parent = $tree[[int]$proc.ParentProcessId]
            if ($parent -and $proc.CreationDate -ge $parent) {
                $tree[[int]$proc.ProcessId] = $proc.CreationDate
            }
        }
    } while ($count -ne $tree.Count)
    return $tree
}
