---
status: archived
summary: Architecture plan A0-A7 (core split, command registry, sheet index, workers); superseded by plans/engine.md and plans/tempo.md.
---

# Architektur-Plan: schnell, modular, wartbar

Stand 2026-12-02. Gilt für alle, die am Code arbeiten (auch parallele Claude-Sitzungen). Ergänzt
[`kloxy-rs/ARCHITEKTUR.md`](../kloxy-rs/ARCHITEKTUR.md) (Schichten heute) und
[`tauri-umbau-plan.md`](tauri-umbau-plan.md) (Entscheide E1–E10). Was dort entschieden ist, bleibt; dieser Plan sagt,
wie der Kern weiterwachsen kann, ohne langsamer und unübersichtlicher zu werden.

Leitsatz: **Ein Besitzer pro Zustand, eine Quelle pro Wahrheit, abgeleitete Daten nur für das, was sich geändert hat.**

---

## 1. Befund

### Was gut ist und bleibt

| Teil | Warum gut |
|---|---|
| Schichten mit Abhängigkeit nur nach unten, `mscore` ohne Oberfläche | testbar ohne Fenster, KI und Oberfläche rufen dasselbe |
| Ein Kern-Thread besitzt das Dokument, Panik-Schutz je Auftrag (`kern.rs`, `run_guarded`) | keine Sperren, keine Wettläufe, Absturz kostet nur einen Auftrag |
| Blätter als `Arc<Doc>` mit Copy-on-Write, Rückgängig kopiert nur Zeiger (3 ms statt 83 ms) | richtige Grundlage für alles Weitere |
| Verlustfreie Rohschicht (`msformat::raw`), Korpus-Tests | Kompatibilität mit EWF ist abgesichert |
| Binäre Zeichenliste je Blatt (`draw/wire.rs`), Bild-Zwischenspeicher mit Pixelbudget (`pageCache.ts`) | Blatt kommt ohne JSON ins Canvas |
| 930 Tests, Clippy 0 | Umbau in kleinen Schritten ist möglich |

### Was bremst (gemessen am Code, Stand heute)

