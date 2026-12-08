---
status: archived
summary: Drawing comfort plan (snap, crosshair, auto-join preview, latency findings); partly built.
---

# kloxy.ai – Plan: Zeichnen komfortabel, Fang ausgereift, Rückmeldung reich

Stand 26.11.2026 · Grundlage: Release-Build `msdesk.exe`, Kopie von `Schema_A3.ewf`, Blatt 11, Prüfstand mit Messung
(Zeiger-Ereignis → Fangpunkt → Marke im Bild), Code von `mscore::draw::{tools, tools_place}`, `msformat::session::{symbols, wires}`,
`desktop/src/sheet/{pointer, controller, overlay, motion}.ts`.

---

## 1. Was heute passiert (gemessen und angesehen)

| Beobachtung des Nutzers | Ursache im Code | Beleg |
|---|---|---|
| „Der Leitungs-Anhaltspunkt zögert hinter dem Cursor her“ | Die Fangmarke **gleitet** absichtlich zum Fangpunkt (`TAU.snap = 20 ms`, overlay.ts). Dazu zeichnet Windows den Mauszeiger in Hardware 2–3 Bilder früher als die Leinwand. Marke und Zeiger laufen sichtbar auseinander. | Messung: Antwort des Kerns nach **19 ms** (ein Bild), die Marke erreicht den Punkt aber erst nach **≈ 100 ms** (36 ms: 57 %, 69 ms: 90 %, 103 ms: 98 %). |
| „Symbol über eine Leitung: kein Vorschlag zum Einbinden, nichts hervorgehoben“ | Das Einbinden gibt es, aber nur **beim Klick** (`Session::break_wires`: liegen zwei Anschlüsse des neuen Geräts auf einer Leitung, wird das Stück dazwischen entfernt). Beim Bewegen liefert `input_place` nur den Fangpunkt, kein Hover, keinen Plan. | Bild: Schliesser liegt auf L1, die Leitung läuft ungerührt durch das Schattenbild. |
| „Ich möchte im Raster eine Art Hover mit dem Symbol“ | Das Schattenbild gibt es (`ghost`), aber nur als dünne Tönung in der Vorschaufarbe, ohne Anschlusspunkte, ohne Bezug zum Raster. Der Einfügepunkt wird mit dem Fang der Leitung gefangen. | Bild: blasser Schliesser, Fangmarke an der Spitze mit falscher Beschriftung „Mitte“. |
| „Raster-Fangen fühlt sich nicht ausgereift an“ | Mehrere Ursachen: kein Magnet (keine Hysterese), Fangradius fest 10 px, Fangart wird im Frontend **geraten** (`snapKind.ts`, ein Rasterpunkt heisst „Mitte“), kein Fang **auf** einer Leitung (Abzweig), Verschieben rundet nur den Versatz (schief liegende Objekte bleiben schief), die Fang-Spur nimmt **alle** Punkte des Blatts als Quelle (viele zufällige Spuren). | Code `tools.rs::snap_point`, `snap_track`, `input_select` (move). |
| Leistung | Der Kern zerlegt bei **jeder** Zeigerbewegung die Koordinaten aller Objekte aus Text (`o.kind()`, `o.nums()`), `snap_track` sogar zweimal. Bei 700 Objekten noch klein, bei grossen Blättern spürbar. | Code; Messung folgt in Etappe 0. |

Grundsatz bleibt (Entscheid E4): **Der Kern entscheidet, die Oberfläche zeigt.** Was die Vorschau zeigt, ist genau das, was der
Klick tut. Deshalb rechnet derselbe Kerncode die Vorschau und die Änderung.

---

## 2. Ziele (messbar)

| Ziel | Messgrösse | Heute | Soll |
|---|---|---|---|
| Fangmarke klebt am Zeiger | Zeiger-Ereignis → Marke am Ziel (p95) | ≈ 100 ms | **≤ 20 ms** (ein Bild) |
| Fadenkreuz und Marke im selben Bild | Abstand Fadenkreuz ↔ Fangpunkt beim Zeichnen | Hardware-Zeiger 2–3 Bilder voraus | **0 px** (beide werden gemeinsam gezeichnet) |
| Fang im Kern billig | `core_us` je Bewegung bei 3000 Objekten (p95) | unbekannt | **≤ 1 ms** |
| Vorschau = Ergebnis | Testfälle Plan vs. Klick | – | **identisch** (Testfälle im Kern) |
| Einbinden sichtbar | Symbol über Leitung | nichts | Leitung hervorgehoben, Lücke, Anschlüsse grün, Hinweis |

