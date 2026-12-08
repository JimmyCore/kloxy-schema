# Testregeln kloxy.ai

Verbindlich für jede Sitzung, Mensch oder Agent, die Code oder Tests ändert. Hier steht, **wie** getestet wird. Warum es
so ist, Messungen und Stand der Umbauten stehen in [test-plan.md](test-plan.md).

Ein Test hat drei Aufgaben: Er beweist, dass eine Funktion tut, was sie soll; er fällt laut, wenn sie es nicht mehr
tut; und der nächste Agent findet ihn, bevor er einen zweiten schreibt. Ein Test, der nichts prüft, still
überspringt oder nicht auffindbar ist, schadet mehr, als er nützt.

## 1. Ablauf

### Vor dem Schreiben

1. **Suchen, ob es den Test schon gibt.** Nach dem Befehl, dem Werkzeug oder der Funktion suchen, nicht nach einem
   Dateinamen: `rg -l "dev.aux|fn aux_" macschema-rs/crates/*/tests macschema-rs/crates/*/src`. Gibt es einen Test zur
   selben Funktion, ihn ergänzen statt einen neuen daneben zu legen.
2. **Die tiefste Schicht wählen, die es zeigen kann.** Regel im Modell (`kxmodel`) vor `msformat::Session` vor
   `mscore::Workspace`. Ein Unit-Test im Speicher läuft in Millisekunden, ein Test über den ganzen Kern in Sekunden.
3. **Den Ort bestimmen** (Abschnitt 3).

### Während der Arbeit

- `powershell -ExecutionPolicy Bypass -File macschema-rs\tools\check.ps1 -Crate <crate>` (Stufe 1, unter 1 min). Mehrere
  Crates mit Komma: `-Crate msformat,msproject`. Reicht nie für einen Commit, abhängige Crates laufen nicht mit.
- Einzelne Tests von Hand nur mit eigenem, leerem `APPDATA` (Abschnitt 4.5).

### Vor jedem Commit

- `check.ps1` ohne Schalter (Stufe 2, etwa 3–4 min): Formatierung, Clippy, alle Tests, TypeScript, Oberfläche.
- Erst «Alles bestanden.» heisst fertig. Rot ist rot, auch wenn der Fehler «nicht von mir» scheint: Ursache suchen und
  dem Nutzer nennen, nicht committen.
- Ein Test, der unter Last wackelt (zeitabhängig), wird einzeln wiederholt und im Bericht genannt. Er wird nicht
  `#[ignore]` gesetzt und seine Erwartung nicht aufgeweicht, um grün zu werden.

### Vor dem Merge nach main

- `check.ps1 -Tief` (Stufe 3): Stufe 2 und die tiefen Proben `tief_…`.
- Ausgabe lesen. Erst danach, in einem **eigenen** Befehl, `git merge --ff-only <zweig>` im Hauptordner. Nie Prüfung
  und Merge in einem Befehl verketten.

### Nach dem Anfassen einer Testdatei

- Die Sperrklinken (Abschnitt 6) zählen alte Muster. Wer eine Datei anfasst, stellt sie um und **senkt die Grenze**
  in `crates/kxtest/tests/sperrklinke.rs` auf den neuen Stand. Steigen darf sie nie.

## 2. Testarten

| Art | Wo | Daten | Läuft |
|---|---|---|---|
| Unit | in der Quelldatei `#[cfg(test)] mod tests` oder daneben `<modul>_tests.rs` (in `src/`) | im Speicher gebaut | Stufe 1–3 |
| Fach (Integration) | `crates/<crate>/tests/it/<bereich>/<thema>.rs` | Mehrzweckhalle Nord oder Blatt im Speicher | Stufe 1–3 |
| Werkzeug der KI | bei den Werkzeugen (`msproject/src/agent_tools_tests.rs`, `mscore/tests/it/ki/<thema>.rs`) | Mehrzweckhalle Nord (Pflicht) | Stufe 1–3 |
| EWF-Kompatibilität | `crates/msformat/tests/it/korpus/` (Lesen und byte-genau Schreiben) | `vendor/`, `Schema_A3` | Stufe 1–3 |
| Sperrklinke | `msformat/tests/it/architektur/rohzugriffe.rs`, `kxtest/tests/sperrklinke.rs`, Architektur-Tests | Quelltext | Stufe 1–3 |
| Tiefe Probe | Name `tief_…`, `#[ignore = "tief: <was und wie lange>"]` | Raster, alle Blätter, alle Leitungen | nur Stufe 3 |
| Werkzeug für Menschen | `#[ignore = "<Grund>"]` **ohne** `tief_` | echtes Kundenschema, Schlüsselbund, Firmenordner | nie automatisch |

