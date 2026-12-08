---
status: archived
summary: Company standard, templates, schema builder, folders and symbol style; partly built.
---

# kloxy.ai: Firmenstandard, Vorlagen, Schemabuilder, Ordner, Symbolstil

Stand 24.11.2026. Baut auf `cad-kern-plan.md` (C6 Symbol-Editor) und `entwicklungsplan-ga-engineering.md` (Katalog, Anlagenmodell, Typicals) auf.

## 1. Grundsatz: Qualität entsteht durch Regeln, nicht durch Sorgfalt

Heute hängt die Qualität eines Schemas davon ab, wie genau der Zeichner arbeitet. Das kostet Zeit und streut. Damit Qualität **und** Tempo steigen, setzen wir vier Hebel ein:

1. **Firmenstandard als Datei.** Die Regeln einer Firma stehen in einem Paket im Firmenordner und nicht im Kopf der Zeichner.
2. **Bausteine statt Linien.** Gezeichnet wird mit geprüften Vorlagen, Typicals und Feldabgängen. Einzelne Linien bleiben die Ausnahme.
3. **Builder statt Freihand.** Der Schemabuilder legt die Blätter aus dem Anlagenmodell an. Die KI wählt Bausteine und Parameter, die Geometrie zeichnet sie nicht selbst. So entsteht ein deterministisches und prüfbares Ergebnis.
4. **Prüfung gegen den Standard.** Abweichungen erscheinen als Befund und lassen sich mit einem Klick korrigieren, so wie heute schon bei Verbindungen, Abgleich und Kanaltexten.

EWF-Regel wie bisher: Das `.ewf` bleibt in EWF voll nutzbar. Alles Zusätzliche liegt im Sidecar oder im Firmenordner.

## 2. Symbolstil: Geräte und Klemmen als Kästen

**Befund:** Die EWF-Vorlagen zeichnen Motoren als Kreis, Klemmen als Kreis mit Strich und Feldgeräte als Einzelsymbole. Moderne GA-Schemata zeigen Geräte als **Rechteck mit Anschlussnummern am Rand**, ähnlich der Gerätedarstellung in EPLAN. Klemmen sind dort kleine Kästen mit Nummer. IEC 60617 erlaubt beides. Welcher Stil gilt, ist also ein **Firmenstandard**.

**Warum das ohne Bruch geht:** Jede Seite bettet die Grafik ihrer Symbole ein (`EXTENSION`/`Ext n`). Tauscht man diese Grafik aus und lässt die Anschlusspunkte (`sAns pt`) **exakt gleich**, dann
- hängen alle Leitungen weiter (die Verbindung ist geometrisch),
- zeigt EWF den neuen Stil ebenfalls, denn es zeichnet die eingebettete Grafik.

| Schritt | Inhalt |
|---|---|
| S1 Stilbibliothek | Firmenbibliothek `<Firma>/Symbole/*.ewl` mit Kasten-Varianten. Am Anfang stehen Motor 1~/3~, Pumpe, Ventilator, Antrieb 0–10 V/3-Pkt, Klappe, Fühler 2/3/4-Leiter, Wächter, FU und Klemme. Jede Variante hat dieselben Anschlussnamen wie das Original. |
| S2 Zuordnung | Tabelle `alt → neu` je Symbol, Teil des Firmenstandards (z.B. `ET/M/005 → FIRMA/M/3PH`) |
| S3 Stil umstellen | Befehl „Symbolstil anwenden“ für Blatt, Auswahl oder Projekt. Er tauscht `Ext` und `sign`. Liegen die Anschlüsse anders, wird das Symbol nicht getauscht und erscheint als Befund. Danach erscheint ein grüner Vorschlag, alles in einem Rückgängig-Schritt. |
| S4 Neue Geräte | Die Symbolpalette bietet nur noch Symbole im Firmenstil an. Alte bleiben über „Alle Bibliotheken“ erreichbar. |