---

## 3. Etappen

Reihenfolge nach spürbarem Nutzen. Jede Etappe endet mit Tests im Kern, Prüfstand-Messung und Bild, einem Review und
Eintrag in `docs/tauri-umbau-plan.md`.

### Etappe 0 – Messen (½ Tag) ✔ erledigt 26.11.2026
- Prüfstand-Skript „Zeichnen“: Zeiger springt über eine Leitung, misst je Bild Fangpunkt des Kerns, gezeigte Marke,
  Schattenbild; Leitung mit 10 Knicken; Symbol über 3 Leitungen. Ausgabe p50/p95 in der Leistungsanzeige (Strg+Umschalt+F9).
- Testblatt mit 3000 Objekten (Blatt 11 vervielfacht), damit Fangkosten sichtbar werden.
- Ergebnis legt fest, ob Etappe 5 (Vorhersage im Frontend) nötig ist.

### Etappe 1 – Sofort spürbar: kein Nachlaufen (1 Tag) ✔ erledigt 26.11.2026 (Zahlen und Abweichungen: `docs/tauri-umbau-plan.md`, „Zeichnen-Komfort, Etappe 0–1“)
1. **Fangmarke springt.** Das Gleiten (`TAU.snap`) fällt weg; nur die Beschriftung blendet. Bei 60 Hz ist jede Glättung Verzug.
2. **Eigenes Fadenkreuz.** In Zeichenwerkzeugen (Leitung, Symbol, Punkt, Text, Formen, Klemme …) ist der Windows-Zeiger über
   dem Blatt aus (`cursor: none`). Das Fadenkreuz wird im Overlay **am Fangpunkt** gezeichnet, im selben Bild wie Vorschau und
   Schattenbild. Kein Auseinanderlaufen mehr. Einstellung: klein (Standard, 24 px) oder über die ganze Ansicht (wie AutoCAD).
   Zwischen zwei Antworten des Kerns steht das Fadenkreuz am rohen Zeiger, damit es nie stehen bleibt.
3. **Fangart vom Kern.** `InputOut.snap_kind` (Anschluss, Leitungsende, Auf Leitung, Schnittpunkt, Spur, Raster, frei).
   `snapKind.ts` (Raten aus der Zeichnung) entfällt, die falsche „Mitte“ verschwindet.
4. **Fang-Index im Kern.** Fangkandidaten (Anschlüsse, Leitungsenden, Leitungsstücke) je Blatt und Stand einmal aufbauen
   (wie `page_items`), mit einfachem Raster-Eimer für die Suche. Keine Textzerlegung je Bewegung; `snap_track` nutzt denselben Index.
5. `pointerrawupdate` statt `pointermove` prüfen (Chromium liefert damit früher, wo verfügbar).

Abnahme: Messung Etappe 0 erneut; Zeiger → Marke p95 ≤ 20 ms; Bildpaar vorher/nachher.
Ergebnis: Marke am Ziel p50/p95 117/136 ms → 15,7/20,4 ms (ein Bild); Kern je Bewegung bei 3000 Objekten 2984/4521 µs → 8/10 µs. Fadenkreuz steht am zuletzt beantworteten Fangpunkt (nicht am rohen Zeiger, siehe Abweichung).

### Etappe 2 – Fang, der sich richtig anfühlt (2 Tage) ✔ erledigt 26.11.2026 (Zahlen und Grenzen: `docs/tauri-umbau-plan.md`, „Zeichnen-Komfort, Etappe 2“)
1. **Eine Fangordnung, im Kern beschrieben:** Anschluss > Leitungsende > Schnittpunkt > Auf Leitung > Spur > Raster.
   Fangradius in **Bildschirmpixeln** (Einstellung, Standard 10 px) statt fest.
2. **Magnet (Hysterese).** Hat der Fang einen Anschluss gepackt, hält er ihn, bis der Zeiger den 1,5-fachen Radius verlässt.
   Kein Flackern zwischen zwei nahen Punkten. Zustand im `ToolState`.
3. **Fang auf Leitung.** Liegt der Zeiger auf einer Leitung, rastet er auf den nächsten Rasterpunkt **auf** dieser Leitung
   (Abzweig, T-Verbindung). Der Verbindungspunkt beim Klick kommt wie heute über `auto_dots`.
