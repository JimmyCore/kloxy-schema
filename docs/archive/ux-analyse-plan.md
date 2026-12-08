---
status: archived
summary: UX analysis and implementation plan of the egui app (2026-11-18); done.
---

# kloxy.ai – UX-Analyse und Umsetzungsplan

Stand 18.11.2026 · Grundlage: Release-Build `msedit.exe`, Beispielprojekt `Schema_A3.ewf` (Kopie), 18 Screenshots bei 1024×640, 1280×720 und 1440×900, hell und dunkel, alle Menüband-Reiter, alle Reiter der rechten Spalte, 8 Dialoge, Befehlspalette, Leitungswerkzeug.

---

## 1. Kurzfazit

Die App hat inzwischen alle Funktionen, aber die Oberfläche ist **gewachsen statt gestaltet**. Jede neue Funktion hat einen eigenen Knopf, einen eigenen Dialog und einen erklärenden Satz bekommen. Daraus entstehen fünf Grundprobleme:

| # | Problem | Folge |
|---|---------|-------|
| 1 | **Kein gemeinsames Raster und keine Bausteine.** 41 Dialoge sind einzeln mit `egui::Window` gebaut, jeder mit eigenen Abständen, eigener Knopfreihenfolge und eigenen Feldbreiten. | Nichts wirkt symmetrisch, jede Ansicht sieht anders aus. |
| 2 | **Zu viel Text.** Erklärsätze stehen direkt in Panels und Dialogen, Tastenkürzel stehen in Beschriftungen, Knöpfe heissen „Abbruchstellen neu zuweisen“. | Die Ansicht wirkt voll und unruhig, das Wichtige geht unter. |
| 3 | **Menüband überladen.** Der Reiter „Projekt“ hat 12 Gruppen und läuft rechts aus dem Bild. „Listen“ bricht auf drei Zeilen um und **schiebt das ganze Layout 70 px nach unten**. Einstellungen (Häkchen) mischen sich mit Befehlen. | Gegen die eigene Regel „nichts springt“ verstossen, Funktionen nicht auffindbar. |
| 4 | **Dreifach doppelte Bedienelemente.** Zeichenwerkzeuge, Zoom und Blattnavigation gibt es im Menüband, in der schwebenden Leiste und in der Statusleiste; Rückgängig/Wiederholen in der Kopfzeile und im Menüband; Zwischenablage im Blattkopf und im Menüband; „Prüfen“ und „Revisionen“ als Menüband-Gruppe und als Reiter rechts. | Mehr Fläche, mehr Lesestoff, keine klare „Heimat“ pro Funktion. |
| 5 | **Kleine Fenster brechen.** Bei 1024×640 bleibt für das Blatt nur ein Drittel der Breite, die rechte Spalte ist breiter als die Zeichenfläche, Blattkopf und schwebende Leiste überlappen. | Auf 13" unbrauchbar (frühere Nutzerkritik besteht weiter). |

**Zielbild:** Ein ruhiges Werkzeug im Stil von Figma, Linear oder Claude Code: wenige, klar getrennte Zonen, ein festes 8-px-Raster, Beschriftungen mit 1–2 Wörtern, Erklärungen nur im Tooltip, ein einziger Dialog-Baustein und eine echte Einstellungsseite statt Häkchen im Menüband.

---

## 2. Befunde nach Bereich

Priorität: **P1** = sichtbar kaputt oder springt, **P2** = unübersichtlich oder uneinheitlich, **P3** = Feinschliff.

### 2.1 Gesamtgerüst

| P | Befund | Ort |
|---|--------|-----|
| P1 | Reiter „Listen“: Spalte mit 3 Einträgen (Artikelliste / Preisliste / Schaltschrank aktualisieren) sprengt `RIBBON_H = 78`, alles darunter rutscht 68 px nach unten, schwarzer Balken unter dem Menüband. | `shell/ribbon.rs::tab_lists`, `main.rs:25` |
| P1 | Rechte Spalte ändert ihre Breite je nach Reiter (KI ↔ Prüfen ≈ 12 px), weil der Inhalt die Mindestbreite bestimmt. | `main.rs:171` (`width_range`, kein `exact_width`) |
| P1 | Bei 1024×640: Zeichenfläche ≈ 480 px, rechte Spalte ≈ 650 px. Es gibt keine Mindestbreite für das Blatt und kein automatisches Einklappen der Spalten. | `main.rs:156–180` |
| P2 | Keine Abstands- und Grössenskala. Im Code stehen frei gewählte Werte (3, 4, 5, 8, 12, 16, 44, 78, 240, 260, 264, 276, 308, 320, 340 …). | `widgets/theme.rs`, `main.rs`, alle `*ui.rs` |
| P2 | Zeilenhöhen uneinheitlich: Baum 42 px, Agentenliste 98 px, Prüfliste 69 px, Inspector-Felder 54 px. | diverse |
| P3 | Monoschrift (Fira Mono) wird zu breit eingesetzt: Gruppentitel, Statusleiste, Baumcodes, Kennzeichen, Kürzel. Dadurch wirkt die Oberfläche technisch-unruhig. | `theme::mono`, `caps_job` |

### 2.2 Kopfzeile

| P | Befund |
|---|--------|
| P2 | „● Gespeichert“ und der Knopf „Speichern“ stehen nebeneinander und sagen zweimal dasselbe. → Nur Status zeigen; wenn ungespeichert: „● Ungespeichert“ + Knopf, sonst kein Knopf. |
| P2 | Rückgängig/Wiederholen sind hier **und** im Menüband (Start › Bearbeiten). |
| P3 | Drei Panel-Schalter (links, Menüband, rechts) sitzen an zwei verschiedenen Enden; die Symbole für „Menüband“ und „rechte Spalte“ sehen fast gleich aus. → Alle drei rechts als Gruppe in der Reihenfolge links · oben · rechts. |
| P3 | Menüreiter „?▾“ ist kein Wort, „KI“ ist ein Reiter, den die rechte Spalte schon abdeckt. |

### 2.3 Menüband

