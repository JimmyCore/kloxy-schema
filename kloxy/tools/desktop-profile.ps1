# Run the existing desktop replay on a private fixture copy. Each launch has an empty user profile.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Fixture,
    [string]$LinkedFixture,
    [ValidateRange(0,3600)][int]$IdleSeconds = 0,
    [ValidateRange(1,30)][int]$Runs = 3,
    [string]$OutputDirectory = (Join-Path $env:TEMP ("kloxy-profile-" + [guid]::NewGuid()))
)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path -LiteralPath $Exe).Path
$item = Get-Item -LiteralPath $Fixture
if ($item.Extension -notin '.kxs','.ewf') { throw 'Select a KXS or EWF fixture.' }
$inputs = @($item)
$agents = @(0)
if ($LinkedFixture) {
    $linked = Get-Item -LiteralPath $LinkedFixture
    if ($item.Extension -ne '.kxs' -or $linked.Extension -ne '.ewf' -or $IdleSeconds) { throw 'Pair a native KXS with its EWF source. Run idle CPU separately.' }
    $inputs += $linked
    $agents = @(0,1)
}
$root = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
Write-Output $root
$machine = Get-CimInstance Win32_ComputerSystem
$cpu = Get-CimInstance Win32_Processor
$meta = [ordered]@{
    idleSeconds = $IdleSeconds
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
    missing = @('gpuTime','energy')
    paired = [bool]$LinkedFixture
}
$meta | ConvertTo-Json | Set-Content -Encoding UTF8 -LiteralPath (Join-Path $root 'machine.json')
$previous = @($env:APPDATA,$env:LOCALAPPDATA,$env:WEBVIEW2_USER_DATA_FOLDER,$env:KLOXY_KEYRING,$env:KLOXY_REPLAY_COPY,$env:KLOXY_REPLAY_AGENT)
try {
    $results = foreach ($n in 1..$Runs) {
      foreach ($inputFile in $inputs) {
       foreach ($agent in $agents) {
        $item = $inputFile
        $label = if ($LinkedFixture) { "$n-$($item.Extension.TrimStart('.'))-$agent" } else { "$n" }
        $dir = (New-Item -ItemType Directory -Path (Join-Path $root $label)).FullName
        $env:APPDATA = (New-Item -ItemType Directory -Path (Join-Path $dir 'settings')).FullName
        $env:LOCALAPPDATA = (New-Item -ItemType Directory -Path (Join-Path $dir 'local')).FullName
        $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $dir 'webview'
        $env:KLOXY_KEYRING = 'off'
        $copy = Join-Path $dir $item.Name
        Copy-Item -LiteralPath $item.FullName -Destination $copy -Recurse
        $env:KLOXY_REPLAY_COPY = if ($LinkedFixture) { $copy } else { $null }
        $env:KLOXY_REPLAY_AGENT = "$agent"
        $report = Join-Path $dir 'replay.json'
        $last = @{}
        $peak = 0L
        $samples = 0
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $arguments = if ($IdleSeconds) { '"{0}"' -f $copy } else { '"{0}" --bench "{1}"' -f $copy,$report }
        $app = Start-Process -FilePath $Exe -ArgumentList $arguments -PassThru -WindowStyle Hidden
        $baseline = @{}
        $elapsed = 0
        if ($IdleSeconds) {
            # Exclude startup and the initial list jobs. Use an isolated normal window without replay input.
            if ($app.WaitForExit(20000)) { throw "App closed during startup in $dir" }
        }
        while (!$app.HasExited) {
            if (!$IdleSeconds -and $clock.Elapsed.TotalMinutes -gt 15) { throw "Replay timed out. Inspect $dir and process $($app.Id)." }
            $all = Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,Name,CreationDate,KernelModeTime,UserModeTime,PrivatePageCount,ReadTransferCount,WriteTransferCount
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
                $key = "$($proc.ProcessId)-$($proc.CreationDate.Ticks)"
                if ($IdleSeconds -and !$samples) { $baseline[$key] = $proc }
                $last[$key] = $proc
                $privateBytes += $proc.PrivatePageCount
            }
            if ($IdleSeconds -and !$samples) { $clock.Restart() }
            $peak = [Math]::Max([long]$peak,[long]$privateBytes)
            $samples++
            if ($IdleSeconds -and $clock.Elapsed.TotalSeconds -ge $IdleSeconds) {
                $elapsed = $clock.Elapsed.TotalSeconds
                $app.Refresh()
                if (!$app.CloseMainWindow() -or !$app.WaitForExit(30000)) { throw "Close isolated process $($app.Id) in $dir" }
                break
            }
            Start-Sleep -Milliseconds 300
        }
        if (!($last.Values | Where-Object { $_.Name -eq 'msedgewebview2.exe' })) { throw "Missing WebView samples in $dir" }
        $data = $null
        if ($IdleSeconds) {
            if (!$elapsed -or $baseline.Count -lt 2) { throw "Incomplete idle sample in $dir" }
        } else {
            if ($app.ExitCode -or !(Test-Path -LiteralPath $report)) { throw "Replay failed in $dir" }
            $data = Get-Content -Raw -Encoding UTF8 -LiteralPath $report | ConvertFrom-Json
            if ($data.error -or $data.env.error -or !$data.env.pages) { throw "Incomplete replay in $dir" }
        }
        if ($LinkedFixture -and (!$data.resources.burst.cancelled -or $data.resources.cycles.Count -ne 10 -or $data.resources.burst.edits -ne 100 -or $data.resources.burst.reads -ne 10*$agent)) { throw "Incomplete paired replay in $dir" }
        $missing = @('KernelModeTime','UserModeTime','ReadTransferCount','WriteTransferCount','PrivatePageCount') | Where-Object {
            $counter = $_
            $last.Values | Where-Object { $null -eq $_.$counter }
        }
        $totals = $last.Values | Measure-Object -Property KernelModeTime,UserModeTime,ReadTransferCount,WriteTransferCount -Sum
        if ($IdleSeconds) {
            $initial = $baseline.Values | Measure-Object -Property KernelModeTime,UserModeTime,ReadTransferCount,WriteTransferCount -Sum
            for ($i = 0; $i -lt $totals.Count; $i++) { $totals[$i].Sum -= $initial[$i].Sum }
        }
        $cpuSeconds = ($totals[0].Sum + $totals[1].Sum) / 1e7
        [pscustomobject]@{
            Run = $n
            Format = $item.Extension
            Agent = $agent
            MissingCounters = ($missing -join ',')
            WebViews = @($last.Values | Where-Object { $_.Name -eq 'msedgewebview2.exe' }).Count
            Pages = $data.env.pages
            OpenMs = $data.env.openMs
            Samples = $samples
            Processes = $last.Count
            CpuSeconds = $cpuSeconds
            IdleSeconds = $elapsed
            IdleMachinePercent = $(if ($elapsed) { 100 * $cpuSeconds / $elapsed / $meta.threads })
            PeakPrivateBytes = $peak
            ReadBytes = $totals[2].Sum
            WriteBytes = $totals[3].Sum
        }
       }
      }
    }
    $results | Export-Csv -NoTypeInformation -LiteralPath (Join-Path $root 'runs.csv')
    $results | Format-Table -AutoSize
} finally {
    $env:APPDATA,$env:LOCALAPPDATA,$env:WEBVIEW2_USER_DATA_FOLDER,$env:KLOXY_KEYRING,$env:KLOXY_REPLAY_COPY,$env:KLOXY_REPLAY_AGENT = $previous
}
