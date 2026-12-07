<#
.SYNOPSIS
  Eigener Arbeitsbaum für eine Etappe oder Sitzung: neuer Zweig, eigener Ordner, der Hauptordner bleibt unberührt.

.DESCRIPTION
  Im Hauptordner arbeiten andere Sitzungen und die laufende App; dort wird nie der Zweig gewechselt. Grössere Umbauten
  (z. B. Etappe E1) laufen in einem Arbeitsbaum neben dem Projekt. Die Daten, die nicht im Repository sind (vendor/,
  Beispielschema Schema_A3, node_modules), werden als Verknüpfung auf die des Hauptordners eingehängt, damit Tests und
  Oberfläche dort genauso laufen. Der Build-Ordner (target) ist eigen; der erste Build dauert darum einige Minuten.

.PARAMETER Name
  Name des Zweigs und des Ordners, z. B. e1-modell.

.PARAMETER Entfernen
  Arbeitsbaum entfernen (der Zweig bleibt, bis er zusammengeführt oder gelöscht ist). Nie mit 'git worktree remove'
  allein: git folgt unter Windows den Verknüpfungen und löscht vendor/, die Testdaten und node_modules im Hauptordner
  mit (so geschehen am 4.12.2026). Dieses Skript löst die Verknüpfungen zuerst.

.PARAMETER Erzwingen
  Mit -Entfernen: auch mit ungesicherten Änderungen entfernen (diese gehen verloren).

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File macschema-rs\tools\worktree.ps1 -Name e1-modell
  powershell -ExecutionPolicy Bypass -File macschema-rs\tools\worktree.ps1 -Name e1-modell -Entfernen
#>
param(
    [Parameter(Mandatory = $true)][ValidatePattern('^[a-z0-9][a-z0-9._-]*$')][string]$Name,
    [switch]$Entfernen,
    [switch]$Erzwingen
)

$ErrorActionPreference = 'Stop'
$main = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)          # ki-eplanung
$base = Join-Path (Split-Path -Parent $main) 'ki-eplanung-wt'
$dir = Join-Path $base $Name

if ($Entfernen) {
    if (-not (Test-Path $dir)) { Write-Host "Kein Arbeitsbaum $dir"; exit 0 }
    # zuerst die Verknüpfungen lösen, sonst löscht git die Ziele im Hauptordner mit
    foreach ($l in @('vendor', 'macschema-rs\testdata\Schema_A3.ewf', 'macschema-rs\desktop\node_modules')) {
        $p = Join-Path $dir $l
        if ((Test-Path $p) -and (Get-Item $p -Force).LinkType) { cmd /c rmdir "$p" | Out-Null }
        if ((Test-Path $p) -and (Get-Item $p -Force).LinkType) { Write-Host "Verknüpfung $p lässt sich nicht lösen, abgebrochen." -ForegroundColor Red; exit 1 }
    }
    if ($Erzwingen) { git -C $main worktree remove --force $dir } else { git -C $main worktree remove $dir }
    if ($LASTEXITCODE -ne 0) { Write-Host "Nicht entfernt (ungesicherte Änderungen?). Erst committen oder dieses Skript mit -Erzwingen; nie 'git worktree remove' direkt." -ForegroundColor Yellow; exit 1 }
    Write-Host "Arbeitsbaum entfernt. Zweig '$Name' bleibt bestehen."
    exit 0
}

if (Test-Path $dir) { Write-Host "Gibt es schon: $dir"; exit 0 }
New-Item -ItemType Directory -Force $base | Out-Null
$exists = git -C $main branch --list $Name
if ($exists) { git -C $main worktree add $dir $Name } else { git -C $main worktree add -b $Name $dir }
if ($LASTEXITCODE -ne 0) { exit 1 }

# Daten ausserhalb des Repositorys einhängen (Verzeichnis-Verknüpfungen, brauchen keine Administratorrechte)
$links = @(
    @{ At = 'vendor'; To = 'vendor' },
    @{ At = 'macschema-rs\testdata\Schema_A3.ewf'; To = 'macschema-rs\testdata\Schema_A3.ewf' },
    @{ At = 'macschema-rs\desktop\node_modules'; To = 'macschema-rs\desktop\node_modules' }
)
foreach ($l in $links) {
    $src = Join-Path $main $l.To
    $dst = Join-Path $dir $l.At
    if ((Test-Path $src) -and -not (Test-Path $dst)) {
        New-Item -ItemType Junction -Path $dst -Target $src | Out-Null
        Write-Host "eingehängt: $($l.At)"
    }
}

Write-Host ""
Write-Host "Arbeitsbaum bereit: $dir (Zweig $Name)" -ForegroundColor Green
Write-Host "Prüfen:  powershell -ExecutionPolicy Bypass -File `"$dir\macschema-rs\tools\check.ps1`""
Write-Host "Fertig:  im Hauptordner 'git merge $Name', dann dieses Skript mit -Entfernen."