| P | Befund |
|---|--------|
| P1 | „Projekt“ hat 12 Gruppen (Projekt, Firma, Kennzeichnung, Klemmen und Kabel, Verbindungen, Aktualisieren, Revisionen, Leitungen, Struktur, Prüfen, Artikel, Weitere), ab 1440 px abgeschnitten („Re…“, „REVISIC“). Kein Überlauf „»“. |
| P1 | „Objekt“: Gruppe „Gerät“ abgeschnitten („Artikeltyp w…“). „Drehen und Spiegeln“ ist immer grau, weil die Funktion bewusst nicht gebaut ist (Referenz R1 fehlt) – nimmt 300 px für nichts. |
| P2 | **Einstellungen als Häkchen im Menüband:** „Neue Kennzeichen beim Einfügen“, „Formular bearbeitbar“, „Verbindungen nachziehen“, „Unterbrechen / Schliessen“, „Seitenleiste (Strg+B)“, „KI-Chat (Strg+L)“, Theme System/Hell/Dunkel, „Farbe: Petrol“. Das sind Einstellungen, keine Befehle. |
| P2 | **Gleiche Symbole für verschiedene Dinge:** Listen-Symbol für Projektdaten, Firmenprofil, Blatt-Eigenschaften, Bauteilliste, Geräte, Kabelliste, Datenpunktliste; Ebenen-Symbol für Revisionen und Neue Anlage; Kreispfeil für „Felder und Verweise“, „Symbol tauschen“, „Netz“; Formen-Symbol für Formen und Pakete; Leitungs-Symbol für Leitung und Verbinden. Symbole tragen so keine Bedeutung. |
| P2 | Doppelte Befehle: „Felder und Verweise“ in Blatt **und** Projekt; Navigation (Vorheriges/Nächstes/Erstes/Letztes) im Reiter Blatt, obwohl schwebende Leiste und Blattliste das können; Zoom im Reiter Ansicht und in der schwebenden Leiste; „Anzeigen: Geräte/Blätter/Symbolbibliothek“ im Reiter Listen = Reiter der linken Spalte. |
| P2 | Ausgabe mit 6 Einzelknöpfen (PDF, Drucken, Blatt drucken, Blatt als PDF/SVG/DXF) statt eines Knopfs mit Auswahl. CSV-Export mit 5 grossen Knöpfen mit identischem Symbol. |
| P2 | Ausrichten als Textknöpfe „Links / Mitte ↔ / Oben / Mitte ↕ / Verteilen ↔“ statt der üblichen 6+2 Ausrichtsymbole (Figma, PowerPoint, Visio). |
| P2 | Beschriftungen mit „…“ und Satzlänge: „Abbruchstellen neu zuweisen“, „Hilfskontaktblock zuordnen …“, „=Anlage / +Ort ändern …“, „Kennzeichnung (==, ++) …“. Tastenkürzel in Beschriftungen („Seitenleiste (Strg+B)“). |
| P3 | Grosse und kleine Knöpfe ohne gemeinsame Grundlinie, Gruppenbreiten ungleich, Trennstriche nicht auf voller Höhe. |

### 2.4 Linke Spalte

| P | Befund |
|---|--------|
| P1 | Reiter „Blätter · Ebenen · Symbole · Geräte“ passen nicht in 264–276 px, „Geräte“ wird abgeschnitten. |
| P1 | Lange Blatttitel werden hart abgeschnitten („Betriebs- und Störungslamper“, „Vorbereitung Gegenstrc“), ohne „…“ und ohne Tooltip. Gleiches im Geräte-Baum. |
| P2 | Geräte-Reiter: jede Zeile wiederholt „=LC31.D2 +3E2“ in Mono. Bei 15 Geräten 15× dieselbe Information. → Gliederung nach =Anlage +Ort als Gruppenkopf, Zeile zeigt nur „-K1“ und Bezeichnung. |
| P2 | Blätter-Reiter: „ANLAGEN UND BLÄTTER 11“ und darunter „+3E2 11 Blätter“ zählen doppelt. Die zwei Knöpfe „+ Anlage“ und „+ Aggregat“ stehen gross über dem Baum, obwohl sie selten gebraucht werden. → Ein „+“ im Kopf mit Menü. |
| P2 | Auswahl als vollflächige Petrol-Fläche mit weisser Schrift ist im Dunkelmodus sehr laut (gleiche Stärke wie der Primärknopf). → Zurückhaltender Farbton + 2-px-Akzentbalken links. |
| P3 | Doppelte Einträge „(ohne Kennz.) =LC31.D2“ ohne Unterscheidung. |
| P3 | Symbole: Kachelbeschriftungen abgeschnitten („Motor 3~“), Bibliothekskürzel „ET/EI/KT“ in Mono neben Klarnamen – Kürzel genügen im Tooltip. |

### 2.5 Blattkopf, Zeichenfläche, schwebende Leiste

| P | Befund |
|---|--------|
| P1 | Bei 1024 px überlappen Blatttitel und Knöpfe im Blattkopf („11 0.↺“). Schwebende Leiste wird links abgeschnitten. |
| P1 | Blattzähler widersprüchlich: schwebende Leiste „4 / 11“, Statusleiste „Blatt 11“. Nutzer denken in Blattnummern. → „Blatt 11 · 4/11“ oder nur Blattnummer mit Pfeilen. |
| P2 | Blattkopf mischt drei Knopfstile: umrandet (Drehen, Punkt), randlos (Zwischenablage), randlos rot (Löschen). Die zwei umrandeten Symbole haben keine erkennbare Bedeutung. |
| P2 | Schwebende Leiste wiederholt Werkzeuge aus dem Menüband; der Pfeil ganz rechts ist nicht selbsterklärend. |
| P3 | „A3_quer“ in Mono über dem Blatt rechts – gehört in Eigenschaften/Statusleiste. |
| P3 | Leitungs-Kontextleiste: gut gelöst (schwebt, Segmentschalter). Vorbild für andere Kontextleisten. |

### 2.6 Rechte Spalte

**KI**

