---
status: archived
summary: Data catalog, plant model and principle diagram, version 2; catalog built, decisions in decisions/2026-11-17-catalog.md.
---

# kloxy.ai: Datenkatalog, Anlagenmodell und Prinzipschema (Umsetzungsplan, Version 2)

Status: 2026-11-17, Entscheidungen getroffen (Abschnitt 9), Phase 0 läuft, noch nichts gebaut.
**Geändert gegenüber Version 1:** Das Projekt verweist direkt auf den Katalog (keine Kopie). Datenpunkte nach AKS. Prinzipschema-Symbole aus EWF HLK-Technik, gesetzt wie EWF es selbst tut (Abschnitt 5.1).

Ziel: **möglichst wenig Dateninkonsistenz, möglichst viel Automatisierung.** Eine Pumpe wird einmal angelegt. Danach erscheint sie im Prinzipschema, im Elektroschema, in der Datenpunktliste, der Stückliste und im Schaltschrank. Wird sie geändert (Leistung, Bezeichnung, FU statt Direktanlauf), passen sich alle Stellen an oder werden als abweichend gemeldet.

## 1. Was heute da ist

| Bereich | Stand | Lücke |
|---|---|---|
| Prinzipschema | nur ein Blatttitel in den Gewerk-Vorlagen (`shell/structui.rs`, `TRADES`) | keine Rohrleitungen und keine Medien; HLK-Symbole werden nicht als Aggregate erkannt |
| Aggregate | „Aggregat einfügen“ schreibt einen **Spaltentitel** („PU001 Pumpe“) und setzt optional ein Firmenmakro ein; 18 AKS-Codes fest im Code (`AGGREGATES`) | Das Aggregat existiert nur als Text. Die Nummer wird aus Spaltentiteln zurückgelesen (`next_aggregate_num`). Es gibt keine Daten zum Aggregat |
| Artikel | `Artikeldaten/*.txt` (Hersteller, Elektro-Artikel), Firmenpreisliste CSV, `TYPES` im Projekt | nur Elektro-Bauteile, keine HLK-Produkte, keine Bearbeitung (Roadmap: „Eigene Artikeldatenbank … ⬜“) |
| Datenpunkte | `session/datapoints.rs` leitet Datenpunkte aus der **Verdrahtung** ab (Ist) | kein Soll: Niemand sagt, welche Datenpunkte eine Pumpe haben *muss* |
| HLK-Symbole | Grundbibliothek `HLK-Technik.ewl` (Sektor KT, 67 Symbole: Fühler, Motoren/Pumpen, Ventile, Klappen, Erhitzer …), `Obj Symb` mit `sPnt`, **ohne `sAns`** | werden wie Elektrogeräte behandelt |
| Symbolpalette | Klick wählt das Symbol, Klick ins Blatt setzt es | kein Ziehen und Ablegen |
| Zentral | Firmenordner (Netzlaufwerk möglich) mit Firmenprofil, Makros, Preisliste | kein Katalog |

## 2. Grundsatz: eine Quelle pro Information

Drei Ebenen. Jede Information hat genau **eine** Ebene, die sie besitzt. Die anderen Ebenen lesen sie nur oder leiten etwas daraus ab.

```
 Katalog (Firmenordner, zentral)        WAS es gibt:      Aggregattypen, Produkte, Datenpunkt-Vorlagen, Typicals
        │  das Projekt verweist direkt darauf (Katalog-ID + zuletzt gesehene Version)
        ▼
 Anlagenmodell (Projekt-Sidecar)        WAS verbaut ist:  =H12 PU001 Heizgruppenpumpe, Produkt X, 1,1 kW, FU, Datenpunkte
        │  wird in die Ansichten geschrieben, über Kennzeichen verknüpft
        ▼
 Schema (.ewf, EWF-kompatibel)    WIE es aussieht:  Prinzipschema-Symbol, Motorabgang, Klemmen, Leitungen
```

| Information | Besitzer | Wohin sie automatisch geht |
|---|---|---|
| Typdaten (Datenpunkt-Vorlage, Symbol, Makro, Grenzwerte) | Katalog | wird bei Bedarf live gelesen, nie ins Projekt kopiert |
| Identität: Anlage, AKS-Code, Nummer, Bezeichnung | Anlagenmodell | Spaltentitel, Symboltexte im Prinzip- und Elektroschema, Listen |
| Technische Daten der Instanz (Leistung, Strom, Spannung, Fabrikat) | Anlagenmodell (Vorgabe aus dem Produkt) | Typtexte, Artikelauswahl (Motorschutz nach Strom), Stückliste |
| Lage, Verdrahtung, Klemmen, Leitungen | Schema | Ist-Datenpunkte, Klemmenplan, Kabelliste (wie heute) |

