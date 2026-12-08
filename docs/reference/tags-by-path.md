# BMK nach Pfad und Verlinkung: Abgleich mit dem Referenzprojekt

Stand 2026-12-02. Referenz: echtes Kundenschema (165 Blätter, Kopf `bmk bks_pre_upr`), nur als Kopie im Scratchpad
benutzt, nie im Repo, nie zeigen (siehe Memory „echtes-schema“). Tests dagegen laufen nur mit `SG_REF_EWF=<Kopie.ewf>`.

## 1. Was die Referenz zeigt

| Thema | Befund |
|---|---|
| Kopf | `bmk bks_pre_upr` = Blatt, Kennbuchstabe, Spalte (Pfad), mit `-`, Grossbuchstaben. `kbs` wäre Buchstabe vorne (`M1012`). Damit ist R11 aus `eigenstaendig-durchgaengig-plan.md` beantwortet. |
| Regel | **Alle** Hauptsymbole folgen `{blatt}{bk}{pfad}`: Geräte, Spulen, Klemmenleisten, **Kabel** (`290W5`), SPS-Karten (`734D3`). 100 % der 1 100 Hauptsymbole passen. |
| Index | Stabil wie EWF: erster `714W4`, weitere `714W4.1`, `714W4.2` (nicht nach Lesereihenfolge). Ein einzelnes `101W3.1` bleibt stehen. |
| Leisten | Eine Leiste bleibt eine, auch wenn eine Klemme abgesetzt in einem anderen Pfad steht (`101X1` mit Klemme in Pfad 2). |
| `Ken num` | Alter Zähler, ohne Bedeutung für die Regel. |
| Verlinkung | Kontakte, Prinzip-Symbole (`LGer` auf Blatt 40), SPS-Boxen (`LAbb_inp`) sind Teilsymbole: `sym` = Hauptsymbol, `ken` = dessen Kennzeichen. Auf dem Blatt `sKen` (`-262B1`) und `sLge` (`/262.1`). |
| Kette | Gerät, Prinzip-Symbol und SPS-Box tragen dieselben Texte: `tx1` Anlage („Lüftung …“), `tx2` Funktion („ZUL Kombifühler“), `tx3` AKS (`L01.KF21`); die SPS-Box dazu `txt` = Adresse (`AS2.Slot08.AO03`). |

## 2. Was nicht sauber war (behoben)

| # | Fehler | Ursache | Behoben |
|---|---|---|---|
| F1 | Projekt „nach Pfad“ öffnet mit ausgeschalteter Regel, neue Geräte bekommen fortlaufende Nummern | Schalter nur in der Zusatzdatei (`tag_rule`), Kopf `bmk` ignoriert | Kopf ist der Schalter (`mode_pattern`), Menüband und Einstellungen schreiben ihn |
| F2 | Einstellungen lehnen `bks` ab | Prüfung kannte nur `man`/`knn`/`nrm` | `bks`, `kbs` in Kern und Dialog |
| F3 | Regel benennt ein fertiges Projekt um (`714W4` → `714W4.2`, `301B3.1` → `301B3`) | Index immer neu in Lesereihenfolge | Standard „Index bleibt“: passende Kennzeichen bleiben, neue bekommen Grundname oder kleinsten freien Index |
| F4 | Leisten werden zerlegt (`101X1` → `101X2`), Klemmen neu nummeriert | Aufteilen immer an | Standard aus, einstellbar |
| F5 | Kabel fortlaufend statt nach Pfad | Kabel ausgenommen | Standard nach Pfad, einstellbar |
| F6 | Verschieben eines Geräts dauert 1,5 bis 4,3 s | `Project::sym/ken` linear in Schleifen, Beschriftungsbericht quadratisch, Schnappschuss kopiert alle Blätter, Berichte dreifach | binäre Suche, Zwischenspeicher je Blatt, Blätter als `Arc` (Copy-on-Write), Bericht nur wenn veraltet: **~160 ms** |

Messung an der Referenz (Release, ein Gerät um einen Pfad verschieben, inkl. Nachlauf):

| | vorher | nachher |
|---|---|---|
| Regel im Leerlauf | 72 ms | 12 ms |
| Beschriftungsbericht | 300–350 ms (bis 3×) | 25–35 ms (1–2×) |
| Rückgängig-Schnappschuss | 83 ms (+ 44 ms Freigabe) | 3 ms |
| Verschieben gesamt | 1,5–4,3 s | ~160 ms |

