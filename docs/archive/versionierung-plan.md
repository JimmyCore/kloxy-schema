---
status: archived
summary: Revisions of a schematic, version 2 (index, release, compare); partly built as the versions tree.
---

# kloxy.ai: Revisionen eines Schemas (Plan, Version 2)

Status: Entwurf, noch nichts gebaut. **Geändert gegenüber Version 1:** kein paralleles Arbeiten, kein Zusammenführen, kein Netzlaufwerk-Protokoll. Eine Person pflegt die Revisionen eines Schemas. Dafür muss das gut sein: sicher, nachvollziehbar, und es ersetzt die heutige Handarbeit (Index erhöhen, Änderungen von Hand ins PDF markieren, Änderungstabelle schreiben).

## 1. Was heute von Hand passiert (und was kloxy.ai übernimmt)

| Heute | In kloxy.ai |
|---|---|
| Schema wird „fertig“, dann bleibt es so | Revision wird **freigegeben** und eingefroren |
| Für Änderungen: Index erhöhen (A → B …) | Beim Öffnen eines freigegebenen Schemas fragt kloxy.ai: „Neue Revision starten?“ |
| Geänderte Stellen von Hand im PDF einkreisen | Änderungen werden **automatisch erkannt** und im Blatt und im PDF **markiert** (Wolke, Farbe) |
| Änderungstabelle von Hand ins Schriftfeld | Tabelle wird aus den Änderungen **erzeugt** und ins Schriftfeld geschrieben |
| Von Hand notierte Änderungen | Jede Änderung lässt sich **von Hand ergänzen, korrigieren oder streichen** |

## 2. Begriffe

- **Revision**: ein benannter Stand des ganzen Schemas, z.B. „Index B, 2026-11-20, Freigabe“. Enthält Index, Datum, Bearbeiter, Beschreibung, Status.
- **Status**: *In Arbeit* → *Zur Prüfung* → *Freigegeben*. Eine freigegebene Revision ist eingefroren (unveränderlich, Prüfsumme).
- **Index**: die Bezeichnung der Revision (A, B, C … oder 01, 02 … oder frei). Wird bei EWF pro Blatt in `PAGES idx` gehalten und im Schriftfeld als `Pge_idx` angezeigt. kloxy.ai schreibt dorthin nur das, was EWF selbst kennt.
- **Änderung**: ein Eintrag mit Blatt, Ort (Spalte oder Rahmen), Beschreibung, Art (neu, geändert, entfallen), Herkunft (automatisch oder von Hand).

## 3. Ablauf

1. **Öffnen** eines Schemas, dessen letzte Revision *Freigegeben* ist → Dialog:
   „Dieses Schema ist als Index B freigegeben. Neue Revision (Index C) starten?“
   Optionen: *Neue Revision starten* · *Nur ansehen* · *Ohne Revision bearbeiten* (mit Warnung, wird festgehalten).
2. **Arbeiten**: Das Schema wird normal bearbeitet. kloxy.ai vergleicht laufend (im Hintergrund) mit dem Stand der letzten freigegebenen Revision und sammelt die Änderungen.
3. **Änderungsliste** im neuen Tab „Revisionen“: jede Änderung mit Blatt, Beschreibung, Häkchen „übernehmen“, Bearbeiten, Löschen, **Von Hand hinzufügen**.
4. **Markieren im Blatt**: Wolke oder Rahmen um die geänderte Stelle in der Revisionsfarbe. Von Hand verschiebbar oder zusätzlich zeichenbar. Wolken gehören der Revision, nicht dem Schema, sie stehen nicht in der `.ewf`.
5. **Freigeben**: Index wird auf den geänderten Blättern gesetzt, Änderungstabelle und Datum ins Schriftfeld geschrieben, Stand eingefroren, PDF mit Markierungen erzeugt.

## 4. Neuer Tab „Revisionen“ (rechte Spalte, neben Prüfen)