| # | Befund | Zahl | Wirkung |
|---|---|---|---|
| B1 | **Keine Versionsverwaltung.** Sicherungen als Ordnerkopien in `archiv/`, parallele Sitzungen ohne Zusammenführen | kein `git` | jeder Umbau ist riskant, kein Rückweg je Schritt, kein Vergleich |
| B2 | **`Workspace` ist ein Gottobjekt.** Dokument, Sidecar, Rückgängig, 9 Zwischenspeicher, Werkzeug, Auswahl, Zwischenablage, Navigation, Meldung, KI-Laufzeit in einer Struktur | ~40 Felder, 59 `impl Workspace` in 52 Dateien, 191 Funktionen `w: &mut Workspace`, 595 direkte Zugriffe auf `session` | jede Funktion darf alles; Abhängigkeiten unsichtbar; Zwischenspeicher müssen von Hand ungültig gemacht werden |
| B3 | **Befehle als langer `match` auf Zeichenketten** mit zwei Hand-Listen (`IMPLEMENTED`, `BLOCKED`, `auto.accept` steht doppelt), Register nochmals in `registry.ts` | 152 Befehle, 3 Listen von Hand | Befehl hinzufügen = 4 Stellen ändern; Sperrregel für KI-Vorschlag kann vergessen gehen |
| B4 | **Argumente als Text** `schlüssel=wert;…`, an jeder Stelle selbst zerlegt | ~40 Zerlegestellen, 63× `serde_json::Value` | Tippfehler erst zur Laufzeit; KI-Werkzeuge und Formulare beschreiben dieselben Argumente nochmals |
| B5 | **Das Datenmodell ist das Dateiformat.** `Obj` ist ein Satz Textzeilen, Koordinaten werden bei jedem Lesen aus Text geparst | 304 Aufrufe `parse_nums`/`nums()` in 100 Dateien | Fang, Treffer, Netze, Nachlauf parsen dieselben Zahlen immer wieder |
| B6 | **Abgeleitete Daten werden fürs ganze Projekt neu gerechnet.** Nachlauf nach jeder Änderung: Potentiale, Kanalbericht, Beschriftungen, SPS (`follow_drawing` → `touch_all`) | Gerät verschieben am Referenzschema ~160 ms (Ziel < 16 ms) | Ziehen und Setzen fühlen sich zäh an, wird mit jeder Funktion schlimmer |
| B7 | **Alle Arbeit im einen Kern-Thread**, auch reine Lesearbeit (Blatt kodieren, PDF, Prüfen, KI-Lesewerkzeuge). Zustand ist nicht `Send` (`Rc`, `RefCell`) | KI wird alle 40 ms abgefragt | ein langer Export blockiert die Maus; KI-Abfrage statt Ereignis |
| B8 | **Schnittstelle Kern ↔ Oberfläche von Hand** | 219 `#[tauri::command]`, 13 Dateien `ipc_*.ts` mit abgeschriebenen Typen | Rust-Feld umbenannt, TypeScript merkt es nicht |
| B9 | **Grenzen der Crates verwischt.** `msformat` enthält Format, Fachlogik (Netze, Querverweise), Darstellung und Export samt Windows-PDF; Anlage/SPS liegen in `msproject`, `msplc` **und** `mscore/plant` (`plcdraw.rs` 1795 Zeilen) | `mscore` 49 000 Zeilen in einem Crate | lange Übersetzungszeit bei jeder Änderung; unklar, wo Neues hingehört |
| B10 | **Dateien lesen im heissen Pfad**, z.B. `label_templates()` lädt das Firmenprofil bei jedem Nachlauf | | Festplattenzugriff pro Änderung |
| B11 | **Keine Leistungsgrenzen in den Tests.** Messungen gibt es (Prüfstand, `bench.rs`), aber nichts schlägt Alarm, wenn es langsamer wird | | Rückschritte fallen erst beim Arbeiten auf |

---

## 2. Zielbild

```
 L4  desktop/            React, Feature-Ordner, Typen GENERIERT aus Rust
        │  ein Befehlsweg  run(id, args)  +  Ereignisse  doc_changed / ai / job_done
 L3  msdesk              dünne Hülle: Befehlsweg, Blatt-Bytes, Eingabe, Dateidialoge
        │
 L2c mscore::app         Befehlsregister, Werkzeug-Automaten, Transaktion, Nachlauf-Planer, Auftrags-Pool
 L2b mscore::derive      Ableitungen: Blatt-Index, Blatt-Fakten, Netze, Querverweise, Berichte (inkrementell, nach Stand)
 L2a msproject, msplc    Fachregeln als reine Funktionen: Eingabe → Plan/Befund, keine Zustände
        │
 L1  msformat (nur verlustfreies Lesen/Schreiben + Session-Operationen)
     msrender (Zeichenliste, PDF, SVG, DXF)     msai     mscatalog
```

### 2.1 Der Kern in fünf Teilen statt einem `Workspace`

```rust
pub struct Core {
    pub doc: Document,        // EINZIGE veränderbare Wahrheit: Session + Sidecar + Rückgängig + Stand (gen je Blatt)
    pub derived: Derived,     // alles Abgeleitete, nur lesbar von aussen, ungültig über Stand, nie von Hand
    pub ui: Interaction,      // Werkzeug, Auswahl, Zwischenablage, Navigation, sichtbares Blatt, Meldung
    pub env: Services,        // Symbolbuch, Einstellungen, Firmenprofil, Katalog (geladen mit Dateistand, nicht pro Aufruf)
    pub ai: AiRuntime,
}
```

Regeln:

1. **Ändern nur über eine Transaktion.** `core.doc.edit("Verschieben", |tx| …)` legt den Rückgängig-Schritt an, merkt
   sich, welche Blätter und welche Sidecar-Teile berührt wurden, und erhöht deren Stand. Die Liste „geänderte Blätter“
   für die Oberfläche entsteht daraus von selbst (heute: `out.changed.push` von Hand).
