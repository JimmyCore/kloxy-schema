---
status: archived
summary: Sheet tabs plan with stage notes; stage table in sheet-tabs.md.
---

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
- T1 in main (d2aff2c, 8.12.2026).

### Stand T2 (8.12.2026, Zweig `tabs-t2`)

- Lösen: Tab aus der Leiste ziehen (mehr als 40 px darüber oder darunter loslassen), Rechtsklick auf den Tab «In neuem
  Fenster», Befehl `tab.detach` (TABLÖSEN), oder «In neuem Fenster öffnen» im Kontextmenü von Blatt und Blattliste.
  Andocken mit dem Knopf im Fenster; Schliessen des Fensters oder Strg+W darin schliesst den Tab (wie im Browser).
- Modell: `SheetTab.win` und `rect` (Lage in physischen Pixeln), gespeichert je Projekt mit den Tabs (`wins`, `rects`);
  ein gelöster Tab steht nicht in der Leiste und wird nie der aktive Tab des Hauptfensters. 10 Tests.
- Fenster `blatt-…` (`shell/SheetWindow.tsx`): eigene Blattansicht (`SheetPane` wie die Tabs), Zeiger und Bilder direkt
  an den Kern. Zustand, Befehle und Dialoge über die Brücke der gelösten Reiter (`IS_PANEL`, `addPeer`). Tastatur
  gemeinsam mit dem Hauptfenster (`shell/keys.ts`).
- Hauptfenster (`shell/sheetWindows.ts`): je Fenster ein Stellvertreter in `view.all`. Aufrufe gehen als `ui-sheet` ans
  Fenster, die Rückrufe des Fensters kommen als `sheetCb` zurück und laufen durch `wireSheet` wie die Tabs der Leiste.
  Aktiv (`view.sheet`) ist die Ansicht, in der zuletzt geklickt oder getippt wurde: Fokus allein genügt nicht, Windows
  gibt einem Fenster den Vordergrund nicht immer.
- Rust: Ende eines Fensters `blatt-…` meldet `sheet-closed` (nicht beim Beenden des Programms), Rechte für `blatt-*`.
- Geprüft in einer getrennten Instanz (Mehrzweckhalle Nord, Blatt 101): lösen; im Fenster ein Rechteck mit echten
  Mausereignissen (Werkzeug über die Brücke); «Alle Blätter» lädt neu (Stand 0 → 2); Strg+Z im Fenster (Stand 3 in
  beiden); Neustart öffnet das Fenster wieder; Andocken bringt den Tab zurück und schliesst das Fenster; Klick ins
  Fenster macht es aktiv (Strg+− verkleinert dort, nicht im Hauptfenster), Klick ins Hauptfenster zurück; Strg+W im
  Fenster schliesst nur dieses; Herausziehen eines Tabs öffnet das Fenster.
- Nach dem Zusammenführen mit E2: Der Vorschlag der KI trägt seine neuen Objekte als `Set`; Nachrichten ans Fenster
  gehen darum über `shell/sheetWire.ts` (`pack`/`unpack`), sonst käme im Fenster `{}` an.
- T2 in main (3358dff, 8.12.2026).

### Umordnen (8.12.2026, Zweig `tabs-t3`)

- Tab in der Leiste seitwärts ziehen (ab 4 px): ein Strich zeigt, wo er hinkommt; loslassen ordnet um
  (`moveTab`, «Alle Blätter» bleibt vorne). Weit über oder unter der Leiste losgelassen löst ihn wie bisher.
- Geprüft in einer getrennten Instanz mit echten Mausereignissen: vor einen Tab, ans Ende, Klick ordnet nicht um, vor
  «Alle Blätter» landet er dahinter, die Reihenfolge kommt nach dem Neustart wieder.

### Zweimal offen (8.12.2026, Zweig `tabs-t4`)

- Entscheid des Nutzers: Ein Blatt darf in mehreren Tabs offen sein (zwei Ausschnitte). Wie im Browser legen «In neuem
  Tab öffnen», «In neuem Fenster öffnen» und TABNEU immer einen neuen Tab an; Rechtsklick auf einen Tab «Duplizieren»
  setzt einen zweiten gleich daneben. Springt ein Tab auf ein Blatt, das schon offen ist, bleiben beide.
- Gespeichert wird je Tab (`SavedTabs.tabs`: Blatt, gelöst, Lage; aktiv als Stelle), nicht mehr je Blattnummer. Die
  frühere Form lädt weiter.
