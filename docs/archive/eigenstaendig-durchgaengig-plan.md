---
status: archived
summary: Own standard and continuous schematic (principle to electrical links, tags by path, forms); stages 1-3 built, later stages open.
---

# kloxy.ai: Eigener Standard und durchgängiges Schema (Umsetzungsplan)

Stand 27.11.2026 (Entscheide und Stand Etappe 1/2 am Ende ergänzt). Bezug: [cad-kern-plan.md](cad-kern-plan.md) (C4 Querverweise, C5 SPS-Kanäle), [firmenstandard-builder-plan.md](firmenstandard-builder-plan.md) (Firmenstandard, Symbolstil), [katalog-prinzipschema-plan.md](katalog-prinzipschema-plan.md), [tauri-umbau-plan.md](tauri-umbau-plan.md), [ewf-dateiformat.md](../reference/ewf-format.md).

## 0. Kurzfassung

Zwei Ziele, ein Plan:

1. **Eigenständig statt Klon.** kloxy.ai bekommt eigene Blattformulare, eine eigene Symbolbibliothek, eigene Vorlagen und eigene Texte. Das `.ewf`-Format bleibt das Austauschformat. Alte Projekte lassen sich weiter bearbeiten, und eine Firma kann jederzeit zurück zu EWF wechseln. EWF ist eine **Teilmenge**: Alles, was EWF kann, funktioniert in beiden Programmen gleich. Was kloxy.ai zusätzlich kann, steht als sichtbarer, gewöhnlicher Inhalt im `.ewf` und in der Bedeutung im Sidecar.
2. **Durchgängig statt Inseln.** Ein Gerät ist überall dasselbe Gerät: im Stromlaufplan, im Prinzipschema, an der Klemme, im SPS-Kanal, in den Listen und im PDF. Jede Verbindung ist auf Papier lesbar (Verweistext `/12.3`) und im PDF und im Programm mit einem Klick erreichbar.

Reihenfolge: zuerst die Regressionen aus dem Tauri-Umbau beheben (Etappe 1), dann den Verweis Prinzip ↔ Elektro (Etappe 2), dann die Kennzeichnung und die Klemmen nach Pfad (Etappe 3), danach das eigene Erscheinungsbild (Etappen 4 und 5). Der Mac-Test läuft parallel und ist Voraussetzung für die Freigabe.

## 1. Regeln

| Regel | Inhalt |
|---|---|
| R1 Papier zuerst | Was der Monteur vor Ort lesen muss, steht als normales Objekt im `.ewf` (Text, Linie, Feld). EWF zeigt und druckt es, auch wenn es kloxy.ai nicht kennt. |
| R2 Identität statt Text | Verknüpfungen hängen am Gerät (`Ken`-Datensatz, `Sym`, AKS), nie am angezeigten Text. Wird aus `-B7` ein `-B12`, bleibt die Verknüpfung, und alle Verweistexte folgen. |
| R3 EWF-eigene Wege zuerst | Kennt EWF eine Funktion (Kontaktspiegel, Verweislage, Abbruchstelle, Kennzeichnung „Nach Pfad“), schreiben wir genau das EWF-Format. Sonst gilt Text im `.ewf` und Bedeutung im Sidecar. |
| R4 Rückweg offen | Jedes Projekt bleibt in EWF voll bearbeitbar. Hat jemand in EWF daran gearbeitet, gleicht kloxy.ai beim Öffnen ab (Fingerabdruck) und meldet, was nicht mehr stimmt. Still überschrieben wird nichts. |
| R5 Nichts Fremdes ausliefern | Das Installationspaket enthält keine Datei von Straumann (Symbole, Formulare, Vorlagen, Artikeldaten). Grundbibliotheken werden nur gelesen, wenn sie beim Kunden schon installiert sind. |
| R6 Erzeugt heisst nachgeführt | Ein Text, der sich aus etwas anderem ergibt, wird nie getippt. Er folgt nach jeder Änderung von selbst, im selben Rückgängig-Schritt. Von Hand Überschriebenes bleibt und wird als Befund gemeldet. |

## 2. Befund

### 2.1 Durchgängigkeit

