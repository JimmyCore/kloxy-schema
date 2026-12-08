---
status: archived
summary: Symbol library, symbol editor, lists and articles (S1-S9); done, open points in decisions/.
---

# kloxy.ai: Symbolbibliothek, Symbol-Editor, Listen, Artikel (Befund und Plan)

Stand 04.12.2026. Baut auf `firmenstandard-builder-plan.md` (Symbolstil, Kasten), `cad-kern-plan.md` (C6 Symbol-Editor),
`katalog-prinzipschema-plan.md` (Katalog) und `eigenstaendig-durchgaengig-plan.md` (eigene Symbole) auf.

Blick: der Zeichner, der täglich Klemmen, Geräte und Listen braucht. Er will ein Symbol an einem Ort finden, es in
zwei Klicks ändern oder neu anlegen, und Listen, die von selbst stimmen.

## 1. Befund in Kürze

1. **Es gibt keine «eine» Bibliothek.** Geladen werden die Grundsymbole (EWF, `vendor/…/Symbols.ewl`), «Firma Elektro»
   (FE, beim Start neu geschrieben), «Firma SPS» (erzeugt). Der Symbol-Editor schreibt in eine vierte, «Firma HLK» (FH),
   die beim nächsten Start **nicht geladen** wird. «Firma Kasten» (FK) wird bevorzugt, existiert aber nicht.
2. **Klemmen kommen aus drei Quellen**, je nach Weg: Bauteile-Leiste ETX (Grundsymbole), Klemmen-Werkzeug FK sonst ETX,
   Vorlage «Einspeisung» FEX, Vorlage «Leistung» ETX, Feldabgang «erste Firmenbibliothek». Ein Projekt bekommt so
   gemischte Klemmen (Aussehen, Artikelgruppe, Klemmenplan).
3. **Neue Symbole lassen sich kaum anlegen:** kein Knopf «Neu», nur vier Arten (Gerät B, Gerät M, SPS-Kasten, Grafik),
   also keine Klemme, kein Kontakt, keine Spule, kein Kabel, kein Verweis. Felder und Artikelgruppe lassen sich nicht
   setzen. Was gespeichert wird, verschwindet nach dem Neustart (Punkt 1) und erscheint vorher nicht im Explorer.
4. **Listen:** Listenblätter entstehen nur aus einer fremden Vorlage (Schema_A3 im vendor-Ordner); Tabellenblätter
   scheitern, wenn der Formularordner fehlt (bei dir: er zeigt auf `vendor/macschema/…`, den es nicht mehr gibt).
   Eine Liste lässt sich im Programm weder öffnen noch bearbeiten, nur als CSV ausgeben.
5. **Artikel:** drei getrennte Welten (EWF-Artikeldaten `*.txt`, Firmenliste `schemagpt-preise.csv`, Katalog) mit zwei
   verschiedenen CSV-Lesern; der der Firmenliste erkennt Spalten falsch und bricht Zeilen mit Umbruch. Symbol-Import und
   -Export gibt es gar nicht.

## 2. Bugs

Schwere: **A** = Funktion geht nicht / Daten gehen verloren, **B** = falsches Ergebnis, **C** = Ärgernis.

| # | S | Wo | Fehler | Wirkung | Behebung |
|---|---|---|---|---|---|
| B1 | A | `mscore/src/base/symbols.rs` `library_paths` | «Firma HLK» (Ziel des Symbol-Editors) und «Firma Kasten» stehen nicht in den geladenen Bibliotheken; `refresh_library` hängt sie nur bis zum Neustart an | Selbst gezeichnete Symbole sind nach dem Neustart weg aus Explorer, Wähler, Suche; gesetzte Geräte finden ihr Symbol nicht mehr | Alle `<Firma>/Symbole/*.ewl` immer laden (Ordner durchsuchen), nicht nur zwei feste Namen |
| B2 | A | `msproject/src/elektrosymbols.rs` `create_electro_library`, aufgerufen bei jedem Start (`startup.rs:60`) | Schreibt FEX001 … jedes Mal neu | Änderungen am Firmensymbol (z.B. Klemme umgezeichnet) sind beim nächsten Start überschrieben | Mitgelieferte Symbole nur schreiben, wenn sie fehlen oder eine neuere Fassung haben **und** unverändert sind (Prüfsumme in `_kloxy.json` der Bibliothek) |
| B3 | A | `desktop/src/shell/SymbolExplorer.tsx` `treeCache`, `SymbolPicker.tsx` `cache`, `symbolThumb.ts` `bitmaps` | Baum, Zeichenliste und Vorschaubild werden einmal geholt und nie verworfen | Neues oder geändertes Symbol fehlt im Explorer bzw. zeigt das alte Bild und Schattenbild bis zum Neustart | Ereignis «Symbole geändert» (Kern meldet nach `save/edit/delete/import`), das alle drei Caches leert |
| B4 | A | `mscore/src/docs/lists.rs` `list_templates` | Listenblatt (Stückliste, Klemmenplan, Kabelliste, Inhalt) nur aus einem Projekt mit so einem Blatt, sonst aus `MacSchema_Package/…/Schema_A3.ewf` | Im installierten Programm (ohne vendor) «Keine Vorlage gefunden»; sonst wird ein fremdes Blatt ins Kundenprojekt kopiert | Eigene Listenformulare im Firmenordner (`Vorlagen/Listen/*.ewf`), mitgeliefert und beim Start angelegt wie die Elektro-Bibliothek |
| B5 | A | `mscore/src/base/settings.rs` `forms_dir`, `articles_dir`; `plant/pages.rs` `forms` | Gewählter Ordner gilt, auch wenn es ihn nicht gibt; kein Rückfall | Bei dir: `forms_dir` = `vendor/macschema/…/Formulare` (umbenannt) → «Tabellenblatt schreiben» und Änderungsblatt: «Kein Formular gefunden» | Fehlende Ordner wie leer behandeln (Rückfall) und in den Einstellungen rot zeigen; sofort: Feld in den Einstellungen leeren |
| B6 | B | `mscore/src/base/symbols.rs` `is_principle` | Gilt für jede Gruppe mit «firma» im Namen, also auch «Firma Elektro Klemmen» | Firmen-Elektrosymbole gelten als Prinzip-Symbole, rutschen im Wähler (`search` −6) und im Schnelleinfügen (`QuickInsert.tsx` `rank` +4) nach hinten | Prinzip = Sektor HLK/FT/VT oder Bibliothek mit Fachgebiet «Prinzip» (Manifest), nie über den Namen |
| B7 | B | `draw/terminals.rs` `terminal_infos`, `shell/parts.ts` (ETX…), `plant/templates.rs` (FEX und ETX), `msproject/feldabgang.rs` | Jede Stelle sucht ihre Klemme selbst | Gemischte Klemmen in einem Projekt (siehe 1.2) | Eine Funktion `SymbolBook::role("klemme.erste")` über eine Rollentabelle des Firmenstandards (Abschnitt 3.2) |
| B8 | B | `mscore/src/base/symbols.rs` `QUICK` | Schnellauswahl nimmt das erste Symbol, dessen Name «klemme» enthält, in Reihenfolge der Einstellungen | Schnellauswahl zeigt Grundsymbole statt Firmensymbole | Über Rollen (wie B7) |
| B9 | B | `mscore/src/edit/symbol_edit.rs` `KINDS` | Nur `MGer_B`, `MGer_M`, `lMod_000`, Grafik | Keine Klemme, kein Kontakt, keine Spule, kein Kabel, kein Verweis, kein Gerät mit anderem Kennbuchstaben | Arten aus einer Tabelle (Abschnitt 4.2) |
| B10 | B | `symbol_edit.rs` `EditInput`/`SaveInput` | Artikelgruppe (`typ <…>`) und Textfelder nicht setzbar; nur «Felder links anfügen» bei neuen Formen | Neues Symbol hat keine Verbindung zu Artikeln, Felder liegen fest | Artikelgruppe und Felder im Editor (4.3) |
| B11 | B | `msformat/src/pricelist.rs` `parse` | Spalte über «enthält» und erste Fundstelle: `Artikelnummer` wird Typ, `Herstellername` wird Bezeichnung, `Preiseinheit` vor `Preis` wird Preis | Falsch eingelesene Preislisten | Wie `mscatalog::import`: Titel normalisieren, genaue Treffer vor Teiltreffern, Vorschau mit Spaltenwahl |
| B12 | B | `pricelist.rs` `parse` (`text.lines()`), `decode` (Latin-1) | Zeilenumbruch in einer Zelle zerreisst die Zeile; `€`, `–` aus Excel (Windows-1252) werden Steuerzeichen | Kaputte Zeilen, unlesbare Preise | Den Leser des Katalogs nehmen (`mscatalog::import::parse_rows`, `decode_text` mit cp1252) |
| B13 | C | `ArticlePanels.tsx` `importIt`/`exportIt` | Speichert ungespeicherte Änderungen vor dem Import ohne Rückfrage; nur CSV, kein Excel | Überraschung; Excel-Preislisten gehen nicht | Excel über `mscatalog::xlsx`; Rückfrage oder Import in die offene Tabelle |
| B14 | C | `msformat/src/symwrite.rs` `read_groups`, `read_items`, `remove_files` | `read_to_string`: eine nicht-UTF-8-Indexdatei liest sich als leer, danach wird der Index mit einer Gruppe neu geschrieben | Bei fremden Bibliotheken Verlust des Gruppenindex | `text::decode` wie `Library::open`; nie in Bibliotheken ohne Manifest schreiben |
| B15 | C | `msformat/src/symwrite.rs` `write_library` | Schreibt `SECTORS 1` immer neu | Ein zweiter Sektor in einer Firmenbibliothek geht verloren | Sektoren lesen und ergänzen wie die Gruppen |
| B16 | C | `msformat/src/session/listrows.rs` `Kle` | Klemmenplan in der Reihenfolge des Einfügens (KLEMMEN), nicht nach Leiste und Nummer | Klemmenplan ungeordnet, X1:3 vor X1:1 | Sortierung nach Leiste, dann natürlich nach Nummer (Option, EWF-Reihenfolge bleibt wählbar) |
| B17 | C | `CatalogPanels.tsx` `SymbolEditPanel` `goTab` | Leere Zeichnung nur, wenn keine Zeile gewählt ist | «Neues Symbol» kaum auffindbar | Knopf «Neu» (4.1) |
| B18 | C | `RevListPanels.tsx` `ListsPanel` | Zeile «Zum Blatt springen» hat `cursor: default`; Fenster voller Erklärtext | Klick nicht erkennbar; widerspricht «CAD ohne Text» | Listen-Reiter neu (5.2) |