Nach Rückgängig behalten unberührte Blätter ihren Zustand: Speichern schreibt nicht mehr alle Blätter neu.

## 3. Einstellungen (Projekt › Einstellungen)

- **Nummerierung:** von Hand, fortlaufend, je Anlage, **nach Blatt und Pfad (`-101M2`, Kopf `bks`)**, **nach Pfad mit
  Buchstabe vorne (`-M1012`, Kopf `kbs`)**.
- Bei „nach Pfad“: **Muster** (`{blatt}{bk}{pfad}`, frei, z.B. `{blatt}.{bk}{pfad}`), **Index** (bleibt / neu je
  Pfad), **Klemmenleisten** (bleiben ganz / je Pfad aufteilen), **Kabel** (nach Pfad / fortlaufend).
- Alles ein Rückgängig-Schritt; Umstellen benennt sofort um. Befehl auch: `proj.tagrule pfad|nummer`,
  `proj.tagrule index=stabil|neu`, `leisten=ganz|aufteilen`, `kabel=pfad|fortlaufend`, `muster=…`.

## 4. Tests

- `msformat` `pathtags`: altes Verhalten als Option, neues Standardverhalten (`stable_index_keeps_fitting_tags`), Kopf-Arten.
- `mscore/tests/kennzeichnung_einstellungen.rs`: Kopf schaltet die Regel, Rückgängig, `kbs`, Muster stellt Kopf um.
- `mscore/tests/referenz_bmk.rs` (nur mit `SG_REF_EWF`): Referenz bleibt beim Öffnen unverändert; Fühler verschieben →
  `-262B2` überall samt `/262.2`; Spulen mit Kontakten auf anderen Blättern und Fühler im Prinzip folgen; neue Geräte
  `-262M7`, `-262M7.1`; Sprung Prinzip ↔ Gerät.
- Probe ohne Schreiben: `cargo run -p msformat --release --example pathprobe -- <Kopie.ewf>`.

## 5. Nächste Schritte: so ein Schema schnell zeichnen (Prinzip und Kette der Aggregate)

Die Kennzeichnung ist jetzt die tragfähige Grundlage. Für den zweiten Teil des Auftrags (Prinzipschema und die
Verkettung Anlage → Aggregat → Gerät → SPS-Kanal → Klemme → Kabel schnell und komfortabel) fehlt Folgendes, nach Nutzen:

| # | Schritt | Warum |
|---|---|---|
| P1 | **Erledigt 2026-12-02 (Abschnitt 6).** **Eine Verlinkung Prinzip ↔ Gerät, die native.** `pr.link` legt heute Texte in der Zusatzdatei an (`princ_labels`), die Referenz nutzt das Teilsymbol (`LGer` mit `sym`/`ken`, Felder `sKen`, `sLge`, `tx1–3`). Verknüpfen soll das Prinzip-Symbol zum Teilsymbol machen; die Zusatzdatei nur noch für Zusatztexte. | EWF und kloxy.ai verstehen dieselbe Verbindung; Lage und BMK folgen über denselben Weg wie Kontakte (heute schon getestet). |
| P2 | **Kette, SPS-Box und Speiseadern erledigt 2026-12-02 (Abschnitt 7).** **Aggregat-Kette als ein Befehl:** im Prinzip ein Aggregat wählen (z.B. Fühler KF21) → Gerät auf dem Elektroblatt, SPS-Kanal-Box, Klemmen und Kabel nach Pfad in einem Schritt, Texte `tx1–3` aus der AKS. | Das ist im Beispiel pro Fühler 6–10 Symbole von Hand. |
| P3 | **Platzieren zeigt das endgültige BMK schon in der Vorschau** (heute erst nach dem Loslassen). | Kein Umspringen, der Zeichner sieht `-262M7.1` vorher. |
| P4 | **Nachlauf schrittweise statt ganzes Projekt:** Potentiale (~25 ms) und Kanalbericht (~15 ms) nur für geänderte Blätter. | Ziel < 50 ms je Änderung auch bei 300 Blättern. |
| P5 | **SPS-Karte verschieben:** in der Referenz gesperrt (richtig). Umzug einer Karte über den SPS-Reiter mit Nachführen der Boxen prüfen. | Gleicher Mechanismus, noch kein Test. |
| P6 | **Kopf `bmk` auch in den Blättern** nachziehen, falls EWF ihn je Blatt liest (heute nur `main.ewm`). Am Mac prüfen. | Kompatibilität. |