2. **Zwischenspeicher gehören `Derived` und hängen am Stand.** Schlüssel ist immer `(Blatt, Stand)` oder der
   Projekt-Stand. Kein `RefCell` verstreut in `Workspace`, kein `touch_all()`.
3. **Fachfunktionen bekommen nur, was sie brauchen**: `fn nudge(doc: &mut Tx, sel: &Selection, d: Vec2)`, nicht
   `&mut Workspace`. Was nur liest, bekommt `&DocView` (unveränderliche Sicht). So wird sichtbar, wer was anfasst.
4. **Dateien liest `Services`**, mit Dateistand (Zeit + Grösse) als Schlüssel, wie heute schon der `MediaCache`.

### 2.2 Befehle: eine Tabelle, typisierte Argumente, eine Quelle

```rust
pub struct CommandSpec {
    pub id: &'static str,                  // "mod.rotate"
    pub needs_doc: bool,
    pub edits: bool,                       // true: gesperrt, solange ein KI-Vorschlag offen ist (ersetzt BLOCKED)
    pub args: fn() -> ArgSchema,           // aus dem Argument-Typ abgeleitet (serde + schemars)
    pub run: fn(&mut Core, Value) -> Result<Outcome, CmdError>,
}
```

- Jedes Bereichsmodul meldet seine Befehle in **einer** Funktion an (`draw::register(&mut reg)`). Der `match` in
  `commands.rs`, `IMPLEMENTED` und `BLOCKED` fallen weg.
- Argumente sind Rust-Strukturen (`#[derive(Deserialize, JsonSchema)] struct Rotate { angle: Angle }`). Aus demselben
  Schema entstehen: die TypeScript-Typen, die Formulare der Oberfläche und die **Werkzeugbeschreibung für die KI**.
  Das alte `k=v;`-Format bleibt als Übersetzer für die Befehlszeile, an einer Stelle.
- `Outcome` sagt nur, was der Befehl **meint** (Meldung, Sprungziel, Schattenbild). Geänderte Blätter, Flags und
  Nachlauf ergänzt der Rahmen um jeden Befehl herum, nicht der Befehl selbst.
- `CmdError` unterscheidet `Nutzer(String)` (deutscher Text für die Statuszeile) und `Intern(…)` (Protokoll).

### 2.3 Blatt-Index: einmal parsen, dann nur noch Zahlen

Die Rohschicht bleibt die Wahrheit (verlustfrei, Korpus-Tests). Dazu kommt je Blatt und Stand ein **getippter Index**:

```rust
pub struct PageIndex {
    pub objs: Vec<ObjFacts>,   // Art, Rahmen, Anschlüsse, Leitungsstücke, Kennzeichen, Gruppe; f64 statt Text
    pub grid: SpatialGrid,     // Raster-Eimer (z.B. 10 mm) → Objektnummern: Treffer und Fang in O(Treffer) statt O(Blatt)
    pub pins: Vec<Pin>,        // freie/belegte Anschlüsse für Fang, Autoconnect, Netze
}
```

- Gebaut beim ersten Lesen eines neuen Blatt-Stands (geschätzt < 2 ms je Blatt), lebt in `Derived`.
- Fang, Treffer, Hover, Griffe, Ausrichthilfen, Autoconnect, Netze lesen **nur** den Index. Heute bauen
  `snap_cache`, `geom_cache`, `hover_cache`, `grip_cache` und `net_cache` je eigene Teil-Indizes: die werden zu einem.
- Geschrieben wird weiter über `Obj`/`Record` in der Transaktion; der Stand des Blatts steigt, der Index wird neu gebaut.

### 2.4 Ableitungen inkrementell (Nachlauf schrittweise, P4)

Zwei Ebenen:

1. **Blatt-Fakten** (nur von einem Blatt abhängig): Anschlüsse mit Potential-Ankern, Leitungsstücke, Kennzeichen und
   Lage, Kanaltexte, Verweis-Ziele, SPS-Boxen. Schlüssel `(Blatt, Stand)`. Nach einer Änderung an Blatt 12 wird nur
   Blatt 12 neu ausgezogen.