**✅ F3 Mechanik gebaut (24.11.2026), S2–S4 ohne die eigentlichen Kasten-Grafiken:**
- `msproject::symstyle`: `scan_page` findet Geräte über die Id in ihrer eingebetteten Grafik und prüft Symbolgruppe und Lage aller Anschlüsse (Reihenfolge zählt). `apply_page` tauscht über `Session::swap_symbol` und sucht nach jedem Tausch neu.
- 4 Tests: Motor ETM017 auf Blatt 11 wird zum Kasten, Kennzeichen bleiben, die Verbindungsprüfung meldet nichts Neues; verschobener Anschluss oder fehlendes Symbol wird nicht getauscht.
- Firmenstandard: `symbol_map` + Regel „Symbolstil“. Tauschbare Geräte ergeben einen Befund je Blatt mit Korrektur, nicht tauschbare je Gerät mit Grund.
- Einstellungen › Firmenstandard › Symbolstil: Tabelle alt → neu mit Anschlussprüfung je Zeile.
- Strg+K „Symbolstil anwenden“ und „Standard prüfen“.
- Neue Symbole entstehen im Symbol-Editor der zweiten Sitzung (C6, `msformat::symwrite`/`symdraw`).
- **✅ S1 Kasten-Bibliothek gebaut (24.11.2026), Stil nach Entscheid des Nutzers:** Geräte aus Variante C, Kabel wie heute, Klemmen als Quadrate 20 × 20 pt (auch einzeln), Gruppe = Funktionsgruppe, leere Zeilen bleiben Lücken.
  - `msproject::kastenlib` erzeugt `<Firmenordner>/Symbole/Firma Kasten.ewl` aus den Grundsymbolen: Art, Artikelgruppe, Name und Anschlüsse (Name, Lage, Reihenfolge) bleiben gleich, Grafik und Textfelder werden neu gezeichnet.
  - 14 Geräte (Motoren 1~/3~, Gleichstrom, Fühler, Thermostate, Frostwächter, Klappenantrieb), 12 Klemmen, dazu 8 neue (Pumpe 1~/3~, Ventilator 1~/3~, Fühler 2-Leiter passiv und 3-Leiter aktiv, Stellantrieb 0–10 V und 3-Punkt).
  - Im alten Stil bleiben Geräte mit Anschlüssen an den Seiten oder in mehr als zwei Reihen: Stern-Dreieck-Motor ETM006, Spezialmotor ETM017, Widerstand zu Motor ETM018. FU und Wächter (ausser Thermostat) fehlen noch.
  - Textfelder: rechts `sKen` Kennzeichen (12 pt), `sTx4` Gruppe, `sBez` Aggregat, `sTx1` AKS, darunter (bei Anschlüssen unten darüber) `sTx2` Hersteller, `sTyp` Typ, `sTx3` Leistung und Strom, `sBem`, `sOrt`. 9 pt Helvetica wie im Standard.
  - Einstellungen › Firmenstandard › Symbolstil › „Kasten-Bibliothek anlegen“ schreibt die Bibliothek, meldet sie an und trägt 14 Zuordnungen ein. Testschalter `--kasten`; Beispiele `kastenbuild`, `symsheet` (Bild aller Symbole), `symprobe`, `kleprobe`.
  - **Kabeladern (24.11.2026, Entscheid des Nutzers):** `cable_from` nimmt die sieben EWF-Kabelsymbole ETW001–007 in die Bibliothek auf (Gruppe W, gleiche Nummern FKW001–007). Zeichnung, Anschlüsse und Art bleiben, die Texte haben die Standardgrössen (Kennzeichen 12 pt, übrige 9 pt, Helvetica). Grund: Die Originale haben 12-pt-Aderbezeichnungen und lösten bei jedem Feldabgang neue Textbefunde im Standard aus. Der Feldabgang und das Agenten-Werkzeug nehmen sie vorrangig. Test: ein gesetzter Feldabgang erzeugt keine neue Textabweichung.
  - **Grenze:** Klemmen sind nicht im automatischen Tausch. Eine Klemmleiste besteht aus Haupt- und Teilklemmen, die über `ref` zusammenhängen. `swap_symbol` lehnt die Hauptklemme ab, und Teilklemmen einzeln zu tauschen löste ihren Bezug. Neue Leisten nutzen die Quadrate. Bestehende Leisten umstellen geht nur mit einer Grafik-Umstellung an Ort und Stelle (Ext, Rahmen und Textlagen ändern, nichts löschen). Das ist noch nicht gebaut.
  - Beispielschema: getauscht wird 1 Gerät, die Verbindungsprüfung meldet danach nichts Neues. In echtem EWF ist die Bibliothek noch nicht geöffnet (Mac-Test offen).

