---
status: archived
summary: Speed plan with measurements and results of P1-P5; continued in plans/tempo.md.
---

# Tempo-Plan: flüssig bei grossen Schemata, in EWF und kloxy

Stand 2026-12-07 (P1, P3 und aus P4 die Netze einmal je Stand, die Blatt-Fakten und die Befunde je Blatt-Stand umgesetzt und nachgemessen, Abschnitte 5.1–5.5; aus P2 der Arbeiter für Nachlauf und Listen, 5.6, und die Blattbilder neben dem Kern, 5.7; P5 schlanke Brücke, 5.8). Gehört zum [Engine-Plan](kloxy-engine-plan.md) (Abschnitt 3.7, Etappe T1) und nimmt die
Tempo-Etappen A3–A5 des [Architektur-Plans](architektur-plan.md) auf. Gilt für alle Sitzungen, die am Kern oder an
der Blattansicht arbeiten.

Leitsatz: **Tempo entsteht in den gemeinsamen Schichten (Modell, Index, Ableitungen, Darstellung), nie im Format.**
EWF und kloxy wirken nur beim Öffnen und Speichern. Was hier schnell wird, ist in beiden Formaten schnell, weil es
derselbe Code ist.

---

## 1. Messung (2026-12-05)

**Aufbau.** Release-Bau von `main` (09caa53), getrennte Instanz mit eigenem `APPDATA`, WebView2-Profil und
DevTools-Port. Echte Mauseingaben über das DevTools-Protokoll im Takt einer Maus (alle 8 ms, ohne auf das Programm
zu warten). Aufgezeichnet in der Seite: Bilder, Antworten des Kerns, Raster, Laden, lange Aufgaben. Alle Aufrufe an
den Kern liest das Netzwerkprotokoll mit (Tauri schickt jeden Befehl an `ipc.localhost`). Dazu Einzelmessung der
Kernbefehle und der vorhandene Prüfstand `--bench`.

Zwei Projekte: das Beispielprojekt Mehrzweckhalle Nord (7 Blätter) und eine Kopie des Referenzschemas (173 Blätter,
nur Zahlen erfasst). Rechner mit 14 Kernen, Bildschirm 3440 × 1440 mit 50 Hz, DPR 1. Während der Messung
übersetzten andere Sitzungen (CPU 63–90 %); die Werte sind eher zu hoch als zu tief. Je Szenario zwei Läufe am
grossen Schema, die Werte unten sind die Spanne.

| Messgrösse | Beispielprojekt | Referenzschema |
|---|---|---|
| Hover: Kern je Bewegung p95 | 0,4 ms | 0,5 ms |
| Hover: Zeiger bis Antwort p95 | 8,6 ms | 8,8 ms |
| Brücke Oberfläche ↔ Kern je Auftrag (Rundlauf minus Kern) | ~5 ms | ~4,5 ms |
| Ziehen: Kern je Bewegung p95 (ein Gerät / ganzes Blatt mit 134 Objekten) | 0,5 / 0,9 ms | 0,5 ms |
| Ziehen: Abstand Zeiger ↔ gezeigtes Gerät p95 | 12 px | 12 px |
| Loslassen bis neues Bild | 24–68 ms | 130–200 ms (einmal 440 ms) |
| davon Nachlauf im Kern vor der Antwort (`follow_after`) | < 20 ms | 100–180 ms |
| Verschieben per Befehl (`edit.nudge`, mit Nachlauf) | – | 146–148 ms |
| **Längste Sperre des Kern-Threads nach einer Änderung** | < 25 ms | **2 900–4 900 ms** |
| Sperre nach dem Öffnen (Navigator, Prüfung, E/A-Liste) | – | 4–5 s |
| Blatt holen p50 / p95 (Kern baut Zeichenliste) | – | 11 / 35 ms |
| Blatt rastern p95 | – | 6,5 ms |
| Scrollen durch alle Blätter | – | 50 Bilder/s, kein Aussetzer über 33 ms |
| Lange Aufgaben in der Oberfläche (über 50 ms) | 0 | 0 |

**Was der Nutzer sieht.** Nach jedem Loslassen holt die Oberfläche nach 150 ms Navigator, Befunde und E/A-Liste
(`refreshProject`). `nav_rows` rechnet dann 3,2–3,7 s auf dem Kern-Thread. Jede Mausbewegung in dieser Zeit wartet:
In jedem Lauf hängt genau dort eine Bewegung 2,9–4,9 s. Wer gleich das nächste Gerät packt, sieht 0,9–1,6 s nichts,
71–91 % der Bewegungen fallen weg, dann springt das Gerät an den Zeiger. Das ist «stockt, verspringt, bleibt hängen».

**Was nicht die Ursache ist.** Rastern, Scrollen, Fang und Zugvorschau sind schnell (Kern unter 1 ms je Bewegung,
Raster unter 7 ms). Die Vermutung aus dem Engine-Plan, nach dem Loslassen sei kurz ein falsch verstecktes Bild zu
sehen, trifft nicht zu: Das neue Blatt ist geladen, bevor das nächste Bild entsteht. Ohne vorherige Änderung gab es
keinen Sprung über 40 px.

## 2. Ursachen

| # | Ursache | Beleg | Wirkung |
|---|---|---|---|
| U1 | **Projektweite Auswertung ohne Index.** `page_of_sym` und `field_text` (`msproject/src/princlabel.rs`) durchsuchen für jedes Gerät alle Objekte aller Blätter und lesen dabei Art und Verweis aus Textzeilen; `cabinet_of` sucht für jedes Gerät die Schrankansicht über alle Blätter. `devnav::build` ruft das je Gerät auf | `nav_rows` 4–5 ms aus dem Zwischenspeicher, 3,2–3,7 s nach jeder Änderung | Hauptursache des Hängens |
| U2 | **Ein Thread für alles.** Eingabe, Lesebefehle, Nachlauf und KI teilen eine Warteschlange (`desktop/src-tauri/src/kern.rs`). Ein langsamer Lesebefehl hält jede Bewegung auf | Bewegung wartet 2,9–4,9 s bei 0 ms eigener Kernzeit | Jede künftige langsame Auswertung friert wieder die Maus ein |
| U3 | **Jede Änderung verwirft alles Abgeleitete.** Zwischenspeicher hängen am Projektstand `gen`; ein Gerät verschoben heisst Navigator, Befunde, E/A-Liste, Potentiale, Textberichte für 173 Blätter neu | Nachlauf 100–180 ms, `problems` 75 ms, `io_rows` 95 ms nach jeder Änderung | Loslassen zäh, wächst mit dem Projekt |
| U4 | **Nachlauf vor der Antwort** (behoben mit P3). `Workspace::input` rechnet `follow_after` nach der gemessenen Kernzeit und vor der Antwort | Loslassen 130–200 ms, `core_us` zeigt nur 6–22 ms | Gerät steht nach dem Loslassen kurz still; die Messung des Kerns verschweigt es |
| U5 | **Oberfläche holt alles, auch Unsichtbares.** `refreshProject` holt Navigator, Befunde und E/A-Liste nach jeder Änderung, ob die Reiter offen sind oder nicht | 3 Aufrufe je Änderung | löst U1 bei jedem Loslassen aus |
| U6 | **Brücke kostet mehr als der Kern.** Jede Bewegung ist ein JSON-Auftrag mit voller Antwort (Auswahl, Griffe, Marken) | 4,5–5 ms Brücke gegen 0,3 ms Kern | Vorschau läuft rund ein Bild hinter dem Zeiger (12 px) |