Ein Test über 5 s ist entweder Fach (dann schneller machen: weniger Blätter, kleineres Blatt, geteilte Vorlage) oder
eine tiefe Probe. Stufe 2 bleibt unter 4 min.

## 3. Wohin ein neuer Test gehört

**Ein Testprogramm je Crate.** Fach- und Integrationstests liegen in `crates/<crate>/tests/it/`: `main.rs` nennt die
Bereiche, jeder Bereich ist ein Ordner mit `mod.rs`, darin eine Datei je Funktion. Keine neue Datei direkt unter
`tests/` (jede wäre ein eigenes Programm, das gebaut und gestartet werden muss). Ausnahme: `kxtest/tests/sperrklinke.rs`.

| Crate | Bereiche unter `tests/it/` |
|---|---|
| `mscore` | `ki`, `zeichnen`, `geraete`, `projekt`, `listen`, `symbole`, `prinzip`, `sps`, `kern` |
| `msformat` | `korpus`, `netze`, `leitungen`, `geraete`, `blatt`, `listen`, `architektur`; gemeinsame Hilfen in `common.rs` |

**Nach Funktion, nie nach Entstehung.** Die Datei heisst nach dem, was geprüft wird: `zeichnen/einfuegen.rs`,
`zeichnen/zwischenablage.rs`, `geraete/artikel.rs`, `sps/station.rs`, `geraete/klemmen.rs`. Neue Dateien:
Kleinbuchstaben, deutsch, ein Begriff der Funktion (`klemmen.rs`, nicht `klemmen_fixes.rs` oder `review4.rs`); in
`mod.rs` des Bereichs eintragen.

Verboten sind Dateien nach Arbeitsrunde, Begutachtung, Datum oder Etappe. Übrig ist noch `zeichnen/workspace.rs`
(Sammeldatei des Zeichnens, 1300 Zeilen): **dort nichts Neues ablegen**; wer einen Test daraus ändert, verschiebt ihn
in die Datei seines Themas (`setzen`, `leitung`, `griffe`, `verschieben`, `hilfslinien`, `verbinden`, `auswahl`,
`treffer`, `vorschau_klick` …).

Gemeinsame Hilfen eines Bereichs stehen in einem eigenen Modul des Bereichs, z. B. `zeichnen/hilfe.rs` (Arbeitskopie
mit vergrössertem Blatt 102, Ereignisse, Objekte des Testblatts; `use super::hilfe::*;`), nicht kopiert in jeder Datei.

Ein Fehler, der behoben wird, bekommt seinen Test bei der Funktion, die fehlerhaft war (ein Fehler beim Einfügen in
`zeichnen/zwischenablage.rs`), mit einem Satz zum Fehler im Kommentar. Der Ort richtet sich nicht nach der Runde, in der
er gefunden wurde.

**Alle Tests eines Programms laufen im selben Prozess, gleichzeitig.** Wer einen programmweiten Zustand braucht, nimmt
die Marke für seinen Thread: Firmenordner `mscore::projdata::CompanyDirHere::enter(ordner)`, Einstellungen
`mscore::settings::SettingsHere::enter()` (danach `settings::update`, `set_file` wirken nur im Test). Nie
`set_company_dir` oder Einstellungen ohne Marke: sie gälten für alle Tests des Programms.

Einen Test oder ein Modul allein laufen lassen: `cargo test -p mscore --test it zeichnen::einfuegen` (mit eigenem
`APPDATA`, Abschnitt 4.5).

## 4. Daten

### 4.1 Fachtests auf dem eigenen Beispielprojekt

Fachlogik und Werkzeuge der KI testen auf **Mehrzweckhalle Nord**, als Arbeitskopie über `kxtest`:

```rust
let p = kxtest::Projekt::mehrzweckhalle("verschieben"); // Kopie im Temp, verschwindet beim Drop
let mut w = mscore::Workspace::open(p.path());
let _firma = mscore::projdata::CompanyDirHere::enter(p.firma()); // nur, wenn der Test einen Firmenordner braucht
```

`msproject` hat dafür `testutil::sample(name)` und `testutil::open_sample(name)` (Blatt 102 geladen).

