---
status: archived
summary: Layer description from the egui era with status notes up to the Tauri move; replaced by docs/reference/architecture.md.
---

# Architektur

Stand 2026-11-14. Dieses Dokument beschreibt die Schichten, die Regeln zwischen
ihnen und den Weg vom heutigen Stand zum Ziel. Es gilt für alle, die am Code
arbeiten (auch parallele Claude-Sitzungen).

> **Stand 2026-11-26: Umbau auf Tauri abgeschlossen.** Die Oberfläche ist `desktop/` (Tauri 2 + React/TypeScript, Hülle
> `msdesk`); der Zustand liegt im Kern `mscore` (Schicht L2, über `msproject`): Dokument, Rückgängig, Werkzeug-Automaten,
> Befehle und KI-Agenten ohne Oberfläche, in einem Kern-Thread. Das egui-Programm `msedit` ist abgelöst und archiviert
> (`../archiv/msedit-2026-11-26/`); die Abschnitte unten zu `msedit` sind **historisch** (Stand 2026-11-14) und gelten nur
> als Herkunft der portierten Logik. Zielbild, Entscheide, Protokoll und Etappen: [`../docs/tauri-umbau-plan.md`](../docs/tauri-umbau-plan.md).

> **Plan 2026-12-02:** Zielbild für Leistung und Wartbarkeit (Kern in Teile, Befehlsregister, Blatt-Index,
> Nachlauf schrittweise, parallele Leser, Etappen A0–A7): [`../docs/architektur-plan.md`](../docs/architektur-plan.md).

> **Plan 2026-12-04:** Eigene Engine mit zwei Formaten (EWF und kloxy), getipptes Modell, Operationen, Fach-Schnittstelle
> und Skripte für die KI (Etappen E0–E6, bauen auf A0–A7 auf): [`../docs/kloxy-engine-plan.md`](../docs/kloxy-engine-plan.md).

## Schichten

```
 L3  msdesk + desktop/   Oberfläche (Tauri, nur Übersetzung zwischen Frontend und Kern). Früher: msedit (egui, abgelöst).
        │
 L2b mscore      Kern ohne Oberfläche: Workspace, Werkzeuge, Befehle, KI-Agenten (kein egui, kein Tauri)
        │
 L2  msproject   Anwendungslogik ohne UI: Pläne für Ausrichten, Autolayout, Linienführung, Bausätze; Projektdatei, Firmenprofil
        │
 L1  msformat    EWF-Format und Schema-Domäne      msai   KI-Transport, Schlüssel, Sprache      mscatalog   Firmenkatalog
     kxscript    Skripte der KI (TypeScript ohne Typen in QuickJS, Grenzen, Fehlerzeile; kennt keine andere Kiste)
```

**Regeln**

1. Abhängigkeiten zeigen nur nach unten. `msformat`, `msai` und `mscatalog` kennen sich nicht; `msproject` kennt `msformat` und künftig `mscatalog` (kein egui, kein `msai`).
2. Unter L3 gibt es kein egui. Was ohne Bildschirm testbar sein kann, gehört nach unten.
3. `msformat` bleibt byte-genau kompatibel mit EWF (Korpus-Tests). Zusatzdaten
   nie ins `.ewf`, nur ins kloxy.ai-Projekt (Sidecar).
4. `msai` übersetzt nur. Was ein Werkzeug *tut*, entscheidet der Editor.
5. Schlüssel liegen im Schlüsselbund des Betriebssystems, nie in Einstellungsdateien.
6. Neue Funktion = neues Modul in einem Bereichsordner, kein neuer Code in `main.rs`.

## Crates heute