Sofort ohne Code: Einstellungen › Ordner › Formulare leeren (dann gilt `Formulare` neben den Grundsymbolen) und den
Bibliothekspfad `vendor/macschema/…` auf `vendor/ewf/…` stellen.

## 3. Aufbau der Bibliothek (Zielbild)

### 3.1 Bibliotheken und Ordner

```
<Firma>/Symbole/
  Firma Elektro.ewl      FE  Klemmen X, Kontakte 1, Spulen K, Schutz F, Schalter Q/S, Motoren M, Fühler B/R,
                             Melder H, Netzgeräte T, Leiter/Kabel W, Verweise V, Abgänge L, Eigene E
  Firma Prinzip.ewl      FH  Rohrnetz P, Luft L, Fühler B, Antriebe Y, Eigene E   (heute «Firma HLK»)
  Firma SPS.ewl          SP  erzeugt aus Herstellerdaten, nur lesbar
  <weitere>.ewl              eingelesen (Abschnitt 7), z.B. von einem Kunden
  _kloxy.json             je Bibliothek: Fachgebiet (elektro|prinzip|sps), mitgeliefert ja/nein, Prüfsummen
  rollen.json             Rolle → Symbol (3.2)
  ports.json              Namen der Rohranschlüsse (wie heute)
Grundsymbole (EWF)        nur lesbar, im Explorer unter «Weitere Bibliotheken», nicht im Schnellzugriff
```

- **Ein Ort je Sache:** alle Klemmen in `FE/X`, alle Kontakte in `FE/1`. Gruppen folgen den Kennbuchstaben nach
  IEC 81346-2, wie die Grundsymbole (der Zeichner kennt sie).
- **Mitgeliefert vs. eigen:** mitgelieferte Symbole sind schreibgeschützt (Schloss im Explorer). «Ändern» legt eine
  eigene Fassung an (Gruppe gleich, Nummer ab 101) und trägt sie in die Rolle ein. So überschreibt ein Update nie
  eine Firmenanpassung (B2).
- Alle `.ewl` im Firmenordner werden geladen (B1), die Grundsymbole bleiben als Rückfall.

### 3.2 Rollen statt fester Kennungen

Eine Tabelle im Firmenstandard sagt, welches Symbol für eine Aufgabe gilt:

| Rolle | Vorgabe |
|---|---|
| `klemme.erste`, `klemme.folgende`, `klemme.n`, `klemme.pe` | FEX001 … FEX004 |
| `klemme.sicherung`, `klemme.trenn`, `klemme.doppelstock` | neu in FE/X |
| `kontakt.schliesser`, `kontakt.oeffner`, `kontakt.wechsler` | neu in FE/1 |
| `spule`, `schuetz.haupt3`, `motor.3ph`, `ls.1l`, `ls.3l`, `motorschutz` … | FE … |
| `prinzip.pumpe`, `prinzip.ventil2`, … | FH … (heute `QUICK_PRINCIPLE`) |

Benutzt von: Klemmen-Werkzeug, Bauteile-Leiste (`parts.ts` liest die Rollen statt ETX-Listen), Schnellauswahl,
Vorlagen (`templates.rs`), Feldabgang, Typicals, KI-Werkzeuge. Einstellungen › Firmenstandard › Symbole zeigt die
Tabelle mit Vorschau; ein Klick auf die Zeile wählt ein anderes Symbol. Damit ist B7/B8 an einer Stelle gelöst
(Regel «eine Logik je Funktion»).

### 3.3 Symbol-Explorer

- **Oben fix:** Favoriten, Zuletzt, dann die Firmenbibliotheken; «Weitere Bibliotheken» zugeklappt.
- **Filter nach Blattart** (Elektro/Prinzip/SPS) über das Fachgebiet der Bibliothek, nicht über den Namen (B6).
- **Kontextmenü am Symbol:** Setzen, Favorit, Bearbeiten, Kopie in Firmenbibliothek, Im Projekt suchen (zeigt die Geräte),
  Im Projekt ersetzen, Exportieren. Am Gruppen-/Bibliotheksknoten: Neues Symbol hier, Gruppe anlegen/umbenennen,
  Exportieren.
