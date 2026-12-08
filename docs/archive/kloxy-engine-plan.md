---
status: archived
summary: Engine plan with the full history of stages E0-E4; continued in plans/engine.md.
---

# kloxy-Engine: eigener CAD-Kern, zwei Formate, eine Fach-Schnittstelle für die KI

Stand 2026-12-04. Gilt für alle, die am Code arbeiten (auch parallele Claude-Sitzungen). Baut auf
[`architektur-plan.md`](architektur-plan.md) (Etappen A0–A7) auf und ersetzt ihn nicht: Was dort entschieden ist,
bleibt. Dieser Plan sagt, wie aus dem heutigen Kern eine eigene Engine wird, die EWF-Projekte weiter öffnet, und wie
die KI darauf mit möglichst wenig Fehlern zeichnet.

Leitsatz: **Eine Engine, zwei Formate, eine Fach-Schnittstelle. Alles, was zeichnet (Mensch, KI, Import), geht durch
dieselben Operationen.**

---

## 1. Die drei Antworten vorweg

| Frage | Antwort | Grund |
|---|---|---|
| Welche Sprache für die Engine? | **Rust**, nicht Python | Der Kern ist schon Rust (rund 80 000 Zeilen, 975 Tests). Rust prüft beim Übersetzen, was in Python erst beim Kunden auffällt, und genau das fängt Fehler ab, die eine KI beim Programmieren macht. Dazu kommen Tempo (Fang und Nachlauf auf 165 Blättern) und eine einzige Programmdatei ohne Python-Laufzeit. |
| Zwei Engines (MacSchema und kloxy)? | **Nein: eine Engine, zwei Speicherformate** | Zwei Engines mit «gleichen Funktionen» heisst jede Funktion zweimal bauen und zweimal testen, und sie laufen auseinander. Sauber ist: ein Modell und eine Logik, darunter zwei Ablagen (EWF und kloxy). Beim Anlegen wählt man das Format; die Funktionen sind dieselben, weil es derselbe Code ist. |
| Womit zeichnet die KI? | **Mit einer Fach-Schnittstelle (SDK) und kurzen Skripten in TypeScript** | Modelle programmieren gegen eine getippte Schnittstelle deutlich sicherer, als sie 35 Einzelwerkzeuge mit Koordinaten bedienen. Beleg aus den Aufträgen vom 3.12.: Heizgruppe mit Einzelwerkzeugen 74 Aufrufe und falsche Höhen, mit Baustein ein Aufruf und richtige Höhen. |

Python hat darin keinen Platz. Wer Skripte lieber in Python schriebe: Die Skriptsprache ist austauschbar, die Engine
nicht.

---

## 2. Befund am heutigen Code

Gemessen am 2026-12-04.

| Teil | Zeilen | Aufgabe heute |
|---|---|---|
| `msformat` | 19 000 | EWF lesen und schreiben, `Session` (Bearbeiten, Rückgängig), Netze, Querverweise, Listen, PDF/DXF/SVG |
| `msproject` | 16 900 | Fachlogik ohne Fenster: Feldabgang, Pakete, Blattaufbau, Standard, Agenten-Werkzeuge |
| `mscore` | 38 300 (+16 200 Tests) | Kern: Workspace, Werkzeuge, 201 Befehle, KI-Agenten |
| `desktop` | 29 500 (TypeScript) | Oberfläche |

**Das Datenmodell ist das Dateiformat** (Befund B5 im Architektur-Plan). Ein Objekt (`Obj`) ist ein Satz Textzeilen
im EWF-Aufbau. Wer wissen will, wo ein Gerät steht, fragt `o.nums("pt")`, und ob etwas ein Gerät ist, `o.kind() ==
"Symb"`. Das steht nicht nur in `msformat`, sondern überall darüber:

| Zugriff auf EWF-Rohdaten ausserhalb `msformat` | `msproject` | `mscore` |
|---|---|---|
| Schlüssel als Text (`get("kind")`, `nums("pt")`, `int("sym")` …) | 127 | 144 |
| Objektart als Text (`kind() == "Symb"`, `"sAns"`, `"Line"` …) | 97 | 96 |

Rund 460 Stellen in der Fachlogik sprechen also EWF. Daraus folgen die Fehler, die wir sehen:

- **Verbindungen sind Geometrie, kein Wissen.** Zwei Dinge sind verbunden, wenn ein Linienende exakt auf einem
  Anschlusspunkt liegt. Vier Punkt daneben (Raster ab Blattecke statt ab Nullpunkt, behoben am 3.12.) ist nichts mehr
  verbunden, und niemand merkt es beim Zeichnen.
- **Handles sind Listenplätze.** Nach jedem Löschen verschieben sie sich; die KI muss das Blatt neu lesen oder trifft
  das falsche Objekt.
- **Dieselbe Logik liegt an drei Orten**: als Befehl, als Agenten-Werkzeug und als Typical.
- **Eine zweite Ablage ist so nicht möglich.** Ein eigenes Format müsste EWF-Zeilen nachahmen.

Was gut ist und bleibt: Schichten mit Abhängigkeit nur nach unten, verlustfreies EWF mit Korpus-Tests, Blätter mit
Copy-on-Write, ein Kern-Thread, der das Dokument besitzt, die Tests.

---

## 3. Zielbild

```
 Oberfläche (desktop/, React)        KI-Agenten            Skripte (TypeScript)       Tests
        │                                │                        │                     │
        └──────────────┬─────────────────┴────────────────────────┴─────────────────────┘
                       ▼
 kxsdk      Fach-Schnittstelle: Projekt, Anlage, Blatt, Pfad, Stromkreis, Gerät, Anschluss, Klemme, Kabel
            Bausteine (Typical, Feldabgang, Paket), Abfragen, Stil, Nummerieren. Ein Befehlsregister.
                       │  erzeugt nur
                       ▼
 kxmodel    Operationen (Op) auf dem Modell: setzen, verbinden, verschieben, ändern, löschen …
            Transaktion, Rückgängig, Vorschlag, feste Kennungen, Regeln (Invarianten)
            Modell: Projekt → Blätter → Elemente (Gerät, Leitung, Punkt, Text, Grafik), typisiert
                       │                                     │
                       ▼                                     ▼
 kxderive   Ableitungen: Netze, Querverweise,          kxstore   Ablage hinter einer Schnittstelle
            Listen, Prüfungen, Blatt-Index                ├─ EWF   (msformat: verlustfrei, wie heute)
                       │                                  └─ kloxy (eigenes Format)
                       ▼
 msrender   Zeichenliste, PDF, SVG, DXF
```

### 3.1 Das Modell (`kxmodel`)

Getippt, ohne Wissen über Dateien. Die wichtigsten Entscheide:

| Entscheid | Inhalt | Was es behebt |
|---|---|---|
| **Feste Kennungen** | Jedes Element hat eine Kennung, die sich nie verschiebt (nicht der Platz in der Liste) | KI und Oberfläche verweisen sicher auf Objekte, auch nach Löschen; Unteraufträge mehrerer Agenten lassen sich zusammenführen |
| **Verbindung ist Wissen** | Eine Leitung kennt ihre Enden: Anschluss eines Geräts, Verbindungspunkt oder frei. Der Linienzug ist nur ihr Verlauf | «fast verbunden» gibt es nicht mehr; Geräte verschieben zieht Leitungen sicher mit; Netze müssen nicht erraten werden |
| **Gerät ist mehr als ein Symbol** | Ein Gerät (Kennzeichen, Artikel) hat eine oder mehrere Darstellungen auf Blättern (Spule, Kontakte, Kasten im Prinzipschema) | Querverweise und «Prinzip ↔ Elektro» folgen aus dem Modell statt aus Textvergleich (siehe `cad-kern-plan.md`) |
| **Zahlen statt Text** | Koordinaten, Grössen, Stile als Werte, einmal gelesen | Befund B5; Fang, Treffer und Nachlauf parsen nichts mehr |
| **Unbekanntes bleibt erhalten** | Der EWF-Adapter führt eine Seitentabelle `ElementId → Originalzeilen`; unverändert Gelesenes wird Byte für Byte gleich geschrieben. Die Zeilen hängen nicht am Element im Modell (siehe 3.6) | EWF-Kompatibilität wie heute, Korpus-Tests bleiben gültig |
| **Das Modell ist die Obermenge** | Das Modell kann alles, was kloxy kann (Leiter mit Farbe, Querschnitt, Ader, Enden, Netz). EWF ist eine Abbildung davon, die etwas verlieren darf, nicht umgekehrt | Neue Fähigkeiten brauchen keinen zweiten Code je Format (siehe 3.6) |