## 3. Zielbild für Tempo (gemeinsam für beide Formate)

```
 Oberfläche        Eingabe ──────────────►  Antwort in < 4 ms            Reiter holen nur, was sichtbar ist
                      │                         ▲                                 ▲
 ─────────────────────┼─────────────────────────┼─────────────────────────────────┼──────────────
 Kern                 ▼                         │                                 │
 heiss   Schreib-Thread: Operation anwenden, Index nachführen, Stand veröffentlichen (Arc)
                      │  neuer Stand (Blatt-Stände)
                      ▼
 warm    Ableitungs-Arbeiter (Pool) auf dem veröffentlichten Stand:
         Blatt-Fakten je Blatt (nur geänderte Blätter neu) → Projekt-Ergebnisse durch Zusammenführen
         (Netze, Querverweise, Navigator, Befunde, E/A-Liste, Beschriftungen). Ergebnis mit Stand; veraltete verwerfen
                      │
 kalt    Ablage: EWF-Adapter │ kloxy-Adapter: Öffnen parallel je Blatt, Speichern nur geänderte Blätter, im Hintergrund
```

Sechs Bausteine, jeder einmal:

| Baustein | Inhalt | Ersetzt | Ort |
|---|---|---|---|
| **Index** | Projektweit: Verweis/Gerät → Blatt und Darstellungen, Kennzeichen → Geräte, Kasten → Ort. Je Blatt: Raster (Zellen) für Fang und Treffer. Aus dem Modell gebaut, mit dem Blatt-Stand zwischengespeichert, mit Operationen (E2) nachgeführt | alle Schleifen «für jedes Gerät alle Blätter durchsuchen» | `kxmodel` (Typ), gebaut in einer Stelle |
| **Blatt-Fakten** | je Blatt einmal: Anschlüsse, Leitungsstücke, Potentialteile, Kanäle, Beschriftungen, AKS. Schlüssel `(Blatt, Blatt-Stand)` | projektweites Neurechnen nach `gen` | `kxderive` |
| **Zusammenführen** | Projekt-Ergebnisse aus Blatt-Fakten: Netze über Blattgrenzen, Navigator, Befunde, E/A-Liste. Ein Blatt geändert: dessen Fakten neu, Zusammenführen billig | `nav_rows`, `problems`, `io_rows`, Nachlauf je für sich | `kxderive` |
| **Arbeiter** | Ableitungen laufen auf einem veröffentlichten, unveränderlichen Stand in einem Pool, nie im Schreib-Thread. Ergebnis kommt als Ereignis mit Stand | Lesebefehle im Kern-Thread | `desktop/src-tauri` (Aufträge), Kern `Send + Sync` |
| **Schlanke Brücke** | Eingabe als Binärauftrag über einen Kanal, Antwort nur mit dem, was sich geändert hat | JSON mit voller Antwort je Bewegung | `mscore` Eingabe, `desktop` Blattansicht |
| **Gleiche Messung** | Budget-Test in Rust (Kern) und Messlauf mit echten Eingaben (Oberfläche), beide in beiden Formaten | Messung von Hand | `tools/`, `crates/*/tests/budget.rs` |

### Regeln, damit es schlank bleibt

1. **Kein Tempo im Format.** EWF- und kloxy-Adapter lesen und schreiben Blätter, sonst nichts. Kein Zwischenspeicher,
   kein Index, keine Ableitung je Format. Die Budgets gelten für beide Formate mit demselben Test.
2. **Ein Index, eine Ableitungsstelle.** Wer projektweit etwas braucht, fragt den Index oder die Blatt-Fakten. Eine
   Schleife über alle Blätter je Element ist ein Fehler (Sperrklinke wie bei den Rohzugriffen: Aufrufe von
   `page_list()` in Fachlogik zählen, die Zahl darf nur sinken).
3. **Der Schreib-Thread rechnet nur, was die Antwort braucht.** Alles andere geht an die Arbeiter. Eine neue Funktion,
   die mehr als 2 ms im Schreib-Thread braucht, braucht einen Grund im Commit.
4. **Kernzeit ehrlich messen.** `core_us` umfasst alles bis zur Antwort, auch den Nachlauf.
5. **Nichts in der Oberfläche nachbauen.** Fang, Verlegen und Regeln bleiben in Rust. Reicht die Brücke nach P5 nicht,
   wird derselbe Rust-Code für die Oberfläche nach WebAssembly übersetzt, nicht in TypeScript abgeschrieben.

## 4. Budgets

Gemessen am Referenzschema (173 Blätter) und an einem erzeugten Projekt mit 500 Blättern (für Tests; das
Referenzschema kommt nie ins Repository).