Voraussetzung ist der Symbol-Editor (C6). Die Kasten-Symbole lassen sich weitgehend erzeugen: Rechteck, Anschlüsse in festem Raster am Rand, BMK oben links, Typ und AKS in festen Textplätzen.

## 3. Klemmen- und Feldabgänge sauber auslegen

**Befund:** Klemmen, Kabel und Feldgeräte liegen frei auf dem Blatt. Höhen und Abstände wechseln von Pfad zu Pfad.

**Regel (Teil des Firmenstandards):** Jedes Blatt mit Feldabgängen hat drei feste Bänder:

```
  ── Schrank ─────────────────────────  (Schütz, Relais, SPS-Kanal)
  ── Klemmenlinie  y = K ─────────────  Klemmen als Kästen, eine Klemme je Ader, Raster 10 pt
  ── Kabel        y = K − 30 ─────────  Kabelsymbol mit Kabelnummer, Typ, Aderzahl
  ── Feldgerät    y = K − 60 ─────────  Gerätekasten, Anschlüsse oben, AKS + BMK
```

| Funktion | Inhalt |
|---|---|
| Feldabgang (Baustein) | Ein Klick: SPS-Kanal oder Schütz → Klemmen → Kabel → Feldgerät, senkrecht in einem Pfad. Klemmennummern laufen auf der Leiste weiter (`number_pasted_terminals`), das Kabel bekommt die nächste Nummer. |
| „Abgänge ordnen“ | Bestehende Blätter: Klemmen auf die Klemmenlinie, Kabel und Feldgeräte in ihr Band, gleiche Abstände. Leitungen gehen mit (`move_with_wires`). Nutzt `tidy`/`arrange`. |
| Klemmen im Schrank | Klemmenleisten-Ansicht je Leiste (X1, X2 …) mit Brücken, Reserven und Ziel. Sie wird aus dem Schema gerechnet, gezeichnet wird sie nicht. Die bestehende Klemmenplan-Rechnung bleibt die Quelle. |
| Prüfung | Befunde: Klemme nicht auf der Klemmenlinie, Lücke oder doppelte Nummer, Kabel ohne Typ, Aderzahl kleiner als die belegten Adern, Feldgerät ohne AKS. |

**✅ F4 gebaut (24.11.2026), nach der Antwort des Nutzers „Klemmen und Feldgeräte darunter“:**
- Bänder wie im Beispielschema (Blatt 11: Klemmen 454, Kabel 414, Motor 394): Kabel 40 pt, Feldgerät 60 pt unter der Klemmenlinie. Einstellbar im Firmenstandard (`Bands`).
- `msproject::feldabgang`: `plan` (Klemmen, Kabeladern, Gerät und Leitungen, Anschlüsse nur in einer Reihe oben), `terminal_rows`, `snap_line` (rastet auf eine Klemmenreihe bis 60 pt daneben ein), `check_bands`.
- Prüfregel „Feldabgänge“ im Standard: mehradrige Kabel (drei und mehr Teile im 20-pt-Abstand) genau unter Klemmen liegen `Kabel` unter der Linie; Korrektur durch Verschieben. Einadrige Kabel im Steuerstromkreis bleiben frei (Blatt 12 hat sie in Reihe mit Klemmen im 20-pt-Abstand).
- Baustein Strg+K „Feldabgang: Motor 3~, Pumpe, Ventilator, Fühler, Stellantrieb …“ (`msedit/src/sheet/fieldkit.rs`): Geisterbild unter dem Zeiger, ein Klick setzt Leitungen, Gerät, Kabel (Adern 1…n nummeriert) und Klemmen (setzen die Leiste fort, PE und N mit eigenen Klemmen). Raster 10 pt vom Blattnullpunkt. Ein frisch gesetzter Abgang ergibt 0 Befunde im Standard.
- Die Firmenbibliothek „Firma Kasten“ hat Vorrang bei Klemmen (Terminal-Werkzeug) und bei den Paketen unter den Schienen.
- Testschalter `--field "Motor 3~@x,y"` (nach `--kasten`), Beispiele `pageprobe` (Geräte eines Blatts), `pagesvg` (Ausschnitt eines Blatts als Bild).
- **Nicht gebaut:** „Abgänge ordnen“ für Feldgeräte (nur Kabel und Klemmenlinie werden geprüft, die Geräte nicht), Verbinden der Leitungsstücke mit Schütz oder SPS-Kanal (danach „Verbinden“ oder Autoconnect), Wahl des Kabeltyps und der Aderzahl, Geräte mit Anschlüssen oben und unten.