| Crate | Aufgabe | Zustand |
|---|---|---|
| `msformat` | `.ewf/.ewd/.ewp` lesen/schreiben, `Session` (Bearbeiten, Rückgängig), Prüfung, Netze, Querverweise, Listen, Export PDF/DXF/SVG | sauber: kein UI, Korpus- und Einzeltests |
| `msai` | Anbieter (Anthropic, OpenAI Responses, OpenAI-kompatibel), neutrales Gesprächsmodell, Modellklassen, Preise, Schlüsselbund, Sprachschnittstellen | neu, sauber: kein UI, Adapter offline getestet |
| `mscatalog` | Firmenkatalog im Firmenordner (`Katalog/`): Aggregattypen mit AKS-Datenpunkt-Vorlagen und Parametern, Produkte, Änderungslog; eine JSON-Datei je Eintrag, atomar, Versionsprüfung statt Sperren, nie löschen; Import von Produktlisten (Excel `.xlsx` über eigenen Leser `xlsx.rs`, CSV). Plan: `docs/katalog-prinzipschema-plan.md` | neu (2026-11-17), sauber: kein UI, 33 Tests |
| `msproject` | Pläne ohne Fenster: Ausrichten/Verteilen, „Verbinden“ und „Geräte ordnen“, Linienführung (Eckig/Auto-A*/45°/Direkt, Kurven), Bausätze und Netzschienen, kloxy.ai-Projektdatei (Sidecar), Firmenprofil, Agenten-Werkzeuge (Stufe 6) | neu (Stufe 4, 6), sauber: kein UI, Einzeltests ohne Fenster |
| `msedit` | Programm: Fenster, Blatt, Werkzeuge, Seitenleisten, Dialoge, KI-Chat | funktioniert, aber strukturell der Engpass (siehe unten) |

### msai im Detail

```
msai/src/
  chat.rs        Message, Part (Text, ToolCall, ToolResult, Opaque), ToolSpec, ChatRequest/Reply, Stop, Usage
  config.rs      ProviderKind, ProviderConfig, Tier + TierModels, AiConfig::resolve, Übernahme alter Einstellungen
  provider/      mod.rs: Backend-Trait (complete, stream), Delta, LlmError, connect(), spawn(), spawn_stream()
                 anthropic.rs · openai.rs · compat.rs: je body() + parse() als reine Funktionen, dazu ein Strom-Sammler
                 (`Accumulate`: Ereignisse → dieselbe JSON-Antwort wie nicht-streamend → parse())
                 sse.rs: Server-Sent-Events-Parser (zeilenweise, event/data)
                 http.rs: ureq mit System-TLS und -Proxy, post_sse() für Ereignisströme
  pricing.rs     Listenpreise Anthropic, eigene Preise, cost() → Option (nie geraten)
  secrets.rs     Schlüsselbund (Windows/macOS/Linux), Rückfall auf ANTHROPIC_API_KEY / OPENAI_API_KEY
  voice.rs       Audio, SpeechToText/TextToSpeech, EndpointStt (/audio/transcriptions), Fachwörter, VoiceConfig (Teil von AiConfig) mit resolve() → EndpointStt (Anbieter, Adresse, Schlüssel)
```

Neuer Anbieter: Datei in `provider/` mit `body()`/`parse()` und Tests, Variante in
`ProviderKind`, Zeile in `connect()`. Sonst ändert sich nichts.

`Part::Opaque` trägt Blöcke, die ein Anbieter unverändert zurückbekommen muss
(Anthropic-Thinking, verschlüsseltes OpenAI-Reasoning). Andere Anbieter überspringen sie,
deshalb kann ein Agent zwischen zwei Aufträgen den Anbieter wechseln.

### msproject im Detail

