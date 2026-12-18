---
status: archived
summary: Concept for the agent workspace and drawing to the company standard; continued in archive/ai-schema-builder.md.
---

# KI-Spalte als Agenten-Arbeitsplatz und Zeichnen nach Firmenstandard: Konzept

Stand 26.11.2026. **Nur Konzept, noch nichts umgesetzt.** Die Entscheide des Nutzers vom selben Tag sind eingearbeitet (Abschnitt 8).
Baut auf `prompt-agenten-plan.md` (Leiter, Prüf-Tor, Feldabgang), `firmenstandard-builder-plan.md` (Standard, Kasten-Bibliothek, Typicals F5,
Schemabuilder F6), `tauri-umbau-plan.md` (Kern `mscore`, T5) und den Layout-Regeln auf (ruhig, feste Höhen, Status über Form und Text,
keine Farbpunkte). Vorbilder: Claude Code in VS Code (Sitzungen fortsetzen, Modi, Aufgabenliste, Unteragenten, Warteschlange, Esc stoppt)
und OpenChamber (Sitzungsliste, Sitzungen bleiben erhalten, mehrere Agenten gleichzeitig).

Teil A (Abschnitte 1–8) beschreibt den Arbeitsplatz: Aufträge, Modi, mehrere Agenten. Teil B (Abschnitt 9) beschreibt, wie die Agenten
effizient und nach Firmenstandard zeichnen. Abschnitt 10 legt die gemeinsame Reihenfolge fest.

---

# Teil A: Der Arbeitsplatz

## 0. Ziel

Die KI macht möglichst viel der Arbeit. Die Ingenieurin oder der Ingenieur erteilt Aufträge, beantwortet Rückfragen, prüft Vorschläge
und behält mehrere laufende Agenten im Blick. Die KI-Spalte wird dafür vom Chatfenster zum **Arbeitsplatz für Aufträge**.

Drei Dinge müssen danach stimmen:

1. **Nichts geht verloren.** Jeder Auftrag ist später wieder auffindbar und lässt sich fortsetzen, auch nach einem Neustart.
2. **Man sieht, was die KI tut und was sie von einem braucht.** Plan, Schritte, Rückfragen und Vorschläge haben je eine eigene, feste Form.
3. **Mehrere Agenten arbeiten gleichzeitig**, ohne sich gegenseitig das Blatt zu zerstören. Der Mensch sieht alle auf einen Blick.

## 1. Befund heute (Code-Stand 26.11.2026)

| Befund | Ort | Wirkung |
|---|---|---|
| **Eine Sitzung je Agent.** Die Spalte zeigt immer die eine Sitzung des gewählten Agenten. | `Chat.tsx` („eine Sitzung je Agent“), `runner.rs::ai_session_for` | Ein zweites Thema geht nur, wenn man das erste löscht. |
| **„Neues Gespräch“ löscht.** Der Knopf leert Verlauf, Gespräch und Kosten der Sitzung. | `agents.rs::ChatSession::reset` | Der alte Auftrag ist weg, es gibt keinen Verlauf. |
| **Automatisches Löschen nach 5 min.** Alle 7 mitgelieferten Agenten haben `Memory::Reset` mit `reset_min = 5`. 5 Minuten nach „fertig“ wird das Gespräch geleert. | `agents.rs` (`Agent::default`), `ai_expire` | **Hauptgrund, warum man Sitzungen nicht wiederfindet.** |
| **Sitzungen liegen nur im Speicher.** Beim Schliessen des Programms ist alles weg. | `agents.rs` (Modulkommentar), `AiRuntime::sessions` | Kein Fortsetzen am nächsten Tag. |
| **Es gibt keine Modi.** Jeder Auftrag an einen zeichnenden Agenten darf sofort zeichnen. Ein Plan ist nur ein Text „Plan: ☐ …“ im Verlauf, man kann ihn nicht vor dem Zeichnen freigeben. | `runner.rs::run_tool` (`make_plan`) | Kein „erst zeigen, was du vorhast“. |
| **Rückfragen sind nur Text.** Der Agent schreibt eine Frage und hört auf. Es gibt keine Knöpfe, und in keiner Liste steht „wartet auf dich“. | `prompt-agenten-plan.md` 3b | Man übersieht Rückfragen. |
| **Delegieren fehlt im neuen Kern.** Die Rolle ist immer `Solo`. Der Leiter wird angewiesen, `delegate` zu benutzen, bekommt das Werkzeug aber nicht. | `runner.rs` (`Role::Solo`), `mod.rs` („Nicht dabei: Delegieren“), `LEAD_PROMPT` | Mehrere Agenten gibt es heute nur in der archivierten egui-App. Der Leiter bekommt eine Anweisung, die er nicht ausführen kann. |
| **Höchstens ein Vorschlag im ganzen Programm.** Jeder andere zeichnende Agent bekommt „Ein anderer Vorschlag ist offen“. Der Vorschlag ist ein Schnappschuss des ganzen Schemas, Verwerfen setzt alles zurück. | `AiRuntime::proposal`, `agent_tools.rs::ensure_proposal`, `msformat::Snapshot` | Paralleles Zeichnen auf verschiedenen Blättern ist so nicht möglich (siehe 5). |
| **Ein offener Vorschlag sperrt den Menschen.** Fast alle Bearbeitungsbefehle melden „Erst den Vorschlag der KI übernehmen oder verwerfen“. | `commands.rs` (`BLOCKED`) | Je länger ein Agent an einem Vorschlag arbeitet, desto länger kann der Zeichner nichts tun. |
| **Während der Agent arbeitet, ist die Eingabe gesperrt** („Der Agent arbeitet noch. Bitte warten.“). | `runner.rs::ai_send` | Man kann den nächsten Schritt nicht vormerken. |
| **Werkzeugschritte** stehen als flache Liste unter der Antwort, bei 20 Schritten ist das ein langer Block. | `Chat.tsx` (`m.items`) | Der Verlauf wird schnell unübersichtlich. |

Was gut ist und bleibt: Agentenwahl oben, grüner Vorschlag im Blatt, Prüf-Tor vor dem Übernehmen, Übernehmen als ein Rückgängig-Schritt,
Agenten-Zeiger, Streaming, Anhänge, Internet, Modellwahl je Sitzung, Sprache (F8), Kosten, Agentenverwaltung, Schlüssel im Schlüsselbund.

## 2. Begriffe

| Begriff | Bedeutung | heute |
|---|---|---|
| **Auftrag** | Ein Thema mit eigenem Verlauf, Plan, Vorschlag, Kosten und Ergebnis. Dauerhaft gespeichert, an ein Projekt und einen Agenten gebunden. | `ChatSession` (flüchtig, eine je Agent) |
| **Agent** | Wie heute: Name, Anweisung, Rechte, Modellklasse. Neu ist ein Feld „Wann einsetzen“ (ein Satz), damit der Leiter weiss, wofür er ihn nimmt. | Agenten 1–7 und eigene |
| **Unterauftrag** | Ein Agent, der für einen anderen Auftrag läuft (der Leiter gibt einen Teil ab). Er hat einen eigenen Verlauf, den man ansehen kann, und erscheint eingerückt unter dem Auftrag. | Helfer-Sitzung (`Worker`), nur in egui |
| **Modus** | Was der Auftrag darf: Fragen, Planen, Mit Freigabe, Automatisch (Abschnitt 3.3). | – |
| **Vorschlag** | Grüne Änderungen im Blatt, die auf die Freigabe warten. Das Prüf-Tor entscheidet, ob man übernehmen darf. | wie heute |
| **Leitstand** | Übersicht aller Aufträge mit ihren Unteraufträgen, Zuständen und Kosten, als Reiter unten. | – |

## 3. Bedienung

### 3.1 Die KI-Spalte hat zwei Ansichten

Die Spalte bleibt rechts und immer sichtbar (Entscheid UX-Schritt 1). Sie zeigt entweder **einen Auftrag** oder die **Liste der Aufträge**.
Der Kopf hat in beiden Ansichten dieselbe feste Höhe (30 px). Damit springt beim Wechsel nichts.