## 4. Firmenstandard als Paket

Ordner `<Firma>/Standard/` (Netzlaufwerk möglich), versioniert. Das Projekt merkt sich die Version, mit der es begonnen wurde, und meldet neuere.

| Teil | Inhalt | heute |
|---|---|---|
| Formulare, Logo, Firmentexte | Schriftfeld, Deckblatt | vorhanden (Firmenprofil) |
| Symbolstil | Bibliothek + Zuordnung (Abschnitt 2) | neu |
| Blattbänder | Klemmenlinie, Abstände, Pfadraster (Abschnitt 3) | neu |
| Kennzeichnung | Kennbuchstaben-Profil, AKS-Profil, Querverweisformat | teilweise |
| Texte | Textstile je Textart (BMK, AKS, Klemme, Pfadtitel): Grösse, Schrift, Lage | neu |
| Linien | Leitungsbreite, Aderfarben je Potential, Steuerleitung gestrichelt … | teilweise |
| Bausteine | Netze, Pakete, Typicals, Feldabgänge (`.ewd` wie Firmenmakros) | vorhanden (Netze/Makros) |
| Vorlagen | Projekt- und Blattvorlagen (Abschnitt 5) | eine Projektvorlage |
| Ordnervorlage | Standard-Ordnerbaum (Abschnitt 7) | neu |
| Prüfregeln | welche Befunde gelten, als Fehler oder Hinweis | neu |

**✅ F2 gebaut (24.11.2026):**
- `msproject::standard` (Regeln, `check`, `learn`, `apply_fixes`, Versionen mit Schutz gegen gleichzeitiges Speichern, 5 Tests am Referenzprojekt). Beispiel `cargo run -p msproject --example stdcheck -- <ewf> [Firmenordner] [--learn]`.
- Reiter Prüfen › „Standard“ (`panels/standardui.rs`): Befunde je Blatt und Regel zusammengefasst, einzeln oder alle auf einmal korrigieren (ein Rückgängig-Schritt), Kennbuchstaben nur einzeln.
- Einstellungen › Firmenstandard: Regeln, „Aus Schema übernehmen“, „Als Version N speichern“ mit Notiz, Änderungslog. Bearbeiten nur mit Häkchen Standardverwalter (`settings.paths.standard_manager`).
- Das Projekt merkt sich die geprüfte Version (`<Name>.schemagpt/standard.json`) und meldet neuere.
- Die Ordnervorlage des Standards speist „Vorschlag anlegen“ im Reiter Ordner.
- Testschalter `--std [--std-run [--std-fix]]`, `--settings standard`.
- Am Referenzprojekt mit den dort häufigsten Werten: 9 Befunde (z.B. Blatt 11: 21 Anschlusstexte 7 statt 9 pt, Blatt 13: ArialNarrow statt Helvetica), nach „alle korrigieren“ 0.
- Grenzen: Texte nur je Textart, nicht je Gerätefamilie (Klemmen-BMK und Geräte-BMK gelten gleich); keine Regel für freie Texte, Aderfarben, Klemmenlinie mit fester Höhe (kommt mit F4); kein Rückgängig für Standard-Änderungen selbst (dafür Versionen).

