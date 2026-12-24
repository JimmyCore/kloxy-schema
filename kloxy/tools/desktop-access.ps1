# Exercise the public planning and selection workflow on a disposable training copy in a dedicated Windows session.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Cli,
    [ValidateSet('h01-ch','h01-compact')][string]$Preset = 'h01-ch',
    [string]$ReplayId,
    [switch]$InspectOnly,
    [ValidateSet('de-CH','en-US')][string]$BrowserLanguage = 'de-CH',
    [ValidateSet('1','1.25')][string]$DisplayScale = '1',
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
    phase = "opening"
    version = 3
    keyboard = 'notRun'
    monitor = [Windows.Forms.SystemInformation]::PrimaryMonitorSize.ToString()
    focus = 'unknown'
    scope = if ($InspectOnly) { 'projectControls' } else { 'planningAndSelection' }
    preset = $Preset
    executable = (Get-FileHash -LiteralPath $Exe).Hash
    cli = (Get-FileHash -LiteralPath $Cli).Hash
    culture = [Globalization.CultureInfo]::CurrentUICulture.Name
    status = 'failed'
    release = 'open'
    steps = @()
    tree = @()
}
$profileKeys = 'APPDATA','LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','KLOXY_KEYRING','KLOXY_REPLAY_COPY','KLOXY_REPLAY_AGENT','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'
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

function Wait-AccessibleControl {
    param([string]$Id, [string]$Label, [string]$Role, [switch]$Focused)
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    do {
        $app.Refresh()
        if ($app.HasExited -or $app.MainWindowHandle.ToInt64() -ne $window.Current.NativeWindowHandle -or $window.Current.ProcessId -ne $app.Id) { throw 'Wrong window.' }
        $field = if ($Id) { [Windows.Automation.AutomationElement]::AutomationIdProperty } else { [Windows.Automation.AutomationElement]::NameProperty }
        $value = if ($Id) { $Id } else { $Label }
        $condition = [Windows.Automation.PropertyCondition]::new($field,$value)
        $found = @($window.FindAll([Windows.Automation.TreeScope]::Descendants,$condition) | Where-Object {
            $_.Current.IsEnabled -and (!$Role -or $_.Current.ControlType.ProgrammaticName -eq "ControlType.$Role")
        })
        if ($found.Count -gt 1) { throw 'Ambiguous target.' }
        if ($found.Count -eq 1 -and $found[0].Current.IsOffscreen) {
            $scroll = $null
            if ($found[0].TryGetCurrentPattern([Windows.Automation.ScrollItemPattern]::Pattern,[ref]$scroll)) { $scroll.ScrollIntoView() }
            Start-Sleep -Milliseconds 150
            continue
        }
        if ($found.Count -eq 1 -and (!$Focused -or $found[0].Current.HasKeyboardFocus)) { return $found[0] }
        Start-Sleep -Milliseconds 120
    } while ($deadline.Elapsed.TotalSeconds -lt $TimeoutSeconds)
    throw ('Accessible target unavailable: ' + $Id + $Label)
}

function Send-VerifiedKey {
    param($Element, [string]$Key)
    $app.Refresh()
    $focused = [Windows.Automation.AutomationElement]::FocusedElement
    if ($app.HasExited -or $app.MainWindowHandle.ToInt64() -ne $window.Current.NativeWindowHandle -or $window.Current.ProcessId -ne $app.Id -or
        !$Element.Current.HasKeyboardFocus -or !$Element.Current.IsEnabled -or $Element.Current.IsOffscreen -or
        ![Windows.Automation.Automation]::Compare($Element,$focused)) { throw 'Focus left test control.' }
    $walker = [Windows.Automation.TreeWalker]::RawViewWalker
    for ($depth=0; $depth -lt 64 -and $focused; $depth++) {
        if ([Windows.Automation.Automation]::Compare($window,$focused)) {
            [Windows.Forms.SendKeys]::SendWait($Key)
            return
        }
        $focused = $walker.GetParent($focused)
    }
    throw 'Focus outside test window.'
}

function Invoke-KeyboardAction {
    param($Control,[string]$Key = '{ENTER}')
    if ($Key -eq '{ENTER}' -and $Control.Current.ControlType -eq [Windows.Automation.ControlType]::Button) {
        $action=$null
        if ($Control.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern,[ref]$action)) {
            if (!$Control.Current.IsEnabled -or $Control.Current.IsOffscreen) {throw 'Blocked control.'}
            $action.Invoke()
            Start-Sleep -Milliseconds 550
            return
        }
    }
    $Control.SetFocus()
    Start-Sleep -Milliseconds 220
    Send-VerifiedKey $Control $Key
    Start-Sleep -Milliseconds 350
}

