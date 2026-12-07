# Plan: Blatt-Tabs (in neuem Tab öffnen, Tabs lösen)

Stand 2026-12-07. Entscheide des Nutzers:
- **Ein Blatt je Tab**, wie EPLAN. Der Tab zeigt nur dieses Blatt, mit eigenem Zoom und Ausschnitt. Der erste Tab
  «Alle Blätter» bleibt die heutige durchgehende Ansicht und lässt sich nicht schliessen.
- **Gelöste Tabs sind voll bearbeitbar**: zeichnen, verschieben, alle Werkzeuge. Auswahl und Werkzeug sind gemeinsam,
  denn es gibt einen Kern.
- **Öffnen über das Kontextmenü**: in der Blattliste, im Projektbaum und auf dem Blatt selbst.
- **Tabs und gelöste Tab-Fenster kommen beim Neustart wieder**, je Projekt.

## Heute

- Es gibt genau eine Blattansicht (`SheetController`, `view.sheet`). Sie zeigt alle Blätter untereinander.
- `view.sheet` steht in 28 Dateien, meist für «die Ansicht, auf die sich ein Befehl bezieht».
- Gelöste Fenster (`panel-…`) zeigen kein Blatt. Sie schicken Befehle über die Brücke (`dock/bridge.ts`) ans
  Hauptfenster.
- Der Kern kann schon mehrere Ansichten bedienen: Jede Eingabe bringt ihr Blatt mit (`InputEv.page`). Auswahl, Werkzeug
  und Ziehen gibt es einmal, und eine Maus bedient ohnehin nur eine Ansicht. Die Antworten mit «nur Geändertem»
  (`wire::InputWire`) erkennen ein zweites Fenster an der Nummer und schicken ihm dann ganze Antworten.

## Aufbau

- **`view.sheet` bleibt die aktive Ansicht**, also die des sichtbaren Tabs. So bleiben die 28 Stellen, wie sie sind.
  Neu ist `view.all`: Alle Ansichten bekommen, was für alle gilt:
  - geänderte Blätter (`refresh`),
  - neue Blattliste (`setPages`: ein Blatt-Tab nimmt nur sein Blatt),
  - Auswahl (`setSelection`), Raster, Farbschema.
- **Tab-Modell** (`sheet/tabs.ts`, reine Funktionen wie `dock/model.ts`):
  - Liste der Tabs `{ id, page }` und der aktive Tab; `page: null` ist «Alle Blätter».
  - Öffnen: Ist das Blatt schon in einem Tab, wird dieser aktiv.
  - Schliessen; Abgleich mit der Blattliste: Ein Tab, dessen Blatt es nicht mehr gibt, geht zu.
  - Gespeichert je Projekt im `localStorage`, wie das Dock-Layout.
- **Tab-Leiste** über dem Blatt:
  - Titel = Blattnummer und Titel; Schliessen mit × oder Mittelklick.
  - Strg+W schliesst, Strg+Tab und Strg+Umschalt+Tab wechseln.
  - Jeder Tab hat eigene Leinwände und einen eigenen Controller. Unsichtbare Tabs zeichnen nicht.
- **Wechsel des Tabs**: `view.sheet` und die Rückrufe des Controllers (Blatt, Zoom, Zeiger) gehen an den neuen Tab, der
  Kern bekommt das Blatt (`set_page`).

## Etappen

| # | Inhalt | Fertig, wenn |
|---|---|---|
| **T1** | Tabs im Hauptfenster: Modell, Leiste, eine Ansicht je Tab, `view.all`, «In neuem Tab öffnen» in Blattliste, Projektbaum und Blatt-Kontextmenü, Tastenkürzel, Speichern je Projekt | Blatt in neuem Tab öffnen, darin zeichnen; die Änderung erscheint in «Alle Blätter»; Neustart stellt die Tabs wieder her |
| **T2** | Tab lösen: eigenes Fenster `blatt-…` mit voller Blattansicht. Befehle mit Ergebnis gehen wie bei den gelösten Reitern ans Hauptfenster; geänderte Blätter verteilt das Hauptfenster an alle Fenster. Ansicht (Zoom, Scrollen) bleibt im Fenster. Andocken; Lage gemerkt wie bei `panel-…` | Tab auf den zweiten Bildschirm lösen, dort zeichnen; Hauptfenster und gelöstes Fenster zeigen dasselbe; Neustart öffnet das Fenster wieder |

Jede Etappe im eigenen Arbeitsbaum, mit Tests für das Tab-Modell (Öffnen, Schliessen, Abgleich, Speichern) und dem
Prüfstand der App.

### Stand T1 (7.12.2026, Zweig `tabs`)

- Tab-Modell `desktop/src/sheet/tabs.ts`, 7 Tests in `desktop/tests/tabs.test.ts` (`node --test`, neu in `check.ps1`).
  Speicher und Abgleich mit der Blattliste `shell/sheetTabs.ts`, Leiste und Ansichten `shell/SheetArea.tsx`.
- Geprüft in einer getrennten Instanz am Beispielprojekt (Mehrzweckhalle Nord): Blatt 101 in neuem Tab, darin ein
  Rechteck mit echten Mausereignissen gezeichnet; «Alle Blätter» lädt Blatt 101 neu (Stand 0 → 2) und zeigt die
  Auswahl; Strg+Tab wechselt; Neustart stellt «101 Einspeisung» als aktiven Tab wieder her; Strg+W schliesst.
- Befund dabei: Der zeichnende Tab führte den Stand nur am gezeigten Blatt nach, nicht in seiner Blattliste. Sprang
  er weg und zurück, hätte er das alte Bild aus dem Zwischenspeicher gezeigt (Stand = Schlüssel der Bilder). Jetzt
  führen `refresh` und der Pfad nach dem Zeichnen beide über `SheetController.noteGen`.

## Offen

- Doppelt öffnen: Heute wird der vorhandene Tab aktiv. Soll ein Blatt auch zweimal offen sein können (z. B. zwei
  Ausschnitte desselben Blatts)? Nicht in T1.
- Tab ziehen, um die Reihenfolge zu ändern: T1 nur, wenn es mit der Leiste einfach geht, sonst danach.