| P | Befund |
|---|--------|
| P2 | Leerer Zustand ist eine Verwaltungsliste (5 Agentenkarten à 98 px mit je „Starten“) plus Erklärsatz „Eine Sitzung ist ein Auftrag in diesem Schema …“. Vorbild Claude/ChatGPT: **Eingabefeld unten ist immer da**, Agent wählt man im Eingabefeld (Dropdown), darüber Verlauf oder 3–4 Vorschläge. |
| P2 | Zwei Symbolknöpfe oben rechts (Roboter, +) ohne Beschriftung, auf eigener 64-px-Zeile. |

**Eigenschaften** (Inspector – Struktur ist gut, Feinschliff nötig)

| P | Befund |
|---|--------|
| P2 | Anschlüsse als 7 grosse Eingabefeld-artige Kästen (U1, V1 …) – sehen editierbar aus, brauchen 220 px. → Kompakte Chips in einer Zeile oder kleine Tabelle Anschluss → Ziel. |
| P2 | Aktionszeile unter Position: 5 Symbole ohne Beschriftung, teils grau (Drehen), ungleich verteilt. |
| P3 | „Lage 11.4 · Sym 28“ – interne Werte, gehören in einen einklappbaren Abschnitt „Technisch“. |

**Prüfen**

| P | Befund |
|---|--------|
| P2 | Drei Aktionsknöpfe in drei Stilen (gefüllt, nackt, umrandet). → Ein Primärknopf „Prüfen“ + Segment für den Modus oder Menü. |
| P2 | Erklärabsatz (4 Zeilen) dauerhaft sichtbar. → Tooltip am Knopf. |
| P2 | Ergebnisse: „Blatt 11“ in jeder Zeile wiederholt; „8 Warnung“, „3 Hinweis“ (Einzahl). → Gruppiert nach Blatt, Zähl-Chips als Filter (statt Häkchen „Hinweise ausblenden“). |

**Revisionen**

| P | Befund |
|---|--------|
| P3 | Leerer Zustand mit 3-zeiliger Erklärung. → Eine Zeile + Knopf, Rest im Tooltip/Hilfe. |

### 2.7 Dialoge (41 Stück)

| P | Befund | Beispiele |
|---|--------|-----------|
| P1 | **Kein abgedunkelter Hintergrund (Scrim).** Dialoge liegen über bedienbar wirkenden Panels, überdecken willkürlich Teile der Spalten. | alle |
| P1 | Artikelliste: leerer Zustand zeigt nur eine verwaiste Kopfzeile „Typ Bezeichnung Hersteller …“ ohne Tabelle, ausgegrauten „Speichern“-Knopf in Akzentfarbe. | `panels/articleui.rs` |
| P2 | Uneinheitliche Anatomie: Titel mal zentriert in eigener Leiste, mal ohne; Schliessen-X nur bei 4 von 41; Fussknöpfe links, Primärknopf zuerst; anderswo Gefahrknopf rechts. | `ai/settings_ui.rs`, `project/firma.rs`, `shell/structui.rs` |
| P2 | Beschriftungen mit Doppelpunkt („Gewerk:“, „Anlage (=):“) in einem Dialog, ohne in anderen; Feldbreiten flattern (H01 schmal, Bezeichnung breit, Erstes Blatt mittel). | „Neue Anlage“ |
| P2 | Abschnittstitel kaum lesbar („Logo (Schriftfeld, alle Blätter)“, „Firmentexte“ in sehr schwachem Grau). | Firmenprofil |
| P2 | Volle Windows-Pfade als Fliesstext (`C:\Users\…\kloxy.ai\Firma\schemagpt-preise.csv`). → Ordnername + „Im Explorer zeigen“. | Firmenprofil, Artikelliste |
| P2 | Auswahlfarbe Blau in der KI-Anbieterliste, sonst Petrol; Aufklappmenüs mit separatem Pfeil-Kasten; Gefahrknöpfe als oranger Text. | KI-Zugang |
| P2 | Tabellen-Dialoge (Bauteilliste, Leitungslisten, Datenpunktliste, Artikelliste) sind schwebende Fenster bis 1500 px – das sind eigentlich Arbeitsansichten. → Als Ansicht in der Mitte (Reiter neben dem Blatt) statt Dialog. |

### 2.8 Befehlspalette (Strg+K)

| P | Befund |
|---|--------|
| P2 | Zwei gleich starke Hervorhebungen (Tastaturauswahl und Mauszeiger). |
| P2 | Keine Gruppen, keine Symbole, Präfixe im Text („Werkzeug: Auswahl“, „Werkzeug: Leitung“). → Gruppen „Zuletzt“, „Werkzeuge“, „Blätter“, „Befehle“, „Agenten“ mit Gruppenkopf. |
| P3 | Lange Einträge mit Klammer („Verbinden (Leitung + Klemme, zwei Geräte …)“). |

### 2.9 Statusleiste

| P | Befund |
|---|--------|
| P1 | Koordinaten „x 1624 y 932 Lage 1.8“ verschwinden, sobald die Maus das Blatt verlässt – der Rest der Leiste springt nach links. |
| P2 | Rechts „Blatt 1 · 11 Blätter · 42 % · Raster 2.5 pt · Scrollen: Seite“ wiederholt die schwebende Leiste (Blatt, Zoom). → Statusleiste nur für Zustand, der sonst nirgends steht: Meldung (verblasst), Koordinaten (feste Breite), Raster/Fang (klickbar). |

---

## 3. Gestaltungsregeln (verbindlich für alle weiteren Arbeiten)

### 3.1 Raster und Masse