```
msproject/src/
  agent_tools.rs Agenten-Werkzeuge: run_tool(ToolCtx, Name, Eingabe) → (Ergebnis-JSON, Chatzeile) oder Fehlertext; SymInfo + Symbolindex, Proposal (Schnappschuss, base_len, base_findings), page_summary
  geom.rs        P, same/dist/foot, prim_bbox, device_frames (Hindernisse für Auto-Linien)
  linemode.rs    LineMode, route() (ortho, A* um Geräte, 45°, direkt), simplify, Kurven, length_angle
  arrange.rs     Align, align_plan, distribute_plan, arrange_units (Auswahl → Einheiten mit Rahmen)
  array.rs       „Reihe“: array_plan (Schritt und Anzahl der Kopien aus Rahmen und Cursor)
  track.rs       Fang-Spur: track_point (Cursor auf Flucht mit Punkten), track_offset (verschobene Anschlüsse)
  autoconnect.rs propose_links: gerade Leitungen von freien Anschlüssen zu freien Punkten in Flucht (ohne Geräte/Anschlüsse dazwischen)
  autolayout.rs  connect_units / plan_connections / connect_path (Verbinden), plan_arrange_devices (Geräte ordnen)
  kits.rs        RAIL_SETS, KITS, rails_of, plan_rails, rail_geometry, kit_geometry, strip_context
  kproject.rs    KProject (Attribute, Anlagen, Nummerierung …), sidecar_path, Laden/Speichern, apply
  plant.rs       Anlagenmodell (`KProject::plant`): Aggregate (Identität + Katalogverweis), Nummern, `scan`/`adopt` (Spaltentitel einlesen), `locations`, `Link` (Stand gegenüber dem Katalog); kennt `mscatalog`
  reconcile.rs   Abgleich Modell ↔ Katalog ↔ Schema ↔ verdrahtete Datenpunkte: liefert nur Befunde (`Finding`), ändert nichts
  rename.rs      Aggregat umbenennen/umnummerieren: `plan_rename` (prüft, ändert nichts) und `apply_rename` (alle Spaltentitel + Modell); `plan_reset_titles` (Schema zurücksetzen), `follow_schema` (Modell folgt dem Schema)
  firma.rs       CompanyProfile: Laden/Speichern (Firmenordner), Anwenden aufs Schema
  testutil.rs    (nur Tests) Arbeitskopie des EWF-Beispielschemas
```

Muster: `msproject` liefert einen **Plan** (Verschiebungen, Wegpunkte, Paare von Enden, Geometrie eines
Pakets) oder lädt/speichert Daten; `msedit` führt ihn aus (Rückgängig-Schritt, Statustext, Auswahl,
Bibliotheks-Symbole). Die Hülle in `msedit` bleibt dünn (`sheet/arrange.rs`, `autolayout.rs`,
`linemode.rs`, `kits.rs`, `project/kproject.rs`, `firma.rs`, `ai/tools.rs`) und führt Pfade wie `crate::sheet::linemode::…`
unverändert weiter (`pub(crate) use msproject::…`).

### msedit/src/ai im Detail

| Datei | Inhalt | UI? |
|---|---|---|
| `agents.rs` | Agenten (Vorlagen, Rechte, Modellklasse), Sitzungen, Migration gespeicherter Agenten | nein |
| `prompt.rs` | Systemprompt, Werkzeugliste nach Rechten | nein |
| `tools.rs` | dünner Adapter: baut aus `DocState`/`AiState` den `ToolCtx`, ruft `msproject::agent_tools::run_tool`, zieht danach `gen`/Auswahl nach; Vorschlag übernehmen/verwerfen (Rückgängig-Schritt, Status, Chat) | nein (hängt an `App`) |
| `parallel.rs` | Parallele Helfer: Werkzeug `delegate`, Bereiche prüfen, Helfer-Sitzungen starten, auf sie warten, Berichte an den Agenten | nein (hängt an `App`) |
| `swarm.rs` | Agenten-Zeiger: Werkzeugaufrufe einer Antwort warten, bis der Zeiger des Agenten am Ort ist; Malerei der Zeiger über den Blättern | nein (hängt an `App`) |
| `runner.rs` | Agentenschleife: senden (streamend oder am Stück, je `ProviderConfig.stream`; Fragmente landen in `ChatSession.live`), Werkzeuge ausführen, weiter bis fertig, Kosten | nein (hängt an `App`) |
| `chat_ui.rs`, `agents_ui.rs`, `settings_ui.rs` | Chat-Spalte, Agentenverwaltung, Dialog „KI-Zugang“ | ja |

### msedit/src/voice im Detail (Sprachassistent Phase 2)

| Datei | Inhalt | UI? |
|---|---|---|
| `capture.rs` | `Recorder` (cpal, Standard-Eingabegerät, eigener Aufnahme-Thread, Höchstdauer 60 s, Pegel, Gerätefehler auf Deutsch); rein und getestet: Mono-Mischung, Umrechnung auf 16 kHz, Pegelskala | nein |
| `speech.rs` | `OsVoice` setzt `msai::voice::TextToSpeech` mit dem Crate `tts` um (Windows: WinRT-Stimmen, wählt eine Stimme der eingestellten Sprache); `speakable()` säubert Markdown/Code und kürzt auf 700 Zeichen | nein |
| `mod.rs` | `Machine` (Idle → Aufnahme → Erkennung → Idle/Fehler, rein, getestet), `Voice` (Aufnahme, Erkennung im Hintergrund-Thread über `msai::voice::EndpointStt`, Sprachausgabe, Testansicht) | nein |

