---
status: archived
summary: Move from egui to Tauri (stages T0-T8, decisions E1-E10, UI inventory); done, decisions in decisions/2026-11-25-*.
---

# Umbau auf Tauri: Architektur und Etappen

Stand 2026-11-25. Entscheid des Nutzers: Die Oberfläche wird mit **Tauri** gebaut, nicht mehr mit egui.
Dieses Dokument legt fest, wie der Code dafür geschnitten wird, in welcher Reihenfolge umgebaut wird
und wie der Umbau mit dem UX-Neuaufbau (Schritte 1–7) zusammenläuft. Es gilt für alle Sitzungen, die am Code arbeiten.

## 1. Ausgangslage

| Crate | Zeilen | UI? | Bleibt? |
|---|---|---|---|
| `msformat` | 15 850 | nein | unverändert, bleibt Herz (byte-genau EWF) |
| `msproject` | 13 176 | nein | unverändert |
| `msai` | 3 381 | nein | unverändert |
| `mscatalog` | 3 247 | nein | unverändert |
| `msedit` | 36 226 | egui | wird zerlegt: Logik → neuer Kern, Oberfläche → Web |

Was den Umbau einfach macht:

- `msformat::draw` liefert schon heute eine **bildschirmneutrale Zeichenliste** (`Item { prim: Prim, obj }` mit `Path`,
  `Text`, `Image`, `Placeholder`). egui, PDF und SVG zeichnen aus derselben Liste. Das Frontend zeichnet künftig auch daraus.
- Alle Pläne (Ausrichten, Linienführung A*, Verbinden, Bausätze, Fang-Spur, Autoconnect, Agenten-Werkzeuge) liegen
  schon in `msproject` und laufen ohne Fenster.
- Der Zustand ist seit Stufe 5 in `DocState`/`ViewState`/`AiState`/`WinState` geteilt und hat einen Änderungszähler `gen`.
  `gen` wird zum Synchronisationsschlüssel zwischen Kern und Oberfläche.
- Die KI-Läufe werden heute im egui-Bildtakt per `mpsc` abgefragt. Das wird 1:1 die Schleife eines Kern-Threads.

Was in `msedit` an die Oberfläche gebunden ist und herausgelöst werden muss:

| Bereich | Zeilen | Dateien mit egui | Ziel |
|---|---|---|---|
| `app/` (Dokument, Tastatur, Einstellungen, Zustand) | 4 430 | 10/14 | Logik → `mscore`, Oberfläche → Frontend |
| `sheet/` (Blatt, Werkzeuge, Maus) | 6 798 | 24/27 | Werkzeug-Logik → `mscore`, Zeichnen → Frontend |
| `ai/` (Agenten, Runner, Werkzeuge, Chat) | 4 283 | 5/11 | Laufzeit → `mscore`, Chat-Spalte → Frontend |
| `voice/` | 1 908 | 0/4 | unverändert → `mscore` |
| `shell/`, `panels/`, `widgets/` | 17 869 | 36/39 | neu im Frontend nach neuer Struktur (UX-Schritte 3–5) |
| `project/` | 616 | 3/5 | Logik → `mscore`, Dialoge → Frontend |

## 2. Zielbild

**Ein Desktop-Programm, keine Browser-App** (Nutzer-Vorgabe 2026-11-25). Das Programm ist eine Windows-`.exe` mit Installer
(MSI), läuft offline, Dateien bleiben lokal, ohne Server und ohne Browser-Tab. Tauri nutzt die in Windows eingebaute WebView2
nur als Darstellungsteil im eigenen Programmfenster, gleich wie das neue Microsoft Teams oder Outlook.

```
 ┌──────────────────────────── Fenster (Tauri 2, WebView2 / WKWebView) ───────────────────────────┐
 │  Frontend  desktop/src  (TypeScript)                                                            │
 │   Tokens · Bausteine · Gerüst (Leisten, Spalten, unterer Bereich) · Blatt-Renderer (Canvas)     │
 │   hält nur Ansichtszustand: Kamera, offene Reiter, Hover, Eingaben in Feldern                   │
 └───────────────▲─────────────────────────────────────────────┬───────────────────────────────────┘
                 │ Ereignisse (doc_changed, selection, status,  │ Befehle (exec), Abfragen (query),
                 │ ai_delta, overlay, agent_cursor, voice)      │ Zeiger/Tasten im Blatt (input)
 ┌───────────────┴─────────────────────────────────────────────▼───────────────────────────────────┐
 │  msdesk  desktop/src-tauri   dünne Hülle: Tauri-Befehle ↔ Nachrichten, Fenster, Dateidialoge     │
 │          (nur Entwickler-Build: Testzugang für Screenshots im Prüfstand, nie im Installer)      │
 └───────────────────────────────────────────────┬─────────────────────────────────────────────────┘
                                                 │ Kanal (Nachricht → Antwort)
 ┌───────────────────────────────────────────────▼─────────────────────────────────────────────────┐
 │  mscore  (neu, kein UI)  EIN Kern-Thread besitzt den Zustand                                    │
 │   Workspace (Session, Blatt, Auswahl, Undo/Redo, gen, Caches) · Befehlsregister · Werkzeug-     │
 │   Automaten · Inspektor-Modell · Agenten-Laufzeit (Runner, Parallel, Swarm) · Sprache ·         │
 │   Einstellungen + Übernahme app.ron                                                             │
 └───────────────────────────────────────────────┬─────────────────────────────────────────────────┘
        msproject (Pläne, Agenten-Werkzeuge, Sidecar)  ·  msformat  ·  msai  ·  mscatalog
```

Ordner:

```
kloxy-rs/
  crates/msformat, msproject, msai, mscatalog   unverändert
  crates/mscore                                 neu: Editor-Kern ohne UI
  crates/msedit                                 egui, läuft bis Gleichstand weiter, dann gelöscht
  desktop/                                      neu: Tauri-Projekt
    package.json, vite.config.ts
    src/                                        Frontend
      tokens/  components/  shell/  sheet/  panels/  dialogs/  ipc/
    src-tauri/                                  Crate `msdesk` (im Cargo-Workspace)
```

## 3. Entscheide

| # | Entscheid | Grund |
|---|---|---|
| E1 | **Kern bleibt Rust, Oberfläche wird Web (Tauri 2).** In egui wird ab sofort keine neue Oberfläche mehr gebaut, nur Fehler behoben. | Nutzer-Entscheid. Leisten, Listen, Dialoge und Typografie sind im Web viel leichter sauber zu bauen. Der Rust-Kern bleibt, wo er stark ist. |
| E2 | **Ein Zustandsbesitzer: der Kern-Thread** (Actor). Tauri-Befehle schicken Nachrichten und warten auf die Antwort. Das Frontend hält nur Kopien. | Agenten, Helfer-Sitzungen, Sprache, Undo und Speichern greifen auf dasselbe Dokument zu. Zwei Wahrheiten (Kern + Browser) wären die grösste Fehlerquelle. Kein Umbau von `Rc` auf `Arc` nötig. |
| E3 | **Das Blatt zeichnet das Frontend** aus der Zeichenliste von `msformat` (Canvas 2D). Je Blatt und Stand `gen` gibt es einen Bild-Cache. Die Kamera (Zoom, Scrollen) gehört nur dem Frontend. Eine eigene Overlay-Ebene zeigt Auswahl, Griffe, Vorschau, grüne KI-Vorschläge und Agenten-Zeiger. WebGL nur, wenn die Messung (T0) es verlangt. | Zoom und Scrollen ohne Rundlauf zum Kern, also immer flüssig. Blatttexte nutzen dieselben Systemschriften (Arial, Arial Narrow) wie heute. |
| E4 | **Werkzeuge sind Zustandsautomaten im Kern.** Eingabe: Zeiger und Tasten in Blattkoordinaten, ein Paket pro Bildschirmbild (requestAnimationFrame). Ausgabe: Änderung und/oder Overlay (Vorschau, Fangpunkte, Hinweis, Cursor). | Linienführung, Fang-Spur, Mitnahme von Leitungen und Autoconnect sind fertiger Rust-Code. Er bleibt, wo er ist. |
| E5 | **Ein Befehlssystem.** Jede Funktion ist ein Befehl im Register des Kerns: Id, Name, Tastenkürzel, Befehlszeilen-Alias (AutoCAD-Gewohnheit), Parameter, verfügbar/aktiv je Zustand. Menüband, Kontextmenü, Strg+K, Befehlszeile, Tasten und KI rufen dieselben Befehle auf. Wo ein Befehl in der Oberfläche steht, entscheidet das Frontend. | Heute sind Befehle über Menüband, Palette (`Cmd`), Tastatur und Agenten-Werkzeuge verstreut. Das Register ist zugleich die Paritätsliste für den Umbau. |
| E6 | **Typen werden aus Rust erzeugt** (tauri-specta, Rückfall ts-rs). | Kern und Oberfläche können nicht auseinanderlaufen. |
| E7 | **Frontend: TypeScript + React + React Aria Components** (ungestylte, tastaturvollständige Bausteine: Baum, Liste, Menü, Reiter, Dialog, Kombifeld), TanStack Virtual für lange Listen, CSS Modules mit Tokens als CSS-Variablen, Phosphor-Icons. Bewusst **kein** Tailwind-Standardlook und kein shadcn. | Bausteine ohne eigenen Look: Das Aussehen kommt ganz aus unserem Designsystem (UX-Schritt 5). Genau die Standard-Bibliotheken erzeugen den generierten Einheitslook. |
| E8 | **Testzugang nur im Entwickler-Build:** `msdesk --serve` (Cargo-Feature `devserve`, im Release-Build nicht enthalten) öffnet einen lokalen Zugang. Darüber lässt sich die Oberfläche für Screenshots in jeder Fenstergrösse fernsteuern. | Prüfstand wie heute `tools/ux-shots.sh`. Das installierte Programm hat keinen Netzwerk-Zugang zur Oberfläche und ist keine Browser-App. |
| E9 | **Nutzerdaten bleiben:** Einstellungen (`settings_v2`) und Agenten werden aus `%APPDATA%\Schema-Editor\data\app.ron` gelesen, nie überschrieben. Neue Ablage daneben. Schlüsselbund unverändert. | Agenten, Ordner, Favoriten und KI-Zugang gehen nicht verloren. Die egui-App läuft parallel weiter. |
| E10 | **macOS nicht verbauen.** Tauri läuft auch auf dem Mac (WKWebView). Windows-Eigenes nur hinter Schnittstellen (heute schon: `tts`, `cpal`, Schlüsselbund). | Kollegen mit EWF arbeiten auf dem Mac. Nicht Ziel von Release 1. |

## 4. Protokoll Kern ↔ Oberfläche

```text
Abfragen (ändern nichts)
  workspace()                 → Pfad, Blätter {nr, titel, art, geändert}, gen, aktuelles Blatt, Auswahl
  page_items(blatt, gen)      → Zeichenliste des Blatts (T0: JSON; ab Bedarf kompaktes Binärformat)
  commands()                  → Register {id, name, kürzel, alias, gruppe, parameter}
  availability(gen)           → {id: verfügbar, aktiv}
  inspect()                   → Inspektor-Modell der Auswahl (Abschnitte, Felder, „Gemischt“)
  tree(art, filter)           → Blätter/Geräte/Symbole/Katalog als Baumknoten (seitenweise)
  table(liste, bereich)       → Zeilen für Bauteil-, Kabel-, Datenpunkt-, E/A-Liste (virtuell)
  problems()                  → Befunde der Prüfung (Art, Ort, Text, Sprungziel)

Befehle
  exec(id, args)              → {status, gen} oder Fehlertext
  set_field(pfad, wert)       → Inspektor-Änderung als ein Rückgängig-Schritt

Blatt-Eingabe
  input({art, blatt, x, y, tasten, mods, taste}) → Overlay {prims, cursor, hinweis, fang}

Ereignisse Kern → Oberfläche
  doc_changed {gen, blätter}  selection_changed  status  problems_changed
  ai_delta (Tauri-Channel, streamend)  ai_proposal  agent_cursor  voice_state
```

Regeln: Die Oberfläche fragt `page_items` nur für sichtbare Blätter ab, und nur wenn `gen` sich geändert hat. Sie rechnet
nichts, was der Kern schon kann. Längere Arbeiten (Prüfung, PDF, Agenten) laufen im Kern weiter und melden sich über Ereignisse.

## 5. Etappen

Jede Etappe endet mit grünen Tests und Screenshots bei 1280×720 und 1024×640 (siehe [[ui-layout-rules]]).
Ein Etappenziel ist eine Abnahme, die man prüfen kann, keine Aufzählung.

| Etappe | Inhalt | Abnahme |
|---|---|---|
| **T0 Durchstich** ✅ | `desktop/` anlegen. `msdesk` lädt `Schema_A3.ewf` (Kopie). Blatt 11 als Zeichenliste übertragen, Canvas zeichnet, Zoom/Scrollen. Ein Gerät per Kern-Werkzeug ziehen. **Messen.** | Rundlauf Zeiger → Overlay p95 < 8 ms. Blatt laden + zeichnen < 50 ms. Fliessendes Scrollen durch 24 Blätter mit 60 fps bei 1440×900. Blattschrift scharf bei 100 % und 150 %. Leerlauf-CPU ≈ 0. **Wenn der Rundlauf zu langsam ist:** Treffertest und Vorschau in einem WASM-Teil im Frontend (Plan B), Entscheid vor T2. |
| **T1 Kern** | `mscore`: Workspace aus `DocState` (Session, Blatt, Auswahl, Undo/Redo, Undo des Anlagenmodells, `gen`, Caches), Öffnen/Speichern, Einstellungen ohne eframe + Übernahme `app.ron`, Befehlsregister (Start mit allen Befehlen aus `cmdpalette.rs` + Menüband). `msedit` nutzt `mscore` und bleibt lauffähig. | Tests ohne Fenster. `msedit` verhält sich gleich (Screenshot-Vergleich). Übernahme-Test mit Kopie der echten `app.ron`. |
| **T2 Werkzeuge** | Automaten im Kern: Auswahl/Rahmen/Verschieben mit Mitnahme, Griffe an Leitungen, Leitung (4 Modi, Fang-Spur, Länge tippen), Punkt, Text, Symbol platzieren, Formen, Klemmen, Mehrfachleitung, Reihe, Autoconnect. Die heutigen `--do`-Testschalter werden Skript-Tests gegen `mscore`. | Alle `tests/wireedit.rs`-Fälle plus Skript-Tests grün, ohne Fenster. |
| **T3 Fundament Frontend** | Tokens und Bausteine aus UX-Schritt 5, Gerüst aus UX-Schritt 4, Blattansicht komplett, Befehlssystem (Menüband, Kontextmenü, Strg+K, Befehlszeile unten), Tastenkürzel, Prüfstand über `--serve`. | Bausteingalerie im Browser. Ein Blatt bearbeiten, speichern, in EWF-Korpus-Test byte-gleich. |
| **T4 Zeichnen (M1)** | Hauptaufgabe 1: Symbole einsetzen (Bibliothek, Schnellsuche, Favoriten), Blätter, Inspektor, Undo. **Erste Version für den Alltag.** | Ein reales Blatt in der neuen App gezeichnet, ohne egui zu öffnen. |
| **T5 KI-Spalte** | Agenten-Laufzeit im Kern (Runner, Parallel, Swarm, Vorschlag + Prüf-Tor), Chat immer sichtbar, Streaming über Channel, grüner Vorschlag im Blatt, Agenten-Zeiger, Sprache (F8). | Live-Auftrag an Zeichner mit Vorschlag → Übernehmen. |
| **T6 Prinzip → Elektro (M2)** | Hauptaufgaben 2+3: Blattart, Prinzip-Symbole, Aggregate, Katalog, Feldabgang, Abgleich Prinzip ↔ Elektro. | Durchgang Prinzipblatt → Feldabgänge im Stromlauf → Abgleich ohne Befund. |
| **T7 SPS-E/A (M3) und unterer Bereich** | Hauptaufgabe 4: Datenpunkt- und E/A-Liste als Tabelle unten (virtuell, sortier-/filterbar, Sprung ins Blatt), Kanaltexte. Prüfen-Befunde unten (Art per Symbolform, keine Farbpunkte). | E/A-Liste eines Projekts vollständig, Sprung von Zeile zu Kanal im Blatt. |
| **T8 Rest und Abschied von egui** | Listen, Revisionen, Schaltschrank, Übersetzen, Einstellungen, Katalog-Editor, Symbol-Editor, Agentenverwaltung, alle Dialoge. Paritätsliste (Anhang) abhaken. Installer (MSI), `msedit` löschen. | Jede Zeile im Anhang hat einen Ort in der neuen App oder ist bewusst gestrichen. |