## 6. P1 umgesetzt: Prinzip-Symbol als Teilsymbol des Geräts

Befund an der Referenz (Blatt 40, Probe `cargo run -p msformat --release --example princlink -- <Kopie.ewf> 40`):

| | verknüpft | frei |
|---|---|---|
| `Sym` | `kind LGer`, `sym` = Hauptsymbol, `ken` = dessen Kennzeichen, `tx1`–`tx3` wie das Gerät | `kind LGer`, ohne `sym`, `ken`, Texte |
| Blatt | `Symb ref` = Hauptsymbol; Felder `sKen` „-260B1“, `sLge` „/260.1“, `sTyp` „22MT-125“, `sTx3` „L01.TF11“ | ohne `ref`, Felder leer |
| Gerät | kein Rückverweis ins Prinzip | |

Umsetzung:

- **Kern** (`msformat/src/session/sublink.rs`): `link_sub` macht ein Symbol zum Teilsymbol (ein Symbol ohne Art aus der
  HLK-Bibliothek wird `LGer`), `add_sub_fields` setzt fehlende Felder in die Gruppe, `refresh_sub_texts`,
  `set_sym_text`, `unlink_sub` wie ein freies `LGer` der Referenz. Kennzeichen und Lage folgen danach über dieselben
  Wege wie bei Kontakten.
- **„Mit Elektro-Gerät verknüpfen“** (`pr.link`) geht nur noch diesen Weg. Eine frühere Textgruppe weicht den Feldern,
  ihre AKS kommt in `tx3` (bei Symbol und Gerät, wenn das Gerät keine hat). Neue Felder stehen wie die Textgruppe:
  AKS, darunter Kennzeichen mit Lage in einer Zeile, Typ; auf der Seite ohne Rohr.
- **Zusatzdatei:** nur noch ein Datensatz ohne Zeilen (`native: true`), damit am Gerät der Verweis „/40.3“ steht
  (unsere Ergänzung nach IEC 61082, klickbar, im PDF verlinkt). Die Referenz bekommt beim Öffnen keine solchen Texte:
  nur Verknüpfungen aus kloxy.ai tragen ihn.
- **Menü:** ein `LGer` auf einem Prinzipblatt ist ein Prinzip-Symbol; auch Verknüpfungen aus EWF zeigen
  „Verknüpft mit -260B1“, „Verknüpfung lösen“ und die AKS aus dem Feld. „AKS ändern“ schreibt bei nativ verknüpften
  Symbolen in `tx3` von Symbol und Gerät.
- **Prüfung:** ein nativ verknüpftes Symbol wird nicht mehr als „Verknüpfung vorgeschlagen“ gemeldet; fehlt das Gerät,
  meldet „Verweise“ es wie bisher.
- **Alte Projekte:** Verknüpfungen über die Zusatzdatei (Textgruppe mit `ken`) gelten weiter; neu verknüpfen macht
  sie nativ.

Tests: `sublink::tests::link_and_unlink_like_ewf` (Schema_A3), `plant::follow::tests::principle_symbol_linked_to_device_without_aks`
(HLK-Fühler mit -M1: Felder, Rückverweis, Sprung beide Richtungen, Verschieben, Rückgängig, Lösen),
`referenz_bmk::principle_symbol_links_natively` (Referenz: Menü am verknüpften Fühler; freies „Rechenwerk“ mit
-220M2 verknüpft: `sKen` -220M2, `sLge` /220.2, `sTyp` SF24A-MOD, `sTx3` L01.KL11, keine neuen Objekte, „/40.3“ am
Gerät, Rückgängig).

Offen: `sTyp` eines Teilsymbols folgt einer späteren Typänderung am Gerät noch nicht (nur beim Verknüpfen gesetzt);
Aggregate im Anlagenmodell erkennen ein nativ verknüpftes Symbol noch nicht über `tx3` als „hat Prinzip-Symbol“.

## 7. P2 erster Schritt: Aggregat-Kette (`pr.chain`)

