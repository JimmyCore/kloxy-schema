# EWF – Dateiformat (Analyse)

Stand: 2026-11-12, untersucht an EWF 7.1 sowie `MacSchema_Data.zip` und `MacSchema_Package.zip`
von https://www.macschema.ch/Website/Downloads.html.

> Inoffizielle Analyse. Straumann Software dokumentiert oder unterstützt das Format nicht. Ein Update kann es jederzeit ändern.

## Software

- EWF Light / Plan / Pro, Version 7.1.0, macOS ≥ 13.0
- Das Programm ist **nur für Intel (x86_64)** gebaut und läuft auf Apple Silicon über Rosetta 2
- Es gibt **keine Skript-Schnittstelle**: kein `.sdef`, kein AppleScript, keine API
- Bekannte Dokumenttypen (aus `Info.plist`):

| Endung | Typ | Format |
|---|---|---|
| `.ewf` | Schematic (Projektordner) | Ordner |
| `.ewm` | Main (Projektdatenbank im `.ewf`) | Text |
| `.ewd` | Document (eine Schaltplanseite) | Text |
| `.ewp` | Page (Formular / Blattkopf) | Text |
| `.ews` | Symbol | Text |
| `.ewl` | Library (Ordner mit Symbolen) | Ordner |
| `.ewa` | Articles (Artikelstamm) | **binär** |
| `.ewc` | Clip (Ausschnitt / Makro) | **binär** |

Exportiert bzw. importiert werden außerdem DXF, SVG, PDF und Text.

## Allgemeiner Aufbau der Textdateien

1. **Kopf mit 256 Byte.** Er beginnt mit `00 00 01 00`, danach folgt eine Kennung:
   - `xProv100`, `xDocv100`, `xSymv100` stehen für das Textformat (`x`)
   - `eArtv100`, `eClpv001` stehen für das Binärformat (`e`)
   - Danach stehen Kürzel (`STRE` / `STRP`), Datum, eine Nummer (`0000-E01`), Name, Programmversion und macOS-Version. Der Rest ist mit Nullbytes aufgefüllt.
2. **Ab Byte 256** folgt Klartext:
   - Zeilenenden sind **LF**. *(Korrigiert am 2026-11-12: CR steht nur innerhalb mehrzeiliger Texte.)*
   - Der Zeichensatz ist **UTF-8**. Seiten deklarieren das mit `coding UTF8`, `main.ewm` nicht. Nur ältere Symbole sind MacRoman.
   - `PREVIEW pdf` / `data N` / N Byte PDF / `END`: Die Vorschau ist längenpräfixiert. In Symbolen steht nur `PREVIEW pdf` + `END`.
3. Die Abschnitte heißen `GRAPHIC`, `OBJECTS n`, `TYPES n`, `LAYERS n` … und enden jeweils mit `END`. Die ganze Datei endet mit `EOF`.
   Nach `EOF` stehen bei manchen Dateien Reste älterer Versionen, weil ohne Kürzen überschrieben wurde. Diese Bytes werden ignoriert.
4. Objekte stehen zwischen `Obj <Typ>` und `End`. Darin steht je Zeile ein Schlüssel mit Wert.
5. **Texte sind längenpräfixiert:** `text N` / `Text N` / `data N`, danach folgen N **Bytes** und ein LF.
6. **Zahlen** werden durch ein Leerzeichen getrennt, aber ohne Leerzeichen vor einem Minus: `frame -4-4 20 8`, `Line 15 3 15-3`.
   Höchstens 4 Nachkommastellen, `fkind` rechtsbündig mit Breite 2 (`fkind  8`).

Ein verlustfreier Reader/Writer steht in `kloxy-rs/crates/msformat`. Alle 11 319 Textdateien werden byte-identisch zurückgeschrieben.

## Stil-Attribute gelten weiter („sticky“)

`lcaps ljoin lsize lkind lcolor fkind fcolor tfont tface tsize tjust tline tcolor rotate` gelten für **alle
folgenden Objekte**, bis sie neu gesetzt werden. EWF schreibt sie nur, wenn sich der Wert ändert.