### 3.2 Operationen statt direkter Änderung

Niemand ändert das Modell direkt. Jede Änderung ist eine **Operation** als Datensatz (`PlaceDevice`, `AddWire`,
`Move`, `SetText`, `SetStyle`, `Delete` …), die das Modell anwendet und zu der es die Umkehrung kennt.

Daraus entstehen ohne Zusatzcode:

- **Rückgängig** (Umkehrung), **Transaktion** (alles oder nichts), **Vorschlag der KI** (eine noch nicht übernommene
  Transaktion statt Schnappschuss des ganzen Projekts), **Versionen** (Folge von Operationen).
- **Regeln an einer Stelle.** Eine Operation, die eine Regel verletzt (Gerät ausserhalb des Rahmens, Feldgerät über
  der Klemmenlinie, Leitung ohne Ende), wird mit einer Fachmeldung abgelehnt. Das gilt für die Maus genauso wie für
  die KI.
- **Protokoll.** Was ein Agent getan hat, ist eine lesbare Liste von Operationen.

### 3.3 Ablage hinter einer Schnittstelle (`kxstore`)

```rust
pub trait ProjectStore {
    fn open(path: &Path) -> Result<Project, StoreError>;
    fn save(project: &Project, changed: &ChangeSet) -> Result<(), StoreError>;
    fn capabilities() -> Capabilities;   // was dieses Format selbst speichern kann
}
```

| | EWF (Kompatibilität) | kloxy (eigen) |
|---|---|---|
| Wozu | bestehende MacSchema-Projekte öffnen, bearbeiten, zurückgeben | neue Projekte, die niemand mehr in MacSchema öffnen muss |
| Verbindungen | beim Öffnen aus der Geometrie abgelesen, beim Speichern als Geometrie geschrieben | als Wissen gespeichert |
| Feste Kennungen | je Sitzung vergeben | gespeichert |
| Zusatzdaten (Anlagenmodell, SPS, Regeln) | Begleitdatei wie heute | im Projekt selbst |
| Aufbau | wie heute: Ordner mit `.ewd` je Blatt | Ordner mit einer Textdatei je Blatt, feste Reihenfolge, zeilenweise vergleichbar |

Das kloxy-Format ist bewusst **Text, eine Datei je Blatt**: Es lässt sich vergleichen und versionieren (der Reiter
«Versionen» rechnet schon mit Prüfsummen je Datei), parallele Sitzungen stossen nur zusammen, wenn sie dasselbe
Blatt ändern, und eine KI kann es lesen. Eine Datenbankdatei (SQLite) wäre absturzsicherer, aber nicht
vergleichbar; die Sicherheit holen wir über atomares Schreiben, wie es der Katalog schon macht.

**Gleiche Funktionen in beiden Formaten** heisst: derselbe Code. Wo EWF etwas nicht speichern kann, geht es in die
Begleitdatei. Wo auch das nicht geht, sagt `Capabilities` es, und die Oberfläche zeigt die Funktion grau mit dem
Grund. Umwandeln geht in beide Richtungen (EWF → kloxy immer; kloxy → EWF mit Meldung, was dabei verloren geht).

**`Capabilities` fragt nur der Rand ab:** die Oberfläche (Funktion grau mit Grund) und das Speichern («geht beim
Speichern als EWF verloren»). Fachlogik, Operationen und `kxsdk` fragen nie nach dem Format; ein `if ewf { … } else
{ … }` in einer Funktion ist ein Fehler im Schnitt. Was EWF nicht speichern kann, bildet der EWF-Adapter so gut wie
möglich ab (ein farbiger Leiter als Linie mit Stiftfarbe, Querschnitt und Ader in der Begleitdatei).

### 3.4 Fach-Schnittstelle (`kxsdk`)

Die Sprache der Schnittstelle ist die des Elektroplaners, nicht die der Geometrie:

```ts
const blatt = projekt.neuesBlatt("H14 Heizgruppe Pumpe / Ventil");
const pumpe = blatt.pfad(1).typical("Pumpe 3~", { name: "Umwälzpumpe" });
blatt.pfad(3).typical("Fühler PT100", { name: "Vorlauf" });
blatt.verbinde(pumpe.schutz.anschluss("13"), blatt.sps.eingang("Störung Pumpe"));
for (const b of projekt.anlage("H13").blaetter()) b.stilWie(projekt.blatt(132));
```

Regeln für die Schnittstelle:

1. **Keine Koordinaten im Normalfall.** Man nennt Blatt, Pfad und Gerät; Höhe, Raster, Klemmennummer und Schrift
   ergeben sich aus Blattaufbau und Firmenstandard. Koordinaten gibt es nur als ausdrückliche Ausnahme.
2. **Verbinden nach Namen**, nie über Punkte. Den Weg der Leitung legt die Engine.
3. **Lesen ist so stark wie Schreiben.** `blatt.geraete()`, `geraet.anschluesse()`, `blatt.stil()`,
   `projekt.suche(…)`. Sonst rät die KI.
4. **Fehler in Fachsprache**, mit dem, was stattdessen geht («Pfad 3 ist belegt, frei sind 4 bis 9»).
5. **Eine Quelle.** Menübefehl, Agenten-Werkzeug und Skript rufen dieselbe Funktion. Das ist das Befehlsregister aus
   dem Architektur-Plan (A2); die Werkzeugbeschreibung für die KI und die Typen für TypeScript werden aus den
   Rust-Typen erzeugt, nicht abgeschrieben.

### 3.5 Skripte (`kxscript`)

Ein Agent schreibt ein kurzes TypeScript-Skript gegen die Schnittstelle; der Kern führt es aus.

- **Eine Runde statt zwanzig.** Schleifen über Blätter, Bedingungen und Zwischenergebnisse laufen im Skript, nicht
  über das Modell.
- **Abgeschottet.** Das Skript sieht nur die Schnittstelle: keine Dateien, kein Netz, Zeit- und Mengengrenze.
- **Alles oder nichts.** Ein Skript ist eine Transaktion und ergibt einen Vorschlag; bricht es ab, ist nichts
  geändert, und die Meldung nennt Zeile und Grund.
- **Wiederverwendbar.** Ein gutes Skript wird ein Firmen-Typical. Auch Anwender können Skripte schreiben.

TypeScript, weil die Modelle darin am sichersten sind und die erzeugte Typdatei zugleich die Beschreibung im Prompt
ist. Welche eingebettete Laufzeit (zum Beispiel QuickJS), entscheidet ein kurzer Versuch in Etappe E4.

### 3.6 Modell und Format sauber trennen (Prüfung 2026-12-04)

Ziel: Ein Leitungsschutzschalter, ein Leiter, ein Feldabgang gibt es **einmal** im Code, ob das Projekt EWF oder kloxy
ist. In kloxy kann er mehr (Leiter als Leiter mit Farbe und Ader), aber über denselben Code.

**Befund am Stand E1.** `kxmodel` ist heute eine getippte Sicht auf EWF, noch kein Modell ohne Format:

| Stelle | Was EWF ist |
|---|---|
| [`sheet.rs`](../macschema-rs/crates/kxmodel/src/sheet.rs) `obj: usize`, `first..=last`, `symbol` | Listenplätze in der EWF-Datei und `SBeg`/`SEnd`-Gruppen |
| [`kind.rs`](../macschema-rs/crates/kxmodel/src/kind.rs) `KindCode` (`MKle_X`, `raw`, `family`, `letter`) | Klasse wird aus dem EWF-Code gelesen, der Code bleibt im Modell |
| `Field::code()` (`sTx4`), `kind_name()` (`Symb`, `SBeg`, `sAns`) | EWF-Objektarten als Text |
| `Device.ext`, `sym`, `rect` «wie in der Datei», `bound` | Verweise und Rahmen der EWF-Datei |
| `Device` | Symbolgruppe auf einem Blatt, kein Gerät des Projekts |
| `Wire` | gerades Stück a → b, ohne Enden, Farbe, Querschnitt, Ader |

Die Folge zeigt schon die Fachlogik: In [`feldabgang.rs`](../macschema-rs/crates/msproject/src/feldabgang.rs) steht
`family == "Kab" && letter == "W"`; die Rohzugriffe sind weg, aber der EWF-Text ist ins Modell gewandert. Ein
kloxy-Leser müsste Listenplätze und EWF-Codes nachbauen, also genau das, was Abschnitt 2 vermeiden will. Und die rund
460 Stellen, die E1 umstellt, hängen an `obj: usize`; E2 müsste sie ein zweites Mal anfassen.

**Regeln für das Modell:**

| # | Regel | Inhalt |
|---|---|---|
| M1 | Feste Kennung als Typ, jetzt | `ElementId` (und `DeviceId`) statt `usize` in allen öffentlichen Typen von `kxmodel`. In E1 darf sie intern noch auf dem Listenplatz beruhen; die Aufrufer sehen nur die Kennung. E2 ändert dann nur `msformat`, nicht die Fachlogik |
| M2 | Keine EWF-Begriffe in `kxmodel` | `KindCode`, `raw`, `ext`, `sym`, `Field::code()`, `kind_name()`, Rahmen «wie in der Datei» gehören in den EWF-Adapter (`msformat::model`) als Seitentabelle `ElementId → EWF-Daten`. Das Modell kennt `Class`, `Role`, Kennungen, Geometrie in Zahlen. Fachlogik vergleicht `d.class == Class::Cable`, nie Codes |
| M3 | Gerät und Darstellung getrennt | `Device` (Projekt: Kennzeichen, Artikel, Funktion, Anschlüsse) und `Placement` (Blatt: Symbol, Lage, Drehung, gezeigte Anschlüsse). Spule, Kontakte und Kasten im Prinzipschema sind Darstellungen desselben Geräts; Querverweise folgen daraus |
| M4 | Leiter ist ein Element | `Conductor` mit zwei Enden (`Pin`, `Junction` oder frei), Verlauf, Netz, Farbe, Querschnitt, Ader. EWF liest die Enden aus der Geometrie und schreibt den Verlauf als Linien |
| M5 | Format nur am Rand | siehe 3.3: `Capabilities` nur in Oberfläche und Speichern. Ein Test zählt Zugriffe auf `Capabilities` und EWF-Typen ausserhalb von `msformat`, `kxstore` und Oberfläche (Sperrklinke wie `raw_access.rs`) |
| M6 | Symbole ebenso | Eine Symboldefinition (Grafik, Anschlüsse mit Rolle, Textfelder) ist ein Typ in `kxmodel`; `.ewl`/`.ews` ist ein Import- und Ablageformat davon (betrifft `symbolbibliothek-plan.md`, S3 ff.) |

M1 und M2 gehören noch in E1, solange die Umstellung der Fachlogik läuft; jeder spätere Zeitpunkt kostet eine
zweite Umstellung. M3 und M4 sind Teil von E2.

### 3.7 Flüssig zeichnen, auch bei grossen Schemata (gemessen 2026-12-05)

Messung und Plan stehen in [`tempo-plan.md`](tempo-plan.md). Kurz:

- **Schnell sind** Rastern (p95 6,5 ms), Scrollen (ohne Aussetzer), Fang und Zugvorschau im Kern (unter 1 ms je
  Bewegung), auch am Referenzschema mit 173 Blättern.
- **Das Hängen** kommt nach jeder Änderung: Die Oberfläche holt Navigator, Befunde und E/A-Liste, und `nav_rows`
  rechnet 3,2–3,7 s auf dem einen Kern-Thread, weil es für jedes Gerät alle Objekte aller Blätter durchsucht. Jede
  Mausbewegung wartet so lange (2,9–4,9 s gemessen), danach springt das Gerät an den Zeiger. Dazu kommen 100–180 ms
  Nachlauf vor der Antwort auf das Loslassen.
- **Nicht bestätigt** hat sich die Vermutung eines falsch versteckten Bilds nach dem Loslassen.

Die Massnahmen F1–F5 vom 2026-12-04 sind darum neu geordnet (Etappen P0–P6 im Tempo-Plan): zuerst ein Index statt
der Suche (P1), dann Ableitungen weg vom Eingabeweg (P2, P3), dann nur Geändertes rechnen (P4, = F2), schlanke
Brücke (P5). F1 (Zugvorschau in TypeScript) entfällt: Der Kern ist schnell genug, ein zweiter Fang wäre doppelter
Code. F4: ein Zwischenzustand war nicht zu sehen, die Auswahl über Kennungen bleibt Teil von M1. F3 = P2, F5 = P0
und die Budgets im Tempo-Plan.

---

## 4. Wie wir ohne Stillstand dorthin kommen

Kein Neuschreiben. Das Alte wird Stück für Stück ersetzt, jede Etappe ist für sich fertig (Tests grün, Verhalten
gleich, gemessen). Die Etappen A0 bis A7 des Architektur-Plans sind eingeordnet.

| # | Etappe | Inhalt | Fertig, wenn | Schätzung |
|---|---|---|---|---|
| **E0** | Grundlage (= A0) | `git` im Projekt, Prüfskript (fmt, clippy, Tests, `tsc`, Korpus), `CLAUDE.md` mit den Regeln aus Abschnitt 6, **Messlatte**: 8 feste Aufträge mit echtem Modell, gemessen in Runden, Kosten, Prüfbefunden | jede weitere Etappe ist ein Zweig mit Rückweg; es gibt Ausgangswerte | 1 Tag |
| **E1** | Modell lesen (= A3) | `kxmodel` mit den getippten Typen; aus jedem Blatt einmal gebaut (Blatt-Index). Die rund 460 Rohzugriffe in `msproject` und `mscore` auf getippte Abfragen umstellen, Bereich für Bereich. Dazu M1 (`ElementId` statt `usize`) und M2 (EWF-Begriffe aus `kxmodel` in den Adapter) aus 3.6 | ein Test zählt Rohzugriffe ausserhalb `msformat`: 0; `kxmodel` enthält keine EWF-Codes, Fachlogik vergleicht keine `family`/`letter` | 4–6 Tage, mit M1/M2 +2 |
| **T1** | Flüssig ziehen (neben E1/E2) | [`tempo-plan.md`](tempo-plan.md): P0 Messung ins Repository, P1 Index statt Suche (umgesetzt 2026-12-06: `kxmodel::ProjectIndex`, `nav_rows` 3,3 s → 50 ms), P3 Loslassen ohne Nachlauf (umgesetzt 2026-12-06: Loslassen bis neues Bild 85–143 → 20–36 ms), aus P4 die Netze einmal je Stand (umgesetzt 2026-12-07: Navigator, Befunde und E/A-Liste nach einer Änderung zusammen 109 → 24 ms; dann Blatt-Fakten für Texte und Verweise, Schieben mit Nachlauf ~120 → ~78 ms; Befunde je Blatt-Stand 21–42 → 8–13 ms; P2 Arbeiter rechnet Nachlauf und Listen auf einer Lese-Kopie, Nachlauf im Kern-Thread 55–100 → 6–7 ms); P2 (Arbeiter, = A5) danach | Keine Sperre der Eingabe über 16 ms nach einer Änderung am Referenzschema; Budget-Test in `check.ps1` | 3–4 Tage für P0, P1, P3 |
| **E2** | Operationen und Kennungen | `Op`, Transaktion, feste Kennungen; die Schreibwege der `Session` (setzen, Leitung, verschieben, Stil, löschen) laufen als Operationen. Verbindungen als Wissen im Modell, bei EWF aus der Geometrie abgelesen. Vorschlag der KI = offene Transaktion. Dazu M3 (Gerät und Darstellung), M4 (Leiter als Element), Index und Blatt-Fakten mit Operationen nachführen (Tempo-Plan P4) | Rückgängig, Vorschlag und Versionen laufen über Operationen; Handles der KI sind Kennungen | 5–8 Tage |
| **E3** | Fach-Schnittstelle (= A2) | `kxsdk` mit rund 15 Funktionen (Blatt, Pfad, Typical, Feldabgang, verbinden, Stil, nummerieren, Abfragen); Befehlsregister; Werkzeuge der Agenten daraus erzeugt, die alten 35 Einzelwerkzeuge fallen weg | Messlatte besser als E0 bei Runden und Befunden; eine Logik je Funktion | 4–6 Tage |
| **E4** | Skripte | TypeScript-Laufzeit im Kern, erzeugte Typdatei, Werkzeug «Skript ausführen», Grenzen, Fehlermeldung mit Zeile | Messlatte: mehrteilige Aufträge in einer Runde | 3–4 Tage |
| **E5** | Eigenes Format | `kxstore` mit EWF und kloxy; Wahl beim Anlegen; Umwandeln in beide Richtungen; Gleichlauf-Tests | dieselbe Folge von Operationen ergibt in beiden Formaten dasselbe Modell und dasselbe Bild | 6–10 Tage |
| **E6** | Tempo und Schnitt (= A4–A7) | Ableitungen schrittweise, Leser parallel, `msrender` herauslösen, Schnittstelle zur Oberfläche erzeugt | Budgets des Architektur-Plans | wie dort |