| Messgrösse | 2026-12-05 (173 Blätter) | nach P1 | nach P3 | Ziel | Etappe |
|---|---|---|---|---|---|
| Längste Sperre der Eingabe nach einer Änderung | 2 900–4 900 ms | 115–147 ms | 106–152 ms (Nachlauf nach der Antwort); nach P4a 39–69 ms, Block 101–119 ms | < 16 ms | P1, P2, P4 |
| Sperre der Eingabe nach dem Öffnen | 4–5 s | ~0,6 s | – | < 100 ms | P1, P2 |
| Loslassen bis neues Bild | 130–200 ms | 92–163 ms | 20–36 ms | < 30 ms | P3 |
| Nachlauf nach einer Änderung (im Arbeiter) | 100–180 ms | unverändert | ~110 ms, im Kern-Thread nach der Antwort | < 16 ms, < 50 ms bei 500 Blättern | P4 |
| `nav_rows` / `problems` / `io_rows` nach Änderung | 3 500 / 75 / 95 ms | 44–58 / 55–67 / 68–76 ms | unverändert; nach P4a 5–6 / 16–25 / 4–5 ms | je < 10 ms | P1, P4 |
| Zeiger bis Antwort p95 (Hover, Ziehen) | 8,8 ms | 6,7–8,9 ms | 5,7–7,0 ms; nach P5 4,5–5,1 ms (Block 6,7–7,5 ms) | < 4 ms | P5 |
| Kern je Bewegung p95 | 0,5 ms | 0,3–1,1 ms | 0,3–1,1 ms | < 2 ms halten | – |
| Blatt rastern p95, Scrollen | 6,5 ms, 50 B/s | nicht gemessen | nicht gemessen | halten | – |
| Öffnen bis bedienbar | 0,4 s + 4–5 s Sperre | 0,4 s + ~0,6 s | – | < 1 s | P1, P6 |
| Speichern | (messen) | – | – | im Hintergrund, Eingabe nie gesperrt | P6 |

## 5. Etappen

Jede Etappe: zuerst messen, dann ändern, dann nachmessen und hier eintragen. Reihenfolge nach Nutzen für den
Nutzer; P1 bringt den grössten Gewinn mit dem kleinsten Eingriff.

| # | Etappe | Inhalt | Fertig, wenn | Schätzung |
|---|---|---|---|---|
| **P0** | Messung ins Repository | Messlauf mit echten Eingaben (`tools/tempo/`, aus dem Scratchpad übernommen, Pfade als Argumente), Einzelmessung der Kernbefehle, Budget-Test `cargo test --release --test budget` mit erzeugtem 500-Blatt-Projekt aus dem Beispielprojekt | Ausgangswerte reproduzierbar; Budget-Test in `check.ps1` (zuerst nur melden, ab P2 hart) | 1 Tag |
| **P1** | Index statt Suche (umgesetzt 2026-12-06, 5.1) | Projekt-Index Verweis → Blatt, Gerätetexte und Kasten, aus den Blattmodellen (`Session::model`) einmal je Stand gebaut. `page_of_sym`, `field_text`, `cabinet_of` und ihre Verwandten fragen ihn. Sperrklinke für Schleifen über alle Blätter | `nav_rows` nach Änderung < 30 ms am Referenzschema; keine Sperre über 100 ms nach Loslassen | 0,5–1 Tag |
| **P2** | Eingabe wartet nie | a) `refreshProject` holt nur, was ein offener Reiter zeigt. b) Lesebefehle (Navigator, Befunde, Listen, Kodieren, Export, KI-Lesen) auf einem veröffentlichten Stand im Arbeiter-Pool (Architektur-Plan A5: `Arc` statt `Rc`); Ergebnis als Ereignis mit Stand | Eingabe-Sperre < 16 ms auch während Navigator, Prüfung und Export laufen | 3–4 Tage |
| **P3** | Loslassen sofort (umgesetzt 2026-12-06, 5.2) | Antwort auf «up» ohne Nachlauf; Nachlauf im Kern-Thread, sobald er frei ist (im Arbeiter erst mit P2), Ergebnis über das Ereignis `follow`. `core_us` misst bis zur Antwort | Loslassen bis neues Bild < 30 ms | 1 Tag |
| **P4** | Nur Geändertes rechnen (P4a Netze und Kanalbericht einmal je Stand umgesetzt 2026-12-07, 5.3; P4b Blatt-Fakten für Texte und Verweise, 5.4; P4c Befunde je Blatt-Stand, 5.5) | Blatt-Fakten je `(Blatt, Blatt-Stand)`, Projekt-Ergebnisse durch Zusammenführen (Architektur-Plan A4). Netze über Blattgrenzen aus Unterbrechungsstellen der Fakten. Prüfschalter: alter und neuer Weg rechnen beide und vergleichen, bis sie gleich sind | Nachlauf < 16 ms am Referenzschema, < 50 ms bei 500 Blättern; Vergleich ohne Abweichung am Korpus | 4–6 Tage |
| **P5** | Schlanke Brücke (umgesetzt 2026-12-07, 5.8) | Eingabe über einen Tauri-Kanal als Binärauftrag; Antwort nur mit geänderten Teilen (Auswahl, Griffe, Marken nur bei Änderung) | Zeiger bis Antwort p95 < 4 ms; Abstand Zeiger ↔ Gerät p95 < 6 px | 2 Tage |
| **P6** | Öffnen und Speichern | Blätter parallel lesen (je Blatt unabhängig), Modell und Index je Blatt beim ersten Zugriff; Speichern nur geänderter Blätter aus einem Stand im Hintergrund, atomar. Für EWF jetzt, für kloxy mit E5 derselbe Weg | Öffnen bis bedienbar < 1 s; Speichern sperrt die Eingabe nicht | 2–3 Tage |

Einordnung in den Engine-Plan: P0, P1 und P3 sind unabhängig von E1/E2 und können sofort laufen. P2 setzt `Send`
voraus (A5). P4 baut auf dem Modell (E1) und wird mit den Operationen (E2) einfacher, weil eine Operation sagt,
welche Blätter sich geändert haben. P6 für kloxy gehört zu E5. Mit E2 führen Operationen Index und Blatt-Fakten
nach, statt sie je Stand neu zu bauen; die Schnittstellen aus P1 und P4 bleiben dieselben.

### 5.1 Ergebnis P1 (2026-12-06)

**Gebaut.** `kxmodel::ProjectIndex`: Verweis → Gerät mit Blatt und Texten, Ort → Schrankansicht. Er wird aus den
Blattmodellen gebaut und kennt kein Format. `Session::index()` speichert ihn mit den Ständen der Blätter. Nach einer
Änderung ist er in 0,2–0,7 ms neu gebaut, nur das geänderte Blatt bekommt ein neues Modell. `page_of_sym`, die Texte
am Gerät (früher `field_text`) und `cabinet_of` fragen den Index.

Das Modell ist ergänzt:
- Geräte in gesperrten Gruppen (`Sheet::locked_devices`): 264 der 3 545 Symbole des Referenzschemas stehen in
  gesperrten Gruppen (Unterbrechungsstellen und Verweis-Kästen), das Modell kannte sie bisher nicht.
- Schrankansichten mit ihrem Ort (`Sheet::cabinet_views`).

Die Sperrklinken in `msformat/tests/raw_access.rs`:
- Rohzugriffe: 270 → 264.
- Neu: Aufrufe von `page_list()` in der Fachlogik, höchstens 60.

