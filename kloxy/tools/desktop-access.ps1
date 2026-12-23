# Exercise the public sheet navigator on a disposable training copy in a dedicated Windows session.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Cli,
    [ValidateSet('h01-ch','h01-compact')][string]$Preset = 'h01-ch',
    [string]$ReplayId,
    [switch]$InspectOnly,
    [ValidateRange(1,180)][int]$TimeoutSeconds = 45,
    [string]$OutputDirectory = (Join-Path $env:TEMP ("kloxy-access-" + [guid]::NewGuid()))
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
$Exe = (Get-Item -LiteralPath $Exe).FullName
$Cli = (Get-Item -LiteralPath $Cli).FullName
if ([IO.Path]::GetFileName($Exe) -ne 'kloxy.exe' -or [IO.Path]::GetFileName($Cli) -ne 'kloxy-cli.exe') { throw 'Unexpected executable.' }
if (Get-Process -Name kloxy -ErrorAction SilentlyContinue) { throw 'Use a separate Windows test session.' }
$root = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$report = [ordered]@{
    version = 1
    keyboard = 'notRun'
    scope = if ($InspectOnly) { 'projectControls' } else { 'sheetNavigationKeyboard' }
    preset = $Preset
    executable = (Get-FileHash -LiteralPath $Exe).Hash
    cli = (Get-FileHash -LiteralPath $Cli).Hash
    culture = [Globalization.CultureInfo]::CurrentUICulture.Name
    status = 'failed'
    release = 'open'
    steps = @()
    tree = @()
}
$profileKeys = 'APPDATA','LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','KLOXY_KEYRING','KLOXY_REPLAY_COPY','KLOXY_REPLAY_AGENT'
$prior = @{}
foreach ($key in $profileKeys) { $prior[$key] = [Environment]::GetEnvironmentVariable($key) }

function Get-ProjectControl($Window, $Role, $Name) {
    $condition = [Windows.Automation.AndCondition]::new(
        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,$Role),
        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty,$Name))
    $matchesFound = $Window.FindAll([Windows.Automation.TreeScope]::Descendants,$condition)
    if ($matchesFound.Count -gt 1) { throw 'Ambiguous accessible target.' }
    if ($matchesFound.Count -eq 1) { return $matchesFound[0] }
}

function Get-RedactedTree($Window) {
    $walker = [Windows.Automation.TreeWalker]::ControlViewWalker
    $queue = [Collections.Generic.Queue[object]]::new()
    $queue.Enqueue(@($Window,0))
    $count = 0
    while ($queue.Count -and $count -lt 128) {
        $element,$depth = $queue.Dequeue()
        $info = $element.Current
        $known = if ($info.Name -in @('Projekt','Projektbaum filtern','Willkommen bei Kloxy','Name','Weiter','Links oben','Projektstruktur','Anmelden','Kein Schema geöffnet.','Blätter','Blatt, AKS, Kennzeichen')) { $info.Name } else { '' }
        [ordered]@{label=$known;depth=$depth;role=$info.ControlType.ProgrammaticName;focus=$info.HasKeyboardFocus;enabled=$info.IsEnabled;visible=(-not $info.IsOffscreen)}
        $count++
        $next = $walker.GetFirstChild($element)
        while ($next -and $queue.Count + $count -lt 128) {
            $queue.Enqueue(@($next,($depth + 1)))
            $next = $walker.GetNextSibling($next)
        }
    }
}