T0–T2 hängen nicht vom Design ab und laufen parallel zu UX-Schritt 2–4. Ab T3 wird nur gebaut, was im Design entschieden ist.

### Stand T5 (2026-11-25): KI-Spalte läuft, live mit dem Modell geprüft

**Kern (`mscore::ai`, 20 Tests ohne Netzwerk):**
- Aus msedit unverändert übernommen (UI-frei): Agenten (`agents.rs`), Systemprompt und Werkzeugliste (`prompt.rs`), Plan (`plan.rs`).
- Neu: Agentenschleife (`runner.rs`): senden, Werkzeuge ausführen, weiter bis fertig, Kosten, Abbrechen, Zurücksetzen. Sie läuft ereignisgetrieben: Der Kern-Thread fragt alle 40 ms ab, solange eine Anfrage läuft, und meldet Änderungen als Ereignis „ai“.
- Zugang und eigene Agenten kommen aus den bisherigen Einstellungen (`app.ron`, nur gelesen). Der Schlüssel liegt im Schlüsselbund.
- Vorschlag: Ein Agent zeichnet in einen offenen Vorschlag.
  - Dessen neue Objekte sind im Blatt grün.
  - Übernehmen ist ein Rückgängig-Schritt und geht nur, wenn das Prüf-Tor nichts Neues meldet.
  - Verwerfen stellt das Blatt bytegleich wieder her.
  - Während der Vorschlag offen ist, sind Speichern, Zeichnen und Rückgängig gesperrt.
- `ai_snapshot()`: Agenten, Sitzungen mit Nachrichten, Vorschlag, geänderte Blätter.

**Oberfläche:**
- Chat-Spalte rechts, immer sichtbar: Agentenwahl, Nachrichten ohne Avatare, Werkzeugschritte als Liste, Vorschlagskarte mit Übernehmen/Verwerfen, Eingabe (Enter sendet, Strg+L fokussiert), Stop, neues Gespräch, Token und Kosten.
- „Projekt prüfen“ im Menüband (Prüfer, ohne Modell).

**Geprüft in der echten App:**
- Zeichner legt einen Vorschlag an → grün im Blatt und als Karte.
- „Übernehmen“ per Klick → ein Rückgängig-Schritt.
- Prüf-Tor: Ein Test-Strich, der die Spule -K16 überbrückt, sperrt Übernehmen mit klarem Grund.
- **Live mit Claude Opus 5.5:** Auftrag an den Zeichner. Das Modell las das Blatt, suchte und las Symbole und stellte eine sinnvolle Rückfrage, weil meine Koordinaten ausserhalb des Zeichenbereichs lagen. 20 s, 66 000 Token, ca. 0,18 $.

**Noch nicht dabei:**
- Delegieren an parallele Helfer, Agenten-Zeiger im Blatt, Sprache (F8), Anhänge.
- Agenten verwalten und KI-Zugang einrichten (T8; bis dahin in msedit).
- Mehrere Sitzungen je Agent, Firmenstandard im Prüf-Tor (Firmenprofil fehlt noch im neuen Kern).
- Der Strom des Textes während der Antwort wurde nicht sichtbar beobachtet (die Antwort kam in einem Stück).

### Stand T4 (2026-11-25): Symbole einsetzen läuft (Hauptaufgabe 1)

**Kern (`mscore`, 15 Tests):**
- `symbols.rs`: Symbolbuch.
  - Findet die Bibliotheken über die bisherigen Einstellungen (`app.ron`, nur gelesen) oder den Standardordner.
  - Indexiert mit `msproject::agent_tools::sym_index`.
  - Sucht über Name, Id und Gruppe; die Blattart bestimmt, was zuerst kommt.
  - Ohne Suchtext erscheinen zuerst die zuletzt gesetzten, dann die Alltags-Symbole.
  - Schaltschrank-Ansichten werden herabgestuft; sie haben kein Kennzeichenfeld.
- Werkzeug „Symbol setzen“ (`Tool::Place`): Schattenbild am Fangpunkt, Klick setzt, das Werkzeug bleibt aktiv, Esc beendet. Neue Geräte bekommen das nächste freie Kennzeichen, neue Klemmen die nächste Nummer (`retag_pasted`, `number_pasted_terminals` aus msformat).
- `inspect()` und `dev.tag`: Kennzeichen des gewählten Geräts anzeigen und ändern (ein Rückgängig-Schritt).
- `Flags.sel_units`: ein Gerät mit allen Teilen zählt als eine Auswahl.

**Oberfläche:**
- Symbol-Wähler am Cursor (Einfg oder Werkzeug „Symbol“) mit Vorschau je Symbol, Pfeiltasten und Enter.
- Eigenschaften-Kopf mit Kennzeichen-Feld.
- Öffnen-Dialog (Ordnerwahl, Plugin `tauri-plugin-dialog`). Bei Ungespeichertem öffnet er nicht.

**Geprüft in der echten App** (ausgelöste Tastatur- und Zeigerereignisse, Bildschirmfotos):
- Einfg → „schütz“ → Enter → zwei Schütze gesetzt (Kennzeichen automatisch) → Kennzeichen im Feld geändert.
- Öffnen eines anderen Schemas und die Sperre bei Ungespeichertem.
- Der native Ordnerdialog selbst ist nicht automatisch geprüft.

**Noch offen:**
- Favoriten, Drehen im Wähler (Format unbekannt, R1), Text-Werkzeug, Verwerfen-Dialog beim Öffnen.
- Nach „Rückgängig“ bis zum Ausgangszustand bleibt das Schema als ungespeichert markiert.
- Firmenbibliotheken (Firma HLK): Sie kommen nur mit, wenn sie in `app.ron` stehen.

### Stand T1/T2 (2026-11-25): Kern `mscore` steht, erste Werkzeuge laufen

**Neu: `crates/mscore`** (kein egui, kein Tauri; 12 Tests ohne Fenster, `crates/mscore/tests/workspace.rs`):

- `workspace.rs`:
  - Dokument, Blatt-Zwischenspeicher, Auswahl.
  - Rückgängig/Wiederholen über `Session::snapshot` (80 Schritte), Speichern.
  - `Flags` (ungespeichert, Rückgängig möglich, Fangen, Linienmodus, Werkzeug) nach jeder Eingabe.
- `tools.rs`: Werkzeuge als Zustandsautomaten.
  - Auswahl: Klick, Umschalt-Klick, Aufziehrahmen nach AutoCAD-Regel (links→rechts nur Umschlossenes, rechts→links alles Berührte), Ziehen mit Mitnahme der Leitungen.
  - Leitung: Modi 90°/Auto/45°/Frei, Knick wechseln, Fang auf Anschlüsse, Leitungsenden und Raster, Kette, Ende am Anschluss.
  - Punkt.
  - Das gesperrte Formular (Rahmen, Schriftfeld) ist nie wählbar.
- `commands.rs`: `exec(id)` mit Rückgängig, Wiederholen, Speichern, Löschen, Kopieren, Alles wählen, Ausrichten (8 Befehle), Am Raster, Fangen, Linienmodi, Werkzeugwahl. `implemented()` nennt die Ids; die Oberfläche entsperrt genau diese.
- `wire.rs` (Binärformat) ist vom Durchstich in den Kern gewandert; `msdesk` ist jetzt nur noch Tauri-Hülle (`kern.rs` = Kern-Thread).

**Oberfläche:**
- Aufziehrahmen, Leitungsvorschau und Fangpunkt in der Überlagerung.
- Esc/Rechtsklick brechen ab, Tab wechselt den Knick, Enter/Leertaste wiederholt den letzten Befehl, Strg+A/Z/Y/S.
- Titel mit „*“ bei Ungespeichertem, Schnellzugriff zeigt Speichern/Rückgängig nur an, wenn möglich.

**Geprüft in der echten App** (echte Zeigerereignisse über das DevTools-Protokoll, Bildschirmfotos): Leitung mit Knick gezeichnet, Rückgängig aktiv, Aufziehrahmen.

**Noch nicht gebaut (bleibt gesperrt, mit Etappe im Tooltip):**
- Symbol setzen (braucht Bibliothek und Wähler, T4).
- Text, Formen, Klemmen, Mehrfachleitung, Reihe, Autoconnect.
- Griffe an Leitungen, Länge tippen, Fang-Spur.
- Drehen/Spiegeln, Verbinden/Ordnen, Formular-Sperre als Schalter.
- Einstellungen und Übernahme von `app.ron` (E9).
- Das Befehlsregister liegt noch im Frontend; der Kern liefert nur die Liste der ausführbaren Ids.

**Entscheid:** `msedit` bleibt unverändert (eingefroren) und wird nicht auf `mscore` umgestellt, da es in T8 gelöscht wird. `DocState` existiert deshalb vorübergehend doppelt.

### Stand T3 (2026-11-25): Gerüst steht, Befehle folgen

**Gebaut** in `desktop/src`:

- `design/tokens.css` und `design/sg.css`: Kopie aus dem Designsystem, das die Quelle bleibt.
- `state.ts`: Zustand der Oberfläche.
- `commands/registry.ts`: Befehlsregister mit rund 90 Befehlen. Jeder hat Name, Befehlszeilen-Name, Kurzbefehl, Tasten und Etappe.
- `shell/`:
  - Titelleiste: eigenes Fenster ohne Windows-Rahmen, Schnellzugriff, Fensterknöpfe.
  - Reiterzeile mit Arbeitsbereich-Wahl, Menüband aus `ribbonLayout.ts` je Arbeitsbereich, Kontext-Reiter bei Auswahl.
  - Linke Spalte je Arbeitsbereich mit Blättern nach Blattart.
  - Rechte Spalte (Eigenschaften-Kopf und KI).
  - Befehlszeile wie AutoCAD: Tippen irgendwo startet sie, Enter wiederholt.
  - Unterer Bereich je Arbeitsbereich, Statusleiste.
- Dunkles Blatt (`darkLook`, aus msedit `ink_dark` übertragen), umschaltbar mit „Blatt weiss“.
- Der Arbeitsbereich folgt der Blattart. `PageInfo.kind` kommt aus dem Kern (`is_principle_sheet`; Listen erkennt er an `List`/`Work`).

**Geprüft:**

- Bildschirmfotos des echten Fensters auf Blatt 1, 12 und 24 sowie mit Auswahl.
- Werkzeuge: `scratchpad/shot.ps1` mit `--page N --top`; Zugriff über das DevTools-Protokoll mit `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222` und `cdp-eval.mjs`.
- Fehler gefunden und behoben: Wenn wegen der Grenze von einem Blatt pro Bild noch Blätter fehlten, hörte die Zeichenschleife auf.

**Offen in T3:**

- Ein Teil der Befehle ist gesperrt, mit Angabe der Etappe; sie kommen in T2, T4 bis T8.
- Der Treffertest im Kern wählt auch den Formular-Rahmen. Er braucht den Filter wie msedit („Formular“-Schalter); das gehört zu T2.
- Prüfung bei 1024×640, Tastaturbedienung der Reiter.

### Ergebnis T0 (2026-11-25): bestanden, Plan B nicht nötig

Gebaut: `desktop/` (Vite 8, React 19, TypeScript; Tauri 2.12), Crate `msdesk` im Workspace mit Kern-Thread (`src-tauri/src/core.rs`),
Binärformat der Zeichenliste (`wire.rs`, Rohdaten über den schnellen IPC-Kanal), Canvas-Zeichner (`src/sheet/render.ts`),
Blattansicht mit Bild-Speicher und Overlay (`src/sheet/controller.ts`), Messlauf (`src/bench.ts`).

- Aufruf: `msdesk <Schema.ewf> [--bench ergebnis.json]`.
- Bauen: `cd desktop && npx tauri build --no-bundle`.
- Programm: 9,7 MB (msedit: 21,5 MB).

Messung auf dem Arbeitsrechner. Der Bildschirm hat 1920×1200 bei 150 %, also nur **1280×800 logische Pixel**. Beispielprojekt Schema_A3 mit 13 Blättern, bis 1169 Einträge je Blatt:

| Kriterium | Ziel | 150 % | 100 % |
|---|---|---|---|
| Zeiger → Overlay gezeichnet, ein Auftrag pro Bild, p95 | < 8 ms | 5,7 ms | 5,9 ms |
| Gerät ziehen (Leitungen folgen), Zeiger → Pixel, p95 | < 8 ms | 5,9 ms | 6,2 ms |
| davon Rechenzeit im Kern | – | 0,1–0,7 ms | 0,1–0,7 ms |
| Loslassen → neuer Stand sichtbar | – | 12,6 ms | 8,7 ms |
| Blatt holen + dekodieren + rendern, p95 (max) | < 50 ms | 10,4 ms (28) | 11 ms (16) |
| Fliessend durch alle Blätter, kalt und warm | 60 fps | 60 fps, 0 Bilder > 20 ms | 60 fps, 0 Bilder > 20 ms |
| Zoomschritt auf 100 % | – | 5,7 ms | 1,9 ms |
| Blattschrift | scharf | scharf | scharf, mit ClearType |
| Leerlauf-CPU | ≈ 0 | 1,3 % eines Kerns (Messanzeige des Durchstichs) | – |
| Speicher privat | – | 282 MB, davon 120 MB Blatt-Bilder | – |

Zum Vergleich msedit (egui) mit demselben Projekt: **99,5 % eines Kerns im Leerlauf** (zeichnet dauernd neu), 102 MB privat.

Erkenntnisse:

- Die CSP muss `connect-src ipc: http://ipc.localhost` erlauben. Sonst fällt Tauri still auf JSON zurück, und Binärdaten kommen als Zahlen-Array an.
- 300 Aufträge ohne Pause bringen p95 13 ms. Deshalb fasst die Blattansicht Bewegungen zusammen: höchstens ein Auftrag unterwegs, die letzte Bewegung gewinnt.
- Ein Messlauf braucht ein Fenster im Vordergrund (`always_on_top`), sonst drosselt WebView2 die Bildwiederholung.

## 6. Zusammenspiel mit dem UX-Neuaufbau

| UX-Schritt | Stand | Ergebnis fliesst in |
|---|---|---|
| 1 Aufgaben | ✅ 2026-11-25: Symbole einsetzen → Prinzipschema → Elektroschaltplan → SPS-E/A. KI immer sichtbar. Unterer Bereich ok. Vorbild AutoCAD. | Reihenfolge M1–M3, Struktur |
| 2 Inventar | ✅ Anhang A | Paritätsliste T8, Struktur |
| 3 Struktur | offen: Bereichsplan mit Vorbildern (AutoCAD Electrical Project Manager/Icon Menu/PLC I/O, AutoCAD Befehlszeile + Statusleiste, EPLAN Navigatoren, KiCad 9, JetBrains Tool Windows) | Gerüst T3 |
| 4 Graue Wireframes | offen: 2–3 Varianten als klickbare HTML-Seite. Weil das Frontend jetzt Web ist, kann die gewählte Variante direkt zum Gerüst werden. | T3 |
| 5 Designsystem | ✅ https://claude.ai/artifact/DW7LCcwNzyeEC78qwZamAw | Tokens + Bausteine T3 |
| 6 Look | ✅ Leitwarte (dunkel) mit Leiterorange; Kopf K1 Arbeitsbereich + Gerät-Kontextreiter (siehe `ux-struktur-recherche.md`) | Tokens |
| 7 Umsetzung | = T3–T8 | |

Erste Folgerungen aus Schritt 1 für Schritt 3 (Hypothesen, im Wireframe zu prüfen):

- **Die Struktur folgt heute nicht dem Arbeitsablauf.** Prinzipschema ist auf 4 Orte verteilt: Blattart im Kontextmenü der Blattliste, „Elektro/Prinzip“ im Symbol-Reiter, Aggregat unter Projekt › Struktur, Katalog als linker Reiter. SPS-E/A liegt klein unter Listen › Auswertungen und im Reiter Prüfen › Abgleich. Die Hauptaufgaben brauchen jeweils einen erkennbaren Ort.
- **Die Symbolbibliothek folgt der Blattart von selbst.** Prinzip-Symbole auf Prinzipblättern, Elektro-Symbole auf Stromlaufblättern. Der Umschalter Elektro/Prinzip entfällt.
- **AutoCAD-Gewohnheiten:**
  - Befehlszeile mit Autovervollständigung unten.
  - Raster, Fangen und Linienmodus als Schalter in der Statusleiste, nicht im Menüband.
  - Enter oder Leertaste wiederholt den letzten Befehl, Esc bricht ab.
  - Kurzbefehle wie L für Leitung.
