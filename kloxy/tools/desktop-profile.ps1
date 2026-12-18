# Run the existing desktop replay on a private fixture copy. Each launch has an empty user profile.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Fixture,
    [ValidateRange(1,30)][int]$Runs = 3,
    [string]$OutputDirectory = (Join-Path $env:TEMP ("kloxy-profile-" + [guid]::NewGuid()))
)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path -LiteralPath $Exe).Path
$item = Get-Item -LiteralPath $Fixture
if ($item.Extension -notin '.kxs','.ewf') { throw 'Select a KXS or EWF fixture.' }
$root = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
Write-Output $root
$machine = Get-CimInstance Win32_ComputerSystem
$cpu = Get-CimInstance Win32_Processor
$meta = [ordered]@{
    build = (Get-FileHash -LiteralPath $Exe).Hash
    fixture = $item.Name
    cpu = $cpu.Name
    cores = $cpu.NumberOfCores
    threads = $machine.NumberOfLogicalProcessors
    ram = $machine.TotalPhysicalMemory
    graphics = (Get-CimInstance Win32_VideoController).Name
    power = (powercfg /getactivescheme | Out-String).Trim()
    gpuTime = $null
    energy = $null
}
$meta | ConvertTo-Json | Set-Content -Encoding UTF8 -LiteralPath (Join-Path $root 'machine.json')
$previous = @($env:APPDATA,$env:WEBVIEW2_USER_DATA_FOLDER,$env:KLOXY_KEYRING)
try {
    $results = foreach ($n in 1..$Runs) {
        $dir = (New-Item -ItemType Directory -Path (Join-Path $root "$n")).FullName
        $env:APPDATA = (New-Item -ItemType Directory -Path (Join-Path $dir 'settings')).FullName
        $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $dir 'webview'
        $env:KLOXY_KEYRING = 'off'
        $copy = Join-Path $dir $item.Name
        Copy-Item -LiteralPath $item.FullName -Destination $copy -Recurse
        $report = Join-Path $dir 'replay.json'
        $last = @{}
        $peak = 0L
        $samples = 0
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $app = Start-Process -FilePath $Exe -ArgumentList ('"{0}" --bench "{1}"' -f $copy,$report) -PassThru -WindowStyle Hidden
        while (!$app.HasExited) {
            if ($clock.Elapsed.TotalMinutes -gt 15) { throw "Replay timed out. Inspect $dir and process $($app.Id)." }
            $all = Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,CreationDate,KernelModeTime,UserModeTime,PrivatePageCount,ReadTransferCount,WriteTransferCount
            $tree = @{}
            $tree[[int]$app.Id] = $true
            do {
                $count = $tree.Count
                foreach ($proc in $all) {
                    if ($tree.ContainsKey([int]$proc.ParentProcessId)) { $tree[[int]$proc.ProcessId] = $true }
                }
            } while ($count -ne $tree.Count)
            $privateBytes = 0L
            foreach ($proc in $all) {
                if (!$tree.ContainsKey([int]$proc.ProcessId)) { continue }
                $last["$($proc.ProcessId)-$($proc.CreationDate.Ticks)"] = $proc
                $privateBytes += $proc.PrivatePageCount
            }
            $peak = [Math]::Max([long]$peak,[long]$privateBytes)
            $samples++
            Start-Sleep -Milliseconds 300
        }
        if ($app.ExitCode -ne 0 -or !(Test-Path -LiteralPath $report)) { throw "Replay failed in $dir" }
        $data = Get-Content -Raw -Encoding UTF8 -LiteralPath $report | ConvertFrom-Json
        if ($data.env.error -or !$data.env.pages -or $last.Count -lt 2) { throw "Incomplete replay or missing WebView samples in $dir" }
        $totals = $last.Values | Measure-Object -Property KernelModeTime,UserModeTime,ReadTransferCount,WriteTransferCount -Sum
        [pscustomobject]@{
            Run = $n
            Pages = $data.env.pages
            OpenMs = $data.env.openMs
            Samples = $samples
            Processes = $last.Count
            CpuSeconds = ($totals[0].Sum + $totals[1].Sum) / 1e7
            PeakPrivateBytes = $peak
            ReadBytes = $totals[2].Sum
            WriteBytes = $totals[3].Sum
        }
    }
    $results | Export-Csv -NoTypeInformation -LiteralPath (Join-Path $root 'runs.csv')
    $results | Format-Table -AutoSize
} finally {
    $env:APPDATA,$env:WEBVIEW2_USER_DATA_FOLDER,$env:KLOXY_KEYRING = $previous
}