**Pflege:** Die Seite „Firmenstandard“ (Einstellungen › Firma) darf nur bearbeiten, wer die Rolle Standardverwalter hat, wie heute beim Katalogverwalter. Alle anderen lesen nur. Über ein Änderungslog lassen sich Stände vergleichen.

**„Standard prüfen“:** Eine vierte Ansicht im Reiter Prüfen. Sie listet je Blatt die Abweichungen und bietet „n korrigieren“ als einen Rückgängig-Schritt an. Damit lassen sich auch alte EWF-Projekte schrittweise auf den Standard bringen.

## 5. Vorlagen

| Art | Inhalt |
|---|---|
| Projektvorlage | `.ewf`-Gerüst (Deckblatt, Inhaltsverzeichnis, Einspeisung, Listenblätter) + Sidecar (Profile, Ordner). „Neues Projekt“ fragt die Projektdaten ab und füllt das Schriftfeld. |
| Blattvorlage | einzelnes Blatt mit Formular, Pfadtiteln und Bändern, z.B. „Steuerung 8 Pfade“, „Feldabgänge“, „SPS-Karte 16 DI“ |
| Typical | parametrisierter Baustein: Platzhalter `{AKS}`, `{Leistung}`, `{Kanal}`. Wahlteile wie „mit Reparaturschalter“ werden beim Einsetzen abgefragt. Der Typical bringt seine Datenpunkte mit (Katalog `datapoints`). |

Alle drei liegen im Firmenstandard. „Als Vorlage speichern“ steht im Kontextmenü von Projekt, Blatt und Auswahl.

## 6. Schemabuilder

Assistent in drei Schritten, Ergebnis als grüner Vorschlag:

1. **Was:** Anlage aus dem Anlagenmodell oder neu: Aggregate (Pumpe, Ventilator, Fühler …) mit Parametern.
2. **Wie:** je Aggregat Typical und Feldabgang. Vorschlag aus Katalog-Typ und Standard, umstellbar.
3. **Wohin:** Blattaufteilung. Leistung, Steuerung, SPS-Karten und Feldabgänge, Pfade je Blatt, Startnummer, Ordner.

Der Builder setzt die Bausteine in die Pfade, bricht bei vollem Blatt auf ein neues um und vergibt die Kennzeichen. Er nummeriert Klemmen und Kabel, setzt Verweise und füllt Kanaltexte aus der AKS. Danach laufen alle Prüfungen. **Zweiter Lauf:** Ändert sich die Anlage (ein Fühler mehr), schlägt der Builder nur die Differenz vor. Handarbeit bleibt erhalten, weil die Verknüpfung an der AKS hängt.

**KI-Anbindung:** Neues Agenten-Werkzeug `build_schema(plan)`. Der Agent füllt den Plan aus einer Beschreibung oder einer Excel-Liste. Der Builder zeichnet. Das ist schneller, billiger (wenige Werkzeugaufrufe statt hunderten) und immer standardkonform.

## 7. Reiter „Ordner“ ✅ F1 gebaut (24.11.2026)

**Umgesetzt** als dritte Ansicht im Reiter Blätter (Liste | Struktur | Ordner), weil ein sechster Reiter in der linken Spalte keinen Platz hat.
- Logik in `msproject::folders` (8 Tests), Oberfläche in `msedit/src/shell/foldersui.rs`.
- Bedienung:
  - Blätter ziehen, mit Strg kopieren.
  - Ordner ziehen: auf die obere Kante = davor, sonst hinein, auf die freie Fläche = oberste Ebene.
  - Doppelklick oder F2 benennt um.
  - Kontextmenüs: „Aktuelles Blatt hinzufügen“, „Hinzufügen zu“, „Aus Ordner nehmen“, „Ordner löschen“ (die Blätter bleiben).
  - Filter-Ordner (Anlage, Ort, Nummern von–bis, Titel enthält).
  - Gruppe „Nicht einsortiert“, „Vorschlag anlegen“ (DEFAULT_TREE).