- **Rechts ist die KI immer sichtbar.** Eigenschaften brauchen deshalb einen eigenen festen Ort, nicht einen Reiter neben der KI. Kandidaten: rechts geteilt (Eigenschaften oben, KI unten) oder links (wie die AutoCAD-Eigenschaftenpalette).
- **Unten liegt der Ergebnisbereich:** Prüfen, Listen, E/A-Tabelle, Befehlszeile.
- **Status nur über Form und Text,** keine Farbpunkte (siehe [[ui-layout-rules]]).

## 7. Risiken

| Risiko | Gegenmittel |
|---|---|
| Rundlauf WebView2 ↔ Kern zu langsam beim Ziehen | T0 misst zuerst. Plan B: Treffertest/Vorschau als WASM im Frontend. Der Kern bleibt Besitzer. |
| Blattschrift weicht von egui/PDF ab (Laufweiten) | Gleiche Systemschriften. `msformat::draw::text_width` bleibt massgebend für Umbruch. Vergleich Canvas ↔ PDF-Vorschau im Prüfstand. |
| Umfang (≈ 18 000 Zeilen Oberfläche neu) | Reihenfolge nach Hauptaufgaben (M1–M3). Die egui-App bleibt für seltene Funktionen nutzbar, bis T8 fertig ist. |
| Parallele Sitzungen bauen weiter an egui-Oberfläche | Regel unten. ARCHITEKTUR.md verweist auf dieses Dokument. |
| Zwei Programme greifen gleichzeitig auf dasselbe Schema zu | Sperrdatei im Projektordner. Die zweite App öffnet nur lesend. |

## 8. Regeln ab sofort (alle Sitzungen)

1. Keine neue Oberfläche in `msedit` (egui). Fehlerbehebungen ja.
2. Neue Funktionen: Logik in `msproject`/`mscore` mit Tests, dazu ein Eintrag im Befehlsregister. Die Oberfläche kommt im Frontend.
3. `mscore` kennt weder egui noch Tauri. `msdesk` ist dünn: nur Übersetzung Tauri ↔ Kern.
4. Das Frontend rechnet keine Schema-Logik nach. Es fragt den Kern.
5. Kompatibilität bleibt oberstes Gebot: Korpus-Tests byte-genau, Zusatzdaten nur im Sidecar.

---

## Anhang A: Inventar der heutigen Oberfläche (UX-Schritt 2)

Aufgaben: **S** Symbole einsetzen · **P** Prinzipschema · **E** Elektroschaltplan · **IO** SPS-E/A · **V** Verwaltung/Ausgabe · **KI**

### Menüband (Datei + 7 Reiter)

| Reiter | Gruppe | Befehle | Aufgabe | Beobachtung |
|---|---|---|---|---|
| Start | Zeichnen | Auswahl, Leitung, Punkt, Text, Formen, Symbol, Klemmen | S, E | doppelt in der schwebenden Leiste |
| | Einfügen | Netz ▾, Paket ▾, Datum | E | |
| | Ordnen | Verbinden, Ordnen ▾ (Leitungen, Geräte) | E | |
| | Ausrichten | 6× Ausrichten, 2× Verteilen | E | |
| Objekt | Anordnen | Nach vorne, Nach hinten, Drehen ▾ (90° l/r, 180°, spiegeln) | E | |
| | Gerät | Artikeltyp, Tauschen, Hilfskontakte … | E | Artikel auch unter Listen |
| | Schutz | Sperren, Entsperren, Am Raster, Alle entsperren, Formular | E | „Am Raster“ ist kein Schutz |
| Blatt | Blätter | Neues Blatt, Einsetzen …, Verschieben …, Entfernen …, Als Vorlage … | V | |
| | Blatt | Eigenschaften, Aktualisieren | V | Eigenschaften = rechte Spalte (doppelt) |
| | Ausgabe | PDF ▾ (alle, dieses, SVG, DXF, Revisions-PDF), Drucken ▾ | V | |
| Projekt | Projekt | Projektdaten, Firmenprofil, Makros …, Übersetzen … | V | |
| | Struktur | Neue Anlage, Aggregat …, Ebenen == ++ … | P | Prinzip-Arbeit versteckt in „Projekt“ |
| | Kennzeichnung | Nummerieren ▾ (Geräte, Klemmen, Kabel), Kennbuchstaben …, Anlage / Ort … | E | |
| | Klemmen | Klemmenplan, Abbruchstellen | E | |
| Listen | Auswertungen | Bauteilliste, Datenpunkte, Geräteliste, E/A-Liste, Listen-Agent | IO, V | Hauptaufgabe IO hier klein versteckt |
| | Leitungen | Kabelliste, Verbindungen, Leiternummern … | E | |
| | Artikel | Artikelliste bearbeiten …, Preisliste … | V | |
| | Schaltschrank | Ansicht anlegen …, Bearbeiten …, Aktualisieren | E | ist keine Liste |
| | Export | CSV ▾ | V | |
| Ansicht | Scrollen | Fliessend / Seite | – | |
| | Einblenden | Raster, Fangen, Pfade, Rasterweite ▾ | E | AutoCAD: gehört in die Statusleiste |
| | Fenster | Zurücksetzen, Einstellungen | – | |
| KI | Sitzung | Neue Sitzung ▾, Projekt prüfen | KI | doppelt mit Starter-Liste in der KI-Spalte |
| | Verwalten | Agenten, KI-Zugang | KI | |

### Linke Spalte (5 Reiter, je mit eigener Unterebene)

| Reiter | Unterebene | Inhalt | Beobachtung |
|---|---|---|---|
| Blätter | Liste / Struktur / Ordner | Blattliste, Anlagenbaum, Projektordner | Blattart nur im Kontextmenü |
| Ebenen | – | Objekte des Blatts nach Typ (Geräte, Klemmen, Kabel, Verweise, Leitungen, Texte …) | heisst „Ebenen“, ist eine Objektliste; überschneidet sich mit Geräte |
| Symbole | Häufig / Favoriten / Zuletzt / Alle × Elektro / Prinzip | Bibliothek als Kacheln, Hilfetext fest unten | zwei Umschalter-Reihen |
| Geräte | Kennzeichen / AKS | Gerätebaum | `=LC31.D2 +3E2` in jeder Zeile wiederholt |
| Katalog | – | Aggregattypen, Produkte | gehört zur Prinzip-Arbeit |

### Rechte Spalte (4 Reiter)

| Reiter | Unterebene | Inhalt | Beobachtung |
|---|---|---|---|
| KI | – | Starter-Liste (7 Agenten mit „Starten“), Chat | Buchstaben-Kacheln, zweimal „L“ |
| Eigenschaften | einklappbare Abschnitte | Inspektor der Auswahl oder des Blatts | kämpft mit KI um denselben Platz |
| Prüfen | Verbindungen / Abgleich / Texte / Standard | Befunde mit Farbpunkten, Zähler mit Farbpunkten | Ergebnisliste, gehört nach unten |
| Revisionen | – | Erklärtext + Startknopf | Projektvorgang, kein Seitenpanel |

### Dialoge (`Dialog`-Enum, 20)

Suchen/Ersetzen · Neues Blatt · Blatt einsetzen · Blatt verschieben · Blatt entfernen · Neu nummerieren · Anlage/Ort ·
Klemmen nummerieren · Artikel wählen · Text bearbeiten · Neuer Text · Neues Projekt · Schliessen bestätigen · KI-Zugang ·
Projektdaten · Firmenprofil · Makros · Netz speichern · Meldung · Einstellungen (Darstellung, Zeichnen, Ordner, KI, Tasten)

### Weitere Fenster und Ansichten

Bauteilliste (`evalui`) · Kabel-/Verbindungsliste (`wirelistui`) · Datenpunkte (`datapointui`) · Kennzeichnung (`designationui`) ·
Tauschen (`swapui`) · Kanaltexte (`chantextui`) · Standard (`standardui`) · Abgleich (`reconcileui`) · Revisionen (`revisionui`) ·
Symbol-Editor (`symeditor`) · Artikelliste (`articleui`) · Katalog-Editor (`catalogedit`) · Produktliste einlesen (`catalogimport`) ·
Aggregat umbenennen (`renameui`) · Typicals (`typicalui`) · Ordner (`foldersui`) · Anlagenstruktur (`structui`) ·
Symbol-Schnellsuche (`sheet/palette`) · Schaltschrank (`cabinetui`) · Agentenverwaltung (`Screen::Agents`) · Befehlssuche (Strg+K) ·
schwebende Werkzeugleiste · Kontextleiste Linienmodus · Blattkopf · Statusleiste

### Navigationsebenen heute

7 Menüband-Reiter + 5 linke + 4 rechte Reiter + 5 Umschalter-Gruppen mit zusammen 15 Stellungen = **4 Ebenen**, 31 Stellen zum Umschalten.
Ziel für Schritt 3: höchstens 2 Ebenen, jede Hauptaufgabe mit einem eigenen sichtbaren Ort.

### Stand T6 (2026-11-25): Prinzip → Elektro, Befunde, Feldabgang

**Kern (`mscore::project`, `Tool::Feeder`; 25 Tests grün):**
- Das Anlagenmodell kommt aus dem Sidecar `<Name>.schemagpt.json` (nur gelesen; fehlt er, bleibt das Modell leer).
- `nav_rows()`: Zeilen aus `msproject::devnav` mit Zustand `offen` (im Prinzipschema, noch nicht im Stromlauf), `platziert` oder `abweichend` (Stromlauf ohne Prinzip). Zwischengespeichert nach Stand.
- `problems()`: Verbindungsprüfung über alle Blätter plus Abgleich Modell ↔ Schema, je mit Schwere (Fehler, Warnung, Hinweis), Quelle, Blatt und Objekten.
- Feldabgang als Werkzeug: Gerät wählen, Klemmenlinie anklicken. Klemmen, Kabel, Feldgerät und Leitungen entstehen in **einem** Rückgängig-Schritt. Die Linie rastet auf eine vorhandene Klemmenreihe ein; passt der Abgang nicht aufs Blatt, wird nichts gezeichnet.

**Oberfläche:**
- Links Elektro „Zu platzieren“: Zeilen mit Form (Kreis offen, Haken platziert, Dreieck abweichend) und Sprung ins Blatt, darunter die Feldgeräte der Bibliotheken zum Setzen.
- Links Prinzip „Aggregate“: Zeilen mit Blättern des Prinzipschemas.
- Unten „Prüfen“: Tabelle der Befunde, Klick springt ins Blatt und wählt die Objekte.
- Die Listen laden nach jeder Änderung neu (Befehl, Zeigeraktion, KI).

**Geprüft in der echten App (Beispielprojekt):** 15 Befunde, 10 Feldgeräte. Feldabgang „Drehstrom-Motor 3~“ gesetzt (Klemmen 27–30, Kabel -W9, Gerät -M4), Schema „geändert“, Befunde 15 → 20 (die Leitungsenden oben sind offen, bis sie angeschlossen sind), ein Rückgängig nimmt alles zurück.

**Offen / bewusst weggelassen:**
- Das Beispielprojekt hat kein Anlagenmodell und keine Geräte mit AKS; die Navigatorliste ist dort leer. Die Zeilen sind nur im Kerntest mit einem Modell-Aggregat geprüft.
- Das Schattenbild des Feldgeräts steht pauschal 60 pt unter der Klemmenlinie.
- Rohrnetz-Prüfung (braucht Medien- und Anschlusstabelle aus dem Firmenordner), Firmenstandard und Kataloge (`None`), „KI: Feldabgang setzen“ als Knopf (der Zeichner hat das Werkzeug schon), Datenpunkte im Prinzip-Bereich.
- Ein neu gesetzter Feldabgang trägt noch kein AKS; die Zeile im Navigator wird erst „platziert“, wenn das Gerät das AKS trägt.

### Stand T7 (2026-11-25): SPS-E/A

**Kern:** `Workspace::io_rows()` baut die E/A-Liste aus `Session::data_points` (Steuergeräte per Namensmuster, gespeichert im Sidecar unter `controllers`, sonst Standardmuster SPS/DDC/PLC/Regler …), zwischengespeichert nach Stand. `io_export(pfad)` schreibt CSV (Semikolon, BOM, Excel). Tauri: `io_rows`, `io_export`. Kerntest mit Schütz -K11 als Steuergerät: 11 Zeilen.

**Oberfläche (Arbeitsbereich SPS-E/A):** Unten die E/A-Tabelle (Kanal, Art, Anlage, Aggregat, Datenpunkt, Funktion, Gerät, Benennung, Klemmen, Blatt): Kopf anklicken sortiert, Textfilter, Zähler je Kanalart, CSV-Export, Klick auf eine Zeile springt zum Blatt. Links „Steuergeräte“ mit Belegung je Kanalart; Klick filtert die Tabelle. In der echten App geprüft (Sortieren, Filtern, Sprung).

**Offen:** Sprung geht aufs Blatt, nicht zum Gerät im Blatt (die Datenpunktliste liefert nur das Blatt); Steuergerät-Muster lassen sich noch nicht in der Oberfläche ändern (nur im Sidecar); Kanaltexte-Prüfung (`chantext`) und Belegung freier Kanäle fehlen; Beispielprojekt hat keine SPS (Test mit -K11).

### Stand T8 (2026-11-25): erster Teil – Ausgabe und KI-Zugang

**Fertig:**
- Ausgabe im Kern (`mscore::output`): PDF alle Blätter oder ein Blatt (klickbare Querverweise und Web-Adressen), DXF (R12, mm), Drucken über das Standardprogramm für PDF. Befehle `file.pdf`, `file.pdf1`, `file.dxf`, `file.print` mit Dateiwahl in der Oberfläche. Geprüft: 13 Blätter → PDF 105 KB, Blatt 12 als DXF.
- KI-Zugang (`mscore::ai::access`, Dialog `AccessDialog`): Anbieter mit Herkunft des Schlüssels (Schlüsselbund, Umgebung, fehlt); Schlüssel setzen und entfernen, nur im Schlüsselbund. Anbieter und Modelle werden weiter aus `app.ron` gelesen. Geprüft: Dialog öffnet, Anthropic zeigt „Schlüssel im Schlüsselbund“.

**Noch offen in T8:** Listen/Revisionen/Schaltschrank im Blatt mit Artikeln (Listen im PDF ohne Artikelpreise), Übersetzen, Einstellungen (Bibliotheken, Firmenprofil, Projektdaten), Agentenverwaltung (eigene Agenten anlegen/ändern), Katalog-Editor, Symbol-Editor, Speichern unter, Neu, Blattverwaltung (neu, einsetzen, verschieben, entfernen), T2-Rest (Text, Formen, Klemmen, Drehen/Spiegeln, Reihe, Verbinden/Ordnen, Griffe), Installer (MSI), `msedit` löschen, Paritätsliste Anhang A abhaken.

### Stand T8, zweiter Teil (2026-11-25): Blattverwaltung

**Kern (`mscore::pages`, 28 Tests grün):** neues Blatt (aus Formular/Vorlage), Blatt verschieben (neue Nummer, Verweise und Felder werden angepasst), entfernen, aus einem anderen Schema einsetzen, neues Projekt aus einer Vorlage. Jede Änderung ist ein Rückgängig-Schritt; schlägt sie fehl, wird der Zustand vom Schnappschuss wiederhergestellt (`rollback`) und die Meldung kommt in den Dialog. Formulare liegen im Ordner „Formulare“ neben der ersten Symbolbibliothek.

**Oberfläche:** Befehle `sheet.new`, `sheet.insert`, `sheet.renumber`, `sheet.remove`, `file.new` (Strg+N) mit je einem Dialog (`PageDialogs.tsx`). Nach Rückgängig/Wiederholen gleicht die Oberfläche die Blattliste ab.

**Geprüft in der echten App:** Blatt anlegen (Nummer 25 vorgeschlagen), auf 50 verschieben, entfernen, Rückgängig bringt Blatt 50 zurück, Liste und Blattzähler folgen.