Regeln:

1. **Ins `.ewf` kommt nichts Fremdes** (Architektur-Regel 3). Die Verknüpfung läuft über das, was EWF schon kennt: Kennzeichen (`Ken`: Text + Anlage + Ort), Spaltentitel, Typ (`Symb typ`/`TYPES`).
2. Werte, die das Modell ins Schema schreibt, sind **abgeleitet**. Ändert jemand sie direkt im Schema (oder ein Kollege in EWF), meldet der Abgleich das. Man entscheidet dann: *ins Modell übernehmen* oder *Schema zurücksetzen*. Es wird nie still überschrieben.
3. **Direkter Verweis auf den Katalog** (Entscheid 2026-11-17). Das Projekt speichert je Aggregat nur die Katalog-ID, die Version, die es zuletzt gesehen hat, und die eigenen Werte der Instanz (Nummer, Bezeichnung, abweichende Parameter). Eine Änderung im Katalog wirkt deshalb sofort auf alle Projekte. Damit das sicher bleibt:
   - **Nie löschen:** Katalogeinträge werden nur *abgekündigt*. Ein Projekt findet seinen Typ immer.
   - **Änderungen sichtbar machen:** Beim Öffnen vergleicht der Abgleich die gesehene mit der aktuellen Version („PU-fu v3 → v4: neuer Datenpunkt X01“). Das Modell folgt sofort. Was dadurch im Schema geändert werden muss, wird angezeigt und mit einem Klick übernommen, nicht still geschrieben (Regel 2).
   - **Freigaben bleiben reproduzierbar:** Beim Freigeben einer Revision werden die verwendeten Katalogeinträge im Revisionsstand mitgesichert (`<Name>.schemagpt/`, wie heute das `.ewf`). Das ist ein Archiv und keine Arbeitskopie.
   - **Offline:** Ein lokaler Lese-Cache des Katalogs erlaubt das Öffnen ohne Netzlaufwerk. Dann zeigt die Statuszeile „Katalog offline (Stand …)“, und Katalogänderungen sind gesperrt. **Gebaut** in `mscatalog` (`Catalog::open_cached`, `offline_since()`); die Statuszeile folgt mit der Oberfläche. Eine leere, aber erreichbare Ablage überschreibt die Kopie nicht (eher falsch eingehängt als gelöscht).
   - **Weitergabe:** „Projekt mit Katalogauszug exportieren“ für Kunden oder externe Kollegen ohne Zugriff auf den Firmenordner.

## 3. Datenkatalog (neu)

### 3.1 Inhalt

| Eintrag | Beispiel | Felder (Auszug) |
|---|---|---|
| **Aggregattyp** | „Pumpe, drehzahlgeregelt (FU)“ | id, Version, AKS-Code (PU), Gewerk(e), Kategorie, Prinzipschema-Symbol (Bibliotheks-ID, z.B. `KTM001`), Elektro-Darstellung (Firmenmakro `.ewd` oder Bausatz aus `kits.rs`), Datenpunkt-Vorlage, Parameter mit Einheit und Standardwert, erlaubte Produkte |
| **Datenpunkt-Vorlage** | PU: S01 Ein/Aus (DO), B01 Betrieb (DI), A01 Störung (DI), Y01 Drehzahl (AO), X01 Istdrehzahl (AI, optional) | AKS-Funktionsbuchstabe, Kanal, Text, Pflicht/optional, Bedingung („nur mit FU“) |
| **Produkt** | Grundfos Magna3 32-80, Belimo LF24-SR | Hersteller, Typ, Aggregattyp, technische Daten (P, I, U, Phasen, cos φ, Signal 0–10 V / Modbus), Artikelnummer, Preis, Lieferant, ETIM-Klasse, Datenblatt-Link, zugehörige Elektro-Artikel |
| **Elektro-Artikel** | Schütz 3RT2015 | heutige `Artikeldaten/*.txt` + Preisliste, importiert (Gruppe, Typ, Masse, Preis) |
| **Typical / Anlagenvorlage** | „Heizgruppe gemischt“: PU + RV + TF Vorlauf + TF Rücklauf + TW Sicherheit | Liste von Aggregattypen mit Rollen, Blattvorlagen (ersetzt `TRADES`), Prinzipschema-Ausschnitt |
| **Auswahlregel** | Motorschutz nach Nennstrom, Querschnitt nach Absicherung | Tabelle von → bis → Artikel |

