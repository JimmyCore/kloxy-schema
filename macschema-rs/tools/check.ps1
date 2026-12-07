<#
.SYNOPSIS
  Prüft den ganzen Stand, bevor etwas als fertig gilt: Formatierung, Clippy ohne Warnungen, alle Tests, TypeScript.

.DESCRIPTION
  Ein Lauf entscheidet, nicht die Sitzung (docs/kloxy-engine-plan.md, Abschnitt 6). Die Tests laufen mit einem
  eigenen, leeren Benutzerprofil (APPDATA), damit sie nie Aufträge, Agenten oder Einstellungen des Nutzers anfassen.
  Ohne den Ordner vendor/ (fremde Bibliotheken, nicht im Repository) überspringen die Korpus-Tests sich selbst.

.PARAMETER Schnell
  Nur Formatierung, Clippy und TypeScript (ohne Tests), für zwischendurch.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File macschema-rs\tools\check.ps1
#>
param([switch]$Schnell)

$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot          # macschema-rs
$repo = Split-Path -Parent $root                  # ki-eplanung
$results = @()

function Invoke-Step([string]$Name, [scriptblock]$Run) {
    Write-Host ""
    Write-Host "=== $Name" -ForegroundColor Cyan
    $t = [Diagnostics.Stopwatch]::StartNew()
    & $Run
    $ok = ($LASTEXITCODE -eq 0)
    $t.Stop()
    $script:results += [pscustomobject]@{ Schritt = $Name; Ergebnis = $(if ($ok) { 'ok' } else { 'FEHLER' }); Sekunden = [math]::Round($t.Elapsed.TotalSeconds) }
}

Push-Location $root
try {
    Invoke-Step 'Formatierung (cargo fmt --check)' { cargo fmt --all --check }
    Invoke-Step 'Clippy ohne Warnungen' { cargo clippy --workspace --all-targets --quiet -- -D warnings }

    if (-not $Schnell) {
        # eigenes, leeres Profil: Tests dürfen nie das echte APPDATA des Nutzers lesen oder beschreiben
        $tmpProfile = Join-Path ([IO.Path]::GetTempPath()) ("kloxy-check-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
        New-Item -ItemType Directory -Force $tmpProfile | Out-Null
        $oldAppData = $env:APPDATA
        $env:APPDATA = $tmpProfile
        try {
            # halbe Zahl gleichzeitiger Übersetzungen: die grossen Testdateien brauchen viel Speicher (sonst bricht rustc
            # mit 'memory allocation failed' ab, wenn die Auslagerung knapp wird)
            $jobs = [math]::Max(2, [int]([Environment]::ProcessorCount / 2))
            Invoke-Step 'Tests (alle Crates)' { cargo test --workspace --quiet --no-fail-fast --jobs $jobs }
        } finally {
            $env:APPDATA = $oldAppData
            Remove-Item -Recurse -Force $tmpProfile -ErrorAction SilentlyContinue
        }
        if (-not (Test-Path (Join-Path $repo 'vendor'))) {
            Write-Host "Hinweis: vendor/ fehlt, die Korpus-Tests mit den fremden Bibliotheken wurden übersprungen." -ForegroundColor Yellow
        }
    }

    Push-Location (Join-Path $root 'desktop')
    try {
        if (-not (Test-Path 'node_modules')) { Write-Host "node_modules fehlt: npm install" -ForegroundColor Yellow; npm install --silent }
        Invoke-Step 'TypeScript (tsc --noEmit)' { npx tsc --noEmit }
        Invoke-Step 'Oberfläche (node --test)' { node --test 'tests/*.test.ts' }
    } finally { Pop-Location }
} finally { Pop-Location }

Write-Host ""
$results | Format-Table -AutoSize | Out-String | Write-Host
$failed = @($results | Where-Object { $_.Ergebnis -ne 'ok' })
if ($failed.Count -gt 0) {
    Write-Host "NICHT BESTANDEN: $($failed.Schritt -join ', ')" -ForegroundColor Red
    exit 1
}
Write-Host "Alles bestanden." -ForegroundColor Green
exit 0