Die Schätzungen sind grobe Annahmen (Arbeitstage mit KI-Sitzungen), keine Messungen.

Reihenfolge mit Grund:

- **E0 zuerst.** Ohne Versionsverwaltung ist jeder Umbau blind, und ohne Messlatte wissen wir nach keinem Schritt,
  ob die KI besser zeichnet.
- **E1 vor E2**, weil Operationen ein Modell brauchen, auf dem sie arbeiten.
- **E3 und E4 vor E5.** Den Nutzen für die KI bringen Schnittstelle und Skripte, und die brauchen das eigene Format
  nicht. Das eigene Format bringt Unabhängigkeit und gespeichertes Wissen (Verbindungen, Kennungen), aber keine
  einzige Zeichnung wird dadurch schneller richtig.
- **Wenn das eigene Format wichtiger ist** (zum Beispiel für einen Kunden ohne MacSchema): E5 lässt sich direkt nach
  E2 ziehen. Dann kommt die KI-Verbesserung zwei Wochen später.

### Gleichlauf-Tests (das Sicherheitsnetz für «gleiche Funktionen»)

| Test | Aussage |
|---|---|
| Korpus (gibt es) | EWF lesen und unverändert schreiben ergibt dieselben Bytes |
| Hin und zurück | EWF → kloxy → EWF ergibt dasselbe Modell |
| Gleichlauf | dieselbe Folge von Operationen auf einem EWF- und einem kloxy-Projekt ergibt dasselbe Modell und dieselbe Zeichenliste |
| Regeln | jede Operation hält die Invarianten; zufällige Folgen von Operationen (Eigenschaftstest) dürfen kein ungültiges Modell erzeugen |
| Bild | Zeichenliste ausgewählter Blätter gegen gespeicherte Vorlage |

---

### Stand E0 (2026-12-04, fertig)

- **git** im Projekt (`main`, lokal). Nicht im Repository: fremde Daten (`vendor/`, `Schema_A3`, `projekte/`), die
  Verknüpfung `kloxy-rs`, `website/` (eigenes Repository), Archiv, Mediendateien. Clippy ohne Warnungen, einmal
  `rustfmt` über alles (`rustfmt.toml`, Breite 200).
- **`tools/check.ps1`**: Formatierung, Clippy `-D warnings`, alle Tests mit leerem Profil, TypeScript. Beim Testen
  halbe Zahl gleichzeitiger Übersetzungen (sonst bricht rustc bei knapper Auslagerung ab).
- **`CLAUDE.md`**: Regeln für alle Sitzungen. **`tools/worktree.ps1`**: Arbeitsbaum je Etappe mit eingehängten
  Daten, die nicht im Repository sind.
- **Messlatte**: 8 Aufträge am eigenen Beispielprojekt Mehrzweckhalle Nord (`examples/messlatte`), Selbsttest der
  Prüfungen ohne Modell (`tests/messlatte.rs`, läuft in `check.ps1`), Lauf mit echtem Modell `tools/messlatte.ps1`,
  Ergebnisse in `docs/messlatte/`.

Ausgangswerte (`2026-12-04_1412_0b230c7`, Claude Opus 5.5, ein Lauf): **8 von 8 bestanden, 3.87 $, 549 s, 241
Werkzeugaufrufe, 7 Werkzeugfehler, 1 Rückfrage.** Einfache Aufträge (Schrift, Klemmen, Befund, Fühler, Anlage
kopieren) brauchen 2 bis 8 Aufrufe und 0.14 bis 0.26 $. Die zeichnenden Aufträge kosten am meisten:

| Auftrag | Aufrufe | Kosten | Ursache |
|---|---|---|---|
| Anlage auf zwei Blättern | 105 → **9** | 1.26 → **0.23 $** | Mappe und Werkzeuge nannten verschiedene Höhen; behoben in `d835d08` (Nachmessung `2026-12-04_1438_d835d08`) |
| Sicherheitskette | 72 | 1.07 $ | 17 Symbolsuchen, Einzelsymbole und Leitungen: Kandidat für die Fach-Schnittstelle (E3) |
| Heizgruppe | 36 | 0.52 $ | kein Baustein für das Stellventil, darum 13 Einzelsymbole von Hand (E3) |

Weitere Befunde: Eine frei schwebende Leitung erkennt das Prüf-Tor nicht (nur eine Leitung, die an etwas hängt).
Ein Agent meldete einmal «10 Klemmen», es waren 12 (Bericht nicht aus dem Ergebnis abgeleitet). Ein einzelner Lauf
streut; für Vergleiche zwischen Etappen den Lauf zweimal machen.

### Stand E1 (2026-12-04, läuft im Arbeitsbaum `e1-modell`)

- **M1 fertig** (`e671a12`): `ElementId` und `DeviceId` (`kxmodel/src/id.rs`) in allen öffentlichen Typen von
  `kxmodel`. Intern ist eine `ElementId` noch der Listenplatz; umgerechnet wird nur über `msformat::model::Slot`
  (`h.eid()`, `id.slot()`) und `Sym` (`sym.dev()`, `device.sym()`).
- **M2 fertig** (`e41edf2`): `kxmodel` ohne EWF-Begriffe. `Class` (mit `Equipment`, `is_reference`), `Role`,
  `Field::Label`, `Align`. Symbolart, Erweiterung, Bindung und Rechtecke «wie in der Datei» stehen in der
  Seitentabelle `msformat::model::Ewf` (`read(doc)`, `Session::ewf(page)`, gleicher Zwischenspeicher wie `model`).
- **Rohzugriffe 0** (vorher 84): Das Modell kennt dazu Listen- und Arbeitsfelder (`Table`, `ListOf`), den Rahmen
  des Symbols (`Device::frame`), den Punkt eines Gerätetexts, Ecken und Füllung von Vielecken und die Id des
  Bibliothekssymbols (aus dem `Ext`-Satz; vorher immer leer). Was Format bleibt, steht in `msformat`: Sperrschlüssel
  (`Doc::object_key`), Formularobjekte (`Obj::set_line`, `set_rect`), Zeichnung als Symbolform (`Shape::from_obj`),
  Listen neu nummerieren (`model::renumber_lists`), Gerät zum Datensatz (`Session::device_objects`, `device_symbol`,
  `device_pins`).