- **Doppelklick** öffnet den Editor, Ziehen setzt wie heute.
- Bleibt live: jede Änderung leert die Caches (B3).

### 3.4 Fachgruppen und Suche (S8, Plan vom 2026-12-07)

**Befund:** Der Explorer zeigt die Ablage (Bibliothek › Sektor › Gruppe), nicht das, was man zeichnet. Oberste
Ebene sind Namen wie «Firma Elektro», «Firma SPS», «Weitere Bibliotheken». Den Motor gibt es in Firma Elektro, Firma
HLK (Antriebe), Firma Kasten und mehrfach in den Grundsymbolen; «motor» liefert viele gleichwertige Treffer.
«Pumpe», «Lüfter», «LS», «FU» finden nichts Passendes. Es gibt vier Suchen mit eigenen Regeln: Explorer (filtert
nur), Einfg (eigene Rangfolge), Symbol-Wähler (`SymbolBook::search`), KI (`search_symbols`, ohne Rangfolge).

**Zielbild:**

- **Fachgruppen statt Bibliotheken.** Die Bibliotheken bleiben Dateien (EWF-Format, Firmenordner), der Explorer
  zeigt Fachgruppen in der Reihenfolge einer GA-Schaltung. Elektro: Einspeisung und Netzgeräte, Schutz, Schalten
  und Steuern, Kontakte, Motoren und Antriebe, Verbraucher, Fühler und Wächter, Melder und Anzeigen, SPS und Bus,
  Klemmen/Kabel/Verweise, Rahmen und Grafik, Weitere, Schrankansichten. Prinzip: Lüftung, Heizung/Kälte/Wasser,
  Ventile und Armaturen, Messen und Regeln, Weitere. Der Trichter zeigt nur die des Arbeitsbereichs.
- **In einer Fachgruppe** zuerst die eigenen Symbole (Firmenordner), die fremden (Grundsymbole, eingelesene)
  zugeklappt je Bibliothek darunter. Die Ablage bleibt als letzter Knoten «Bibliotheken» (Ausgeben, Einlesen),
  bis die Verwaltung in die Einstellungen zieht (S8.4).
- **Fachgruppe von selbst:** zuerst die Art (Kontakt, Klemme, Kabel, Verweis, Modul, Gehäuse), dann Stichwörter im
  Namen, dann die Gruppe der Bibliothek («Relais, Schütze»), dann der Kennbuchstabe (`MGer_M`). Das Stichwort, das
  zuerst im Text steht, gewinnt («Speicherheizgerät mit Lüfter» ist eine Heizung). Ausnahmen und eigene Suchwörter
  in der Begleitdatei `<Firma>/Symbole/einordnung.json` (nach Kennung, wie `ports.json`), gepflegt im Symbol-Editor.
- **Eine Suche** (`msproject::symfind`) für Explorer, Einfg, Wähler und KI. Alle Wörter müssen passen; jedes über
  Kennung, Name, eigene Suchwörter, Synonyme («pumpe» → Motor, «ls» → Leitungsschutz, «fu» → Umrichter), Gruppe der
  Bibliothek, Fachgruppe, Art; `-M` sucht den Kennbuchstaben; Umlaute zählen wie ausgeschrieben. Rangfolge:
  Blattart, eigene vor fremden, Güte (das letzte Glied eines Worts zählt mehr: «Drehstrom**motor**» vor
  «**Motor**schutzschalter»), wie oft gesetzt, kürzerer Name. Schrankansichten nur, wenn man danach fragt.
- **Treffer:** nach Fachgruppe, eigene offen, «Weitere aus Grundsymbole» und «Andere Blattart» zugeklappt am Ende.
- **Familien (S8.3):** Symbole, die dasselbe Ding in Varianten zeichnen (Schütz -10/-01/-11, LS 1L/3L/1LN,
  Drehstrom-Motor 3~/3~ Y∆), sind ein Eintrag. Die Familie ergibt sich aus dem Namen: Stamm und Variante trennen sich
  am Ende (Ziffern, `-`, `~`, `∆`, kurze Grossbuchstaben, Klammern, Lagewörter wie «unten»); gleiche Bibliothek,
  Gruppe, Art und Fachgruppe mit gleichem Stamm sind eine Familie. Von Hand in `einordnung.json` (`familie`,
  `variante`; `-` = keine Familie). Beim Setzen wechselt Tab die Variante am Zeiger (Umschalt+Tab zurück), Drehung
  und Spiegelung bleiben.
- **Bibliotheken verwalten (S8.4):** Einstellungen › Bibliotheken zeigt alle Bibliotheken in ihrer Reihenfolge mit
  Name, ein/aus und Zahl. Die Reihenfolge ist die Rangfolge in Suche, Explorer, KI und beim Nachschlagen nach Namen
  (vor der Güte, ohne Einstellung: Firma Elektro, andere eigene, fremde). Aus heisst: nirgends angeboten, Kennungen und
  gesetzte Symbole gelten weiter. Fremde Symbole mit eigener Fassung (gleiche Art, gleiche Anschlüsse nach Name und
  Lage, gleicher Stamm und gleiche Variante, eine fehlende Variante passt zu jeder) sind ausgeblendet: so gibt es den
  Drehstrommotor nur einmal, «Schütz -01» oder «LS 2L» ohne eigene Fassung bleiben. «Firma Kasten» hat keine
  Sonderrolle mehr (Rollen, Feldgeräte, Rangfolge), «Firma Elektro» löst sie ab.
- **Artikel in der Suche (S8.5):** Ab zwei Zeichen zeigen Explorer und Einfg unter «Artikel» die passenden Artikel
  aus Katalog und Artikeldaten («3RV2» nach Typ, «Grundfos» nach Hersteller, auch Artikelnummer, Bezeichnung,
  Gruppe). Ein Klick setzt das Symbol des Artikels (eigenes Symbol, sonst das erste Symbol seiner Artikelgruppe nach
  Rangfolge der Bibliotheken) mit Typ, Hersteller und Anschlussnamen; ohne Symbol meldet die Statuszeile das.

## 4. Symbol-Editor

Ziel: ein neues Symbol in unter einer Minute, ohne den Umweg über das Blatt.

### 4.1 Aufbau

Eigener Reiter (wie ein Blatt), nicht ein Dialog: links Zeichenfläche mit Raster 20 pt und Einfügepunkt, rechts Eigenschaften.

```
┌ Werkzeuge ─ Auswahl Linie Rechteck Kreis Bogen Vieleck Text │ Anschluss Feld │ Spiegeln Drehen │ Raster 20/10/5 ┐
│                                                                                    │ Name       Klemme Sicherung
│              ┌───┐   Zeichenfläche                                                 │ Art        Klemme, erste
│              │   │   Einfügepunkt ┼, Anschlüsse ●1 ●2                              │ Buchstabe  X
│              └───┘   Felder als Kästen: -X1  Typ  Text                             │ Artikelgr. <XS>
│                                                                                    │ Gruppe     FE/X Klemmen
│                                                                                    │ Anschlüsse 1 (0/0) 2 (0/-40)
│                                                                                    │ Prüfung    ✓ Raster ✓ Namen
└ Neu  Öffnen  Speichern  Als neues Symbol  Im Projekt ersetzen ─────────────────────┴───────────────────────────┘
```

- **Neu** mit Vorlage nach Art: «Klemme», «Kontakt», «Gerät 2 Anschlüsse» … bringt Rahmen, Anschlüsse und Felder
  an den Stellen, die Werkzeuge und Listen erwarten. Der Zeichner zeichnet nur noch die Grafik.