Verdrahtung: Taste F8 (gehalten) und Mikrofon-Knopf im Chat melden „gehalten“; `app/voice_glue.rs` wertet Drücken/Loslassen aus, wählt die
aktive Sitzung als Ziel, löst Adresse und Schlüssel über `VoiceConfig::resolve` + `secrets::key_for` auf und stellt den erkannten Text zu
(Eingabefeld oder mit „automatisch senden“ gleich an den Agenten). Fertige Agentenantworten liest `App::speak_reply` vor (Einstellung
`speak_replies`); neue Aufnahme oder neue Nachricht stoppt die Ausgabe. Die Einstellung liegt in `AiConfig.voice` (Dialog „KI-Zugang“, Reiter
„Sprache“). Chat-Zeile mit Zustand und Pegel: `ai/chat_ui.rs` (feste Höhe). Testschalter: `--voice-state recording|transcribing|error`, `--ai-tab voice`.

## Befund msedit (Prüfung 2026-11-14)

| Befund | Wirkung |
|---|---|
| ~~**Gottobjekt `App`**: 97 Felder~~ (Stufe 5: jetzt 14 Felder: `settings`, vier Teilzustände `doc`/`view`/`ai`/`win` in `app/state.rs` und Rahmen; 52 Funktionen, die nur einen Teil brauchen, sind Methoden von `DocState`/`ViewState`/`AiState`/`WinState`). Bleibt: rund 40 Dateien schreiben noch `impl App` und greifen über `self.doc.…`/`self.view.…` auf mehrere Teile zu | Teile sind jetzt benannt und einzeln erweiterbar; die Agenten-Werkzeuge (Stufe 6) brauchen `App` nicht mehr; weiter entkoppelt wird beim Herausziehen weiterer Funktionen |
| ~~**`main.rs` mit ~3000 Zeilen**~~ (Stufe 3/5: jetzt rund 240 Zeilen: Start, `App`-Struct, Kernschleife) | war Engpass für alle Sitzungen |
| ~~**Flache Modulliste** (46 Dateien in einem Ordner)~~ (Stufe 2: Bereichsordner `app`, `widgets`, `shell`, `sheet`, `panels`, `project`, `ai`, `voice`) | erledigt |
| ~~**Logik in der UI-Schicht**: Ausrichten, Autolayout, Linienführung (A*), Bausätze, kloxy.ai-Projekt, Firmenprofil~~ (Stufe 4: jetzt `msproject`, mit eigenen Tests; Stufe 6: auch die Agenten-Werkzeuge) | erledigt: Werkzeuge laufen ohne Fenster auf einer Dokumentkopie |
| ~~**Abhängigkeiten nach oben**~~ (Stufe 3: `filter_field`, `form_picker`, `head_toggle` → `widgets/fields.rs`, `ortho` → `sheet/geometry.rs`) | blieb: Module greifen noch auf `crate::{App, Dialog, Screen}` in `main.rs` zu (`Tool`, `Drag` liegen seit Stufe 5 in `app/state.rs`) |
| ~~**Ein `Settings` mit 35 Feldern** für alles~~ (Stufe 7: fünf Abschnitte `ui`, `sheet`, `paths`, `ai`, `symbols`, Format `settings_v2`, alter Stand wird übernommen) | erledigt |
| ~~Nur 2 Dateien ohne egui~~ (Stufe 4: `arrange`/`autolayout` waren trotz fehlendem egui-Import an `impl App` gebunden; jetzt Plan in `msproject`, Ausführung in `msedit`) | erledigt |

## msedit: Bereichsordner (Stufe 2 und 3 umgesetzt)