**Ansicht „Auftrag“**

```
┌───────────────────────────────────────────┐
│ ‹  Leiter ▾  Fussbodenheizung Gr. 1 …   + │  Kopf 30: zur Liste · Agentenwahl (wie heute) · Titel · Neuer Auftrag
├───────────────────────────────────────────┤
│ Plan 2 von 5 ▾                             │  angeheftet, zugeklappt 24 px; aufgeklappt die Schritte
├───────────────────────────────────────────┤
│ Du                                         │
│ Fussbodenheizung Gruppe 1 mit Vorlauf-     │
│ pumpe, Fühler, Mischventil 0–10 V …        │
│                                            │
│ Leiter                                     │
│ Ich setze drei Feldabgänge auf Blatt 12.   │
│ ▸ 7 Schritte · Blatt 12 gelesen, 2 Symbole │  zugeklappt; Klick zeigt jeden Schritt mit „Im Blatt zeigen“
│                                            │
│ ┌ Rückfrage ─────────────────────────────┐ │
│ │ Ist die Vorlaufpumpe 1~ oder 3~?       │ │
│ │ [ 1~ ]  [ 3~ ]  [ Eigene Antwort … ]   │ │
│ └────────────────────────────────────────┘ │
│                                            │
│ ├ Standard · Unterauftrag · läuft      ▸  │  eingerückt; Klick öffnet seinen Verlauf
│                                            │
│ ┌ Vorschlag · Blatt 12 ──────────────────┐ │
│ │ 14 neu · 0 gelöscht · Prüf-Tor bestanden│ │
│ │ [Übernehmen] [Verwerfen] [Im Blatt zeigen]│
│ └────────────────────────────────────────┘ │
├───────────────────────────────────────────┤
│ Opus 5.5 · 0,42 $ von 2,00 $ · 1 wartet    │  Statuszeile, feste Höhe (wie heute)
├───────────────────────────────────────────┤
│ [Auswahl: -M1, -B1 ×]                      │  Kontext-Chips: Auswahl im Blatt, Anhänge
│ Auftrag an die KI …                        │
│ 📎  Mit Freigabe ▾   Opus ▾   🌐  🎤   ↑   │  Modus · Modell · Internet · Sprache · Senden
└───────────────────────────────────────────┘
```

**Ansicht „Aufträge“** (Klick auf „‹“ oder Strg+Umschalt+A)

```
┌───────────────────────────────────────────┐
│ Aufträge                  [Suchen …]   + │
├───────────────────────────────────────────┤
│ Braucht dich                         2     │
│  ?  Mischventil Gruppe 2   Leiter     10:42│
│  ◧  Fussbodenheizung Gr. 1 Leiter     10:31│
│ Läuft                                1     │
│  ⟳  Kennzeichen Blatt 3–8  Kennz.    10:44│
│ Heute                                      │
│  ✓  Klemmenplan X1         Listen    09:12│
│  ✕  Lüftung Test           Zeichner  08:50│
│ Früher                                     │
│  ✓  Feldabgänge Heizung    Zeichner    Mo  │
│  …                                         │
└───────────────────────────────────────────┘
```

- Gruppen in fester Reihenfolge: **Braucht dich** (Rückfrage, Vorschlag, Plan zur Freigabe, Kostengrenze, Fehler), **Läuft**, **Heute**, **Früher**.
- Der Zustand steht als Symbol **und** als Wort im Tooltip und in der Zeile darunter (Layout-Regel: keine Farbpunkte). Nur „Braucht dich“
  ist hervorgehoben, durch die Lage oben und die Zahl.
- Es erscheinen nur Aufträge des geöffneten Projekts. „Alle Projekte“ ist ein Filter in der Suche. Ein Filter „nur dieser Agent“ ebenfalls.
- Rechtsklick: Umbenennen, Anheften, Duplizieren (gleicher Auftrag noch einmal, z. B. für das nächste Blatt), Löschen (mit Rückfrage).

### 3.2 Agentenwahl (wie heute) und neue Aufträge

- **Den Agenten wählt man oben, wie heute.** Die Spalte zeigt dann den zuletzt benutzten Auftrag dieses Agenten, so wie heute seine eine
  Sitzung. Wer nie die Liste öffnet, arbeitet also genau wie bisher, verliert aber nichts mehr.
- **„+“ legt einen neuen Auftrag** für den gewählten Agenten an. Der bisherige bleibt in der Liste. Nichts löscht mehr einen Verlauf,
  ausser „Löschen“.
- Ein Auftrag mit Verlauf gehört fest zu seinem Agenten. Wählt man dort einen anderen Agenten, wechselt die Spalte zu dessen letztem Auftrag.
- **Wählt man den Leiter**, darf er Teile als Unteraufträge an andere Agenten geben (Etappe K3). Dafür sieht er die Agenten mit ihrem Satz
  „Wann einsetzen“, ähnlich der Beschreibung eines Unteragenten in Claude Code. Eigene Agenten der Firma kommen so automatisch dazu.

### 3.3 Modi (wie Claude Code in VS Code)

Auswahl unten im Eingabefeld oder **Umschalt+Tab** in der Eingabe. Der Modus gilt für den Auftrag und lässt sich jederzeit umstellen.

| Modus | entspricht in Claude Code | darf | endet mit |
|---|---|---|---|
| **Fragen** | – | nur lesen: Blatt, Bibliothek, Katalog, Prüfungen, Internet, Anhänge | Antwort, nie eine Änderung |
| **Planen** | Plan mode | lesen, Rückfragen stellen, Plan schreiben | **Plan-Karte** mit „Ausführen“, „Ändern“ (Text an den Agenten), „Verwerfen“. „Ausführen“ arbeitet im selben Auftrag weiter (Modus Mit Freigabe). |
| **Mit Freigabe** | Ask before edits | zeichnen, was die Rechte des Agenten erlauben | Vorschlag mit Prüf-Tor wartet auf „Übernehmen“ (wie heute) |
| **Automatisch** | Edit automatically | wie Mit Freigabe | Besteht der Vorschlag das Prüf-Tor ohne neue Befunde, wird er sofort übernommen (ein Rückgängig-Schritt, im Verlauf „automatisch übernommen“). Sonst wartet er wie bei Mit Freigabe. |

Ein Agent ohne Zeichenrecht kennt nur Fragen und Planen.

**Einstellungen › KI › Aufträge** (gelten für neue Aufträge, im Auftrag umstellbar):

| Einstellung | Standard |
|---|---|
| Standardmodus | Mit Freigabe |
| Plan freigeben, wenn der Plan mehr als ein Blatt betrifft | an (Entscheid 4: ein Blatt = gleich ausführen, mehrere Blätter = erst Plan-Karte) |
| Automatisch übernehmen erlauben | an (ohne Häkchen fehlt der Modus Automatisch in der Auswahl) |
| Kostengrenze je Auftrag | 2,00 $ (leer = keine Grenze) |
| Tagesgrenze über alle Aufträge | leer |
| Benachrichtigung, wenn ein Auftrag fertig ist oder etwas braucht | an |

„Mehr als ein Blatt“ erkennt der Kern am Plan: `make_plan` bekommt je Schritt das Blatt. Betrifft der Plan mehrere Blätter, hält der Auftrag
vor dem ersten Zeichnen an der Plan-Karte an.

### 3.4 Was die KI tut, sichtbar machen

- **Plan als Aufgabenliste**, oben im Auftrag angeheftet: Schritte mit ☐/✓/⟳, dem Blatt und bei Unteraufträgen dem zuständigen Agenten.
  Zugeklappt eine Zeile „Plan 2 von 5“. Heute ist der Plan eine Textnachricht, künftig ist er ein eigenes Element.
- **Werkzeugschritte zusammengefasst**: je Antwort eine Zeile „▸ 7 Schritte · Blatt 12 gelesen, 2 Symbole gesetzt“, aufklappbar. Jeder
  Schritt hat „Im Blatt zeigen“ (der Ort ist durch den Agenten-Zeiger schon bekannt). Fehler eines Schritts bleiben aufgeklappt.