- **Aus Auswahl** (heute Reiter «Auswahl speichern») wird ein Befehl im Kontextmenü des Blatts: «Als Symbol speichern …»
  öffnet den Editor mit der Auswahl.
- **Gerät im Blatt → Symbol bearbeiten** (Kontextmenü), danach «Im Projekt ersetzen» tauscht alle Geräte mit dieser
  Kennung (`mod.swap`, ein Rückgängig-Schritt).

### 4.2 Arten

Tabelle statt `KINDS` (B9), je Art: Kennbuchstabe wählbar, Pflichtfelder, Anschlussregeln.

| Art | `kind` | Pflicht |
|---|---|---|
| Gerät | `MGer_<Buchstabe>` | Kennzeichenfeld |
| Spule / Hauptelement | `MGer_K` | Kennzeichen, Kontaktspiegel-Platz |
| Kontakt (Schliesser, Öffner, Wechsler) | `mKon_NO`/`NC`/`CO` | 2 bzw. 3 Anschlüsse |
| Klemme erste / folgende | `MKle_X` / `mKle_X` | Anschlüsse oben und unten, Klemmennummer-Feld |
| Kabel / Ader | `MKab_W` / `mKab_W` | |
| Verweis, Abgang, Gehäuse | `LGer`, `MAbb`, `MCom` | |
| Grafik | leer | |

### 4.3 Eigenschaften und Prüfung

- Artikelgruppe (`typ <…>`) mit Auswahl aus den vorhandenen Gruppen der Artikeldaten und des Katalogs (B10).
- Felder (`sKen`, `sTyp`, `sBez`, `sTx1…`) mit der Maus setzen und verschieben, Grösse nach Firmenstandard.
- Prüfung beim Speichern: Anschlüsse im Raster, keine doppelten Namen, Pflichtfelder der Art, Rahmen umfasst alles,
  Textgrössen nach Standard. Fehler verhindern nichts, stehen aber rot neben «Speichern».
- Zeichnen: Kreis, Bogen, Vieleck, Spiegeln, Drehen, Kopieren/Einfügen, Fang auf Raster und Endpunkte (wie im Blatt,
  ohne Gleiten).

## 5. Listen

### 5.1 Grundsatz

Eine Liste ist eine **Sicht auf das Projekt**, kein eigener Datenbestand. Jede Änderung in der Liste ruft dieselbe
Kernfunktion wie das Blatt (Kennzeichen, Typ, Klemmennummer, Kabeltyp). Die Listenblätter im Schema folgen von selbst
(Nachlauf nach jedem Schritt, wie Querverweise).

### 5.2 Reiter «Listen»

```
┌ Stückliste │ Geräte │ Klemmen │ Kabel │ E/A │ Bauteile │ Blätter ──────────────────── Suche ▢  CSV  Excel ┐
│ Leiste ▾ -X1                                                                                              │
│ Nr  Klemme  Typ        Ziel innen      Ziel aussen   Kabel   Ader  Blatt                                 │
│ 1   -X1:1   PT 2,5     -Q1:2           -M1:U1        -W1     1     12.4   (Doppelklick = zum Gerät)        │
│ …                                                                                                         │
└ Listenblätter: Klemmenplan Blatt 90–91 (48/60 Zeilen)  [Blätter ergänzen]  [Blatt anlegen]  ─────────────┘
```

- Spalten sortieren und filtern, Zellen bearbeiten (Typ mit Artikelsuche, Klemmennummer, Bezeichnung), Mehrfachauswahl
  + Wert für alle.
- Klemmenplan nach Leiste und Nummer (B16), Leistenwahl oben; «Leiste neu nummerieren» direkt hier (`term.number`).
- «Es fehlen 12 Zeilen» wird zu einem Knopf **Blätter ergänzen**: hängt Listenblätter derselben Art an.
- **Blatt anlegen** aus den eigenen Listenformularen (B4); Tabellenblätter wie heute, mit Formular-Rückfall (B5).
- Ausgabe CSV und Excel (`.xlsx` schreiben: kleiner Schreiber neben `mscatalog::xlsx`).

## 6. Artikel

### 6.1 Ein Artikelstamm

Heute: EWF-Artikeldaten (`*.txt`, nur lesbar), Firmenliste (`schemagpt-preise.csv`), Katalog (Produkte mit ETIM,
Anschlussbild). Ziel: **der Katalog ist der Artikelstamm der Firma.** Preis, Lieferant, Bemerkung werden Felder des
Katalogprodukts; die Firmenliste wird beim ersten Start einmal in den Katalog übernommen (Sicherung bleibt).
EWF-Artikeldaten bleiben eine nur lesbare Quelle, die in der Artikelsuche mit Herkunft erscheint.

Ein Reiter «Artikel» mit Tabelle (Hersteller, Typ, Artikelnr., Bezeichnung, Artikelgruppe, Preis, Lieferant, ETIM,
Status), Filter nach Herkunft, Bearbeiten in der Zelle.

### 6.2 Import und Export

- **Ein Leser** für alles: CSV/TSV (Trennzeichen, Anführungszeichen, Umbrüche, UTF-8/UTF-16/cp1252), Excel, BMEcat
  (B11, B12, B13). Der heutige Assistent des Katalogs ist die Grundlage.
- Spaltenzuordnung mit Vorschau, **gemerkt je Lieferant** (gleiche Kopfzeile → gleiche Zuordnung, ein Klick).
- Abgleich: neu, geändert, unverändert, mit Häkchen je Zeile; Preise mit Datum der Preisliste.
- Export: CSV, Excel, BMEcat (für den Grosshändler), Stückliste des Projekts mit Artikelnummern.

### 6.3 Symbol ↔ Artikel

Die Artikelgruppe des Symbols (`<XL>`) filtert die Artikelauswahl; umgekehrt kann ein Katalogprodukt ein Symbol
nennen (Feld `symbol` gibt es schon). «Gerät setzen aus Artikel»: Artikel suchen, Symbol kommt mit Typ und Anschlussnamen.

## 7. Symbol-Import und -Export

- **Export** (Explorer-Kontextmenü): Symbol, Gruppe oder Bibliothek als `.kloxysym` (Zip: `.ewl`-Ordner mit `_index.txt`,
  `ports.json`-Auszug, `_kloxy.json` mit Herkunft und Prüfsummen). Ein `.ewl`-Ordner allein geht auch (EWF-tauglich).
- **Import:** `.kloxysym`, `.ewl`-Ordner (EWF-Bibliothek eines Kunden), einzelne `.ews`. Vorschau mit Konflikten
  (gleiche Kennung: als neue Nummer, ersetzen, überspringen), Ziel: neue Bibliothek oder Gruppe einer Firmenbibliothek.
- **Zeichnung einlesen:** DXF (es gibt `msformat::dxf` für die Ausgabe) und SVG als Formen in den Editor.
- Im Projekt eingebettete Symbole (`Ext`) lassen sich **aus dem Projekt in die Bibliothek** holen: für Kundenschemata,
  deren Bibliothek fehlt.

## 8. Etappen