- **Drei Sperrklinken** in `msformat/tests/raw_access.rs`: Rohzugriffe verboten; Umrechnungen Handle/Kennung 206
  (stieg mit der Umstellung, jede Rohstelle wurde Modellabfrage plus Umrechnung; fällt mit E2); EWF-Begriffe
  ausserhalb `msformat` 33 (Anzeige der Objektart, Rechtecke für Beschriftungen, Vorlagen mit EWF-Feldnamen,
  Werkzeuge der KI), darf nur sinken.
- **Offen in E1**: Messlatte nach der Etappe; dann E2 (feste Kennungen statt Listenplätze in Werkzeugen und
  Oberfläche).

### Stand E2 (2026-12-05, läuft im Arbeitsbaum, Zweig `e2-ops`)

E2 in Schritten, jeder für sich prüfbar:

| Schritt | Inhalt | Stand |
|---|---|---|
| E2.1 | Feste Kennungen: jedes Objekt eines Blatts trägt eine Kennung (`Obj::id`, beim Laden 1 … n, neue und kopierte Objekte die nächste freie, `Doc::ids`/`fix_ids`). `ElementId` ist diese Kennung, der Platz in der Zeichenreihenfolge steht im Modell (`Sheet::pos_of`, `at_pos`). Handles der KI sind Kennungen: sie bleiben nach Löschen und Einfügen gültig | fertig |
| E2.2a | Auswahl im Kern über Kennungen (F4): `Workspace::selection` hält `ElementId`, `sel()` liefert die heutigen Plätze, `select`/`set_sel` setzen sie. Löschen oder Einfügen davor verschiebt die Auswahl nicht mehr | fertig |
| E2.2b | Schreibwege der `Session` mit Kennungen statt Plätzen (setzen, Leitung, verschieben, Text, Stil, löschen); Protokoll zur Oberfläche (Zeichnung, Auswahl, Hover, Befunde) in Kennungen, Umrechnungstabellen nach dem Verschieben fallen weg. Umgesetzt: Text, Stil, Artikeltyp, verschieben (auch mit Leitungen, Plan), löschen, drehen, Reihenfolge, Raster, sperren, kopieren, Leitungszug, Verweise nehmen `ElementId`; die Fassungen mit Plätzen heissen `…_slots` und bleiben nur für frisch gesetzte Objekte (Bereich aus `place_symbol`/`paste`, bis E2.3), die Sperrklinke zählt sie mit (206 → 120). Zeichnung (`Item::obj`), Auswahl, Hover, Griffe, Befunde, Suche, Sprünge, Objektliste, Kontextmenü, Simulation, Vorschlag der KI (`new_from`) sprechen Kennungen; „Geräte ordnen“ braucht keine Umrechnung nach dem Verschieben mehr. Offen für E2.3: Sperrdatei, `tidy_wires`, Netze und Revisionen rechnen intern noch mit Plätzen | fertig |
| E2.3a | Operationen und Transaktion, abgeleitet: `kxmodel::op` (`Op` = Kennung, Element, Tat: neu, gelöscht, verschoben, Text, geändert, Reihenfolge; `Change` je Blatt, Blatt neu/gelöscht/umbenannt; `diff` zweier Modellstände über die festen Kennungen, ein Gerät ist eine Operation, `count`, `lines`). `msformat::session::Tx` (`Session::begin`, `changes`, `page_ops`, `new_from`, `rollback`). Der Vorschlag der KI ist eine offene `Tx`: Neu, gelöscht und geändert kommen aus den Operationen, `base_len` und die Zähler der Werkzeuge sind weg. Jedes ändernde Werkzeug der KI läuft als Transaktion (`run_logged`), sein Ergebnis nennt unter `changes` die Operationen mit Handle; das Protokoll eines Auftrags ist damit die Liste seiner Operationen. Sperrklinke 120 → 112 | fertig |
| E2.3b | Rückgängig und Wiederholen über Änderungen statt Schnappschüsse: `msformat::session::Delta` (`between`, `revert`, `apply`, `changes`) hält je geändertem Blatt nur die neuen, gelöschten und geänderten Objekte nach Kennung und die Reihenfolge als Kennungsliste, dazu neue und gelöschte Blätter und die Projektdatei. Ein Rückgängig-Schritt ist offen, solange er läuft (Stand davor), und wird beim nächsten Schritt zur Änderung verdichtet; Wiederholen wendet dieselbe Änderung wieder an. Rückgängig und Wiederholen sagen, was sie zurücknehmen („Rückgängig: Leitung … gelöscht.“). Geprüft: byte-genau gleich wie die Schnappschüsse, Kennungen inklusive | fertig |
| E2.3c-1 | Schreibwege ohne Plätze: `place_symbol`, `paste`, `swap_symbol`, `add_line`/`add_text`/`add_shape`/`add_point`/`add_wire`, Pfeile, Rohre, Feldabgang und Typicals liefern Kennungen (`Session::next_id`, `added_since` für Abläufe); `retag_pasted`, `number_pasted_terminals`, `fit_breaks`, `auto_junctions`, `tidy_wires`, `apply_wire_edit`, Befunde (Normen, Kanaltexte, Beschriftungen, Bänder), Revisionen und die Sperrdatei (`Locks::locked_on`, `set`, `intact`) führen `ElementId`. Ausserhalb von Tests gibt es keine `…_slots`-Aufrufe und keine Auswahl als Plätze mehr; Sperrklinke 112 → 53 (der Rest: Datensatz/Gerät und Netze) | fertig |
| E2.3c-2 | Regeln an einer Stelle: `msproject::rules::check` vergleicht nach jedem Schritt den Stand davor (`Before`, nur Zeiger auf die Blätter) mit dem jetzigen; ein Verstoss nimmt den ganzen Schritt zurück und liefert eine Fachmeldung, für Maus (`exec_arg`, `input`) und KI (`run_logged`) dieselbe. Erste Regel: die Sperre des Nutzers (bisher fünfmal von Hand in Maus-Befehlen, die KI kannte sie nicht). Zweite Regel (2026-12-07, Entscheid des Nutzers: «es soll kein Bereich neben dem Blatt geben, das Blatt ist die Seite»): nichts ausserhalb der Seite, für Maus und KI (`Rule::OffSheet`, `Sheet::outside`); was eine alte Datei schon daneben hat, bleibt, solange es sich nicht bewegt. Tests mit einer Testfläche neben dem Formular bekommen ein Testblatt mit grosser Seite. Die Vorschau zeigt es schon vor dem Klick (2026-12-08, `draw::bounds`, `InputOut::off_sheet`): Ziehen, Leitungsgriffe, Symbol setzen und Leitungen stehen in der Warnfarbe mit «ausserhalb des Blatts» und Sperrzeiger; der Grund neben dem Blatt ist grau schraffiert. Regel und Vorschau rechnen mit derselben Grenze (`kxmodel::fits`). Offen: «Feldgerät über der Klemmenlinie» und «Leitung ohne Ende» brauchen Ausnahmen für Zwischenstände beim Zeichnen | fertig |
| E2.3c-3 | Vorschlag der KI neben Arbeit des Nutzers: Der Vorschlag hält je Werkzeug der KI eine Änderung (`Proposal::ai`), der Schritt des Nutzers pausiert um jedes Werkzeug. `Delta::revert`/`apply` führen zusammen (`session::merge`): Objekte nach Kennung, Zeichenreihenfolge über den alten Nachbarn, Projektdatei Datensatz für Datensatz, Zähler (`used`, `cnt`) bekommen beide Änderungen; was beide änderten, bleibt wie jetzt und wird gemeldet. Verwerfen nimmt nur die Änderungen der KI zurück, Rückgängig nur die des Nutzers, Übernehmen ist ein eigener Schritt aus den Änderungen der KI; grün und gezählt wird nur das der KI. Bei offenem Vorschlag sind Zeichnen, Ändern und Rückgängig frei, es warten Speichern und Befehle für das ganze Projekt (Nummerieren, Blattliste, Anlage, Listen, Befunde beheben). Das Prüf-Tor zählt seit 2026-12-08 nur Befunde des Vorschlags (siehe Stand E3) | fertig |
| E2.4 | Leiter als Element (M4): `kxmodel::Conductor` (Stücke in Reihenfolge, Verlauf, Enden `End`: Anschluss, Verbindungspunkt, Durchgang mit Gegenpunkt, Stoss, auf Leitung ohne Punkt, frei; Anschlüsse und Punkte mitten auf dem Leiter) und `Net` im Modell jedes Blatts (`net_of`, `conductor_of`, `conductors_at`). Bei EWF liest `nets::conductors` die Enden aus der Geometrie, nach den Regeln der Netze; der Prüfschalter `msformat/tests/conductors.rs` baut die Netze allein aus den Enden nach und vergleicht sie mit der Netzlogik auf allen Blättern von Mehrzweckhalle Nord und Schema_A3 (gleich). `get_page` nennt der KI je Leitung die Enden ihres Leiters (`-101X1:L1`, `frei`). Die Netze verlieren ihre Plätze: `PageGraph`, `Potentials::of_object`/`objects_on`, Befunde der Verbindungsprüfung und des Rohrnetzes, Simulation, `WireEdit` führen Kennungen; `Workspace::ids_at` und die Umrechnungen in Vorschau, Autoconnect, Kette und Problemliste sind weg. Offen: Fachlogik, die heute `page_graph(doc)` selbst baut (Anschlussmarken, Leitungen ordnen, Kette, E/A), auf `Sheet::nets` umstellen; Potentiale aus den Netzen der Modelle statt neu | fertig |
| E2.5a | Gerät und Darstellung getrennt (M3), Typen und Verzeichnis: Was bisher `DeviceId` hiess, ist in EWF der Symboldatensatz, also eine Darstellung: heisst jetzt `PlacementId`, die Symbolgruppe auf dem Blatt `kxmodel::Placement` (Felder `placement`, `master`). Neu `DeviceId` (in EWF das Kennzeichen) und `kxmodel::Devices`: Geräte (`Device`: Kennzeichen, Klasse, Anlage, Ort, alle Darstellungen) und Darstellungen ohne geladenes Blatt (`PlacementInfo`: Blatt, Lage, Klasse, Rolle, Symbol, Artikel, Anschlüsse, Hauptsymbol, Gegenstück, Plätze, Texte); `device_of`, `placements_of`, `parts_of`, `by_tag`, `on_page`. `msformat::devices::read` liest es aus `KENNZEICHEN` und `SYMBOLS`, `Session::devices()` hält es zwischen, solange diese Abschnitte gleich bleiben. Prüfschalter `msformat/tests/devices.rs`: Verzeichnis und Blätter stimmen auf Mehrzweckhalle Nord und Schema_A3 überein (Darstellungen je Kennzeichen wie EWF sie zählt; Schema_A3 hat sechs verwaiste `F2`). Symbolgruppen mit `sym 0` haben keine Kennung mehr (bisher `PlacementId(0)`) | fertig |
| E2.5b | Fachlogik fragt das Verzeichnis: Lesen der Projektdatensätze (`project().sym(…).get_str("lage")`, `kens()`, `symbols()`) und Schnittstellen der `Session` mit Symbolnummern (`locate_sym`, `tag_of_sym`, `master_sym` …) auf `Devices` und `PlacementId`; Umrechnung `Sym` fällt weg, neue Sperrklinke für Projektdatensätze ausserhalb von `msformat`. Umgesetzt: Merkmal `Sym` und `model::sym` entfernt; `PlacementInfo` neu mit `letter` (Kennbuchstabe) und `card` (Karte einer `lMod`-Kanalzeile, ersetzt `module`); `FromStr` für beide Kennungen; die Schnittstellen der `Session` (Kanalzeilen, Master, Klemmen, Leisten, `sym_renumbered`) nehmen und liefern `PlacementId`/`DeviceId`, neu `device_tag` und `kind_label` (EWF-Art nur zur Anzeige); `mscore` (SPS, Kette, Querverweise, Gerätebaum, Schrank, Simulation, Inspektor) liest nur noch `Devices`; Objektarten als Zeichenkette (`LAbb_`, `lMod_`, `MGer_`, `LKon`) durch Rolle und Klasse ersetzt. Sperrklinke `raw_access.rs`: Brücken 49 → 4, neu Projektdatensätze ausserhalb `msformat` ≤ 3 (nur noch die EWF-Listenausgabe `docs/lists.rs`). Kleine Verhaltensänderung: Schutzgeräte der Kontakt-Familie stehen im Gerätebaum unter „Geräte“ | fertig |
| E2.5c | Raster je Blatt für Fang und Treffer (F2): `kxmodel::Grid` (Eimer fester Kantenlänge, Einfügen und Entfernen je Nummer; ein Raster statt eines R-Baums, weil Schemata auf dem Blatt gleichmässig dicht sind). Fang (`SnapIndex`) und Treffer (Klick, Hover, Leitung greifen, Gerät in der Nähe: `geometry::hit_near` über `Workspace::page_hits`) suchen darin; der Fangindex entsteht aus dem zwischengespeicherten Modell statt aus einem zweiten Modellaufbau. Gemessen mit `trefferprobe` (Beispielprojekt und Referenzschema, 106 200 Zeiger, kein Unterschied zur Suche über alle Grundelemente): Treffer je Zeiger 4–8 µs → 0,4–0,8 µs. Neubau je geändertem Blatt: Zeichenliste rund 1–2 ms, Modell 0,4–0,8 ms, Raster 0,2–0,35 ms. **Nachführen des Modells je Element lohnt darum nicht** (unter 1 ms je Änderung; die Zeichenliste hängt am laufenden Stil der EWF-Objekte und liesse sich nicht je Objekt nachführen); es kommt mit dem eigenen Format (E5), in dem die Operationen die Quelle sind. Nebenbefund für Tempo-Plan P6: Die erste Listenseite braucht beim ersten Zeichnen einmalig 0,4–0,8 s (danach 0,2 ms) | fertig |
| E2 → main | Merge des Zweigs `e2-ops` nach `main` (2026-12-08, Fast-Forward auf 0499c36), vorher `main` zweimal hineingemergt (Blatt-Tabs, P5, P2, S8.3–S8.5, Testplan T1/T2), `check.ps1 -Tief` grün. Live-Test mit eigener Instanz (eigenes APPDATA, WebView2-Ordner, DevTools-Port) am Beispielprojekt. **Befund:** Die Regeln liefen nur über `Workspace::input` (Tests, Skripte); die Oberfläche schickt Zeigereingaben über `input_answer`/`input_wire`, dort griff keine Regel (ein Gerät liess sich über den Rand ziehen, obwohl die Vorschau rot war). Jetzt prüfen beide Wege über `input_ruled`; nach einer Ablehnung kommen Griffe, Anhaltspunkte und Hover vom alten Stand. Lehre: ein Test je Regel geht den Weg der Oberfläche (`input_answer`) | fertig |