**Offen:** Speichern unter (der Kern kennt nur Speichern am Ort), „Neues Projekt“ nur mit Vorlage-Projekt, Formularordner nicht aus den Einstellungen wählbar, kein Kontextmenü an der Blattliste, Dialoge ohne Fokusfalle.

### Stand T2-Rest, erster Teil (2026-11-25): Ändern und Ordnen als Kernbefehle

- Neu `crates/mscore/src/modify.rs`: `mod.rotate` (90° rechts, Strg+R), `mod.rotate.left`, `mod.rotate.180`, `mod.mirror` (waagrecht), `mod.flip` (senkrecht), `mod.front`, `mod.back`, `arr.connect`, `arr.wires`, `arr.devices`. Logik aus `msedit` (autolayout.rs, ops.rs) übernommen, Planung bleibt in `msproject`.
- Jeder Befehl ist ein Rückgängig-Schritt; bewirkt er nichts, wird der Schritt wieder weggenommen und die Meldung sagt warum. Bei offenem KI-Vorschlag gesperrt.
- Tests: 30 in `tests/workspace.rs` grün (neu: Drehen/Spiegeln mit Rückgängig auf Byte-Gleichheit, Verbinden/Ordnen melden statt still zu scheitern). Live geprüft auf Blatt 12: alle Befehle laufen mit Meldung.
- Grenzen: Sperren durch den Nutzer (Locks) kennt `mscore` noch nicht, gesperrte Objekte werden also mitgedreht/geordnet. Die Befehle haben noch kein Menü „Drehen ▾“, sie sind über Befehlszeile und Strg+R erreichbar. Offen im T2-Rest: Text, Formen, Klemmen, Mehrfachleitung, Reihe, Autoconnect, Griffe, Länge tippen, Fang-Spur.

### Stand T2-Rest, zweiter Teil (2026-11-25): Text-Werkzeug

- Kern: `Tool::Text`, `ToolState.text_at`, `InputOut.ask_text`, Befehle `tool.text` und `tool.text.commit` (Argument: erste Zeile Schriftgrösse, danach der Text; Standard 12 pt, 4 bis 72). Klick merkt die Stelle (mit Fang), Einfügen ist ein Rückgängig-Schritt, leerer Text wird abgelehnt.
- Oberfläche: Dialog „Neuer Text“ (mehrzeilig, Enter fügt ein, Umschalt+Enter neue Zeile). Das Werkzeug bleibt aktiv, mehrere Texte nacheinander sind möglich; Esc beendet.
- Test 31 grün, live: Klick → Dialog → Einfügen → Meldung → Rückgängig. Den Text auf dem Blatt habe ich im Bild nicht erkannt (Stelle liegt unten links, klein).
- Offen: bestehenden Text ändern (Doppelklick), Textstil (Fett, Ausrichtung), Fang-Spur.

### Stand T2-Rest, dritter Teil (2026-11-25): Klemmen und Mehrfachleitung

- Neu `crates/mscore/src/terminals.rs`: `Tool::Terminal` (Klick auf eine Leitung setzt eine Klemme, die Leitung wird geteilt; erste Klemme einer Leiste `MKle_X`, weitere `mKle_X`, Umschalt+Klick beginnt eine neue Leiste; Schattenbild folgt der Leitung) und `Tool::Multi` (Rahmen über freie Anschlüsse und offene Leitungsenden, Umschalt+Klick fügt einzelne hinzu oder nimmt sie weg, Klick setzt alle Leitungen parallel zum Ziel, Verbindungspunkte automatisch; Vorschau und Markierungen in der Überlagerung). Je ein Rückgängig-Schritt.
- Befehle `tool.terminal` (KLEMME, X) und `tool.multi` (MEHRFACH, MF); Menüband Elektro: Klemmen gross, Mehrfachleitung im Stapel neben Punkt und Text. `InputOut.marks`.
- Tests: 33 grün (Klemme mit Rückgängig, Mehrfachleitung markieren/setzen/zurück). Live: Mehrfachleitung 53 Anschlüsse markiert, Vorschau 53, 53 Leitungen gesetzt, Rückgängig. Klemmen-Klick in der App nicht ausgeführt (nur Kerntest und Werkzeugwahl).
- Grenzen: Klemme passt nur auf Leitungen in Richtung ihrer Anschlüsse (Drehen eines Klemmensymbols fehlt); Sperren durch den Nutzer fehlen im Kern; Fang an der Spur der Mehrfachleitung ohne Ausrichtung zum Startpunkt.
- Offen im T2-Rest: Formen, Reihe, Autoconnect, Griffe an Leitungen, Länge tippen, Fang-Spur, Text ändern.

### Stand T2-Rest, vierter Teil (2026-11-25): Griffe an Leitungen

- Neu `crates/mscore/src/wires.rs` (Logik aus `msedit::sheet::wireui`), im Auswahl-Werkzeug: Klick auf eine Leitung wählt den ganzen Leitungszug; Ende oder Knick ziehen legt den Zug von dort neu (Stil bleibt: eckig, 45°, frei; Umschalt = frei); Stück ziehen verschiebt es seitlich (anliegende Stücke strecken sich, feste Anschlüsse bekommen einen Versatz); Doppelklick auf einen Knick legt ihn um, auf ein Stück fügt einen Knick ein. Enden an Geräteanschlüssen werden nie abgerissen. Ein Zug ist ein Rückgängig-Schritt; Klick ohne Ziehen ändert nichts. Eine Auswahl aus Geräten und Leitungen wird weiter als Ganzes verschoben.
- Schnittstelle: `InputOut.handles` (Punkt, Art), `DragOut.wire`, Eingabeart `double`. Oberfläche: Griffe als Kreise (Enden, Knicke) und Rechtecke (Stückmitten), Vorschau wie beim Verschieben.
- Tests: 34 grün (Wählen, Griffe, Mitte ziehen, Rückgängig auf Byte-Gleichheit, Klick ohne Ziehen, Knick einfügen). Live: Klick wählt, Vorschau mit Plan, Übernahme, Rückgängig verfügbar. Das Aussehen der Griffe habe ich im Bild nicht bestätigt (Ausschnitt lag daneben).
- Grenzen: Alt+Klick auf ein einzelnes Stück fehlt; Sperren durch den Nutzer fehlen im Kern; Mauszeiger ändert sich über Griffen noch nicht; Fang an Anschlüssen beim Ziehen nutzt den Fang des Kerns (Anschluss, Leitungsende, Raster).
- Offen im T2-Rest: Formen, Reihe, Autoconnect, Länge tippen, Fang-Spur, Text ändern.

### Stand T2-Rest, fünfter Teil (2026-11-25): Formen

- Neu `crates/mscore/src/shapes.rs` (Logik aus `msedit::sheet::ops::shape_tool`): `Tool::Shape` mit Rechteck, Rundeck, Oval, Bogen (Viertelkreis), Pfeillinie (zwei Klicks, Pfeil ohne Umschalt waagrecht/senkrecht) und Vieleck, Kurve (Punkte klicken; Doppelklick, Enter oder Rechtsklick beendet; Klick auf den Startpunkt schliesst das Vieleck; Kurve wird als dichte Punktfolge gespeichert). Vorschau als Linienstücke, je Form ein Rückgängig-Schritt, die neue Form ist gewählt.
- Befehle `tool.shapes` (= Rechteck, FORMEN/R), `tool.rect/rrect/oval/arc/poly/curve/arrow` (RECHTECK, RUNDECK, OVAL, BOGEN, VIELECK, KURVE, PFEIL); Eingabeart `finish`.
- Tests: 35 grün (alle Formarten mit Vorschau und Rückgängig, Vieleck mit einem Punkt). Live: Oval und Kurve gesetzt und im Bild sichtbar.
- Grenzen: kein Auswahlmenü für die Formart im Menüband (das Dropdown-Menü am Pfeil gibt es in der Oberfläche noch nicht): „Formen“ startet das Rechteck, die übrigen über die Befehlszeile; im Menüband Elektro steht „Formen“ nicht (Prinzip-Band schon). Form ändern/Griffe an Formen fehlen; Linienstärke und Füllung folgen dem Standardstil.
- Offen im T2-Rest: Reihe, Autoconnect, Länge tippen, Fang-Spur, Text ändern.

### Stand Aufklappmenü im Menüband (2026-11-25)

- `ribbonLayout.ts`: `MENUS` ordnet einem Befehl seine Varianten zu; `Ribbon.tsx`: geteilter Knopf (Symbol = Befehl, Beschriftung mit Pfeil = Menü), auch für Knöpfe im Stapel. Das Menü ist fest positioniert (das Menüband schneidet ab), schliesst bei Klick daneben und Esc, zeigt Kurzbefehle, die aktive Variante fett und gesperrte Einträge grau.
- Menüs: Leitung (Linienmodi 90°/Auto/45°/Frei, Mehrfachleitung), Formen (alle sieben Formen; Knopf neu im Band Elektro), Drehen (90° rechts/links, 180°, Spiegeln waagrecht/senkrecht, Nach vorne/hinten), PDF (alle Blätter, Blatt, DXF). Pfeile ohne Inhalt (Netz, Paket, Nummerieren, KI-Sitzung) sind entfernt, bis ihre Varianten kommen.
- Live geprüft: Formen- und Leitung-Menü öffnen mit den richtigen Einträgen, Auswahl startet das Werkzeug und schliesst das Menü. Pfeiltasten im Menü und Fokusführung fehlen.

### Stand T2-Rest, sechster Teil (2026-11-25): Reihe

- Neu `crates/mscore/src/array.rs` (Logik aus `msedit::sheet::array`, Plan in `msproject::array`), `Tool::Array`, Befehl `mod.array` (REIHE, Strg+Umschalt+D): Auswahl wählen, Zeiger wegziehen zeigt die Kopien (Schritt und Anzahl aus der Entfernung), eine getippte Zahl (bis zwei Ziffern) legt die Anzahl fest, Umschalt macht den Abstand frei, Klick oder Enter fügt ein, Esc bricht ab. Geräte bekommen neue Kennzeichen, Klemmen die nächsten Nummern. Ein Rückgängig-Schritt für die ganze Reihe.
- Schnittstelle: `InputOut.array` (Schritt, Anzahl), Eingabeart `digit`; Oberfläche zeichnet die Kopien in der KI-Farbe, Ziffern und Enter gehen bei aktiver Reihe an das Werkzeug. Tastenname `Ctrl+Shift+<Buchstabe>` unterscheidet sich jetzt von `Ctrl+<Buchstabe>` (vorher kollidierte Strg+Umschalt+D mit Kopieren).
- Tests: 36 grün (Reihe ohne Auswahl, Vorschau, getippte Anzahl, Rückgängig, Abbruch). Live: Leitung gewählt, REIHE, Vorschau 12 Kopien im Abstand 10, Ziffer 3 per Tastatur, Klick, „Reihe: 3 Kopie(n) eingefügt“.
- Grenzen: Aussehen der Kopien-Vorschau im Bild nicht geprüft; „Strg = Abstand frei“ aus msedit ist jetzt Umschalt; Zeichnungsstand mit Sperren fehlt weiter.
- Offen im T2-Rest: Autoconnect, Länge tippen, Fang-Spur, Text ändern.

### Stand T2-Rest, siebter Teil (2026-11-25): Text ändern

- Kern: Doppelklick auf einen freien Text im Auswahl-Werkzeug (`Tool::Select`, Eingabeart `double`) wählt ihn und meldet `InputOut.edit_text` (Objekt, Text); Befehl `text.set` (Argument: erste Zeile Objektnummer, danach der neue Text) ändert ihn als ein Rückgängig-Schritt. Leerer oder unveränderter Text wird abgelehnt; gesperrte Texte und andere Objekte (Kennzeichen, Formularfelder) lassen sich so nicht ändern. Trifft der Doppelklick keinen Text, gilt weiter der Leitungs-Doppelklick (Knick umlegen oder einfügen).
- Oberfläche: Dialog „Text ändern“ (mehrzeilig, Text vorgewählt, Fehler des Kerns stehen im Dialog). `execKernel` liefert jetzt das Ergebnis zurück.
- Tests: 37 grün; live: Text gesetzt, Doppelklick öffnet den Dialog mit dem alten Text, Änderung übernommen („Text geändert.“).
- Grenzen: Schriftgrösse und Stil lassen sich nicht ändern; Kennzeichen von Geräten ändert weiter `dev.tag`; Doppelklick auf Text in Symbolen oder Formularen ändert nichts.
- Offen im T2-Rest: Autoconnect, Länge tippen, Fang-Spur.

### Stand T2-Rest, achter Teil (2026-11-25): Länge tippen

- Kern (`tools.rs`, Leitungs-Werkzeug): Nach dem Startpunkt zeigt ein Hinweis neben dem Zeiger Länge und Winkel des letzten Stücks (`InputOut.hint`). Ziffern, Komma oder Punkt und Rückschritt (Eingabeart `digit`, Wert 0–9, 10 = Komma, 11 = Rückschritt; höchstens acht Zeichen) tippen die Länge; Enter (`finish`) zeichnet die Leitung vom letzten Punkt in Richtung des Zeigers, im Linienmodus gerundet (90°, 45° oder frei), und setzt von dort fort. Enter ohne Zahl beendet die Leitung (wie AutoCAD). Ein Rückgängig-Schritt je Leitung; Länge null wird abgelehnt.
- Oberfläche: Hinweis als Kasten neben dem Fangpunkt; im Leitungs-Werkzeug gehen Ziffern und Enter an das Werkzeug (nicht an die Befehlszeile).
- Tests: 38 grün (Hinweis, Tippen mit Komma und Rückschritt, richtige Länge und Richtung, Rückgängig). Live mit Tastaturereignissen: „80 pt · 0°“, getippt 60, Enter zeichnet „Leitung 60 pt“, zweites Enter beendet.
- Grenzen: Der Hinweis erscheint nur beim Zeichnen von Leitungen, nicht bei Formen oder Griffen; Winkel eintippen (Tab-Folge wie bei AutoCAD) gibt es nicht; Esc bricht die ganze Leitung ab (nicht nur die Zahl); Aussehen des Hinweiskastens nicht im Bild geprüft.
- Offen im T2-Rest: Fang-Spur, Autoconnect.

### T2-Rest, neunter Teil: Fang-Spur (2026-11-25)
- Kern: `Workspace::snap_track` (tools.rs) legt über den Fang eine waagrechte/senkrechte Spur von Anschlüssen, Leitungsenden und dem Startpunkt der laufenden Leitung/Form. Rastet der Zeiger schon an einem Fangpunkt ein, gibt es keine Spur. Beide Spuren zugleich ergeben den Schnittpunkt.
- Wirkt in Leitung und Formen; `InputOut::tracks` liefert die Hilfslinien, die Oberfläche zeichnet sie gestrichelt in KI-Farbe, über den Zeiger hinaus verlängert.
- F11 / `view.track` / Befehl SPUR schaltet um (`Flags::track`; Kern-Test `snap_track_pulls_pointer_onto_axis_of_start_point`, 39+4 Tests grün).
- Grenzen: nicht bei Text, Klemme, Reihe, Platzieren; nur 0°/90°; live im Bild noch nicht geprüft.

### T2-Rest, zehnter Teil: Autoconnect (2026-11-25)
- Kern: `mscore::autoconnect` (Plan `msproject::autoconnect::propose_links`). Nach Verschieben der Auswahl oder Setzen eines Symbols sucht `propose_autoconnect` gerade Leitungen von den freien Anschlüssen der Auswahl zu freien Anschlüssen und offenen Leitungsenden in gerader Flucht (höchstens 400 pt, nichts dazwischen). Die Vorschläge stehen in `ToolState::auto` und verfallen mit der nächsten Änderung (Stand `gen`).
- `InputOut::auto_links` kommt mit jeder Eingabe, solange sie gelten. Oberfläche: gestrichelt in KI-Farbe mit Punkt am Ziel. Enter (Befehl `auto.accept`, AUTOVERBINDEN) zieht alle als ein Rückgängig-Schritt, mit automatischen Verbindungspunkten; Esc verwirft; bei offenem KI-Vorschlag gesperrt.
- Test `autoconnect_proposes_links_for_a_placed_device_and_enter_draws_them_in_one_step` (40+4 grün).
- Grenzen: nicht im Bild geprüft; keine Einstellung zum Abschalten (altes `pin_snap_off`); nur nach Verschieben und Setzen, nicht nach Einfügen oder Drehen. Damit ist T2-Rest bis auf Locks abgeschlossen.
- Prüfstand (2026-11-25): Fang-Spur und Autoconnect live im Bild geprüft (gestrichelte Spur mit Hinweiskasten; grün gestrichelter Vorschlag, Enter zieht die Leitung). Dabei gefundener Fehler behoben: ein Blatt, das nach einem Befehl neu geladen wurde, zeigte das Zwischenspeicher-Bild mit den alten Daten (`load(force)` verwirft jetzt den Eintrag). Release-Bau für den Prüfstand braucht `--features tauri/custom-protocol`, sonst lädt die App die Entwicklungsadresse.