**Gleiche Antworten.** `msformat/tests/project_index.rs` vergleicht den Index mit der alten Suche am Beispielprojekt
und an `testdata/`. Am Referenzschema:
- Für alle 3 545 Verweise liefern beide dasselbe Blatt.
- Von 14 180 Texten weicht einer ab: Ein loser Kennzeichentext ohne Gruppe steht auf einem anderen Blatt als sein
  Gerät. Der Index nennt die Texte des Geräts selbst.

**Gemessen.** Gleicher Aufbau wie in Abschnitt 1, alte und neue App direkt nacheinander, CPU 26–57 %.

| Referenzschema (173 Blätter) | vorher | nach P1 |
|---|---|---|
| `devnav::build` im Kern (ohne Netze) | 2 600 ms | 5–6 ms |
| darin `cabinet_of` für alle Geräte (suchte die Schrankansicht über alle Blätter) | 975 ms | 2 ms |
| `nav_rows` nach einer Änderung, mit Brücke | 3 185–3 393 ms | 44–58 ms |
| Navigator, Befunde und E/A-Liste zusammen, wie die Oberfläche sie holt | 3 243 ms | 187 ms |
| Erneut ziehen kurz nach dem Loslassen: Zeiger bis Antwort, max | 3 642 ms | 119 ms |
| dabei zusammengefasste Bewegungen (das Gerät springt) | 87 % | 10 % |
| Linie mit Fang nach einer Änderung: Zeiger bis Antwort, max | 3 127 ms | 13 ms |
| Längster Auftrag nach dem Öffnen | 3,7 s | 0,6 s |

Beim Beispielprojekt gibt es keinen Rückschritt: Zeiger bis Antwort p95 7–9 ms, Loslassen 15–21 ms.

**Ziel knapp verfehlt.** `nav_rows` braucht 44–58 ms statt < 30 ms, die längste Sperre ist 115–147 ms statt
< 100 ms. Der Rest liegt nicht mehr in der Suche:
- Netze (18–43 ms) und Kanalbericht (9–26 ms) rechnen Navigator, Befunde, E/A-Liste und Nachlauf je für sich neu
  (U3, Etappe P4).
- Der Nachlauf läuft vor der Antwort auf «up» (U4, Etappe P3).

Nächster Schritt: P3, danach aus P4 zuerst die Netze einmal je Stand für alle Abfragen.

### 5.2 Ergebnis P3 (2026-12-06)

**Gebaut.** Die Oberfläche schickt Zeiger-Eingaben an `Workspace::input_answer`: Die Antwort, auch auf das Loslassen,
kommt ohne Nachlauf. Der Kern-Thread (`desktop/src-tauri/src/kern.rs`) holt den Nachlauf nach:
- sobald 15 ms kein Auftrag kam (die Oberfläche hat dann das neue Blatt schon geholt),
- spätestens 60 ms nach der Änderung, auch wenn weiter Mausbewegungen kommen.

Das Ergebnis meldet das Ereignis `follow`; die Oberfläche lädt die nachgeführten Blätter und die Listen neu. Das
Feld `follow_pages` der Antwort entfällt.

Steht der Nachlauf noch aus, läuft er vorher (`Workspace::settle_follow`):
- vor jedem Befehl (`exec_arg`), auch Rückgängig und Wiederholen,
- vor jeder Zeiger-Eingabe ausser Bewegungen.

So bleibt er im Rückgängig-Schritt seiner Änderung, und wer Objekte wählt, rechnet mit seinem Stand. Das ist nötig,
weil der Nachlauf auf Prinzip-Blättern Objekte löscht und neu setzt; gemerkte Objektnummern stimmen danach nicht mehr.
`Workspace::input` (Tests, Skripte) läuft den Nachlauf weiterhin gleich danach. `core_us` zählt alles bis zur Antwort.

Test: `mscore/tests/nachlauf_danach.rs` am Beispielprojekt (Kennzeichen nach Pfad, -101Q1 wird -101Q2). Ohne das
Nachholen vor dem Befehl scheitert er: Wiederholen brächte das alte Kennzeichen zurück.

**Gemessen.** Gleicher Aufbau wie in 5.1, P1 und P3 direkt nacheinander, P3 in zwei Läufen.

| Referenzschema (173 Blätter) | nach P1 | nach P3 |
|---|---|---|
| Antwort auf das Loslassen | 76–125 ms | 9–24 ms |
| Loslassen bis neues Bild fertig | 85–143 ms | 20–36 ms |
| Mausbewegung kurz nach dem Loslassen, längste Wartezeit | 85–116 ms | 106–152 ms |
| Nachlauf im Kern | in der Antwort | ~110 ms danach |

Beim Beispielprojekt gibt es keinen Rückschritt: Loslassen bis fertig 23–28 ms, Zeiger bis Antwort p95 6–7 ms.

**Was bleibt.** Das Gerät steht nach dem Loslassen sofort am neuen Ort. Nachgeführte Kennzeichen und Verweise kommen
etwa 0,2–0,4 s später. Der Nachlauf selbst ist nicht kürzer geworden. Er läuft jetzt nach der Antwort, und in dieser
Zeit wartet eine Mausbewegung einmal bis zu 150 ms. Dazu holen Navigator, Befunde und E/A-Liste 150 ms nach jeder
Änderung zusammen 150–300 ms Kernzeit. Beides rechnet die Netze je für sich neu.

Nächster Schritt: aus P4 die Netze einmal je Stand für Nachlauf, Navigator, Befunde und E/A-Liste, dazu P2a (nur
holen, was ein offener Reiter zeigt). Erst der Arbeiter (P2) nimmt den Nachlauf ganz vom Eingabeweg.

### 5.3 Ergebnis P4a: Netze einmal je Stand (2026-12-07)

**Gebaut.** Erster Schritt aus P4, ohne Blatt-Fakten:
- `Session::potentials` liefert `Arc<Potentials>` aus einem Zwischenspeicher. Der Stand umfasst je Blatt (Nummer,
  Blatt-Stand, Prinzipschema ja/nein) und den Stand der Projektdatei. Dieser zählt bei jedem `project_mut` weiter.
- Die Blattnetze (`PageGraph`) liegen je Blatt und Blatt-Stand im Zwischenspeicher. Nach einer Änderung baut nur das
  geänderte Blatt sein Netz neu; zusammengeführt wird danach über alle Blätter (wenige Millisekunden).