- **Abstände nur aus der Skala** `4 · 8 · 12 · 16 · 24 · 32`. Konstanten `SP_1 … SP_6` in `widgets/theme.rs`, keine Zahlen mehr im Code.
- **Höhen:** Steuerelement 28 px (kompakt) / 32 px (Standard); Listenzeile 28 px, Zeile mit Untertitel 44 px; Kopfzeilen 44 px; Menüband 88 px (2 Zeilen à 32 + Gruppentitel 16 + Rand).
- **Spalten:** links 264 px fest (verstellbar 240–360), rechts 320 px fest (verstellbar 300–440, nie mehr als 30 % des Fensters). Zeichenfläche mindestens 560 px; wird es enger, klappt zuerst die rechte, dann die linke Spalte zur Symbolleiste ein.
- **Formulare:** Beschriftungsspalte 112 px, Felder füllen den Rest. Keine Doppelpunkte. Kurze Werte (Nummern) dürfen ½ Breite haben, aber dann bündig in einem 2-Spalten-Raster.
- **Ecken:** 6 px für Steuerelemente, 10 px für Schwebendes und Dialoge (wie heute `R_CTL`, `R_FLOAT`).

### 3.2 Typografie

- Barlow für alles; **Fira Mono nur für Werte**: Kennzeichen, Koordinaten, Zahlenfelder, Tastenkürzel-Kappen.
- Grössen: 12 (Hilfstext, Gruppentitel), 13 (Standard), 15 (Panel-Titel), 18 (Dialog-Titel). Gruppentitel in Versalien nur im Menüband.

### 3.3 Knöpfe

| Art | Verwendung | Pro Ansicht |
|-----|------------|-------------|
| Primär (gefüllt, Akzent) | Die eine Hauptaktion | höchstens 1 |
| Sekundär (Rahmen) | Weitere Aktionen | beliebig |
| Ruhig (ohne Rahmen) | Werkzeugleisten, Zeilenaktionen | beliebig |
| Gefahr (roter Text, rote Füllung beim Bestätigen) | Löschen, Entfernen | abgesetzt links im Fuss |

Reihenfolge im Fuss eines Dialogs: **links** Gefahr/Nebenaktion, **rechts** `Abbrechen` dann `Primär`. Enter = Primär, Esc = Abbrechen.

### 3.4 Text

- Knopf- und Menübeschriftungen **1–2 Wörter**, Verb oder Substantiv: „Nummerieren“, „Klemmenplan“, „PDF“, nicht „Klemmenplan neu aufbauen“.
- „…“ nur, wenn danach ein Dialog kommt – dann konsequent.
- **Keine Erklärsätze in Panels und Dialogen.** Erklärung gehört in den Tooltip (max. 1 Satz) oder hinter ein „?“ im Kopf.
- Tastenkürzel nie in die Beschriftung, sondern rechtsbündig grau im Menü und im Tooltip.
- Zahlen korrekt beugen: „1 Warnung / 8 Warnungen“.
- Lange Namen immer mit „…“ kürzen und vollen Text im Tooltip.

### 3.5 Symbole

- **Ein Symbol = eine Bedeutung.** Kein Symbol doppelt vergeben.
- Empfehlung: Symbolschrift **Phosphor** (MIT, Crate `egui-phosphor`) oder **Lucide** (ISC) statt der ~45 selbst gezeichneten Pfade in `theme::paint_icon`. Das gibt ~1200 einheitliche Symbole in 3 Strichstärken. Fachsymbole (Klemme, Schütz, Netz) bleiben selbst gezeichnet.

### 3.6 Jede Funktion hat genau eine Heimat

| Funktion | Heimat | Zusätzlich erlaubt |
|----------|--------|--------------------|
| Zeichenwerkzeuge | Menüband › Start **und** schwebende Werkzeugleiste (Entscheid 1: beide bleiben, gleiche Symbole, gleiche Reihenfolge) | Tastatur, Strg+K |
| Zoom, Blatt blättern | Schwebende Werkzeugleiste | Tastatur |
| Rückgängig/Wiederholen | Kopfzeile | Strg+Z/Y |
| Ausschneiden/Kopieren/Löschen | Blattkopf (nur bei Auswahl sichtbar) | Kontextmenü |
| Prüfen, Revisionen, Eigenschaften, KI | Rechte Spalte | Strg+K |
| Blätter, Symbole, Geräte, Ebenen | Linke Spalte | – |
| Einstellungen (alle Häkchen, Theme, Pfade, KI-Zugang, Sprache) | **Neue Einstellungsseite** (Strg+,) | – |
| Alles andere | Menüband | Strg+K |

---

## 4. Neues Menüband (Vorschlag)

Je Reiter **höchstens 5 Gruppen**, Ausgabe- und Exportvarianten als **Knopf mit Auswahlliste**, Einstellungen raus. Was nicht passt, landet im Überlauf „»“ (gibt es für die Reiter schon, fehlt für Gruppen).

| Reiter | Gruppen (Inhalt) | Entfällt / verschoben |
|--------|------------------|-----------------------|
| **Start** | Zeichnen (Auswahl, Leitung, Punkt, Text, Symbol, Klemmen, Formen) · Einfügen (Netz ▾, Paket ▾, Datum) · Ordnen (Verbinden, Blatt ordnen ▾ [Leitungen, Geräte]) · Ausrichten (8 Symbole im 4×2-Raster) | Bearbeiten-Gruppe (→ Kopfzeile/Blattkopf) |
| **Objekt** | Anordnen (Nach vorne, Nach hinten) · Gerät (Artikeltyp, Symbol tauschen, Hilfskontakte) · Schutz (Schützen, Freigeben, Am Raster) | Drehen/Spiegeln (bis R1 vorliegt ausblenden), Häkchen (→ Einstellungen), Ausrichten (→ Start) |
| **Blatt** | Blätter (Neu, Einsetzen, Verschieben, Entfernen, Als Vorlage) · Eigenschaften · Aktualisieren (Felder und Verweise) · Ausgabe (PDF ▾ [Alle, Dieses Blatt, Drucken, SVG, DXF]) | Navigation (→ schwebende Leiste) |
| **Projekt** | Projekt (Projektdaten, Firmenprofil, Makros) · Struktur (Neue Anlage, Aggregat, ==/++) · Kennzeichnung (Nummerieren ▾ [Geräte, Klemmen, Kabel], Kennbuchstaben, Anlage/Ort) · Klemmenplan (Neu aufbauen, Abbruchstellen) | Verbindungen-Häkchen, Artikel-Ordner (→ Einstellungen); Prüfen, Revisionen (→ rechte Spalte); Leitungen (→ Listen); „Felder und Verweise“ (nur noch in Blatt) |
| **Listen** | Listenblätter (Geräteliste, E/A-Liste, Bauteilliste) · Leitungen (Kabelliste, Verbindungsliste, Leiternummern) · Artikel (Artikelliste, Preisliste importieren) · Schaltschrank (Ansicht anlegen, Bearbeiten, Aktualisieren) · Export (CSV ▾ [5 Listen]) | „Anzeigen“ (= linke Spalte), Übersetzen (→ Projekt › Weitere) |
| **Ansicht** | Scrollen (Fliessend/Seite) · Einblenden (Anschlusspunkte, Raster, Fang) · Fenster (Anordnung zurücksetzen) | Zoom (→ schwebende Leiste), Theme/Farbe/Seitenleisten-Häkchen (→ Einstellungen) |
| **KI** | Sitzung (Neue Sitzung ▾ [Agenten]) · Verwalten (Agenten, KI-Zugang) | Häkchen „KI-Chat anzeigen (Strg+L)“ (→ Panel-Schalter in der Kopfzeile + Einstellungen); KI-Zugang öffnet die Einstellungsseite auf „KI“ |