| Nr. | Thema | Heute | Lücke | Beleg |
|---|---|---|---|---|
| D1 | Verweis Prinzip ↔ Elektro | Platzhalter `{verweis.elektro}` (Prinzip-Beschriftung, Text „→ 12.3“) und `{verweis.prinzip}` (Elektro-Beschriftung, Text „Prinzip 70.3“) | Die Texte sind freie Texte: nicht anklickbar, im PDF nicht verlinkt. Die Elektro-Startvorlagen enthalten `{verweis.prinzip}` gar nicht. Verknüpft wird nur über die AKS: Ein Fühler, der nur `-B7` heisst, lässt sich nicht verbinden | `msproject/src/princlabel.rs:218`, `msproject/src/labels.rs:81`, `labels.rs:178`, `msformat/src/session/nav.rs:85` (`is_link_object` kennt nur `sQue`, `sLge` und Abbruchstellen), `nav.rs:138` (`page_links` ebenso) |
| D2 | „→“ im PDF | Das PDF nutzt die Standardschriften mit WinAnsi | Jedes Zeichen ausserhalb von cp1252 wird zu „?“. Aus „→ 12.3“ wird im PDF „? 12.3“ | `msformat/src/pdf.rs:45` |
| D3 | Nachführen nach jeder Änderung **(Regression)** | Der alte Editor rief nach jeder Änderung `chan_follow` auf: Kanaltexte, DP-Kreise und Prinzip-Beschriftung folgten | Im neuen Kern wird `princlabel::follow`, `dpmarks::follow` und die Kanaltext-Nachführung nirgends aufgerufen. Die Beschriftungsvorlagen (`msproject::labels`) sind gar nicht portiert. Verschiebt man B7 in einen anderen Pfad, bleibt im Prinzip die alte Lage stehen | `archiv/msedit-2026-11-26/src/main.rs:163`, `…/panels/chantextui.rs:184`, `:297`, `:308`; in `crates/mscore` kein Aufruf |
| D4 | Kontaktspiegel und Verweislagen | richtig, sobald `refresh_cross_refs` läuft | Läuft nur beim Speichern und bei „Aktualisieren“, nicht nach dem Verschieben. Bis dahin zeigt die Spule eine falsche Lage | `msformat/src/session/save.rs:99`, `mscore/src/docs/terms.rs:222` |
| D5 | Kennzeichnung nach Pfad | kloxy.ai kennt „Nach Nummer“ und „Manuell“. Neue Geräte bekommen immer die nächste Nummer | EWF kennt zusätzlich **„Nach Pfad“** (`K1231`, `K1231.1` = Blatt 123, Pfad 1, Index bei Gleichstand) und **„Nach Blatt“** (`123K1`), Handbuch Kap. 6.13 und 9.1. Im EWF-Programm stehen dafür die Kürzel `bmk kbs` und `bmk bks`. Bei uns fehlen beide | `msformat/src/session/symbols.rs:16` (`next_tag_number`), `tags.rs:36` |
| D6 | „Nach Norm“ möglicherweise falsch erkannt | `per_anl` gilt bei `bmk nrm…` | Im Korpus steht 118-mal `knn_pre_anl_upr_din`. Das Programm kennt den Zusatz `_anl`, ein Kürzel `nrm` gibt es dort nicht. Dann zählt „-Kennzeichnung nummerieren“ über alle Anlagen statt je Anlage. **Prüfen** (R11) | `msformat/src/session/tags.rs:42` |
| D7 | Klemmen | Nummerieren per Befehl, beim Einfügen die nächste freie Nummer der Leiste | Keine Pfadregel. Nach dem Löschen bleibt eine Lücke, und der Index fällt nicht weg. „-Kennzeichnung nummerieren“ lässt Klemmen und Kabel aus | `tags.rs:144`, `tags.rs:295`, `tags.rs:347` |
| D8 | Pfadbeschriftung im Formular | Felder `Pge_num`, `Pge_lst`, `Pge_nxt` … werden nachgeführt | Das Feld `Pge_path` (Pfadnummer „12.3“ über jeder Spalte, in EWF Formularen vorhanden) wird nicht nachgeführt. „Pfadeinteilung ändern“ fehlt (ROADMAP ⬜) | `msformat/src/session/pages.rs:116–133` |
| D9 | PDF für die Baustelle | Links für Kontaktspiegel, Verweislagen und Web-Adressen | Kein Lesezeichenbaum (Anlage → Blatt). Zeilen in Inhaltsverzeichnis, Klemmenplan, Kabelliste, Stückliste und Geräteliste springen nicht zum Blatt, obwohl sie die Spalte „Lage“ schon haben | `mscore/src/docs/output.rs:44`, `mscore/src/docs/lists.rs:213`, `:246` |
| D10 | SPS-Kanal ↔ Modul ↔ DP | Datenpunkte aus der Verdrahtung, Kanaltext-Prüfung | Kein Kanalspiegel am Modul, kein Verweis Kanal → Modul, kein Verweis DP-Kreis im Prinzip → Kanal. `MMod_D`/`LAbb_inp` unbekannt (R9) | `cad-kern-plan.md` C5 |
| D11 | Über Dateien | – | Keine Verweise zwischen mehreren `.ewf` einer Mappe | `entwicklungsplan-ga-engineering.md` E1/E5 |

### 2.2 Eigenständigkeit

| Nr. | Thema | Heute | Beleg |
|---|---|---|---|
| E1 | Grundbibliothek | EWF `Symbols.ewl` aus `vendor/`. Ohne EWF-Installation hat das Programm keine vollständige Bibliothek. Im Baum heisst sie „Grundsymbole“ | `mscore/src/base/symbols.rs:115`, `mscore/src/base/symtree.rs:117` |
| E2 | Firmenbibliotheken | „Firma Kasten“ übernimmt Name, Gruppe und Art der Grundsymbole und zeichnet nur die Grafik neu. Nummern und Namen erinnern an EWF (`FKW001` zu `ETW001`) | `msproject/src/kastenlib.rs` |
| E3 | Blattformulare | aus EWF Ordner „Formulare“ (A3-Formular_1 … ISO Blattkopf) | `mscore/src/plant/pages.rs:26`, `mscore/src/base/settings.rs:619` |
| E4 | Neues Projekt | Kopie eines bestehenden EWF-Projekts. Neue Dateien erben den Dateikopf des Formulars: „Rolf Straumann / EWF Plan 6.3.1 / Copyright by STRAUMANN SOFTWARE“ | `msformat/src/session.rs:203`, `desktop/src/shell/PageDialogs.tsx:243` |
| E5 | Texte in der Oberfläche | „EWF“ steht in Hinweisen, Dateifiltern und Fehlermeldungen | `PageDialogs.tsx:243`, `CatalogPanels.tsx:658`, `CheckPanels.tsx:79`, `:123`, `:200`, `StructurePanels.tsx:32` („EWF Dokument“), `:260`, `mscore/src/check/standard.rs:208`, `mscore/src/plant/pages.rs:114` |
| E6 | Artikeldaten und Vorlagen | Suche in `MacSchema_Package` | `mscore/src/docs/lists.rs:486`, `mscore/src/docs/projtrans.rs:48` |
| E7 | Mac-Test | **Kein von kloxy.ai geschriebenes Projekt wurde je in echtem EWF geöffnet.** Das ist das grösste Risiko für den Rückweg | `kloxy-rs/README.md` (Mac-Testplan) |

## 3. Zielbild am Beispiel Fühler B7

Elektro, Blatt 12, Pfad 3:

```
   ┌──────┐  -B7
   │  ϑ   │  L01.TF21  Vorlauf
   └┬────┬┘  QAE2120
    1    2   /3.4              ← Verweis ins Prinzip, Blatt 3, Spalte 4
```

