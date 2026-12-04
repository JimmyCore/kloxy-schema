# kloxy.ai: Regeln für alle Sitzungen

Elektroschema-Editor mit KI-Agenten (Gebäudeautomation). Code in `macschema-rs/` (`kloxy-rs/` ist eine Verknüpfung
auf denselben Ordner, nur ein Pfad verwenden). Pläne in `docs/`, Schichten in `macschema-rs/ARCHITEKTUR.md`, Zielbild
der Engine in `docs/kloxy-engine-plan.md`. Mit dem Nutzer Deutsch (Schweiz, ohne ß).

## Git

- Repository lokal, Hauptzweig `main`. `main` ist immer grün: nichts committen, das `tools/check.ps1` nicht besteht.
- **Im Hauptordner nie den Zweig wechseln**: dort arbeiten andere Sitzungen und läuft die App des Nutzers. Grössere
  Umbauten (Etappen) in einem eigenen Arbeitsbaum: `powershell -ExecutionPolicy Bypass -File macschema-rs\tools\worktree.ps1 -Name e1-modell`.
- **Nur eigene Dateien stagen** (`git add <pfade>`), nie `git add -A` oder `git add .` im Hauptordner: andere Sitzungen
  arbeiten parallel im selben Ordner. Vor dem Commit `git diff --cached --stat` ansehen.
- Ein Commit je fertigem, geprüftem Schritt. Nachricht deutsch: erste Zeile was, danach warum.
- Nie ins Repository: `vendor/` und `Schema_A3` (Straumann/MacSchema), das Kundenschema auf dem Desktop, Schlüssel,
  Mediendateien. Die `.gitignore` regelt das; nicht umgehen. `website/` hat ein eigenes Repository.

## Prüfen

- `powershell -ExecutionPolicy Bypass -File macschema-rs\tools\check.ps1`: Formatierung, Clippy ohne Warnungen, alle
  Tests, TypeScript. `-Schnell` ohne Tests. Erst wenn es durchläuft, ist etwas fertig.
- Tests und Proben laufen nie mit dem echten `APPDATA` des Nutzers (check.ps1 setzt ein leeres Profil). Eine laufende
  App zum Testen bekommt eigenes `APPDATA` und `WEBVIEW2_USER_DATA_FOLDER`.
- Messlatte der KI (Etappe E0): `tools\messlatte.ps1` führt feste Aufträge mit echtem Modell aus und schreibt Runden,
  Kosten und Befunde nach `docs/messlatte/`. Kostet Geld: nur auf Wunsch oder nach einer Etappe laufen lassen.

## Code

- Abhängigkeiten zeigen nur nach unten (`ARCHITEKTUR.md`). `msformat` bleibt byte-genau kompatibel mit EWF.
- Keine neuen Zugriffe auf EWF-Rohzeilen ausserhalb von `msformat` (`get("…")`, `nums("…")`, `kind() == "…"`); die
  rund 460 bestehenden löst Etappe E1 ab. Neue Fachlogik über getippte Abfragen, sobald es sie gibt.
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