| Etappe | Inhalt | Grösse |
|---|---|---|
| S1 Fehler | B1, B2, B3, B5, B6, B14, B15; Tests je Fehler (Bibliothek bleibt nach «Neustart» = neues `SymbolBook`; Firmensymbol bleibt nach erneutem `ensure_own_libraries`; fehlender Formularordner fällt zurück) | 1–2 Tage |
| S2 Rollen | `rollen.json`, `SymbolBook::role`, Klemmen-Werkzeug, Bauteile-Leiste, Vorlagen, Feldabgang, Schnellauswahl darauf; B7, B8. Test: Einspeisung und Leistung setzen dieselbe Klemmenfamilie | 2 Tage |
| S3 Bibliotheksaufbau | Firma Elektro ergänzen (Kontakte, Spule, Sicherungs-/Trennklemme, Melder, Netzgerät …), «Firma HLK» → «Firma Prinzip», Manifest, Explorer-Kontextmenü, Filter nach Blattart | 3 Tage |
| S4 Symbol-Editor | Reiter, Neu nach Art, Arten-Tabelle, Felder, Artikelgruppe, Prüfung, Bogen/Kreis/Vieleck, Im Projekt ersetzen; B9, B10, B17 | 4–5 Tage |
| S5 Listen | Reiter «Listen» mit Tabellen und Bearbeiten, Klemmenplan sortiert, eigene Listenformulare, Blätter ergänzen, Excel-Ausgabe; B4, B16, B18 | 4 Tage |
| S6 Artikel | Katalog als Artikelstamm, Übernahme der Firmenliste, ein Leser, gemerkte Zuordnung, Export; B11–B13 | 3–4 Tage |
| S7 Import/Export Symbole | `.kloxysym`, `.ewl`, DXF/SVG, Symbole aus Projekt holen | 2–3 Tage |
| S8.1 Fachgruppen | Fachgruppen-Tabelle, Einordnung aus Art/Name/Gruppe/Kennbuchstabe, Begleitdatei `einordnung.json`, Explorer nach Fachgruppen, Bibliotheksnamen aus dem Menü, Einordnung im Symbol-Editor (3.4) | 1–2 Tage |
| S8.2 Eine Suche | `msproject::symfind` für Explorer, Einfg, Wähler und KI: Synonyme, Rangfolge, Zählung der gesetzten Symbole, Grundsymbole zuletzt | 1–2 Tage |
| S8.3 Familien | Symbole mit Varianten (Motor 3~/Y∆/2 Drehzahlen, Schütz -10/-11) als ein Eintrag, Variante am Zeiger wechseln (Tab); fertig 2026-12-07 | 2 Tage |
| S8.4 Bibliotheken verwalten | in den Einstellungen: Reihenfolge, ein/aus, einlesen, Namen; doppelte Motoren aufräumen (Firma Kasten ablösen); fertig 2026-12-07 | 2 Tage |
| S8.5 Artikel in der Suche | «3RV2», «Grundfos» finden den Artikel; Klick setzt sein Symbol mit Typ und Anschlussnamen; fertig 2026-12-07 | 1–2 Tage |
| S9 Reste | Fachgebiet je Bibliothek, eigene Fassung als Rolle, Im Projekt suchen, Auswertungen im Reiter «Listen», Test Bezeichnung; fertig 2026-12-08 | 1–2 Tage |

**Stand 2026-12-04:** S1 und S2 gebaut (Zweig `s1-symbole`). S2 anders als oben skizziert: keine eigene
`rollen.json`, die Wahl steht im Firmenstandard (`Standard::symbol_roles`, versioniert wie die übrigen Regeln); die
Rollentabelle mit Vorgaben in `msproject/src/roles.rs`. Klemmen-Werkzeug, Netz und Pakete (N/PE-Klemmen),
Unterbrechungsstellen, Feldabgang (auch KI-Werkzeug), Schnellauswahl, Bauteile-Leiste und der Vorlagen-Bauer fragen
`SymbolBook::role`. Bestehende Vorlagen im Firmenordner ändern sich erst, wenn sie neu gebaut werden. Pakete
(`kits`) suchen Schutz und Verbraucher noch nach Namen.

**Stand S3 (2026-12-04):** Firma Elektro hat jetzt 33 Symbole: Schütze -10/-11, Hilfsschütz -22E, Relais mit zwei
Umschaltern (Spulen mit Kontaktspiegel), Schliesser, Öffner, Umschalter, Hauptkontakt, Überstrom-Hilfskontakt,
Taster Schliesser/Öffner, Leuchtmelder, Netzgerät 24 V DC, Trenn- und Sicherungsklemme. Firmen-Spule und -Kontakte
verknüpfen sich wie die Grundsymbole (Test am Beispielprojekt, auch nach dem Speichern). Die Rollen zeigen zuerst auf
die eigenen Symbole; der Feldabgang der Vorlagen nutzt nur Rollen. Im Explorer steht Firma Elektro oben, die
übrigen Bibliotheken zugeklappt unter «Weitere Bibliotheken»; der Trichter zeigt nur Symbole des Arbeitsbereichs
(Prinzip oder Elektro). Rechtsklick auf ein Symbol: Setzen, Favorit, Bearbeiten (öffnet den Symbol-Editor mit dem
Symbol), Kopie in Firmenbibliothek (gleiche Gruppe, Nummer ab 101, Befehl `sym.edit aktion=kopieren`). Firma Elektro
ist im Symbol-Editor bearbeitbar. **Entscheid:** «Firma HLK» bleibt so heissen. Sie enthält auch elektrische
Feldgeräte (Fühler, Antriebe), nicht nur Prinzipsymbole; ein neuer Name wäre irreführend, und die Kennungen (FH…)
bleiben ohnehin. Offen aus S3: Fachgebiet im Manifest und «als Rolle verwenden» nach dem Ändern, «Im Projekt suchen»
(erledigt in S9, siehe unten).

**Stand S4 (2026-12-05):** Die Arten stehen in einer Tabelle (`msproject::symkinds`: Objektart, Kennbuchstabe,
Pflichtfelder, Zahl der Anschlüsse; B9). «Neu …» legt ein Symbol aus der Vorlage einer Art an (Gerät, Hauptelement
mit Kontaktspiegel, Kontakte, Klemmen, Kabel, Verweise, SPS-Box, Grafik; B17). Die Zeichenfläche setzt und
verschiebt Textfelder (B10), zeichnet Kreis, Bogen und Vieleck, spiegelt und dreht (eine Form um ihre Mitte, ohne
Auswahl alles um den Einfügepunkt). Art mit Kennbuchstabe und Artikelgruppe (Vorschläge aus Artikeldaten und
Bibliotheken) stehen rechts neben der Zeichnung. Beim Speichern prüft der Kern Anschlüsse (Zahl je Art, Raster
2,5 pt, doppelte Namen), Pflichtfelder, Schriftgrössen gegen den Firmenstandard und ob die Zeichnung im Rahmen liegt:
Fehler rot, Hinweise grau, gespeichert wird trotzdem. «Im Projekt ersetzen» stellt alle Geräte mit einem Symbol in
einem Rückgängig-Schritt um (Befehl `sym.edit aktion=ersetzen`, auch für die KI); mit derselben Kennung übernehmen
die gesetzten Geräte eine geänderte Zeichnung. Verknüpfte Prinzipsymbole (`LGer`) bleiben dabei mit ihrem Gerät
verknüpft. Rechtsklick im Blatt: «Symbol … bearbeiten» auf Geräten, «Als Symbol speichern …» auf Geräten und Formen.
**Abweichung:** Der Editor bleibt ein Fenster und wird kein eigener Reiter wie ein Blatt; das kommt mit dem
Dock-Umbau, wenn Fenster als Reiter angedockt werden können.