- **Rückfrage als Karte** mit Knöpfen (neues Werkzeug `ask_user {frage, optionen, mehrfach}`). Der Auftrag steht dann unter „Braucht dich“.
  Die Antwort geht als Werkzeug-Ergebnis an den Agenten, er arbeitet danach weiter.
- **Bericht am Schluss** in fester Form: Gezeichnet · Geprüft · Offen · Kosten (die Anweisung des Leiters verlangt das schon, künftig als Karte).

### 3.5 Eingabe wie in Claude Code

| Taste / Zeichen | Wirkung |
|---|---|
| Enter | senden; während der Agent arbeitet: **in die Warteschlange** (Chip „1 wartet“, lässt sich ändern oder entfernen) |
| Esc in der Eingabe | Agent anhalten (heute: Fokus weg). Eine Aufnahme bricht Esc wie bisher ab. |
| Umschalt+Tab | Modus wechseln |
| `@` | Bezug setzen: `@Blatt 12`, `@-M1`, `@=H12` |
| `/` | Befehle: `/neu`, `/plan`, `/prüfen`, `/kosten`, `/aufträge`; später Auftragsvorlagen der Firma |
| Strg+L | Fokus in die Eingabe (wie heute) |
| Strg+Umschalt+A | Liste der Aufträge (Strg+Umschalt+L ist schon „Sperren“) |

Die **Auswahl im Blatt** erscheint als Chip über der Eingabe („Auswahl: -M1, -B1“). Heute schickt der Kern die Handles schon unsichtbar mit.
Künftig sieht man, was mitgeht, und kann es wegklicken.

### 3.6 Leitstand: viele Agenten führen

Neuer Reiter **„Aufträge“** im unteren Bereich (dort stehen schon die Ergebnisse, „drei feste Andockorte“). Er nutzt die volle Breite:

```
Auftrag                    Agent        Modus         Zustand          Blätter  Schritte  Kosten  Zeit
▾ Fussbodenheizung Gr. 1   Leiter       Mit Freigabe  Vorschlag ◧      12       5/5       0,42 $  14 min
    ├ Feldabgänge          Zeichner     –             fertig ✓         12       –         0,08 $
    └ Standard Blatt 12    Standard     –             läuft ⟳          12       –         0,02 $
  Mischventil Gruppe 2     Leiter       Planen        Rückfrage ?      13       –         0,05 $   3 min
  Kennzeichen Blatt 3–8    Kennzeichner Automatisch   läuft ⟳          3–8      2/6       0,03 $   1 min
                                                                        heute gesamt        1,74 $
```

- Doppelklick öffnet den Auftrag in der KI-Spalte. Stoppen, Übernehmen und Verwerfen stehen in der Werkzeugleiste der Liste
  (JetBrains-Vorbild: Liste mit Werkzeugleiste).
- In der **Titelleiste** steht bei Bedarf „2 warten“ als Text. Klick öffnet die Liste „Braucht dich“. Ist das Fenster nicht im Vordergrund,
  kommt eine Windows-Benachrichtigung, wenn ein Auftrag fertig ist oder etwas braucht (abschaltbar).
- Die Agenten-Zeiger im Blatt bleiben, wie sie sind (Farbe je Agent).

### 3.7 Kosten

- **Kostengrenze je Auftrag** (Einstellung, Standard 2 $, im Auftrag änderbar). Die Statuszeile zeigt „0,42 $ von 2,00 $“. Bei Erreichen hält
  der Auftrag an und fragt mit einer Rückfrage-Karte: „Weiter bis 4 $?“.
- Unteraufträge zählen zum Auftrag. Der Leiter sieht sein Restbudget im Systemprompt.
- Tagessumme im Leitstand, optional eine Tagesgrenze.
- Grösster Kostentreiber heute: `get_page` mit rund 64k Token je Aufruf (gemessen T5). Abhilfe in Teil B (Abschnitt 9.5).

## 4. Datenmodell und Speicherung

### 4.1 Auftrag

`ChatSession` wird zum Auftrag erweitert und bekommt eine dauerhafte Form (die laufenden Teile wie Kanäle und `Instant` bleiben im Speicher):

```
Auftrag
  id                 dauerhaft (Zähler im Index, über Neustarts eindeutig)
  projekt            Schlüssel (Pfad) + Titel; folgt „Speichern unter“ (gibt es schon: agents_follow_project)
  titel              aus dem ersten Auftrag, umbenennbar
  agent              fest je Auftrag
  eltern             Some(id) bei Unteraufträgen
  modus              Fragen | Planen | MitFreigabe | Automatisch
  zustand            läuft | wartet(Rückfrage | Plan | Vorschlag | Schreibrecht | Budget) | unterbrochen | fertig | Fehler
  ergebnis           übernommen | automatisch übernommen | verworfen | nur Antwort | abgebrochen
  verlauf            Anzeige: Nachrichten, Schritte, Karten (Plan, Rückfrage, Vorschlag, Bericht)
  gespräch           Vec<msai::Message>: das, was ans Modell geht (ist schon serialisierbar)
  plan               Schritte mit Zustand, Blatt und Agent
  blätter            gelesen / geändert
  kosten, token, grenze
  wahl               Modell, Denkstufe, Internet (gibt es: ChatChoice)
  warteschlange      vorgemerkte Nachrichten
  erstellt, geändert, angeheftet
```

### 4.2 Ablage (Entscheid 3: nur lokal)

- `%APPDATA%\SchemaGPT\auftraege\<Projektschlüssel>\index.json` (Titel, Agent, Zustand, Zeit, Kosten: genug für die Liste, ohne alle
  Verläufe zu laden) und je Auftrag `<id>.json`. Schreiben atomar über eine Zwischendatei (wie `save_agents_file`).
- **Nie im `.ewf`-Ordner und nicht im Firmenordner.** Aufträge sind persönlich.
- Gespeichert wird nach jeder abgeschlossenen Runde und bei jeder Zustandsänderung, nicht bei jedem Text-Fragment.
- Anhänge werden in den Auftragsordner kopiert (Grenze wie heute 20 MB je Datei), damit „Fortsetzen“ sie wieder mitschicken kann.
- Aufbewahrung: unbegrenzt, bis man löscht. Später ein Aufräumen „älter als 90 Tage, nicht angeheftet“.

### 4.3 Neustart und Fortsetzen

- Ein Auftrag, der beim Schliessen lief, ist danach **unterbrochen** und hat den Knopf „Fortsetzen“. Er schickt das gespeicherte Gespräch
  mit dem Hinweis „[System] Das Programm wurde neu gestartet. Lies das Blatt neu, bevor du weiterarbeitest.“
- Ein **offener Vorschlag** ist Teil des ungespeicherten Schemas. Regel: Vor „Speichern“ oder „Schliessen“ fragt das Programm
  „Vorschlag übernehmen oder verwerfen?“. So kommt nie ein halber Vorschlag ins `.ewf`.
- Ein Wechsel des Anbieters zwischen zwei Aufträgen geht schon heute (`Part::Opaque` wird übersprungen).
- Lange Gespräche: ab einer Grenze (z. B. 150k Token) **verdichtet** der Kern ältere Runden zu einer Zusammenfassung (später).

### 4.4 Migration

- `Memory::Reset` mit `reset_min` entfällt. Aufträge werden nicht mehr geleert, nur noch als fertig abgelegt. Das Feld bleibt beim Lesen
  erlaubt und wird ignoriert (Store-Version 6).
- `Agent` bekommt `when` („Wann einsetzen“). Die mitgelieferten Agenten bekommen einen Standardsatz.
- `max_sessions` wird zu „gleichzeitige Unteraufträge dieses Agenten“.

## 5. Mehrere Agenten gleichzeitig: Architektur

### 5.1 Das Problem