Die heute fest einkompilierten Listen `AGGREGATES` und `TRADES` werden zum **Startinhalt** des Katalogs. Im Code bleiben sie nur als Rückfall, wenn kein Katalog gefunden wird.

### 3.2 Ablage

- Ort: Firmenordner, Unterordner `Katalog/`. Pfad wie heute einstellbar (`settings.paths.company_dir`), Netzlaufwerk möglich.
- **Eine JSON-Datei pro Eintrag** (`aggregattypen/PU-fu.json`, `produkte/grundfos-magna3-32-80.json`), dazu ein lokaler Index-Cache. Keine Datenbank auf dem Netzlaufwerk, weil SQLite über SMB beim Sperren unzuverlässig ist. Einzeldateien lassen sich diffen, sichern und später per Git oder Server verteilen.
- Jeder Eintrag hat eine stabile `id` (UUID), `version` (Zähler), `geändert_am/von` und `status` (Entwurf / freigegeben / abgekündigt). Projekte verwenden nur *freigegebene* Einträge. Gelöscht wird nie (direkter Verweis, Abschnitt 2).
- Jede Speicherung hängt eine Zeile an `Katalog/aenderungen.log` an (wer, wann, Eintrag, alte → neue Version, Kurzbeschreibung). Daraus entstehen die Meldungen im Abgleich.
- Bearbeitet wird nur in der Rolle **Katalogverwalter** (Einstellung). Normale Nutzer lesen nur. Gespeichert wird atomar (wie `KProject::save`). **Keine Sperrdateien** (auf Netzlaufwerken unzuverlässig): Jedes Speichern nennt die Version, von der der Editor ausging, und wird abgelehnt, wenn die Datei inzwischen weiter ist („Eintrag wurde inzwischen geändert, bitte neu laden“). Die Rolle „Katalogverwalter“ ist eine Einstellung im Programm und kein Dateischutz. Wer den Ordner schreiben darf, regeln die Rechte des Netzlaufwerks.
- **Import von Produktlisten (gebaut 2026-11-17, `mscatalog::import`):** CSV oder Tab-Datei aus Excel (UTF-8, UTF-16 oder Windows-ANSI). Spalten werden an ihren Namen erkannt (Hersteller, Typ, Artikelnr., Preis, Lieferant, ETIM, Datenblatt, Aggregat). Spalten mit dem Namen eines Parameters des Aggregattyps („Leistung“, „Antrieb“) werden technische Daten, bei Auswahlparametern wird der Wert geprüft. Zahlen wie `1'250.50`, `1.250,50` und `212.-` werden gelesen. **Erst ein Plan** (neu / geändert / unverändert / übersprungen, je Zeile mit Grund), **dann Speichern.** Ein Produkt ist durch Hersteller + Typ bestimmt: Dieselbe Liste noch einmal importiert ändert nichts, eine neue Preisliste aktualisiert nur die Preise. Leere Zellen löschen nie etwas. Wurde ein Produkt inzwischen von jemand anderem geändert, wird es gemeldet und nicht überschrieben. Neue Produkte sind Entwürfe. Ohne Oberfläche nutzbar: `cargo run -p mscatalog --example importcsv -- <Katalog> <Datei> [--code PU] [--apply]`. **Im Programm seit 2026-11-19** (Katalog-Reiter, Knopf „Produktliste einlesen“, nur Katalogverwalter): auch Excel `.xlsx` direkt (`mscatalog::xlsx`), Kopfzeile unter Titelzeilen wird gefunden, Zeilennummern wie in Excel, Spalten einzeln einem Feld oder Parameter zuordnen (`Mapping::params`, `Mapping::skip`), neue Produkte wahlweise gleich freigegeben.
- **Elektro-Artikel (`Artikeldaten/*.txt`, Preisliste) werden bewusst nicht in den Katalog kopiert** (anders als in Version 1 geplant). Sie hätten dann zwei Quellen. Der Katalog liest sie bei Bedarf dort (Auswahlregeln in Phase 7). `.ewa` bleibt gesperrt (R7).

### 3.3 Code

Neuer Crate **`mscatalog`** (Schicht L1, neben `msformat`, ohne egui und ohne `msformat`): Typen, Laden/Speichern, Prüfen, Änderungslog. `msproject` kennt dann `msformat` und `mscatalog`. **Angelegt am 2026-11-17** (`crates/mscatalog`, 11 Tests): `model.rs` (Einträge, Parameter, Bedingungen, `expected_points`), `store.rs` (Ablage, Versionsprüfung, Log, kein Löschen), `check.rs` (Prüfung), `seed.rs` (Startinhalt). Noch offen aus dieser Phase: Suche, Import der Artikeldaten und Preisliste, Lese-Cache für den Offline-Betrieb.