4. **Schnittpunkt** zweier Leitungen als Fangart.
5. **Verschieben rastet absolut:** der Bezugspunkt (Einfügepunkt bzw. erster Anschluss) landet auf dem Raster, nicht nur der
   Versatz wird gerundet. Schief liegende Objekte kommen beim ersten Ziehen ins Raster.
6. **Spur nur von erworbenen Punkten:** Startpunkt der Leitung plus Punkte, über denen der Zeiger kurz (≈ 300 ms) stand
   (wie AutoCAD). Erworbene Punkte bekommen ein kleines Kreuz. Schluss mit zufälligen Spuren quer übers Blatt.
7. **Fang kurz aus:** Alt gedrückt halten = frei (ohne Raster und Anschlüsse). `InputEv` bekommt `alt` (und `ctrl`).
8. **Raster am Zeiger:** Ist das Raster aus (F7), zeigen Zeichenwerkzeuge einen weichen Fleck aus Rasterpunkten um das
   Fadenkreuz (≈ 5 × 5 Punkte, nach aussen ausblendend). Man sieht, wohin es rastet, ohne das ganze Raster.

Abnahme: Kerntests je Fangart und für die Hysterese; Prüfstand: Abzweig von L1 mitten auf der Leitung, Objekt schief
gezogen → im Raster; Bild der Spur nur vom Startpunkt.

### Etappe 3 – Symbol setzen mit Vorschau und Einbinden (3 Tage) ✔ erledigt 26.11.2026 (Zahlen, Grenzen, offene Punkte: `docs/tauri-umbau-plan.md`, „Zeichnen-Komfort, Etappe 3“)
1. **Plan im Kern: `place_plan`.** Bei jeder Bewegung des Symbol-Werkzeugs rechnet der Kern:
   Einfügepunkt (gefangen), betroffene Leitungen, Schnittstellen, entstehende Verbindungen, offene Anschlüsse, das nächste
   freie Kennzeichen. Der Klick wendet **denselben** Plan an (heute: `place_symbol` + `break_wires`). Tests: Vorschau = Ergebnis.
2. **Magnet auf Leitungen.** Kommt das Schattenbild in die Nähe einer Leitung, rastet es so ein, dass seine Anschlussachse
   **auf** der Leitung liegt. Mehrpolige Geräte (Schütz, Motorschutz) rasten mit allen Polen auf ihre drei Leitungen.
3. **Rückmeldung im Bild:**
   - die Leitung, in die eingebunden wird, leuchtet in der Auswahlfarbe;
   - das Stück zwischen den Anschlüssen ist ausgeblendet (Lücke, wie nach dem Klick);
   - Anschlüsse als Kreise: grün = wird verbunden, orange = bleibt offen;
   - Kennzeichen-Vorschau („-K3“ statt „-?“);
   - Hinweis am Zeiger: „Klick bindet in L1 ein · Alt: nur ablegen“.
4. **Drehen und Spiegeln vor dem Setzen:** R dreht das Schattenbild um 90°, Umschalt+R spiegelt. Liegt die Leitung quer zur
   Anschlussachse, bietet der Hinweis „Tab: passend drehen“ an. Der Kern liefert dafür das gedrehte Schattenbild einmal je
   Drehung (nicht je Bewegung).
5. **Autoconnect schon in der Vorschau:** die vorgeschlagenen Leitungen zu offenen Enden in der Nähe erscheinen gestrichelt,
   solange das Symbol schwebt (heute erst nach dem Klick).
6. **Deutlicheres Schattenbild:** echte Linienfarbe mit 60 % Deckkraft statt blasser Tönung, Anschlusspunkte sichtbar.
   Die Fangmarke sitzt am Einfügepunkt und heisst „Einfügepunkt“.
7. **Ziehen aus der Liste:** ein Symbol aus dem Symbol-Wähler oder der Liste „Zu platzieren“ direkt aufs Blatt ziehen, mit
   demselben Schattenbild und Plan.
8. Gegenstück: Löschen eines eingebundenen Geräts schliesst die Leitung wieder (`close_wires` gibt es). Prüfen, ob es überall greift.

Abnahme: Kerntests für Schliesser auf senkrechter Leitung, auf waagrechter Leitung mit Drehung, Schütz auf drei Leitungen,
Alt = ohne Einbinden, Rückgängig = genau ein Schritt; Prüfstand-Bilder der Vorschau; Datei danach in EWF-Form
(Round-Trip-Test).