- `Session::channel_report` liefert den Kanalbericht (übliche Regel) einmal je Stand der Netze. Navigator, Nachlauf,
  Prüfung, Prinzip-Beschriftung und Verweise rufen ihn statt `potentials` + `channel_report_with` (acht Stellen).
- `is_principle_sheet` merkt sich das Ergebnis je Blatt-Stand und sucht den Blatttitel direkt statt über eine Kopie
  der Blattliste (vorher 8–14 ms für alle Blätter je Aufruf der Netze).
- E/A-Liste: Steuergeräte erst nach Kanal-Anschlüssen filtern, Kennzeichen nur für diese bilden.

Test: `msformat/tests/netze_je_stand.rs` am Beispielprojekt: ohne Änderung dieselben Potentiale und derselbe
Kanalbericht; eine neue Leitung baut nur ihr Blatt neu, das Ergebnis gleicht einer frischen Sitzung (Potentiale,
Verbindungsprüfung, Kanalbericht); Rückgängig gibt die alten Potentiale; Prinzipschema per Schalter ohne Netze.
Lässt der Zwischenspeicher den Blatt-Stand weg, scheitert der Test (geprüft).

**Gemessen im Kern** (Beispiel `netzprobe`, nur im Scratchpad: Gerät auf Blatt 210 um einen Rasterschritt schieben,
danach wie die Oberfläche fragen), Referenzschema:

| Referenzschema (173 Blätter) | nach P3 | nach P4a |
|---|---|---|
| Netze nach einer Änderung | 38–67 ms | 8–12 ms |
| Netze ohne Änderung, erneut gefragt | 38–67 ms | 0,1–0,2 ms |
| Navigator nach Änderung | 71–96 ms | 6–7 ms |
| Befunde nach Änderung | 96–140 ms | 24–38 ms |
| E/A-Liste nach Änderung | 130–166 ms | 5–7 ms |
| Schieben mit Nachlauf (`edit.nudge`) | 173–233 ms | 105–151 ms |

**Gemessen in der App** (gleicher Aufbau wie 5.1 und 5.2, P3 und P4a direkt nacheinander, je zwei Läufe):

| Referenzschema (173 Blätter) | nach P3 | nach P4a |
|---|---|---|
| `nav_rows` / `problems` / `io_rows` nach Änderung, mit Brücke | 30–41 / 35–42 / 38–46 ms | 5–6 / 16–25 / 4–5 ms |
| alle drei zusammen, wie die Oberfläche sie holt | 109 ms | 24 ms |
| Mausbewegung kurz nach dem Loslassen, längste Wartezeit (ein Gerät) | 101–113 ms | 39–69 ms |
| dasselbe beim Ziehen eines Blocks | 152 ms | 101–119 ms |
| Loslassen bis neues Bild fertig | 17–32 ms | 23–36 ms (unverändert, streut) |

Beim Beispielprojekt kein Rückschritt: längste Wartezeit einer Bewegung 10–12 ms, Loslassen bis fertig 13–22 ms.

Nebenbei gefunden: Der Projekt-Index aus P1 kannte Schrankansichten in Gruppen nicht (Test
`cabinet_mark_follows_the_cabinet_list`, lief ohne `vendor/` nicht); behoben im Modell.

**Was bleibt.** Im Nachlauf (~95–105 ms) rechnen jetzt andere Teile:
- Kanal- und Beschriftungsbericht ~55 ms (der Kanalbericht liest alle Textobjekte aller Blätter),
- Querverweise und Kontaktspiegel 20–28 ms,
- Kennzeichen nach Pfad ~10 ms,
- die Netze selbst 8–12 ms.

Die Befunde brauchen noch 24–38 ms für die Prüfung je Blatt. Das ist der nächste Teil von P4: Blatt-Fakten
(Textfelder, Verweise, Befunde je Blatt und Blatt-Stand), dann rechnet eine Änderung nur ihr Blatt.

### 5.4 Ergebnis P4b: Blatt-Fakten für Texte und Verweise (2026-12-07)

**Gebaut** (`msformat/src/session/facts.rs`): Was die Berichte von einem Blatt lesen, liegt einmal je Blatt-Stand im
Zwischenspeicher:
- je Verweis das erste Symbol mit Einfügepunkt und alle Texte mit Verweis (`sTx1`, `sBez` …),
- je Gruppe (offen und auch gesperrt) Verweis, Gegenstück und die Texte für Verweislage (`sLge`) und Kontaktspiegel
  (`sQue`).

`Session::sym_texts` setzt daraus die Projektsicht zusammen, einmal je Stand aller Blätter. Nach einer Änderung liest
nur das geänderte Blatt neu. Es gelten dieselben Regeln wie bei den früheren Suchen, damit die Berichte gleich bleiben.
Diese Teile lesen die Fakten statt aller Objekte aller Blätter:
- Kanalbericht,
- Beschriftungsbericht (`msproject::labels`),
- Querverweise (`refresh_cross_refs`),
- Kontaktspiegel (`refresh_contact_mirror`; die Kartentexte einer SPS-Station bildet er nur noch für belegte Plätze).

Test: `msformat/tests/blatt_fakten.rs` am Beispielprojekt. Ohne Änderung bleiben die Fakten dieselben. Ein geänderter
Text liest nur sein Blatt neu, und das Ergebnis gleicht einer frischen Sitzung. Rückgängig gibt den alten Stand
zurück. Eine verfälschte Verweislage sehen die Querverweise beim nächsten Lauf. Lässt der Zwischenspeicher den
Blatt-Stand weg, scheitern beide Tests (geprüft).

**Gemessen im Kern** (`netzprobe` wie in 5.3, `main` und P4b abwechselnd, je acht Läufe zu vier Schritten). Der
Rechner war durch andere Sitzungen belastet; die Werte streuen, das Verhältnis ist stabil:

| Referenzschema (173 Blätter) | nach P4a | nach P4b |
|---|---|---|
| Schieben mit Nachlauf (`edit.nudge`), Median | ~120 ms | ~78 ms |
| dasselbe, schnellster Schritt | 91 ms | 56 ms |

Beim Beispielprojekt gibt es keinen Rückschritt (7–24 ms in beiden Fassungen). In der App ist P4b noch nicht
nachgemessen. Die App ruft denselben Kern auf; erwartet wird beim Loslassen dieselbe Ersparnis von gut 40 ms im
Nachlauf.

**Was bleibt** (Nachlauf, Schätzung bei ruhigem Rechner ~55 ms):
- Kanalbericht ohne die Suche ~14 ms,
- Beschriftungen je Blatt und Feld ~20 ms,
- Kennzeichen nach Pfad ~12 ms,
- die Netze 8–12 ms.