Agenten zeichnen heute direkt ins geöffnete Schema. Der Vorschlag merkt sich einen **Schnappschuss des ganzen Schemas**. Verwerfen stellt
alles zurück, auch `main.ewm` mit seinen Zählern (die nie neu berechnet werden dürfen, nur ±1). Zwei Vorschläge gleichzeitig würden sich
beim Verwerfen gegenseitig löschen. Deshalb gibt es heute genau einen.

### 5.2 Lösung in zwei Stufen

**Stufe 1 (K3): Ein schreibender Auftrag zur Zeit, beliebig viele lesende, Helfer innerhalb des Auftrags.**

- Lesen, Planen, Prüfen, Datenblätter suchen, Rückfragen: **beliebig viele Aufträge gleichzeitig**.
- Schreiben: **ein Vorschlag zur Zeit** (wie heute). Ein zweiter Auftrag, der zeichnen will, plant und liest weiter und wartet beim ersten
  schreibenden Werkzeug mit dem Zustand **„wartet auf Schreibrecht“** (statt mit einer Fehlermeldung). Sobald der erste Vorschlag übernommen
  oder verworfen ist, macht er von selbst weiter.
- **Innerhalb eines Auftrags** zeichnen mehrere Helfer gleichzeitig in getrennten Bereichen in denselben Vorschlag. Das gab es in egui
  (`parallel.rs`, `swarm.rs`, archiviert in `archiv/msedit-2026-11-26/`). Es wird in den Kern portiert. Die Bereiche dürfen sich nicht
  überschneiden, das prüft der Kern schon heute.
- Diese Stufe braucht **keine Änderung am Dateiformat** und keine neue Rückgängig-Logik.
- **Warum Stufe 1 lange reicht:** Mit Builder und Bausteinen (Teil B) dauert das Schreiben Sekunden, das Denken Minuten. Parallel laufen
  muss vor allem das Denken (Erfassen, Planen, Datenblätter), und das ist lesend. Mit dem Modus Automatisch sind die Vorschläge zudem kurz
  offen, also ist auch der Mensch nur kurz gesperrt.

**Stufe 2 (K5, nur wenn nötig): Vorschläge je Blatt, nach einem Spike.**

- Jeder schreibende Auftrag **reserviert Blätter** (aus seinem Plan oder beim ersten Schreiben). Zwei Aufträge auf verschiedenen Blättern
  schreiben gleichzeitig, jeder mit eigenem grünem Vorschlag.
- Dafür braucht es einen Schnappschuss **je Blatt** statt des ganzen Schemas und für `main.ewm` eine **Liste der ±1-Änderungen** je Vorschlag.
  Verwerfen nimmt dann nur die eigenen Änderungen zurück.
- Risiko: die Zähler in `main.ewm` (Kompatibilität ist oberstes Gebot). Deshalb zuerst ein Spike mit Korpus-Tests: zwei Vorschläge,
  einer verworfen, Byte-Vergleich mit dem Ergebnis „nur der andere“.

### 5.3 Werkzeuge des Leiters für Unteraufträge

| Werkzeug | neu? | Zweck |
|---|---|---|
| `make_plan`, `plan_step` | besteht | Plan, künftig mit Blatt und Agent je Schritt |
| `ask_user {frage, optionen, mehrfach}` | neu | Rückfrage-Karte |
| `run_agent {agent, auftrag, blätter?, bereich?}` | neu | Agenten als Unterauftrag starten (lesend parallel, schreibend im eigenen Bereich) |
| `delegate` | Port aus egui | mehrere gleichartige Teile auf 2–4 Helfer verteilen |
| `wait_agents` | neu | auf Unteraufträge warten, Berichte und Befunde des Prüf-Tors bekommen |

Die Zeichen-Werkzeuge stehen in Teil B (Abschnitt 9.5).

## 6. Was gleich bleibt