### T2-Rest, elfter Teil: Sperren (2026-11-25)
- Kern: `mscore::protect` auf `msproject::locks` (Datei `<Name>.schemagpt/sperren.json`, Schema bleibt unverändert). `Workspace::locked_set(page)` (Zwischenspeicher je Stand), `selectable` schliesst Gesperrtes aus: Anklicken, Aufziehrahmen, „Alles wählen“, Leitungsgriffe und Text ändern übergehen es. „Leitungen ordnen“ und „Geräte ordnen“ lassen Gesperrtes stehen.
- Befehle: `mod.protect` (Strg+Umschalt+L: mit Auswahl sperren, ohne Auswahl das zuletzt angeklickte gesperrte Objekt freigeben), `mod.lock`, `mod.unlock`, `mod.unlock.page` (SPERREN, ENTSPERREN, ALLEENTSPERREN); im Menüband in „Ordnen“. Klick auf Gesperrtes meldet „Gesperrt · Entsperren: Strg+Umschalt+L“. Sperren gehören nicht zum Rückgängig-Verlauf (wie im alten Programm); EWF eigene `_lck`-Teile werden beim Entsperren frei.
- Test `locked_objects_cannot_be_selected_or_moved_and_are_remembered_in_the_file` (42+4 grün), live im Prüfstand: sperren, Klick wählt nicht, entsperren, wieder wählbar.
- Kennzeichnung im Bild: Tauri-Befehl `locked_frames` (Rahmen je gesperrtem Gerät, nur das Symbol, und je Einzelobjekt) wird mit jedem Laden eines Blatts geholt; die Oberfläche zeichnet einen gestrichelten Rahmen in Textgrau mit kleinem Schloss an der oberen rechten Ecke. Live geprüft.
- Grenzen: der Rahmen eines Geräts umfasst das ganze Symbol samt Kontaktspiegel, kann also gross sein; die KI-Werkzeuge kennen die Nutzer-Sperren nicht (nur die Formularteile); Leitungen, die einem verschobenen Gerät folgen, werden nicht auf Sperren geprüft; Sperren werden beim Umnummerieren von Blättern noch nicht mitgeführt (`renumber`).

### T2-Rest, zwölfter Teil: Speichern unter und Ungespeichertes (2026-11-25)
- `Session::save_as` (msformat) kopiert den Projektordner, wie er auf der Platte steht, nach `<Ziel>.ewf`, schaltet den Container um (alte `.backup-…`-Ordner werden in der Kopie entfernt) und schreibt die noch ungespeicherten Blätter dorthin; das Original bleibt unverändert. `Workspace::save_as` nimmt Anlagenmodell (`.schemagpt.json`) und Sperren (`.schemagpt/`) mit und lädt sie neu. Befehl `file.saveas` (Argument = Zielpfad; vorhandenes Ziel wird nicht überschrieben), Oberfläche: Strg+Umschalt+S, Dateidialog „Speichern unter“.
- Öffnen und „Neues Projekt“ bei Ungespeichertem: Dialog „Speichern und weiter / Verwerfen / Abbrechen“ (Tauri-Befehle `open_project` und `new_project` haben dafür den Wert `discard`).
- Kern-Test `save_as_writes_a_copy_with_the_unsaved_changes_and_leaves_the_original_alone` (43+4 grün).
- Grenzen: Der native Dateidialog ist im Prüfstand nicht auslösbar (Kernweg getestet); Einzeldateien (`.ewd`) werden unterstützt, aber nicht mit Anlagenmodell.

### T4-Teil: Klemmen/Kabel, Einfügen, Review-Fixes (2026-11-25)
- Zwei Subagenten portierten UI-frei in neue Kernmodule: `mscore::terms` (Leiste/Kabel nummerieren, Leiternummern, Klemmenplan, Abbruchstellen, Projekt nummerieren, Aktualisieren, Verbindungen prüfen, Kabelübersicht) und `mscore::insert` (Netz, Paket, Makro, Datum, Tauschen). Argumente sind Text (`schlüssel=wert;…`), jede Änderung ein Rückgängig-Schritt. Eigene Tests `tests/terms.rs` (7), `tests/insert.rs` (9).
- Neues `Tool::Kit` (Paket unter die Schienen setzen: Vorschau, Klick setzt, Esc beendet), Auswahldialog `choose` in der Oberfläche (Tauri-Befehl `choices` für Pakete, Netze, Makros, Tauschkandidaten mit Suche). Das gezeigte Blatt meldet die Oberfläche vor jedem Befehl (`set_page`), damit Befehle ohne Auswahl aufs richtige Blatt wirken. Live geprüft: Verbindungen prüfen, Aktualisieren, Paket „Abgang 1~“ gesetzt.
- Review durch einen Subagenten (15 Punkte); behoben: Sperren überleben Ordnen/Verschieben (Sicherheitsnetz `locks_intact` mit Rollback), Sperren wandern mit verschobenen Blättern und fallen bei entfernten weg, `save_as` (Ziel im Schema selbst abgelehnt, Aufräumen und Zurückschalten bei Fehler, Zusatzordner `.schemagpt/` kopiert, Altlasten am Ziel entfernt), `locked_click` wird bei Klick ins Leere gelöscht, Autoconnect-Accept ohne Leitung nimmt den Schritt zurück, `-0.0`-Sperrschlüssel, `total_cmp` statt `unwrap`, Laden von Blättern mit Zähler und `finally` (kein Hängen, keine Überholer), Vorschläge verfallen nach jedem Befehl, Dateidialog-/Sperrbefehle werden nicht mit Enter wiederholt, `bindKernel` überschrieb `run` bei `own`-Befehlen (Speichern unter wäre umgangen worden).
- Offen aus dem Review: Mitziehen gesperrter Leitungen wird nur erkannt und zurückgenommen, nicht verhindert; Autoconnect-Vorschlag O(S²) bei sehr grossen Blättern; Sperrschlüssel bleiben lageabhängig.

### Welle 2 (2026-11-26): Projekt, Listen, E/A, Prinzip, Verschieben, Review
- Neue Kernmodule (Subagenten): `projdata` (Projektdaten, Firmenprofil, Übersetzen, Einstellungen), `lists` (Revisionen, Listen), `io` (E/A-Module, Kanal, E/A-Blätter, CSV), `principle` (Aggregat, Rohr mit `Tool::Pipe`, Datenpunkt, Katalog, Abgleich); `moving` (Befehl Verschieben: Basis-/Zielpunkt, nutzt die Maus-Ziehen-Logik). Oberfläche: eigene Fenster unter `desktop/src/shell/panels/` (`PANELS`-Tabelle, `openPanel`), Auswahl- und Formulardialoge (`choose`, `form`) für Paket/Netz/Makro/Tauschen und Nummerierungen, Raster (F7) als Punktraster.
- Review (Subagent, 15 Punkte). Behoben: Panic im Kern-Thread legt nicht mehr die App lahm (`catch_unwind`), Datum mit Mehrbyte-Zeichen, Tabellenblätter überschreiben nur noch Blätter mit passendem Titel (Schutz vor veralteten Blattnummern im Sidecar), `open_project`/`new_project` ersetzen den Arbeitsbereich erst nach erfolgreichem Öffnen, Wiederholen-Liste überlebt wirkungslose Befehle (`checkpoint` stellt sie bei `drop_checkpoint`/`rollback` zurück), Fehlerpfad Feldabgang nahm fremden Rückgängig-Schritt weg, Netz/Paket/Makro melden alle Blätter (Verweise auf Nachbarblättern), seitenweite Befehle wirken auf das gezeigte Blatt, Tastenhandler ruht bei offenen Dialogen, gleiche Befehle laufen nicht doppelt (`execKernel` teilt das laufende Ergebnis), Dateiname nach „Speichern unter“ (Windows-Pfad), `;` in Formularwerten.
- Offen aus dem Review (mittel/niedrig): Revisionen sind nicht atomar (Freigabe schreibt Dateien vor dem Schnappschuss; Rückgängig stellt `revisions.json` nicht her); `kp.table_pages`/Blattnummern im Anlagenmodell werden bei Rückgängig und Blattverschiebung nicht mitgeführt (nur gegen Überschreiben abgesichert); Teilerfolge werden als Fehler gemeldet (`list_write_table`, `project_settings_set`); `NaN`/`inf` in Zahlenargumenten; `BLOCKED` als Positivliste führen; `apply_kit_at` prüft keine Doppelsetzung; Rohr lädt die Medientabelle bei jeder Bewegung; vor einer KI-Anbindung von `proj.company`/`proj.translate` ist eine Pfad-Allowlist nötig.
- Tests: 48 im Kern-Test `workspace` plus eigene Dateien je Modul (insert 9, terms 7, io 6, principle 11, projdata 16, lists 11).

### Paket A (2026-11-26): Bearbeiten und Navigation
- Kern: `mscore::clipboard` (`edit.copy`, `edit.cut`, `edit.paste` mit Argument `seite=;x=;y=`, `edit.paste.orig`; neue Geräte bekommen frische Kennzeichen und weitergezählte Klemmen wie beim Makro), `mscore::search` (`Workspace::search`, `edit.find`, `edit.replace`, `rename_target` für F2; Argumente zeilenweise `schlüssel=wert`), `mscore::xlink` (Verweise folgen, Verlauf, Sprungbitte `Goto`; `xlink.follow`, `xlink.goto`, `nav.back`, `nav.forward`), `edit.nudge` in `moving.rs` (Pfeiltasten, gehaltene Taste = ein Rückgängig-Schritt). Eingabeart `follow` (Strg+Klick), Doppelklick folgt Verweisen; `InputOut::goto`.
- Tauri: `cmds_edit.rs` (`search_find`, `rename_target`, `edit_goto`, `clip_info`, `open_url`). Oberfläche: `ipc_edit.ts`, `commands/edit.ts`, `shell/panels/SearchPanels.tsx` (schwebendes Fenster Suchen/Ersetzen, Wahl bei mehreren Zielen), `SheetController.focusOn` mit Aufleuchten des Ziels.
- Tasten: Strg+C/X/V, Strg+Umschalt+V, Strg+F, F2, J, Alt+←/→, Pos1/Ende, Pfeiltasten (Umschalt = 5 Schritte), Strg+Umschalt+P.
- Tests: `tests/clipboard.rs` (7), `search.rs` (7), `xlink.rs` (6).

### Paket B: Anlage, Blatt, Inspektor (2026-11-26)
- Neue Kernmodule: `mscore::structure` (Neue Anlage nach Gewerk, Anlage/Ort für Blattbereiche, Ebenen == ++ im Anlagenmodell, Blatt-Eigenschaften, Blattart Automatisch/Elektro/Prinzip, Blatt als Vorlage sichern, zuletzt geöffnete Projekte in `%APPDATA%\SchemaGPT\zuletzt.json`), `mscore::inspector` (Abschnitte der Auswahl und Befehle `sel.set`, `obj.text`, `obj.style`, `obj.pos`, `obj.size`), `mscore::devtree` (Gerätebaum nach Art und Kennzeichen, Objektliste des Blatts, Symbol finden). Jede Schema-Änderung ist ein Rückgängig-Schritt; Ebenen, Blattart und Anlagenbezeichnung liegen im Anlagenmodell (wie Sperren nicht im Verlauf). Befehle: `proj.plant.new`, `proj.plant.change`, `proj.levels`, `sheet.props`, `sheet.kind`, `sheet.template`.
- Die Blattart des Nutzers gilt jetzt gleich nach dem Öffnen (`load_kproject` ruft `sheetkind::apply`) und wandert beim Verschieben mit dem Blatt, beim Entfernen fällt sie weg.
- Oberfläche: Fenster in `panels/StructurePanels.tsx` (Neue Anlage, Anlage/Ort ändern, Ebenen, Blatt-Eigenschaften, Zuletzt geöffnet), Inspektor `shell/Inspector.tsx` (rechte Spalte, ersetzt das Feld „Kennzeichen“), Reiter „Geräte“ `shell/DeviceTree.tsx` mit den Ansichten Kennzeichen, AKS und Objekte, Rechtsklick-Menü der Blattliste (Eigenschaften, Blattart, Verschieben, Vorlage, Entfernen), Liste der zuletzt geöffneten Projekte im Startbereich und im Datei-Reiter.
- Tests: `tests/structure.rs` (9), `tests/inspector.rs` (7), `tests/devtree.rs` (5).
- Grenzen: Leitungsenden und Winkel im Inspektor nur zum Lesen; Artikelwahl aus dem Katalog gehört zu den Artikel-Fenstern; Ebenen ändern ist kein Rückgängig-Schritt.

### Paket D (2026-11-26): Prüfen und Simulation
- Kern (neue Module `checks`, `standard`, `sim`, `revview`; Tests `tests/checks.rs` 10, `standard.rs` 1, `sim.rs` 6): Kennbuchstaben prüfen und auf ein Profil umstellen (`check.designations`, `proj.designations.apply`, ein Rückgängig-Schritt, merkt das Profil im Projekt); Firmenstandard prüfen, einzeln oder alle korrigieren, Regeln bearbeiten, Werte aus dem Schema übernehmen (`check.standard`, Firmenordner `Standard/standard.json`, die geprüfte Version steht in `<Name>.schemagpt/standard.json`); Kanaltexte prüfen und korrigieren (`check.texts`), Rohrnetz der Prinzipblätter prüfen (`check.pipes`, Medien und Anschlusstabelle aus dem Firmenordner). Korrigiert wird nach Nummer der Prüfung: stimmt `gen` nicht mehr, bleibt alles stehen.
- „Schema einschalten“ (`sim.toggle`, `sim.reset`; Kern `Workspace::sim_*`): Färbung als Liste je Blatt (Leitungsobjekte je Potential mit Farbe und Speisung, dazu Geräte unter Spannung/betätigt/ausgelöst/erzwungen), Klick bedient Taster, Wahlschalter, Schutzgeräte (Alt erzwingt einen Kontakt), Klick auf eine Leitung wählt das Potential und hebt es auf allen Blättern hervor, Zeitrelais, Geräteliste je Blatt oder Bereich. Der Schaltzustand liegt im Kern, nicht im Schema und nicht im Rückgängig-Verlauf.
- Revisionen auf dem Blatt: Farbmarken (Wolken) der offenen Revision (frisch gegen den letzten freigegebenen Stand gerechnet) oder einer freigegebenen, Seite-an-Seite-Vergleich mit einem früheren Index (alter Stand einmal entpackt), Rückfrage beim Öffnen eines freigegebenen Schemas (`rev_open_ask`), Revisions-PDF (`out.revpdf`: Änderungsliste und geänderte Blätter mit Wolken) und SVG je Blatt (`out.svg`).
- Tauri: `cmds_check.rs`; Oberfläche: `ipc_check.ts`, `commands/check.ts`, `sheet/checkState.ts`, `shell/panels/CheckPanels.tsx` (Kennbuchstaben, Firmenstandard-Regeln, Schema einschalten/Bereich prüfen als schwebendes Fenster, Revisionen im Blatt, Revisionsvergleich, Rückfrage), `shell/panels/CheckTabs.tsx` (untere Reiter Standard, Texte, Rohrnetz). Die Overlay-Färbung im Blatt (`sheet/controller.ts`: `setSim`, `setRevMarks`, `setAreaBox`) zeichnet in `drawOverlay`. Menüband: Gruppe „Prüfen“ im Reiter Blatt (Schema einschalten mit Menü, Standard prüfen, Kennbuchstaben), Menüs an „Verbindungen prüfen“ (Texte, Rohrnetz, Firmenstandard) und „Revisionen“ (Marken, im Blatt, Vergleich), SVG und Revisions-PDF im PDF-Menü.
- Grenzen: nicht im Bild geprüft (nur Kerntests, tsc, Bau). Texte nachführen läuft nur auf Knopfdruck (keine Grundlinie/Auto-Nachführen wie im alten Programm); Vorlagen-Beschriftungen (`label_report`, Prinzip-Etiketten) fehlen; Kasten-Bibliothek anlegen fehlt; das Beispielprojekt hat keine E/A-Boxen, die Korrektur der Kanaltexte ist nur mit leerem Ergebnis getestet. „Bereich prüfen“ zeigt keinen eigenen Ausschnitt, sondern Geräte und Ablauf im Fenster und den Rahmen im Blatt. Tastenkürzel (E, B) fehlen, weil `App.tsx` nicht angefasst wurde; das Hervorheben des gewählten Potentials ist Streifen plus Abdunkeln der übrigen Leitungen.