- Welche Attribute ein Objekt nutzt, hängt vom Typ ab:
  - Linien: `l*`
  - Flächen: `l*`, `f*`, `rotate`
  - Texte (`Text`, `Feld`, `sKen`, `sAns` …): `t*`, `rotate`
  - `SBeg`: `rotate`
- Startwerte: `lkind 0`, `tjust 0`, `tface 0`, `rotate 0`. Alle anderen Attribute werden beim ersten Gebrauch immer geschrieben.
- Folge beim Bearbeiten: Wer ein Objekt löscht oder einfügt, muss den Folgeobjekten fehlende Attribute neu setzen.
- Werte:
  - `fkind`: `0` leer, `1` Füllfarbe, `8` weiß, `HLf_4` Schraffur
  - `lkind`: Strich/Lücke in pt (`13_3`, `16_3_1_3` Strichpunkt)
  - `tface`: Bit 1 fett, Bit 2 kursiv
  - Farben: `&00RRGGBB` oder `0` für schwarz
- Gedrehter Text (`rotate 90`) wird an der Rechteck-Ecke verankert, die Ausrichtung ist gespiegelt
  (geprüft gegen die PDF-Vorschau).

## Koordinaten und Symbolgrafik

- Seiten: Einheit pt, Ursprung unten links, y zeigt nach oben. `main.ewm` speichert y von oben: `pt_main.y = Papierhöhe − pt_seite.y`.
- `lage 11.4` bedeutet Blatt 11, Spalte 4. Die Spalten sind 200 pt breit (`paths`) und beginnen bei `zero`.
- `EXTENSION`: Jede Seite bettet die Grafik aller verwendeten Symbole ein (`Ext n`). Objekte verweisen darauf mit `ext n`.
  - `cnt` = Anzahl der Objekte, die die Grafik verwenden (im Korpus 739 von 739 bestätigt).
  - Jede Drehlage ist eine eigene, schon gedrehte Grafik.
- Stream-Befehle:
  - `Line x1 y1 x2 y2`
  - `Rect`, `Oval`, `RRect` (+`radius`) mit `x y w h`
  - `Arc x y w h start sweep`: 0° oben, im Uhrzeigersinn (QuickDraw)
  - `Poly n` / `CPath n` (kubische Bézier, 1+3k Punkte) / `QPath n`, jeweils mit `pt`-Zeilen bis `end`
  - `rect` + `Text N`
  - `Point`
  - `Comp rail`
- Light-Dokumente speichern Symbole als reine Grafik (`Obj Pict`, `type stm`). Pro-Seiten verwenden Gerätegruppen: `SBeg` … `SEnd`.

## Projekt (`Name.ewf/`)

```
Schema_A3.ewf/
  main.ewm        Projektdatenbank
  0001.ewd …      eine Datei pro Seite (Dateiname = Seitennummer)
  QuickLook/      Vorschau
```

### `main.ewm`: Abschnitte

| Abschnitt | Inhalt | Beispiel |
|---|---|---|
| `PAGES n` | Seitenliste | `Pge 1 / num 1 / fmt A3_quer / anl LC31.D2 / ort 3E2 / txt Deckblatt` |
| `TYPES n` | Verwendete Artikeltypen mit Anzahl | `Typ 1 / cnt 6 / typ UT 6` |
| `KENNZEICHEN n` | Betriebsmittelkennzeichen | `Ken 1 / used 8 / kind MAbb_K / fun E / num 1 / anl … / ort … / txt k1E` |
| `SYMBOLS n` | Alle platzierten Symbole über alle Seiten | `Sym 1 / sign ET6035 / kind MAbb_@ / lage 10.1 / pt 140 894 / pge 3 / ken 1 / name … / ans L1 …` |
| `KLEMMEN n` | Klemmen und ihre Zuordnung | `Kle 1 / kle 2 0 / kab 12 0 / ext 1 0 / int 17 1` |
| `CONNECT n` | Verbindungen (im Beispiel leer) | |
| `CABINET n` | Schaltschrank-Disposition | `Box 3E2 / cnt 74 / sym 28 …` (Verweise auf `Sym`) |
| `EXTENSION n` | unklar | |

### Seite (`0001.ewd`): Objekte