**Stand S5 (2026-12-05):** Reiter «Listen» unten im Programm (ersetzt das Fenster «Listen»): Stückliste, Geräte,
Klemmen, Kabel, E/A, Bauteile als Tabelle mit Suche, Sortieren je Spalte, Mehrfachauswahl; Doppelklick springt zum
Gerät oder bearbeitet die Zelle. Bearbeitbar sind Artikel (Geräte, Klemmen, Stückliste: alle Geräte eines Typs auf
einmal), Bezeichnung (`sBez`) und Klemmennummer; der Kern ruft dieselben Funktionen wie die Eigenschaften
(`type_apply`, `set_object_text`), ein Rückgängig-Schritt für alle gewählten Zeilen, die Listenblätter folgen.
Klemmenplan nach Leiste und Nummer (B16; Schalter «nach Leiste», die Wahl steht in der Projektdatei, EWF-Reihenfolge
bleibt wählbar); Tabelle und Blatt lesen dieselben Zellen (`ProjectLists`). Leiste wählen und «Nummerieren»
(`term.number`) oben. Listenblätter: ohne Vorlage baut der Kern die Liste selbst (`msformat::session::listobj`) auf
dem Formular der Firma, fehlt jedes Formular, das eigene kloxy.ai-Formular im Firmenordner (B4, B5); als Vorlagen
gelten nur das offene Projekt, `<Firma>/Vorlagen/Listen/*.ewf` und Projekte im Firmenordner, nie mehr das fremde
Beispielprojekt. «Blätter ergänzen» hängt Blätter an, bis die Zeilen reichen (auch Befehl `ergänzen` der Listen). Excel
schreibt `mscatalog::xlsx_write` (ohne weitere Bibliothek). **Entscheid zu 9.4:** In der Tabelle lassen sich Artikel,
Bezeichnung und Klemmennummer ändern, das Kennzeichen nicht: dafür gibt es «Umbenennen» mit Querverweisen. Das
Auswertungen-Fenster ist seit S9 im Reiter.

KI-Werkzeuge für Listen (2026-12-06, `mscore/src/ai/lists.rs`): `read_list` liest nur (ohne Art: Arten, Listenblätter,
ob die Zeilen reichen; mit Art: Tabelle mit änderbaren Spalten und je Zeile die Geräte `syms`, Filter nach Wörtern).
`set_list_cells` (Artikel, Bezeichnung, Klemmennummer) und `add_list_sheets` (ein Blatt oder ergänzen, bis die Zeilen
reichen) rufen `list_set`, `list_add_sheet`, `list_fill` und gehen in den Vorschlag des Auftrags: der Rahmen
`ai_in_proposal` (aus `ai_run_command` gezogen, das ihn jetzt auch nutzt) legt den Vorschlag an, lässt mit `ai_command`
die Sperre für offene Vorschläge durch, faltet die Schritte und nimmt einen eben angelegten Vorschlag bei einem Fehler
still zurück. `export_lists` schreibt Excel, nur in erlaubte Ordner, nie überschreiben. Das Setzen der Bezeichnung
prüft seit S9 ein Fühler der Firma HLK (hat das Feld) in `tests/ai_lists.rs`.

**Stand S6 (2026-12-05):** **Entscheid zu 9.3: der Katalog ist der einzige Artikelstamm.** Produkte dürfen ohne
Aggregattyp (Elektroartikel) und ohne Hersteller sein und haben Bezeichnung, Artikelgruppe, Bemerkung und Preisstand.
Die alte `schemagpt-preise.csv` wird beim ersten Lesen einmal übernommen (freigegeben; Merker
`firmenliste-uebernommen.txt` im Katalog, die Datei bleibt als Sicherung; eine Liste ohne Spalte «Typ» wird nicht
übernommen und gemeldet). Der eigene CSV-Leser der Firmenliste ist weg (`msformat::pricelist` hält nur noch ETIM und den
Zellschutz): alles liest der Import des Katalogs (B11 Spalten nach exaktem Titel, B12 Umbrüche in Zellen, UTF-16,
Windows-1252). Import: Spaltenzuordnung je Kopfzeile gemerkt (`<Katalog>/import-spalten.json`), Häkchen je Zeile,
Preise mit dem Datum der Preisliste (Vorgabe: Änderungsdatum der Datei), BMEcat liest Preise, Aggregattyp wahlweise
«ohne»; vor dem Einlesen wird nichts gespeichert (B13). Ausgabe CSV, Excel und BMEcat (`mscatalog::bmecat_write`), die
Bauteilliste hat die Artikelnummer. Reiter «Artikel» (ersetzt das Fenster «Artikelliste»): Katalog und Artikeldaten
mit Herkunft in einer Tabelle, Zelle per Doppelklick (ein EWF-Artikel wird dabei in den Katalog übernommen), Neu, «Aus
Projekt», Einlesen, Ausgeben. 6.3: die Typwahl am Gerät filtert nach Artikelgruppe in beiden Quellen; «Setzen» nimmt
das Symbol des Artikels (Feld `symbol` am Produkt, sonst das erste Gerätesymbol der Artikelgruppe) an den Zeiger, jedes
gesetzte Gerät bekommt Typ und Anschlussnamen im selben Schritt (`tool.place.article`). Nachtrag: Artikel löschen
(Reiter «Artikel», Knopf «Löschen» mit zweitem Klick; `articles::article_delete`, `Catalog::remove_product` mit
Protokollzeile `v<alt>->v0`): ein Artikel des Katalogs wird endgültig gelöscht, ausser das offene Projekt verwendet
seinen Typ, dann wird er abgekündigt; Artikeldaten von EWF lassen sich nicht löschen. KI-Werkzeuge
(`mscore/src/ai/articles.rs`): `search_article_master` liest nur, `add_article`, `edit_article` (mehrere Felder in
einem Aufruf, Artikeldaten werden dabei übernommen), `delete_articles` (nur auf ausdrücklichen Wunsch),
`take_project_articles` und `export_articles` (nie überschreiben) brauchen das Zeichenrecht und schreiben gleich in den
Katalog. Das `search_articles` der Zentrale (Artikel am Gerät zuweisen) bleibt. Preislisten über die KI (2026-12-06):
`preview_price_list` (liest nur) zeigt Blätter, Kopfzeile, je Spalte Titel, geratene Bedeutung und Beispielwerte und je
Zeile, was geschähe; die KI prüft die Bedeutungen an den Beispielwerten und gibt sie mit `columns` (Spalte → Bedeutung)
neu an. `import_price_list` übernimmt mit denselben Angaben (auch ausgelassene Zeilen, Preisstand) über denselben
Import wie der Assistent und merkt sich die Zuordnung für dieselbe Kopfzeile. Unbekannte Bedeutungen, fehlende Spalten
und eine Tabelle ohne Spalte `typ` sind Fehler statt stiller Lücken.

