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
  `kxtest/tests/sperrklinke.rs` zählt stille Überspringer, eigene `copy_dir` und Testdateien mit `Schema_A3`:
  angefasste Testdateien umstellen. Fachtests laufen auf der Mehrzweckhalle (fehlt ihr etwas, baut der Test es
  auf), `Schema_A3` nur für die EWF-Kompatibilität in `msformat` (Stand: `docs/test-plan.md` 4c).
- Tests und Proben laufen nie mit dem echten `APPDATA` des Nutzers (check.ps1 setzt ein leeres Profil). Eine laufende
  App zum Testen bekommt eigenes `APPDATA` und `WEBVIEW2_USER_DATA_FOLDER`.
- Messlatte der KI (Etappe E0): `tools\messlatte.ps1` führt feste Aufträge mit echtem Modell aus und schreibt Runden,
  Kosten und Befunde nach `docs/messlatte/`. Kostet Geld: nur auf Wunsch oder nach einer Etappe laufen lassen.

## Code

- Abhängigkeiten zeigen nur nach unten (`ARCHITEKTUR.md`). `msformat` bleibt byte-genau kompatibel mit EWF.
- **Fachlogik liest das Modell, nicht die Rohzeilen** (Etappe E1): `session.model(page)` (zwischengespeichert) oder
  `msformat::model::sheet(doc)` liefert ein `kxmodel::Sheet` mit Geräten (Klasse, Anschlüsse, Texte), Leitungen,
  Verbindungspunkten, freien Texten, Listen, Formular und `what(obj)` je Objekt. Die Rohzugriffe auf ein EWF-Objekt
  heissen `raw_get`, `raw_nums`, `raw_int`, `raw_kind`, `raw_set_nums` und gehören nach `msformat`; ausserhalb sind
  sie verboten (`msformat/tests/raw_access.rs`). Fehlt dem Modell etwas, das Modell ergänzen (`kxmodel`,
  `msformat/src/model.rs`). Ebendort zwei Zahlen, die nur sinken dürfen: Umrechnungen Listenplatz/Kennung (`eid(m)`,
  `slot_in(m)`, `sym()`, `dev()`, `slot_of_handle`, `handle_at`) und EWF-Begriffe ausserhalb `msformat` (`KindCode`,
  `kind_name`, `field_kind` …).
- **Kennungen sind fest, Plätze nicht** (Etappe E2): Eine `ElementId` bleibt dem Element, solange das Blatt offen ist,
  auch wenn davor gelöscht oder eingefügt wird; der Platz in der Objektliste verschiebt sich. Neue Werkzeuge führen
  Kennungen, Handles der KI sind Kennungen (`msformat::model::handle`, `from_handle`). Zeichenreihenfolge über
  `Sheet::pos_of`, nie über die Ordnung der Kennungen. Die Auswahl (`Workspace::selection`) hält Kennungen: setzen mit
  `select_ids`, lesen mit `sel_ids()` (`select`/`sel()` mit Plätzen nur in Tests). Schreibwege der `Session` nehmen
  `ElementId`; `place_symbol`, `paste`, `swap_symbol` und alle `add_…` liefern die Kennungen des Neuen, `next_id` und
  `added_since` sagen, was ein Ablauf neu gesetzt hat. Die Fassungen `…_slots` gibt es nur noch für Tests und sie zählen
  in der Sperrklinke; auch Netze, Befunde und Leitungspläne (`WireEdit`) führen Kennungen. Was zur Oberfläche geht (Zeichnung, Auswahl, Befunde, Treffer),
  sind Kennungen; die Oberfläche schickt sie unverändert zurück (`obj=`, `ids=`, `objekt=`, gelesen mit `obj_of`).