### Stand E3 (2026-12-08, Arbeitsbaum `e1-modell`, Zweig `e3-sdk`)

Vorher, auf Wunsch des Nutzers («nur Befunde des Vorschlags zählen»): **Prüf-Tor nur für den Vorschlag.** Hat der
Nutzer neben dem Vorschlag gearbeitet (`Proposal::user_worked`: der Stand vor einem Werkzeug der KI ist nicht der
nach dem letzten, oder der jetzige nicht), vergleicht das Tor mit dem jetzigen Stand ohne die Änderungen der KI (kurz
zurückgenommen, geprüft, genau wiederhergestellt). Befunde aus seiner Arbeit sperren das Übernehmen nicht mehr; ohne
Arbeit des Nutzers bleibt es beim Vergleich mit dem Anfang (keine Mehrkosten).

E3 in Schritten. Was die Messlatte teuer macht, sind Koordinaten und Einzelteile (Sicherheitskette 72 Aufrufe, davon
17 Symbolsuchen; Heizgruppe 13 Einzelsymbole). Darum zuerst das Register (eine Quelle für Beschreibung, Argumente und
Ausführung), dann Funktionen ohne Koordinaten, dann die Befehle des Menüs im selben Register:

| Schritt | Inhalt | Stand |
|---|---|---|
| E3.1 | **Register der Werkzeuge**: `msproject::sdk` mit `Spec` (Name, Beschreibung, Recht, Argumenttyp, Ausführung). Argumente sind Rust-Typen (`serde` + `schemars`, Feldkommentare = Beschreibung für das Modell); die Werkzeugliste der KI entsteht daraus, die von Hand geschriebenen JSON-Schemata in `prompt.rs` und das Zerlegen von `serde_json::Value` in den Werkzeugen fallen weg. Fehler beim Lesen der Argumente in Fachsprache. Ein Test prüft: jedes Werkzeug genau einmal, Schema gültig, Rechte wie bisher | E3.1a fertig: die 25 Werkzeuge auf dem Schema (`agent_tools::tools()`, Argumente in `agent_tools/args.rs`), Schemata vorher/nachher verglichen (gleich bis auf `minimum: 0` bei Handles, `like_page` von `match_style` nicht mehr Pflicht). E3.1b fertig: die 21 Werkzeuge der Laufzeit in `mscore::ai::register` (`Spec<Call>`: Ablauf, Typicals, Symbolbibliotheken, Artikelstamm, Listen; Argumente als Typen in ihren Modulen), `Spec` trägt dazu Wort im Verlauf und `Team` (Helfer: lesen oder hinzufügen); `READ_TOOLS`, `ADD_TOOLS`, `HELPER_TOOLS`, `SYMBOL_TOOLS`, `ARTICLE_TOOLS`, `LIST_TOOLS` und `tool_word` sind Abfragen ans Register. Werkzeugliste vorher/nachher gleich (Namen je Recht, Helfer), nur Beschreibungen ergänzt. Noch ausserhalb: `run_command` (E3.3), `run_agents`, Werkzeuge der Zentrale, `search_symbols` der Laufzeit (Firmenordner) überdeckt das aus `msproject` |
| E3.2 | **Funktionen ohne Koordinaten**: verbinden nach Namen (`-K1:13` → `-X1:5`, den Weg legt die Engine), setzen im Pfad statt auf x, Gerät mit Schutz und Abgang nach Rolle. Fehler nennen, was stattdessen geht | E3.2a fertig: `connect` (`msproject::connect`, Wegsuche `linemode::route_clear`: um Geräte, andere Leitungen nur kreuzen, nie darauf mitlaufen oder knicken, fremde Anschlüsse meiden, im Zeichenrahmen; danach am Modell geprüft, dass der Leiter genau die beiden Anschlüsse verbindet, sonst zurückgenommen) und `search_symbols` mit mehreren Begriffen (`queries`). E3.2b fertig: `connect` an Schienen (`L+`, `M`: senkrecht, mit Verbindungspunkt, Abgriff bis vier Raster neben dem Anschluss) und an offene Leitungsenden über Klemmen (Feldabgang: die Klemme nennen); `place_symbol` mit `path` statt x und ohne y, wo der Blattaufbau die Höhe gibt. E3.2c fertig: Gerät mit Schutz und Abgang ist `build_typicals` (Paket plus Feldabgang); Feldgeräte findet es jetzt auch nach Rolle (`feldabgang::by_role`: «Stellventil» → das Ventil der Bibliothek, «Umwälzpumpe» → ein Motor, «Frostschutzthermostat» → ein Schalter), ebenso `place_field_feeder`; das Ergebnis nennt das gewählte Gerät («Stellventil → Magnetventil ext.»). Das war der Grund für die 13 Einzelsymbole der Heizgruppe |
| E3.3 | **Befehle im selben Register**: `CommandSpec` mit Geltung (Blatt, Projekt, Programm) statt der Listen `IMPLEMENTED` und `PROJECT_WIDE`; `run_command` der KI mit getippten Argumenten statt `leiste=-X1;start=1`; ein Test vergleicht das Register mit `registry.ts` | fertig: `mscore::commands::COMMANDS` (161 Befehle) mit Geltung (`Scope`: Blatt, Projekt, Programm), Aufrufer (`Caller`: Menü oder nur Reiter/Eigenschaften), `on_view` und `AiUse` (Bedeutung, Wort, nur Nummern); `IMPLEMENTED`, `PROJECT_WIDE`, `ALLOWED`, `NUMBERING` und `command_word` sind Abfragen daran. Test: jeder Menübefehl steht in `registry.ts`, kein innerer. `run_command` steht im Laufzeit-Register mit `RunCommand` (`target`, `all`, `start`, `only_numbers`, `x`, `own`, `prefix`, `names`, `remove`); eine Angabe, die der Befehl nicht kennt, ist ein Fehler, der sagt, was er nimmt. Die Befehle selbst laufen weiter über `exec_core` |
| E3.4 | Alte Einzelwerkzeuge, die E3.2 ersetzt, fallen weg; Messlatte (kostet, nur auf Wunsch) | fertig. **Messlatte** am Stand b95cdf5 (`docs/messlatte/2026-12-08_0953_b95cdf5.md`): 8 von 8 bestanden, 3.03 $ statt 3.87 $, 70 statt 118 Runden, 99 statt 241 Werkzeugaufrufe; Heizgruppe 17 → 3 Runden (36 → 2 Aufrufe). Teuer bleibt die Sicherheitskette (33 Runden, 57 Aufrufe, 5 Fehler). **Entscheid:** `place_symbol`, `draw_wire` und `place_field_feeder` bleiben; der Agent brauchte sie dort für Sonderfälle (Ersatzsymbol für fehlenden Not-Halt und Rauchmelder ohne Anschlüsse, Schienen kürzen), die Anweisungen nennen `connect` und `build_typicals` zuerst. Weg fällt die zweite Fassung von `search_symbols` (in `msproject` ohne Firmenordner, im Ablauf per Namen überdeckt): das Werkzeug steht nur noch im Register der Laufzeit. Behoben, was die Sicherheitskette Runden kostete: `set_list_cells` setzt die Bezeichnung auch an Geräte, deren Symbol kein Feld dafür hat (`Session::add_device_field`: unter das Kennzeichen, 10 pt; vorher viermal «kein Gerät mit diesem Feld», dann freie Texte), und `connect` nimmt unter den gangbaren Abgriffen den Weg mit den wenigsten Knicken (vorher der nächste Abgriff mit Bogen um die eigene Spule, den der Agent löschte und von Hand neu zog). Offen für den Nutzer: `insert.net` setzt auch auf dem letzten Blatt Weiterführungen nach rechts, die die Prüfung als «ohne Gegenstück» meldet |

