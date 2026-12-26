# Exercise the observation loop without opening Studio or sending system keys.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
. (Join-Path $PSScriptRoot 'desktop-focus.ps1')

function New-TestButton($name) {
    [pscustomobject]@{Current=[pscustomobject]@{Name=$name; HasKeyboardFocus=$true; IsEnabled=$true; IsOffscreen=$false}}
}
$old = New-TestButton '102 Heizgruppe West'
$fresh = New-TestButton '102 Heizgruppe West'
$nav = [pscustomobject]@{ Buttons=@($old, $fresh) }
$nav | Add-Member ScriptMethod FindAll { param($scope,$condition) $this.Buttons }
try { Get-SheetButtons $nav; throw 'Duplicate accepted.' }
catch { if ($_.Exception.Message -ne 'Duplicate sheet number.') { throw } }

$app = [pscustomobject]@{Id=51; MainWindowHandle=[IntPtr]24; HasExited=$false}
$app | Add-Member ScriptMethod Refresh {}
$window = [pscustomobject]@{Current=[pscustomobject]@{ProcessId=52; NativeWindowHandle=24}}
try { Wait-SheetFocus $app $window 102; throw 'Wrong process accepted.' }
catch { if ($_.Exception.Message -ne 'Wrong window.') { throw } }

# Simulate a stale node claiming focus, a WebView rebuild and a new live node.
$window.Current.ProcessId = 51
$script:attempt = 0
function Test-SystemFocus($target) { return [object]::ReferenceEquals($target,$fresh) }
function Get-ProjectControl {
    $script:attempt++
    switch ($script:attempt) {
        1 { $nav.Buttons = @($old) }
        2 { throw [Windows.Automation.ElementNotAvailableException]::new() }
        3 { $nav.Buttons = @($fresh, (New-TestButton 'Other')) }
        default { throw 'Did not recognise live focus.' }
    }
    return $nav
}
$live = Wait-SheetFocus $app $window 102
if ($live.Count -ne 1 -or ![object]::ReferenceEquals($live[102],$fresh)) { throw 'Stale sheet accepted.' }