Die Befunde (Verbindungsprüfung je Blatt, 24–38 ms) sind noch nicht auf Fakten umgestellt. Nächste Schritte:
- die Befunde je Blatt-Stand,
- P2 (Nachlauf im Arbeiter), damit auch der Rest die Eingabe nicht mehr sperrt.

### 5.5 Ergebnis P4c: Befunde je Blatt-Stand (2026-12-07)

**Vorher gemessen** (Befunde nach einer Änderung, Referenzschema, unter Last 32–40 ms):

| Teil | Zeit |
|---|---|
| Verbindungsprüfung je Blatt | 22–31 ms |
| Abgleich mit dem Anlagenmodell | 9–13 ms |
| Unterbrechungsstellen ohne Gegenstück | 6–10 ms |

**Gebaut:**
- **Verbindungsprüfung je Blatt** (`page_check` in `msformat/src/session/nets.rs`): einmal je Blattnetz, also je Blatt-Stand.
  - Was nur vom Blatt abhängt, liegt fertig im Zwischenspeicher: offene Enden, Abzweige ohne Punkt, Punkte,
    übereinanderliegende Leitungen.
  - Kurzschluss und offene Anschlüsse liegen als Kandidaten bereit. Die Geräteart (Projektdatei) filtert sie erst beim
    Zusammensetzen, die Kennzeichen entstehen einmal je Gerät und Blatt.
- **Abgleich:** Die Blattgruppen entstehen einmal statt einmal je Aggregat. Die Spaltentitel sind Teil der Blatt-Fakten
  (`PageFacts::functions`); `Session::page_functions` liest sie dort.
- **Unterbrechungsstellen:** Ein fehlendes Gegenstück liess `Project::sym` über alle Symbole suchen, einmal je
  verwaister Stelle. Jetzt gibt es dafür einmal die Menge aller Nummern. `locate_sym` findet das Symbol und seine Gruppe
  über die Blatt-Fakten (`GroupFacts::span`) statt über das ganze Blatt und die Beschriftung des Ziels.

**Gleich geblieben:** Alle Befunde vor und nach dem Umbau sind Byte für Byte gleich:
- Referenzschema: 554 Befunde, darunter 78 Unterbrechungsstellen ohne Gegenstück,
- Beispielprojekt: 27 Befunde, darunter 12 aus dem Abgleich.

Test: `msformat/tests/befunde_je_stand.rs` am Beispielprojekt. Eine gelöschte Leitung ändert die Befunde wie in einer
frischen Sitzung; Rückgängig gibt die alten Befunde. Lässt der Zwischenspeicher das Blattnetz weg, scheitert der Test
(geprüft).

**Gemessen im Kern** (`netzprobe`, `main` und P4c abwechselnd, je vier Läufe zu vier Schritten):

| Referenzschema (173 Blätter) | nach P4b | nach P4c |
|---|---|---|
| Befunde nach einer Änderung | 21–42 ms | 8–13 ms |
| davon Verbindungsprüfung je Blatt | 22–31 ms (unter Last) | 4–5 ms |
| davon Abgleich | 9–13 ms (unter Last) | 3–4 ms |
| davon Unterbrechungsstellen | 6–10 ms (unter Last) | 3–4 ms |

Beim Beispielprojekt sinken die Befunde von 1,1–1,6 auf 0,2–0,4 ms, Schieben bleibt bei 3–6 ms. Navigator, Befunde und
E/A-Liste nach einer Änderung brauchen am Referenzschema jetzt zusammen rund 20 ms (nach P4a 24 ms in der App, davon
Befunde 16–25 ms).

**Was bleibt:** Der Nachlauf selbst (geschätzt ~55 ms bei ruhigem Rechner, siehe 5.4) und P2, damit er die Eingabe
nicht mehr sperrt.

### 5.6 Ergebnis P2: Arbeiter für Nachlauf und Listen (2026-12-07)

**Gemessen vorher:** Drei Viertel des Nachlaufs sind Lesen: Netze, Kanalbericht und Beschriftungsbericht. Der Rest
schreibt: Kennzeichenregel (~10 %), Querverweise und Kontaktspiegel (~10–20 %), Textkorrekturen. Navigator, Befunde und
E/A-Liste rechnete der Kern-Thread nach jeder Änderung selbst (zusammen ~20 ms).

**Gebaut:**
- **Lese-Kopie** (`Session::read_view`, msformat):
  - Sie teilt die Blätter (`Arc<Doc>`), die Projektdatei (`Project::main` ist jetzt `Arc<RawFile>`, geändert wird über
    `main_mut`) und die Zwischenspeicher (Modelle, Index, Netze, Blatt-Fakten) mit dem Original. Sie kostet keine
    0,1 ms; auch der Rückgängig-Schnappschuss kopiert die Projektdatei nicht mehr (vorher ~3 ms je Änderung).
  - Damit sich geteilte Zwischenspeicher nie verwechseln, ist der Stand der Projektdatei wie der Blatt-Stand über alle
    Sitzungen eindeutig.
  - Die Session ist `Send + Sync`; die Symbolsuche der Anwendung muss dafür `Send + Sync` sein.
  - Die Zwischenspeicher sperren nur zum Nachsehen und Ablegen, gerechnet wird ausserhalb der Sperre. Sonst wartete
    der Kern-Thread auf den Arbeiter.
- **Nachlauf vorausrechnen** (`Workspace::follow_ahead_job`, `AheadJob::run`, mscore):
  - Auf der Lese-Kopie rechnet der Arbeiter die Eingaben des Nachlaufs (Vorlagen, Katalog, Artikel), Netze,
    Kanalbericht und Beschriftungsbericht.
  - Der Nachlauf nimmt das Ergebnis nur, wenn die Sitzung dieselben Potentiale hat (also dieselben Blätter und dieselbe
    Projektdatei) und dieselben Prinzip-Beschriftungen. Sonst rechnet er selbst wie bisher.
- **Listen** (`Workspace::lists_job`, `ListsJob::run`): Ist der Nachlauf durch, rechnet der Arbeiter Navigator, Befunde
  und E/A-Liste. Kern-Thread und Arbeiter rufen dieselben Funktionen (`nav_of`, `problems_of`, `io_of`). Übernommen
  wird nur zum selben Stand, Anlagenmodell und denselben Steuergeräte-Mustern.
- **Arbeiter-Thread** (`desktop/src-tauri/src/kern.rs`):
  - Er rechnet je Auftrag nur den neuesten und schickt das Ergebnis als Auftrag an den Kern-Thread zurück.
  - Der Kern-Thread bleibt in der Zeit frei für Eingaben. Der Nachlauf läuft, sobald die Berichte da sind, oder nach
    400 ms selbst.