Ergebnis: „Projekt“ hat heute rund 28 Elemente in 12 Gruppen, nachher rund 12 in 4 Gruppen; kein Reiter breiter als 1100 px, damit passt jeder Reiter ohne Überlauf in 1280 px.

---

## 5. Neue Bausteine

Alle in `widgets/` – danach werden Ansichten nur noch aus diesen Bausteinen gebaut.

| Baustein | Inhalt | Ersetzt |
|----------|--------|---------|
| `tokens` (in `theme.rs`) | `SP_*`, `H_CTL`, `H_ROW`, `H_ROW2`, `W_LABEL`, Schriftgrössen | freie Zahlen |
| `dialog::Dialog` | Scrim (40 % Schwarz), Grösse S 440 / M 640 / L 960, Kopf (Titel links 18 px, optional „?“, X rechts), Körper mit Bildlauf, Fuss (links Gefahr, rechts Abbrechen + Primär), Enter/Esc | 41 × `egui::Window::new` |
| `form::row(label, |ui| …)` + `form::section(title)` | Beschriftungsspalte 112 px, Felder volle Breite, Abschnittstitel lesbar (13 px, halbfett) | ad-hoc `ui.horizontal` |
| `button::{primary, secondary, quiet, danger, split}` | einheitliche Höhe 32/28 px, `split` = Knopf mit ▾-Auswahl | `primary_button`, `fill_button`, `secondary_button_w`, nackte `ui.button` |
| `panel_header(title, actions)` | 44 px, Titel links, Symbolaktionen rechts | uneinheitliche Kopfzeilen in rechter/linker Spalte |
| `empty_state(icon, title, action)` | Symbol, eine Zeile, ein Knopf | Erklärabsätze |
| `list_row` / `tree_row` | 28 px, „…“-Kürzung + Tooltip automatisch, Auswahl als Tönung + Akzentbalken | heutige Versionen ohne Kürzung |
| `chip_filter` | Zähl-Chips „● 0 Fehler ● 8 Warnungen“ zum Filtern | Häkchen „Hinweise ausblenden“ |
| `settings::Page` | Einstellungsseite mit Kategorien links (Allgemein, Darstellung, Zeichnen, Verbindungen, KI, Sprache, Firma & Pfade, Tastenkürzel) | Häkchen im Menüband, Dialog KI-Zugang, Tastenkürzel-Fenster |

---

## 6. Umsetzungsplan

Jede Etappe ist für sich lieferbar und wird mit der Screenshot-Matrix (Etappe 0) abgenommen. Grösse: S ≈ ½ Tag, M ≈ 1 Tag, L ≈ 2–3 Tage (Agentenarbeit inkl. Prüfung).