Prinzip, Blatt 3, Spalte 4:

```
   ──○──  L01.TF21
          Vorlauffühler
          -B7 /12.3            ← Verweis in den Stromlaufplan
          AI3 /14.2            ← (später) SPS-Kanal
```

- Format nach IEC 61082-1: `/Blatt.Spalte`, nur ASCII. Mehrere Darstellungen: `/12.3, /14.1`, ab drei `/12.3 …`.
- Auf Papier lesbar: Der Monteur sieht ohne Programm, dass B7 auf Blatt 3, Spalte 4 im Prinzip steht, und umgekehrt.
- Im PDF ist jeder Verweistext ein Link, und Alt+← im PDF-Leser führt zurück.
- In kloxy.ai: Doppelklick oder Strg+Klick springt, Alt+← zurück (wie heute bei Kontaktspiegeln).
- Wird B7 verschoben (`-B7` → `-B12`, `/12.3` → `/12.5`), ändern sich beide Texte im selben Rückgängig-Schritt.
- In EWF sind es gewöhnliche Texte. EWF zeigt und druckt sie, führt sie aber nicht nach. kloxy.ai meldet beim nächsten Öffnen veraltete Verweise und korrigiert sie mit einem Klick.

## 4. Massnahmen

### A. Verweise und Sprünge

| Nr. | Massnahme | Inhalt | Ort |
|---|---|---|---|
| A1 | **Nachlauf nach jeder Änderung** (behebt D3, D4) | Ein zentraler Nachlauf im Befehlsregister, nicht an den 79 `checkpoint`-Stellen. Nach jedem Befehl mit Rückgängig-Schritt laufen nacheinander: Kennzeichen-Regel (B2), Klemmennummern (B3), native Querverweise (`refresh_cross_refs`, `refresh_contact_mirror`, nur für betroffene `Sym`), Kanaltexte, Beschriftungsvorlagen, Prinzip-Beschriftung, DP-Kreise, Verweistexte (A3). Alles im selben Schritt. Ziel: unter 10 ms am Referenzprojekt, gemessen. Die Logik aus `archiv/msedit-2026-11-26/src/panels/chantextui.rs:184–320` portieren, die Beschriftungsvorlagen `msproject::labels` dabei mitnehmen | `mscore/src/commands.rs`, neues `mscore/src/plant/follow.rs` |
| A2 | **Verweis-Register** | Eine berechnete Liste aller Verweise eines Projekts. Native: Spule ↔ Kontakt, Abbruchstellen, Klemme ↔ Leiste. Eigene: Prinzip ↔ Elektro, DP-Kreis ↔ Kanal, Modul ↔ Kanal, Gerät ↔ Schrank, Listenzeile → Blatt. Je Eintrag: Quelle (Blatt, Objekt), Ziel (`Sym`, Blatt, Spalte), Text, Art, Zustand (aktuell, veraltet, Ziel fehlt). Daraus lesen Sprung, PDF-Links, Prüfung und KI-Werkzeuge. Nie gespeichert, immer gerechnet | `msformat/src/session/nav.rs` erweitern, neu `msproject/src/xrefs.rs` |
| A3 | **Prinzip ↔ Elektro verknüpfen** | Anker in dieser Reihenfolge: AKS (wie heute), sonst ausdrückliche Verknüpfung im Sidecar (`<Name>.schemagpt/verweise.json`: Prinzip-Symbol mit Blatt und Fingerabdruck ↔ `Ken`-Datensatz mit Fingerabdruck). Der `Ken`-Datensatz bleibt beim Umbenennen gleich, die Verknüpfung hält also. **Bedienung:** (1) Prinzip-Symbol wählen, im Inspektor „Elektro-Gerät: -B7“ wählen (Liste gefiltert nach Kennbuchstabe und Aggregattyp); (2) Rechtsklick „Verknüpfen mit …“, dann Klick auf das Gerät auf einem anderen Blatt; (3) aus dem Gerätenavigator ziehen (gibt es schon); (4) **Vorschlag für alte Projekte:** steht neben einem Prinzip-Stempel frei „B7“ oder „-B7“ und gibt es das Gerät, erscheint der Befund „wahrscheinlich verknüpft“ mit „Verknüpfen“ | `msproject/src/princlabel.rs`, `labels.rs`, `mscore/src/plant/principle.rs`, `desktop/src/shell` (Inspektor) |
| A4 | **Verweistexte** | Elektro: Zeile `{verweis.prinzip}` in den Startvorlagen für Fühler, Wächter, Antriebe, Pumpen und Ventilatoren. Prinzip: `{bmk} {verweis.elektro}` in der Startvorlage. Format `/3.4` (ASCII, behebt D2). Abschaltbar im Firmenstandard. Texte als `Obj Text` im `.ewf` (R1) | `labels.rs:78`, `princlabel.rs:109`, `princlabel.rs:218` |
| A5 | **Klickbar** | `is_link_object`, `link_targets` und `page_links` lesen die Verweistexte aus dem Register (A2). Damit sind Sprung im Programm und PDF-Link dieselbe Rechnung | `msformat/src/session/nav.rs`, `mscore/src/draw/xlink.rs`, `mscore/src/docs/output.rs` |
| A6 | **Prüfung „Verweise“** | Befunde mit Korrektur per Klick: Verweistext veraltet, Ziel fehlt (Gerät gelöscht), Prinzip-Symbol eines Aggregats mit Elektro-Gerät ohne Verknüpfung, Feldgerät (B, M, Y, Pumpe, Ventilator) ohne Prinzip-Darstellung bei vorhandenem Prinzipblatt, Verweistext von Hand überschrieben. Eigene Ansicht im Reiter Prüfen | `mscore/src/check/checks.rs`, `desktop/src/shell/panels/CheckPanels.tsx` |
| A7 | **PDF für die Baustelle** (behebt D9) | Lesezeichen Anlage → Blatt (Titel). Zeilen in Inhaltsverzeichnis, Klemmenplan, Kabelliste, Stück- und Geräteliste verlinkt auf die Lage. Zeichenprüfung: Jedes Zeichen ausserhalb von cp1252 wird beim Export ersetzt (`→` → `->`, `ϑ` → Grafik) oder als Befund gemeldet, nie stumm zu „?“ | `msformat/src/pdf.rs`, `mscore/src/docs/output.rs` |
| A8 | SPS-Kanal ↔ Modul ↔ DP (D10) | wie `cad-kern-plan.md` C5. Neu dazu: Der DP-Kreis im Prinzip zeigt den Kanal (`AI3 /14.2`) und springt dorthin. Braucht R9 | später |
| A9 | Über Dateien (D11) | Verweistext mit Dokumentkennung vorne (`SGK2/12.3`), Mappe als Quelle. Braucht E1 aus dem Entwicklungsplan | später |