| Blatt | Inhalt |
|---|---|
| 1 | Deckblatt |
| 100 | Prinzipschema (Anlage L01, Ort TZ01), mit den Fühlern `-104R2/R4` verknüpft |
| 101 | Einspeisung: `-101X1`, `-101Q1`, `-101F2`, `-101T2` |
| 102 | Leistungsteil Ventilatoren: Schütze `-102Q2/Q4/Q6` (MKon_Q), Klemmen `-102X2`, Motoren `-102M2/M4/M6` |
| 103 | SPS-Station `-103A2` |
| 104 | Feldgeräte: Klemmen `-104X2/X4`, Kabel `-104W2/W4`, Fühler `-104R2/R4` |
| 105 | Sicherheitskette |

Kopf: BMK nach Pfad (`bmk bks…`), Anlage L01, Ort TZ01.

**Das Original bleibt unverändert.** Es ist das Beispiel der Aufnahmen und der Website. Fehlt einem Test etwas
(Kontaktspiegel, Hilfsschalter, Schaltkasten, Klemmenplan, Listenblatt), baut der Test es auf seiner Kopie mit den
Befehlen des Programms selbst auf, oder er arbeitet auf einem neuen Blatt der Kopie.

### 4.2 Fremde Daten

- `Schema_A3` (MacSchema) nur für die EWF-Kompatibilität in `msformat`. Fachtests, die heute noch darauf laufen, sind
  Altlast (Sperrklinke «fremde Daten», Plan T4). Kein neuer Fachtest auf `Schema_A3`. Eine Hilfe, die `Schema_A3`
  öffnet oder eine solche ruft, heisst `…_a3` (`open_a3`, `setup_a3`, `Fx::new_a3`): so zählt die Sperrklinke jeden
  Test, der sie braucht.
- `vendor/` (öffentlicher MacSchema-Download, Symbolbibliotheken) nur über `kxtest::vendor("…")`.
- Das Kundenschema nie in Tests, nie in Testdaten, nie in Ausgaben.

### 4.3 Fehlende Daten sind ein Fehler

Fehlt eine Datei, bricht der Test laut ab. `kxtest::mehrzweckhalle()`, `kxtest::vendor(…)` und `kxtest::require(…)`
tun das mit einer Anleitung zum Wiederherstellen. Verboten:

```rust
let Some(dir) = find_data() else { return };   // gilt als bestanden und prüft nichts
if !path.exists() { return; }
```

### 4.4 Temp-Ordner und Firmenordner

- Eigene Ordner nur über `kxtest::Temp::new(tag)` oder `kxtest::Projekt`. Kein eigenes `copy_dir`, kein
  `std::env::temp_dir().join(…)` von Hand. Die Kopie als `_p` halten, nicht als `_`, sonst ist sie sofort gelöscht.
  Eine Hilfe, die einen `Workspace` öffnet, gibt das `Projekt` mit zurück: `fn open(tag) -> (Workspace, kxtest::Projekt)`.
- Firmenordner nur über `CompanyDirHere::enter(ordner)`, nie `set_company_dir` (global, stört gleichzeitige Tests).
  Einstellungen nur mit `SettingsHere::enter()` ändern.
- Grosse gemeinsame Vorlagen (z. B. Bibliothek «Firma SPS») einmal je Testprogramm erzeugen und nur lesen
  (`shared_firm()` in `plc.rs`). Dateien anlegen ist unter Windows teuer.
- `KXTEST_BEHALTEN=1` lässt die Kopien zum Nachsehen liegen.

### 4.5 Profil des Nutzers

Tests laufen nie mit dem echten `APPDATA`. `check.ps1` gibt jedem Testprogramm ein eigenes leeres Profil. Wer
`cargo test` von Hand startet, setzt vorher ein eigenes:

```powershell
$env:APPDATA = "$env:TEMP\kx-profil-$PID"; New-Item -ItemType Directory -Force $env:APPDATA | Out-Null
cargo test -p mscore --test clipboard
```

Eine laufende App zum Testen bekommt eigenes `APPDATA` und `WEBVIEW2_USER_DATA_FOLDER`.

## 5. Einen Test schreiben

- **Eine Aussage je Test.** Der Name sagt sie als Satz, englisch in `snake_case`:
  `pasting_twice_offsets_the_second_copy`, nicht `test_paste_2`.
