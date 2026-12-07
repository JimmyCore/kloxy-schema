<#
.SYNOPSIS
  Löscht die Build-Ordner (target\debug) im Hauptordner und in allen Arbeitsbäumen, in denen gerade nichts baut.

.DESCRIPTION
  Jeder Arbeitsbaum hat einen eigenen Build-Ordner, und der wächst mit jeder Änderung (alte Testprogramme bleiben
  liegen). Gelöscht wird nur, was Cargo jederzeit neu erzeugt; der nächste Build dauert dann länger.

  Ein Build-Ordner bleibt stehen, wenn
    - Cargo ihn gerade sperrt (.cargo-lock offen),
    - in den letzten -RuheMinuten etwas hineingeschrieben wurde (eine andere Sitzung arbeitet),
    - ein Programm daraus läuft (Testlauf, msdesk.exe).

  Andere Ordner unter target (Testprofile, Aufnahmen) bleiben immer unberührt. Der Release-Ordner (msdesk.exe, MSI)
  nur mit -Release.

.PARAMETER Probe
  Nur anzeigen, was gelöscht würde, mit Grösse. Nichts löschen.

.PARAMETER Release
  Auch target\release löschen (danach msdesk.exe und MSI neu bauen).

.PARAMETER RuheMinuten
  So lange muss ein Build-Ordner unberührt sein, damit er gelöscht wird. Standard 15.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File macschema-rs\tools\aufraeumen.ps1 -Probe
  powershell -ExecutionPolicy Bypass -File macschema-rs\tools\aufraeumen.ps1
#>
param(
    [switch]$Probe,
    [switch]$Release,
    [ValidateRange(0, 1440)][int]$RuheMinuten = 15
)

$ErrorActionPreference = 'Stop'
$main = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)          # ki-eplanung

function Get-FreeGB { [math]::Round((Get-PSDrive ($main.Substring(0, 1))).Free / 1GB, 1) }

function Get-SizeGB([string]$Dir) {
    $s = (Get-ChildItem $Dir -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum
    [math]::Round($s / 1GB, 1)
}

# Warum ein Build-Ordner gerade nicht gelöscht werden darf; leer = frei
function Get-BusyReason([string]$Dir, $Procs) {
    $lock = Join-Path $Dir '.cargo-lock'
    if (Test-Path $lock) {
        try { ([IO.File]::Open($lock, 'Open', 'ReadWrite', 'None')).Close() } catch { return 'Cargo baut gerade' }
    }
    $limit = (Get-Date).AddMinutes(-$RuheMinuten)
    foreach ($sub in @('deps', 'build', 'incremental', '.fingerprint')) {
        $p = Join-Path $Dir $sub
        if (-not (Test-Path $p)) { continue }
        $recent = Get-ChildItem $p -Force -ErrorAction SilentlyContinue | Where-Object { $_.LastWriteTime -gt $limit } | Select-Object -First 1
        if ($recent) { return "vor weniger als $RuheMinuten Minuten benutzt" }
    }
    $prefix = $Dir.TrimEnd('\') + '\'
    $run = $Procs | Where-Object { $_.ExecutablePath -and $_.ExecutablePath.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) } | Select-Object -First 1
    if ($run) { return "Programm läuft: $($run.Name)" }
    return ''
}

# Hauptordner und Arbeitsbäume (git kennt sie alle)
$trees = @(git -C $main worktree list --porcelain | Where-Object { $_ -like 'worktree *' } | ForEach-Object { $_.Substring(9) -replace '/', '\' })
if (-not $trees) { $trees = @($main) }

$profiles = @('debug')
if ($Release) { $profiles += 'release' }

$candidates = @()
foreach ($t in $trees) {
    foreach ($p in $profiles) { $candidates += Join-Path $t "macschema-rs\target\$p" }
}
# alter Build-Ordner direkt im Projektordner (dort gibt es kein Cargo-Projekt)
if (-not (Test-Path (Join-Path $main 'Cargo.toml'))) { $candidates += Join-Path $main 'target' }

$procs = @(Get-CimInstance Win32_Process | Select-Object Name, ExecutablePath)
$before = Get-FreeGB
$found = $false

foreach ($c in $candidates) {
    if (-not (Test-Path $c)) { continue }
    $found = $true
    $why = Get-BusyReason $c $procs
    if ($why) {
        Write-Host ("bleibt    {0}  ({1})" -f $c, $why) -ForegroundColor Yellow
        continue
    }
    if ($Probe) {
        Write-Host ("würde     {0}  ({1} GB)" -f $c, (Get-SizeGB $c))
        continue
    }
    cmd /c rmdir /s /q "$c" 2>$null
    if (Test-Path $c) {
        Write-Host ("teilweise {0}  (einige Dateien waren offen)" -f $c) -ForegroundColor Yellow
    } else {
        Write-Host ("gelöscht  {0}" -f $c) -ForegroundColor Green
    }
}

if (-not $found) { Write-Host 'Nichts zu löschen.' }
if (-not $Probe) {
    $after = Get-FreeGB
    Write-Host ''
    Write-Host ("Frei auf {0}: {1} GB (vorher {2} GB, +{3} GB)" -f $main.Substring(0, 2), $after, $before, [math]::Round($after - $before, 1))
}
