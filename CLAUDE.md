# kloxy.ai: Regeln für alle Sitzungen

Elektroschema-Editor mit KI-Agenten (Gebäudeautomation). Code in `macschema-rs/` (`kloxy-rs/` ist eine Verknüpfung
auf denselben Ordner, nur ein Pfad verwenden). Pläne in `docs/`, Schichten in `macschema-rs/ARCHITEKTUR.md`, Zielbild
der Engine in `docs/kloxy-engine-plan.md`. Mit dem Nutzer Deutsch (Schweiz, ohne ß).

## Git

- Repository lokal, Hauptzweig `main`. `main` ist immer grün: nichts committen, das `tools/check.ps1` nicht besteht.
- **Im Hauptordner nie den Zweig wechseln**: dort arbeiten andere Sitzungen und läuft die App des Nutzers. Grössere
  Umbauten (Etappen) in einem eigenen Arbeitsbaum: `powershell -ExecutionPolicy Bypass -File macschema-rs\tools\worktree.ps1 -Name e1-modell`.
- **Arbeitsbaum nur mit `worktree.ps1 -Name … -Entfernen` abbauen, nie mit `git worktree remove`**: Der Arbeitsbaum
  hängt `vendor/`, Testdaten und `node_modules` des Hauptordners als Verknüpfung ein, und git löscht unter Windows deren
  Inhalt im Hauptordner mit (am 4.12.2026 ist so `vendor/` verloren gegangen).
- **Nur eigene Dateien stagen** (`git add <pfade>`), nie `git add -A` oder `git add .` im Hauptordner: andere Sitzungen
  arbeiten parallel im selben Ordner. Vor dem Commit `git diff --cached --stat` ansehen.
- Ein Commit je fertigem, geprüftem Schritt. Nachricht deutsch: erste Zeile was, danach warum.
- Nie ins Repository: `vendor/` und `Schema_A3` (Straumann/MacSchema), das Kundenschema auf dem Desktop, Schlüssel,
  Mediendateien. Die `.gitignore` regelt das; nicht umgehen. `website/` hat ein eigenes Repository.

## Prüfen

- `powershell -ExecutionPolicy Bypass -File macschema-rs\tools\check.ps1` in Stufen (`docs/test-plan.md`):
  während der Arbeit `-Crate msproject` (nur diese Crates, unter 1 min); vor jedem Commit ohne Schalter (Formatierung,
  Clippy, alle Tests, TypeScript, ~3 min); vor dem Merge nach main `-Tief` (dazu die tiefen Proben `tief_…`).
  `-Schnell` ohne Tests. Erst wenn die Stufe vor dem Commit durchläuft, ist etwas fertig.
- Tests: fehlende Testdaten sind ein Fehler, nicht still überspringen; Rasterproben und «alle Blätter» heissen
  `tief_…` mit `#[ignore = "tief: …"]`; ein Test über 5 s ist entweder Fach (dann schneller machen) oder eine tiefe
  Probe. Vor einem neuen Test im Bereich suchen, ob es schon einen gibt.
- Testhilfe `kxtest` (dev-dependency): `kxtest::Projekt::mehrzweckhalle(tag)` als Arbeitskopie (als `_p` halten),
  `kxtest::vendor(…)` bricht laut ab, wenn Daten fehlen. Eigener Firmenordner nur mit
  `mscore::projdata::CompanyDirHere::enter(ordner)`, nie `set_company_dir` in Tests. Die Sperrklinke
  `kxtest/tests/sperrklinke.rs` zählt stille Überspringer und eigene `copy_dir`: angefasste Testdateien umstellen.
- Tests und Proben laufen nie mit dem echten `APPDATA` des Nutzers (check.ps1 setzt ein leeres Profil). Eine laufende
  App zum Testen bekommt eigenes `APPDATA` und `WEBVIEW2_USER_DATA_FOLDER`.
- Messlatte der KI (Etappe E0): `tools\messlatte.ps1` führt feste Aufträge mit echtem Modell aus und schreibt Runden,
  Kosten und Befunde nach `docs/messlatte/`. Kostet Geld: nur auf Wunsch oder nach einer Etappe laufen lassen.

## Code

- Abhängigkeiten zeigen nur nach unten (`ARCHITEKTUR.md`). `msformat` bleibt byte-genau kompatibel mit EWF.
- **Fachlogik liest das Modell, nicht die Rohzeilen** (Etappe E1): `session.model(page)` (zwischengespeichert) oder
  `msformat::model::sheet(doc)` liefert ein `kxmodel::Sheet` mit Geräten (Klasse, Anschlüsse, Texte), Leitungen,
  Verbindungspunkten, freien Texten, Formular und `what(obj)` je Objekt. Die Rohzugriffe auf ein EWF-Objekt heissen
  `raw_get`, `raw_nums`, `raw_int`, `raw_kind`, `raw_set_nums` und gehören nach `msformat`. Ausserhalb zählt sie
  `msformat/tests/raw_access.rs` (Sperrklinke): Die Zahl darf nur sinken, keine neuen. Fehlt dem Modell etwas, das
  Modell ergänzen (`kxmodel`, `msformat/src/model.rs`).
- Ein Blatt nur über `doc_mut` oder `msformat::doc::edit_doc` ändern (zählt den Stand für den Zwischenspeicher weiter).
- Typen statt Text: keine neuen Argumente als `schlüssel=wert`, keine Objektart als Zeichenkette.
- Eine Logik je Funktion: Menübefehl, Agenten-Werkzeug und Typical rufen denselben Code.
- Jede neue Funktion hat einen Test; Werkzeuge der KI zusätzlich einen am Beispielprojekt
  `marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf` (eigenes Projekt, darf gezeigt werden).
- Formatierung `cargo fmt` (`rustfmt.toml`: Breite 200).

## Daten

- Das Kundenschema (`Desktop\wetransfer_schema_…\2601-01 2454.ewf`) nur als Kopie im Scratchpad bearbeiten, nie
  zeigen, nie in Aufnahmen, Website oder externe Dienste. `Schema_A3` nie in Aufnahmen.
- Aufträge des Nutzers liegen in `%APPDATA%\SchemaGPT\auftraege\` (Feld `conversation` = alle Werkzeugaufrufe):
  gute Quelle, um Fehler der Agenten nachzuvollziehen. Nur lesen.

## Bauen

- Release: in `macschema-rs\desktop` `npx tauri build` (ergibt `target\release\msdesk.exe` und das MSI). Vorher
  prüfen, ob `msdesk` läuft; die laufende App des Nutzers nicht ohne Rückfrage beenden.