### B. Kennzeichnung und Klemmen nach Pfad

Grundlage ist EWF eigene Regel „Nach Pfad“: Das Kennzeichen besteht aus Kennbuchstabe, Blatt und Pfad. Ergibt sich ein Kennzeichen doppelt, bekommt es einen Index. Wir bauen genau diese Regel und schreiben sie so ins `.ewf`, dass EWF neue Geräte gleich kennzeichnet (R3).

| Nr. | Massnahme | Inhalt | Ort |
|---|---|---|---|
| B1 | **Regel im Firmenstandard** | je Familie (Geräte, Klemmenleisten, Kabel; Abbruchstellen nie): „Nach Nummer“ (heute), „Nach Pfad“ (`X123` = Blatt 12, Pfad 3), „Nach Blatt“ (`12X3`), „Manuell“. Index-Trenner `.`. Der Kopf `bmk` wird passend geschrieben (`kbs…`, `bks…`, Format nach R11) | `msproject/src/standard.rs`, `msformat/src/session/tags.rs` |
| B2 | **Live nach jeder Änderung** (A1) | Grundname aus der Regel. Mehrere gleiche Grundnamen auf einem Blatt bekommen `.1`, `.2` in Lesereihenfolge (Pfad, oben → unten, links → rechts). Bleibt nur einer übrig, fällt der Index weg. Wechselt ein Gerät den Pfad, ändert sich sein Kennzeichen. Kontaktspiegel, Verweislagen, Prinzip-Texte und Listen folgen, weil sie am `Ken`-Datensatz hängen. Ein Rückgängig-Schritt, Meldung in der Statusleiste („X22.1 → X22“) | `tags.rs` neu `apply_tag_rule(pages)`, `mscore/src/plant/follow.rs` |
| B3 | **Klemmennummern in der Leiste** | fortlaufend 1 … n in Lesereihenfolge, nach Löschen ohne Lücke. Reserve-Zeichen, N und PE bleiben (wie `number_terminals`). Abschaltbar, wenn eine Firma Lücken will | `tags.rs:295` als Nachlauf |
| B4 | **Einfrieren ab Freigabe** | Ist ein Revisionsindex freigegeben, nummeriert kloxy.ai nicht mehr selbst. Abweichungen erscheinen als Befund „wäre X124“. Grund: Die Schilder an den Klemmen und Geräten der Anlage stimmen sonst nicht mehr mit dem Schema überein. EWF warnt aus demselben Grund (Handbuch 6.13). Von Hand eingegebene Kennzeichen sind pro Gerät fixiert (Sidecar) | `mscore/src/docs/revisions.rs`, Sidecar |
| B5 | **Pfadfelder und Pfadeinteilung** (D8) | `Pge_path` in `update_fields` nachführen (Text = Blatt.Spalte nach Lage des Feldes). Befehl „Pfadeinteilung“ (Pfadbeginn, Pfadbreite, Anzahl) mit Vorschau der Lage-Änderungen aller Geräte | `msformat/src/session/pages.rs` |
| B6 | „Nach Norm“ prüfen (D6) | `per_anl` an `_anl` statt `nrm` erkennen, sobald R11 bestätigt, was EWF damit meint | `tags.rs:42` |

**Beispiel (Blatt 12, Regel „Nach Pfad“ für Klemmenleisten):**

| Situation | Pfad 2 | Pfad 3 | Pfad 4 |
|---|---|---|---|
| je eine Leiste | `-12X2` | `-12X3` | `-12X4` |
| zweite Leiste in Pfad 2 gesetzt | `-12X2.1`, `-12X2.2` | `-12X3` | `-12X4` |
| eine der beiden gelöscht | `-12X2` | `-12X3` | `-12X4` |
| Leiste aus Pfad 4 nach Pfad 3 verschoben | `-12X2` | `-12X3.1`, `-12X3.2` | – |

Die Kurzform `-X3` (nur Pfad, ohne Blatt) aus deiner Beschreibung geht nur, wenn sie im ganzen Projekt eindeutig ist. EWF (und kloxy.ai, `Project::intern_ken`) legen Geräte mit gleichem Kennzeichen, gleicher Anlage und gleichem Ort zu **einem** Gerät zusammen. Zwei Leisten `-X3` auf Blatt 11 und 12 wären also dieselbe Leiste. Aus demselben Grund darf der Nachlauf nie auf ein Kennzeichen umbenennen, das gerade ein anderes Gerät trägt: erst alle frei machen, dann neu vergeben. Siehe Frage F1 und F2.

### C. Eigener Stempel