### 3.4 Datenpunkt-Vorlagen des Startinhalts (zur fachlichen Prüfung)

Ein Aggregattyp deckt Varianten über **Parameter** ab (Pumpe: Antrieb direkt oder FU). Datenpunkte mit Bedingung gelten nur für die passende Variante. Die Nummern (S01, A01 …) entstehen beim Aggregat je Funktion in Katalogreihenfolge. **Alle 18 Typen stehen als Entwurf im Katalog.** Erst wenn der Katalogverwalter sie freigibt, werden sie für neue Arbeit angeboten. Die Tabelle ist aus dem Startinhalt erzeugt (`cargo run -p mscatalog --example seedtable`).

| Code | Aggregat | Parameter | Datenpunkte (Pflicht fett, Bedingung in eckigen Klammern) |
|---|---|---|---|
| PU | Pumpe | Antrieb: direkt / fu | **S Ein/Aus (DO)**<br>**B Betrieb (DI)**<br>**A Störung (DI)**<br>B Schalter Auto (DI)<br>**Y Drehzahl (AO)** [fu]<br>X Istdrehzahl (AI) [fu] |
| VE | Ventilator | Antrieb: direkt / fu | wie Pumpe |
| KL | Motorklappe | Ansteuerung: auf-zu / 3-punkt / stetig | **S Auf/Zu (DO)** [auf-zu]<br>**S Auf, S Zu (DO)** [3-punkt]<br>**Y Stellung Soll (AO)** [stetig]<br>B Endlage Auf, B Endlage Zu (DI)<br>X Stellung Ist (AI) [stetig] |
| RV | Regelventil | Ansteuerung: auf-zu / 3-punkt / stetig | **Y Stellung Soll (AO)** [stetig]<br>**S Auf, S Zu (DO)** [3-punkt]<br>**S Auf/Zu (DO)** [auf-zu]<br>X Stellung Ist (AI) [stetig] |
| FU | Frequenzumrichter | Anbindung: analog / bus | **S Freigabe (DO)**<br>**B Betrieb (DI)**<br>**A Störung (DI)**<br>**Y Sollwert (AO)** [analog]<br>X Istwert (AI) [analog]<br>X Betriebsdaten (BUS) [bus] |
| BK | Brandschutzklappe | – | **S Ansteuerung Auf/Zu (DO)**<br>**B Stellung Auf (DI)**<br>B Stellung Zu (DI)<br>A Störung (DI) |
| TF | Temperaturfühler | – | **X Temperatur (AI)** |
| TW | Temperaturwächter | – | **A Temperatur Grenzwert (DI)** |
| DD | Druckdifferenzfühler | – | **X Differenzdruck (AI)** |
| DW | Druckdifferenzwächter | – | **A Differenzdruck Grenzwert (DI)** |
| FS | Frostschutz | – | **A Frostgefahr (DI)** |
| FI | Filterüberwachung | – | **A Filter verschmutzt (DI)** |
| VR | Volumenstromregler | – | **Y Volumenstrom Soll (AO)**<br>**X Volumenstrom Ist (AI)** |
| RW | Rotations-WRG | – | **S Ein/Aus (DO)**<br>**Y Drehzahl (AO)**<br>**A Störung (DI)**<br>B Betrieb (DI) |
| WZ | Wärmezähler | Schnittstelle: m-bus / impuls | **X Energie / Leistung (BUS)** [m-bus]<br>**X Energieimpuls (DI)** [impuls] |
| HS | Handschalter | – | **B Schalterstellung (DI)** |
| RS | Revisionsschalter | – | B Revision aktiv (DI) |
| LA | Signallampe | – | **S Ansteuerung (DO)** |

Annahmen von mir, bitte prüfen: (a) Meldungen eines Motorschutzes oder Fühlers mit Grenzwert sind Alarm **A**, Rückmeldungen eines Schützes **B**. (b) Bus-Datenpunkte (BUS) lassen sich nicht gegen die Verdrahtung prüfen und erscheinen im Abgleich nur als „nicht prüfbar“. (c) Symbole sind erst für Klappe (KTZ001), Ventil (KTY001) und Fühler (KTB001) zugeordnet. Für die übrigen wählt der Katalogverwalter das Symbol aus der Bibliothek.

## 4. Anlagenmodell im Projekt (neu)

