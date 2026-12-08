<#
.SYNOPSIS
  Messlatte der KI: feste Aufträge mit echtem Modell, Bericht nach docs/benchmarks/.

.DESCRIPTION
  Führt die Aufträge aus crates/mscore/examples/messlatte/aufgaben.rs am Beispielprojekt «Mehrzweckhalle Nord» aus,
  jeden auf einer frischen Kopie, an den Hauptagenten im Modus «Automatisch». Misst Runden, Werkzeugaufrufe, Fehler,
  Rückfragen, Token, Kosten, Zeit und ob das Ergebnis die Prüfungen besteht.

  KOSTET GELD (KI-Anbieter des Nutzers). Nur auf Wunsch oder nach einer Etappe laufen lassen. Die Agenten, Aufträge
  und Tageskosten des Nutzers bleiben unberührt (eigener Arbeitsordner unter target/messlatte).

  Ob die Prüfungen selbst stimmen, zeigt ohne Kosten: cargo test -p mscore --test it messlatte

.PARAMETER Nur
  Nur diese Aufträge, z. B. -Nur heizgruppe,schrift-wie

.PARAMETER Grenze
  Kostengrenze je Auftrag in Dollar (Standard 3).

.PARAMETER MaxKosten
  Gesamtgrenze in Dollar (Standard 15): danach startet kein weiterer Auftrag.
#>
param([string[]]$Nur = @(), [double]$Grenze = 3, [double]$MaxKosten = 15)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot          # macschema-rs
$repo = Split-Path -Parent $root

$commit = (git -C $repo rev-parse --short HEAD).Trim()
$dirty = git -C $repo status --porcelain --untracked-files=no
if ($dirty) { $commit = "$commit-geaendert" }
$stand = "{0}_{1}" -f (Get-Date -Format 'yyyy-MM-dd_HHmm'), $commit

$argv = @('run', '-q', '-p', 'mscore', '--example', 'messlatte', '--', '--stand', $stand, '--grenze', "$Grenze", '--max-kosten', "$MaxKosten")
if ($Nur.Count -gt 0) { $argv += @('--nur', ($Nur -join ',')) }

Push-Location $root
try { cargo @argv; exit $LASTEXITCODE } finally { Pop-Location }