- KI-Spalte rechts, immer sichtbar, Agentenwahl oben. Eigenschaften oben wie heute.
- Grüner Vorschlag, Prüf-Tor, Übernehmen als ein Rückgängig-Schritt, gesperrte Objekte fasst kein Agent an.
- Agentenverwaltung (Fenster „Agenten“), nur mit dem neuen Feld „Wann einsetzen“.
- Look: Designsystem „Leitwarte“, KI-Farbe nur für Vorschlag und Hauptknopf, Status über Form und Text, feste Höhen (13"-Test 1280×800).

## 7. Etappen Teil A

| Etappe | Inhalt | fertig, wenn |
|---|---|---|
| **K1 Aufträge bleiben** | Datenmodell Auftrag (mehrere je Agent), Ablage und Laden, Ansicht „Aufträge“ in der Spalte (Gruppen, Suche, Umbenennen, Löschen, Anheften), „+“ statt „Neues Gespräch“, Agentenwahl zeigt den letzten Auftrag des Agenten, kein automatisches Leeren mehr, Fortsetzen nach Neustart, Rückfrage vor Speichern bei offenem Vorschlag | Auftrag anlegen, Programm schliessen, öffnen: Auftrag steht in der Liste, Verlauf ist da, „Fortsetzen“ arbeitet weiter. Kern-Tests für Speichern, Laden und Migration. |
| **K2 Verlauf und Modi** | Schritte zuklappbar, Plan angeheftet (mit Blatt je Schritt), Rückfrage-Karte (`ask_user`), Bericht-Karte, Warteschlange, Esc stoppt, Auswahl-Chip, `@` und `/`, vier Modi mit Umschalt+Tab, Plan-Karte, Einstellungen › KI › Aufträge, Kostengrenze | Planen zeigt eine Plan-Karte, „Ausführen“ zeichnet danach. Ein Plan über zwei Blätter hält im Modus Mit Freigabe an. Automatisch übernimmt bei bestandenem Tor. Eine Rückfrage erscheint unter „Braucht dich“. 13"-Bilder ohne Springen. |
| **K3 Unteraufträge** | `when` je Agent, `run_agent`, Port von `delegate`/Helfern, `wait_agents`, Unteraufträge im Verlauf und als eigene Aufträge, Zustand „wartet auf Schreibrecht“ | Ein Auftrag an den Leiter läuft mit 2 Unteraufträgen durch, das Prüf-Tor ist bestanden, die Kosten liegen unter der Grenze. Ein zweiter zeichnender Auftrag wartet statt Fehler. |
| **K4 Leitstand** | Reiter „Aufträge“ unten (Tabelle mit Baum, Werkzeugleiste), „n warten“ in der Titelleiste, Windows-Benachrichtigung, Tagessumme und Tagesgrenze | Drei Aufträge gleichzeitig führen, ohne die KI-Spalte zu wechseln. |
| **K5 Parallel auf Blättern** | nur wenn Stufe 1 nicht reicht: Spike Schnappschuss je Blatt + ±1-Liste für `main.ewm`, danach Blatt-Reservierung | Zwei Aufträge auf verschiedenen Blättern, einer verworfen: Ergebnis byte-gleich mit „nur der andere“. |

### 7a Stand K1 (26.11.2026): umgesetzt

- Kern `crates/mscore/src/ai/tasks.rs`: Aufträge mit dauerhafter id (Millisekunden), Ablage `%APPDATA%\SchemaGPTuftraege\<schema>-<prüfsumme>\`
  (`index.json` + `<id>.json`, atomar), gespeichert vom Kern-Thread nach jeder sichtbaren Änderung, nur was sich geändert hat (Fingerabdruck),
  leere Aufträge nie. Liste aus dem Index, ein Auftrag wird erst beim Öffnen geladen. Lief er beim Schliessen, ist er „unterbrochen“;
  „Fortsetzen“ schickt dem Modell einen Hinweis und hängt an eine offene Nutzer-Nachricht an (Rollen wechseln sich ab).
- Agentenwahl zeigt den jüngsten Auftrag des Agenten im Schema, „+“ legt einen neuen an (ein leerer wird wiederverwendet), Umbenennen
  (Doppelklick auf den Titel oder Rechtsklick in der Liste), Anheften, Löschen mit Bestätigung. Titel aus der ersten Zeile, bis 60 Zeichen
  an einer Wortgrenze. „Speichern unter“ zieht den Ordner mit.
- Automatisches Leeren entfällt (`ai_expire` gelöscht, `Memory`/`reset_min` werden nur noch gelesen); die Agentenverwaltung zeigt statt
  „Gedächtnis“ einen Hinweis auf die Liste.
- Oberfläche: `desktop/src/ai/TaskList.tsx` (Gruppen Braucht dich, Läuft, Angeheftet, Heute, Früher; Suche; Filter nach Agent),
  neuer Kopf der Spalte in `shell/Chat.tsx`, Strg+Umschalt+A.
- Offener Vorschlag beim Speichern: Speichern ist bei offenem Vorschlag schon gesperrt („Erst den Vorschlag der KI übernehmen oder
  verwerfen“), es kommt also nie ein halber Vorschlag ins `.ewf`. **Gefunden, nicht behoben:** der Schliessen-Knopf des Fensters fragt
  überhaupt nicht nach Ungespeichertem (Altbestand, betrifft nicht nur die KI).
- Tests: `tests/ai_tasks.rs` (Neustart und Weiterfragen mit dem ganzen Gespräch, Unterbrechung und Fortsetzen, neu/umbenennen/anheften/löschen,
  Ordnernamen, Titel), `agents_admin.rs` angepasst; 717 Tests grün, Clippy ohne Warnung. In der echten App mit Wegwerf-Profil geprüft:
  zwei Aufträge anlegen, Neustart, Liste mit „Angeheftet“/„Heute“, älteren Auftrag öffnen (Verlauf geladen). Nicht mit einem echten Modell
  geprüft; MSI nicht neu gebaut.

### 7b Stand K2 (26.11.2026): umgesetzt

- Kern `crates/mscore/src/ai/flow.rs`: Modus je Auftrag (`Mode`: Fragen, Planen, Mit Freigabe, Automatisch). Die Werkzeugliste bleibt
  gleich; in Fragen/Planen lehnt `run_tool` zeichnende Werkzeuge mit Begründung ab, der Modus steht im Kontext jeder Nachricht.
  Karten (`Card`): Rückfrage (`ask_user`), Plan zur Freigabe (`make_plan` im Modus Planen oder über mehrere Blätter), Kostengrenze.
  Eine Karte hält die Schleife an; Ergebnisse anderer Werkzeuge derselben Runde warten in `held` und gehen mit der Antwort zurück.
  Antwort über Knöpfe (`ai_answer`) oder das Eingabefeld (Text = Antwort bzw. Planänderung). Offene Karten überleben einen Neustart.
- Warteschlange: Senden während der Arbeit stellt hinten an (höchstens 5), nach der Antwort geht die nächste hinaus; Chips mit ×
  oder Klick zurück ins Eingabefeld. Esc in der Eingabe hält den Agenten an.
- Automatisch: bei bestandenem Prüf-Tor übernimmt `finish_task` selbst (ein Rückgängig-Schritt, Hinweis im Verlauf).
- Kostengrenze je Auftrag (Vorgabe aus den Einstellungen, im Modus-Menü änderbar); „Weiter“ verdoppelt sie.
- `make_plan` nimmt je Schritt das Blatt; der Plan steht angeheftet (24 px, aufklappbar) statt als Chat-Nachricht.
- Einstellungen › KI: Standardmodus, „Plan ab mehr als einem Blatt freigeben“, „Automatisch erlauben“, Kostengrenze.
- Oberfläche `desktop/src/ai/Cards.tsx`: Plan-Leiste, zuklappbare Schritte (Warnungen bleiben offen), Karten, Modus-Menü, Vorschläge
  für `/` (neu, aufträge, kosten, Modi) und `@` (Blätter). Auswahl im Blatt als Chip (× hebt sie auf). Statuszeile: Kosten vor Modell.
- Tests `tests/ai_flow.rs` (8, gegen einen Test-Server): Rückfrage und Antwort, gesperrte Werkzeuge, Plan freigeben/verwerfen, Plan über
  zwei Blätter, Kostengrenze, Warteschlange, Automatisch übernimmt, Rückfrage über Neustart. Live in der App: Umschalt+Tab durch alle
  Modi (echter Kern), Vorschläge, Karten-Darstellung (mit eingespieltem Zustandsbild), Reiter Einstellungen › KI.
- **Nicht gemacht:** Bericht-Karte (der Bericht bleibt eine normale Antwort), `@-M1`/`@=H12` (nur `@Blatt`), Tagesgrenze (kommt mit K4).
  Nicht mit einem echten Modell geprüft; MSI nicht neu gebaut.

### 7c Stand K3 (26.11.2026): umgesetzt

- Ein Werkzeug statt drei: `run_agents {tasks: [{agent, task, area?, page?}]}` (1–4) deckt `run_agent`, `wait_agents` und das alte
  `delegate` ab. Der Auftraggeber hält an (Karte „wartet auf Unteraufträge“, „Alle anhalten“), bis alle fertig sind, und bekommt ihre
  Berichte, Probleme und die neuen Befunde des Prüf-Tors (`gate_findings`) als Ergebnis (`crates/mscore/src/ai/team.rs`).
- Recht „Unteraufträge an andere Agenten vergeben“ (`Perms::delegate`, Leiter hat es) und Feld „Wann einsetzen“ (`Agent::when`) in der
  Agentenverwaltung; der Systemprompt des Leiters listet die Agenten damit. Store-Version 8 (Leiter-Anweisung nur ersetzt, wenn unverändert).
- Unteraufträge sind Aufträge mit `parent`: eingerückt in der Liste und im Verlauf des Auftraggebers (Klick öffnet), im Unterauftrag
  „↑ Unterauftrag von …“ und keine Eingabe (geschrieben wird dem Auftraggeber). Sie schreiben in den Vorschlag des Auftraggebers
  (`owner_of`), fragen nicht nach, Pläne brauchen keine Freigabe. Mit Bereich: nur lesen und hinzufügen, nur im Bereich (Helfer-Rolle wie
  in egui); zeichnen mehrere zugleich, braucht jeder einen eigenen, nicht überlappenden Bereich im Zeichenrahmen.
- Kostengrenze zählt die Unteraufträge mit (`tree_cost`); ein Unterauftrag hält an der Grenze seines Auftraggebers an.
- Schreibrecht: Trifft ein Auftrag auf den offenen Vorschlag eines anderen, wartet er (Karte „wartet auf Schreibrecht“, „Nicht warten“);
  die restlichen Aufrufe seiner Antwort laufen nach Übernehmen oder Verwerfen von selbst weiter (`release_write_waiters`).
- Neustart: Wartete ein Auftrag auf Unteraufträge oder Schreibrecht, bekommen die offenen Aufrufe ein Ergebnis und er ist unterbrochen.
- Tests `tests/ai_team.rs` (5): Leiter mit Standard und Prüfer als Unteraufträgen bis zum Bericht, Prüfungen vor dem Start, Bereich und
  gemeinsamer Vorschlag, Warten auf Schreibrecht und Abbrechen, Neustart; Modultest der Bereichsprüfung. 767 Tests grün. Darstellung in
  der App mit eingespieltem Zustandsbild geprüft; nicht mit einem echten Modell.

### 7d Stand K4 (27.11.2026): umgesetzt

- Reiter **„Aufträge“** im unteren Bereich, in allen Arbeitsbereichen (`desktop/src/ai/Leitstand.tsx`): Tabelle Auftrag · Agent · Modus ·
  Zustand · Blätter · Schritte · Kosten · Zeit, Unteraufträge eingeklappt/aufgeklappt darunter (├/└). Reihenfolge: braucht dich, läuft
  (auch „wartet auf Unteraufträge/Schreibrecht“), dann zuletzt geändert. Werkzeugleiste Öffnen · Anhalten · Übernehmen · Verwerfen ·
  Filtern; Übernehmen/Verwerfen nur, wenn der gewählte Auftrag (oder sein Auftraggeber) den offenen Vorschlag hat. Doppelklick oder Enter
  öffnet in der KI-Spalte (öffnet sie, falls zu). Die Tagessumme steht rechts in derselben Leiste statt in einer Fusszeile: der untere
  Bereich ist niedrig, jede Zeile zählt. Zähler am Reiter = Aufträge, die dich brauchen.
- `TaskSummary` hat dafür `mode`, `steps` (erledigt/gesamt) und `pages` („12“, „3–8“, „3, 7, 12“); ältere `index.json` lesen sich weiter.
- **Titelleiste**: „2 warten“ als Text (Rahmen, kein Farbpunkt), nur wenn Aufträge dich brauchen (Vorschlag, Rückfrage, Plan, Grenze;
  nicht „wartet auf Unteraufträge“). Klick öffnet die KI-Spalte mit der Liste. Die Liste in der Spalte zählt „wartet auf …“ jetzt
  unter „Läuft“ statt unter „Braucht dich“.
- **Benachrichtigung**: wird ein Auftrag fertig oder braucht er dich und ist das Fenster nicht vorne, kommt eine Windows-Meldung
  (`tauri-plugin-notification`, Befehl `ai_notify`), dazu blinkt das Taskleistensymbol. Mehrere auf einmal: eine Meldung. Nur
  Aufträge, keine Unteraufträge. Abschaltbar unter Einstellungen › KI › Melden.
- **Tagessumme und Tagesgrenze** (`crates/mscore/src/ai/day.rs`): Zähler über alle Aufträge und Schemas in
  `%APPDATA%\SchemaGPT\auftraege\heute.json`, Tag ab Mitternacht Ortszeit (die Oberfläche meldet den Versatz, `ai_set_clock`).
  Einstellung „Grenze je Tag“ (Standard leer). Bei Erreichen hält der laufende Auftrag mit der Karte „Tagesgrenze erreicht“ an
  („Heute weiter bis …“ verdoppelt nur für heute, die Einstellung bleibt), Unteraufträge halten ohne Karte an, neue Nachrichten werden
  mit Hinweis abgelehnt.
- Tests `tests/ai_day.rs` (4): Kurzform der Blätter, Tagesgrenze mit Karte, Anheben und Ablehnen, Speichern und neuer Tag, neue Felder
  der Liste. 790 Tests grün, Clippy sauber. Darstellung in der App mit eingespieltem Zustandsbild geprüft, Benachrichtigung einmal echt
  ausgelöst; nicht mit einem echten Modell.
- Nicht gemacht: Klick auf die Windows-Meldung öffnet den Auftrag nicht (das Plugin kann das unter Windows nicht); Spalte „Zeit“ zeigt
  die letzte Änderung, nicht die Laufzeit.

Vor K1 und K2: **graue Wireframes** der beiden Spalten-Ansichten, des Modus-Menüs und des Leitstands (HTML, 1280×800), wie in UX-Schritt 4.

## 8. Entscheide des Nutzers (26.11.2026)

| Frage | Antwort | Folge |
|---|---|---|
| Eingang über den Leiter oder Agentenwahl? | **Agentenwahl wie heute** | Agentenwahl bleibt oben. Sie zeigt den letzten Auftrag des Agenten. Der Leiter ist einer von mehreren und darf Unteraufträge vergeben (3.2). `@Agent` entfällt, `@` dient nur noch für Bezüge. |
| Ort der Auftragsliste | **„was am sinnvollsten ist“** | Zweite Ansicht in der KI-Spalte (immer erreichbar, kein neuer Andockort) und Leitstand unten (volle Breite für viele Agenten). |
| Aufbewahrung | **nur lokal** | `%APPDATA%\SchemaGPT\auftraege\` (4.2). |
| Standardmodus | **passt** (Planen ab mehr als einem Blatt) | Einstellung „Plan freigeben, wenn der Plan mehr als ein Blatt betrifft“, Standard an (3.3). |
| Automatisch übernehmen, Kostengrenze | **einstellbar wie in VS Code** | Vier Modi wie in Claude Code, im Eingabefeld und mit Umschalt+Tab wählbar. Standardwerte und Grenzen in Einstellungen › KI › Aufträge (3.3, 3.7). |

---

# Teil B: Effizient und nach Firmenstandard zeichnen

## 9. Aufbau

### 9.1 Befund

| Befund | Ort | Wirkung |
|---|---|---|
| **Die Agenten kennen den Firmenstandard im neuen Kern nicht.** `runner.rs` übergibt den Werkzeugen `standard: None`. `check_standard` und `fix_standard` melden „Kein Firmenstandard eingerichtet“. Das Prüf-Tor prüft den Standard nicht. `place_field_feeder` nimmt die eingebauten Bänder statt der Firmenbänder. Laden könnte der Kern ihn (`check/standard.rs::std_load`). | `runner.rs:401` | **Der Agent „Standard“ kann heute nichts.** Vorschläge können den Standard verletzen und trotzdem übernommen werden. |
| **Die KI zeichnet fast nur mit Einzelwerkzeugen** (`place_symbol`, `draw_wire`, `add_text`, `set_device_tag` …). Der einzige Baustein als Werkzeug ist `place_field_feeder`. Pakete, Netz, Makros, Typicals, Nummerieren, Verbinden und Ordnen sind Befehle für Menschen. | `prompt.rs`, `agent_tools.rs` | Viele Runden, hohe Kosten, und das Ergebnis schwankt von Lauf zu Lauf. |
| **Der Kennzeichner nummeriert Gerät für Gerät** über `set_device_tag`, obwohl es `proj.number`, `term.number` und `cable.number` gibt. | Agent 3 | langsam und fehleranfällig |
| **`get_page` liefert das ganze Blatt** (rund 64k Token). | `agent_tools.rs` | teuer, schon bei kleinen Aufträgen |
| **Elektro-Typicals mit Platzhaltern gibt es noch nicht** (F5). `msproject::typical` kennt nur Prinzip-Typicals (Heizgruppe gemischt, Lüftung, Kessel mit Speicher). | `typical.rs` | Für das Elektroschema fehlt der wichtigste Baustein. |
| **Schemabuilder und `build_schema` gibt es noch nicht** (F6). | – | Die KI muss die Geometrie selbst bestimmen. |

### 9.2 Grundsatz: Die KI entscheidet, was wohin kommt. Wie es aussieht, bestimmt der Standard.

Das steht so schon in `prompt-agenten-plan.md` („KI plant, Werkzeuge zeichnen, Prüfungen entscheiden“). Hier wird es zu einem festen
Ablauf in fünf Schichten:

```
 Eingaben        Beschreibung · Anlagenliste (Excel) · Prinzipschema · Datenblätter (PDF) · Funktionsbeschrieb
     │           KI liest, parallel je Dokument oder Anlage, nur lesend
     ▼
 Schemaplan      Anlage → Aggregate → je Aggregat: Typical + Parameter + SPS-Kanal → Blätter und Pfade
     │           Mensch gibt frei (Plan-Karte als Tabelle, Modus Planen)
     ▼
 Builder         Blattvorlage mit Pfaden → Typicals in die Pfade → anschliessen → Nummern, Verweise, Kanaltexte
     │           ohne KI, deterministisch, in Sekunden; gleicher Plan = gleiches Blatt
     ▼
 Prüf-Tor        Konsistenz · Verbindungen · Firmenstandard; Korrigierbares korrigiert der Builder selbst
     │
     ▼
 Feinarbeit      nur was kein Baustein kann: KI mit Einzelwerkzeugen, beschränkt auf einen Bereich
```

**Der Firmenstandard steckt in drei Dingen, nicht im Prompt:**

1. **Standard-Paket** (gibt es, F2): Bänder, Textstile, Symbolstil (Kasten-Bibliothek), Kennzeichnung, Prüfregeln.
2. **Typical-Bibliothek Elektro** (neu): je Aggregattyp ein geprüfter Baustein im Firmenstil, mit Platzhaltern und Wahlteilen.
3. **Blattvorlagen mit Pfaden** (neu): wohin die Typicals kommen, wie viele Pfade ein Blatt hat und wo die Bänder liegen.

Die Qualität des Ergebnisses hängt dann an diesen drei Dingen. Sie werden einmal sorgfältig gemacht und gelten in jedem Projekt. Die KI muss
den Standard nicht kennen, sie wählt nur aus. Das macht das Ergebnis reproduzierbar, prüfbar und billig.

### 9.3 Schemaplan

Der Plan ist **Daten**, nicht Text. Die KI füllt ihn, der Mensch prüft ihn, der Builder zeichnet ihn.

```json
{
  "anlage": "=H12 Heizgruppe 1",
  "blaetter": [{ "vorlage": "Feldabgänge 8 Pfade", "titel": "Heizgruppe 1 Feld" }],
  "aggregate": [
    { "aks": "PU001", "name": "Vorlaufpumpe",  "typical": "Pumpe 1~ Freigabe/Betrieb/Störung", "param": { "leistung": "0,12 kW" }, "kanal": "auto" },
    { "aks": "TT001", "name": "Vorlauffühler", "typical": "Fühler 2-Leiter passiv",            "param": { "typ": "Ni1000" },      "kanal": "auto" },
    { "aks": "MV001", "name": "Mischventil",   "typical": "Stellantrieb 0–10 V",               "param": {},                       "kanal": "auto" }
  ],
  "offen": ["Pumpe 1~ nach Firmenvorgabe angenommen"]
}
```

- **Plan-Karte als Tabelle** (Modus Planen, Abschnitt 3.3): Aggregat · Typical · Parameter · Blatt/Pfad · Kanal · offen. „Ausführen“ ruft den
  Builder. Ändern geht zuerst per Nachricht an den Agenten, später direkt in der Zelle.
- **Fehlende Angaben:** Gibt es eine Vorgabe im Firmenstandard oder im Katalogtyp, nimmt der Agent sie und schreibt sie unter „offen“. Nur wenn
  es keine Vorgabe gibt, stellt er eine Rückfrage (`ask_user`). So fragt er wenig und rät nie still.
- **Der Plan wird im Anlagenmodell gespeichert** (Sidecar `plant`, Anker ist die AKS). Ein zweiter Lauf („noch ein Rücklauffühler“) zeichnet
  nur die Differenz. Handarbeit bleibt, wie in F6 vorgesehen.

### 9.4 Builder

- Eingang: Schemaplan, Standard, Typicals, Blattvorlagen. Ergebnis: **ein** grüner Vorschlag.
- Ablauf: Blätter aus der Vorlage anlegen → freie Pfade belegen, von links nach rechts, bei vollem Blatt Umbruch auf ein neues → je Aggregat
  das Typical einsetzen (Platzhalter füllen, Wahlteile) → an Schienen und SPS-Kanal anschliessen → Kennzeichen, Klemmen, Kabel und Adern
  nummerieren → Querverweise und Kanaltexte aus der AKS → Standard-Korrekturen → Prüf-Tor.
- Er nutzt, was es schon gibt: `feldabgang` (Bänder, Klemmenlinie), `kits` (Pakete unter den Schienen), `insert.net`, `typical::place`
  (Prinzip), Nummerieren aus `docs/terms.rs`, `autoconnect`, `arrange`, `standard::apply_fixes`.
- Testbar ohne Modell: gleicher Plan ergibt das gleiche Blatt (Korpus-Test), danach 0 neue Befunde.

### 9.5 Werkzeuge der KI neu ordnen

| Stufe | Werkzeuge | wofür |
|---|---|---|
| **Lesen, günstig** | `page_summary` (neu: Geräte, Pfade, freie Pfade, offene Enden, Befunde; Ziel rund 2k Token), `get_page {bereich, filter}` (Ausschnitt), `list_typicals`, `list_field_devices`, `get_standard` (Bänder und Regeln kurz) | statt jedes Mal das ganze Blatt |
| **Planen** | `make_schema_plan`, `update_schema_plan`, `ask_user`, `make_plan`/`plan_step` | Schemaplan und Ablauf |
| **Bauen** | `build_schema {plan}` → Vorschlag; `place_typical {typical, param, blatt, pfad}`; `place_field_feeder`; `run_command {id, arg}` | wenige Aufrufe statt hunderte |
| **Feinarbeit** | `place_symbol`, `draw_wire`, `add_text`, `move_objects` … nur in einem Bereich | Ausnahmen, Sonderschaltungen |
| **Prüfen** | `check_consistency`, `check_standard`, `fix_standard` | vor jedem Bericht |

- **`run_command`** öffnet der KI das Befehlsregister (Entscheid E5: „Menüband, Kontextmenü, Strg+K, Befehlszeile, Tasten und KI rufen
  dieselben Befehle auf“), aber nur mit einer Liste erlaubter Befehle: Nummerieren, Pakete, Netz, Verbinden, Geräte und Leitungen ordnen,
  Standard korrigieren. Der Befehl läuft mit `AiOrigin` (Pfadschutz), und sein Rückgängig-Schritt geht im Vorschlag auf. Datei-, Export- und
  Löschbefehle sind nicht in der Liste.
- Welche Werkzeuge ein Auftrag bekommt, hängt von Agent und Modus ab. Im Modus Fragen gibt es nur die Stufe Lesen.

### 9.6 Die Agenten in diesem Ablauf

Die Agentenwahl bleibt (Entscheid 1). Die mitgelieferten Agenten bekommen klare Rollen entlang der Schichten:

| Agent | Schicht | Modellklasse | Werkzeuge |
|---|---|---|---|
| **Leiter** | Schemaplan und Builder | ausgewogen | Lesen, Planen, `build_schema`, `run_agent` |
| **Erfasser** (neu) | Eingaben → Schemaplan | ausgewogen, mit Internet und PDF | Lesen, Anhänge, Internet, Planentwurf; zeichnet nie |
| **Zeichner** | kleine Aufträge, Feinarbeit | schnell | `place_typical`, `place_field_feeder`, Einzelwerkzeuge |
| **Standard** | Prüfen und Korrigieren | schnell | `check_standard`, `fix_standard`, `run_command` (nur Standard) |
| **Kennzeichner** | Nummern | schnell | `run_command` (Nummerieren) statt `set_device_tag` Gerät für Gerät |
| Prüfer, Artikel, Listen | wie heute | wie heute | wie heute |

**So arbeiten mehrere Agenten zusammen:** Mehrere Erfasser lesen parallel (je Anlagenliste, Datenblatt oder Prinzipschema). Der Leiter führt
ihre Ergebnisse zu einem Schemaplan zusammen und zeigt die Plan-Karte. Nach der Freigabe zeichnet der Builder in Sekunden. Danach laufen
Standard und Prüf-Tor. Nur die Reste gehen an den Zeichner. Teuer und langsam ist nur das Lesen und Planen, und das läuft parallel.

### 9.7 Messen statt hoffen

- **Test-Prompts** (Plan A4): rund 10 typische Aufträge mit erwartetem Ergebnis (Aggregate, Klemmen, Kabel, 0 neue Befunde).
- Zwei Arten von Tests:
  - **Builder** ohne Modell: Schemaplan als Datei → Blatt → Vergleich. Läuft bei jedem Build.
  - **Planung** mit Modell: Prompt → Schemaplan → Vergleich mit dem erwarteten Plan. Läuft auf Knopfdruck und hält die Kosten fest.
- Ziel, das gemessen wird: eine Anlage mit 5–10 Aggregaten in unter 10 Werkzeugaufrufen, 0 neue Befunde, und die Kosten pro Anlage stehen im Bericht.

### 9.7a Stand Z0 (26.11.2026): umgesetzt

- `runner.rs` gibt den Werkzeugen den Firmenstandard aus dem Firmenordner (`std_load`, jetzt `pub(crate)`). Damit wirken `check_standard`,
  `fix_standard` und die Firmenbänder in `place_field_feeder`.
- Das Prüf-Tor (`gate_state`, `accept_proposal`) prüft den Standard mit. Der Hinweis im Chat nennt „Firmenstandard“, wenn einer eingerichtet ist.
- `get_page` hat `overview` (Geräte ohne Anschlüsse, Leitungen und Texte nur gezählt) und `area` [x0, y0, x1, y1] (nur was den Bereich
  berührt). Die Anweisungen sagen: bei vollen Blättern zuerst die Übersicht lesen, dann den Ausschnitt.
- Leiter: neue Standardanweisung ohne `delegate` (Store-Version 6; nur eine unveränderte alte Anweisung wird ersetzt).
- Tests: `crates/mscore/tests/ai_standard.rs` (ohne Standard eine Meldung; mit Standard Befunde; eine neue Leitung sperrt das Tor;
  `fix_standard` öffnet es; Übersicht weniger als halb so gross; Ausschnitt), Migrationstest in `agents.rs`. 705 Tests grün, Clippy ohne Warnung.
- Nicht live mit einem Modell geprüft. Wie viel `overview` und `area` in echten Aufträgen sparen, misst erst Z6.

Wireframes zu Teil A (grau, 1280×800, 5 Flächen): https://claude.ai/artifact/HvpjTrZVj7U4ecY1PM2oTU

### 9.7b Stand Z1 (26.11.2026): umgesetzt

- Werkzeug `run_command {id, handles?, target?, all?, start? …}` (Angaben getippt seit E3.3) (`crates/mscore/src/ai/commands.rs`) ruft Befehle des Registers auf (`commands::exec_arg`, wie
  Menü und Befehlszeile), nur aus `ALLOWED`: Nummerieren (`proj.number`, `term.number`, `cable.number`, `cable.wirenums`), `term.breaks`,
  `sheet.refresh`, `insert.net`, `insert.kit` (`Name@x`), `arr.connect`/`arr.wires`/`arr.devices`, `align.*`. Datei-, Export-, Lösch- und
  Einstellungsbefehle nicht.
- Läuft im Vorschlag des Auftrags (legt ihn an, `ToolCtx::ensure_proposal` ist jetzt öffentlich); die Sperre „erst Vorschlag übernehmen“
  gilt dabei nicht (`Workspace::ai_command`). Seine Rückgängig-Schritte gehen im Vorschlag auf (`fold_steps_since`): Übernehmen = ein
  Schritt, Verwerfen = alles zurück. Ändert ein Schritt Projektdaten neben dem Schema (`mark_side`), wird er sofort zurückgenommen.
  Läuft auf dem Blatt des Auftrags mit der Auswahl aus `handles`, mit `AiOrigin` (Pfadschutz); danach ist die Auswahl leer. Schlägt der
  Befehl fehl, wird ein eben dafür angelegter Vorschlag still zurückgesetzt (sperrt den Nutzer nicht).
- Das Prüf-Tor gilt auch für Befehle (Test: ein Paket mit neuen Schienen ohne Gegenstück sperrt das Übernehmen).
- Rechte: wer zeichnen darf, bekommt alle; wer nur Kennzeichen ändern darf (Kennzeichner), nur die Nummer-Befehle und darf dafür im Modus
  Mit Freigabe arbeiten. Kennzeichner-Anweisung nutzt die Befehle (Store-Version 7, nur unveränderte Anweisung ersetzt). Systemprompt
  zeichnender Agenten nennt die Befehle.
- Bekannt: `cable.wirenums` merkt sich Vorsatz/Start im Sidecar ohne Rückgängig (wie bei Handbedienung).
- Tests `tests/ai_commands.rs` (Vorschlag, Verwerfen, Tor, ein Schritt, Freigabeliste, Rechte, fremder Vorschlag, Fehlschlag) und
  Modultest `ai::commands` (Projektdaten werden zurückgenommen); 761 Tests grün. Nicht mit einem echten Modell geprüft.

### 9.8 Etappen Teil B

| Etappe | Inhalt | fertig, wenn |
|---|---|---|
| **Z0 Standard anschliessen** | Standard an Agenten-Werkzeuge und Prüf-Tor (`standard: None` beheben), Firmenbänder im Feldabgang, `page_summary` und `get_page` mit Ausschnitt, Anweisung des Leiters ohne `delegate` bis K3 | Agent „Standard“ prüft und korrigiert im neuen Kern. Das Tor sperrt bei neuen Standard-Befunden. Ein kleiner Auftrag kostet messbar weniger. |
| **Z1 Befehle als Werkzeuge** | `run_command` mit Liste erlaubter Befehle, Rückgängig-Schritt im Vorschlag, `AiOrigin`; Kennzeichner und Standard nutzen ihn | Kennzeichner nummeriert ein Blatt mit einem Aufruf. |
| **Z2 Elektro-Typicals** (F5) | Format: Ausschnitt `.ewd` + Beschreibung (Platzhalter `{BMK}`, `{AKS}`, `{Kanal}`, `{Leistung}`, Wahlteile, Anschlusspunkte zu Schiene und SPS-Kanal, Datenpunkte); „Auswahl als Typical speichern“; `place_typical`; die ersten 5 Typicals | Ein Typical eingesetzt ergibt 0 Befunde im Standard und die richtigen Datenpunkte. |
| **Z3 Blattvorlagen mit Pfaden** | Vorlage mit Pfadraster und Bändern, freie Pfade erkennen, Umbruch auf neues Blatt | Der Builder findet den nächsten freien Pfad auf bestehenden Blättern. |
| **Z4 Schemaplan und Builder** (F6) | Planformat, `make_schema_plan`, `build_schema`, Plan-Karte als Tabelle, zweiter Lauf zeichnet nur die Differenz | Test-Prompt „Heizgruppe gemischt“ → Plan → Builder → 0 neue Befunde, unter 10 Werkzeugaufrufe. |
| **Z5 Erfasser** | Agent Erfasser: Anlagenliste (Excel/CSV, Leser gibt es), Datenblatt-PDF, Prinzipschema → Schemaplan | Eine Anlagenliste mit 3 Anlagen wird zu 3 Plänen. |
| **Z6 Bewertung** (A4) | Test-Prompts, Builder-Tests im Build, Planungstests auf Knopfdruck | Bericht mit Treffern, Befunden und Kosten je Prompt. |

## 10. Gesamtreihenfolge

| # | Etappe | Warum jetzt |
|---|---|---|
| 1 | **Z0** Standard anschliessen | klein, behebt einen Fehler: ohne ihn kann heute kein Agent nach Firmenstandard zeichnen |
| 2 | **K1** Aufträge bleiben | der grösste Ärger heute, Fundament für alles Weitere |
| 3 | **K2** Verlauf und Modi + **Z1** Befehle als Werkzeuge | Plan-Karte und Modi sind die Bedienung des Builders. Z1 macht die Agenten sofort schneller. |
| 4 | **Z2** Typicals + **Z3** Blattvorlagen | grösster Hebel für die Qualität; braucht Angaben vom Nutzer (Abschnitt 11) |
| 5 | **Z4** Schemaplan und Builder + **K3** Unteraufträge | „Ingenieure führen Agenten“: Erfasser parallel, Leiter plant, Builder zeichnet |
| 6 | **K4** Leitstand, **Z5** Erfasser, **Z6** Bewertung | viele Aufträge gleichzeitig, Eingaben aus Dokumenten, Qualität messen |
| – | **K5** parallel auf Blättern | nur wenn Stufe 1 in der Praxis nicht reicht |

Vor K1/K2 die grauen Wireframes (Abschnitt 7).

## 11. Offene Fragen an den Nutzer (für Z2 und Z3)

1. **Typicals:** Welche 5 Schaltungen zeichnet ihr am häufigsten? (z. B. Pumpe 1~ mit Freigabe, Betrieb und Störung; Pumpe 3~ mit FU;
   Mischventil 0–10 V; Fühler passiv; Klappe auf/zu)
2. **Vorlage:** Gibt es ein bestehendes, sauberes Schema (`.ewf`), aus dem wir die ersten Typicals ausschneiden können
   („Auswahl als Typical speichern“)?
3. **Blattvorlage:** Wie viele Pfade hat bei euch ein Blatt mit Feldabgängen, und kommen Steuerung und Feldabgänge auf dasselbe Blatt?