- **Kennungen statt Plätze und Zahlen.** Geräte über das Modell suchen (Kennzeichen, Rolle), mit Kennungen weiter
  arbeiten (`select_ids`, `ElementId`). Keine festen Objektplätze («Objekt 154», «Sym 76»), keine geratenen
  Koordinaten. Koordinaten für Maus-Tests aus dem Modell ableiten (Anschlusspunkt, Rahmen des Geräts).
  ```rust
  let m = s.model(102);
  let q2 = m.devices.iter().find(|d| d.tag().trim_start_matches('-') == "102Q2").expect("Schütz -102Q2");
  w.select_ids(102, [q2.symbol]);
  ```
- **Wirkung über Operationen prüfen.** Was eine Änderung tat, sagen `Session::begin`/`changes` und `kxmodel::op`,
  nicht ein Vergleich von Objektzahlen.
- **Rückgängig gehört dazu.** Ändert ein Befehl das Projekt: ein Schritt, und nach `edit.undo` ist der Stand wieder
  gleich (Bytes der Blätter vergleichen).
- **Ablehnung testen.** Zu jedem Befehl und Werkzeug der KI auch der Fall, der abgelehnt wird, mit der Fachmeldung.
- **Werkzeuge der KI** über das Register und den Weg des Programms aufrufen (`run_logged` bzw. die Hilfe `Fx` in
  `agent_tools_tests.rs`), nicht die innere Funktion. Jedes Werkzeug hat einen Test an der Mehrzweckhalle.
- **Kein `thread::sleep`.** Auf einen Zustand warten, mit Frist. Unter Last laufen viele Tests gleichzeitig: eine
  Frist ist nur ein Schutz gegen Hänger und grosszügig (KI-Tests: `ki::ANSWER_TIMEOUT`, 120 s), nie eine Aussage.
  Zeitfenster (z. B. Pfeiltasten zu einem Rückgängig-Schritt) mit gesetztem Alter prüfen
  (`Workspace::set_nudge_age`), nie damit, dass zwei Aufrufe schnell genug hintereinander kommen.
- **Meldungen in `assert!`** sagen, was erwartet war, und zeigen den Wert: `assert!(r.ok, "{}", r.message)`.
- **Keine Ausgabe als Prüfung.** `println!` zum Messen ist erlaubt, ersetzt aber nie ein `assert!`.

## 6. Sperrklinken

Zahlen, die nur sinken dürfen. Steigt eine, ist die Prüfung rot.

| Was | Wo | Zählt |
|---|---|---|
| Rohzugriffe auf EWF-Objekte ausserhalb `msformat` | `msformat/tests/it/architektur/rohzugriffe.rs` | `raw_get`, `raw_nums` … und EWF-Begriffe (CLAUDE.md, «Code») |
| Stilles Überspringen in Tests | `kxtest/tests/sperrklinke.rs`, `SILENT` | `else { return }`, `if !…exists() { return }` |
| Eigenes `copy_dir` | dort, `COPY_DIR` | `fn copy_dir` in Testdateien |
| Globaler Firmenordner | dort, `COMPANY_GLOBAL` | `set_company_dir` in Tests |
| Fremde Daten | dort, `FOREIGN` | Aufrufe `…_a3(` ausserhalb `msformat` (etwa ein Test je Aufruf); Hilfen ohne `_a3`, die `Schema_A3` öffnen, sind verboten |

Eine neue Datei darf keines dieser Muster enthalten. Wer eine Grenze senkt, schreibt die neue Zahl in die Konstante.

## 7. Prüfwerkzeug

- Einstieg ist immer `macschema-rs\tools\check.ps1`. Kein eigener Gesamtlauf mit `cargo test --workspace`: der läuft
  nacheinander, mit dem echten Profil und ohne die Prüfung der Testdaten.
- Der Läufer startet die Testprogramme gleichzeitig, die langsamsten zuerst. Die Zeiten je Programm stehen in
  `target\check-zeiten.json`.
- Vor jedem Testlauf prüft `check.ps1`, ob die Testdaten da sind (`vendor/` mit Inhalt, `Schema_A3`, Mehrzweckhalle).
  Fehlen sie: wiederherstellen nach [test-plan.md](test-plan.md), Abschnitt 5, nie die Tests anpassen.
- In einem Arbeitsbaum sind `vendor/` und `Schema_A3` Verknüpfungen auf den Hauptordner. Abbauen nur mit
  `worktree.ps1 -Name … -Entfernen` (CLAUDE.md, «Git»).
- Die Messlatte der KI (`tools\messlatte.ps1`) ist kein Test. Sie kostet Geld und läuft nur auf Wunsch.