| Etappe | Inhalt | Dateien | Abnahme | Grösse |
|--------|--------|---------|---------|--------|
| **0 Prüfstand** | Skript, das alle Zustände bei 1024×640 / 1280×720 / 1440×900 / 1920×1080 × hell/dunkel fotografiert und als Kontaktbogen (eine PNG je Grösse) ablegt; sichert und restauriert `app.ron` selbst. | `tools/ux-shots.ps1` (neu) | Ein Befehl erzeugt alle Bilder | S |
| **1 Fundament** | Tokens, `Dialog`, `form`, Knopfarten, `panel_header`, `empty_state`, Kürzung mit „…“ in `list_row`/`tree_row`; Symbolschrift einbinden. | `widgets/theme.rs`, `widgets/dialog.rs`, `widgets/form.rs` (neu) | Bausteine in einer Testansicht `--gallery` | M |
| **2 Gerüst stabil** | Spaltenbreiten fest + Regeln für kleine Fenster (Mindestbreite Blatt, automatisches Einklappen), Menüband-Höhe hart begrenzt (Inhalt wird abgeschnitten statt geschoben), Blattkopf mit Prioritäten (Titel kürzt zuerst), Statusleiste mit festen Feldern. | `main.rs`, `shell/bars.rs`, `shell/ribbon.rs` | Bei 1024×640 keine Überlappung; Reiterwechsel verschiebt kein Pixel | M |
| **3 Menüband neu** | Inhalt nach Abschnitt 4, Split-Knöpfe, Ausricht-Symbole, Überlauf „»“ für Gruppen, neue Symbole, Beschriftungen kürzen. | `shell/ribbon.rs`, `app/menu.rs` | Jeder Reiter passt in 1280 px; kein Symbol doppelt | L |
| **4 Einstellungsseite** | Strg+, öffnet Einstellungen mit Kategorien; nimmt alle Häkchen, Theme, Farbe, KI-Zugang, Sprache, Pfade, Tastenkürzel auf. | `app/settings_ui.rs` (neu), `ai/settings_ui.rs` | Keine Häkchen mehr im Menüband | M |
| **5 Rechte Spalte** | Einheitlicher Kopf; KI: Eingabefeld immer unten, Agent im Eingabefeld wählbar, Vorschläge statt Agentenkarten; Prüfen: ein Primärknopf, Zähl-Chips, Gruppen nach Blatt; Eigenschaften: Anschlüsse als Chips, Aktionsleiste beschriftet; Revisionen: kompakter Leerzustand. | `shell/rightcol.rs`, `ai/chat_ui.rs`, `panels/checkui.rs`, `panels/inspector.rs`, `panels/revisionui.rs` | Keine Erklärsätze; feste Breite | L |
| **6 Linke Spalte** | Reiter als Symbol + kurzes Wort oder gleich breite Segmente; „+“-Menü statt „+ Anlage/+ Aggregat“; Geräte nach =Anlage +Ort gruppiert; Auswahlstil ruhiger. | `shell/leftcol.rs`, `shell/pagesui.rs`, `shell/devices.rs`, `shell/structui.rs` | Bei 264 px nichts abgeschnitten | M |
| **7 Dialoge umstellen** | Alle 41 auf `Dialog` + `form`. Reihenfolge nach Häufigkeit: Neues Blatt, Text, Ungespeichert, Neue Anlage, Aggregat, Projektdaten, Firmenprofil, Revision-Dialoge, Rest. Tabellen-Dialoge (Bauteilliste, Leitungslisten, Datenpunktliste, Artikelliste) werden Ansichten im Mittelbereich. | `app/dialogs.rs`, `panels/*`, `project/*`, `shell/structui.rs`, `sheet/special.rs` | Alle Dialoge gleiche Anatomie, Scrim, X, Enter/Esc | L |
| **8 Befehlspalette** | Gruppen mit Kopf, Symbole, eine Hervorhebung, „Zuletzt verwendet“, Präfixe weg. | `app/cmdpalette.rs` | – | S |
| **9 Textdurchgang** | Alle Beschriftungen, Tooltips, Meldungen gegen Regel 3.4 prüfen (Liste im Repo, damit sie wiederverwendbar ist). | alle UI-Dateien | Keine Beschriftung über 3 Wörter, Pluralformen korrekt | M |

**Stand 18.11.2026: Etappen 0–2 umgesetzt.**

- Etappe 0: `kloxy-rs/tools/ux-shots.sh [Ordner] [Grössen] [Themes]` – 10 Zustände × 4 Grössen × hell/dunkel, Kontaktbogen je Grösse, `app.ron` wird gesichert und zurückgespielt.
- Etappe 1: Inter (Skalierung 0,93) + Phosphor in `widgets/fonts.rs`; `Icon::glyph()` / `Icon::Ph(..)` in `widgets/theme.rs` (selbst gezeichnet bleiben nur Leitung, Punkt, Spalten-Schalter); Tokens `SP_*`, `H_*`, `W_LABEL`, `FS_*`; `quiet_button`, `quiet_icon_button`, `danger_button`, `fit_text`, `panel_header`, `empty_state`; Kürzen mit „…“ + Tooltip in `list_row`/`tree_row`/`tree_row_named`; Reiterleiste verkleinert die Schrift, statt abzuschneiden. Neu `widgets/dialog.rs` (Scrim, Kopf, Körper, Fuss, Esc/Enter) und `widgets/form.rs` (`section`, `row`, `row_top`, `hint`, `text`, `text_w`, `multiline`, `select`, `check`, `path`). Erstes echtes Beispiel: „Neues Blatt“. Musterdialog: `--gallery`.
- Etappe 2: Spalten fest (links 264, rechts 340, ziehbar, Doppelklick = Standard, gespeichert in `ui.left_w/right_w`), Blatt mindestens 600 px – sonst klappt die zuerst geöffnete Spalte zur Symbolleiste; Menüband mit fester Höhe, Überlaufpfeilen und Mausrad; „Listen“ ohne Dreierspalte; Blattkopf ohne Überlappung; Blattanzeige „Blatt 11“; Statusleiste mit festem Koordinatenfeld; Prüfen-Knöpfe brechen um, Mehrzahl korrekt; helles Theme als Standard (`ui.rev` 4).

**Stand 18.11.2026: Etappen 3 und 4 umgesetzt.**

- Etappe 3 (`shell/ribbon.rs`): höchstens 5 Gruppen je Reiter, Beschriftungen 1–2 Wörter, jedes Symbol eine Bedeutung (Phosphor). Neue Bausteine im Menüband: `big_split` (oben Hauptaktion, unten Auswahl – Netz, Ordnen, PDF, Drucken, Nummerieren), `big_menu` (Paket, CSV, Neue Sitzung), `small_menu` (Drehen, Rasterweite), `toggle` (Anzeige-Schalter mit ruhiger Tönung statt Akzentfläche), `tiny` (Ausrichten als 4×2-Symbolraster).
  - Start: Zeichnen (gleiche Reihenfolge wie die schwebende Leiste) · Einfügen · Ordnen · Ausrichten. Objekt: Anordnen (+ Drehen ▾) · Gerät (+ Hilfskontakte) · Schutz (+ Formular-Schalter). Blatt: Blätter · Blatt · Ausgabe (PDF ▾ inkl. Revisions-PDF, Drucken ▾). Projekt: Projekt (+ Makros, Übersetzen) · Struktur · Kennzeichnung · Klemmen. Listen: Auswertungen · Leitungen · Artikel · Schaltschrank · Export (CSV ▾). Ansicht: Scrollen · Einblenden · Fenster. KI: Sitzung · Verwalten.
  - Entfernt, weil doppelt: Bearbeiten-Gruppe (Kopfzeile, Blattkopf, Tasten, Strg+K), Navigation und Zoom (schwebende Leiste), „Anzeigen“ (linke Spalte), Prüfen/Revisionen (rechte Spalte), alle „Weitere“-Menüs und die alten Menüfunktionen `edit_menu_items`, `object_menu`, `page_menu`, `special_menu`, `page_menu_commands`, `zoom_menu_items`.
  - Bei 1280 px passt jeder Reiter ohne Überlauf; bei 1024 px läuft nur „Listen“ über (Pfeil rechts).
