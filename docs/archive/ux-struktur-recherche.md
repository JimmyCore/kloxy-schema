---
status: archived
summary: UX structure research and area plan for the Tauri rebuild; done.
---

# UX-Schritt 3: Struktur – Recherche und Bereichsplan

Stand 2026-11-25. Grundlage: Antworten aus Schritt 1 und das Inventar aus Schritt 2 (Anhang A in `tauri-umbau-plan.md`).

**Hauptaufgaben in dieser Reihenfolge:** Symbole einsetzen → Prinzipschema → Elektroschaltplan → SPS-E/A.

**Vorgaben des Nutzers:**
- Die KI ist immer sichtbar.
- Ein unterer Bereich ist ok.
- Gewohntes Vorbild ist AutoCAD.

**Bildschirm des Nutzers (gemessen in T0):** 1920×1200 bei 150 %, also **1280×800 logische Pixel**. Das ist der Massstab, nicht 1440×900.

## 1. Was die Vorbilder lösen

| Vorbild | Lösung | Quelle | Folgerung für uns |
|---|---|---|---|
| AutoCAD Electrical: Project Manager | Eine Blattliste je Projekt, links angedockt. Die Reihenfolge der Blätter steuert projektweite Läufe (Nummerieren, Neu-Sortieren). Darunter Details und Vorschau des markierten Blatts. Rechtsklick für Projektbefehle (Schriftfeld aktualisieren, Blattliste). | [Projects Tab](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-79E83296-12EF-43D9-87A8-E127519FF784.htm), [About Projects](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-AF1F81F8-07B3-4CA0-A576-5FDA3ED3F68A.htm), [Drawing Display](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-9802511E-319B-403F-B359-A8E76BE95A3B.htm) | Links steht der Projektbaum. Blatt-Eigenschaften erscheinen als Details unter der Liste, nicht in einem eigenen Reiter. |
| AutoCAD Electrical: Icon Menu / Insert Component | Symbole werden über ein Symbolmenü eingesetzt, das nach Funktion in Seiten gegliedert ist. Das Menü hängt von der Norm ab (IEC/JIC). Vor dem Platzieren wählt man die Lage (waagrecht/senkrecht). Eigene Schaltungen werden selbst zu Symbolen im Menü. | [Inserting Schematic Components](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-6F47B8CA-48DE-4543-8B6B-D1CF84DF52DE.htm), [Icon Menu Wizard](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-5984B928-0DBA-4D91-9F22-9B23851C39D0.htm) | Symbole einsetzen ist ein **Befehl mit eigenem Wähler**, kein ständiger Reiter. Der Inhalt folgt der Blattart (Prinzip/Elektro). Pakete und Makros stehen im selben Wähler. |
| AutoCAD Electrical: PLC I/O Utility | E/A-Blätter entstehen aus einer Tabelle (xls/csv): Modul, Adresse, Text, Zwischengeräte. Die Einrichtung wird gespeichert und wiederverwendet. | [Spreadsheet to PLC I/O](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-6C873C2B-E65C-4B8F-8ECA-2104825B3694.htm), [PLC-Blätter aus Datei](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-031C981D-DF71-4354-B21B-EE12C7120FA0.htm) | SPS-E/A ist **eine Tabelle, die Blätter treibt**. Sie gehört in den unteren Bereich, gross und sortierbar, mit Sprung ins Blatt. Sie ist kein kleiner Knopf unter „Listen“. |
| EPLAN Preplanning | Die Vorplanung (Segmente, Funktionsvorlagen, SPS-Adressen) ist eine Vorlage für den Schaltplan. Aus dem Vorplanungs-Navigator wird per Ziehen platziert, und die Verknüpfung bleibt bestehen. Fehlerhafte Segmente sind im Navigator markiert. | [Vorgehensweise](https://www.eplan.help/en-us/infoportal/content/Plattform/2026/Content/htm/planninggui_k_vorgehensweise.htm), [Objekte zuweisen](https://www.eplan.help/en-us/infoportal/content/Plattform/2026/Content/htm/planninggui_h_objektezuweisen.htm), [Navigator](https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/planninggui_d_navigator.htm) | Das ist genau der Ablauf **Prinzip → Elektro**: Aggregate und Datenpunkte aus dem Prinzipschema als Liste, aus der man in den Stromlauf zieht. Ein Zeichen zeigt, was noch nicht platziert oder abweichend ist. Das ersetzt den heutigen „Abgleich“-Reiter. |
| EPLAN Navigatoren + Meldungsverwaltung | Blatt-, Geräte- und SPS-Navigator. Die Meldungsverwaltung lässt sich auf die Auswahl im Navigator filtern. | [Besonderheiten Navigatoren](https://eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/userinterface_k_besonderheitennavigatoren.htm) | Prüfbefunde stehen unten und folgen der Auswahl: aktuelles Blatt, gewähltes Gerät oder ganzes Projekt. |
| AutoCAD Statusleiste | Zeichenhilfen sitzen unten rechts als Schalter: Ortho, Polar, Objektfang, Fangspur. Sie sind per F-Taste und als getippter Befehl erreichbar. | [Status Bar](https://help.autodesk.com/cloudhelp/2021/ENU/AutoCAD-DidYouKnow/files/GUID-0E4DE630-C2D9-4C0B-889B-16774D8AB1EE.htm), [Zeichenhilfen](https://help.autodesk.com/cloudhelp/2022/ENU/AutoCAD-Core/files/GUID-E3B34B0A-EA98-45E9-937A-BF5FEF4152DB.htm), [Tastenkürzel](https://novedge.com/blogs/design-news/autocad-tip-configure-status-bar-toggles-for-precision-drafting) | Raster, Fangen, Linienmodus (90°/Auto/45°/Frei) und Fang-Spur gehören in die Statusleiste, nicht ins Menüband „Ansicht“. Dazu die Befehlszeile. |
| JetBrains (neue Oberfläche) | Senkrechte Werkzeugfenster oben in der linken und rechten Leiste, waagrechte unten. Probleme stehen in einem waagrechten Fenster mit Reitern „Aktuelle Datei“ und „Projekt“. | [Tool windows](https://www.jetbrains.com/help/rider/Tool_Windows.html), [Problems](https://www.jetbrains.com/help/idea/2026.2/problems-tool-window.html), [New UI](https://www.jetbrains.com/help/idea/new-ui.html) | Es gibt drei feste Andockorte: links, rechts und unten. Jeder hat eine ruhige Symbolleiste zum Ein- und Ausklappen. Prüfen hat die Reiter „Dieses Blatt“ und „Projekt“. |
| WCAG 1.4.1 | Farbe darf nicht das einzige Merkmal sein. Status braucht zusätzlich Form oder Text. | [Understanding 1.4.1](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html), [MDN](https://developer.mozilla.org/docs/Web/Accessibility/Understanding_WCAG/Perceivable/Use_of_color) | Keine Farbpunkte. Fehler ist ein Kreuz, Warnung ein Dreieck, Hinweis ein i, jeweils mit Zahl. Rot nur beim Fehler. |

## 2. Regeln für die neue Struktur

1. **Drei feste Andockorte, höchstens zwei Ebenen.** Links das Projekt, rechts die KI, unten die Ergebnisse. Jeder Ort hat höchstens eine Reiterreihe, und es gibt keine Umschalter-Reihen in Reitern.
2. **Jede Hauptaufgabe hat einen sichtbaren Ort.**
   - Symbole einsetzen: Wähler am Cursor (Einfg) und im Menüband.
   - Prinzip → Elektro: Navigator „Zu platzieren“.
   - SPS-E/A: Tabelle unten.
3. **Eigenschaften folgen der Auswahl.** Sie stehen nicht als Reiter neben der KI, weil die KI immer sichtbar bleibt.
4. **Der Normalfall wird nicht angezeigt.** Kein „● Gespeichert“, keine Starter-Liste. Erklärtexte gibt es nur in leeren Zuständen, in einem Satz.
5. **Zeichenhilfen sitzen in der Statusleiste, Befehle in der Befehlszeile** (AutoCAD-Gewohnheit, siehe Befehlssystem E5).
6. **Platz auf 1280×800:**
   - Links 240 + rechts 320 lässt der Zeichenfläche nur rund 720 Pixel.
   - Deshalb klappt die linke Spalte auf eine Symbolleiste (40) zusammen, sobald man zeichnet.
   - Die KI-Spalte lässt sich schmal stellen, bleibt aber sichtbar.

## 3. Drei Varianten für die grauen Wireframes (UX-Schritt 4)

Alle drei Varianten erfüllen die Regeln oben. Sie unterscheiden sich darin, **wo Eigenschaften stehen** und **wie stark der Arbeitsablauf führt**.

| | A „Werkbank“ (AutoCAD-nah) | B „Ablauf“ (Phasen führen) | C „Palette links“ |
|---|---|---|---|
| Oben | Menüband in einer Zeile + Befehlssuche | Phasenleiste **Prinzip · Elektro · SPS-E/A** + schmales Menüband je Phase | Menüband in einer Zeile |
| Links | Projekt: Blätter / Geräte (2 Reiter), darunter Details | Inhalt je Phase: Prinzip zeigt Aggregate + Katalog, Elektro zeigt „Zu platzieren“ + Geräte, SPS zeigt Module | oben Projekt, **unten Eigenschaften** (wie die AutoCAD-Eigenschaftenpalette) |
| Rechts | Eigenschaften (einklappbar, oben) + KI (unten, immer) | KI (ganze Höhe); Eigenschaften als Abschnitt im Kopf der KI-Spalte, nur bei Auswahl | nur KI (ganze Höhe) |
| Unten | Befehlszeile · Prüfen · E/A-Tabelle · Listen | je Phase: Prinzip zeigt Datenpunkte, Elektro zeigt Prüfen, SPS zeigt die E/A-Tabelle (gross) | Befehlszeile · Prüfen · E/A-Tabelle · Listen |
| Stärke | vertraut für AutoCAD-Leute | Arbeitsablauf sofort sichtbar, wenig gleichzeitig | Zeichenfläche am breitesten, KI ungestört |
| Risiko | rechts wird es eng | ein Phasenwechsel kostet einen Klick | links lang, Eigenschaften weit vom Objekt |

**Nachtrag Schritt 6 (2026-11-25), ersetzt den Kopfbereich unten:**
- Die Phasenleiste aus drei Segment-Knöpfen und das einzeilige Menüband wirkten laut Nutzer „wie ein Hobby-Projekt“.
- Gewählt ist **K1 „Arbeitsbereich“ mit Kontext-Reiter für die Auswahl**:
  - Titelleiste (32 px) mit Schnellzugriff.
  - Reiterzeile (30 px) mit der Arbeitsbereich-Wahl Prinzip · Elektro · SPS-E/A ganz links (wie Fusion 360 und EPLAN).
  - Volles Menüband (92 px) mit Gruppen, eingeklappt mit Strg+F1.
  - Rechts erscheint bei Auswahl der Reiter „Gerät -K12“ (wie AutoCAD).
- Farbe ist **B „Leitwarte“**: dunkles Graphit, Akzent Leiterorange #EC5B13 nur für aktiven Reiter, aktives Werkzeug, Hauptknopf und eingeschaltete Zeichenhilfen.
- Bausteine und Tokens: Designsystem https://claude.ai/artifact/DW7LCcwNzyeEC78qwZamAw (`TitleBar`, `Ribbon`, `WorkspaceSwitcher`).
- Varianten: https://claude.ai/artifact/BdEqeoddCb3ZAQR3EWFofN

**Entscheid Nutzer 2026-11-25: Variante B „Ablauf“ mit der Befehlszeile aus A.** Wireframes: https://claude.ai/artifact/X6wq49XkLsAY9g9ww5jipA

Damit gilt:
- **Oben:** Phasenleiste Prinzip · Elektro · SPS-E/A, darunter das Menüband der jeweiligen Phase.
- **Links:** Inhalt je Phase. Prinzip zeigt Aggregate und Katalog, Elektro „Zu platzieren“, SPS-E/A die Module mit Belegung.
- **Rechts:** Die KI über die ganze Höhe, immer sichtbar. Die Eigenschaften klappen bei einer Auswahl oben in der KI-Spalte auf.
- **Unten:** Die Befehlszeile (AutoCAD-Gewohnheit, immer da) und darunter der Bereich der Phase. Prinzip zeigt Datenpunkte, Elektro „Prüfen“, SPS-E/A die grosse E/A-Tabelle.
- **Statusleiste:** Raster, Fangen, Fang-Spur und Linienmodus.

Ursprünglicher Auftrag für die Wireframes: die drei Varianten als klickbare graue Wireframes bei 1280×800, durchgespielt an vier Aufgaben:
1. Motor-Symbol einsetzen.
2. Pumpe im Prinzipschema anlegen.
3. Ihren Feldabgang im Stromlauf platzieren.
4. Ihre E/A in der Tabelle prüfen.