| Objekt | Bedeutung (abgeleitet) |
|---|---|
| `SBeg` … `SEnd` | Klammer um ein platziertes Gerät (`bound x y w h`) |
| `Symb` | Symbolinstanz: `pt`, `kind`, `rect`, `sym` (Index), `ref`, `ext`, `typ` |
| `sAns` | Anschluss: `pt` (Koordinate), `kind`, `text` (z. B. `U1`) |
| `sKen` | Betriebsmittelkennzeichen (BMK), z. B. `-X1` |
| `sTyp`, `sBez`, `sOrt`, `sTx1`, `sLge`, `sBem`, `sQue` | Typ, Bezeichnung, Ort, Text, Lage, Bemerkung, Querverweis |
| `Line` | Leitung als Koordinaten: `line x1 y1 x2 y2` |
| `*_lck` (`Line_lck`, `Text_lck`, `Feld_lck`, `Logo_lck`, `Rect_lck`) | Gesperrte Formularelemente (Blattrahmen, Schriftfeld) |

Eine Verbindung zwischen Leitung und Anschluss entsteht vermutlich **geometrisch**: Der Endpunkt der Leitung liegt auf dem `pt` des Anschlusses. Das ist noch nicht bestätigt.

### Beziehungen Seite ↔ `main.ewm` (geprüft am Beispielprojekt)

- Jedes Objekt einer Gerätegruppe trägt `sym i` = `Sym i` in `main.ewm`. Ausnahme: `sQue` und `SBeg`/`SEnd` tragen kein `sym`.
- `Sym`-Nummern sind lückenlos (1…172). `pge` ist der `Pge`-Index, nicht die Blattnummer.
- `Symb ref` / `Sym sym` verweisen auf den Partner bzw. das Hauptgerät. Beispiel: Eine Klemme ohne BMK zeigt auf die Klemme mit BMK.
- `Ken` hat die Felder `txt` (BMK ohne `-`), `num` (Zahlanteil), `kind`, `anl`, `ort` und `used`. `used` enthält auch Verwendungen außerhalb von `SYMBOLS`.
- `KLEMMEN`: `Kle k` mit `kle|kab|ext|int <Sym> <Index>`. In `Sym` verweist `kle k` darauf.
- Symbolarten: `M…` Haupt (mit BMK), `m…` Zusatz (ohne BMK), `L…`/`l…` Kontakt/Verweis.
  `_X` am Ende ist der Kennbuchstabe (`MKon_K`, `mKle_X`).

## Symbol (`.ews`)

Ein Beispiel ist der Drehstrom-Motor `ET/M/005.ews`:

```
GRAPHIC        Zeichnung (Line, Oval …) in pt
OBJECTS 9
  Obj Symb     kind MGer_M, rect, typ <M3L>
  Obj sKen     Platzhalter für BMK
  Obj sOrt
  Obj sAns     pt -20 0, text U1
  Obj sAns     pt   0 0, text V1
  Obj sAns     pt  20 0, text W1
  Obj sAns     pt  40 0, text PE
  Obj sTyp
  Obj sTx1
TYPES 1
```

## Artikel-Import (`.txt`)

Die Datei ist Tabulator-getrennt mit Kopfzeile:

```
Gruppe  Typ  Bezeichnung  Nummer  E-No  Leistung P  Strom I  Spannung U  Verlust [W]
Querschnitt  Preis  Hersteller  Lieferant  Montage  m [kg]  B [mm]  H [mm]  T [mm]  Symbol  Bemerkung
```

Beispiele dafür liegen unter `vendor/ewf/referenz/MacSchema_Data/Artikeldaten/`.

## Offene Fragen / nächste Tests

- [ ] Baut EWF `main.ewm` beim Öffnen neu auf, oder müssen Seiten und `main.ewm` konsistent geschrieben werden?
- [ ] Ist das `PREVIEW pdf` optional?
- [x] Bedeutung von `ref`, `ext`, `sym` in `Symb` und der Felder in `KLEMMEN` (siehe oben)
- [ ] Wird die Kopfzeile geprüft (Nummer `0000-E01`, Versionsangaben)?
- [ ] Erster Schreib-Test auf dem Mac: Kopie des Beispielprojekts minimal ändern (BMK-Text) und öffnen
- [ ] Beim Hersteller nachfragen: Erlaubnis, Dokumentation, Formatstabilität, native Apple-Silicon-Version