Befund an der Referenz (Blatt 260, Probe `cargo run -p msformat --release --example chainprobe -- <Kopie.ewf> 260`): je
Fühler eine Spalte. Oben die SPS-Box (`LAbb_inp`, verknüpft mit der Kanalzeile der Karte `-832D2`, Adresse
`AS2.Slot02.AI04`, Datenpunkt `L01.TF11.MW01`), darunter Speiseschienen, Klemmenleiste `-260X1` (1 2 3), Kabel `-260W1`,
Fühler `-260B1` mit `tx1` Anlage, `tx2` Funktion, `tx3` AKS. Im Prinzip das `LGer` als Teilsymbol.

Umgesetzt (`mscore/src/plant/chain.rs`):

- **Bedienung:** Rechtsklick auf ein unverknüpftes Prinzip-Symbol › „Im Stromlaufplan zeichnen“ › Feldgerät (die zum
  Kennbuchstaben des Symbols passenden zuerst: `KTB…`/`S3B…` = Fühler), oder im Reiter „Zu platzieren“ Klick auf ein
  offenes Aggregat. Es startet das Feldabgang-Werkzeug mit Schattenbild; der Klick auf dem Elektroblatt setzt alles.
  Ein Klick im Prinzipschema setzt nichts. Danach ist wieder das Auswahlwerkzeug aktiv.
- **Ein Rückgängig-Schritt:** Klemmen, Kabel, Feldgerät und Leitungen (Feldabgang), am Gerät `tx1` Anlage, `tx2`
  Funktion, `tx3` AKS (fehlende Textfelder kommen unter die vorhandenen), das Prinzip-Symbol wird nativ Teilsymbol des
  Geräts (P1).
- **Texte:** AKS aus der Beschriftung, dem Feld des Symbols oder `aks=`; Anlage vom Symbol, sonst von einem Gerät
  derselben Anlage (gleicher AKS-Anfang, z.B. „Lüftung Sporthalle“ für `L01.`), sonst der Titel des Prinzipblatts;
  Funktion vom Symbol oder vom Aggregat im Anlagenmodell.
- **Nach Pfad:** jeder Feldabgang beginnt eine eigene Leiste mit Klemme 1 (auch das Feldabgang-Werkzeug), die Regel
  benennt danach Gerät, Kabel und Leiste nach dem Pfad. An der Referenz: `-260B7`, `-260W7`, `-260X7` 1 2, das Prinzip
  zeigt `-260B7 /260.7`.
- **KI und Tests:** `pr.chain prinzip=40:1975;aks=…;geraet=Fühler;blatt=260;x=…;y=…` setzt sofort.

Tests: `mscore/tests/kette.rs` (Schema_A3: sofort und per Klick, Rückgängig, schon verknüpft), `referenz_bmk::chain_into_reference_sheet_follows_path_rule`.

### 7.1 SPS-Box in der Kette (2026-12-02)

Befund an der Referenz (Probe `lineprobe`, Blatt 260, erste Spalte): UB+ (230) und GND (250) gehen über die Klemmen
`-260X1` 1 2 hoch zu den Schienen 674 und 594 (mit Punkt); die Signalader AOU1 (270) geht ohne Klemme senkrecht bis an
die Box-Klemme 0 (Box `SPS unten (Pot.frei)` bei 280/814, Klemmen 270 und 290, die zweite frei).

Umgesetzt (`chain.rs`, `chain_box`):

- Hat das Schema SPS-Karten in EWF eigener Darstellung (`MMod_D` + Kanalzeilen), setzt der Klick auch die Box
  (`SPB001`/`SPB002` aus „Firma SPS“, je nach Klemmenzahl der Kanalzeile) und verknüpft sie mit `Session::plc_link`.
- **Kanal:** Art nach Gerät (Fühler AI, Stellantrieb AO, Motor DO). Zuerst ein freier Kanal mit dem Datenpunkt der AKS
  (`L01.TF51.…`), dann der erste freie unbelegte; Karten und Stationen, die schon Boxen auf diesem Blatt oder für diese
  Anlage haben, zuerst. `kanal=AS2.Slot07.AI03` wählt ihn, `sps=nein` lässt die Box weg. Kein freier Kanal oder kein
  Platz: die Kette wird trotzdem gesetzt, die Meldung sagt es.
- **Lage:** 140 pt über der obersten Speiseschiene, die die Signalader kreuzt (Referenz 674 → 814), ohne Schiene 140 pt
  über der Klemmenlinie. Box-Klemme 0 genau über der Signalader; 2-Leiter-Fühler an einer Box mit zwei Klemmen: beide
  Adern.