**Gebaut (2026-11-17):** Gespeichert im Feld `plant` der Projektdatei `<Name>.schemagpt.json` (statt wie zuerst geplant in einer eigenen `anlagen.json`: Laden, Speichern und die Änderungsmarke dieser Datei gibt es schon, und sie existiert auch für einzelne Dokumente ohne Projektordner). **Das Modell speichert nur die Identität** eines Aggregats: Anlage, AKS-Code, Nummer, Bezeichnung, Katalogverweis mit der zuletzt gesehenen Version, eigene Parameterwerte. **Wo** es im Schema steht, wird nie gespeichert, sondern bei Bedarf aus den Spaltentiteln gesucht (`msproject::plant::locations`). Rückgängig (das nur das Schema sichert), Änderungen in EWF oder verschobene Blätter können Modell und Schema deshalb nicht auseinanderlaufen lassen. Eine vergebene Nummer bleibt reserviert, auch wenn das Aggregat entfernt wird. Parameterwerte werden nur gespeichert, wenn sie vom Katalogstandard abweichen, damit der Standard dem Katalog folgt.

```
Anlage =H12 „Heizgruppe Nord“
  Aggregat  id=…  PU001 „Heizgruppenpumpe“  Typ → Katalog PU-fu (gesehen v3)  Produkt → Katalog Magna3 32-80
            Parameter: P=0,25 kW, U=230 V, I=1,3 A, Ansteuerung=0–10 V
            Datenpunkte (Soll): S01 DO, B01 DI, A01 DI, Y01 AO
            Ansichten:  Prinzip  Blatt 100, Bild-Symbol KTM004 + Beschriftung „PU001“
                        Elektro  Blatt 102, Spalte 3, Ken 61/62/63 (-Q1, -K1, -F1), Makro „Pumpe FU“
```

- **Verknüpfung im Elektroschema:** Ken-Nummer **und** Fingerabdruck (Kennzeichen-Text, Anlage, Ort, Symbol-ID). Ändert EWF die Ken-Nummern, findet der Fingerabdruck die Geräte wieder. Ist das nicht eindeutig, fragt der Abgleich nach.
- **Verknüpfung im Prinzipschema:** Dort gibt es keine Kennzeichen (siehe 5.1). Anker ist der **Beschriftungstext mit dem AKS-Code** („PU001“) auf dem Blatt, das der Anlage gehört, zusammen mit dem Bild-Symbol (`symbol KTM004`), das ihm am nächsten liegt. Der AKS-Code ist je Anlage eindeutig. Er findet das Symbol auch dann wieder, wenn es in EWF verschoben wurde.
- **Nummern** vergibt das Modell (PU001, PU002 je Anlage). `next_aggregate_num` liest dann aus dem Modell statt aus Spaltentiteln. Bestehende Schemata werden einmal **eingelesen**: Spaltentitel nach dem Muster „PU001 Pumpe“ und HLK-Symbole werden zu Vorschlägen für Aggregate.
- Code: `msproject::plant` (Modell, Laden/Speichern, Nummern, Verknüpfen) und `msproject::reconcile` (Abgleich, siehe 7). Beides ohne Fenster testbar.

## 5. Prinzipschema richtig machen

### 5.1 Befund Phase 0: So zeichnet EWF selbst Prinzipschemata

Referenz: 10 Kältetechnik-Blätter im EWF-Paket (`01_Schemas/03_Kältetechnik/KT-94xx-A3_*.ewd`, z.B. „P – Glykolkreislauf“, EWF 6, Vorlagen von Straumann).

- **HLK-Symbole sind keine Geräte.** In allen 10 Blättern gibt es kein `Obj Symb` und kein Kennzeichen. Die Symbole stehen als Bild-Stempel `Obj Pict` mit `type stm` und `ext N` da. Die Grafik liegt im `Ext`-Record mit `symbol KTM004` usw. (bis 42 Stempel pro Blatt).
- **Rohre sind normale `Line`** mit `lsize` (Strichstärke). Wirk- und Signalleitungen sind gestrichelt und grau, Fliessrichtung zeigt `Line_arr` mit `arrend`. Beschriftungen und Temperaturen sind freie Texte.
- **Folgen für kloxy.ai:**
  - Wir setzen HLK-Symbole **genau so** (Stempel + AKS-Beschriftung als Text). So bearbeiten die EWF-Kollegen das Blatt wie gewohnt, und in EWF Geräte- und Stücklisten erscheint nichts Fremdes.
  - Weil ein Stempel kein Gerät ist, hängt die Verbindung zum Aggregat am AKS-Text (Abschnitt 4).
  - Die Netzlogik findet auf solchen Blättern keine Anschlüsse (`sAns`), meldet also nichts. Die Blattart „Prinzipschema“ schaltet die Prüfungen trotzdem ausdrücklich ab (Schutz gegen Fehlalarme, falls ein Elektro-Symbol auf dem Blatt landet).
  - Die 10 Blätter werden Testkorpus: Lesen, Darstellen und Round-Trip byte-genau; Einlesen schlägt Aggregate aus Beschriftung und Stempel vor.
  - Noch offen: Die heutige Palette setzt KT-Symbole als Gerät (`Symb`). Im Prinzipschema muss sie auf Stempel umstellen. Ob `Pict type stm` schon vollständig geschrieben werden kann, prüft Phase 1.