function Get-SavedProject {
    $files = @(Get-Item -LiteralPath (Join-Path $job 'Project.kxp')) + @(Get-ChildItem -LiteralPath $drawing -Recurse -File | Sort-Object FullName)
    if ($files.Count -lt 2) { throw 'Saved project missing.' }
    return (($files | ForEach-Object { $_.FullName + '=' + (Get-FileHash -LiteralPath $_.FullName).Hash }) -join '|')
}

function Test-Display {
    $report.phase = 'display'
    $zoom = Wait-AccessibleControl -Id 'drawing-zoom'
    if ($zoom.Current.HelpText -notmatch '([a-z]{2}(?:-[a-z]{2})?)\s+\S+\s+(\d+) %$') { throw 'WebView settings unavailable.' }
    $report.effectiveLanguage = $Matches[1]
    $report.effectiveScale = [int]$Matches[2] / 100
    $report.requestedLanguage = $BrowserLanguage
    $report.requestedScale = [double]$DisplayScale
    $report.steps += 'webViewSettings'
}

function Test-BlockedApproval {
    $report.phase = 'approval'
    $saved = Get-SavedProject
    Invoke-KeyboardAction (Wait-AccessibleControl -Label 'Generierung und Bausteine' -Role Button)
    [void](Wait-AccessibleControl -Id 'release-blocker-H01')
    $control = $window.FindFirst([Windows.Automation.TreeScope]::Descendants,
        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::AutomationIdProperty,'release-H01'))
    if (!$control -or $control.Current.IsEnabled -or $control.Current.Name -ne 'Freigeben') { throw 'Incomplete plant can be released.' }
    $action = $null
    if ($control.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern,[ref]$action)) {
        try { $action.Invoke(); throw 'Blocked approval accepted.' }
        catch [Windows.Automation.ElementNotEnabledException] {}
    }
    Invoke-KeyboardAction (Wait-AccessibleControl -Label ("Zur"+[char]252+"ck") -Role Button)
    if ((Get-SavedProject) -cne $saved) { throw 'Blocked approval changed saved project.' }
    $report.steps += 'blockedApprovalUnchanged'
}

function Set-AccessibleValue($Control, [string]$Text) {
    $inputValue = $Control.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern)
    $inputValue.SetValue($Text)
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while (($inputValue.Current.Value -replace '\r','') -cne $Text -and $timer.Elapsed.TotalSeconds -lt 3) { Start-Sleep -Milliseconds 100 }
    if (($inputValue.Current.Value -replace '\r','') -cne $Text) { throw 'Field did not accept the value.' }
}

function Test-SheetChanges($Entry) {
    $report.phase = 'sheetComparison'
    $saved = Get-SavedProject
    Set-AccessibleValue $Entry 'H01.PU001;Leistung;1,5;Vorgeschlagen'
    Invoke-KeyboardAction (Wait-AccessibleControl -Id 'planning-preview')
    $content = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,[Windows.Automation.ControlType]::ListItem)
    $expected = if ($ReplayId) {
        "450 W Vorgeschlagen $([char]8594) 450 W Widerspruch $([char]183) Alternative 1.5 kW"
    } else {
        "$([char]8211) $([char]8594) 1.5 kW Vorgeschlagen"
    }
    foreach ($page in ($base+1),($base+3)) {
        $section = Wait-AccessibleControl -Id "planning-sheet-$page"
        $lines = @($section.FindAll([Windows.Automation.TreeScope]::Descendants,$content) | ForEach-Object { $_.Current.Name })
        if ($section.Current.Name -ne "Blatt $page" -or $lines -notcontains "H01.PU001 $([char]183) Leistung $([char]183) $expected") {
            throw "Missing pump power comparison on sheet $page."
        }
        $report.steps += "compare-$page"
    }
    Invoke-KeyboardAction (Wait-AccessibleControl -Label 'Verwerfen' -Role Button)
    Set-AccessibleValue (Wait-AccessibleControl -Label 'Planungszeilen' -Role Edit) ''
    if ((Get-SavedProject) -cne $saved) { throw 'Cancelled change modified project.' }
}

function Open-PlanningQuestions {
    [void](Wait-AccessibleControl -Label 'Planungszeilen' -Role Edit)
    $summary = Wait-AccessibleControl -Id 'planning-questions'
    $expand = $null
    if ($summary.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern,[ref]$expand)) {
        if ($expand.Current.ExpandCollapseState -eq [Windows.Automation.ExpandCollapseState]::Collapsed) { $expand.Expand() }
    } else {
        Invoke-KeyboardAction $summary ' '
    }
}