2. **Projekt-Verknüpfung** aus den Fakten aller Blätter: Netze (Union-Find über Fakten, kein Neuparsen), Querverweise,
   Kanalbericht, Beschriftungen. Diese Schritte arbeiten auf kleinen Zahlenlisten, nicht auf Text, und rechnen nur
   die betroffenen Netze/Kennzeichen nach.

Der **Nachlauf-Planer** fragt: welche Fakten haben sich zwischen altem und neuem Stand geändert (Kennzeichen, Lage,
Potential)? Nur für diese werden Texte nachgeführt, im selben Rückgängig-Schritt wie heute. SPS folgt denselben
Fakten statt `touch_all()`.

### 2.5 Nebenläufigkeit: ein Schreiber, viele Leser

- Der Kern-Thread bleibt **der einzige Schreiber** (Entscheid E2 bleibt).
- `Session` und Ableitungen werden `Send + Sync` (`Rc` → `Arc`, `RefCell` → im Kern-Thread besessen oder `OnceLock`).
- Nach jeder Transaktion gibt es eine **unveränderliche Sicht** `DocView` (nur `Arc`-Zeiger, Kosten wie heute der
  Rückgängig-Schnappschuss). Lesearbeit läuft damit in einem **Auftrags-Pool** (2–4 Threads): Blatt kodieren,
  PDF/DXF/SVG, Prüfen, Listen, KI-Lesewerkzeuge (`get_page`), Vorschaubilder.
- Ergebnisse tragen den Stand, aus dem sie stammen; ist er veraltet, verwirft die Oberfläche sie.
- KI meldet sich über einen Kanal beim Kern-Thread (`recv` auf Befehle **und** KI-Ereignisse), statt dass dieser alle
  40 ms nachfragt.

### 2.6 Schnittstelle zur Oberfläche

- **Typen generiert** (tauri-specta oder ts-rs): `ipc_*.ts` werden zu einer generierten Datei; `cargo test` prüft,
  dass sie aktuell ist.
- **Ein Befehlsweg** `run(id, args)` für alle Registerbefehle statt je eines eigenen `#[tauri::command]`. Eigene
  Tauri-Befehle nur noch für: Blatt-Bytes, Eingabe (`input`), Dateidialoge, Fenster.
- **Ereignisse statt Mitschleppen**: der Kern schickt `doc_changed { gen, pages, flags }` nach jeder Transaktion
  (auch Nachlauf, KI, Rückgängig); die Oberfläche lädt die genannten Blätter. Antworten auf Befehle tragen nur noch
  Meldung und Sprungziel.
- `InputOut` (rund 25 Felder bei jeder Mausbewegung): leere Felder nicht senden (`skip_serializing_if`), später als
  Unterschied zum letzten Stand.

### 2.7 Crate-Schnitt (nur wo er sich bezahlt macht)

| Neu/geändert | Inhalt | Nutzen |
|---|---|---|
| `msrender` (aus `msformat`) | `draw.rs`, `symdraw.rs`, `pdf.rs`, `svg.rs`, `dxf.rs`, `image.rs`, Windows-PDF | `msformat` wird klein und plattformfrei; Darstellung ändert sich oft, Format selten |
| `msplc` übernimmt Fachlogik aus `mscore/plant/plc*.rs` | Belegung, Kanalregeln, Stationsaufbau als reine Funktionen | SPS an einer Stelle; `mscore` behält nur Befehle und Zeichnen |
| `mscore` intern | Ordner `app/` (Register, Transaktion, Rahmen), `derive/`, `features/<bereich>/` | später teilbar in eigene Crates, wenn die Übersetzungszeit es verlangt |

Kein weiterer Schnitt auf Vorrat. Prüfstein: ein Crate lohnt sich, wenn es eine stabile Schnittstelle hat **und**
seine Übersetzung messbar Zeit spart.

### 2.8 Frontend