```
msedit/src/
  main.rs            Start, `App`-Struct (Komposition), Kernschleife (`update`), Enums `Dialog`/`Screen`
  app/               settings (Abschnitte `Settings{ui,sheet,paths,ai,symbols}`, ScrollMode, LeftTab, Laden + Übernahme alter Stände), settings_legacy (altes flaches Format, nur lesen), settings_tests, testflags (Kommando-
                     zeilenschalter, Bildschirmfoto), document (Öffnen/Speichern/Rückgängig/Blattwechsel), menu,
                     dialogs, keyboard, shortcuts, cmdpalette, state (Teilzustände `DocState`, `ViewState`, `AiState`, `WinState`, `Tool`, `Drag`),
                     voice_glue (Push-to-Talk: F8, Zielsitzung, Text zustellen, Antworten vorlesen)
  widgets/           theme, fonts, fields (head_toggle, filter_field, form_picker)
  shell/             ribbon, rightcol, rails, pagesui, layersui, devices, structui, leftcol (Blätter/Symbole),
                     catalogui (Reiter „Katalog“), catalogedit (Katalog-Editor des Verwalters), catalogimport (Produktliste einlesen), renameui (Aggregat umbenennen), bars (Blattkopf, Statuszeile)
  sheet/             canvas, sheetview (Blattansicht, Maus), toolbar (schwebende Leiste, KI-Banner), geometry (ortho),
                     drawaids, gridui, linemode, wireui, multiwire, terminaltool, palette, ops,
                     special, linknav, areasim; kits, arrange, autolayout, linemode, array (Reihe, Strg+Umschalt+D),
                     tracking (Fang-Spur, Länge tippen), autoconnect (grüne Vorschläge, Enter): nur die Bildschirmseite (Pläne in msproject)
  panels/            inspector, checkui, reconcileui (Abgleich im Reiter „Prüfen“), revisionui, evalui, wirelistui, datapointui, designationui, swapui
  project/           kproject, firma (nur Dialoge und Anwenden; Daten in msproject), output, locate (Standardbibliothek finden)
  ai/                Agenten, Werkzeuge, Agentenschleife, Chat, KI-Zugang
  voice/             capture (Mikrofon, cpal), speech (Systemstimme, tts), mod (Zustandsautomat, Erkennungs-Thread) – ohne Oberfläche
```

Neue Datei = in den passenden Bereichsordner, Eintrag in dessen `mod.rs`. Pfade lauten
`crate::<bereich>::<modul>`, z. B. `crate::widgets::theme`, `crate::sheet::canvas`.

Abhängigkeit innerhalb von msedit – **Ziel**: Bereiche → `app`/`widgets`, nie Bereich → Bereich.
Gemeinsames läuft über den Zustand in `app/state.rs`. `voice/` ist ein Bereich ohne Oberfläche und darf von
`app` und `ai` benutzt werden.

Bekannte Ausnahmen (Stand 2026-11-14, beim Anfassen abbauen; neue kommen nicht dazu):
- `panels` → `sheet` (Inspektor/Revision nutzen Hilfen aus `sheet::ops`, `LineMode`; vieles davon liegt inzwischen in `msproject` und kann direkt von dort kommen), `panels` → `project`, `panels` → `shell`
- `shell` → `sheet` (Blattkopf, Seitenliste nutzen `sheet::ops`)
- `app/settings.rs` ruft `ai::settings_ui::migrate_settings` (Übernahme des alten Schlüssels) – gehört nach `ai/` ohne UI oder nach `app/`

### Zustand (`app/state.rs`, Stufe 5)

| Teil | Feld in `App` | Inhalt |
|---|---|---|
| `DocState` | `doc` | Session, Blatt, Auswahl, Rückgängig/Wiederholen, `gen`, Pfad, Projekt-Sidecar (`kproject`), Zwischenablage, Bibliotheken und davon abgeleitete Caches (Blatt-/Stand-Caches, Symbole, Potentiale, Simulation) |
| `ViewState` | `view` | Werkzeug, Zoom, Verschieben, Scroll/Blättern, laufende Zeichenvorgänge (Linie, Vieleck, Form, Mehrfachleitung, Griff), Sprungverlauf, Potentialanzeige |
| `AiState` | `ai` | Agenten, Chat-Sitzungen, offener Vorschlag, Symbolindex |
| `WinState` | `win` | linke Spalte (Filter, Baum), Zusatzfenster und Dialogzustand von `panels`/`sheet`, Inspektor-Eingaben |
| `App` | – | `settings`, `screen`, `chat_open`, `dialog`, `status`, `allow_close`, `shot`, `palette`, `ctx`, `company` |