| Funktion | Umsetzung | EWF-Kompatibilität |
|---|---|---|
| **Blattart** „Prinzipschema“ | im Sidecar je Blatt (`sheet_kinds`). Netze, „Verbindungen prüfen“, Simulation und Klemmenplan lassen diese Blätter aus | Sidecar, `.ewf` unverändert |
| **Rohrleitung** (Werkzeug R) | Medien aus dem Katalog: Vorlauf rot, Rücklauf blau, Zuluft/Abluft/Aussenluft/Fortluft, Kälte, Trinkwasser; Strichart und Breite je Medium; Linienmodi von `linemode.rs` (90°, Auto um Symbole) | normale `Line`/`Poly` mit Farbe und Strich |
| **Fliessrichtung** | Pfeil auf der Leitung (Symbolgruppe 2 „Pfeile“), setzbar und automatisch in Mitte des Segments | Bibliothekssymbol |
| **Einbinden** | Symbol auf eine Rohrleitung fallen lassen → Leitung wird aufgetrennt und an `sPnt` angeschlossen (ähnlich Klemmen-Werkzeug X) | Linien werden geteilt |
| **Aggregat-Beschriftung** | AKS-Code + Bezeichnung als Symboltext, aus dem Modell | normaler Kennzeichen-Text |
| **Datenpunkt-Kreise** | je Soll-Datenpunkt ein kleiner Kreis/Fähnchen am Symbol („S01 B01 A01 Y01“), ein- und ausblendbar, nachgeführt bei Änderungen | Oval + Text, als Gruppe neben dem Symbol |
| **Typical einsetzen** | „Heizgruppe gemischt“ setzt Symbole, Rohrleitungen, Beschriftungen und legt die Aggregate im Modell an | wie Firmenmakro |

**Geprüft (Phase 0):** Die KT-Symbole haben keine `sAns`, nur `sPnt`. `sPnt` kommt in unserem Code nirgends vor, wird also nicht als Anschluss gewertet. EWF selbst setzt die Symbole als Stempel ohne Punkte (5.1). „Einbinden ins Rohr“ trennt deshalb nur die Linie an der Symbolkante auf, ohne logische Verbindung.

## 6. Ziehen und Ablegen aus dem Katalog

Neuer Reiter **„Katalog“** in der linken Spalte, neben Blätter/Symbole/Geräte/Ebenen. Er hat zwei Bereiche:

- **Katalog:** Baum Gewerk → Kategorie → Aggregattyp → Produkte, mit Suche (Code, Name, Hersteller, Typ) und Favoriten. Details und Parameter erscheinen im Inspektor rechts.
- **Im Projekt:** die Aggregate des Anlagenmodells je Anlage. Ein Häkchen-Paar zeigt, ob das Aggregat im Prinzipschema ☐/☑ und im Elektroschema ☐/☑ vorkommt.

Ablegen (egui-Drag-and-Drop mit Geistbild des Symbols bzw. Makrorahmens):

| Was wird gezogen | Ziel | Ergebnis |
|---|---|---|
| Katalog-Typ/Produkt | Prinzipschema-Blatt | Aggregat wird im Modell angelegt (nächste Nummer der Anlage, Parameter vom Produkt), KT-Symbol gesetzt, beschriftet, Datenpunkt-Kreise |
| Katalog-Typ/Produkt | Elektro-Blatt, Spalte | Aggregat wird angelegt, Spaltentitel gesetzt, Elektro-Makro eingesetzt mit Kennzeichen, Typ und Artikel nach Auswahlregel (z.B. Motorschutz nach Strom) |
| **Projekt-Aggregat** | das jeweils andere Blatt | **kein neues Aggregat**, nur die fehlende Ansicht. Das ist der Hauptweg gegen Doppelerfassung |
| Projekt-Aggregat | Blatt, auf dem es schon ist | Hinweis „PU001 steht schon auf Blatt 100“ mit Sprung |

