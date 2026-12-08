---
status: archived
summary: Heuristic UX audit of the Tauri frontend (2026-12-02) with findings by severity.
---

# Frontend-Analyse kloxy.ai (Tauri), 2026-12-02

Methode: heuristische Prüfung (Nielsen, ISO 9241-110) am laufenden Programm, Prüfstand 1280×800 (13", Bildschirm des
Nutzers) und 1024×640, Arbeitsbereiche Elektro/Prinzip/SPS-E/A, mit und ohne Auswahl, alle Reiter der Seitenspalten,
Menüband-Reiter, Einstellungen. Vergleich mit JetBrains, AutoCAD, EPLAN. Schweregrad 3 = stört bei jeder Arbeit,
2 = stört oft, 1 = Schönheitsfehler.

## 1. Befunde

| # | Bereich | Befund | Heuristik | Grad |
|---|---------|--------|-----------|------|
| B1 | Menüband | Rechts abgeschnitten (Gruppe «Ausrichten» halb sichtbar), kein Weg zu den verdeckten Knöpfen | Sichtbarkeit, Kontrolle | 3 |
| B2 | Reiterleisten der Spalten | Reiter mitten im Wort abgeschnitten («Zu», «äte», «Zu platziere»), 5 Reiter in einer 280-px-Gruppe | Sichtbarkeit | 3 |
| B3 | Rechte Spalte | Eigenschaften auf die halbe Spalte begrenzt und dazu im Inspektor nochmals 50 %: Felder mitten im Feld abgeschnitten, KI darunter halb leer | Flexibilität, Sichtbarkeit | 3 |
| B4 | Statusleiste | Aktive Schalter mit farbigem Unterstrich (wirkt billig), Klick auf «Raster» schaltet nicht, sondern öffnet ein Menü | Konsistenz, Erwartung (AutoCAD) | 3 |
| B5 | Statusleiste | Erklär-Karte mit 3–4 Zeilen bei jedem Darüberfahren, bleibt über der Arbeit stehen | Minimalismus | 3 |
| B6 | Menüband | Aktives Werkzeug mit orangem Unterstrich statt «gedrückt» | Konsistenz | 2 |
| B7 | Einstellungen, Blätter-Reiter | Segmentschalter (Hell/Dunkel, Liste/Ordner) mit farbigem Unterstrich | Konsistenz | 2 |
| B8 | Linke Spalte | Projektbaum, Blätter und Geräte zeigen dasselbe dreimal; Baum, Bibliothek und Platzierliste teilen sich eine Reiterleiste, nur eins sichtbar | Struktur, Erkennen statt Erinnern | 3 |
| B9 | Texte | Erklärsätze in Reitern («Zeilen entstehen, sobald …», «Der Auftrag steht unten.», «Stern an einer Zeile: Favorit», «Enter wählen, ↔ klappen»), Hinweiszeilen unter Menüeinträgen, lange Tooltips | Minimalismus | 3 |
| B10 | KI-Spalte | Modellname dreimal sichtbar (Kopf, Leiste, Fuss), Anbietername, Beschreibungssatz | Minimalismus | 2 |
| B11 | Befehlszeile | Dauerhinweis «Enter wiederholt, Esc bricht ab» und Meldungen wie «Farbschema: Standard» in Festbreitenschrift mittig | Minimalismus | 1 |
| B12 | Einstellungen | Fusszeile mit vollem Dateipfad überlappt den Inhalt, Absätze mit Erklärungen, Kacheln mit Leuchten | Ästhetik | 2 |
| B13 | Inspektor-Kopf | Kennzeichen, Art, Symbolname, Blatt in einer Zeile gekürzt («−843… SPS unten, S26002, LAbb_inp, Bl…»), Mittelpunkte « · » | Lesbarkeit | 2 |
| B14 | Gesamt | Zeichenfläche bei 13" nur 680×432 px | Effizienz | 2 |

## 2. Regeln (gelten ab jetzt für jede neue Oberfläche)

1. **Nichts wird abgeschnitten.** Jede Leiste, die zu schmal werden kann (Menüband, Reiterzeilen, Reiterleisten der
   Spalten), schiebt waagrecht: Pfeile am Rand, Mausrad, dünne Bildlaufleiste beim Darüberfahren. Jede Fläche mit
   Inhalt scrollt senkrecht. Keine Höhenbegrenzung ohne Griff zum Verstellen.