### Welle 3 (2026-11-26): Pakete A–F, Review, Gesamtprüfung
- Pakete (Subagenten, je eigene Module und Tauri-Dateien): A Bearbeiten/Navigation (Zwischenablage, Suchen/Ersetzen, Verweise folgen, Pfeiltasten, F2), B Anlage/Blatt/Inspektor/Gerätebaum/Blattlisten-Kontextmenü, C Schaltschrank/Artikel/Bauteilliste/Auswertungen/Makros, D Prüfen und Simulation (Kennbuchstaben, Firmenstandard, Kanaltexte, Rohrnetz, Schema einschalten, Revisionen im Blatt und Vergleich, Revisions-PDF, SVG), E Einstellungen/Kontextmenüs/Typical/Umbenennen/Ordnerbaum, F KI-Chat (Anhänge, Internet, Modellwahl, Sprache), dazu Agentenverwaltung mit Zeiger, Katalog- und Symbol-Editor.
- Review (Subagent, 18 Punkte) und zwei Fix-Agenten: Kern-Aufträge liefern bei Panik einen Fehler statt zu hängen (`CoreHandle::call` → `Result`, `run_guarded`/`recover_after_panic`), Sperren/Blattarten/Anlagenbezeichnungen/Profil sind im Rückgängig-Verlauf, Artikelliste wird bei Lesefehler nicht überschrieben (`.bak` täglich, Zwischendatei), Windows-Gerätenamen in Makronamen abgewiesen, Kurzschluss-Erkennung in der Simulation (`SimView.shorts`, rot im Blatt), Pfeiltasten-Zusammenfassen mit 800-ms-Fenster, Verweisverlauf robust, `save_as` setzt Pfad zuerst um, Schema-Wechsel erhält Zwischenablage und KI-Stand und wird bei laufender KI abgelehnt, CSV-Formelschutz für Excel, Prüfer-Duplikat, Excel-Leser mit Grenzen, Datei-I/O-Befehle asynchron; Oberfläche: Inspektor-Befehle tragen die Auswahl-Signatur, Tastenführung nur bei Fokus auf Seite/Blatt, Strg+J für Verweise, Wiederholen schliesst Bearbeitungsbefehle aus, Simulationsantworten mit Zähler, Chat behält den Text bei Fehlern.
- Gesamtlauf: `cargo test --workspace --no-fail-fast` 725 Tests grün; Prüfstand (App im Fenster, CDP): alle 40+ Fenster öffnen fehlerfrei; Wiederholung der Läufe Fang-Spur, Autoconnect, Sperren, Paket-Werkzeug, Kopieren/Einfügen/Pfeiltaste/Rückgängig, F1, Strg+Komma, Kontextmenü.
- Offen: Mikrofon/Sprachausgabe, Drag&Drop von Dateien in den Chat und Ziehen im Schaltschrank mit der Maus nur gebaut, nicht bedient; Typical ohne Geisterbild; Ordnerbaum als Fenster statt in der Blattliste; Installer (MSI), `msedit` löschen.

### Abschluss T8 (2026-11-26): Installer, `msedit` archiviert
- **Installer:** `npx tauri build --bundles msi` (Bündelung in `tauri.conf.json` jetzt `active: true`) erzeugt `kloxy-rs/target/release/bundle/msi/kloxy.ai_0.1.0_x64_en-US.msi` (9 MB). Nicht installiert oder auf einem zweiten Rechner geprüft; das Zeichen der App (Signatur) fehlt, Windows zeigt daher eine SmartScreen-Warnung.
- **`msedit` entfernt:** der Ordner liegt unverändert als Sicherung in `archiv/msedit-2026-11-26/` (dazu `archiv/Cargo.toml.vor-msedit-entfernung`, `Cargo.lock.vor-msedit-entfernung`), im Arbeitsbereich ist er nicht mehr Mitglied. Kein Crate hing davon ab. `cargo test --workspace`: 671 Tests grün (vorher 725 inkl. der 54 Tests des alten Programms). Der Ordner `vendor/` (egui) wird nicht mehr gebraucht und bleibt zum Wiederherstellen liegen.
- **Paritätsliste (Anhang A):** nach dem Audit vom 2026-11-26 und den Paketen A–F sind alle dort genannten Funktionen im Kern und in der Oberfläche vorhanden, bis auf die Punkte, die unter „Offen“ in Welle 3 stehen (Mikrofon/Sprachausgabe nicht bedient, Typical ohne Geisterbild, Ordnerbaum nur als Fenster, Symbol-Editor ohne Zeichenfläche, Bauteilliste der Aggregat-Katalogpreise, Sprachmodus Dauer-Aufnahme).

## Live-Prüfung der bisher ungeprüften Teile (2026-11-26)