| Nr. | Massnahme | Inhalt | Ort |
|---|---|---|---|
| C1 | **Eigene Blattformulare „kloxy.ai Norm“** | Vom Programm erzeugt (wie `kastenlib`), als `.ewp` mit `Line_lck`, `Rect_lck`, `Text_lck`, `Feld_lck`, `Logo_lck`, damit EWF die Felder selbst füllt. **Rahmen** nach ISO 5457 mit Feldeinteilung am Rand (Spalten nummeriert, Zeilen A–F). **Schriftfeld** nach ISO 7200 unten rechts: Firma und Logo, Projekt, `=Anlage`, `+Ort`, Dokumentart (IEC 61355, z.B. `&EFS`), Blatttitel, Blatt n von m, Index, Datum, Erstellt, Geprüft, Freigegeben, Dokumentnummer, Sprache, klein „erstellt mit kloxy.ai“. **Pfadkopf** mit Funktionstitel je Spalte (dient der Aggregat-Erkennung) und Pfadnummer `Pge_path`. **Fusszeile** mit vorigem und nächstem Blatt. Blattarten: A3 quer Stromlaufplan, A3 quer Prinzipschema (Raster statt Pfade), A3 Deckblatt, A4 hoch und A3 quer Listen. Eine Schriftfamilie (Arial/Helvetica, auf Windows, Mac und im PDF vorhanden), Grössen nach ISO 3098. Gleiche Papiergrösse wie EWF A3 (1680 × 1188), damit der Inhalt beim Tausch an seinem Platz bleibt | neu `msproject/src/forms.rs` |
| C2 | **Formular tauschen** | Für gewählte Blätter oder das ganze Projekt: `_lck`-Objekte ersetzen, Inhalt bleibt. Ist die Pfadeinteilung anders, ändern sich Lagen und Verweise aller Geräte. Dann zeigt eine Vorschau „87 Verweise ändern sich“, und Bestandsblätter behalten standardmässig ihre Einteilung. Ein Rückgängig-Schritt. Das alte Formular bleibt im Sidecar vermerkt, „altes Formular wiederherstellen“ geht jederzeit (Rückweg) | `mscore/src/plant/pages.rs` |
| C3 | **Eigene Symbolbibliothek „kloxy.ai Norm“** | Eigene Grafik nach IEC 60617, eigene Ids (z.B. `SG-B-TT-2L`), eigene Namen nach den Klassen von IEC 81346-2 („Temperaturfühler passiv, 2-Leiter“), Gruppen nach Kennbuchstaben (B erfassen, K verarbeiten, M antreiben, Q schalten, X verbinden, W leiten …), Anschlüsse nach EN 60445. Basis sind die eigenen Bibliotheken Kasten, HLK und Prinzip: neu benennen und neu nummerieren, nichts mehr von EWF übernehmen. Enthält alles, was ein Stromlaufplan braucht (Einspeisung, Schutz, Schütze, Relais, Klemmen, Kabel, Abbruchstellen, SPS-Module), damit das Programm ohne EWF-Installation vollständig ist | `msproject/src/kastenlib.rs`, `fieldsymbols.rs`, `principle.rs`, neu `normlib.rs` |
| C4 | **Fremdbibliotheken** | Grundbibliotheken nur, wenn installiert. Im Symbolbaum unten als „Weitere Bibliotheken“, eingeklappt. Gesetzte Symbole alter Projekte zeigt das Programm immer aus der Grafik im Blatt (`Ext`), auch ohne Bibliothek | `mscore/src/base/symbols.rs`, `symtree.rs` |
| C5 | **Stil umstellen hin und zurück** | Die Zuordnung alt → neu (`symbol_map`, gibt es schon) für alle häufigen Symbole. „Symbolstil anwenden“ stellt ein altes Projekt in einem Schritt auf den neuen Stil um. Das alte `sign` und die alte Grafik bleiben im Sidecar, „alten Stil wiederherstellen“ dreht es um. Bedingung wie heute: Anschlüsse liegen exakt gleich, sonst Befund | `msproject/src/symstyle.rs` |
| C6 | **Eigene Vorlagen** | „Neues Projekt“ aus einer eigenen Vorlage (Deckblatt, Inhaltsverzeichnis, Einspeisung, Prinzip, Stromlauf, Klemmenplan, Kabelliste, Stückliste) statt Kopie eines EWF-Projekts. Dateikopf mit „kloxy.ai“ statt Straumann. Kennung (`xDocv100`, `STRP`) und Aufbau bleiben gleich (R14) | `msformat/src/session.rs:203`, `mscore/src/plant/pages.rs` |
| C7 | **Texte** | Kein „EWF“ in der Oberfläche (Liste E5). Dateifilter „Schema-Projekt (*.ewf)“, „Schemablatt (*.ewd)“. Hinweise sprechen vom „kompatiblen Format“. Ob ein Info-Dialog die Kompatibilität mit Namen nennt, entscheidest du (F7) | `desktop/src`, `mscore/src` |
| C8 | **Auslieferung prüfen** | Test im Build: Das Installationspaket enthält keine Datei aus `vendor/`, und keine neu geschriebene Datei enthält „STRAUMANN“ oder „EWF“ im Kopf | `desktop/src-tauri`, Test |

### D. Rückweg und Sicherheit

| Nr. | Massnahme | Inhalt |
|---|---|---|
| D-1 | **Mac-Abnahme** | Auf einem Mac mit EWF 7.1: von kloxy.ai geschriebene Projekte öffnen, bearbeiten, speichern, wieder in kloxy.ai öffnen. Vergleich Byte für Byte und Abgleich. Dazu die Referenzdateien aus Abschnitt 6 |
| D-2 | **„Für EWF prüfen“** | Befehl vor der Weitergabe: nur native Objektarten, Schriften auf dem Mac vorhanden, Symbole eingebettet, `Ken`/`Sym`/`KLEMMEN` stimmig, Kopf gültig. Dazu als Hinweis, nicht als Fehler: was EWF nicht nachführt (Prinzip-Verweise, Pfadregel bei `bmk man`) |
| D-3 | **Wiedereinlesen** | Beim Öffnen Fingerabdrücke aus dem Sidecar vergleichen. Verknüpfungen neu zuordnen, wo es eindeutig ist, sonst Befund (z.B. „B7 wurde in EWF gelöscht, Verweis im Prinzip Blatt 3 veraltet“) |
| D-4 | **Korpus-Tests** | Unverändert geöffnet und gespeichert bleibt jede Datei byte-gleich (wie heute). Neu: Projekte mit Verweisen, Pfadregel und neuem Formular einmal schreiben und mit dem Korpus-Leser prüfen |