2. **Zustand = Fläche, nicht Strich.** Eingeschaltet/gewählt/aktives Werkzeug: gefüllte Fläche (`--on-bg`) mit feiner
   Kante (`--on-line`), Schrift in `--ink`. Kein farbiger Unterstrich an Knöpfen. Reiter behalten den Strich, aber
   neutral in `--ink` (Reiter ≠ Knopf).
3. **Ein Klick tut das Naheliegende.** Statusleisten-Schalter schalten (wie AutoCAD/F7), Einstellungen am kleinen Pfeil
   daneben oder per Rechtsklick.
4. **Text nur, wenn er Information trägt.** Keine Erklär- und Ablaufsätze, keine Hinweiszeilen unter Menüeinträgen.
   Leerzustand: ein kurzer Satzteil («Keine Befunde»). Tooltip: Name und Kürzel, höchstens eine kurze Zeile dazu.
5. **Jede Information einmal.** Modell, Blatt, Auswahl erscheinen an genau einer Stelle.
6. **Linke Spalte = Projekt oben, Bibliothek unten.** Oben der Projektbaum (Blätter, Anlagen, Geräte), unten was man
   einsetzt (Symbole, Zu platzieren, Aggregate, Katalog, SPS). Rechte Spalte: Eigenschaften oben, KI unten, Teilung
   verstellbar.
7. **Kein « · » als Trenner**, kein Leuchten, keine Farbpunkte (bestehende Regeln).

## 3. Massnahmen

| Welle | Inhalt | Befunde |
|-------|--------|---------|
| W1 | Baustein `HScroll` (Pfeile, Rad, dünne Laufleiste) für Menüband, Reiterzeile, Spaltenreiter | B1, B2 |
| W2 | Zustandsfarben `--on-bg/--on-line` in allen Schemas; Statusleiste: Klick schaltet, Pfeil öffnet, Karte weg; Menüband-Werkzeug, Segmente, KI-Knöpfe gedrückt statt unterstrichen; Menüband-Reiter neutral | B4–B7 |
| W3 | Grundlayout v2: links Projekt oben / Bibliothek unten, Blätter und Geräte ausgeblendet; rechts Teilung immer verstellbar, Inspektor ohne eigene Begrenzung, zweizeiliger Kopf | B3, B8, B13 |
| W4 | Texte kürzen: Leerzustände, Tooltips, Menühinweise, KI-Leerzustand, Befehlszeilenhinweis, Einstellungen | B9–B12 |

## 4. Stand

Siehe Abschnitt «Umsetzung» unten (wird nach jeder Welle nachgeführt).

## Umsetzung

**2026-12-02, W1–W4 umgesetzt und am Prüfstand (1280×800, 1024×640, hell/dunkel, Elektro/Prinzip/SPS) geprüft.**

- W1: `shell/HScroll.tsx` (Pfeile, Rad, Sprung zum gewählten Element). Menüband (`sg-ribbon`, beginnt beim Reiterwechsel
  links), Reiterzeile des Menübands (Arbeitsbereich und Einklappen bleiben fest) und alle Spaltenreiter (`dk-tabs`) schieben.
  Titelleiste: Dokumentname höchstens so breit, dass Suche und Fensterknöpfe frei bleiben; Suchfeld schmaler bei kleinem Fenster.
- W2: Token `--on-bg`/`--on-line` in Standard, Feldbus (hell/dunkel) und Dracula. `.sg-toggle.is-on`, `.sg-rbig.is-active`,
  `.sg-rsmall.is-active`, `.sg-btn.is-on/.is-pressed` = Fläche + feine Kante. Menüband-Reiter neutral unterstrichen.
  Statusleiste neu (`shell/StatusBar.tsx`): Klick schaltet (F7/F9/F11), Pfeil oder Rechtsklick öffnet die Einstellungen,
  Erklärkarten entfernt, Linienmodus als Radiogruppe, Bereiche als Symbole (gefüllt = offen).
- W3: Dock-Grundlayout Stand 2 (`DOCK_REV` in `dock/model.ts`): links oben Projekt, links unten Symbole/Zu platzieren/
  Aggregate/Katalog/SPS, Blätter und Geräte ausgeblendet (Rechtsklick auf eine Reiterleiste blendet sie ein). Ältere Layouts
  werden einmal umgestellt, Breiten bleiben. Teilung beider Spalten immer verstellbar; Eigenschaften wachsen bis zur Teilung
  (Vorgabe 62 %) und scrollen darüber, Inspektor ohne eigene 50-%-Grenze, Kopf zweizeilig (`.sg-ins-head.is-two`).
  Projektbaum: Hauptgruppen haften unter dem Suchfeld.
