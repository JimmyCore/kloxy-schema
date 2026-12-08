---
status: archived
summary: Schematic by prompt with several agents (lead, check gate, field feeder); superseded by the agent concept and the engine interface.
---

# kloxy.ai: Schema per Prompt, sauber und mit mehreren Agenten

Stand 24.11.2026. Entscheide des Nutzers am selben Tag: **keine 3D-Vorschau, keine Datenschicht** (Offerte, Lieferschein usw. werden nicht eingelesen). **Das Schema entsteht per Prompt.** Baut auf `firmenstandard-builder-plan.md` (Standard, Kasten-Bibliothek, Feldabgang, Schemabuilder F6) und den bestehenden Agenten (`msedit/src/ai/`, Schwarm, parallele Helfer) auf.

## 0. Ziel

Der Zeichner beschreibt, was er braucht („Fussbodenheizung Gruppe 1 mit Vorlaufpumpe 1~, Vorlauffühler, Mischventil 0–10 V, Saia-Karte, Klemmen im Schrank +ZS1“). kloxy.ai zeichnet daraus ein Schema, das dem Firmenstandard entspricht, ohne offene Leitungen, mit Klemmen, Kabeln und Kennzeichen. Der Zeichner prüft den grünen Vorschlag und übernimmt ihn.

## 1. Grundsatz: KI plant, Werkzeuge zeichnen, Prüfungen entscheiden

| Schicht | Wer | Was |
|---|---|---|
| Verstehen und planen | KI (Leiter) | Prompt → Plan: Aggregate, Geräte, Typical je Gerät, Blätter, Pfade |
| Zeichnen | deterministische Werkzeuge | Bausteine (Feldabgang, Pakete, Netze, Typicals), Schemabuilder, Kasten-Bibliothek |
| Prüfen | Prüfungen ohne KI | Verbindungen, Firmenstandard, Texte, Feldabgänge, Kennzeichnung |
| Entscheiden | Zeichner | grüner Vorschlag, Übernehmen nur ohne neue Fehler |

Die KI zeichnet keine einzelnen Linien, wenn ein Baustein es kann. Ein Baustein trifft immer die Bänder, das Raster und den Stil. Die KI wählt nur, welcher Baustein wohin kommt.

## 2. Agenten

| Agent | Aufgabe | Werkzeuge |
|---|---|---|
| **Leiter** (neu) | zerlegt den Prompt in einen Plan, verteilt an die Helfer, wartet auf das Prüf-Tor, fasst zusammen, fragt nach, wenn etwas fehlt (z.B. 1~ oder 3~) | Plan, Status, Befunde lesen |
| **Aufbau** (neu) | setzt Bausteine nach dem Plan: Feldabgang, Pakete, Netz, Typicals; legt Blätter an | `feldabgang`, `kits`, `add_page`, Schemabuilder (F6) |
| **Schrank** (neu) | ordnet die Geräte im Schrank, rechnet die Schrank-Ansicht nach | Schrank bearbeiten, Schrank neu rechnen |
| **Standard** (neu) | lässt „Standard prüfen“ laufen und korrigiert, was korrigierbar ist | Standard prüfen und korrigieren |
| Zeichner, Prüfer, Kennzeichner, Artikel, Listen | bestehend | bestehend |

### Ablauf eines Prompts

1. Der Leiter schreibt einen Plan und zeigt ihn als Liste („3 Blätter: Leistung, Steuerung, Feldabgänge; Pumpe -M1 1~, Fühler -B1 …“). Fehlt eine Angabe, fragt er einmal, statt zu raten.
2. Die Helfer arbeiten parallel in getrennten Bereichen (gibt es: Bereiche ohne Überschneidung). Alles landet in einem gemeinsamen grünen Vorschlag.
3. **Prüf-Tor:** Verbindungen, Firmenstandard, Texte. Neue Fehler gehen an den zuständigen Helfer zurück, höchstens zwei Runden. Was danach noch offen ist, steht im Bericht.
4. Bericht an den Zeichner: was gezeichnet wurde, was offen ist, was es gekostet hat. Übernehmen ist ein Rückgängig-Schritt.

### Regeln

