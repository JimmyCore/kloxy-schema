---
status: archived
summary: Test plan with findings and step results of T1, T2 and T4; continued in plans/testing.md.
---

# Testplan kloxy.ai: schnell, verlässlich, auffindbar

Stand 2026-12-07. Ziel: Agenten (und Menschen) prüfen ihre Arbeit in Sekunden bis wenigen Minuten statt in einer
Viertelstunde, kein Test läuft still ins Leere, und für jede Funktion ist klar, wo ihr Test liegt.

Die Regeln, an die sich jede Sitzung hält, stehen in [test-regeln.md](test-regeln.md); hier Befund, Plan und Stand.

Verwandt: [architektur-plan.md](architektur-plan.md) (Kern, Budget-Test), [kloxy-engine-plan.md](kloxy-engine-plan.md)
(Gleichlauf-Tests, Messlatte, Sperrklinken), [tempo-plan.md](tempo-plan.md).

## 1. Befund (gemessen 2026-12-07, main `ed9d365`, 14 Kerne, 31 GB)

| Was | Zahl |
|---|---|
| Tests | rund 1'100: `mscore` 466 in `tests/` + 105 Unit, `msproject` 227 Unit, `msformat` 108 + 53, `mscatalog` 45, `msai` 53, `msplc` 19, `kxmodel` 4 |
| Testprogramme | 96, davon 91 Integrationstests (`mscore` 59 Dateien, `msformat` 34), je ~25 MB mit dem ganzen Kern, zusammen 1,2 GB |
| `check.ps1` vorher | Formatierung 5–8 s, Clippy 44–81 s, Tests bauen + laufen 613–890 s, TypeScript 14–18 s: **12–16 min vor jedem Commit** |
| Laufzeit der Tests | 400 s, weil `cargo test` die Programme **nacheinander** startet; zwei Dateien brauchen die Hälfte: `bugjagd.rs` 145 s (`b18_hover_equals_click`: Raster 12'600 Punkte × 7 Ereignisse), `plc.rs` 60 s |
| Kopierte Hilfen | `copy_dir` 66-mal, rund 37 eigene `work_copy`/`setup`/`scratch`; ein gemeinsames Testmodul nur in `msformat/tests/common` |
| Stilles Überspringen | über 300 Stellen `else { return }` / `if !exists { return }`: fehlen Daten, gilt der Test als bestanden |
| Fremde Daten | 58 Testdateien nutzen `Schema_A3` (MacSchema), 25 das eigene Beispielprojekt Mehrzweckhalle Nord |
| Warten | 13× `thread::sleep` in Tests |

**Folge, die schon passiert ist:** `vendor/` war vom 4.12. bis 7.12. leer. `check.ps1` prüfte nur, ob der Ordner da
ist, die betroffenen Tests kehrten still zurück, und der Fehler «Schrankansicht in einer Gruppe nicht gefunden» aus P1
kam unbemerkt nach main (behoben in `ed9d365`).

**Ablage nach Entstehung statt nach Funktion:** `loop1`–`loop5`, `review3`, `review_fixes2`, `review_zeichnen`,
`bugjagd`, `hardening_t8`, `nachlauf_danach`, `vorausrechnen`. Ein Agent findet den Test zu «Leitung verschieben»
nicht und schreibt einen neuen; das lässt die Zahl wachsen, ohne mehr abzudecken.

**Was gut ist und bleibt:** ein Einstieg (`check.ps1`) mit leerem `APPDATA`; die Sperrklinken (`raw_access.rs`,
`structure.rs`), billig und architektonisch wertvoll; die Unit-Tests in `msproject` (ohne Dateien, ohne Kern,
schnell); die Korpus-Tests (EWF byte-genau).

## 2. Zielbild

### 2.1 Drei Stufen

| Stufe | Aufruf | Wann | Inhalt | Ziel |
|---|---|---|---|---|
| 1 Schnell | `check.ps1 -Crate msproject` | während der Arbeit, nach jeder Änderung | Formatierung, Clippy, Tests dieser Crates | unter 1 min |
| 2 Commit | `check.ps1` | vor jedem Commit (Pflicht) | alles ausser den tiefen Proben, gleichzeitig | 2–4 min |
| 3 Tief | `check.ps1 -Tief` | vor dem Merge eines Zweigs nach main, nach einer Etappe | Stufe 2 und die tiefen Proben `tief_…` | darf 15 min |
| – | `check.ps1 -Schnell` | zwischendurch | Formatierung, Clippy, TypeScript | unter 2 min |

Die Messlatte (`tools/messlatte.ps1`, echtes Modell, kostet Geld) bleibt ausserhalb, nur auf Wunsch.

### 2.2 Testarten und wohin sie gehören

| Art | Wo | Daten | Beispiel |
|---|---|---|---|
| Unit | `#[cfg(test)] mod tests` in der Datei | im Speicher gebaut | Klasse aus Code, Index, Regeln |
| Fach (Integration) | `crates/<crate>/tests/it/<bereich>/<thema>.rs` | eigenes Beispielprojekt oder kleines Blatt im Speicher | Leitung verschieben, Klemmen nummerieren |
| Kompatibilität | `msformat/tests/it/korpus/` | `vendor/` (fremd), `Schema_A3` | EWF lesen und byte-genau schreiben |
| Werkzeug der KI | `mscore/tests/it/ki/` | Mehrzweckhalle Nord (CLAUDE.md) | ein Werkzeug je Datei |
| Sperrklinke | `tests/it/architektur/` | Quelltext | Rohzugriffe, Abhängigkeiten |
| Tiefe Probe | Name `tief_…`, `#[ignore = "tief: …"]` | Raster, alle Blätter, alle Leitungen | Hover = Klick über 12'600 Punkte |
| Werkzeug | `#[ignore]` ohne `tief_`, nie automatisch | echtes Kundenschema, Schlüsselbund, Firmenordner | `keyring_round_trip`, `native_real_schema` |

Regeln:

- Fachlogik-Tests nutzen das eigene Beispielprojekt oder ein Blatt im Speicher, nicht `Schema_A3`. Fremde Daten nur
  für die EWF-Kompatibilität.
- Fehlende Testdaten sind ein Fehler, kein Durchlauf (siehe 2.3).
- Kein `thread::sleep`: auf ein Ereignis oder einen Zustand warten, mit Frist.
- Ein Test prüft eine Aussage; Rasterproben und «alle Blätter» sind tiefe Proben.
- Vor einem neuen Test: im Bereich suchen, ob es schon einen gibt, und ihn ergänzen.

### 2.3 Gemeinsame Testhilfe (`kxtest`, nur `dev-dependency`)

```rust
let p = kxtest::Projekt::mehrzweckhalle();   // Arbeitskopie im Temp, wird beim Drop gelöscht
let p = kxtest::Projekt::schema_a3();        // fremd: nur Kompatibilität
let mut w = p.workspace();                   // mscore::Workspace darauf
w.klick(12, [400.0, 860.0]);                 // Maus-Ereignisse statt InputEv von Hand
let blatt = kxtest::blatt().geraet(...).leitung(...).bauen();  // kleines Blatt im Speicher
```

Fehlen die Daten, bricht `kxtest` mit einer Meldung ab (welche Datei, wie man sie wiederherstellt), statt dass der
Test zurückkehrt. Ersetzt die 66 `copy_dir` und die rund 37 eigenen Hilfen.

### 2.4 Ein Testprogramm je Crate

`crates/mscore/tests/it/main.rs` mit `mod zeichnen; mod ki; mod sps; …` statt 59 Programmen. Ein Programm wird einmal
gelinkt statt 59-mal; Bauzeit und `target` schrumpfen deutlich. Die Dateien darunter nach Funktion, nicht nach
Entstehung.

## 3. Schritte

| # | Schritt | Inhalt | Stand |
|---|---|---|---|
| T1 | Stufen und gleichzeitiger Läufer | `check.ps1` mit `-Crate` (Stufe 1) und `-Tief` (Stufe 3); Testprogramme gleichzeitig, je eigenes `APPDATA`, langsame aufgeteilt; Prüfschritt «Testdaten vorhanden» (Inhalt, nicht nur Ordner); langsamste Proben als `tief_…` markiert | fertig, siehe 4 |
| T2 | `kxtest` und globaler Zustand | gemeinsame Testhilfe nach 2.3; laute Meldung statt `return`; Sperrklinke zählt `copy_dir` und stilles Überspringen in Tests (darf nur sinken); Firmenordner nicht mehr global (siehe 4), dann fallen die Mutexe in `plc.rs`/`kette.rs` weg | fertig, siehe 4b; die übrigen 200 stillen Überspringer und 59 `copy_dir` sinken mit T3/T4 |
| T3 | ein Programm je Crate | `tests/it/main.rs` je Crate, Dateien nach Funktion umbenannt und zusammengelegt (doppelte Tests fallen dabei auf) | offen, eigener Arbeitsbaum, nach dem Merge von e2-ops |
| T4 | eigene Daten | Fachlogik-Tests von `Schema_A3` auf Mehrzweckhalle Nord oder Blätter im Speicher; `Schema_A3` nur noch in `msformat` Korpus | Schritt 1 und 2 fertig, siehe 4c; 32 Dateien offen (Sperrklinke) |
| T5 | Regeln | CLAUDE.md: Stufen, wohin ein Test gehört, keine stillen Überspringer, kein `sleep`; Budget: Stufe 2 unter 4 min, ein Test unter 5 s (sonst `tief_`) | Stufen in T1, Rest offen |

T3 berührt fast alle Testdateien und kollidiert mit laufenden Zweigen (e2-ops, p4-fakten). Erst nach deren Merge,
dann in einem Zug.

## 4. Stand T1 (2026-12-07, fertig)

**Umgesetzt:**

- `check.ps1` mit Stufen: `-Crate` (Stufe 1), ohne Schalter (Stufe 2), `-Tief` (Stufe 3), `-Schnell` wie bisher.
- Prüfschritt «Testdaten vorhanden»: `vendor/` (Inhalt, nicht nur Ordner), `Schema_A3`, Mehrzweckhalle Nord. Fehlt
  etwas, ist die Prüfung rot.
- **Eigener Läufer statt `cargo test`:** baut mit `cargo test --no-run`, startet dann die Testprogramme gleichzeitig
  (halb so viele wie Kerne), jedes einmal mit allen seinen Tests. Jedes Programm hat ein eigenes leeres `APPDATA`
  (gleichzeitig laufende Programme schrieben sich sonst die Einstellungen um: `place_tests` fiel so aus). Die Dauer je
  Programm steht in `target\check-zeiten.json`; die langsamsten starten zuerst, Programme über 30 s werden auf bis zu
  4 Prozesse aufgeteilt (`--exact` mit einem Teil der Namen). Am Ende: Zahl der Tests, die drei längsten Prozesse,
  höchster Speicher.
- Tiefe Proben: `bugjagd.rs` b4, b12, b18, b19 heissen `tief_…`, `#[ignore = "tief: …"]` (zusammen über 100 s).
- CLAUDE.md: Stufen und Testregeln.

**Gemessen** (ganze Stufe 2, Zwischenspeicher warm, Rechner von anderen Sitzungen teils ausgelastet):

| | vorher | nachher |
|---|---|---|
| `check.ps1` gesamt | 600–900 s | 185 s (Rechner ruhig) bis 264 s (Rechner zu 80 % belegt) |
| Tests laufen | 400 s nacheinander | 147–226 s gleichzeitig |
| längster Prozess | `bugjagd` 145 s | `plc` (ein Viertel) 70–140 s |

**Verworfen: cargo-nextest.** Es startet jeden Test als eigenen Prozess. Unter Windows kostet ein Prozessstart
0,2 s, unter Last über 1 s; die 231 Unit-Tests von `msproject` brauchen so 150 s statt 14 s in einem Prozess.
Gemessen: 4'960 s Rechenzeit für alle Tests statt 400 s, gesamt nicht schneller.

**Befund für T2: globaler Zustand.** 22 der 30 Tests in `plc.rs` (und 4 in `kette.rs`) sperren den Mutex `FIRM`,
weil der Firmenordner im Kern global ist (`mscore::projdata::set_company_dir`). Sie laufen deshalb nacheinander, je
3–17 s, und `plc` bestimmt die Dauer der ganzen Prüfung. Der Firmenordner gehört an den `Workspace` (oder in seine
Dienste, Architektur-Plan), dann laufen die Tests gleichzeitig und der Läufer muss nicht aufteilen. Dazu prüfen,
warum ein einzelner SPS-Test 3–17 s braucht (`ensure_symbols_now` je Test?).

## 4b. Stand T2 (2026-12-08, fertig)

**Umgesetzt:**

- **Firmenordner je Thread:** `mscore::projdata::CompanyDirHere::enter(ordner)` setzt einen eigenen Firmenordner für
  den Thread, solange die Marke lebt (geschachtelt, danach wieder der vorige); `company_dir()` fragt zuerst ihn, dann
  den programmweiten (`set_company_dir`, den die Oberfläche beim Start setzt). Der Kern läuft auf einem Thread, also
  gilt die Marke für jeden Befehl des Tests (Vorbild `AiOrigin`). Die Mutexe `FIRM` in `plc.rs` und `kette.rs` sind
  weg; `ai_articles`, `ai_lists`, `ai_standard`, `rollen`, `standard`, `referenz_bmk` nutzen die Marke statt des
  programmweiten Ordners (zwei davon setzten ihn ohne Sperre und hätten sich gegenseitig stören können).
  Nicht gewählt: den Firmenordner an den `Workspace` zu hängen. 47 Stellen lesen ihn ohne `Workspace` (Bibliotheken,
  Vorlagen, Prüfungen); das gehört zum Kern-Umbau im Architektur-Plan, nicht zu den Tests.
- **`crates/kxtest`** (nur `dev-dependency`, hängt von keiner Programm-Crate ab): `mehrzweckhalle()`, `schema_a3()`,
  `vendor(rel)` finden die Testdaten oder brechen mit Anleitung ab (ein leerer Ordner gilt als fehlend);
  `Projekt::mehrzweckhalle(tag)` / `schema_a3(tag)` kopieren in einen eigenen Temp-Ordner (eindeutig je Prozess und
  Aufruf, mit Begleitdatei) und löschen ihn beim Drop (`KXTEST_BEHALTEN=1` lässt ihn liegen); `Temp`, `copy_dir`.
  Die Kopie als `_p` halten, nicht `_`, sonst ist der Ordner sofort weg.
- **Sperrklinke** `kxtest/tests/sperrklinke.rs` (darf nur sinken): stille Überspringer in Tests 200, eigene
  `fn copy_dir` 59, `set_company_dir` in Tests 5. Wer eine Testdatei anfasst, stellt sie auf `kxtest` um und senkt
  die Grenze.
- `plc.rs` und `kette.rs` auf `kxtest` umgestellt (kein eigenes `copy_dir`, kein `else { return }` mehr).
- **SPS-Bibliothek einmal je Testprogramm:** Die Ursache der langsamen SPS-Tests war nicht die Sperre allein, sondern
  die Bibliothek «Firma SPS»: 254 Dateien, die jeder Test neu in seinen Firmenordner schrieb (erzeugen 1,6–2,3 s,
  allein das Kopieren 0,7–1,7 s, unter Last bis 15 s; harte Verknüpfungen statt Kopien sind kaum schneller). Jetzt
  erzeugt `shared_firm()` sie einmal je Programm, die Tests lesen sie nur; ihr Formular legen sie neben die
  Projektkopie.

**Gemessen** (`plc`, ein Prozess, Rechner von anderen Sitzungen zu 50–100 % belegt):

| | vorher | nachher |
|---|---|---|
| 14 Threads | 68 s (mit 4 Threads ebenso: nacheinander) | 32 s bei 100 % Last |
| 1 Thread | – | 202 s bei 100 % Last |

## 4c. Stand T4, Schritt 1 (2026-12-08)

**Befund:** 58 Testdateien nutzten `Schema_A3`. Probeweise alle `mscore`-Tests auf die Mehrzweckhalle gestellt:
269 bestanden, 313 schlugen fehl. Die meisten Fehlschläge hängen an festen Blattnummern (10–24), Objektplätzen
(«Objekt 154», «Sym 76») und Kennzeichen (`-M1`, `-X1`) aus `Schema_A3`; ein Teil an Inhalten, die der
Mehrzweckhalle fehlen: Schütze mit Kontaktspiegel und Querverweisen, Hilfsschalterblöcke (Teilsymbol mit
Hauptgerät), Schaltkasten, Klemmenplan, Inhaltsverzeichnis und Listenblätter. Die Mehrzweckhalle ist das
Beispiel der Aufnahmen und bleibt unverändert.

**Umgesetzt:**

- Alle `mscore`-Testdateien holen ihre Kopie über `kxtest::Projekt` (kein eigenes `copy_dir`, kein stilles
  Überspringen, die Kopie verschwindet nach dem Test). Hilfen wie `open(tag)` geben das `Projekt` mit zurück,
  sonst wäre der Ordner nach der Hilfe gelöscht.
- Auf der Mehrzweckhalle: `ai_aufbau`, `ai_commands`, `ai_day`, `ai_dispatch`, `ai_flow`,
  `ai_standard`, `ai_team`, `ai_typicals`, `agents_admin`, `articles` (ohne den Hilfskontakt-Test), `catalog_edit`,
  `devtree`, `evaluations`, `hardening_t8`, `insert`, `kennzeichnung_einstellungen`, `pfadregel_last`, `snap_perf`,
  `standard`, `terms`, `versions`, `vorlagen` und die bisherigen. Was fehlt, baut der Test selbst (ein Text mit «=»,
  eine gelöste Leitung für freie Anschlüsse, fortlaufende Kennzeichen vor dem Umstellen auf «nach Pfad»).
- Vorerst auf `Schema_A3` über `kxtest::Projekt::schema_a3` (21 Dateien, zusammen rund 230 Tests): `bugjagd`,
  `cabinet`, `checks`, `clipboard`, `context`, `inspector`, `io`, `lists`, `principle`, `projdata`, `review3`,
  `review_fixes2`, `review_zeichnen`, `robust_core`, `search`, `settings`, `sim`, `structure`, `symbol_edit`,
  `workspace`, `xlink`; dazu `kette`, `plc` und der Hilfskontakt-Test in `articles` (Kommentar «fremd …»).
- Sperrklinke «fremde Daten»: Testdateien ausserhalb von `msformat`, die `Schema_A3` öffnen, höchstens 32 (die 24
  oben, sieben Testmodule in `mscore/src` und `msproject/src/testutil.rs`). Die übrigen Grenzen sanken mit: eigene
  `copy_dir` 59 → 15, stilles Überspringen 200 → 194, `set_company_dir` 5 → 4.

**Schritt 2, `msproject` (2026-12-08):** `testutil` bricht laut ab statt `None` zu geben (`setup`, `open`,
`sample`, `library`, dazu `Fx::new`, `rig`, `pump_sheet`, `with_kasten`, `open_all`): stilles Überspringen 194 → 133.
Die Kopien laufen über `kxtest` und verschwinden nach dem Test (`Scratch` = `kxtest::Projekt`). Neu
`testutil::open_sample` (Mehrzweckhalle, Blatt 102). Probe aller `msproject`-Tests auf der Mehrzweckhalle: 179
von 245 bestanden; umgestellt sind die, die mit der Blattzuordnung 12/11 → 102, 10 → 101 bestehen (30 Tests; zusammen
jetzt 38 auf der Mehrzweckhalle). 52 Tests brauchen noch Schema_A3 aus `vendor/`: `agent_tools_tests` 26
(Blatt 10/11 mit Symbolbibliothek), `princlabel_tests` 10 (Prinzipblatt aus Blatt 12 mit HLK-Symbolen), je 1–3 in
`arrange`, `autolayout`, `devnav`, `feldabgang`, `kits`, `locks`, `pgraph`, `sheetkind`, `standard`, `symstyle`.

**Offen (Schritt 3 ff.):** je Datei die Fachtests auf die Mehrzweckhalle oder ein Blatt im Speicher stellen und die
Grenze senken. Wo die Mehrzweckhalle Inhalte nicht hat (Kontaktspiegel, Schaltkasten, Klemmenplan), baut der Test
sie mit den Befehlen des Programms auf; geht das nicht, bleibt der Test begründet bei `Schema_A3`. `msproject`
(`testutil::setup`, rund 25 Dateien) liest `Schema_A3` aus `vendor/` und überspringt still, wenn es fehlt: dort
zuerst laut machen.

## 5. Testdaten wiederherstellen

| Daten | Herkunft | Wiederherstellen |
|---|---|---|
| `vendor/ewf/referenz/` | öffentlicher Download `https://www.macschema.ch/Downloads/MacSchema_Data.zip` und `MacSchema_Package.zip` | mit `curl -C -` laden (Invoke-WebRequest bricht ab), nach `vendor/ewf/downloads/`; entpacken mit UTF-8-Namen, `:` → `_`, ohne `Icon\r` und `__MACOSX` (Mac-ZIP) |
| `macschema-rs/testdata/Schema_A3.ewf` | Beispielprojekt aus `MacSchema_Package` | aus `vendor/ewf/referenz/MacSchema_Package/Inhalt in “Dokumente” bewegen/01_Schemas/01_Elektrotechnik/` kopieren |
| Mehrzweckhalle Nord | eigenes Projekt, im Repository | `git checkout` |

Arbeitsbäume verknüpfen `vendor/` und `Schema_A3` nur; nie mit `git worktree remove --force` entfernen (CLAUDE.md).