Die Symbolpalette bekommt dasselbe Ziehen. Dazu kommt ein neuer Agentenbefehl „Aggregat aus Katalog“: Der KI-Zeichner kann dann sagen „Setze eine Heizgruppe gemischt in =H12“. Das läuft über `msproject::agent_tools` und wird wie jede Agentenänderung als grüner Vorschlag gezeigt.

Der heutige Dialog „Aggregat einfügen“ wird zum Weg ohne Maus. Er macht dasselbe, nur mit Auswahl statt Ziehen.

## 7. Konsistenz und Automatisierung

### 7.1 Abgleich (Reiter „Abgleich“ im Prüfen-Bereich, läuft im Hintergrund wie die Revisionserkennung)

| Befund | Aktion per Klick |
|---|---|
| Aggregat ohne Prinzipschema- oder Elektro-Ansicht | „Jetzt setzen“ (öffnet passendes Blatt, Geistbild) |
| HLK-Symbol oder Spaltentitel ohne Aggregat | „Als Aggregat übernehmen“ / „Ist Grafik“ |
| Soll-Datenpunkt nicht verdrahtet (Soll aus Modell ↔ Ist aus `datapoints.rs`) | Sprung zur Spalte, DDC-Kanal vorschlagen |
| Verdrahteter Datenpunkt ohne Soll | „Zur Vorlage hinzufügen“ / ignorieren |
| Bezeichnung oder Kennzeichen im Schema anders als im Modell (z.B. in EWF umbenannt) | Modell übernehmen ↔ Schema zurücksetzen |
| Technische Daten passen nicht (Motorschutz 0,6–1 A bei I = 1,3 A) | Artikel nach Regel tauschen (über „Symbol tauschen“-Logik) |
| Katalog-Eintrag wurde geändert (gesehene ≠ aktuelle Version) | Änderung zeigen (aus `aenderungen.log`), betroffene Stellen im Schema nachführen, Version als gesehen markieren |
| Katalog-Eintrag abgekündigt | Hinweis mit Nachfolger, falls im Katalog angegeben |

### 7.2 Automatisch nachgeführt

- Umbenennen oder Umnummerieren eines Aggregats ändert Spaltentitel, Symboltexte und Datenpunkt-Kreise auf allen Blättern in **einem** Rückgängig-Schritt.
- Datenpunktliste, E/A-Liste und Geräteliste bekommen die Spalten Aggregat, Produkt und Soll/Ist.
- Neue Liste „Aggregateliste“ (Anlage, Code, Bezeichnung, Produkt, Leistung, Blätter), als CSV und Listenblatt über `write_table_pages`.
- Stückliste und Schaltschrank erhalten Produkte und Elektro-Artikel aus dem Modell.
- Revisionen: Änderungen am Anlagenmodell („PU001: 0,25 → 0,37 kW“) erscheinen in der Änderungsliste.

## 8. Phasen

Jede Phase endet mit grünen Tests, Korpus-Round-Trip, Screenshots 1280×720 und 1024×640 und einem Eintrag in ROADMAP.md.