- W4: Leerzustände als Stichwort, Erklärsätze in Prüf-Reitern, Symbol-Explorer (Fusszeile, Favoriten-Hinweis), Befehlszeile
  (Dauerhinweis), KI (Beschreibungssatz, Modell dreifach → einmal als «Haiku 5.5», Kostenzeile nur Kosten), Einstellungen
  (Absätze, Fusszeile mit Pfad), Reitermenü (Hinweiszeilen), Raster-Menü, Tooltips (Name, Kürzel, erster Satzteil).
  Kern: « · » in Inspektor- und Gerätebaum-Untertiteln durch Komma ersetzt.

**2026-12-02, B14 (Entscheid Nutzer):** unterer Bereich startet immer eingeklappt (`readPanels` in state.ts, auch nach
«Layout zurücksetzen»). Zähler «n Befunde» in der Statusleiste öffnet ihn mit dem Reiter Prüfen (Elektro) bzw. klappt ihn
zu; der schwebende Knopf über dem Blatt entfällt. Zeichenfläche bei 13": 680×592 statt 680×432 px.

**2026-12-02, Restpunkte erledigt:**
- « · » als Trenner entfernt: Kern (mscore, mscatalog, msformat, msproject: Meldungen, Untertitel, PDF-Kopf der Revisionsansicht)
  und Oberfläche (66 Stellen, Komma bzw. Strichpunkt; Fenstertitel «kloxy.ai / Reiter», «kloxy.ai (n Aufträge)»).
  Drei schon veraltete Tests (agents_admin, ai_chat, workspace) und die betroffenen Wortlaut-Tests nachgeführt: 936 grün.
- Auswahlzahl einheitlich in Einheiten (ein Gerät mit seinen Texten = ein Objekt): Befehlszeile (`edit.selectall`,
  Auswahl aus dem Inspektor) und KI-Chip zählen wie Menüband und Eigenschaften.
- 36 lange Hinweise in Einrichtungsfenstern gekürzt (Firmenstandard, Revisionen, Schaltschrank, Katalog, Struktur, Typical,
  E/A); kein «EWF» mehr in sichtbaren Texten. Datenzeilen und Warnungen zum freigegebenen Stand bleiben.

## Nachtrag 2026-12-03: Kopfbereich nach AutoCAD-Vorbild

Befund (Nutzer): Das Menüband verschwendet Platz, wichtige Bauteile brauchen zu viele Klicks, der Stil wirkt nicht wie ein
Zeichnungsprogramm.

Umsetzung:
- **Bauteile mit einem Klick** (Reiter Start): Schaltzeichen als Knopf, Klick nimmt das Symbol an den Zeiger, das Werkzeug
  bleibt für weitere Teile aktiv. Pfeil unter dem Namen = Varianten mit Bibliotheksbild; der Knopf merkt sich die letzte
  Variante und zeigt ihr Kürzel (3P, 3LN …). Sätze je Arbeitsbereich in `desktop/src/shell/parts.ts`, Zeichen nach IEC 60617
  in `shell/partIcons.tsx`. Klemme: zuletzt gewählte Leiste ohne Rückfrage, sonst Leistendialog.
- **Dichter**: Arbeitsbereich-Wahl in die Titelleiste, Reiterzeile 30 → 26 px, Band 92 → 86 px, grosse Knöpfe 44 statt 56 px
  breit, Ändern als Symbolraster; Einfügen-Befehle (Paket, Makro, Feldabgang, Datum) nur noch im Reiter Einfügen,
  Ausrichten im Reiter Ändern und im Kontext-Reiter Auswahl.
- **CAD-Stil**: Band auf eigener Fläche, gewählter Reiter als Fläche in Bandfarbe, Gruppentitel auf einem Streifen unten.
- Vorschaubilder (Menü, Symbol-Explorer) zeichnen nur den Teil um den Einfügepunkt: der Kontaktspiegel eines Schützes
  verkleinerte die Spule bisher auf wenige Pixel.

### Bauteil-Leiste selbst zusammenstellen (2026-12-03)

- Favoriten (Stern im Symbol-Explorer oder im Variantenmenü eines Bauteils) erscheinen als Knöpfe in der Leiste ihres
  Arbeitsbereichs: Prinzip-Symbole im Prinzip, die übrigen in Elektro und SPS. Gespeichert im Kern wie bisher.