- Feature-Ordner: `features/sheet`, `features/ribbon`, `features/ai`, `features/plc`, `features/check` … je mit
  Komponenten, Zustandsteil und generierten Typen. `shell/` behält nur den Rahmen (Dock, Titel, Statusleiste).
- `sheet/controller.ts` (1081 Zeilen) weiter teilen: Kamera, Bild-Planer (welches Blatt wann rendern), Eingabe,
  Überlagerung. Teile davon gibt es schon (`camera.ts`, `overlay.ts`, `pointer.ts`).
- Später: Blatt-Rendern in einen Web Worker mit `OffscreenCanvas` (der Hauptthread bleibt frei für Eingabe und
  Überlagerung). Erst wenn die Messung zeigt, dass Rendern Einzelbilder kostet.

---

## 3. Regeln für sauberen Code

1. **Abhängigkeiten nur nach unten**, geprüft durch einen Test, der die `Cargo.toml` der Crates liest.
2. **Ein Modul, eine Aufgabe.** Richtwert < 600 Zeilen je Datei, Funktionen < 60 Zeilen. Grösser nur mit Grund im
   Modulkopf.
3. **Fachregeln sind reine Funktionen** (Eingabe → Plan/Befund). Ausführen, Rückgängig, Meldungen macht der Rahmen.
   So wie es `msproject` heute schon tut, jetzt auch in `mscore`.
4. **Kein `&mut Core` in Fachfunktionen.** Nur die Teile, die gebraucht werden.
5. **Kein Zwischenspeicher ohne Stand im Schlüssel**, keine Ungültig-Aufrufe von Hand.
6. **Keine Dateizugriffe im heissen Pfad** (Eingabe, Nachlauf, Rendern).
7. **Fehler sind Typen** (`thiserror`), Text für den Nutzer entsteht am Rand.
8. **Jede neue Funktion bringt einen Test mit**, jeder heisse Pfad eine Leistungsgrenze (Abschnitt 4).
9. **Kompatibilität vor allem:** Korpus-Tests bleiben Pflicht vor jedem Zusammenführen.
10. **Kommentare sagen warum, nicht was.** Deutsch wie bisher.

---

## 4. Leistungsbudget

Gemessen im Release-Build am Referenzschema (165 Blätter, `SG_REF_EWF`) und an `testdata/Lueftung_Buero.ewf`.
Läuft als Testlauf `cargo test --release -p mscore --test budget` und schlägt bei Überschreitung fehl.

| Vorgang | heute | Ziel |
|---|---|---|
| Zeiger → Pixel (Hover, Fang) p95 | ~6 ms | < 8 ms (halten) |
| Gerät verschieben inkl. Nachlauf | ~160 ms | **< 16 ms**, < 50 ms bei 300 Blättern |
| Rückgängig/Wiederholen | 3 ms + Nachlauf | < 10 ms |
| Blatt-Index neu bauen | (gibt es nicht) | < 2 ms je Blatt |
| Blatt kodieren für Oberfläche | messen | < 5 ms, im Pool |
| Projekt öffnen (165 Blätter) | messen | < 1,5 s, Blätter im Pool laden |
| Leerlauf CPU | 0,6 % | < 1 % |
| PDF ganzes Projekt | messen | blockiert die Eingabe nie |

---

## 5. Etappen

Jede Etappe ist für sich fertig: Tests grün, Verhalten gleich, Budget gemessen. Kein grosser Wurf, das Alte wird
Stück für Stück ersetzt (Würgefeigen-Muster).