- **Kopf**: aktuelle Revision (Index, Status, seit wann), Knopf *Freigeben* / *Neue Revision*.
- **Änderungen** (Liste): Blatt, Art, Beschreibung, Herkunft. Klick springt hin und zeigt Wolke. Filter: nur dieses Blatt, nur von Hand, nur automatisch.
- **Verlauf**: alle Revisionen als Zeitleiste (Index, Datum, Bearbeiter, Beschreibung, Anzahl Änderungen). Klick zeigt den Stand, *Vergleichen* mit einer anderen Revision, *Zurückholen* (als neue Revision).
- **Blatt vergleichen**: zwei Revisionen übereinander (grün neu, rot entfallen) oder nebeneinander; Schalter auf dem Blatt „Änderungen anzeigen“.

## 5. Änderungserkennung (automatisch)

Vergleich je Blatt zwischen Basisrevision und aktuellem Stand:
- **Geräte** über Kennzeichen und Art: *hinzugefügt*, *entfallen*, *verschoben*, *Kennzeichen geändert*, *Artikel geändert*, *Anschlusstexte geändert*.
- **Leitungen**: verschoben, neu, entfallen. Zusammengefasst („3 Leitungen“), sonst wird die Liste unleserlich.
- **Texte** (Beschriftungen, Blatttitel): alt → neu.
- **Blattebene**: Blatt neu, entfallen, verschoben, Titel/Anlage/Ort geändert.
- **Projektebene**: Stückliste (Artikel +/−), Klemmenplan, Kabelliste.

Vorschlagstexte werden aus diesen Fakten formuliert („-K11 Schütz LC1D32 neu, Spalte 4“), nicht frei erfunden. Optional lässt sich der KI-Assistent bitten, daraus einen knappen Satz für die Änderungstabelle zu machen. Er verändert nichts.

**Von Hand**: Eigene Einträge („Kundenwunsch: Motor 2 auf FU“), Einträge ohne Bezug zu einer Stelle, Zuordnung zu einem Blatt und einer Stelle, Streichen einzelner automatischer Einträge (z.B. Aufräumen, das nicht in die Tabelle soll). Ein gestrichener Eintrag bleibt im Protokoll („ausgeblendet von …“).

## 6. Änderungstabelle im Schriftfeld

- Die Formulare der Firma haben Zeilen für Änderungen („Änderung · Datum · Visum“). Das sind freie Textfelder (`Feld kind 0`). kloxy.ai bildet sie über das Rechteck ab, so wie es heute schon die Projektattribute tun. Welche Felder gemeint sind, legt man einmal pro Formular fest.
- Die Zeile enthält Index, Beschreibung, Datum und Kürzel. Ältere Zeilen rutschen nach unten, wenn die Tabelle voll ist (letzte N Revisionen).
- Index wird auf **allen geänderten Blättern** gesetzt (`PAGES idx`), ungeänderte Blätter behalten ihren Index. Das ist die in der Praxis gebräuchliche Regel; abschaltbar („alle Blätter“).
- Dadurch öffnet das Schema in EWF unverändert und zeigt Index und Tabelle.

## 7. PDF mit Markierungen

- Export „Revisions-PDF“: alle oder nur geänderte Blätter, Wolken in der Revisionsfarbe, auf Wunsch eine Deckblatt-Übersicht „Änderungen Index C“.
- Wolken und Zusatznotizen werden als Vektor ins PDF gezeichnet. Das Schema selbst bleibt sauber.
- Optionen: Farbe, Wolken ja/nein, Änderungsliste als letzte Seite.

## 8. Speicherung (einfach und sicher)

```
<Name>.schemagpt/            neben dem Schema, nie darin
  revisions.json             Revisionen, Status, Änderungen (Text, von Hand editierbar)
  snapshots/<id>.zip         eingefrorener Stand je Revision (nur Blätter, main.ewm, Sidecar)
  work/                      Zwischenstände der laufenden Revision
  marks/<rev>/<blatt>.json   Wolken und Notizen
  log.jsonl                  Protokoll aller Aktionen (wer, wann, was)
```