- Etappe 4 (`app/settings_ui.rs`, `Dialog::Settings`): Strg+, (auch Datei › Einstellungen, Ansicht › Einstellungen, Strg+K) öffnet die Seite mit fünf Kategorien: Darstellung (Thema, Akzent, Spalten, Menüband, Werkzeugleiste, Blätter als Baum), Zeichnen (Linienmodus, Verbindungspunkte, Fang, Nachziehen, Unterbrechen, Raster, Scrollen, Anschlusspunkte, Neue Kennzeichen), Ordner (Bibliotheken, Formulare, Vorlage, Firmenprofil, Artikeldaten – Name + grauer Pfad, Explorer/Ändern/Entfernen), KI (Anbieter-Übersicht, „Einrichten …“ und „Sprache …“ öffnen den bisherigen KI-Dialog, Agenten), Tastenkürzel (ersetzt das F1-Fenster; F1 öffnet diese Kategorie). Feste Höhe, Kategorienwechsel verschiebt nichts. Keine Häkchen mehr im Menüband. Hinweistexte („Datei > KI-Zugang“, „Datei > Formular-Ordner“ …) zeigen auf die neue Heimat.
  - Prüfstand erweitert: `tools/ux-shots.sh` fotografiert zusätzlich die fünf Kategorien (`--settings look|draw|folders|ai|keys`).
- Offen für Etappe 7: Der KI-Dialog (`ai/settings_ui.rs`) ist noch ein eigenes Fenster; er soll in die Kategorie KI wandern.

**Stand 18.11.2026: Stil „Messgerät“ umgesetzt** (Wahl B im Canvas „kloxy.ai Stil“).

- Farbrollen (`widgets/theme.rs`, `Brand::Messgeraet`, Migration `ui_rev` 5): A1 Chartreuse `theme::action` nur für die eine Hauptaktion (Primärknopf mit 7-px-Fase rechts oben) und das aktive Werkzeug (Tönung, Rahmen, 2-px-Balken). A2 Cyan `theme::accent` für Auswahl, Fokus, eingeschaltete Schalter, aktiven Reiter, gewählte Segmente und Listenzeilen (Tönung + `accent_text`, keine vollen Flächen mehr). A3 Magenta `Colors.ai` für KI-Status.
- Flächen: hell Grund #EDEEEA, Leisten #F8F8F6, Felder weiss, Rahmen `line_strong`; dunkel #101214 / #181B1E. Ecken 2 px überall (`R_CTL`, `R_FLOAT`), Schatten kürzer und schwächer.
- Segment-Schalter: ein 1-px-Rahmen, Trennstriche, gewähltes Segment in A2-Tönung.
- Schrift: Font-Gamma 0.85 statt 0.55 (`vendor/egui_glow`, siehe `vendor/README.md`), dunkle Schrift auf hellem Grund wirkt schärfer.
- Titelleiste: „Datei“ als gerahmter Menüknopf (`ribbon::title_menu`); Leerseite und Statuszeile mit kurzen Texten.

**Reihenfolge-Empfehlung:** 0 → 1 → 2 sofort (behebt alle P1 im Gerüst), dann 3 + 4 zusammen (Menüband wird erst schlank, wenn die Einstellungen eine Heimat haben), dann 5 → 6 → 7 → 8 → 9.

**Abhängigkeiten / Risiken**

- Parallele Claude-Sitzungen arbeiten zeitweise in `msedit` (Schaltschrank, Linien). Etappen 2, 3 und 7 berühren viele Dateien → vorher abstimmen, in eigenem Arbeitsbaum umsetzen.
- Screenshot-Läufe schreiben in die echten Einstellungen (`%APPDATA%\Schema-Editor\data\app.ron`). Das Skript aus Etappe 0 muss sichern und zurückspielen.
- Kein Funktionsabbau: Alles, was aus dem Menüband fällt, bleibt über Einstellungen, rechte Spalte oder Strg+K erreichbar (Nutzer-Vorgabe „alle Funktionen behalten“).

---

## 7. Entscheide

Entschieden am 18.11.2026:

| # | Frage | Entscheid |
|---|-------|-----------|
| 1 | Zeichenwerkzeuge nur in der schwebenden Leiste? | **Nein** – bleiben im Menüband › Start und in der schwebenden Leiste. Beide müssen dieselben Symbole und dieselbe Reihenfolge haben. |
| 2 | KI-Reiter im Menüband streichen? | **Nein** – bleibt, wird aber auf zwei Gruppen verkleinert (siehe Abschnitt 4). |
| 3 | Schrift und Symbole | **Inter** als Schrift für die ganze Oberfläche (statt Barlow), **Phosphor** als Symbolschrift (`egui-phosphor` 0.7). Fira Mono bleibt für Werte. |
| 4 | Tabellen als Ansicht in der Mitte | **Ja** – Bauteilliste, Leitungslisten, Datenpunktliste und Artikelliste werden Ansichten neben dem Blatt (Etappe 7). |
| 5 | Standard-Theme | **Hell** (Tusche, Reinweiss). Standard für neue Installationen, und die eigenen Einstellungen werden zurück auf Hell gestellt. Alle Screenshots zur Abnahme zuerst hell. |

Ursprüngliche Fragen:

1. **Zeichenwerkzeuge nur noch in der schwebenden Leiste?** (Empfehlung: ja – wie Figma/KiCad; das Menüband wird dadurch frei für Einfügen/Ordnen.)
2. **KI-Reiter im Menüband streichen?** (Empfehlung: ja – die rechte Spalte ist die KI.)
3. **Symbolschrift Phosphor oder Lucide?** (Empfehlung: Phosphor, weil fertiger egui-Crate.)
4. **Tabellen (Bauteilliste, Leitungslisten …) als Ansicht in der Mitte statt als Fenster?** (Empfehlung: ja.)
5. **Standard-Theme**: zuletzt war „Tusche hell“ festgelegt, die Einstellungen stehen aktuell auf „Dunkel“ – soll das so bleiben?

