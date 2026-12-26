function Get-SheetButtons($nav) {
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
    return $sheets
}

# The WebView can replace its accessibility nodes during initial layout. Observe
# the live navigator and the system focus together. Never send Tab a second time.
function Wait-SheetFocus($app, $window, [int]$Number) {
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    do {
        $app.Refresh()
        if ($app.HasExited -or $app.MainWindowHandle.ToInt64() -ne $window.Current.NativeWindowHandle -or $window.Current.ProcessId -ne $app.Id) { throw 'Wrong window.' }
        try {
            $navigator = Get-ProjectControl $window ([Windows.Automation.ControlType]::Group) 'Projektnavigation'
            if ($navigator) {
                $live = Get-SheetButtons $navigator
                $target = $live[$Number]
                if ($target -and $target.Current.HasKeyboardFocus -and $target.Current.IsEnabled -and
                    !$target.Current.IsOffscreen -and (Test-SystemFocus $target)) {
                    return $live
                }
            }
        } catch [Windows.Automation.ElementNotAvailableException] {
            # The next observation starts at the window again.
        }
        Start-Sleep -Milliseconds 100
    } while ($deadline.Elapsed.TotalSeconds -lt 5)
    throw "Keyboard focus did not reach sheet $Number."
}

function Test-SystemFocus($target) {
    $focused = [Windows.Automation.AutomationElement]::FocusedElement
    return $focused -and [Windows.Automation.Automation]::Compare($target,$focused)
}