### Etappe 4 – Leitung zeichnen komfortabler (2 Tage) ✔ erledigt 26.11.2026 (Zahlen, Grenzen, offene Punkte: `docs/tauri-umbau-plan.md`, „Zeichnen-Komfort, Etappe 4“)
1. **Vorschau zeigt die Folgen:** Verbindungspunkt am Abzweig, Ring „endet hier“ an einem Anschluss, Kreuzung ohne
   Verbindung als kleiner Bogen oder Lücke markiert.
2. **Rückschritt** nimmt das letzte Stück der laufenden Leitung zurück (ohne die ganze Leitung abzubrechen).
   **Doppelklick** beendet.
3. **Weiterzeichnen am Ende** einer bestehenden Leitung: Klick auf ein offenes Ende setzt dort fort (statt neu zu beginnen).
4. **Hover im Auswahl-Werkzeug:** Leitung mit Enden, Gerät mit Anschlüssen und Kennzeichen hervorheben; offene Anschlüsse orange.
5. **Länge und Winkel** bleiben am Zeiger (gibt es), neu mit der Fangart in derselben Zeile.

Abnahme: Kerntests Rückschritt, Fortsetzen, Kreuzung; Prüfstand mit Leitung über 5 Knicke und Abzweig.

### Etappe 5 – nur falls nötig: Vorhersage im Frontend (2–3 Tage, Entscheid nach Etappe 0/1)
Bleibt nach Etappe 1 mehr als ein Bild Verzug, rechnet die Oberfläche den Fang selbst vor, im selben Bild wie das Ereignis.
Der Kern liefert dazu je Blattstand die **Fangliste** (Kandidaten aus dem Index von Etappe 1). Damit es keine zweite Wahrheit
gibt, wird die Fangregel ein eigener kleiner Baustein ohne Abhängigkeiten (`mssnap`), einmal für den Kern und als WASM für
die Oberfläche gebaut. Der Klick geht weiter an den Kern, der mit derselben Regel rechnet.

---

## 4. Entscheide, die ich vorschlage

| Frage | Vorschlag | Warum |
|---|---|---|
| Einbinden automatisch oder nachfragen? | **Automatisch**, sichtbar in der Vorschau, **Alt** = ohne Einbinden | Man sieht vor dem Klick, was passiert; Nachfragen bremst. |
| Fadenkreuz | **klein** als Standard, „ganze Ansicht“ als Einstellung | Ruhig (Layout-Regeln), AutoCAD-Nutzer finden ihres. |
| Taste für „Fang kurz aus“ | **Alt** halten | Umschalt ist schon Mehrfachauswahl, Strg ist Verweis folgen. |
| Glättung von Marken | **keine** bei Fang und Fadenkreuz; Blenden nur bei Beschriftungen und Hover | Zeichnen braucht Genauigkeit vor Weichheit. |

---

## 5. Was sich an Schnittstellen ändert

- `InputEv`: `alt`, `ctrl` (Modifikatoren).
- `InputOut`: `snap_kind`, `place_plan` (Leitungen, Lücken, Anschlüsse mit Zustand, Kennzeichen), `acquired` (erworbene
  Spurpunkte), `cursor` (Fadenkreuz-Ort, gleich dem Fangpunkt).
- Neue Befehle: `tool.place.rotate`, `tool.place.mirror`, `tool.line.back` (Rückschritt).
- Einstellungen (Kern, `settings.rs`): `snap_radius_px`, `crosshair` („klein“/„ganz“), `local_grid` (an/aus).

## 6. Risiken

- **EWF-Verträglichkeit beim Einbinden:** Aufgetrennte Leitungen sind gewöhnliche `Line`-Objekte (wie heute). Der
  Round-Trip-Test über den Korpus bleibt Pflicht; nach Etappe 3 eine Kopie in EWF öffnen (sobald ein Mac da ist).
- **Hysterese und Spur** brauchen Zustand im Werkzeug. Er wird bei Blattwechsel, Zoom und Werkzeugwechsel verworfen, damit
  nichts klebt.
- **Fadenkreuz statt Windows-Zeiger:** Friert die Oberfläche ein, ist kein Zeiger zu sehen. Darum nur über dem Blatt und nur in
  Zeichenwerkzeugen, und bei fehlender Antwort des Kerns (> 250 ms) zurück zum Windows-Zeiger.

## 7. Aufwand und Reihenfolge