---

## Stand 18.11.2026 (abends): Aufbau nach JetBrains-Vorbild

Rückmeldung: zu viele Rahmen, Seiten ohne Gliederung („weisse Leinwand mit Text“), Hilfe-Menü unübersichtlich. Vorbild ab jetzt: JetBrains (IntelliJ, neue Oberfläche).

**Regeln**

- **Leisten ohne Rahmen:** Knöpfe in Titelleiste, Blattkopf, Spaltenköpfen und Listen-Werkzeugleisten haben keinen Rahmen, nur eine Hover-Fläche. Eingeschaltet = getönte Fläche. Rahmenknöpfe gibt es nur noch im Fuss von Dialogen und als Feld-Aktion („Wählen …“).
- **Menüs:** Einträge ohne Rahmen, volle Breite, 8/4 px Innenabstand, kein Zeilenumbruch, Tastenkürzel rechts grau (`theme::menu_item`), Gruppentitel klein und grau in normaler Schreibung (`theme::menu_heading`), Notizen `theme::menu_note`. Popups, die keine egui-Menüs sind, nutzen `theme::menu_body`.
- **Dialoge** (`widgets/dialog.rs`): Titelleiste 40 px, getönt, Titel links (wie die egui-Fenster), „?“ für Erklärtexte, Fuss: links Gefahr- oder Nebenaktion, rechts Abbrechen + Primär. `flush(h)` für geteilte Dialoge (Kategorienspalte + Seite).
- **Formulare** (`widgets/form.rs`): Gruppentitel mit Linie bis zum Rand (`section`), optional mit Aktion rechts auf der Linie (`section_action`, z. B. „Einrichten …“). Häkchen bündig links (`check_row`, Tastenkürzel grau daneben), Erklärung grau darunter (`comment`). Pfade als Feld + „Wählen …“ (`path_pick`). Tabellenköpfe `table_head`.
- **Geteilte Dialoge** (Einstellungen, KI-Zugang): links getönte Spalte mit Einträgen (Auswahl = Akzent-Tönung), rechts Seitentitel und Gruppen.
- **Tastenkürzel** als Tastenkappen (`theme::paint_keys` / `key_row`): Einstellungen › Tastenkürzel wie eine Keymap (Wirkung links, Kappen rechts, Bedingung grau darunter), Hilfe-Menü „?“ als Kurztabelle plus Einträge „Alle Tastenkürzel … F1“, „Befehl suchen … Strg+K“, „Einstellungen … Strg+,“.
- **Listenfenster:** Werkzeugleiste (`theme::toolbar` / `toolbar_side`): Ansicht links (Segment), Filter und Aktionen rechts ohne Rahmen; Notiz einzeilig (`note_line`), Spaltentitel `theme::th`, Zellen-Auswahl ohne Rahmen (`theme::cell_menu`).
- **Prüfen** (rechte Spalte): Befunde nach Blatt gruppiert (Blattnummer + Titel + Anzahl), darunter die Befunde ohne Trennlinien.

**Technik:** `vendor/egui` (0.29.1) mit zwei kleinen Änderungen: Fenstertitel links statt Mitte (`TitleBar::ui`), Menüeinträge 8/4 px ohne Umbruch (`set_menu_style`), siehe `vendor/README.md`.

**Umgestellt auf den einheitlichen Dialog:** Hinweis, Text bearbeiten, Neuer Text, Neues Projekt, Ungespeicherte Änderungen, Blatt verschieben / entfernen / einsetzen, Neue Anlage, Aggregat einfügen, Aggregate einlesen, Firmenprofil, Firmenmakros, Projektdaten, Kennzeichnung (Anlage/Ort), Hilfskontaktblock, Übersetzen, Schaltschrank bearbeiten / anlegen, Kennzeichnung nummerieren, =Anlage/+Ort ändern, Klemmen/Kabel nummerieren, Artikeltyp wählen, alle Revisions-Dialoge (ausser Vergleich), Symbol tauschen, KI-Zugang, Kennbuchstaben, Datenpunktliste.

**Bewusst noch egui-Fenster** (verschiebbar, nicht modal): Suchen & Ersetzen (Inhalt neu gegliedert), Leitungslisten, Bauteilliste, Artikelliste (Werkzeugleisten neu), Revisionsvergleich, Bereich prüfen, Symbol einfügen. Sie werden mit Entscheid 4 zu Ansichten in der Mitte.


## Nachtrag 24.11.2026: Symbolreiter als Bildkacheln

Problem: Favoriten und Zuletzt verwendet nahmen den Reiter ein, die Bibliothek war ein Textbaum ohne Bild und kaum erreichbar.

Neu (`msedit/src/sheet/palette.rs`):
- Suchfeld, darunter vier gleichwertige Ansichten: **Häufig** (12 Alltagssymbole), **Favoriten**, **Zuletzt**, **Alle**.
- „Alle“: zwei Auswahllisten, Sektor (Elektrotechnik, Hausinstallation, Schaltschrank …; Bibliotheken nach Namen zusammengeführt) und Gruppe (Motoren, Schütze …). Ohne Gruppenwahl stehen alle Gruppen des Sektors mit Überschrift untereinander.
- Jedes Symbol ist eine Bildkachel mit Name darunter, 3 Spalten bei 1280 px. Gezeichnet werden nur die sichtbaren Zeilen (1400 Symbole bleiben flüssig). Lange Namen werden kleiner statt umgebrochen.
- Die Suche zeigt dieselben Kacheln über die ganze Bibliothek mit Trefferzahl.
- Feste Vorschau unten (104 pt): Mausüber oder gewähltes Symbol gross, mit Nummer, Anschlüssen, Sektor und Gruppe. Nichts springt, wenn ein Symbol gewählt wird.
- Rechtsklick auf eine Kachel: Favorit. Testschalter: `--symview Modus[,Sektor[,Gruppe]]`, `--symsearch Text`.