- **Texte:** die Kanalzeile bekommt Anlage (`tx2`) und Beschreibung (`tx3`) vom Gerät, wenn sie leer sind; die Box
  übernimmt beim Verknüpfen Kennzeichen der Karte, Adresse, Texte und Klemmen. Alles im selben Rückgängig-Schritt.
- An der Referenz: `pr.chain prinzip=40:1975;aks=L01.TF51;…;blatt=260;x=1190;y=434` → `-260B7`, `-260W7`,
  `-260X7` 1 2, Box `-837D2 AS2.Slot07.AI03` auf 814, Signalader bis an die Box.

Tests: `kette::chain_sets_plc_box_on_free_channel`, `kette::chain_without_plc_box_on_request`, Unit-Test
`signal_core_goes_to_the_box`, Referenztest erweitert (Höhe 814, Station AS2, Karte, Anlage, Rückgängig).

### 7.2 Speiseadern an die Schienen (2026-12-02)

Umgesetzt (`chain.rs`, `chain_supply`, `supply_of`, `rail_cores`, `signal_cores`):

- **Schiene erkennen:** waagrechte Leitung über den Klemmen, die die Ader kreuzt. Ihr Potential kommt aus dem Netz des
  Blatts: Name am Verweis (`lAbb_prv`/`lAbb_nxt`) am Schienenende, der letzte Teil zählt (`55F5/4/+` → +, `55F5/-` → −,
  `-X0:L1` → L). Von mehreren passenden die nächste über den Klemmen.
- **Anschluss erkennen:** + = UB+, 24V, G, L+, „+“; − = GND, 0V, G0, M, „-“; dazu L/L1–L3, N, PE.
- **Regel:** Hat das Gerät eine eigene Speisung (+ oder L), gehen seine Speiseadern senkrecht an die Schiene ihres
  Potentials, mit Verbindungspunkt; Kreuzungen mit anderen Schienen bleiben ohne Punkt (wie in der Referenz). Ohne
  eigene Speisung (passiver Fühler `B`/`M`) ist M der Bezug des Signals und geht mit an die Box (Klemme 1), nicht an
  die Schiene. Motoren: U1/V1/W1 gehen über das Schütz, keine Box; PE an eine PE-Schiene, wenn es eine gibt.
- **Box mit zwei Klemmen:** Signal an Klemme 0, Bezug an Klemme 1; liegt die Ader nicht genau darunter (Bibliotheks-
  Fühler: B und M 40 pt auseinander), läuft sie mit Knick 20 pt unter der Box hinüber.
- **Meldung:** „2 Speiseadern an die Schienen“; kreuzt eine Schiene ohne passendes Potential, sagt die Meldung welche
  Ader keine fand.
- An der Referenz mit „Fühler 3-Leiter aktiv“ der Firmenbibliothek (G, G0, U): G → 674 (+), G0 → 594 (−), je mit Punkt,
  U → Box 814.

Tests: `referenz_bmk::chain_feeds_active_sensor_from_the_rails`, `kette::chain_sets_plc_box_on_free_channel` (B/M an
beide Box-Klemmen mit Knick), Unit-Test `signal_core_goes_to_the_box` (Regeln und Schienennamen).

Offen (nächste Schritte P2):

- **Stellantrieb 0–10 V** der Firmenbibliothek hat die Anschlüsse `1`, `2`, `3` (Belimo: 1 = ⊥, 2 = 24 V, 3 = Y): ohne
  Namen keine Zuordnung. Anschlüsse in der Bibliothek benennen (G0/G/Y) oder eine Zuordnung je Gerät.
- Im Beispiel hat die Signalader keine Klemme (geht an `-260X1` vorbei direkt zur Box); bei uns bekommt jede Ader eine
  Klemme.
- **Datenpunkt** der Kanalzeile (`tx1`, Referenz `L01.TF11.MW01`) wird nicht erfunden; Regel offen.
- Die Box kommt aus der eigenen Bibliothek, nicht aus der des Projekts („SPS unten (Pot.frei)“).
- Bänder (Abstand Klemmen/Kabel/Gerät) der Referenz sind grösser (90/160 statt 40/60): im Firmenstandard einstellbar.