- Bestehende Teile werden nur ergänzt, nie neu gezeichnet. Ein zweiter Prompt („noch ein Fühler“) ändert nur die Differenz.
- Von Hand geänderte Texte und gesperrte Objekte fasst kein Agent an.
- Kosten je Auftrag sichtbar, Obergrenze einstellbar. Günstiges Modell für Helfer, starkes für den Leiter.

## 3. Was dafür fehlt

| Teil | Stand | fehlt |
|---|---|---|
| Bausteine als Agenten-Werkzeuge | Feldabgang, Pakete, Netz gibt es als Befehle | als Werkzeuge mit Parametern (Gerät, Pfad, Klemmenlinie) für die Agenten freigeben |
| Typicals | Firmenmakros als `.ewd` | Typical mit Platzhaltern und Wahlteilen (F5), als Werkzeug |
| Schemabuilder | geplant (F6) | Plan-Format, das der Leiter füllt, und Zeichnen daraus |
| Prüf-Tor | Prüfungen vorhanden, Vorschlag mit Schnappschuss vorhanden | Tor vor dem Übernehmen, Rückgabe der Befunde an den Helfer |
| Leiter | Schwarm und `delegate` vorhanden | Plan-Schritt, Rückfrage, Bericht |
| Bewertung | – | Test-Prompts mit erwartetem Ergebnis (Geräte, Klemmen, 0 Befunde), automatisch gegen das Beispielschema |

## 3a. Stand A1 und A2 (24.11.2026)

**A1 gebaut: Feldabgang als Agenten-Werkzeug.**
- `list_field_devices`: Feldgeräte mit Anschlüssen (Abstand von der linken Ader) und den Bändern des Standards.
- `place_field_feeder {device, x, y}`: setzt Leitungen, Klemmen (setzen die Leiste fort, nummeriert), Kabel (Adern 1…n) und Gerät in die Bänder, im 10-pt-Raster vom Nullpunkt, Klemmenlinie rastet auf eine vorhandene Reihe ein. Liefert Klemmenlinie, Klemmen, Kabel- und Gerätekennzeichen und je Ader x und `stub_top_y` (hier endet die Leitung, dort schliesst der Agent mit `draw_wire` an).
- Menü-Werkzeug (Strg+K) und Agenten-Werkzeug nutzen denselben Code (`msproject::feldabgang::resolve/place`).
- Der Zeichner-Agent bekommt die Anweisung, Abgänge damit zu setzen (nur wenn er noch die alte Standardanweisung hat).
- Nicht als Werkzeug: Pakete unter den Schienen und Netz (der Code liegt noch im Editor, `msedit/src/sheet/kits.rs`) und Symbolstil anwenden (braucht den Standard, läuft als `fix_standard` mit der Regel „Symbolstil“).

**A2 gebaut: Prüf-Tor und Standard-Agent.**
- Das Tor vor dem Übernehmen (`Proposal::new_findings`) prüft jetzt drei Dinge, nicht mehr nur die Konsistenz: Konsistenz, Verbindungen (Fehler und Warnungen) und Firmenstandard. Konsistenz und Verbindungen zählen nach Text, der Standard nach Zahl der abweichenden Objekte je Regel und Blatt. Wer von vielen Abweichungen einige behebt, löst also keine neuen Befunde aus. Neu dazukommende sperren das Übernehmen.
- `check_consistency` zeigt dem Agenten genau das, was das Tor sperren würde.
- Neue Werkzeuge `check_standard {page}` (Abweichungen mit Regel, Handles, korrigierbar) und `fix_standard {rule?}` (Texte, Leitungen, Raster, Klemmenlinie, Kabelbänder, Symbolstil; Kennbuchstaben nur durch den Nutzer).
- Neuer Agent „Standard“ (Anweisung: prüfen, korrigieren, danach Tor prüfen, Rest benennen). Bestehende Speicherstände bekommen ihn bei der Migration (Version 4).
- Aufgefallen: Offene Leitungsenden über den Klemmen eines Feldabgangs sind für die Verbindungsprüfung nur Info und sperren das Tor nicht. Ein einzelner Verbindungspunkt neben einer Leitung dagegen schon.
- Noch nicht: „Rückgabe an den Helfer“ (kommt mit A3, dem Leiter). Heute bekommt der Agent die neuen Befunde über `check_consistency` und behebt sie selbst.