### Stand E4 (2026-12-08, Arbeitsbaum `e1-modell`, Zweig `e4-skripte`)

**Laufzeit (Versuch):** QuickJS über `rquickjs` 0.15, Typen entfernt mit oxc (`oxc_transformer`). Gemessen im Versuch
(Scratchpad, Release): Typen weg in unter 1 ms, Start einer Laufzeit 0,2 ms (100 Starts 23 ms), Aufruf nach Rust
synchron, Endlosschleife nach der Zeitgrenze abgebrochen, Speichergrenze greift, Fehler mit Zeile und Spalte; das
ganze Programm 3,7 MB. Boa (reines Rust) verworfen: langsamer und ohne Speichergrenze. oxc steht auf 0.120, der letzten
Fassung, die mit rustc 1.93 baut (0.133 gibt 1.93 an, nutzt aber `if let`-Wächter), dazu im `Cargo.lock`
`oxc-browserslist` 3.0.9 (3.0.13 verlangt 1.95). Mit einem neueren rustc beides anheben.

| Schritt | Inhalt | Stand |
|---|---|---|
| E4.1 | **`kxscript`** (L1, kennt keine andere Kiste): `run(code, werkzeuge, grenzen, aufruf)`. Das Skript wird in eine Funktion gelegt (`return` gibt das Ergebnis, die Zeilen bleiben), die Typen fallen weg, eine Quellkarte führt Fehlerstellen auf die Zeile des Skripts zurück. QuickJS läuft in einem eigenen Thread; ein Aufruf `kx.<name>(args)` geht über einen Kanal an den aufrufenden Thread, der den Arbeitsbereich hält (keine geteilten Zeiger). Grenzen: 120 s, 64 MB, 400 Aufrufe, 200 Zeilen `console.log`. Das Skript sieht keine Dateien, kein Netz, `kx` ist eingefroren. Dazu `dts`: die Typdatei aus Name, Beschreibung und JSON-Schema | fertig |
| E4.2 | **`run_script`** im Register der Laufzeit (`mscore::ai::script`). Der Kern eines Werkzeugaufrufs ist aus `run_logged` herausgelöst (`run_ruled`: Modus, Bereich, Regeln, `changes`); jeder Aufruf im Skript geht dort durch. Das Skript ist ein Schritt des Vorschlags (eine Transaktion); bricht es ab, ist alles zurückgenommen, und die Meldung nennt die Zeile («Skript abgebrochen, nichts geändert. Zeile 3: …»). Im Skript nur Werkzeuge, die im Vorschlag bleiben: neu `Reach` im Register (`Sheet`, `Lasting` für Bibliothek, Artikelstamm und Dateien, `Talk` für Rückfrage und Plan) | fertig |
| E4.3 | Typdatei `docs/kloxy.d.ts` aus den Registern, ein Test hält sie gleich; Anweisung an die KI («viele gleichartige Schritte: EIN Skript»), nur für Agenten, die zeichnen | fertig |
| E4.4 | Messlatte: Auftrag 9 «vermerk-alle-blaetter» (gleicher Vermerk auf allen sechs Blättern von L01) mit Musterlösung als Skript, Selbsttest grün. Dazu das Werkzeug `open_page`: bis jetzt zeichnete ein Agent nur auf dem Blatt des Nutzers oder einem neuen; jetzt wechselt er auf ein bestehendes (ein abgebrochenes Skript lässt ihn, wo er war). Lauf mit echtem Modell kostet, nur auf Wunsch | gebaut, Lauf offen |