Regeln: neues Feld in den Teil, dessen Zuständigkeit es betrifft; was nur einen Teil liest, wird Methode dieses Teils
(`impl DocState { … }` in der Datei des Bereichs) und bekommt nie `&mut App`. `Screen` (Feld `screen`) ist die Mitte des Fensters,
`view` ist die Blattansicht.

### Einstellungen (`app/settings.rs`, Stufe 7)

| Abschnitt | Felder |
|---|---|
| `ui` | `brand`, `theme_mode`, `chat_hidden`, `rev` (Stand der Oberflächen-Voreinstellungen), `left_hidden`, `page_props_open`, `toolbar_collapsed`, `ribbon_closed`, `ribbon_tab`, `right_tab`, `pages_tree` |
| `sheet` | `scroll_mode`, `line_mode`, `rail_set`, `grid`, `grid_hidden`, `grid_style`, `pin_snap_off`, `auto_dot_off`, `show_paths`, `no_retag`, `pins_always` |
| `paths` | `libraries`, `forms_dir`, `recent`, `template_project`, `articles_dir`, `company_dir` |
| `ai` | `config` (`msai::AiConfig`: Anbieter und `voice` = `VoiceConfig` des Sprachassistenten), `rev`, veraltet: `api_key`, `model`, `gateway_url` (nur zur Übernahme) |
| `symbols` | `favs`, `recent` |

Gespeichert wird unter dem eframe-Schlüssel `settings_v2`. Der alte flache Stand unter `app` wird nur gelesen
(`settings_legacy.rs`), wenn `settings_v2` fehlt oder nicht lesbar ist, und nie überschrieben. Alle Abschnitte haben
`serde(default)`: neue Felder brauchen keine Übernahme, umbenannte oder entfernte schon (`Settings::migrate`).
Tests: `app/settings_tests.rs` (altes Format → Abschnitte, Roundtrip, Lücken, Rückfall; mit `SCHEMA_APP_RON=<Kopie von app.ron>`
zusätzlich die echte Nutzerdatei).

## Weg dorthin (jede Stufe baut, Tests grün, Screenshots 1280×720 und 1024×640)

| Stufe | Inhalt | Verhalten ändert sich? | Status |
|---|---|---|---|
| 1 | KI-Schicht: `msai` + `msedit/src/ai/` | ja (mehr Anbieter, Schlüsselbund) | ✅ |
| 2 | Bereichsordner anlegen, Dateien verschieben (reine `mod`-Pfade) | nein | ✅ 2026-11-14 |
| 3 | Widgets, Geometrie, Einstellungen, Testschalter und die grossen `impl App`-Blöcke aus `main.rs` in Bereichsordner | nein | ✅ 2026-11-14 |
| 4 | `msproject` anlegen: arrange, autolayout, Linienführung, Bausätze, Projekt-Sidecar, Firmenprofil – mit Einzeltests | nein | ✅ 2026-11-14 |
| 5 | `App` in Teilzustände aufteilen (`DocState` Session/Blatt/Auswahl/Undo, `ViewState`, `AiState`, `WinState`); Funktionen bekommen nur den Teil, den sie brauchen | nein | ✅ 2026-11-14 |
| 6 | Agenten-Werkzeuge gegen einen Dokument-Kontext (`ToolCtx`: Session, Symbolindex, Vorschlag) statt `App` → `msproject::agent_tools`, ohne Fenster testbar | nein (`--tool-script`-Ausgabe byte-gleich) | ✅ 2026-11-14 |
| 7 | `Settings` in Abschnitte teilen (`ui`, `sheet`, `paths`, `ai`, `symbols`) mit Übernahme der alten Datei | nein (gespeichertes Format neu, alter Stand wird gelesen) | ✅ 2026-11-14 |

Stufen, die viele Dateien verschieben, laufen nur, wenn keine andere Sitzung an
`msedit` arbeitet (vorher Bescheid geben).

## Stand T6 (2026-11-25)

`mscore::project` liefert die Projektsicht (Navigatorzeilen, Befunde, Feldgeräte) aus dem Anlagenmodell im Sidecar und der Verbindungsprüfung. `Tool::Feeder` setzt einen Feldabgang in einem Rückgängig-Schritt. Tauri-Befehle: `nav_rows`, `problems`, `field_devices`. Einzelheiten in `docs/tauri-umbau-plan.md`.