**Stand S7 (2026-12-05):** Ausgeben im Explorer (Rechtsklick auf Bibliothek, Sektor, Gruppe oder Symbol): als Paket
`.kloxysym` (ZIP mit dem `.ewl`-Ordner samt `_index.txt` und `_kloxy.json`: Format, Herkunft, je Symbol Name, Art,
Anschlüsse mit Ort und CRC-32; die Anschlüsse stehen dort statt in einer eigenen `ports.json`) oder als `.ewl`-Ordner
(ein bestehender wird nie überschrieben). Fenster «Symbole einlesen» (Befehle `SYMBOLEEINLESEN`, `SYMBOLEAUSPROJEKT`,
Rechtsklick im Explorer): Quelle Paket, `.ewl`-Ordner, `.ews` oder die Symbole im offenen Projekt; Ziel eine neue
Bibliothek im Firmenordner (Kennungen und Sektor der Quelle bleiben, so findet ein Kundenschema seine Symbole wieder;
sie lädt beim nächsten Lesen von selbst) oder eine Firmenbibliothek, wahlweise eine Gruppe darin. Vorschau je Symbol
mit Stand (neu, Kennung besetzt, gleich vorhanden, schon geladen) und Handlung: übernehmen (besetzt: nächste freie
Nummer ab 101), ersetzen, überspringen; Gleiches wird vorgeschlagen zu überspringen, Grundbibliotheken sind nur
lesbar, eine falsche Prüfsumme im Paket wird als unlesbar gemeldet. Projekt-Symbole: `msformat::symio` baut die
`.ews` aus der Zeichnung des Blatts (`Ext`) und den Objekten des ersten Geräts nach (relativ zum Einfügepunkt, voller
Stil, ohne Projektverweise, Kennzeichen, Typ und Texte des Geräts; Artikelgruppe `<…>` bleibt). Symbol-Editor:
«Zeichnung einlesen …» nimmt DXF (Linien, Polylinien mit Bögen, Kreise, Bögen, Ellipsen, Splines, Texte; Einheit aus
`$INSUNITS`) und SVG (Grundformen, Pfade mit Kurven und Bögen, Transformationen, Texte; Einheit aus `width` und
`viewBox`) als Formen dazu, um den Ursprung gelegt, grosse Pläne auf 80 pt verkleinert; Schraffuren, Bemassungen,
Bilder werden gezählt und gemeldet. ZIP liest und schreibt `mscatalog::zip` (aus dem Excel-Leser gezogen). KI-Werkzeuge
(`mscore/src/ai/symbols.rs`, gleiche Logik wie das Fenster): `list_symbol_libraries` (Bibliotheken mit Sektoren,
Gruppen, Zahl, beschreibbar) und `preview_symbol_import` lesen nur (auch im Modus «Fragen»); `import_symbols` (Quelle
als ganzer Pfad oder `projekt`, Ziel nach Name, neuem Namen oder Ordner, Gruppe, `only`/`skip`, ersetzen nur mit
`replace`) und `export_symbols` (nach Name der Bibliothek, Sektor, Gruppe oder Symbol, nie überschreiben) brauchen das
Zeichenrecht. Einlesen schreibt gleich in die Bibliothek (kein Vorschlag im Blatt), darum ersetzt es nie ungefragt.
Anhänge im Gespräch tragen keine Pakete; der Nutzer nennt den Pfad. DXF-Blöcke (2026-12-07): `INSERT` setzt die
Formen des Blocks aus `BLOCKS` ein (Basispunkt, Skalierung, Drehung, Spiegelung, Zeilen und Spalten, verschachtelt bis
Tiefe 8, Selbstbezug bricht dort ab); Kreise, Ellipsen und Bögen bleiben solche, solange die Einfügung sie erhält,
sonst werden sie Polylinien. Sichtbare Attributwerte (`ATTRIB`) kommen als Texte, `ATTDEF` und unsichtbare nicht;
unbekannte Blöcke zählen als übersprungen. Text bleibt waagrecht (die Form kennt keinen Textwinkel).

**Stand S8.1 und S8.2 (2026-12-07):** Fachgruppen in `msproject::symgroups` (Tabelle `FACH`, `classify`,
Begleitdatei `Einordnung`), Suche in `msproject::symfind` (`prepare` einmal je Index und Stand, `search`). Das
Symbolbuch bereitet den Index vor (`SymbolBook::prepared`; eigen = im Ordner `Symbole/` des Firmenordners oder
Bibliothek «Firma …»), sucht mit `find_symbols` und zählt jedes gesetzte Symbol (`settings.symbols.uses`, höchstens
400). Symbol-Wähler, Explorer und Einfg (Tauri `symbols_find`) und das KI-Werkzeug `search_symbols` (in der App über
das Symbolbuch, mit Blattart des Auftrags; Treffer mit `group` und `own`) nutzen dieselbe Suche. Explorer: Favoriten,
Zuletzt, Fachgruppen (zu), darin eigene Symbole, fremde je Bibliothek zugeklappt, unten «Bibliotheken» (Ablage mit
Ausgeben und Einlesen). Symbol-Editor: Abschnitt «Einordnung» (Fachgruppe, automatisch oder gewählt, und
Suchwörter), auch für Symbole fremder Bibliotheken. Grundsymbole geprüft: Motoren alle in «Motoren und Antriebe»,
von den Elektro-Grundsymbolen bleibt unter einem Viertel in «Weitere» (Kondensatoren, Widerstände, Dioden);
Hydraulik, Verfahrens- und Sicherheitstechnik bewusst unter «Weitere». Tests: `symgroups`, `symfind` (Einheit),
`tests/symbolsuche.rs` am Beispielprojekt (Baum, Rangfolge, Synonym, Zählung, Begleitdatei, KI).

**Stand S8.3 (2026-12-07):** Familien in `msproject::symfamily` (`split` Name in Stamm und Variante, `families` je
Index und Begleitdatei; Reihenfolge nach Kennung, Name der Variante aus dem Namen, sonst der ganze Name, sonst die
Kennung). `symfind::prepare` trägt die Familie je Symbol, `search` lässt je Familie den besten Treffer stehen (gleich
gut: die erste Variante, oft gesetzt: die gesetzte), `variants` nennt die übrigen. Begleitdatei: `familie` (Name; ein
Symbol, dessen Stamm so heisst, kommt dazu; `-` keine) und `variante`. Symbolbuch: `variants`, `family`; Treffer
(`SymHit`) mit `family` und `variants`, Baum (`TreeSym`) mit `family` (erste Kennung), `family_title`, `variant`.
Befehle `tool.place.variant` (Tab) und `tool.place.variant.back` (Umschalt+Tab) tauschen das Symbol am Zeiger, die
Meldung nennt Variante und Zahl; `tool.place` sagt, wenn es Varianten gibt. Explorer: in den Fachgruppen eine Zeile je
Familie (Name der Familie, leise die erste Variante, Zahl der Varianten), der Pfeil klappt die Varianten auf; in der
Suche ebenso (zu); die Ablage «Bibliotheken» zeigt alle einzeln. Einfg nennt die Varianten im Tooltip. Symbol-Editor:
Familie, «Keine Familie», Variante, Liste der Varianten. KI: `search_symbols` liefert je Familie einen Treffer mit
`family` und `variants` (Kennung und Name). Grundsymbole: Schütz -10/-01/-11, LS 1L bis 3LN, Hilfskontaktblock -01 bis
-02N, Heizung 2ph./3ph./3PE, Schalter 1-2 bis 1-0-2 ML unten; grösste Familie 31 gleich benannte Verteildosen
(Sicherheitstechnik), im Explorer eine Zeile statt 31. Tests: `symfamily` (Einheit, Grundsymbole), `symfind`,
`agent_tools`, `tests/symbolsuche.rs` (Baum, Suche, Tab am Zeiger mit Drehung, Familie von Hand, KI).