## 5. Warum das die Fehler der KI senkt

| Fehler heute | Ursache | Im Zielbild |
|---|---|---|
| Motor in der Blattmitte | KI nennt Koordinaten | Schnittstelle kennt keine Höhe; Operation lehnt ab, was neben dem Blattaufbau liegt |
| Leitung endet neben dem Anschluss | Verbindung ist Geometrie | `verbinde(a, b)` nach Namen; Verbindung ist Wissen |
| falsches Objekt geändert | Handles verschieben sich | feste Kennungen |
| 58 Klemmen im ganzen Projekt umnummeriert | Befehl mit gefährlicher Vorgabe | Funktionen wirken auf das, was man ihnen gibt (`leiste.nummeriere()`), nie stillschweigend auf alles |
| Schrift nicht anpassbar | Fähigkeit fehlte ganz | Lesen und Schreiben aller Eigenschaften über das Modell, nicht je Wunsch ein Werkzeug |
| 74 Runden für ein Blatt | viele kleine Aufrufe | ein Skript |
| niemand weiss, ob es besser wurde | keine Messung | Messlatte in jedem Prüflauf |

Was es nicht löst: falsch verstandene Sprache, und Fachwissen, welche Schaltung zu welchem Gerät gehört. Das bleibt
Sache von Typicals und Firmenstandard.

---

## 6. Regeln, damit auch das Programmieren mit KI wenig Fehler macht

Der Code wird fast ganz von KI-Sitzungen geschrieben, oft parallel. Dafür gilt:

1. **`git`, ein Zweig je Etappe und Sitzung.** Heute teilen sich alle Sitzungen einen Ordner ohne Rückweg; am 3.12.
   haben zwei Sitzungen dieselben Dateien im Minutenabstand geändert.
2. **Ein Prüfskript entscheidet, nicht die Sitzung.** `tools/check.ps1` (fmt, clippy ohne Warnungen, alle Tests,
   `tsc`, Korpus, Messlatte ohne Modell). Nichts gilt als fertig, bevor es durchläuft.
3. **Grenzen, die der Compiler prüft.** `kxmodel` kennt weder Dateien noch Oberfläche; `kxsdk` ändert nur über
   Operationen; ein Test zählt verbotene Abhängigkeiten und Rohzugriffe.
4. **Typen statt Text.** Keine Argumente als `schlüssel=wert`, keine Objektart als Zeichenkette ausserhalb der
   Formatschicht.
5. **Kleine Crates mit klarer Aufgabe.** Eine Sitzung muss einen Teil ganz lesen können; `mscore` mit 38 000 Zeilen
   ist dafür zu gross.
6. **Jede Funktion der Schnittstelle hat einen Test am Beispielprojekt** und eine Zeile in der Messlatte.
7. **Erzeugen statt abschreiben:** TypeScript-Typen, Werkzeugbeschreibungen der KI und die Typdatei der Skripte
   kommen aus den Rust-Typen.
8. **Budget in Tests.** Fang, Verschieben und Öffnen haben Grenzwerte; wird etwas langsamer, schlägt ein Test an.

---

## 7. Risiken

| Risiko | Gegenmittel |
|---|---|
| Umbau bricht die EWF-Kompatibilität | Originalzeilen bleiben am Element; Korpus-Tests in jedem Prüflauf |
| Umstellen der 460 Rohzugriffe zieht sich | Bereich für Bereich, Zähler als Test; alte und neue Abfrage dürfen nebeneinander leben |
| Verbindungen aus EWF-Geometrie falsch abgelesen | dieselbe Netzlogik wie heute; während E2 beide Ergebnisse vergleichen (Prüfschalter), erst dann die alte löschen |
| Schnittstelle zu klein oder zu geometrisch | zuerst an den 8 Messlatten-Aufträgen entwerfen, dann bauen; jede Koordinate in einem Agenten-Skript ist ein Befund |
| Zwei Formate laufen auseinander | es gibt nur einen Code für die Funktionen; Gleichlauf-Tests |
| Das Modell bleibt eine EWF-Sicht (3.6) | M1/M2 noch in E1; Sperrklinke zählt EWF-Begriffe und `Capabilities` ausserhalb des Rands |
| Zeichnen bleibt zäh, bis E6 kommt | T1 neben E1/E2, Budget-Test in `check.ps1` (Tempo-Plan P0) |
| Skript-Laufzeit als neue Abhängigkeit | abgeschottet hinter `kxscript`; die Agenten können auch ohne sie über die erzeugten Werkzeuge arbeiten |
| Zu viel auf einmal | jede Etappe allein lieferbar; nach jeder Etappe Messung und kurzer Bericht hier |

---

## 8. Offene Entscheide

1. **Eine Engine mit zwei Formaten** statt zwei Engines? Empfehlung: ja.
2. **`git` jetzt einführen** (lokal, ohne Server)? Empfehlung: ja, als Erstes. Steht seit dem 2.12. offen.
3. **Reihenfolge:** KI-Schnittstelle vor eigenem Format (E3, E4, dann E5), oder eigenes Format zuerst? Empfehlung:
   Schnittstelle zuerst.
4. **kloxy-Format als Ordner mit Textdateien** statt einer Datenbankdatei? Empfehlung: Textdateien.
5. **Skripte in TypeScript?** Empfehlung: ja.
6. **Messlatte:** Welche 8 Aufträge sind typisch? Vorschlag: Heizgruppe auf neuem Blatt, «H13 wie H12», Fühler
   ergänzen, Schrift wie Blatt X, Klemmenleiste nummerieren, Produkt zuweisen, Blatt prüfen und Befund beheben,
   Lüftungsanlage mit fünf Blättern.
7. **M1/M2 noch in E1** (Kennung als Typ, EWF-Begriffe aus `kxmodel`), statt die Fachlogik in E2 ein zweites Mal
   umzustellen? Empfehlung: ja.
8. **T1 jetzt**, parallel zu E1/E2, statt Tempo erst in E6? Empfehlung: ja; gemessen ist es (Tempo-Plan), P1 zuerst. P1 umgesetzt 2026-12-06.