- **Was eine Änderung getan hat, sagen Operationen** (Etappe E2.3): `kxmodel::op` (`Op`, `Change`, `diff`, `count`,
  `lines`) und `msformat::session::Tx` (`Session::begin`, `changes`, `new_from`, `rollback`). Nichts zählt Neues,
  Gelöschtes oder Geändertes selbst mit und nichts erkennt Neues an Plätzen; der Vorschlag der KI ist eine offene `Tx`.
  Rückgängig-Schritte halten `msformat::session::Delta` (nur was sich geändert hat, nach Kennungen); ein neuer Weg,
  den Stand der Sitzung zu ändern, muss in `Snapshot` und `Delta` vorkommen, sonst nimmt Rückgängig ihn nicht mit.
- **Regeln an einer Stelle** (Etappe E2.3c-2): `msproject::rules::check` vergleicht nach jedem Schritt den Stand davor
  (`msformat::session::Before`) mit dem jetzigen und lehnt mit einer Fachmeldung ab. Die Maus prüft über
  `exec_arg`/`input` (`Workspace::rule_guard`, `enforce`, nur wenn ein neuer Schritt entstand), die KI je Werkzeug in
  `run_logged`; der ganze Schritt geht zurück. Eine neue Regel gehört dorthin, nicht in einzelne Werkzeuge.
- **Vorschlag neben der Arbeit des Nutzers** (Etappe E2.3c-3): Der Vorschlag hält je Werkzeug der KI ein `Delta`
  (`Proposal::ai`, aufgezeichnet in `run_logged`; der Schritt des Nutzers pausiert darum, `pause_step`/`resume_step`).
  `Delta::revert`/`apply` führen zusammen (`msformat::session::merge`): nur die eigene Änderung, was ein anderer seither
  tat, bleibt; was beide änderten, bleibt wie jetzt und wird gezählt. Verwerfen und Rückgängig laufen so. Bei offenem
  Vorschlag warten nur Speichern und Befehle für das ganze Projekt (Geltung `Scope::Project` im Befehlsregister
  `mscore::commands::COMMANDS`).
- **Leiter sind Elemente** (Etappe E2.4, Regel M4): `Sheet::conductors` (Stücke, Verlauf, Enden `kxmodel::End`:
  Anschluss, Verbindungspunkt, Durchgang, Stoss, auf Leitung ohne Punkt, frei) und `Sheet::nets` (`net_of`,
  `conductor_of`, `conductors_at`). Bei EWF liest `msformat::session::nets::conductors` sie aus der Geometrie, nach
  denselben Regeln wie die Netze; `msformat/tests/conductors.rs` vergleicht beide. Was eine Leitung verbindet, aus den
  Enden lesen, nicht aus Abständen zwischen Punkten.
- **Werkzeuge und Befehle stehen in Registern** (Etappe E3): ein Werkzeug der KI in `msproject::agent_tools::tools()`
  (auf dem Schema) oder `mscore::ai::register::tools()` (Laufzeit), mit getipptem Argument (`serde` + `schemars`,
  Feldkommentare sind die Beschreibung fürs Modell), Recht, Wort und Team; ein Befehl in `mscore::commands::COMMANDS`
  (Geltung, Aufrufer, Freigabe für die KI) und, wenn er im Menü steht, in `registry.ts`. Keine Namenslisten daneben.
- **Skripte der KI** (Etappe E4): `run_script` führt TypeScript aus (`kxscript`: oxc entfernt die Typen, QuickJS
  führt aus, Zeit-, Speicher- und Aufrufgrenze). Jedes Werkzeug mit `Reach::Sheet` ist darin `kx.<name>(args)` und geht
  über `run_ruled` (Modus, Bereich, Regeln); das Skript ist ein Schritt des Vorschlags, ein Abbruch nimmt alles zurück.
  Zeichenwerkzeuge wirken auf dem Blatt des Auftrags; auf ein anderes bestehendes Blatt wechselt `open_page`.
  Ein neues Werkzeug, das sofort ausserhalb des Vorschlags schreibt (Datei, Bibliothek, Artikelstamm), bekommt
  `.reach(Reach::Lasting)`. Die Typdatei `docs/kloxy.d.ts` entsteht aus den Registern
  (`KX_TYPEN_SCHREIBEN=1 cargo test -p mscore --test ai_script`).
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
