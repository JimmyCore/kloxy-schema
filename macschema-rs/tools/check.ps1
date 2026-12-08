<#
.SYNOPSIS
  Prüft den Stand in drei Stufen: schnell während der Arbeit, ganz vor dem Commit, tief vor dem Merge nach main.

.DESCRIPTION
  Ein Lauf entscheidet, nicht die Sitzung (Stufen in docs/guides/testing.md).

    Stufe 1  -Crate msproject      Formatierung, Clippy und Tests nur dieser Crates. Während der Arbeit, unter 1 min.
                                   Reicht nicht für einen Commit: Crates, die davon abhängen, laufen nicht mit.
    Stufe 2  (ohne Schalter)        Formatierung, Clippy, alle Tests, TypeScript. Pflicht vor jedem Commit.
    Stufe 3  -Tief                 Stufe 2 und dazu die tiefen Proben (Tests mit Namen tief_…, #[ignore]).
                                   Vor dem Merge eines Zweigs nach main und nach einer Etappe.
    -Schnell                       Nur Formatierung, Clippy und TypeScript, ohne Tests.

  Die Testprogramme laufen gleichzeitig, jedes einmal mit allen seinen Tests (die langsamsten zuerst). Sie laufen mit einem eigenen, leeren Benutzerprofil (APPDATA), damit sie nie Aufträge, Agenten oder
  Einstellungen des Nutzers anfassen. Fehlen Testdaten (vendor/, Schema_A3, Beispielprojekt), ist das ein Fehler und
  kein stiller Durchlauf: viele Tests überspringen sich sonst selbst und ein Fehler bleibt unbemerkt.

.PARAMETER Crate
  Stufe 1: nur diese Crates prüfen (z. B. -Crate msformat,msproject).

.PARAMETER Tief
  Stufe 3: zusätzlich die tiefen Proben.

.PARAMETER Schnell
  Nur Formatierung, Clippy und TypeScript (ohne Tests), für zwischendurch.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File macschema-rs\tools\check.ps1 -Crate msproject
  powershell -ExecutionPolicy Bypass -File macschema-rs\tools\check.ps1
  powershell -ExecutionPolicy Bypass -File macschema-rs\tools\check.ps1 -Tief
#>
param(
    [string[]]$Crate,
    [switch]$Tief,
    [switch]$Schnell
)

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

# Testdaten, ohne die Tests sich still überspringen würden; ein leerer Ordner zählt als fehlend
function Test-Testdaten {
    $needed = @(
        @{ Pfad = 'vendor\ewf\referenz\MacSchema_Data\Symbols.ewl'; Was = 'fremde Bibliotheken (vendor/, Herkunft und Wiederherstellung: docs/guides/test-data.md)' },
        @{ Pfad = 'vendor\ewf\referenz\MacSchema_Package'; Was = 'EWF-Beispielprojekte (vendor/)' },
        @{ Pfad = 'macschema-rs\testdata\Schema_A3.ewf\main.ewm'; Was = 'Testprojekt Schema_A3' },
        @{ Pfad = 'marketing\demo-aufnahmen\projekt\stand-3\Mehrzweckhalle_Nord.ewf'; Was = 'Beispielprojekt Mehrzweckhalle Nord' }
    )
    $missing = @($needed | Where-Object { -not (Test-Path (Join-Path $repo $_.Pfad)) -or -not (Get-ChildItem (Join-Path $repo $_.Pfad) -Force -ErrorAction SilentlyContinue | Select-Object -First 1) })
    foreach ($m in $missing) { Write-Host ("fehlt: {0}  ({1})" -f $m.Pfad, $m.Was) -ForegroundColor Red }
    $global:LASTEXITCODE = [int]($missing.Count -gt 0)
}

# Baut die Testprogramme und führt sie gleichzeitig aus, jedes einmal mit allen seinen Tests. Nicht jeder Test als eigener
# Prozess (cargo-nextest): unter Windows kostet ein Prozessstart 0,2–1,5 s, bei 1'100 Tests mehr als die Tests selbst
# (gemessen: 4'960 s Rechenzeit statt 400 s). Die Dauer je Programm steht in target\check-zeiten.json; die
# langsamsten starten zuerst, langsame werden aufgeteilt.
function Invoke-Tests([string[]]$Scope, [int]$Jobs, [string[]]$TestArgs) {
    $lines = cargo test @Scope --no-run --jobs $Jobs --message-format=json-render-diagnostics
    if ($LASTEXITCODE -ne 0) { return }
    $bins = @($lines | Where-Object { $_ -match '"reason":"compiler-artifact"' -and $_ -match '"test":true' -and $_ -match '"executable":"' } | ForEach-Object {
            $j = $_ | ConvertFrom-Json
            $dir = Split-Path -Parent $j.manifest_path
            [pscustomobject]@{ Key = '{0}/{1}' -f (Split-Path -Leaf $dir), $j.target.name; Exe = $j.executable; Dir = $dir }
        })
    $timesFile = Join-Path $root 'target\check-zeiten.json'
    $times = @{}
    if (Test-Path $timesFile) { (Get-Content $timesFile -Raw | ConvertFrom-Json).PSObject.Properties | ForEach-Object { $times[$_.Name] = [double]$_.Value } }
    # Programme, die im letzten Lauf länger als 30 s brauchten, auf bis zu 4 Prozesse aufteilen: viele Tests darin sperren
    # einen globalen Zustand (z. B. den Firmenordner, plc.rs) und laufen sonst nacheinander; jeder Prozess hat seinen eigenen
    $work = foreach ($b in $bins) {
        $t = if ($times.ContainsKey($b.Key)) { $times[$b.Key] } else { 1e6 }
        $k = if ($t -lt 1e6 -and -not $TestArgs.Contains('--ignored')) { [int][math]::Min(4, [math]::Ceiling($t / 30)) } else { 1 }
        $names = @()
        if ($k -gt 1) {
            Push-Location $b.Dir
            $names = @(& $b.Exe --list 2>$null | Where-Object { $_ -like '*: test' } | ForEach-Object { $_ -replace ': test$', '' })
            Pop-Location
        }
        if ($names.Count -lt 2) { $k = 1 }
        for ($s = 0; $s -lt $k; $s++) {
            $part = if ($k -gt 1) { @('--exact') + @(for ($i = $s; $i -lt $names.Count; $i += $k) { $names[$i] }) } else { @() }
            [pscustomobject]@{ Key = $b.Key; Exe = $b.Exe; Dir = $b.Dir; Args = @($TestArgs) + $part; Est = $t / $k }
        }
    }
    $queue = New-Object System.Collections.Queue
    $work | Sort-Object Est -Descending | ForEach-Object { $queue.Enqueue($_) }

    $max = [math]::Max(2, [int]([Environment]::ProcessorCount / 2))
    $logDir = Join-Path ([IO.Path]::GetTempPath()) ("kloxy-tests-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Force $logDir | Out-Null
    $running = @(); $done = @(); $peak = 0; $n = 0
    $appData = $env:APPDATA
    try {
        while ($queue.Count -or $running.Count) {
            while ($running.Count -lt $max -and $queue.Count) {
                $b = $queue.Dequeue(); $n++
                $out = Join-Path $logDir "$n.out"; $err = Join-Path $logDir "$n.err"
                # eigenes leeres Profil je Programm: gleichzeitig laufende Programme dürfen sich die Einstellungen nicht
                # gegenseitig umschreiben (die Tests eines Programms teilen es, wie unter cargo test)
                $env:APPDATA = Join-Path $logDir "profil-$n"
                New-Item -ItemType Directory -Force $env:APPDATA | Out-Null
                $p = Start-Process -FilePath $b.Exe -ArgumentList $b.Args -WorkingDirectory $b.Dir -RedirectStandardOutput $out -RedirectStandardError $err -NoNewWindow -PassThru
                $null = $p.Handle   # sonst liefert ExitCode nach dem Ende nichts
                $running += [pscustomobject]@{ Bin = $b; Proc = $p; Out = $out; Err = $err; Watch = [Diagnostics.Stopwatch]::StartNew() }
            }
            Start-Sleep -Milliseconds 200
            $mem = 0
            foreach ($r in $running) { try { $r.Proc.Refresh(); $mem += $r.Proc.WorkingSet64 } catch {} }
            $peak = [math]::Max($peak, $mem)
            $finished = @($running | Where-Object { $_.Proc.HasExited })
            foreach ($r in $finished) {
                $r.Proc.WaitForExit()
                $text = (Get-Content $r.Out -Raw -ErrorAction SilentlyContinue) + (Get-Content $r.Err -Raw -ErrorAction SilentlyContinue)
                $sum = [regex]::Matches("$text", 'test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored')
                $done += [pscustomobject]@{
                    Key = $r.Bin.Key; Code = $r.Proc.ExitCode; Sec = [math]::Round($r.Watch.Elapsed.TotalSeconds, 1); Text = $text
                    Passed = ($sum | ForEach-Object { [int]$_.Groups[1].Value } | Measure-Object -Sum).Sum
                    Failed = ($sum | ForEach-Object { [int]$_.Groups[2].Value } | Measure-Object -Sum).Sum
                }
            }
            $running = @($running | Where-Object { $finished -notcontains $_ })
        }
    } finally {
        $env:APPDATA = $appData
        foreach ($r in $running) { try { $r.Proc.Kill() } catch {} }
        Remove-Item -Recurse -Force $logDir -ErrorAction SilentlyContinue
    }

    $bad = @($done | Where-Object { $_.Code -ne 0 })
    foreach ($d in $bad) {
        Write-Host ""
        Write-Host "--- FEHLER in $($d.Key) (Exit $($d.Code))" -ForegroundColor Red
        Write-Host $d.Text
    }
    if (-not $TestArgs.Contains('--ignored')) {
        # je Programm die Summe seiner Teile: so lange liefe es in einem Prozess (daraus die Zahl der Teile). Eingefügt in
        # die bisherigen Zeiten, damit ein Lauf mit -Crate die anderen Programme nicht vergisst
        $done | Group-Object Key | ForEach-Object { $times[$_.Name] = [math]::Round(($_.Group | Measure-Object Sec -Sum).Sum, 1) }
        $store = [ordered]@{}
        $times.Keys | Sort-Object | ForEach-Object { $store[$_] = $times[$_] }
        $store | ConvertTo-Json | Set-Content -Encoding UTF8 $timesFile
    }
    $slow = ($done | Sort-Object Sec -Descending | Select-Object -First 3 | ForEach-Object { "$($_.Key) $($_.Sec) s" }) -join ', '
    Write-Host ("{0} Prozesse ({1} Programme), {2} Tests bestanden, {3} fehlgeschlagen; längste: {4}; Speicher höchstens {5:N1} GB" -f $done.Count, @($done.Key | Sort-Object -Unique).Count, ($done | Measure-Object Passed -Sum).Sum, ($done | Measure-Object Failed -Sum).Sum, $slow, ($peak / 1GB))
    $global:LASTEXITCODE = [int]($bad.Count -gt 0)
}

$pkgs = @($Crate | ForEach-Object { $_ -split ',' } | Where-Object { $_ } | ForEach-Object { '-p'; $_.Trim() })
$scope = @(if ($pkgs.Count) { $pkgs } else { '--workspace' })   # @( ): «if» packt ein Array mit einem Element aus

Push-Location $root
try {
    if ($pkgs.Count) {
        Invoke-Step "Formatierung ($($Crate -join ','))" { cargo fmt @pkgs --check }
    } else {
        Invoke-Step 'Formatierung (cargo fmt --check)' { cargo fmt --all --check }
    }
    Invoke-Step 'Clippy ohne Warnungen' { cargo clippy @scope --all-targets --quiet -- -D warnings }
    # docs rules (docs/README.md): STATUS.md up to date, no plan references in comments
    Invoke-Step 'Dokumentation (docs.mjs)' { node (Join-Path $root 'tools\docs.mjs') }

    if (-not $Schnell) {
        Invoke-Step 'Testdaten vorhanden' { Test-Testdaten }

        # eigenes, leeres Profil: Tests dürfen nie das echte APPDATA des Nutzers lesen oder beschreiben
        $tmpProfile = Join-Path ([IO.Path]::GetTempPath()) ("kloxy-check-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
        New-Item -ItemType Directory -Force $tmpProfile | Out-Null
        $oldAppData = $env:APPDATA
        $env:APPDATA = $tmpProfile
        try {
            # halbe Zahl gleichzeitiger Übersetzungen: die grossen Testprogramme brauchen viel Speicher (sonst bricht
            # rustc mit 'memory allocation failed' ab, wenn die Auslagerung knapp wird)
            $jobs = [math]::Max(2, [int]([Environment]::ProcessorCount / 2))
            Invoke-Step 'Tests (gleichzeitig je Programm)' { Invoke-Tests $scope $jobs @('-q') }
            if ($Tief) {
                Invoke-Step 'Tiefe Proben (tief_…)' { Invoke-Tests $scope $jobs @('-q', '--ignored', 'tief_') }
            }
        } finally {
            $env:APPDATA = $oldAppData
            Remove-Item -Recurse -Force $tmpProfile -ErrorAction SilentlyContinue
        }
    }

    if (-not $pkgs.Count) {
        Push-Location (Join-Path $root 'desktop')
        try {
            if (-not (Test-Path 'node_modules')) { Write-Host "node_modules fehlt: npm install" -ForegroundColor Yellow; npm install --silent }
            Invoke-Step 'TypeScript (tsc --noEmit)' { npx tsc --noEmit }
            Invoke-Step 'Oberfläche (node --test)' { node --test 'tests/*.test.ts' }
        } finally { Pop-Location }
    }
} finally { Pop-Location }

Write-Host ""
$results | Format-Table -AutoSize | Out-String | Write-Host
$failed = @($results | Where-Object { $_.Ergebnis -ne 'ok' })
if ($failed.Count -gt 0) {
    Write-Host "NICHT BESTANDEN: $($failed.Schritt -join ', ')" -ForegroundColor Red
    exit 1
}
if ($pkgs.Count) {
    Write-Host "Stufe 1 bestanden ($($Crate -join ',')). Vor dem Commit die ganze Prüfung (ohne -Crate)." -ForegroundColor Green
} else {
    Write-Host "Alles bestanden." -ForegroundColor Green
}
exit 0