| Etappe | Inhalt | Aufwand |
|---|---|---|
| 0 | Messen | ½ Tag |
| 1 | Kein Nachlaufen: Marke springt, eigenes Fadenkreuz, Fangart vom Kern, Fang-Index | 1 Tag |
| 2 | Fang: Ordnung, Magnet, auf Leitung, Schnittpunkt, absolut verschieben, Spur, Alt, Raster am Zeiger | 2 Tage |
| 3 | Symbol: Plan, Magnet auf Leitung, Einbinden-Vorschau, Drehen, Autoconnect live, Ziehen aus der Liste | 3 Tage |
| 4 | Leitung: Folgen in der Vorschau, Rückschritt, Fortsetzen, Hover | 2 Tage |
| 5 | Vorhersage im Frontend (nur wenn nötig) | 2–3 Tage |

## 8. Fehlerrunde nach dem ersten Test an der echten Maus (2026-11-27)

Rückmeldung des Nutzers und was daraus wurde:

| Befund | Ursache | Behoben |
|---|---|---|
| Feldabgang springt beim Klick | Das Schattenbild stand 60 pt unter dem Zeiger, der Klick rastete die Klemmenlinie aber auf die nächste Klemmenreihe und rechnete mit dem Versatz der Anschlüsse. | Kern rechnet die Lage einmal (`feeder_layout`) für Vorschau und Klick; `InputOut::feeder` meldet Gerät, Klemmenlinie und Klemmen, die Leitungen stehen in `preview`. |
| Keine Hilfslinien beim Setzen und Verschieben | gab es nicht | `draw/align.rs`: gleiche Höhe oder Flucht wie ein Anschluss eines anderen Geräts, Mitte eines Pfads. Mit Raster zieht eine Hilfslinie höchstens knapp eine halbe Rasterweite (Nachbarzeile bleibt erreichbar), sonst bis zum Fangradius. Gilt beim Symbol-Setzen, Ziehen der Auswahl und im Verschieben-Werkzeug; Alt schaltet sie ab. Einstellung `hilfslinien`. |
| Rahmen um Punkte auf einer Leitung wählt die Leitung mit | Von rechts nach links wählte der Rahmen wie AutoCAD alles Berührte. | Vorgabe jetzt: in beiden Richtungen nur ganz Umschlossenes. AutoCAD-Verhalten als Einstellung `kreuzend`. |
| Mit der Leitung über einem Motor erscheint die Anschlussmarke erst direkt am Anschluss | Marken nur beim Fang. | Das Leitungswerkzeug zeigt die Anschlüsse des Geräts nahe dem Zeiger (offen orange, belegt grün), bevor der Fang einen packt. |
| Klick auf ein Gerät in einer Leitung griff die Leitung | Der Leitungsgriff (1,5-fache Toleranz) kam vor dem Gerät. | Ist ein Gerät (Striche, keine Texte) mindestens so nah wie die Leitung, gewinnt das Gerät. |

**Fehlersuche im Prüfstand (gleicher Tag):** ein Agent hat Setzen, Leitungen, Auswählen und Verschieben systematisch geprüft;
jeder Befund steht als Regressionstest in `crates/mscore/tests/bugjagd.rs` (b1–b21). Behoben:

- Doppelklick mit dem Symbol-Werkzeug setzte zwei Geräte übereinander (`place_last`).
- Auswahl erschien auf dem Blatt unter dem Zeiger statt auf ihrem eigenen (`InputOut::sel_page`).
- Umschalt+Klick auf eine Leitung nimmt jetzt den ganzen Zug wie ein gewöhnlicher Klick.
- Rückgängig mitten im Leitungzeichnen wirkt wie Backspace (vorher hing der Start in der Luft).
- Leitungsende ziehen fängt wie das Leitungswerkzeug (Anschluss vor Leitung), ohne an der eigenen Leitung zu kleben; Leitungsende,
  Knick einfügen und Klemmen-Werkzeug rasten mit dem Nullpunkt des Blatts.
- Hover zeigt genau, was der Klick packt (`Workspace::pick`): Leitung als ganzer Zug, Gerät oder Text, wenn mindestens so nah.
- Einbinden trennt keine Leitung mehr auf, wenn zwischen den Anschlüssen ein Abzweig liegt (Hinweis in der Vorschau).
- Verschieben: ein Stich von einer Schiene gleitet mit seinem Abzweig entlang der Schiene (vorher lag ein Stück deckungsgleich
  auf ihr); Anschluss auf Anschluss bekommt beim Verschieben eine Leitung (vorher ging die Verbindung still verloren).