$app = $null
$window = $null
try {
    foreach ($key in $profileKeys[0..2]) {
        [Environment]::SetEnvironmentVariable($key,(New-Item -ItemType Directory -Path (Join-Path $root $key)).FullName)
    }
    $env:KLOXY_KEYRING = 'off'
    $env:KLOXY_REPLAY_COPY = $null
    $env:KLOXY_REPLAY_AGENT = $null
    if ($ReplayId) {
        $package = Split-Path $Exe
        if ((Split-Path $Cli) -ne $package -or $Preset -ne 'h01-ch') { throw 'Expected one package and H01-CH.' }
        $replay = Join-Path $root 'Replay'
        & node (Join-Path $PSScriptRoot 'package-replay.mjs') $package $ReplayId $replay
        if ($LASTEXITCODE -ne 0) { throw 'Installed replay failed.' }
        $result = Get-Content -LiteralPath (Join-Path $replay 'replay.json') -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($result.status -ne 'passed' -or $result.package -cne $ReplayId) { throw 'Invalid replay.' }
        $job = Join-Path $replay 'Delivery'
        $report.package = $ReplayId
        $report.revision = $result.drawing.revision
        $report.steps += 'scriptedDelivery'
    } else {
        $job = Join-Path $root 'Training'
        $receipt = & $Cli example $Preset --job $job --json
        if ($LASTEXITCODE -ne 0) { throw 'Training copy failed.' }
        $report.revision = ($receipt | ConvertFrom-Json).feedback.revision
        $report.steps += 'trainingCopy'
    }
    $drawing = (Get-Item -LiteralPath (Join-Path $job 'Project.kxs')).FullName
    $app = Start-Process -FilePath $Exe -ArgumentList ('"{0}"' -f $drawing) -WorkingDirectory $root -WindowStyle Hidden -PassThru
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 250
        $app.Refresh()
        if ($app.HasExited) { throw 'Application closed.' }
        if ($app.MainWindowHandle -eq [IntPtr]::Zero) { continue }
        $window = [Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
        if ($window.Current.ProcessId -ne $app.Id) { throw 'Wrong window.' }
        $welcome = Get-ProjectControl $window ([Windows.Automation.ControlType]::Window) 'Willkommen bei Kloxy'
        if ($welcome) {
            if ($report.steps -notcontains 'firstRun') {
                $name = Get-ProjectControl $welcome ([Windows.Automation.ControlType]::Edit) 'Name'
                $continue = Get-ProjectControl $welcome ([Windows.Automation.ControlType]::Button) 'Weiter'
                if ($name -and $continue) {
                    $name.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue('Kloxy Test')
                    Start-Sleep -Milliseconds 300
                    if ($continue.Current.IsEnabled) {
                        $continue.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
                        $report.steps += 'firstRun'
                    }
                }
            }
            continue
        }
        $nav = Get-ProjectControl $window ([Windows.Automation.ControlType]::Group) 'Projektnavigation'
        if (!$nav) { continue }
        $base = if ($Preset -eq 'h01-ch') { 100 } else { 500 }
        $sheets = @{}
        $buttons = $nav.FindAll([Windows.Automation.TreeScope]::Descendants,
            [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,[Windows.Automation.ControlType]::Button))
        foreach ($button in $buttons) {
            if ($button.Current.Name -match '^([0-9]+)\s+Heizgruppe\s') {
                $number = [int]$Matches[1]
                if ($sheets.ContainsKey($number)) { throw 'Duplicate sheet number.' }
                $sheets[$number] = $button
            }
        }
        if ($sheets.Count -ge 3 -and $timer.Elapsed.TotalSeconds -gt 5) { break }
    } while ($timer.Elapsed.TotalSeconds -lt $TimeoutSeconds)
    if ($welcome -or !$nav -or !$report.revision -or $app.HasExited) { throw 'Missing native project navigator or revision.' }
    foreach ($index in 1..3) {
        $sheet = $sheets[$base + $index]
        if (!$sheet -or $sheet.Current.IsOffscreen -or !$sheet.Current.IsEnabled) { throw 'Expected sheet unavailable.' }
        $report.steps += "sheet-$($base+$index)"
    }
    if (!$InspectOnly) {
        $first = $sheets[$base+1]
        $first.SetFocus()
        $timer.Restart()
        while (!$first.Current.HasKeyboardFocus -and !$app.HasExited -and $timer.Elapsed.TotalSeconds -lt 5) {
            Start-Sleep -Milliseconds 50
        }
        $app.Refresh()
        if ($app.HasExited -or $app.MainWindowHandle.ToInt64() -ne $window.Current.NativeWindowHandle -or $window.Current.ProcessId -ne $app.Id) { throw 'Wrong window.' }
        if (!$first.Current.HasKeyboardFocus -or ![Windows.Automation.Automation]::Compare($first,[Windows.Automation.AutomationElement]::FocusedElement)) { throw 'Sheet focus lost.' }
        [Windows.Forms.SendKeys]::SendWait('{TAB}')
        $timer.Restart()
        while (!$sheets[$base+2].Current.HasKeyboardFocus -and $timer.Elapsed.TotalSeconds -lt 5) { Start-Sleep -Milliseconds 100 }
        if (!$sheets[$base+2].Current.HasKeyboardFocus) { throw 'Unexpected keyboard focus.' }
        $report.keyboard = 'passed'
        $report.steps += 'sheetKeyboardFocus'
    }
    $report.status = 'passed'
} finally {
    if ($window) {
        try { $report.tree = @(Get-RedactedTree $window) } catch { $report.treeUnavailable = $true }
    }
    foreach ($key in $profileKeys) { [Environment]::SetEnvironmentVariable($key,$prior[$key]) }
    if ($app -and !$app.HasExited) {
        [void]$app.CloseMainWindow()
        if (!$app.WaitForExit(1500)) {
            # Windows may expose an owned modal as a separate top-level window.
            $owned = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ProcessIdProperty,$app.Id)
            $until = [Diagnostics.Stopwatch]::StartNew()
            $invoked = $false
            while (!$app.WaitForExit(250) -and $until.Elapsed.TotalSeconds -lt 10) {
                if ($invoked) { continue }
                $windows = [Windows.Automation.AutomationElement]::RootElement.FindAll([Windows.Automation.TreeScope]::Children,$owned)
                $nested = $window.FindAll([Windows.Automation.TreeScope]::Descendants,
                    [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,[Windows.Automation.ControlType]::Window))
                foreach ($dialog in (@($windows) + @($nested))) {
                    if ($dialog.Current.ProcessId -ne $app.Id -or $dialog.Current.Name -notlike 'Ungespeicherte *') { continue }
                    if ($dialog.Current.ClassName -ne '#32770') { continue }
                    $choices = @($dialog.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition) | Where-Object {
                        $_.Current.ProcessId -eq $app.Id -and $_.Current.IsEnabled -and
                        $_.Current.Name.Replace('&','') -in 'Nein','No' -and $_.Current.AutomationId -in '7','CommandButton_7'
                    })
                    if ($choices.Count -ne 1) { continue }
                    $no = $choices[0]
                    $action = $null
                    if ($no.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern,[ref]$action)) {
                        $action.Invoke()
                        $invoked = $true
                    } elseif ($no.Current.IsKeyboardFocusable) {
                        $no.SetFocus()
                        Start-Sleep -Milliseconds 150
                        if ($no.Current.HasKeyboardFocus -and [Windows.Automation.Automation]::Compare($no,[Windows.Automation.AutomationElement]::FocusedElement)) {
                            [Windows.Forms.SendKeys]::SendWait(' ')
                            $invoked = $true
                        }
                    }
                    if ($invoked) {
                        $report.steps += 'discardDisposableEdits'
                        break
                    }
                }
            }
            if (!$app.HasExited) {
                $report.status = 'failed'
                $report.termination = 'testProcessOnly'
                $app.Kill()
                [void]$app.WaitForExit(5000)
            }
        }
    }
    $report | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $root 'access.json') -Encoding utf8
}
if ($report.status -ne 'passed') { throw 'Desktop probe incomplete.' }