- Nebenbei: `Potentials::objects_on` liefert die Objekte sortiert. Die Reihenfolge hing an einer HashMap und war je
  Sitzung anders.

Tests:
- `msformat/tests/lese_kopie.rs`: Die Session geht an einen anderen Thread. Was die Kopie rechnet, findet das
  Original (dieselben `Arc`); nach einer Änderung im Original gilt es nicht mehr. Änderungen an der Kopie erreichen das
  Original nicht.
- `mscore/tests/vorausrechnen.rs` am Beispielprojekt:
  - Mit Arbeiter schreibt der Nachlauf dieselben Texte wie ohne, und er hat dessen Berichte genommen.
  - Die Listen des Arbeiters sind dieselben wie im Kern-Thread gerechnet und ersetzen die des alten Stands.
  - Ergebnisse zu einem älteren Stand werden nicht genommen.

**Gemessen im Kern** (Probe wie der Kern-Thread, Referenzschema, je Änderung):

| Im Kern-Thread | vorher | nach P2 |
|---|---|---|
| Nachlauf | 55–100 ms | 6–7 ms |
| Navigator, Befunde, E/A-Liste | ~20 ms | 0,1 ms |
| Aufträge an den Arbeiter anlegen | – | < 0,1 ms |
| im Arbeiter (Berichte) | – | 25–33 ms |

**Gemessen in der App** (Referenzschema, `main` und P2 abwechselnd, je zwei Starts mit zwei Läufen, ruhiger Rechner;
längste Wartezeit einer Mausbewegung bis zur Antwort):

| Referenzschema (173 Blätter) | nach P4c | nach P2 |
|---|---|---|
| ein Gerät ziehen, Bewegung danach | 16–29 ms | 11–20 ms |
| gleich nochmals ziehen | 30–38 ms | 10–12 ms |
| Block ziehen | 45–92 ms | 38–51 ms |
| Navigator, Befunde, E/A-Liste holen (mit Brücke) | 14–19 ms | 5–6 ms |
| Loslassen bis neues Bild fertig | 22–35 ms | 22–35 ms (unverändert) |

**Was bleibt:**
- Ändert der Nachlauf Blätter, holt die Oberfläche diese neu: ~20–35 ms je Blatt, die Spitze beim Blockziehen. Die
  Annahme, das sei die Rechenzeit des Bilds im Kern, war falsch (siehe 5.7): gerechnet sind es 1–4 ms, der Rest ist
  Brücke und Dekodieren in der Oberfläche.
- Der schreibende Teil des Nachlaufs (6–7 ms).
- Nächste Schritte: die Bilder geänderter Blätter im Arbeiter, die schlanke Brücke (P5).

### 5.7 Ergebnis P2: Blattbilder neben dem Kern (2026-12-07)

**Gebaut:**
- Der Befehl `page` holt im Kern-Thread nur eine Lese-Kopie (`Workspace::page_job`). Zeichenliste, SPS-Hinweise und
  Kodierung rechnet `PageJob::run` daneben (Tauri `spawn_blocking`). Die neue Zeichenliste geht ohne Warten zurück in
  den Zwischenspeicher des Kerns (`Workspace::take_page`, `CoreHandle::post`).
- Kern und Oberfläche rufen dieselbe Funktion: `page_items` und `page_bytes` laufen über `PageJob`.
- Die Zeichenliste gilt zu `page_gen` und zum Blatt-Stand (`Doc::gen`). So nimmt ein anderes geöffnetes Projekt mit
  denselben Blattnummern nie ein verspätetes Bild des vorigen.
- Die Symbolsuche der Anwendung (`SymbolLookupFn`) ist jetzt `Arc`. Die Lese-Kopie teilt sie, damit Listenblätter
  auch daneben mit Gehäusen und Geräten gezeichnet werden.

Tests (`mscore/src/draw/pagejob_tests.rs`, Beispielprojekt):
- Ein Bild aus einem anderen Thread ist byte-gleich wie im Kern, und seine Zeichenliste landet im Zwischenspeicher.
- Ein Bild zu einem älteren Stand bleibt draussen, ebenso eines aus einem anderen Arbeitsbereich. Die Gegenprobe ohne
  Blatt-Stand schlägt fehl.

**Gemessen** (Referenzschema, alle 173 Blätter, Bild frisch im Kern):

| Bild eines Blatts | Zeit | Grösse |
|---|---|---|
| Median | 4 ms | 207 kB |
| 90 % der Blätter | ≤ 7 ms | |
| Blatt 731 (Liste) | 30–50 ms | 1,8 MB |
| Blatt 1 (Deckblatt mit Bildern) | 530–760 ms | 7,8 MB |

- Vorher hielt ein Blatt wie das Deckblatt den Kern bis 0,8 s an: keine Bewegung, kein Fang, kein Befehl in der Zeit.
  Jetzt läuft es daneben.
- Beim Ziehen und Blockziehen (Blätter 205 und 210) ist kein Unterschied messbar, die Streuung unter Last ist grösser.
  Das Laden eines Blatts in der Oberfläche teilt sich auf in:

  | Laden eines Blatts | Zeit |
  |---|---|
  | Bild rechnen | 1–4 ms |
  | Holen (Brücke, Warten) | 11–38 ms |
  | Dekodieren, Sperren, Anschlusspunkte (im Browser-Thread) | 9–16 ms |

  Die Spitze beim Blockziehen (50–100 ms Wartezeit einer Bewegung, davon im Kern 2–5 ms) entsteht also in Brücke und
  Oberfläche.

**Was bleibt:**
- Brücke: Ein Blatt geht als ein Puffer von 0,2–1,8 MB durch die IPC. Danach folgen zwei weitere Aufrufe
  (`lockedFrames`, `pinOverlay`). Das ist der nächste Schritt, P5.
- Das Dekodieren läuft im Browser-Thread und hält Antworten auf Bewegungen auf. Es könnte in einen Web Worker, oder
  geänderte Blätter kommen nur noch als Unterschied.

### 5.8 Ergebnis P5: schlanke Brücke (2026-12-07)

**Gemessen vorher** (Probe in der App, je 300 Aufrufe hintereinander, Referenzschema):