function Test-PlanningControls {
    $report.phase = 'catalogue'
    Invoke-KeyboardAction (Wait-AccessibleControl -Id 'navigate-products')
    $search = Wait-AccessibleControl -Label 'Suche im Katalog' -Role Edit
    Set-AccessibleValue $search 'Pumpe'
    $report.steps += 'productQuery'
    Invoke-KeyboardAction $search '{ESC}'
    $report.phase = 'decisions'
    Invoke-KeyboardAction (Wait-AccessibleControl -Id 'navigate-decisions')
    Test-BlockedApproval
    Invoke-KeyboardAction (Wait-AccessibleControl -Label 'Anlagenplanung' -Role Button)
    $disabled = $window.FindFirst([Windows.Automation.TreeScope]::Descendants,
        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::AutomationIdProperty,'planning-preview'))
    if (!$disabled -or $disabled.Current.IsEnabled) { throw 'Empty proposal was available.' }
    $report.steps += 'emptyProposalBlocked'
    $entry = Wait-AccessibleControl -Label 'Planungszeilen' -Role Edit
    Set-AccessibleValue (Wait-AccessibleControl -Label 'Autor' -Role Edit) 'Test'
    Test-SheetChanges $entry
    $entry = Wait-AccessibleControl -Label 'Planungszeilen' -Role Edit
    Set-AccessibleValue $entry "H77;Anlage;Heizgruppe`nH77;Medium;Wasser;Vorgeschlagen"
    $draft = $entry.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value
    if ($draft -notmatch '^H77;Anlage;Heizgruppe\s+H77;Medium;Wasser;Vorgeschlagen$') { throw 'Planning entry mismatch.' }
    Invoke-KeyboardAction (Wait-AccessibleControl -Id 'planning-preview')
    $discard = Wait-AccessibleControl -Label 'Verwerfen' -Role Button
    $report.steps += 'proposal'
    Invoke-KeyboardAction $discard
    $entry = Wait-AccessibleControl -Label 'Planungszeilen' -Role Edit
    $report.steps += 'cancelProposal'
    $report.phase = 'defer'
    if ($entry.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value -ne $draft) {throw 'Lost draft.'}
    Invoke-KeyboardAction (Wait-AccessibleControl -Id 'planning-preview')
    Invoke-KeyboardAction (Wait-AccessibleControl -Id 'planning-apply')
    Open-PlanningQuestions
    Invoke-KeyboardAction (Wait-AccessibleControl -Id 'decision-H77-medium-review')
    Invoke-KeyboardAction (Wait-AccessibleControl -Id 'planning-apply')
    [void](Wait-AccessibleControl -Id 'decision-H77-medium-resume')
    $report.steps += 'deferredMedium'
    Invoke-KeyboardAction (Wait-AccessibleControl -Label ("Zur"+[char]252+"ck") -Role Button)
    Invoke-KeyboardAction (Wait-AccessibleControl -Label 'Anlagenplanung' -Role Button)
    [void](Wait-AccessibleControl -Label 'Planungszeilen' -Role Edit)
    $report.steps += 'resumePlanning'
    Invoke-KeyboardAction (Wait-AccessibleControl -Label ("Zur"+[char]252+"ck") -Role Button)
    Invoke-KeyboardAction ([Windows.Automation.AutomationElement]::FocusedElement) '{ESC}'
}