Im Prüfstand mit echten Zeiger-/Tastenereignissen durchgespielt (Release-Build, 13"-Fenstergrösse):
- **Schaltschrank-Ziehen** (Blatt 18): Gerät K1 auf andere Schiene ziehen → Reihenfolge ändert sich, Zielmarke sichtbar, Rückgängig stellt her, Esc bricht ab. OK.
- **Inspektor / Gerätebaum** bei 13": lesbar, Inspektor scrollt, Chat bleibt sichtbar. Fehler behoben: Kopfzeile „Blatt 11“ brach bei langem Titel um (`Inspector.tsx`, nowrap).
- **Agenten-Zeiger**: Zeiger mit Namensfeld, gestrichelter Rahmen, Spur entlang der Leitung. OK.
- **Revisionsmarken**: Revision starten/neu, Text verschieben → grüne Wolke neu, rot gestrichelte Wolke alte Stelle. OK.
- **Rasterformen** (Kreuze/Linien), **Bild-ab**, **Anhang aus Bytes** (Umlaut-Name) OK.
- **Maus-Seitentasten**: Verlauf gilt nur für Verweis-Sprünge (Meldung „Kein vorheriger Verweis.“) – wie entworfen.
- **Nicht prüfbar ohne Anbieter/Schlüssel/Mensch**: Mikrofon-Aufnahme und Sprachausgabe (ohne Spracherkennungs-Anbieter meldet das Programm einen klaren Satz), echtes Datei-Drag&Drop ins Fenster.
- Kleinigkeit: erster Hover über ein Gerät im Schaltschrank zeigt den Greifer erst bei der nächsten Mausbewegung (Geometrie lädt nach).

## Restpunkte-Runde (2026-11-26, nach Live-Prüfung)

Vier Subagenten (getrennte Dateibereiche) + Verdrahtung, 691 Tests grün, Release gebaut, live geprüft:
- **Kern-Härtung:** `mscore::num` (endliche Zahlen; nan/inf in Befehlen und Zeigerereignissen abgelehnt, auch `fmt_num`), Paket doppelt setzen verhindert, Rohr-Medientabelle gecacht, `table_pages`/`princ_labels`/`dp_marks` im Rückgängig, Revisionsfreigabe atomar (`.vor~/.neu~/.alt~`, Rollback).
- **Daten-Sicherheit:** CSV-Formelschutz zentral (`msformat::pricelist::csv_field`, Round-Trip), Pfad-Allowlist `projdata::path_allowed/path_guard` + `AiOrigin` (**noch ohne Wirkung**: die KI-Werkzeuge rufen heute keine Datei-Befehle auf; sobald ein KI-Pfad `exec_arg` nutzt, `AiOrigin::enter()` setzen; `file.saveas`, `out.*`, `sym.edit`, `insert.macro`, Chat-Anhangpfade noch ohne `path_guard`), `pins_always` (Anschlusspunkte immer: frei orange, belegt grün; `pin_overlay`), `dev.type/article/aux` prüfen die Auswahl.
- **Oberfläche:** Ordnerbaum in der Blattliste (Ordner | Blattart), Hover-Greifer im Schaltschrank, Simulations-Geräteliste in Tokenfarben, Sprache „Dauer“-Aufnahme (Klick/Klick, 60 s), Typical-Werkzeug `tool.typical` mit Vorschau am Zeiger (Fenster „Mit Maus setzen“).
- **Symbol-Editor mit Zeichenfläche** (Reiter „Zeichnen“, `SymbolCanvas.tsx`, Kern `symbol_draw`): Linien, Rechtecke, Ovale, Text, Anschlüsse; Bögen/Vielecke nur verschieben/löschen; keine Mehrfachauswahl.
- Live gesehen: Typical-Vorschau, Anschlusspunkte, Symbol-Editor. Nicht live: Ordnerbaum (Testprojekt hat keine Ordner), Dauer-Aufnahme (kein Spracherkennungs-Anbieter).

### Review-Fixes und Restfehler (2026-11-26, später)
700 Tests grün, MSI neu gebaut (9,1 MB, unsigniert), Prüfstand-Smoke fehlerfrei.
- Review-Fixes: Mikrofon-Dauerzustand nach Startfehler, `plant_edit`-Rollback schreibt keinen halben Plan, `still_selected` prüft das Gerät (nicht nur Auswahl-Enthaltensein), Revisionsmarken-Cache mit Stand von revisions.json, nicht lesbare revisions.json ≠ „läuft nicht“, Stift-Steuerung bei Bögen/Vielecken ausgeblendet.
- Revisionsfreigabe: Absturzreste (`snapshots/<id>.vor~` mit `fertig.txt`) sperren die nächste Freigabe, Wiederherstellung per Befehl `revision aktion=wiederherstellen` und Knopf „Stand wiederherstellen“ im Revisionsfenster (`rev_recover`); `list_write_table`/`io_sheets` fehlersicher.
- Symbol-Editor: Haarlinie bleibt 0, Anschlüsse über `src` statt Position, freie Pin-Namen.
- `path_guard` angeschlossen an file.saveas, PDF/DXF-Export, insert.net (eigene Netze), sym.edit-Bibliothek, proj.*, cat.edit, lists, io.* — wirkt nur bei KI-Aufruf (`AiOrigin`), und die KI ruft diese Befehle heute nicht. Chat-Anhänge (Nutzer-Drop) bewusst ungeprüft.
- CSV-Round-Trip für Werte mit führendem Apostroph. Ordnerbaum zeigt beim Projektwechsel nicht kurz den alten Baum.
- Offen: alte `.vor~` ohne `fertig.txt` werden nur aufgeräumt, nicht zurückgespielt; Mac ungeprüft; Dauer-Aufnahme/Ordnerbaum/Mikrofon nicht live gesehen; Hairline lässt sich im Editor nicht bewusst setzen.

### Aufräumen (2026-11-26, Ende)
701 Tests grün, MSI neu gebaut. Listenblätter (`table_pages`), Prinzip-Beschriftungen und Datenpunkt-Marken folgen einem verschobenen/entfernten Blatt (`plant_pages_follow`, ein Rückgängig-Schritt). `kloxy-rs/vendor` (egui-Anpassungen) nach `archiv/vendor-egui-2026-11-26` verschoben, `[patch.crates-io]` entfernt. README.md und ARCHITEKTUR.md auf den Tauri-Stand gebracht (msedit-Abschnitte als historisch markiert).

## Aufräumrunde, Blatt-Themes und Bedien-Gefühl (2026-11-26, Nachmittag)

Sicherungen (kein git): `archiv/vor-aufraeumen-2026-11-26`, `archiv/mscore-vor-gliederung`, `archiv/desktop-src-vor-gefuehl`.

**Aufräumen (reines Refactoring, 702 Tests grün, Clippy 0 Warnungen im ganzen Workspace, Review ohne Verhaltensänderung):**
- Gemeinsame Helfer: `mscore/base/args.rs` (8 Kopien von `parse_args` zusammengelegt), `mscore/out.rs` (`CommandOut`, `out/ok/no`, `all_pages`), CSV nur noch `msformat::pricelist::csv_field`.
- `mscore/src` in Bereichsordner gegliedert: `base/` (args, num, geometry, settings, symbols), `draw/` (Werkzeuge, Leitungen, Einfügen, Zwischenablage, Suchen, Verweise, Sperren), `plant/` (Prinzip, Rohre, Abgleich, SPS-E/A, Struktur, Inspektor, Kontextmenü, Gerätebaum), `docs/` (Listen, Revisionen, Projektdaten, Pfadprüfung, Schaltschrank, Artikel, Auswertungen), `check/` (Prüfungen, Standard, Simulation), `edit/` (Katalog-/Symbol-Editor), `ai/`. Öffentliche Pfade (`mscore::lists`, `mscore::io` …) bleiben per `pub use`.
- Aufgeteilt: lists→lists+revisions+revrelease, principle→+pipecmd+recon, projdata→+pathguard+projtrans, symbol_edit→+symbol_draw, catalog_edit→+catalog_import, tools→+tools_place, msformat `session.rs` 1695→354 Zeilen (+7 Untermodule), msproject `agent_tools.rs` 1203→500, Frontend `controller.ts` 1377→~600 (+overlay, pointer, pageCache …), `SymbolCanvas.tsx` 832→398, Tauri `main.rs` 474→261 (+startup, bench, app_cmds, ai_cmds; eine Zeile je Befehl).
- Alle `unwrap()` im Produktivcode von mscore weg (129× `expect("Invariante")`, 3× echte Fehlerrückgabe). Veraltete msedit-Meldung entfernt, `vendor/` archiviert.
- Bekannte Restpunkte: `commands`/`workspace` bleiben Drehscheibe (gewollter Zyklus); `projdata` gehört eher in die Basis; `base::settings`→`docs::projdata` zeigt nach oben; `ai/agents.rs` 925 Zeilen ohne klare Naht.

**Blatt-Themes:** fünf Vorlagen (Leitwarte, Blaupause, Phosphor, Papier, Graphit) mit eigenen Farben für Raster fein/grob, Hilfslinien/Fang-Spur, Auswahl, Hover, Vorschau, Fangmarke, Revisionsmarken; optionaler dezenter Schein nur im Overlay. Auswahl in Einstellungen (Kacheln) und Menüband Ansicht › Blatt-Vorlage; Persistenz vorerst `localStorage` (später in Kern-Einstellungen). Live gesehen auf Blatt 11 in allen fünf Vorlagen, Raster mit Hauptpunkten, Hilfslinie/Schein.

**Gefühl:** `sheet/motion.ts`, `camera.ts`, `snapKind.ts`, `perf.ts`: animierter Zoom zum Zeiger (~120 ms, gestrecktes Bild, scharf nach Ruhe), Kamerafahrten, Rad-Gleiten, Verschieben mit Auslaufen, horizontales Scrollen (Umschalt+Rad, neu), Hover-/Auswahl-Blenden, gleitende Fangmarke mit Art (Endpunkt/Mitte/Schnitt/Anschluss/Raster) und Δx/Δy beim Zeichnen, einheitliche Shell-Übergänge (90/140/220 ms, `prefers-reduced-motion`), Entwickler-Anzeige Strg+Umschalt+F9. **Messung (Prüfstand, 1280×752 @150 %):** Scrollen 60 fps, 0 Frames > 20 ms; Hover Eingabe→Pixel p50 3,4 / p95 4,2 ms; Ziehen p95 4,5 ms; Zoomanimation 15 Frames ohne Neuraster, Ankerdrift 0 px; Blatt laden p95 15 ms; Leerlauf-CPU 0,6 % eines Kerns (altes egui-Programm 99 %).
- Offene Kern-Wünsche: `InputOut.snap_kind` (Fangart direkt vom Kern), Hover-Umriss je Treffer.

## Zeichnen-Komfort, Etappe 0–1 (2026-11-26): kein Nachlaufen

Plan: `docs/zeichnen-komfort-plan.md`. Sicherung vor dem Umbau: `archiv/vor-zeichnen-komfort-2026-11-26`.

**Messung (Prüfstand: Fenster 1280×752 bei 150 %, 60 Hz, synthetische Zeigerereignisse, 30 Sprünge von 15–75 px; Kern: Release-Test mit 3000 Objekten auf Blatt 12):**

| | vorher | nachher |
|---|---|---|
| Marke am Ziel (Zeiger-Ereignis → gezeigte Marke, p50 / p95) | **117 / 136 ms** (Gleiten, `TAU.snap = 20 ms`) | **15,7 / 20,4 ms** (ein Bild plus Antwort des Kerns) |
| Antwort des Kerns sichtbar (p50 / p95) | 13,2 / 20,0 ms | 15,7 / 20,4 ms (gleiche Grösse; jetzt ist die Marke sofort dort) |
| Zeiger-Ereignis → Overlay mit Antwort (Leistungsanzeige) | – | 16,8 / 20,0 ms |
| Kern je Bewegung, Leitungswerkzeug, 3000 Objekte (`core_us` p50 / p95) | 2984 / 4521 µs | **8 / 10 µs** |
| Kern je Bewegung, Punktwerkzeug | 1292 / 2406 µs | 4 / 4 µs |
| Kern je Bewegung, Auswahl (Hover, nicht Fang) | 616 / 924 µs | 511 / 933 µs (unverändert, kein Fang) |

Die Messung bleibt bei einem Bild (16,7 ms bei 60 Hz) plus etwa 3 ms Umlauf hängen: die Marke steht in dem Bild, in dem die Antwort ankommt. Mehr ist ohne Vorhersage in der Oberfläche (Etappe 5) nicht drin; ob sie nötig ist, zeigt erst das Gefühl an der echten Maus.

**Kern**
- `draw/snap.rs` (neu): `SnapIndex` je Blatt und Änderungszähler (gleicher Schlüssel wie `page_items`, dazu die Zahl der Objekte): Fangkandidaten in Objektreihenfolge, Eimer von 40 Einheiten für die Umkreissuche, nach x und y sortiert für die Spur, Leitungsstücke für „auf Leitung“. `snap_point` und `snap_track` (aus `tools.rs` hierher verschoben) rechnen nur noch über den Index; Ergebnis gleich der früheren Suche, auch bei gleich weit entfernten Kandidaten und beim Vorrang des Startpunkts. `snap_track` fängt nur noch einmal.
- `SnapKind` (`pin`, `end`, `online`, `cross`, `track`, `grid`, `free`) steht in `InputOut::snap_kind` neben `snap`; `snap_point`/`snap_track` setzen die Art in `ToolState::snap_kind` (Zelle), `input()` meldet sie. Raster und freie Punkte auf einer Leitung heissen `online`, auf zwei `cross`.
- `InputEv` bekommt `alt` und `ctrl` (serde-Vorgabe `false`; für Etappe 2). Alle Teststrukturen angepasst.
- Einstellung `sheet.crosshair` (`klein` | `ganz` | `aus`, Vorgabe `klein`), Prüfung in `sanitize`, Befehl `app.settings fadenkreuz=…`.
- Tests (712 grün, Clippy 0 Warnungen): Zufallsvergleich Index gegen die alte Suche (über alle Blätter, 4 Radien, mit und ohne Anschlussfang, > 10 000 Fälle), Spursuche gegen die alte (mit und ohne Startpunkt, > 50 Fälle mit Spur), Arten (`Pin`, `End`, `Grid`, `Free`, `online`, `cross`), Index folgt Änderungen, `snap_kind` in `input`, Einstellung. `tests/snap_perf.rs` (`--ignored`) misst `core_us` auf 3000 Objekten.

**Oberfläche**
- Fangmarke und Fadenkreuz ohne Glättung: `TAU.snap` und das Gleiten sind weg; die Marke steht dort, wo der Kern fängt. Nur die Beschriftung blendet (wie bisher).
- Eigenes Fadenkreuz (`overlay.ts::drawCrosshair`): in allen Werkzeugen ausser Auswahl, am Fangpunkt, klein (je 12 px Arm, 7 px Lücke) oder über die ganze Ansicht; der Windows-Zeiger ist über dem Blatt aus (`cursor: none`). Ohne Fangpunkt (Werkzeug ohne Fang, noch keine Antwort) steht es am rohen Zeiger. Bei mehr als 250 ms ohne Antwort des Kerns, ausserhalb der Blätter, beim Verschieben der Ansicht und bei eingeschaltetem Schema ist der Windows-Zeiger wieder da. Wahl im Raster-Menü der Statusleiste (Zeile „Fadenkreuz“) und in Einstellungen › Zeichnen.
- Abweichung vom Plan: während der Bewegung steht das Fadenkreuz am **zuletzt beantworteten** Fangpunkt (höchstens ein bis zwei Bilder alt), nicht am rohen Zeiger. Am rohen Zeiger würde es im Dauerlauf zwischen rohem und gefangenem Ort springen, weil die Antwort fast immer erst nach dem nächsten Zeigerereignis ankommt.
- Fangart vom Kern: `snapKind.ts` (Raten aus der Zeichnung, die falsche „Mitte“) entfällt; die Marke hat Formen für Anschluss (Kreis), Endpunkt (Quadrat), auf Leitung (Raute), Schnittpunkt (X), Spur (Kreuz), Raster (kleiner Punkt); Beschriftung „Anschluss“, „Endpunkt“, „Auf Leitung“, „Schnittpunkt“, „Spur“.
- `pointerrawupdate` zusätzlich zu `pointermove` (Maus): die Anfrage an den Kern startet mit der Bewegung, nicht erst im nächsten Bild; `pointermove` bleibt für Touch, Stift und Skripte, ein von `pointerrawupdate` schon gemeldeter Ort geht nicht doppelt an den Kern. Am Prüfstand nicht messbar (synthetische Ereignisse), nur an der echten Maus spürbar.
- Zeigerereignisse tragen `alt` und `ctrl`.

**Grenzen**
- Verhalten des Fangs sonst unverändert (Etappe 2 ändert Ordnung, Hysterese, Fang auf Leitung). „Auf Leitung“ und „Schnittpunkt“ sind in Etappe 1 nur Auskunft, der Fang rastet dort noch nicht ein.
- Die Hover-Suche im Auswahl-Werkzeug (`hit` über die Zeichenliste) kostet 0,5–0,9 ms und ist noch nicht indiziert.
- `pointerrawupdate` und das Gefühl des Fadenkreuzes an der echten Maus nicht geprüft (nur Zahlen und Bild im Prüfstand).
- Prüfstand: ein zweiter Lauf direkt nach dem ersten startete das Fenster zeitweise minimiert (`shot.ps1` stellt es jetzt wieder her); `cdp-shot.mjs` fotografiert per DevTools-Protokoll, unabhängig von Vordergrund und echter Maus.

## Zeichnen-Komfort, Etappe 2 (2026-11-26): Fang, der sich richtig anfühlt

Plan: `docs/zeichnen-komfort-plan.md`. Aufbau auf Etappe 0–1 (Fang-Index, `snap_kind`, Fadenkreuz).

**Kern** (`draw/snap.rs`, `draw/tools.rs`, `draw/moving.rs`, `base/settings.rs`; Tests in `draw/snap.rs` und `draw/snap_tests.rs`)
- **Fangordnung:** Anschluss > Leitungsende/Punkt > Schnittpunkt > auf Leitung > Spur > Raster. `snap_full` liefert Punkt, Art und „stark“ (etwas Stärkeres als Raster gefangen: dann keine Spur). Der Index kann dafür `on_line` (nächste Leitung, bei waagrechten/senkrechten Leitungen entlang der Leitung aufs Raster: Abzweig) und `cross_near` (Schnittpunkt zweier Leitungen, höchstens 24 Leitungen paarweise); beide über die Leitungs-Eimer.
- **Fangradius in Pixeln:** Einstellung `sheet.snap_radius_px` (4 bis 30, Vorgabe 10, `sanitize`, Befehl `app.settings fangradius=…`). `InputEv::tol` bleibt fünf Pixel in Blatteinheiten, die Reichweite ist `radius_px * tol / 5` (`snap_reach`; Vorgabe = 2 × tol wie bisher). „Auf Leitung“ fängt mit dem halben Radius, damit parallele Leitungen im Rasterabstand zeichenbar bleiben.
- **Magnet:** `ToolState::snap_hold`. Ein gepackter Anschluss, Leitungsende oder Schnittpunkt hält bis zum 1,5-fachen Radius; ein anderer löst ihn erst ab, wenn er ein Viertel des Radius näher ist (oder ein Anschluss gegen ein Nicht-Anschluss). Verworfen bei Werkzeugwechsel/Abbruch (`cancel`), anderem Blatt, neuem Stand des Blatts, anderem Zoom (`tol`), Alt.
- **Spur nur von erworbenen Punkten:** Quellen sind der Startpunkt der Leitung/Form und `ToolState::acquired` (höchstens 8, der älteste fällt heraus; Reset bei `cancel`, Werkzeugwechsel, Leitungsende). Erworben wird mit dem neuen Ereignis `dwell` (die Oberfläche meldet nach 300 ms Ruhe in `line`/`shape`): der Kern erwirbt Anschluss, Leitungsende oder Schnittpunkt unter dem Zeiger und behandelt das Ereignis danach wie `move`. `InputOut::acquired` zeigt sie. Im Auswahl-Werkzeug wird nichts erworben.
- **Alt = frei:** `InputEv::alt` setzt während der Eingabe `snap_free`: kein Raster, kein Anschluss, keine Leitung, keine Spur, kein Magnet; ebenso beim Anhängen der Mehrfachleitung und beim Ziehen von Leitungsenden. `snap_kind` meldet `free`. Ein Klick mit Alt setzt frei.
- **Ziehen rastet absolut:** `Drag::anchor` (erster Anschluss der Auswahl, sonst linke untere Ecke der Umrisse, `drag_anchor`): der Bezugspunkt landet auf dem Raster (`d = snap(anchor + Zug) − anchor`, auf 1e-6 gerundet), schief liegende Auswahlen kommen beim ersten Ziehen ins Raster. Erst nach mehr als `tol` Bewegung (`Drag::active`) bewegt sich etwas: Zittern beim Klicken ändert nichts. Alt = freier Versatz. Mitgezogene Leitungen laufen wie bisher über `plan_move_attached`. Das Verschieben-Werkzeug (`Move`) ist unverändert (Basis- und Zielpunkt werden gefangen).
- **Einstellung** `sheet.local_grid` (Vorgabe an, Befehl `app.settings rasterfleck=…`).
- Tests (alle grün, Clippy 0 Warnungen): Fangordnung (Ende, Schnittpunkt, auf Leitung waagrecht/senkrecht, Raster; ohne Raster frei entlang der Leitung), Reichweite aus Pixelradius, Magnet (Halten, Wechsel mit Abstand), Haltezone 1,5 × Radius und Reset (Zoom, Stand, Werkzeug, Abbruch), Alt (Fang, Klick), Spuren nur von erworbenen Punkten (vor/nach dem Ruhen, Alt, Abbruch, Begrenzung auf 8, kein Erwerb in Auswahl und ins Leere), Spursuche gegen eine Vergleichsrechnung (zufällig, mit Startpunkt und erworbenen Punkten, „stark gefangen: keine Spur“), absolutes Ziehen (schiefes Gerät landet im Raster, Leitungen am Gerät bleiben verbunden und ohne neue schräge Stücke, Zittern, Alt, Rückgängig), Einstellungen (Vorgabe, Grenzen, Befehl). Der frühere Zufallsvergleich der Spursuche mit „allen Punkten“ ist durch die neue Regel ersetzt.

**Oberfläche**
- `pointer.ts`: Alt folgt den Tasten (Fang schaltet sofort um, auch ohne Mausbewegung; `preventDefault` auf Alt über dem Blatt in Zeichenwerkzeugen, damit kein Menü fokussiert wird; Fokusverlust setzt zurück) und dem Zeigerereignis (`altKey`); `armDwell`/`dwell` nach 300 ms Ruhe in Leitung und Formen.
- Overlay: erworbene Punkte als kleines Kreuz in der Spurfarbe (`drawAcquired`); **Raster-Fleck** (`drawLocalGrid`): bei ausgeschaltetem Raster ein Fleck aus 5 × 5 Rasterpunkten um den Fangpunkt, nach aussen ausblendend (räumlich, kein zeitliches Gleiten; Rasterabstand wie die Anzeige, nie enger als 8 px); die Fangmarke heisst bei Alt „Frei (Alt)“.
- Raster-Menü der Statusleiste und Einstellungen › Zeichnen › Raster: Fangradius (6, 8, 10, 14, 20 px), „Raster-Fleck am Zeiger“.

**Prüfstand** (Fenster 1280×752 bei 150 %, eigenes WebView2-Profil)
- Abzweig: Zeiger 4 px neben einer senkrechten Leitung → Fang `[1320, 504]` Art `online` (Raute, „Auf Leitung“; x der Leitung, y im Raster); mit Alt `[1324,2 | 500,8]` Art `free`; Alt los: wieder `online`.
- Spur: vor dem Ruhen 0 Spuren, 0 erworben; nach 700 ms Ruhe auf einem Leitungsende `erworben = [[1320, 414]]`; danach waagrecht Fang `[1480, 414]` Art `track` mit gestrichelter Spur und kleinem Kreuz am erworbenen Punkt.
- Ziehen: Auswahl „alles“ auf Blatt 11, 111 Anschlüsse, Start 111/111 im Raster → Alt-Zug (13,3 | 7,7) 0/111 im Raster → normaler Zug (Versatz 36,7 | 22,3) **111/111 im Raster** → 2 × Rückgängig 111/111 (Start).
- Zeiger-Latenz (Etappe 0, 30 Sprünge): Marke am Ziel **p50 14,6 / p95 20,8 ms** (Etappe 1: 15,7 / 20,4); Kern je Bewegung mit 3000 Objekten (Release): Leitung 3 / 4 µs, Punkt 1 / 2 µs, Auswahl (Hover) 234 / 360 µs.
- Der Fleck und die Raute sind im Bild gesehen (`s1c.png`, `s3c.png` im Scratchpad).

**Grenzen**
- Der Magnet gilt für Anschluss, Leitungsende, Schnittpunkt; „auf Leitung“ und Raster haben keinen Halt (die Leitungsmitte ist ein Streifen, kein Punkt).
- „Auf Leitung“ fängt auch die Leitung, an der man gerade zieht (Leitung ziehen im Auswahl-Werkzeug nutzt `attach` + `snap_point`): bis zu 5 px Klebrigkeit am eigenen Pfad.
- Ein Rasterpunkt entlang einer schrägen Leitung wird nicht gebildet (die Projektion bleibt frei entlang der Leitung).
- Spuren gelten nur in Leitung und Formen; `dwell` für andere Werkzeuge nicht gesendet.
- Das Gefühl an der echten Maus (Magnet, Alt, Dauer des Ruhens) nicht geprüft, nur Zahlen und Bilder aus dem Prüfstand.
- Offen für Etappe 3: Magnet des Symbols auf Leitungen (`place_plan`), Vorschau des Einbindens.

## Zeichnen-Komfort, Etappe 3 (26.11.2026): Symbol setzen mit Plan, Magnet und Einbinden-Vorschau

Plan: `docs/zeichnen-komfort-plan.md`, Etappe 3. Vorher: Beim Bewegen mit einem Symbol passierte nichts ausser dem blassen Schattenbild; das Einbinden gab es nur beim Klick (`break_wires`), ohne Vorschau.

**Kern** (`crates/mscore/src/draw/place.rs` neu, `tools_place.rs`, `tools.rs`, `snap.rs`; `crates/msformat/src/session/{wires,rotate,symbols}.rs`, `draw.rs`)
- **Ein Plan für Vorschau und Klick.** `Workspace::plan_place(page, zeiger, tol, alt)` ist der einzige Weg: die Bewegung meldet das Ergebnis als `InputOut::place_plan` (`PlacePlan`: Einfügepunkt, Magnet ja/nein, Leitungen, Lücken, Anschlüsse mit „verbunden“, Kennzeichen, Hinweis, „R: passend drehen“, Verbindungsvorschläge); der Klick ruft denselben Plan und wendet ihn an.
- **Einbinden als reine Funktion:** `msformat::session::plan_break_wires(Leitungen, Anschlüsse) -> Vec<WireSplit>` ist die Regel, nach der `Session::break_wires` die Leitungen auftrennt (aus `break_wires` herausgelöst, das sie jetzt selbst benutzt; ein `partial_cmp().unwrap()` wurde dabei zu `total_cmp`). Die Vorschau füttert sie aus dem Fang-Index (`SnapIndex` hat jetzt `seg_obj`), der Klick aus dem Blatt: dieselben Zahlen.
- **Setzen mit Drehen:** `Session::place_symbol_ops(…, ops, bind)` setzt das Symbol (ohne Auftrennen), dreht und spiegelt es mit `rotate_units(…, follow = false)` (die vorhandene Drehung, ohne dass Leitungsenden an den alten Anschlüssen mitwandern) und trennt dann auf. `place_binds` sagt, ob ein Symbol überhaupt einbindet (Gerät eines Projekts, kein Stempel eines „Light“-Blatts, `auto_break` an). Alt setzt ohne Einbinden.
- **Magnet auf Leitungen:** `best_shift` bildet Kandidaten (Anschluss auf waagrechte oder senkrechte Leitung, quer verschoben; Anschluss auf Anschluss oder Leitungsende in Reichweite des Fangradius), prüft jede Lage mit `eval` (Zahl verbundener Anschlüsse) und nimmt die mit den meisten, bei Gleichstand die kleinste Verschiebung. Mehrpolige Geräte rasten mit allen Polen ein. Grundpunkt ist das Raster (ohne Raster: frei); `snap_kind` ist neu `insert` („Einfügepunkt“). Alt = frei, ohne Magnet.
- **Drehen und Spiegeln:** `ToolState::place_rot` (0 bis 3), `place_mirror`; Befehle `tool.place.rotate` (R) und `tool.place.mirror` (Umschalt+R; Spiegeln nach Drehen = „spiegeln, dann Gegendrehung“, so bleibt der Zustand ein Paar aus Drehung und Spiegelung). Das Schattenbild in der Stellung kommt von `symbol_prims_ops` (Zeichenstrom und Texte mit denselben Abbildungen wie die Drehung eines platzierten Symbols); der Tauri-Befehl `symbol` nimmt `rot` und `mirror` mit. Die Anschlüsse in der Stellung werden einmal je Stellung gerechnet (`PlaceGeom`).
- **„R: passend drehen“:** passt die Stellung nirgends (keine verbundenen Anschlüsse), prüft der Plan die um ein Viertel gedrehten Anschlüsse; passen sie, meldet der Plan `turn`.
- **Kennzeichen-Vorschau:** `Session::default_tag` (aus `place_symbol` herausgelöst, ändert nichts); einmal je Blattstand und Symbol.
- **Verbindungsvorschläge schon in der Vorschau:** wenn der Zeiger ruht (`dwell` jetzt auch im Symbol-Werkzeug, nach 300 ms). Dieselben Regeln wie der Autoconnect nach dem Setzen (`propose_links`), die Ziele aber aus dem Fang-Index statt aus dem Netzgraphen: eine erste Fassung über `pin_marks` kostete 120 bis 470 ms bei 3000 Objekten, die jetzige 0,2 ms (p50) bis 0,6 ms (p95). Der Rahmen des schwebenden Geräts ist der Umriss dessen, was es zeichnet (wie `device_frames` danach), nicht der Bibliotheksrahmen (der ist grösser, Verbindungen von Randanschlüssen nach aussen gälten sonst als „durch das Gerät“). `autoconnect.rs` bleibt unverändert.
- **Löschen schliesst die Leitung wieder:** greift in allen Wegen (`Session::delete_objects` ruft `close_wires`; Entf und Ausschneiden getestet; Rückgängig und KI-Verwerfen stellen den Stand über den Checkpoint her).

**Oberfläche** (`desktop/src/sheet/{overlay,controller,pointer,placeGhost,snapKind}.ts`, `shell/SymbolPicker.tsx`, `commands/registry.ts`, `App.tsx`, `ipc.ts`)
- Overlay `drawPlacePlan`: die Leitungen, in die eingebunden wird, leuchten in der Auswahlfarbe, die Lücke dazwischen ist zugedeckt; das Schattenbild steht in den echten Symbolfarben mit 60 % Deckkraft (Kennzeichen „-K3“ statt „-?“); Anschlüsse als Kreise, grün = wird verbunden, orange = bleibt offen; Verbindungsvorschläge gestrichelt grün; Hinweis am Zeiger („Klick bindet in die Leitung ein · Alt: nur ablegen“ oder „R: passend drehen“). Die Fangmarke heisst „Einfügepunkt“ (Kreis mit Kreuz). Nichts davon wird geglättet.
- Taste R und Umschalt+R im Symbol-Werkzeug; danach wird die Zeigerstelle neu gemeldet, Plan und Schattenbild stehen sofort in der neuen Stellung. Das Schattenbild wird je Stellung einmal geholt (`placeGhost.ts`), nicht je Bewegung.
- **Ziehen aus dem Symbol-Wähler aufs Blatt:** ab 8 Pixel Bewegung schliesst der Wähler, das Werkzeug ist scharf, das Schattenbild folgt dem Zeiger (Plan, Magnet und Einbinden-Vorschau wie sonst); Loslassen über dem Blatt setzt das Symbol (`clickAt`). HTML5-Ziehen scheidet aus: Tauri fängt Ziehen auf dem Fenster für Dateien ab.

**Tests** (alle grün, Clippy 0 Warnungen, `tsc` sauber; 761 Tests im Workspace)
- `draw/place_tests.rs` (neu, 9 Tests): Vorschau gleich Klick für einen Schliesser auf einer Leitung (Leitung, Lücke und Anschlüsse stimmen mit dem Ergebnis im Blatt überein; der Magnet zieht auf eine Leitung 3 pt neben dem Raster; Rückgängig ist ein Schritt und stellt alles her); Alt (frei, ohne Auftrennen); Drehen (Hinweis „R: passend drehen“, danach bindet es ein; in allen 8 Stellungen liegen die Anschlüsse des gesetzten Geräts genau dort, wo der Plan sie zeigte); Zustand von Drehen und Spiegeln; dreipoliges Gerät auf drei Leitungen (eine Auftrennung je Leitung, ein Schritt Rückgängig); Löschen und Ausschneiden schliessen die Leitung wieder (Rückgängig bringt das Gerät zurück); Kennzeichen der Vorschau gleich Kennzeichen des Geräts; Anschluss rastet auf ein offenes Leitungsende; Verbindungsvorschlag der Vorschau gleich dem Vorschlag nach dem Setzen.
- `tests/workspace.rs`: ein gedreht gesetztes, eingebundenes Gerät übersteht Speichern unter und Öffnen (gleiche Objektzahl, gleiche Anschlüsse, aufgetrennte Leitung bleibt, keine Fehlermeldung beim Öffnen). Alle vorhandenen Round-Trip- und Korpus-Tests unverändert grün.

**Messwerte** (Kern: `cargo test --release -p mscore --test snap_perf -- --ignored --nocapture`, 3000 Objekte; Fenster: Prüfstand)
- Kern je Bewegung im Symbol-Werkzeug: Motorschutzschalter (dreipolig) p50 48 / **p95 123 µs**, Schliesser p50 15 / **p95 39 µs** (Ziel ≤ 1 ms). Dazu `dwell` (Verbindungsvorschläge): p50 170 / p95 617 µs (Motorschutzschalter) und 42 / 639 µs (Schliesser).
- Marke am Ziel (40 Sprünge mit Plan und Schattenbild): **p50 16,6 / p95 21,5 ms** (Etappe 2: 14,6 / 20,8). Der Unterschied liegt in der Streuung; es bleibt ein Bild plus Umlauf.

**Prüfstand-Bilder** (Blatt 11, Fenster 1280×752 bei 150 %, eigenes WebView2-Profil; `pl_a.png` bis `pl_f.png` im Scratchpad): Schliesser über einer senkrechten Leitung (Leitung blau, Lücke zugedeckt, beide Anschlüsse grün, Hinweis „Klick bindet in die Leitung ein · Alt: nur ablegen“, Fangmarke „Einfügepunkt“); Motorschutzschalter auf drei Leitungen („Klick bindet in 3 Leitungen ein“, Kennzeichen „-Q4“, sechs grüne Anschlüsse); Schliesser über einer waagrechten Leitung: erst „R: passend drehen“, nach R Plan `rot 1`, bindet ein; Alt: frei, `bind false`; Ziehen aus dem Wähler: Wähler schliesst, der Plan bindet während des Ziehens, Loslassen setzt („Schliesser gesetzt, in die Leitung eingebunden“, 708 → 714 Zeichenelemente).

**Grenzen und offen**
- Das Gefühl an der echten Maus (Magnet, Reichweite, R-Taste, Ziehen aus dem Wähler) ist nicht geprüft, nur Zahlen und Bilder aus dem Prüfstand mit synthetischen Zeigerereignissen.
- Der Magnet legt Anschlüsse nur quer auf waagrechte und senkrechte Leitungen; schräge Leitungen gehören nicht dazu, ebenso kein Verschieben entlang der Leitung (der Rasterpunkt in Leitungsrichtung bleibt der des Grundpunkts). Eingebunden wird nur, was `plan_break_wires` kennt: Leitungen, in deren Innerem mindestens zwei Anschlüsse auf der Achse liegen.
- Das Ziehen aus der Liste „Zu platzieren“ (Feldgeräte, `tool.feeder`) ist nicht gebaut: sie setzen über Klemmenlinien, nicht über ein Schattenbild mit Plan. Offen, falls gewünscht.
- Der Hinweis nennt keine Leitungsbezeichnung („in die Leitung“, nicht „in L1“): der Kern hat kein günstiges Netzetikett je Leitung.
- Texte am Symbol folgen der Drehung (bleiben lesbar, wie beim Drehen platzierter Symbole), nicht der Spiegelung des Bildes.
- Nach dem Setzen schlägt der Autoconnect wie bisher Verbindungen vor (Enter zieht sie); die Vorschau zeigt dieselben schon vorher.

## Zeichnen-Komfort, Etappe 4: Leitung (26.11.2026)

Plan: `docs/zeichnen-komfort-plan.md`, Etappe 4. Gebaut und im Prüfstand gesehen; Review folgt.

**Marken der Leitungsvorschau = der Klick.** `msformat::session::nets` hat die Regel hinter `add_wire` als reine Funktion (`junction_points`, `auto_junctions` ruft sie auf, Verhalten unverändert) und dazu `plan_wires_on` / `Session::plan_wires`: für Stücke `segs` in der Reihenfolge des Zeichnens die Verbindungspunkte, die gesetzt werden, und die **Kreuzungen** (zwei Leitungen kreuzen sich im Inneren, ohne dass Punkt oder Anschluss dort verbindet; ein späteres Stück des Wegs, das in der Kreuzung endet, macht daraus einen Punkt). Dazu `wire_geometry` (Leitungen, Punkte, Anschlüsse ohne Netze, eine Runde über das Blatt) und Abfragen am `PageGraph` (`wire_ends_at`, `wires_through`, `has_dot`, `pins_at`). Zufallsvergleich `plan_wires_equals_add_wire` (120 Wege über ein Gitter, Plan == tatsächlich gesetzte Punkte, Kreuzungen ohne Punkt).
- Kern (`mscore::draw::linetool`, neu): `InputOut.line_marks` (`start` Ring am Anfang der laufenden Leitung, `dot`, `cross`, `end` Ring „endet hier“ am Anschluss). Die Geometrie je Blatt und Stand liegt im Zwischenspeicher (`geom_cache`, wie der Fangindex), eine Bewegung rechnet keine Netze.
- Oberfläche (`overlayLayers.ts`): Punkt = Verbindungspunkt, einfacher Ring = Anfang, Doppelring = endet hier, kleiner Bogen über der zugedeckten Stelle = Kreuzung. Ohne Glättung.

**Rückschritt, Doppelklick, Fortsetzen.**
- Backspace ohne getippte Länge nimmt das letzte Stück der laufenden Leitung zurück (`line_back`): ein Rückgängig-Schritt je Stück, die Leitung läuft vom vorherigen Punkt weiter; ist nichts mehr da, fällt der Startpunkt weg. Die gesetzten Stücke stehen in `ToolState::line_trail` (Blatt, Punkt davor, Nummer des Rückgängig-Schritts); hat sich seitdem etwas anderes geändert (Strg+Z von aussen), nimmt der Rückschritt **kein falsches Stück** zurück, die Leitung endet mit Meldung. Mit getippter Länge löscht Backspace weiter nur eine Ziffer. Wiederholen (Strg+Y) bringt das Stück zurück. Eingabe `back` gibt es auch als eigene Art.
- Doppelklick beendet die Leitung ohne zusätzlichen Punkt (der zweite Klick am gleichen Ort setzt nichts; `double` beendet).
- Fortsetzen: beginnt der erste Klick an einem Leitungsende (Fangart Endpunkt) oder in der Mitte einer Leitung (Abzweig), übernehmen alle Stücke dieser Leitung deren Stil (`line_style`, auch bei „Länge tippen“); sonst gilt der Standardstil. Der Anfang steht als Ring.

**Hover im Auswahl-Werkzeug.** `InputOut.hover_marks` und `hover_text`: eine einzelne Leitung zeigt beide Enden als Ring (offen = Akzentfarbe, verbunden = grün, verbunden heisst: zweites Leitungsende, Punkt oder Anschluss darauf) und die Zeile „Leitung · 40 pt · offenes Ende“; ein Gerät zeigt seine Anschlüsse als Punkte (belegt grün, frei orange, gleiche Auskunft wie `pin_marks`, im Test gegen sie geprüft) und „-R1 · 10 von 10 Anschlüssen belegt“. Die Auskunft bleibt im Zwischenspeicher, solange Blatt, Stand und Objekte gleich sind. Die Marken blenden mit dem Umriss ein und aus (nur der Hover, nicht Fangmarke und Fadenkreuz).

**Länge, Winkel und Fangart in einer Zeile.** Im Leitungswerkzeug steht „Endpunkt · 10 pt · 90°“ statt dreier Zeilen; Δx/Δy entfällt dort (Länge und Winkel sagen dasselbe).

**Zahlen** (Release, `cargo test --release -p mscore --test snap_perf -- --ignored --nocapture`, 3000 Wände zufällig verteilt = ungünstigster Fall)
- Kern je Bewegung im Leitungswerkzeug mit laufender Leitung und allen Marken: p50 277 / **p95 478 µs** (Ziel ≤ 1 ms; ohne Marken waren es 8 µs). Zwei Schritte brachten es von 632/948 µs herunter: statt einer Karte aller Leitungsenden zählt der Kern die Enden nur an den Enden der neuen Stücke, und Kreuzungen werden zuerst über die Umrisse aussortiert.
- Auswahl-Hover auf Leitungsmitten: p50 71 / p95 468 µs (der Wert enthält alle 20 Bewegungen einen Neubau der Geometrie nach einer Änderung, maximal 4 ms, einmal je Änderung).
- Tests: `line_tests.rs` (12) im Kern, ein Zufallsvergleich in `msformat/tests/nets.rs`.

**Prüfstand-Bilder** (Blatt 11, Scratchpad `e4_a.png` bis `e4_e.png`): Weg über fünf Knicke mit Ring am Anfang, zwei Kreuzungsbögen, Endpunkt als „Auf Leitung · 80 pt · 0°“ in einer Zeile; Ende am Anschluss mit Doppelring („Anschluss · 10 pt · 270°“); Rückschritt zweimal (708 → 714 → 710 Zeichenelemente, Meldung „Letztes Stück zurückgenommen“); Hover auf einem Gerät (10 grüne Anschlüsse, „-R1 · 10 von 10 Anschlüssen belegt“) und auf einer Leitung („Leitung · 40 pt · offenes Ende“, ein grüner, ein oranger Ring).

**Grenzen und offen**
- Das Gefühl an der echten Maus ist nicht geprüft, nur synthetische Zeigerereignisse.
- Die Kreuzungsmarke ist reine Anzeige in der Vorschau; die Datei bekommt kein Brückensymbol (EWF kennt keins). Hilfslinien unter 1 pt und gestrichelte `5_3`-Linien zählen nicht als Leitungen (wie `is_wire`); das Zeichnen einer Leitung fragt, wie bisher, die Sperren nicht ab.
- Die Verbindungs-Auskunft im Hover kennt nur Anschlüsse mit `sym > 0` im Graphen; Pfeil- und Rohranschlüsse (`sPnt`) fehlen.
- Doppelklick im Abstand von höchstens 4 Pixeln, den die Oberfläche als Doppelklick liest, beendet die Leitung auch dann, wenn jemand nur zwei sehr nahe Punkte setzen wollte (der zweite Punkt ist gesetzt).