| Hin und zurück | eigenes Protokoll (`invoke`) | `postMessage` |
|---|---|---|
| Befehl ohne Kern | 2,7–3,4 ms | 0,5 ms |
| leerer Auftrag an den Kern | 3,5–4,2 ms | 0,8 ms |
| Bewegung (Kern 0,2–0,3 ms, 700 Zeichen) | 4,2–5,0 ms | 1,5 ms |
| Blattbild 200 kB | 12 ms | 43 ms |

- Die Grundkosten lagen im Transport, nicht in der Grösse der Antwort. Tauri schickt `invoke` unter WebView2 als
  `fetch` an ein eigenes Protokoll. Den Weg über `postMessage` nimmt Tauri sonst nur, wenn das Protokoll fehlt.
- Für grosse Antworten ist `postMessage` langsamer (Antwort per `eval`).
- Beim Ziehen eines ganzen Blatts (306 Objekte) trug jede Bewegung 8,6 kB unveränderte Daten mit: Anhaltspunkte
  5,5 kB, Auswahl 1,2 kB, versteckte Objekte 1,2 kB.

**Gebaut:**
- **Schnelle Spur:**
  - Das Hauptfenster entsteht im Code (`startup::main_window`, in `tauri.conf.json` `create: false`), mit einem
    Startskript. Es stellt `window.__kxPost` bereit: dieselbe Nachricht, die Tauri im Fall ohne Protokoll über
    `window.ipc.postMessage` schickt, mit dem Schlüssel der Sitzung (`app.invoke_key()`) im Abschluss der Funktion.
  - `ipc.ts` schickt kleine, häufige Aufträge darüber (`quick`): Eingabe, Sperrrahmen, Anschlusspunkte, Ergebnis des
    Nachlaufs. Grosse Antworten (Blattbilder, Listen) bleiben bei `invoke`.
  - Fehlt die Spur (gelöste Fenster) oder antwortet sie beim ersten Mal nicht innert einer Sekunde, geht alles über
    `invoke`.
- **Nur Geändertes:**
  - Die Antwort auf eine Eingabe kommt als `wire::InputWire` mit Nummer. Auswahl, Anhaltspunkte, Griffe und beim
    Ziehen die versteckten Objekte kommen leer, wenn sie gleich sind wie in der letzten Antwort.
  - `core.input` setzt sie aus genau der Antwort ein, deren Nummer mitging. Die Oberfläche sieht weiter die ganze
    Antwort.
  - Hat die Oberfläche eine andere Nummer als der Kern (Fehler, zweites Fenster), kommt alles ganz.
  - Beim Blockziehen sind es ~1,5 statt 8,6 kB je Bewegung.

Tests:
- `mscore/tests/eingabe_bruecke.rs` am Beispielprojekt: Hover, Packen, Ziehen und Loslassen eines ganzen Blatts.
  - Über die Brücke und eingesetzt ist jede Antwort gleich wie die volle. Über die Brücke geht weniger als die Hälfte.
  - Bei falscher Nummer wird nichts weggelassen.
  - Die Gegenprobe (auch geänderte Felder weglassen) schlägt fehl.
- `startup.rs`: Das Startskript trägt den Schlüssel als JSON-Text.

**Gemessen in der App** (Referenzschema, `main` und P5 abwechselnd, je zwei Starts mit zwei Läufen; Wartezeit vom
Zeigerereignis bis zur Antwort):

| p50 / p95 / max | main (ruhig) | P5 (ruhig) | main (unter Last) | P5 (unter Last) |
|---|---|---|---|---|
| Hover | 5,2–5,4 / 7,5–8,1 / 12–15 ms | 2,7–2,8 / 4,5–4,6 / 6–11 ms | 6,8–7,3 / 10–13 / 16–21 ms | 3,9–4,2 / 6,2–7,3 / 9–10 ms |
| Gerät ziehen | 5,6–5,9 / 8,9 / 22–24 ms | 2,6–2,7 / 4,5–5,1 / 12–14 ms | 7,6–8,2 / 16–18 / 33–91 ms | 3,4–4,2 / 5,7–6,9 / 21–33 ms |
| Block ziehen | 6,6–7,8 / 13–14 / 55–64 ms | 4,0–4,1 / 6,7–7,5 / 31–41 ms | 11–14 / 21–22 / 93–95 ms | 7,4–7,5 / 11–13 / 76–115 ms |

- Die Wartezeiten halbieren sich ungefähr. Das Ziel p95 < 4 ms ist knapp nicht erreicht: Am Hin- und Rückweg
  bleiben ~1,5 ms, dazu kommt das Warten auf den Takt der Oberfläche.
- Der Abstand Zeiger ↔ Gerät (p95 9–12 px) bleibt gleich. Er hängt am Bildtakt (20 ms in der Messinstanz), nicht an
  der Brücke.
- Die Spitzen beim Blockziehen bleiben das Neuladen der geänderten Blätter nach dem Loslassen (5.7).

**Was bleibt:**
- Spitzen nach dem Loslassen: Ein geändertes Blatt kommt ganz neu (0,2–1,8 MB, das Deckblatt 7,8 MB mit 90–230 ms
  Übertragung). Nächster Schritt wäre, nur die geänderten Einträge zu schicken.
- Das Dekodieren eines Blatts im Browser-Thread.

## 6. Was wir bewusst nicht tun

| Idee | Warum nicht |
|---|---|
| Zugvorschau in TypeScript nachbauen (F1 im Engine-Plan) | Der Kern braucht unter 1 ms je Bewegung; die Verzögerung ist die Brücke (P5) und das Warten hinter langsamen Befehlen (P1, P2). Ein zweiter Fang in TypeScript wäre doppelter Code |
| Neue Zeichenebene (WebGL) | Rastern p95 6,5 ms, Scrollen ohne Aussetzer |
| Zwischenspeicher oder Index je Format | widerspricht Regel 1; EWF und kloxy liefern dasselbe Modell |
| Datenbank als Zwischenspeicher | Blatt-Fakten im Speicher reichen; Öffnen ist mit 0,4 s nicht das Problem |
| Alles asynchron machen | nur Lesen und Ableiten gehen an Arbeiter; Schreiben bleibt in einem Thread, eine Reihenfolge, einfach zu prüfen |

## 7. Offene Entscheide

1. ~~**P1 sofort**~~: entschieden 2026-12-06, umgesetzt (5.1).
2. **Budget-Test hart in `check.ps1`** ab P2 (ein langsamerer Commit kommt nicht nach `main`)? Empfehlung: ja.
3. **A5 (`Arc`, Arbeiter) vorziehen** vor E2, weil P2 davon abhängt? Empfehlung: ja, nach P1 und P3 (beide
   umgesetzt) und den Netzen aus P4.