- Fehlende Blätter werden als „fehlt“ markiert und lassen sich entfernen.
- Testschalter `--tab folders`, Strg+K „Liste: Ordner“.
- Offen: Ordnervorlage aus dem Firmenstandard (F2), „Blätter nach Ordnern sortieren“, Rückgängig für Ordneränderungen.

Ursprüngliche Planung:

Ein eigener Baum des Zeichners, unabhängig von der Blattreihenfolge.

- Ordner anlegen, umbenennen und verschachteln. Blätter per Ziehen hineinlegen. Ein Blatt darf in mehreren Ordnern liegen, die Ordner wirken als Sammlungen.
- **Intelligente Ordner** zeigen Blätter nach Filter, z.B. „Anlage =L01“, „Blätter mit Befunden“, „seit Revision B geändert“, „Listenblätter“.
- Gespeichert in `<Name>.schemagpt/ordner.json`, nie im `.ewf`. Anker ist die Blatt-Identität (Pge-Eintrag + Fingerabdruck aus Titel und Inhalt). Benummert kloxy.ai Blätter um, wandern die Ordner mit. Nach Änderungen in EWF ordnet der Fingerabdruck neu zu, unsichere Fälle erscheinen als Befund.
- Ordnervorlage aus dem Firmenstandard, z.B. „01 Leistung / 02 Steuerung / 03 SPS / 04 Feld / 05 Listen“.
- Die Blattreihenfolge bleibt im Reiter „Blätter“. Optional: „Blätter nach Ordnern sortieren“ als einmaliger, sichtbarer Befehl mit Vorschau.

## 8. Dunkles Blatt ✅ (24.11.2026)

Einstellungen › Darstellung › Blatt: Hell / Dunkel / Wie Oberfläche. Auch per Strg+K („Blatt: dunkel“), Testschalter `--paper light|dark|auto`. Es gilt nur für den Bildschirm: Datei, PDF, DXF und Druck bleiben schwarz auf weiss. Grautöne werden gespiegelt, Farben behalten ihren Farbton und werden aufgehellt. Logos werden nur leicht gedämpft. Umsetzung: `sheet/canvas.rs` (`ink`, `paper`, `set_sheet_dark`), gesetzt je Bild in `main.rs`.

## 9. Reihenfolge

| Etappe | Inhalt | Nutzen |
|---|---|---|
| F1 | Ordner-Reiter (Abschnitt 7) | sofort im Alltag, klein, ohne Abhängigkeit |
| F2 | Firmenstandard-Paket + „Standard prüfen“ mit ersten Regeln (Textstile, Klemmenlinie, Kennzeichnung) | Qualität in laufenden Projekten |
| F3 | Symbol-Editor (C6) + Kasten-Bibliothek + „Symbolstil anwenden“ | neues Erscheinungsbild, auch in EWF |
| F4 | Feldabgang-Baustein + „Abgänge ordnen“ | Tempo + saubere Klemmen |
| F5 | Blatt- und Projektvorlagen, Typicals mit Platzhaltern | Tempo |
| F6 | Schemabuilder + KI-Werkzeug `build_schema` | grösster Hebel, braucht F2–F5 |

## 10. Offene Fragen

1. **Kasten-Stil:** Gibt es ein Beispielblatt (PDF/Bild) im gewünschten Stil, z.B. von einem anderen Büro oder aus EPLAN? Sonst entwerfe ich 2–3 Varianten zum Auswählen.
2. **Klemmenlinie:** Sitzen bei euch die Klemmen unten im Blatt und darunter die Feldgeräte, oder gibt es eigene Blätter „Feldabgänge“?
3. **Ordner:** Darf ein Blatt in mehreren Ordnern liegen (Sammlungen) oder nur in einem (wie im Dateisystem)?
4. **Standardverwalter:** Pflegt eine Person den Standard, oder darf jeder Zeichner ändern?