function Test-SelectionControls {
    $report.phase = 'objects'
    Invoke-KeyboardAction (Wait-AccessibleControl -Id 'navigate-objects')
    Invoke-KeyboardAction (Wait-AccessibleControl -Id 'devices-objekte')
    $row = Wait-AccessibleControl -Id "drawing-object-$($base+2)-device-0"
    Invoke-KeyboardAction $row
    $report.phase = 'inspector'
    [void](Wait-AccessibleControl -Id 'selection-inspector')
    $summary = Wait-AccessibleControl -Id 'selection-summary'
    $report.steps += 'inspectSelection'
    $zoom = (Wait-AccessibleControl -Id 'drawing-zoom').Current.Name
    $previous = $summary.Current.Name
    if ($zoom -notmatch '^([0-9]+) %') { throw 'Missing zoom percentage.' }
    $initial = [int]$Matches[1]
    Invoke-KeyboardAction (Wait-AccessibleControl -Id 'drawing-zoom')
    Invoke-KeyboardAction (Wait-AccessibleControl -Label 'Verkleinern Strg+-' -Role Button)
    $changed = [Diagnostics.Stopwatch]::StartNew()
    do {
        $level = (Wait-AccessibleControl -Id 'drawing-zoom').Current.Name
        if ($level -match '^([0-9]+) %' -and [int]$Matches[1] -lt $initial) { break }
        if ($changed.Elapsed.TotalSeconds -ge 5) { throw 'Zoom did not decrease.' }
        Start-Sleep -Milliseconds 100
    } while ($true)
    $current = Wait-AccessibleControl -Id 'selection-summary'
    if ($current.Current.Name -ne $previous) { throw 'Zoom changed selection.' }
    $report.steps += 'zoomSelection'
    $inspector = Wait-AccessibleControl -Id 'selection-inspector'
    $content = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,[Windows.Automation.ControlType]::Text)
    $prior = ($inspector.FindAll([Windows.Automation.TreeScope]::Descendants,$content) | ForEach-Object { $_.Current.Name }) -join '|'
    $saved = Get-SavedProject
    $obsolete = Wait-AccessibleControl -Id 'selection-delete'
    $delete = $obsolete.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
    $other = Wait-AccessibleControl -Id "drawing-object-$($base+2)-device-1"
    Invoke-KeyboardAction $other
    [void](Wait-AccessibleControl -Id 'selection-summary')
    $transition = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 100
        $inspector = Wait-AccessibleControl -Id 'selection-inspector'
        $newText = ($inspector.FindAll([Windows.Automation.TreeScope]::Descendants,$content) | ForEach-Object { $_.Current.Name }) -join '|'
    } while ((!$newText -or $newText -eq $prior) -and $transition.Elapsed.TotalSeconds -lt 5)
    if (!$prior -or !$newText -or $newText -eq $prior) {throw 'Inspector did not follow the new selection.'}
    $report.steps += 'changedSelection'
    $report.phase = 'staleSelection'
    $live = Wait-AccessibleControl -Id 'selection-delete'
    if ([Windows.Automation.Automation]::Compare($obsolete,$live)) { throw 'Old selection action still active.' }
    try { $delete.Invoke(); throw 'Stale delete accepted.' }
    catch [Windows.Automation.ElementNotAvailableException] {}
    $current = ($inspector.FindAll([Windows.Automation.TreeScope]::Descendants,$content) | ForEach-Object { $_.Current.Name }) -join '|'
    if ($current -cne $newText -or (Get-SavedProject) -cne $saved) { throw 'Stale selection modified the drawing.' }
    $report.steps += 'staleSelectionUnchanged'
}

function Test-ReopenSelection {
    $report.phase = 'save'
    Invoke-KeyboardAction (Wait-AccessibleControl -Label 'Projektansicht' -Role Button)
    $pages = Wait-AccessibleControl -Label ("Projekt "+[char]183+" Bl"+[char]228+"tter")
    Invoke-KeyboardAction $pages
    $save = Wait-AccessibleControl -Label 'Speichern' -Role Button
    Invoke-KeyboardAction $save
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    while ($save.Current.IsEnabled) {
        if ($deadline.Elapsed.TotalSeconds -ge $TimeoutSeconds) { throw 'Project still has unsaved changes.' }
        Start-Sleep -Milliseconds 100
    }
    if (!$app.CloseMainWindow() -or !$app.WaitForExit(8000)) { throw 'Application did not close cleanly after save.' }
    $report.steps += 'saveCopy'
    $script:app = Start-Process -FilePath $Exe -ArgumentList ('"{0}"' -f $drawing) -WorkingDirectory $root -WindowStyle Hidden -PassThru
    $script:window = $null
    $report.phase = 'reopen'
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 200
        $app.Refresh()
        if ($app.HasExited) { throw 'Application exited on reopen.' }
        if ($app.MainWindowHandle -ne [IntPtr]::Zero) {
            $candidate = [Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
            if ($candidate.Current.ProcessId -eq $app.Id -and (Get-ProjectControl $candidate ([Windows.Automation.ControlType]::TabItem) 'Projekt')) { $script:window = $candidate }
        }
    } while (!$window -and $deadline.Elapsed.TotalSeconds -lt $TimeoutSeconds)
    if (!$window -or $window.Current.ProcessId -ne $app.Id) { throw 'Reopen failed.' }
    Start-Sleep -Milliseconds 2000
    $welcome = Get-ProjectControl $window ([Windows.Automation.ControlType]::Window) 'Willkommen bei Kloxy'
    if ($welcome) {
        $name = Get-ProjectControl $welcome ([Windows.Automation.ControlType]::Edit) 'Name'
        $name.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue('Kloxy Test')
        Start-Sleep -Milliseconds 400
        Invoke-KeyboardAction (Wait-AccessibleControl -Label 'Weiter' -Role Button)
    }
    if (!(Get-ProjectControl $window ([Windows.Automation.ControlType]::Group) 'Projektnavigation')) {
        $project = Wait-AccessibleControl -Label 'Projekt' -Role TabItem
        Invoke-KeyboardAction $project
    }
    Start-Sleep -Milliseconds 400
    Invoke-KeyboardAction (Wait-AccessibleControl -Id 'navigate-decisions')
    Invoke-KeyboardAction (Wait-AccessibleControl -Label 'Anlagenplanung' -Role Button)
    Open-PlanningQuestions
    [void](Wait-AccessibleControl -Id 'decision-H77-medium-resume')
    $report.steps += 'reopenedDeferredChoice'
    Invoke-KeyboardAction (Wait-AccessibleControl -Label ("Zur"+[char]252+"ck") -Role Button)
    Invoke-KeyboardAction ([Windows.Automation.AutomationElement]::FocusedElement) '{ESC}'
}