| Phase | Inhalt | Ergebnis | Abhängig von |
|---|---|---|---|
| **0 Klären** (½–1 Tag) | ✅ Entscheidungen (Abschnitt 9); ✅ `sPnt` und EWF-Prinzipschemata geprüft (5.1); ✅ Datenmodell und AKS-Datenpunkt-Vorlagen für die 18 Startcodes (3.3, 3.4); ⬜ fachliche Prüfung der Vorlagen durch den Nutzer | Datenmodell in diesem Dokument | – |
| **1 Katalog-Kern** | Crate `mscatalog`: Typen, Laden/Speichern, Prüfung, Suche, Versionen; Startinhalt aus `AGGREGATES`/`TRADES` + 18 Datenpunkt-Vorlagen; Import Artikeldaten + Preisliste | Katalog liegt im Firmenordner, ohne UI testbar | 0 |
| **2 Katalog-UI** 🟡 Reiter 2026-11-18, Editor für Typen/Vorlagen/Produkte/Freigabe 2026-11-19, Import Excel/CSV im Programm 2026-11-19; offen: BMEcat/ETIM aus Herstellerdaten (z. B. Danfoss Product Data Tool), Favoriten | Reiter „Katalog“ (Baum, Suche, Favoriten), Details im Inspektor, Katalog-Editor für Verwalter (Typ, Produkt, Datenpunkt-Vorlage, Import-Assistent) | Katalog sichtbar und pflegbar | 1 |
| **3 Anlagenmodell** ✅ Kern 2026-11-17 | `msproject::plant`: Modell, Nummern, Einlesen bestehender Schemata (Kontextmenü der Anlage); „Aggregat einfügen“ legt das Aggregat im Modell an, mit Katalogtypen und Parametern. Offen: Bereich „Im Projekt“ (Phase 5), Verknüpfung der Elektro-Geräte per Ken + Fingerabdruck (Phase 6) | Aggregat ist ein Objekt, nicht nur ein Text | 1 |
| **4 Prinzipschema** | Blattart, Rohrleitungs-Werkzeug mit Medien, Fliesspfeile, Einbinden ins Rohr, Beschriftung aus Modell, Datenpunkt-Kreise; Netze/Prüfung ignorieren Prinzipblätter | brauchbares Prinzipschema | 3 (Rohrleitung allein ab 0) |
| **5 Ziehen und Ablegen** | DnD aus Katalog und „Im Projekt“ auf beide Blattarten, Geistbild, Spaltenerkennung; DnD auch in der Symbolpalette | Hauptarbeitsweg steht | 2, 3, 4 |
| **6 Abgleich** 🟡 Kern 2026-11-18, Oberfläche 2026-11-19 (Abgleich im Reiter „Prüfen“ mit Aktionen je Befund, Dialog „Aggregat umbenennen“, ein Rückgängig-Schritt für Schema und Modell; offen: Symboltexte, Ken + Fingerabdruck, Datenpunkt-Aktionen) | `msproject::reconcile` mit allen Befunden aus 7.1, Reiter „Abgleich“, Umbenennen über alle Ansichten, Soll/Ist-Datenpunkte | Inkonsistenzen werden gefunden und mit einem Klick behoben | 3, 5 |
| **7 Automatisierung** | Auswahlregeln (Motorschutz, Querschnitt), Elektro-Makro mit Parametern, Aggregateliste, Listen erweitern, Revisions-Anbindung, Katalog-Updates ins Projekt | weniger Handarbeit | 6 |
| **8 Typicals und KI** | Anlagenvorlagen (Heizgruppe gemischt, Lüftungsgerät Zu/Ab mit WRG), Agentenbefehle „Aggregat/Typical aus Katalog“, Katalogsuche für Agenten | ganze Anlagen in Minuten | 7 |

Empfohlene Reihenfolge für schnellen Nutzen: 0 → 1 → 3 → 5 (nur Elektro-Ziel) → 2 → 4 → 6 → 7 → 8. Damit funktioniert schon nach Phase 5 der Ablauf „Pumpe aus dem Katalog in den Elektroplan ziehen“. Das Prinzipschema kommt danach dazu, ohne dass etwas umgebaut werden muss.

### Testfälle (fest einplanen)

- Katalog: Laden/Speichern/Version, defekte Datei, fehlendes Symbol, doppelter Code.
- Modell: Pumpe in Prinzip **und** Elektro ziehen → genau ein Aggregat, zwei Ansichten.
- Umbenennen PU001 → PU005: alle Texte geändert, ein Rückgängig-Schritt, Korpus-Round-Trip sauber.
- Ken-Nummern durch EWF umsortiert (simuliert) → Fingerabdruck findet alle Geräte wieder.
- Gerät im Schema gelöscht → Abgleich meldet „Elektro-Ansicht fehlt“, nicht stilles Entfernen des Aggregats.
- Prinzipblatt mit Rohrleitungen → 0 neue Befunde in „Verbindungen prüfen“, Klemmenplan unverändert.
- Beispielprojekt einlesen → Vorschläge aus vorhandenen Spaltentiteln, keine Änderung am `.ewf` ohne Bestätigung.

## 9. Entscheidungen

| # | Frage | Entscheid (2026-11-17) |
|---|---|---|
| 1 | Wer pflegt den Katalog? | Rolle **Katalogverwalter**, alle anderen lesen nur |
| 2 | Datenpunkt-Norm | **AKS** (Funktionsbuchstaben A/B/R/S/X/Y wie in `datapoints.rs`) |
| 3 | Projektkopie oder Verweis | **Direkter Verweis** auf den Katalog, abgesichert wie in Abschnitt 2, Regel 3 |
| 4 | Prinzipschema-Symbole | **EWF HLK-Technik** reicht, gesetzt als Stempel wie bei EWF (5.1) |
| 5 | Produktdaten | offen. Frage an den Nutzer: Gibt es eine Firmenliste (Excel) der üblichen Pumpen, Antriebe und Fühler? Ohne Liste startet der Katalog nur mit Aggregattypen, Produkte kommen später |
| 6 | Später Server statt Netzlaufwerk | offen, Dateiformat 3.2 erlaubt es ohne Umbau |