## 5. Etappen

| Etappe | Inhalt | Grösse | braucht | Abnahme |
|---|---|---|---|---|
| **0 Mac** | D-1, Referenzdateien R11–R14 (dazu R9, R10 aus dem CAD-Kern-Plan) | ½ Tag am Mac | einen Mac | Liste „geht / geht nicht“ je Funktion |
| **1 Fundament** | A1 Nachlauf mit Portierung der Beschriftungsvorlagen, D4 live, A7 nur Zeichenprüfung (behebt „?“ im PDF) | S | – | B7 verschieben: Prinzip-Text und Kontaktspiegel stimmen sofort, ein Rückgängig-Schritt; PDF-Text ohne „?“ |
| **2 Prinzip ↔ Elektro** | A2, A3, A4, A5, A6, PDF-Links | M | 1 | Testfälle T1–T6 |
| **3 Pfadregel** | B1–B6 | M | 1, F1–F3; R11 für `bmk kbs`, bis dahin Kopf `man`, damit EWF nichts selbst nummeriert | Testfälle T7–T11 |
| **4 Blattlayout** | C1, C2 mit Entwurfsauswahl (2–3 Varianten als Bild, wie beim Designsystem) | M | F6 | neues Projekt mit neuem Formular; Formular tauschen und zurück, Inhalt unverändert |
| **5 Symbole, Vorlagen, Texte** | C3–C8 | L | 4 | Programm ohne `vendor/` vollständig nutzbar; Build-Test C8 grün |
| **6 PDF komplett** | A7 Rest (Lesezeichen, Listenzeilen) | S | 2 | jede Listenzeile springt im PDF zum Gerät |
| **7 Kanal und Mappe** | A8, A9 | L | R9, E1 | Fühler-Ablauf aus `cad-kern-plan.md` Abschnitt 0 komplett |

Etappe 1 und 2 können sofort beginnen, ohne Mac und ohne Antworten.

## 6. Referenzdateien vom Mac (neu)

| Nr. | Inhalt | Frage |
|---|---|---|
| R11 | Projekt mit Kennzeichnungsformat „Nach Pfad“: zwei Hilfsschütze und zwei Klemmenleisten im selben Pfad, speichern. Dann eine Leiste löschen, speichern. Dasselbe mit „Nach Norm“ | Was steht in `bmk`, `Ken txt` und `Ken num` beim Index? Fällt der Index in EWF selbst weg? Was bedeutet `_anl`? |
| R12 | Unser Projekt mit Symbolen aus „kloxy.ai Norm“ (`sign` unbekannt) öffnen, ein Gerät verschieben, „Symbol tauschen“ versuchen | Zeigt EWF die eingebettete Grafik? Meldet es fehlende Symbole? |
| R13 | Blatt mit unserem Formular | Füllt EWF `Pge_*`, `Pro_*` und `Pge_path` richtig? |
| R14 | Dateikopf mit „kloxy.ai“ statt Straumann | Öffnet EWF die Datei ohne Warnung? |

## 7. Testfälle

- **T1** Prinzip-Symbol mit B7 verknüpfen (Inspektor): Elektro zeigt `/3.4`, Prinzip zeigt `-B7 /12.3`. Speichern, im Korpus-Leser gültig.
- **T2** Doppelklick auf `/3.4` springt ins Prinzip, Alt+← zurück. Im PDF dasselbe als Link, in beide Richtungen.
- **T3** B7 in Pfad 5 verschieben: Prinzip zeigt `/12.5` im selben Rückgängig-Schritt. Rückgängig stellt `/12.3` wieder her.
- **T4** B7 löschen: Befund „Ziel fehlt“ im Prinzip. Der Text wird nicht still entfernt.
- **T5** Altes Projekt mit freiem Text „B7“ neben einem Stempel: Befund „wahrscheinlich verknüpft“, ein Klick verknüpft.
- **T6** Verweistext von Hand überschrieben: bleibt stehen, Befund „überschrieben, zurücksetzen?“.
- **T7** Zweite Klemmenleiste im selben Pfad: beide bekommen `.1` und `.2`. Eine löschen: der Index fällt weg.
- **T8** Leiste in einen anderen Pfad verschieben: neues Kennzeichen, Klemmenplan und Kabelliste folgen.
- **T9** Nach Freigabe von Index A: nichts wird mehr umbenannt, Befund „wäre X124“.
- **T10** Kennzeichen von Hand gesetzt: bleibt bei jedem Nachlauf stehen.
- **T11** Projekt mit „Nach Nummer“ öffnen: nichts ändert sich, Datei bleibt byte-gleich.
- **T12** Blatt mit neuem Formular und zurück auf das alte Formular: Inhalt und Verweise unverändert.
- **T13** Programm ohne `vendor/` starten: Symbolbaum, Formulare und Vorlagen vollständig.
- **T14** Nachlauf unter 10 ms am Referenzprojekt (Messung im Test).

## 8. Entscheide des Nutzers (27.11.2026)

- **F1:** „X3“ ist die **Klemmenleiste** (`-X…` nach Pfad, Klemmen darin fortlaufend).
- **F2:** Kennzeichen wie im Elektroschema üblich: **Blatt + Pfad** (EWF „Nach Pfad“, z.B. `-X123`, Index `.1`, `.2`).
- **F3:** Die Pfadregel gilt **auch für Geräte** (K, B, Q …), nicht nur für Klemmen.
- **F7:** **Nirgends „EWF“**: keine Texte in Oberfläche, Info-Dialog, Dateifiltern, Dateiköpfen, und **keine Bilder aus EWF** (keine Symbolgrafiken, Formulare oder Vorlagen, auch nicht abgeleitet). Die Kasten-Bibliothek, die heute aus Grundsymbolen erzeugt wird (`kastenlib`), wird in Etappe 5 durch eigene Zeichnungen mit eigenen Namen und Ids ersetzt.
- F4 (Format `/3.4`), F5 (Einfrieren ab Freigabe), F6 (10 Pfade für neue Projekte) gelten nach Vorschlag, bis du etwas anderes sagst.