- **Snapshots** sind ZIP-Archive ohne `PREVIEW` und `QuickLook` (abgeleitete Daten). Bei 100 Blättern sind das wenige MB. Eine Revision zurückholen heisst: Dateien auspacken, Vorschau neu berechnen.
- **Eingefroren** = Prüfsumme (SHA-256) der Dateien in `revisions.json`. Beim Öffnen wird verglichen: stimmt das Schema nicht mit der freigegebenen Revision überein, weiss kloxy.ai, dass **ausserhalb** (z.B. in EWF) geändert wurde, und bietet an, daraus eine Revision zu machen.
- **Zwischenstände** automatisch alle paar Minuten und beim Schliessen (letzte 20 behalten), damit nie etwas verloren geht. Abschaltbar.
- Alles wird in eine temporäre Datei geschrieben, geprüft und dann umbenannt. Ein Absturz lässt den alten Stand stehen. `revisions.json` hat zudem eine Sicherung (`.bak`).
- Backup = Ordner kopieren.

## 9. Verhalten bei Änderungen in EWF

Wer das Schema in EWF bearbeitet, merkt nichts von kloxy.ai. Beim nächsten Öffnen in kloxy.ai:
- Stimmt der Stand mit der letzten Revision überein: alles in Ordnung.
- Weicht er ab und die Revision ist *Freigegeben*: „Das Schema wurde nach der Freigabe von Index B verändert (3 Blätter). Neue Revision starten und die Änderungen übernehmen?“

## 10. Umsetzung

Neue Module (rein in Rust, ohne Fremddienste):
- `msformat/src/revision/` : `model.rs` (Revision, Änderung, Status), `snapshot.rs` (ZIP schreiben und prüfen), `diff.rs` (Schema-Vergleich je Blatt und Projekt), `table.rs` (Änderungstabelle und Index schreiben).
- `msedit/src/revisionui.rs` (Tab, Dialog beim Öffnen, Verlauf), `revmarks.rs` (Wolken zeichnen und bearbeiten), PDF-Export in `output.rs`.
- Abhängigkeiten: `sha2`, `zip` (oder `miniz_oxide` mit eigenem Container, falls kein neues Paket gewünscht).

## 11. Phasen

| Phase | Inhalt | Prüfung |
|---|---|---|
| 1 | Revisionen anlegen, Status, Freigeben, eingefrorener Stand, Verlauf, Zurückholen, Dialog „Neue Revision?“ beim Öffnen, Erkennen von Änderungen ausserhalb | Zurückholen liefert Dateien **byte-genau** (ohne Vorschau); Absturz an jeder Stelle; Prüfsumme erkennt Abweichung |
| 2 | Änderungserkennung (Geräte, Texte, Blätter, Leitungen gebündelt), Änderungsliste mit Hand-Einträgen | Vergleich von Paaren aus dem Korpus; vorher bekannte Änderungen müssen genau erscheinen |
| 3 | Markierungen im Blatt (Wolken, Rahmen), von Hand zeichnen und verschieben, Blatt-Vergleich übereinander | Stellen liegen bei Verschieben/Zoomen richtig |
| 4 | Änderungstabelle und Index ins Schriftfeld schreiben, Formular-Zuordnung | Schema öffnet in EWF, Konsistenzprüfung = 0 |
| 5 | Revisions-PDF mit Markierungen und Änderungsliste, Deckblatt-Übersicht | Sichtprüfung gegen ein von Hand markiertes PDF |

## 12. Offene Fragen an die Praxis

1. **Index-Schema**: A, B, C oder 01, 02, 03 oder frei? Ein Index pro Schema oder pro Blatt?
2. **Welche Blätter bekommen den neuen Index?** Nur die geänderten (üblich) oder alle?
3. **Wo steht die Änderungstabelle?** In welchem Formular, wie viele Zeilen, welche Spalten (Index, Datum, Visum, Beschreibung)? Ein Foto oder ein Beispielschema mit ausgefüllter Tabelle würde reichen.
4. **Wie sieht die Markierung im PDF heute aus?** Wolke, Rechteck, Farbe? Ein Beispiel-PDF hilft.
5. **Gibt es Statusstufen** (z.B. Prüfung durch Dritte) oder reicht „in Arbeit / freigegeben“?