## 3b. Stand A3 (24.11.2026)

**A3 gebaut: der Leiter.**
- **Agent „Leiter“** (id 7, Klasse Ausgewogen): Anweisung mit festem Ablauf: lesen, einmal gezielt nachfragen wenn etwas fehlt, Plan schreiben, Abgänge setzen oder an Helfer verteilen, Enden anschliessen, Schritte abhaken, prüfen, Bericht (Gezeichnet, Geprüft, Offen). Bei bestehenden Speicherständen kommt er per Migration dazu (Store-Version 5).
- **Plan im Chat** (`make_plan`, `plan_step`, `msedit/src/ai/plan.rs`): 2–10 Schritte als Liste mit ☐ und ✓, die sich beim Abhaken aktualisiert. Ändert nichts am Blatt. Helfer haben die Werkzeuge nicht.
- **Rückfrage:** über die Anweisung und den Systemprompt (frage einmal gezielt nach, statt zu raten). Keine eigene Technik: der Agent antwortet mit einer Frage und zeichnet nichts.
- **Helfer können Feldabgänge setzen** (`place_field_feeder`, `list_field_devices`, `check_standard`). Der Abgang muss mit etwa 210 × 180 pt in den Bereich des Helfers passen, sonst wird er abgelehnt.
- **Rückgabe an den Leiter statt an den Helfer:** Wenn alle Helfer fertig sind, bekommt der Leiter zusätzlich `gate_findings`, die neuen Befunde des Prüf-Tors, und die Anweisung, sie zu beheben oder neu zu verteilen. Die Helfer-Sitzungen sind dann schon geschlossen, deshalb geht die Korrektur über den Leiter.
- **Prüf-Tor-Hinweis im Chat** nach jedem Vorschlag: entweder „keine neuen Befunde, bereit zum Übernehmen“ oder „Übernehmen gesperrt, N neue Befunde“ mit den ersten vier Zeilen. Mit dem Planstand, wenn Schritte offen sind.
- Vorführung ohne Modell: `--agent-demo leiter-demo.json` (Plan, Feldabgänge, Prüfungen).
- **Beobachtung, behoben:** Die EWF-Kabelsymbole (ETW001/002) haben 12-pt-Aderbezeichnungen. Ein Standard mit „Anschlüsse 9 pt“ meldete deshalb bei jedem gesetzten Feldabgang neue Textbefunde. Die Kabelsymbole sind jetzt mit Standardgrössen in der Firmenbibliothek (siehe `firmenstandard-builder-plan.md`), der Feldabgang nimmt sie vorrangig.
- **Nicht gebaut:** der Leiter plant noch nicht automatisch die Blattaufteilung (das ist der Schemabuilder, A5); die Rückfrage ist kein eigenes Bedienelement; Pakete und Netz noch nicht als Werkzeuge.

## 4. Etappen

| Etappe | Inhalt |
|---|---|
| **A1** | Feldabgang, Pakete, Netz und Symbolstil als Agenten-Werkzeuge; Agent „Aufbau“ |
| **A2** | Prüf-Tor vor dem Übernehmen, Rückgabe an den Helfer, Agent „Standard“ |
| **A3** | Leiter: Plan, Rückfrage, Verteilen, Bericht |
| **A4** | Test-Prompts und Bewertung (Treffer, Befunde, Kosten) |
| **A5** | Typicals mit Platzhaltern (F5) und Schemabuilder (F6) als Werkzeuge; Agent „Schrank“ |

**Empfehlung:** A1 und A2 zuerst. Damit zeichnet schon der bestehende Zeichner-Agent mit Bausteinen statt Linien und kann nichts Fehlerhaftes übergeben.

## 5. Offene Fragen an den Nutzer

1. **Typische Prompts:** Zwei, drei echte Beispiele, wie ihr einen Auftrag beschreiben würdet. Daraus werden die ersten Test-Prompts.
2. **Typicals:** Welche Schaltungen wiederholen sich bei euch am meisten (z.B. Pumpe 1~ mit Freigabe und Störung, Mischventil 0–10 V, Fühler, Klappe)?
3. **Rückfragen:** Soll der Leiter bei fehlenden Angaben fragen, oder mit dem Firmenstandard als Vorgabe weitermachen und es im Bericht nennen?