| # | Etappe | Inhalt | Fertig, wenn |
|---|---|---|---|
| **A0** | Grundlage | `git init` im Projekt (ohne `target/`, `node_modules/`, Kundendaten), ein Prüfskript `tools/check.ps1` (fmt, clippy `-D warnings`, Tests, `tsc`, Korpus), Budget-Test mit den heutigen Werten als Ausgangslage | jede weitere Etappe ist ein Zweig mit Rückweg |
| **A1** | Kern aufteilen | `Workspace` → `Document` / `Derived` / `Interaction` / `Services` / `AiRuntime`, zuerst mechanisch (Felder verschieben, Pfade anpassen). Dann `Transaction` mit berührten Blättern; `out.changed` von Hand fällt weg | kein Feld mehr direkt in `Workspace`; Zwischenspeicher alle in `Derived` |
| **A2** | Befehlsregister | `CommandSpec` je Bereich, typisierte Argumente, Sperre „KI-Vorschlag offen“ aus `edits`. Registry für TS und KI-Werkzeuge aus Rust erzeugt | `IMPLEMENTED`/`BLOCKED`/`registry.ts`-Liste gelöscht |
| **A3** | Blatt-Index | `PageIndex` + Raster; Fang, Treffer, Griffe, Autoconnect umstellen, alte Teil-Caches löschen | Budget Zeiger hält, `parse_nums` nur noch in `msformat` und im Index-Bau |
| **A4** | Nachlauf schrittweise | Blatt-Fakten, Netze aus Fakten, Nachlauf-Planer nach Unterschied; SPS-Folgen ohne `touch_all` | **Verschieben < 16 ms** am Referenzschema |
| **A5** | Leser parallel | `Send`/`Sync`, `DocView`, Auftrags-Pool für Kodieren/Export/Prüfen/KI-Lesen; KI per Kanal statt Abfrage | Export blockiert Maus nicht; kein 40-ms-Takt |
| **A6** | Crate-Schnitt | `msrender` aus `msformat`, SPS-Fachlogik nach `msplc`, Abhängigkeitstest | `msformat` ohne `windows`-Crate; Übersetzungszeit nach Änderung in `mscore` gemessen und kürzer |
| **A7** | Schnittstelle + Frontend | generierte Typen, ein Befehlsweg, `doc_changed`-Ereignis, Feature-Ordner, `controller.ts` geteilt | `ipc_*.ts` von Hand gelöscht; 219 → ~15 Tauri-Befehle |

Reihenfolge mit Grund: **A0 zuerst** (ohne Versionsverwaltung und Messung ist jeder Umbau blind). A1 vor A2, weil das
Register die getrennten Teile braucht. A3 vor A4, weil die Fakten aus dem Index entstehen. A5 erst nach A1, weil
erst dann klar ist, was nur gelesen wird. A4 bringt den grössten spürbaren Gewinn und kann bei Bedarf direkt nach A1
vorgezogen werden (dann zuerst mit Fakten direkt aus den Rohdaten).

Neue Funktionen laufen während des Umbaus weiter, aber nur noch nach den neuen Regeln (Abschnitt 3): neuer Befehl =
`CommandSpec`, neuer Zwischenspeicher = `Derived` mit Stand.

---

## 6. Risiken

| Risiko | Gegenmittel |
|---|---|
| Umbau bricht EWF-Kompatibilität | Rohschicht bleibt unverändert; Korpus-Tests in jedem Prüflauf |
| Parallele Sitzungen arbeiten auf altem Stand | `git` mit einem Zweig je Etappe, kleine Zusammenführungen |
| Inkrementeller Nachlauf rechnet anders als der heutige | während A4 beide laufen lassen und vergleichen (Prüfschalter), erst dann den alten löschen |
| `Arc` statt `Rc` kostet Zeit | im Budget-Test messen; Zählerkosten sind klein gegen Text-Parsen |
| Zu viel auf einmal | jede Etappe allein lieferbar; nach jeder Etappe Messung und kurzer Bericht hier |

---

## 7. Offene Entscheide

1. **`git` einführen** (lokal, ohne Server)? Empfehlung: ja, als Erstes.
2. **Generierte Typen** mit `tauri-specta` (neue Abhängigkeit) oder `ts-rs`? Empfehlung: `tauri-specta`, weil es
   auch die Befehle selbst erzeugt.
3. **A4 vorziehen** (spürbar schneller sofort) oder streng in der Reihenfolge (sauberer)? Empfehlung: Reihenfolge,
   A1 ist mechanisch und kurz.