- Symbol aus dem Symbol-Explorer auf die Leiste ziehen: wird Favorit an genau dieser Stelle, nichts aufs Blatt.
- Knöpfe der Leiste per Ziehen umstellen (Markierung zeigt die Einfügestelle).
- Rechtsklick: Nach links, Nach rechts, Aus der Leiste entfernen (Standard-Bauteil ausblenden, Favorit entfernen),
  Symbol hinzufügen, Standard-Bauteile ein/aus, Leiste zurücksetzen. Reihenfolge und Ausblendungen je Arbeitsbereich im
  Browser-Speicher (`kloxy.partbar.v1`).
- Nebenbei: Werkzeugwechsel aus Menüband oder Befehlszeile räumen Schattenbild und Fangmarke sofort weg (bisher erst bei der
  nächsten Mausbewegung über dem Blatt).

## Nachtrag 2026-12-03: Formulare und Menüs (Einstellungen, Dialoge, Statusleiste)

Befund (Nutzer, Beispiel Raster-Menü): Inhalte zusammengewürfelt, Kanten springen (Ankreuzfelder, Beschriftungen und
Hinweise beginnen an verschiedenen Stellen), Auswahl aus wenigen Werten als lose Wörter, Felder ungleich breit, Felder sichtbar,
die nicht gelten (Eigene Weite), doppelte Einträge (Fang-Spur, An Anschlüssen fangen zweimal in Einstellungen › Zeichnen).

Regeln (umgesetzt in den gemeinsamen Bausteinen, gelten damit für alle 45 Fenster, 17 Dialoge und die Statusleisten-Menüs):
- Eine linke Kante (`--form-pad`) für Abschnittstitel, Beschriftungen, Ankreuzfelder, Hinweise und Tabellen.
- Feste Beschriftungsspalte (`--form-label`: 136 px in Fenstern, 112 px im Statusleisten-Menü, 96 px in Seitenspalten).
- Ein Zeilenmass: 28 px und 4 px Abstand für Feldzeilen und Ankreuzfelder.
- Abschnitt = Titel in normaler Schreibung mit Linie bis zum Rand.
- Schalterreihen gerahmt, Felder durch feine Linien getrennt, gewähltes Feld als Fläche.
- Felder und Auswahllisten enden an derselben rechten Kante; nur Zahlenfelder sind schmal, Einheit danach, Bereich im Tooltip.
- Hinweis zu einem Feld steht in der Feldspalte darunter (`Note under`), zu einem Ankreuzfeld unter dessen Text (`Note check`).
- Einstellungen als geteiltes Fenster: getönte Kategorienspalte links, Inhalt rechts (höchstens 640 px breit).
- Raster-Einstellungen gegliedert in Raster, Fang, Spur und Ausrichten, Auswahl; «Eigene Weite» nur bei Weite «Eigene …».

### Nachtrag 2026-12-03: Eigenschaften-Spalte

Dieselben Formularregeln in der rechten Spalte (`Inspector.tsx`, `.sg-insp` in `sg.css`): Rand 12 px wie der Kopf,
Beschriftungsspalte 76 px. Abschnitte als Titel mit Linie, Anzahl und Pfeil rechts. Jede Zeile hat eine Beschriftung;
Wertepaare (Position X/Y, Grösse B/H, Anfang/Ende einer Linie, Anschlüsse) teilen die Wertspalte in zwei Hälften, ein
einzelner Zahlenwert (Stärke, Schriftgrösse) nimmt die linke Hälfte. Ausrichten und Textausrichtung als gerahmte
Symbol-Schalterreihen. Zusammengelegt: Position + Grösse = «Lage», Text + Schrift = «Text».

### Nachtrag 2026-12-03: Schnelleinfügen am Zeiger

Rechtsklick auf leere Fläche › «Symbol hier einfügen …» (erster Eintrag, Kern `ui.symbol` mit Blattpunkt) oder Einfg,
wenn der Zeiger über dem Blatt steht: kleines Suchfenster am Cursor (`shell/QuickInsert.tsx`). Ohne Suchwort Favoriten
und zuletzt verwendet, auf Prinzip-Blättern zusätzlich die Typicals. Rangfolge: Name beginnt mit dem Suchwort, dann
Wortanfang, dann irgendwo; Symbole der Schemaart des Blatts zuerst. Pfeile, Bild auf/ab, Enter, Esc; Enter oder Klick
stellt das Symbol (bzw. Typical mit der Standardanlage) scharf, die Vorschau hängt am Zeiger, der nächste Klick setzt.