**Stand S8.4 (2026-12-07):** Regeln in `msproject::symlibs`: `LibPref` (Schlüssel = Ordnername klein, Name, aus) in den
Einstellungen `symbols.libraries` in ihrer Reihenfolge, `arrange` (Rang, Name, aus je Bibliothek), `own_versions`
(fremdes Symbol → eigene Fassung). `symfind::prepare_with` nimmt die Herkunft je Symbol (`Origin`: eigen, Rang, Name,
aus, ersetzt durch); die Suche überspringt nicht angebotene und ordnet nach Rang statt «eigen»; nicht angebotene bilden
keine Familie. Symbolbuch: `library_prefs`/`set_library_prefs`, `arranged`, `reload` (behält Zuletzt, Zählung, Rollen).
Baum: Bibliotheken nach Rang mit ihrem Namen, ausgeschaltete fehlen, `TreeSym.shadowed`; der Explorer zeigt Doppel nur
in der Ablage. Kern `mscore::symlibs`: `list`, `set`, `add`, `remove` (nur hinzugefügte Ordner), `Workspace::reload_libraries`
(auch für die SPS-Symbole). Oberfläche: Einstellungen › Bibliotheken (an/aus, Name, nach oben/unten, ausgeben, entfernen,
hinzufügen, Symbole einlesen, «Doppelte zeigen»); die Liste unter Ordner ist weg. KI: `list_symbol_libraries` in der
Reihenfolge mit Name, `off`, `hidden_duplicates`. Kasten: keine Sonderrolle in `roles` (Vorgaben ohne FK-Kennungen),
`feldabgang` (Firmenbibliotheken «Firma …» gehen vor, keine ausschliessliche Kasten-Liste), Baum, Nachschlagen
(`insert.rs` nach Rang). Grundsymbole mit eigener Fassung in Firma Elektro: rund 30 (Klemmen, Leiter, Kontakte, LS,
Schütz -10/-11, Drehstrommotor, Motorschutz, Trennschalter, PT100, Abgänge, Verweise). Tests: `symlibs` (Einheit,
Grundsymbole), `symfind`, `symtree`, `tests/bibliotheken.rs` (Liste, Doppel, umbenennen, umordnen, aus, hinzufügen,
entfernen, KI).

**Stand S8.5 (2026-12-07):** Eine Trefferregel für Artikel in `mscore::articles` (`article_matches`: jedes Wort muss
passen; Güte Typ gleich vor Typ beginnt, Artikelnummer, Hersteller, Wortanfang in Typ, Bezeichnung, Gruppe, enthält;
Katalog vor Artikeldaten, Abgekündigte weg). `type_candidates` (Typ-Vorschläge) und `find_articles` (Suche, `ArtHit`
mit Symbol) nutzen sie. Das Symbol kommt aus `symbol_for_article`: eigenes Symbol des Artikels, sonst
`SymbolBook::symbol_of_group` (erstes Symbol der Artikelgruppe, ausgeblendete zuletzt, nach Rang). Befehl
`symbols_articles`; Explorer (Knoten «Artikel» nach den Fachgruppen) und Einfg (Block «Artikel») setzen über
`tool.place.article`, also wie «Artikel setzen» im Katalog. Die KI behält `search_article_master` und `set_article`;
`search_symbols` bleibt bei Symbolen. Test `tests/artikelstamm.rs` (Typ, Nummer, Hersteller, Symbol, ohne Symbol).

**Stand S9 (2026-12-08), Reste aus S3 und S5:**

- **Fachgebiet je Bibliothek:** Einstellungen › Bibliotheken hat je Zeile «Automatisch / Elektro / Prinzip»
  (`symgroups::Field`, in `LibPref.field`). Automatisch erkennt wie bisher am Namen der Gruppe («hlk»); Prinzip macht
  jedes Symbol ohne elektrische Anschlüsse zum Prinzipsymbol, Elektro keines. Es gilt in Suche, Fachgruppen, Explorer,
  Einordnung im Symbol-Editor und «Kopie in Firmenbibliothek» (`SymbolBook::principle_of`, `symgroups::principle_in`,
  `classify_as`, `Einordnung::fach_as`). Die KI sieht je Bibliothek `principle_symbols`. **Abweichung:** kein
  `_kloxy.json` in der Bibliothek; die Wahl steht wie Reihenfolge und Name in den Einstellungen (S8.4), so geht sie
  auch für schreibgeschützte Bibliotheken.
- **Eigene Fassung als Rolle:** «Kopie in Firmenbibliothek» nennt die Rollen des Originals. Rechtsklick auf ein Symbol,
  das eine Fassung des heutigen Symbols einer Rolle ist (`symlibs::is_version_of`: gleiche Art, gleiche
  Anschlussnamen, gleicher Name ohne «(Kopie)», Variante passt), bietet «Für «Rolle» verwenden»
  (`SymbolBook::role_offers`). `symbol_edit::use_for_roles` trägt es als neue Fassung in den Firmenstandard ein, nur
  wenn die Art zur Rolle passt (`roles::kind_fits`).
- **Im Projekt suchen:** Rechtsklick auf ein Symbol listet die Geräte des Projekts mit Kennzeichen und Blatt, ein Klick
  springt hin (`symbol_edit::project_devices`; dieselbe Suche wie «Im Projekt ersetzen»).
- **Auswertungen im Reiter «Listen»:** neue Reiter Adern, Verbindungen, Datenpunkte, Anlagen; eine Funktion
  `table_data` (Listenart oder Auswertung) für Tabelle, CSV und Excel. Der Befehl «Auswertungen» öffnet den Reiter,
  das Fenster und die Befehle `eval_*`, `parts_*` der Oberfläche sind weg. Die Reiterleiste schiebt (HScroll), bei E/A
  und Datenpunkten steht «Steuergeräte …».
- Tests: `tests/bibliotheken.rs` (Fachgebiet, Rollen), `symlibs` (Fassung), `tests/symbol_edit.rs` (Geräte),
  `tests/evaluations.rs` (Reiter), `tests/ai_lists.rs` (Bezeichnung).

Jede Etappe: `tools/check.ps1` grün, ein Commit je Schritt, KI-Werkzeuge (Klemmen setzen, Liste schreiben, Symbol
suchen) zusätzlich am Beispielprojekt `Mehrzweckhalle_Nord.ewf` geprüft. Grössere Etappen (S3–S6) im eigenen
Arbeitsbaum.

## 9. Offene Entscheide

1. **Grundsymbole (EWF) im Explorer:** ~~zugeklappt unter «Weitere Bibliotheken» lassen, oder ganz ausblenden?~~
   Entschieden 2026-12-07 (S8): in den Fachgruppen, je Bibliothek zugeklappt unter den eigenen; in der Suche am Ende.
2. **Bestehende Projekte mit ETX-Klemmen:** so lassen, oder einen Befehl «Klemmen auf Firmenstandard umstellen»
   (Grafik an Ort und Stelle tauschen, siehe Grenze in `firmenstandard-builder-plan.md`)?
3. **Artikelstamm:** ~~Katalog als einzige Firmenquelle (Vorschlag) oder Firmenliste CSV als eigene Datei behalten?~~
   Entschieden 2026-12-05: Katalog (siehe Stand S6).
4. **Listen im Programm bearbeiten:** auch Werte, die im Blatt stehen (Kennzeichen, Klemmennummer), oder nur
   Artikeldaten (Typ, Preis), damit das Blatt die einzige Quelle für Kennzeichen bleibt?
5. **Reihenfolge:** S1 zuerst ist klar; danach S2+S4 (Klemmen und Editor) oder S5 (Listen)?