function Test-WorkspaceKeyboard {
    param($Sheets, [int]$Base)
    $report.phase = 'sheetActivation'
    foreach ($offset in 1,3,2) {
        $target = $Sheets[$Base+$offset]
        Invoke-KeyboardAction $target
        $activation = [Diagnostics.Stopwatch]::StartNew()
        while (!$target.Current.Name.EndsWith('aktiv') -and $activation.Elapsed.TotalSeconds -lt 5) { Start-Sleep -Milliseconds 100 }
        if (!$target.Current.Name.EndsWith('aktiv')) { throw 'Sheet activation not reflected in the navigator.' }
        $report.steps += "activate-$($Base+$offset)"
    }
    $nav = Wait-AccessibleControl -Label 'Projektnavigation' -Role Group
    $nav.SetFocus()
    Start-Sleep -Milliseconds 200
    $wrongRoot = [Windows.Automation.AutomationElement]::RootElement
    $refused = & {
        $window = $wrongRoot
        try { Wait-AccessibleControl -Id 'navigate-decisions'; return $false }
        catch { if ($_.Exception.Message -ne 'Wrong window.') { throw }; return $true }
    }
    if ($refused -ne $true) { throw 'Unexpected window accepted.' }
    $report.steps += 'wrongWindowRejected'
    $refused = $false
    try { Send-VerifiedKey $Sheets[$Base+2] '{TAB}' } catch {
        if ($_.Exception.Message -ne 'Focus left test control.') { throw }
        $refused = $true
    }
    if (!$refused) {throw 'Stale keyboard focus accepted.'}
    $report.steps += 'staleFocusRejected'
    Send-VerifiedKey $nav '{F6}'
    $transition = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 100
        $next = [Windows.Automation.AutomationElement]::FocusedElement
    } while ([Windows.Automation.Automation]::Compare($nav,$next) -and $transition.Elapsed.TotalSeconds -lt 5)
    if ([Windows.Automation.Automation]::Compare($nav,$next)) { throw 'Workspace focus did not advance.' }
    Send-VerifiedKey $next '+{F6}'
    [void](Wait-AccessibleControl -Label 'Projektnavigation' -Role Group -Focused)
    $report.steps += 'workspaceFocusRoundTrip'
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
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--lang=$BrowserLanguage --force-device-scale-factor=$DisplayScale"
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
        Send-VerifiedKey $first '{TAB}'
        $timer.Restart()
        while (!$sheets[$base+2].Current.HasKeyboardFocus -and $timer.Elapsed.TotalSeconds -lt 5) { Start-Sleep -Milliseconds 100 }
        if (!$sheets[$base+2].Current.HasKeyboardFocus) { throw 'Unexpected keyboard focus.' }
        Test-Display
        Test-WorkspaceKeyboard $sheets $base
        Test-PlanningControls
        Test-SelectionControls
        Test-ReopenSelection
        $report.keyboard = 'passed'
        $report.steps += 'sheetKeyboardFocus'
    }
    $report.phase = "complete"
    $report.status = 'passed'
} finally {
    if ($window) {
        try { $report.focus = [Windows.Automation.AutomationElement]::FocusedElement.Current.ControlType.ProgrammaticName; $report.tree = @(Get-RedactedTree $window) } catch { $report.treeUnavailable = $true }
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