## 9. Stand der Umsetzung

**Etappe 1 fertig (27.11.2026):**
- Zentraler Nachlauf `mscore/src/plant/follow.rs`: nach jedem Befehl (`commands::exec_arg`), jeder Zeiger-Eingabe (`Workspace::input`) und jedem anderen Auftrag der Oberfläche (Kern-Thread `kern.rs`, Ereignis „follow“ → `take_follow`). Führt Kanaltexte, AKS-Umbenennungen, Beschriftungsvorlagen (`msproject::labels`, wieder angeschlossen), Prinzip-Beschriftung, Datenpunkt-Kreise und Kontaktspiegel/Verweislagen nach, im selben Rückgängig-Schritt. Rückgängig/Wiederholen zählt `Workspace::navs`, dann nur neue Grundlage. Wartet beim Ziehen bis zum Loslassen. Gemessen 8 ms am Referenzprojekt (optimierter Build).
- Verweistexte im Format `/12.3` (`labels::place_refs`) statt „→ 12.3“ bzw. „Prinzip 70.3“.
- PDF: Zeichen ausserhalb cp1252 werden umschrieben (`→` → `->`, `≥` → `>=`, `ϑ` → `T`), nicht mehr „?“ (`msformat/src/pdf.rs`).
- Oberfläche lädt auch die anderen vom Nachlauf geänderten Blätter (`InputOut::follow_pages`, `pointer.ts`).

**Etappe 2 Kern fertig (27.11.2026):**
- Verknüpfung über das Gerät ohne AKS: `PrincipleLabel::ken`, `princlabel::values_for_ken`, `create_linked`. Befehl `pr.link` (`bmk=-B7`, `aktion=entfernen`), Rechtsklick auf ein Prinzip-Symbol: „Mit Elektro-Gerät verknüpfen“ (Liste der Fühler, Antriebe, Ventile, Motoren mit Lage) oder „Gerät nach Kennzeichen …“. Eine spätere AKS-Zuweisung behält die Verknüpfung.
- Verweistext am Elektro-Gerät `/3.4` unter den Gerätetexten (`msproject::xrefs`, `PlantModel::elec_refs`), folgt wie die Prinzip-Gruppen; Rückgängig nimmt ihn mit.
- Doppelklick/Strg+Klick auf `/12.3` oder `/3.4` springt zur Gegenseite (`xlink.rs`), im PDF als Link in beide Richtungen.
- Prüfung „Verweise“ in der Ansicht Texte: von Hand geändert (zurücksetzen), Verweis ohne Gegenstück (löschen), verknüpftes Gerät fehlt, **Vorschlag für alte Projekte** (freier Text „B7“/„-B7“ neben einem Prinzip-Symbol → „Verknüpfen“).
- Tests T1–T5 in `follow.rs`; 767 Tests grün, Clippy 0.
- **Offen in Etappe 2:** Live-Prüfung im Programm mit einem echten Prinzipblatt; Prinzip-Stempel (`Obj Pict`) aus alten Projekten haben keine `Sym`-Nummer und lassen sich noch nicht verknüpfen; Eintrag im Inspektor (heute nur Rechtsklick).

**Etappe 3 Kern fertig (27.11.2026):**
- `msformat::session::pathtags` (`Session::apply_path_tags`): Kennzeichen = Kennbuchstabe + Blatt + Pfad (`-M114`), mehrere gleiche je Anlage/Ort/Pfad mit Index in Lesereihenfolge (`-X122.1`, `.2`), Index fällt weg, wenn nur einer bleibt. Gilt für Geräte und Klemmenleisten; eine Leiste über mehrere Pfade wird in Leisten je Pfad aufgeteilt (Klemmen ohne Kennzeichen gehen mit ihrer Hauptklemme), Klemmen jeder geänderten Leiste fortlaufend 1 … n (N, PE bleiben). Kabel bleiben fortlaufend, Abbruchstellen folgen dem Kennzeichen ihres Herkunftsgeräts (F2 → F121). Umbenennen in zwei Schritten, nie zwei Geräte zu einem.
- Schalter „Nach Pfad“ (Projekt › Kennzeichnung, Befehl `proj.tagrule pfad|nummer`, Sidecar `tag_rule`): Einschalten benennt sofort um (ein Rückgängig-Schritt), danach im Nachlauf nach jeder Änderung.
- Von Hand gesetztes Kennzeichen bleibt fest (`fixed_tags`); Kennzeichen „auto“ gibt es der Regel zurück.
- Eingefroren, sobald ein Revisionsindex freigegeben ist (`Workspace::tags_frozen`).
- Tests: `pathtags` (3) und `tag_rule_by_path_live`; 771 Tests grün, Clippy 0.
- **Offen:** Kopf `bmk` bleibt unverändert, bis R11 zeigt, wie das Format „Nach Pfad“ und den Index speichert (bis dahin nummeriert ein anderes Programm neue Geräte fortlaufend, bestehende bleiben); Live-Prüfung im Programm; Pfadfelder `Pge_path` und „Pfadeinteilung ändern“ (B5); „Nach Norm“-Erkennung (B6, braucht R11).

### Live-Test Etappe 2 + 3 (27.11.2026)

Im laufenden Programm am Lüftungs-Demo geprüft (Kontextmenü, Strg+Klick, Strg+Z/Y, Ziehen, PDF-Export):
- Verknüpfen über „Mit Elektro-Gerät verknüpfen“ geht; Sprung in beide Richtungen; im PDF beide Verweise verlinkt.
- Behoben: Im Prinzip stand der Verweis abgesetzt über der Beschriftung (leere Artikel-Zeile dazwischen). Neu steht
  Kennzeichen und Verweis in **einer Zeile** („-M1 /101.2“). Der Verweis am Gerät war zu klein (9 bei Kennzeichen 18)
  und lief ins Symbol: jetzt 4/5 der Kennzeichengrösse und bündig wie das Kennzeichen (rechtsbündig endet er dort).
- Behoben: Leiste mit **einer** Hauptklemme und Teilklemmen abgesetzt in einem anderen Pfad (Demo: -X1, Klemmen 5–8 in
  Pfad 5) wurde nicht geteilt. Neu wird die erste abgesetzte Klemme zur Hauptklemme einer eigenen Leiste (Grafik und
  Texte der Hauptklemme), danach -X1012 1–4 und -X1015 1–4. Eine Klemme knapp über der Pfadgrenze (unter 50) bleibt.
- Behoben: Schalter „Nach Pfad“ zeigte nach Wiederholen den falschen Zustand (Menüband abonnierte den Wert nicht).
- Offen: rechtsbündige Kennzeichen am Blattrand werden länger und ragen in den Rahmen (-X1011 an der Einspeisung).

### Etappe 4 begonnen (27.11.2026)

- **Pfadnummern 0–9 richtig:** Pfad = (x − `paths[0]`) / Breite (aus den Pfadfeldern der Formulare belegt: bei
  „paths 40 … 160“ heisst der Pfad an x = 40 „1.0“). Vorher immer ab 1 → bei 0–9-Formularen jeder Verweis um eins
  daneben. Neu `PageHeader::first_path`, `path_at`, `path_mid`.
- **B5 teilweise:** Felder `Pge_path` werden gefüllt („Blatt.Pfad“), folgen Blattnummer und Einteilung.
- **C1:** `msproject/src/forms.rs` zeichnet eigene Formulare, drei Schriftfeld-Varianten (Band, Block, Leiste), Pfade
  1–8 oder 0–9. Rahmen und Feldeinteilung nach ISO 5457, oben „Blatt.Pfad“ je Pfad, unten Pfadnummer, Zeilen A–F.
  Kopf „kloxy.ai“, nichts übernommen. Änderungstabelle wird von den Revisionen gefunden (Band, Block).
- **C2 Kern:** `Session::replace_form` / `restore_form` (`msformat/src/session/formswap.rs`): ersetzt nur `…_lck`,
  Inhalt bleibt Byte für Byte, Lagen folgen der Einteilung, Rückweg stellt alles her.
- Vorschau: `cargo run -p mscore --example formvorschau -- <Ordner>` (PDF je Variante auf dem Demo).
- Offen: Wahl der Variante, Befehl und Dialog „Formular tauschen“ (Vorschau „n Verweise ändern sich“, ein Schritt,
  altes Formular im Sidecar), neues Projekt mit eigenem Formular, Blattarten Deckblatt/Prinzip/Listen, Logo-Test.

### Entscheid Format „Nach Pfad“ (28.11.2026)

Nutzer: **Blatt vorne**, dann Kennbuchstabe, dann Pfad: Motor auf Blatt 101 in Pfad 2 = `101M2`, die Klemmenleiste
darüber `101X2`, in Pfad 4 `101M4`, auf Blatt 400 `400M2`. Das ist der Standard, soll aber **einstellbar** sein.
Umgesetzt: Muster im Sidecar (`KProject::tag_pattern`, leer = `{blatt}{bk}{pfad}`), einstellbar in den
Projekt-Einstellungen („Nach Pfad“, mit Beispiel) oder `proj.tagrule muster=…`, ein Rückgängig-Schritt, gilt sofort.
`split_tag` liest Kennzeichen mit Blatt vorne richtig (`101M2` → M, 2). Live geprüft (Standard, `{bk}{blatt}{pfad}`,
Strg+Z). Hinweis: Auf diesem Rechner sperrt gerade etwas das Umbenennen im Temp-Ordner (auch Python, auch `.txt`);
drei Struktur-Tests scheitern deshalb, Projekt- und Dokumente-Ordner sind nicht betroffen. `write_atomic` wartet jetzt
bei Fehler 32 kurz und versucht es erneut.

## 10. Fragen an dich (Stand vor den Entscheiden)

| Nr. | Frage | Mein Vorschlag |
|---|---|---|
| F1 | Ist „X3“ die **Klemmenleiste** (`-X3` mit Klemmen 1, 2, 3 …) oder die **Klemmennummer** auf einer Leiste (`-X1:3`)? | Leiste nach Pfad, wie EWF „Nach Pfad“, Klemmen darin fortlaufend |
| F2 | Gehört die **Blattnummer** ins Kennzeichen? EWF schreibt Blatt und Pfad (`X123` = Blatt 12, Pfad 3). Nur `X3` ist auf zwei Blättern nicht unterscheidbar | Blatt + Pfad. Nur Pfad ginge, wenn die Pfade über das ganze Projekt durchnummeriert sind |
| F3 | Gilt die Pfadregel nur für Klemmen oder auch für Geräte (K, B, Q …)? | einstellbar je Familie, Vorgabe: alle Geräte und Klemmen, Kabel fortlaufend |
| F4 | Verweisformat: `/3.4` allein, oder mit Vorsatz, z.B. `Prinzip /3.4`? | `/3.4` nach IEC 61082. Im Blattnummernblock ist ohnehin klar, dass Blatt 3 ein Prinzipblatt ist |
| F5 | Kennzeichen einfrieren ab Freigabe eines Revisionsindex? | ja |
| F6 | Pfade je A3-Blatt im neuen Formular: 8 wie heute oder 10 (0–9)? | 10 für neue Projekte, Bestandsblätter behalten ihre Einteilung |
| F7 | Darf irgendwo „kompatibel mit EWF“ stehen (z.B. im Info-Dialog), oder nie? | nur im Info-Dialog und in der Dokumentation, nicht in der Arbeitsoberfläche |
