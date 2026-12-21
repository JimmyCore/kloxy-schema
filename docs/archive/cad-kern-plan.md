---
status: archived
summary: CAD core concept (device, article, placements, cross references, texts, symbol editor); partly built through the engine and symbol plans.
---

# kloxy.ai: CAD-Kern – Gerät, Artikel, Darstellungen, Querverweise, Texte

Status: 2026-11-20, Entwurf (mit Abschnitt 0a zu verknüpften Texten), noch nichts gebaut.
Bezug: ergänzt [entwicklungsplan-ga-engineering.md](entwicklungsplan-ga-engineering.md). Dort geht es um das Projektmodell, die Listen und Dokumente. Hier geht es um das, was ein professionelles Elektro-CAD im Blatt können muss, damit diese Verknüpfungen beim Zeichnen von selbst entstehen. SPS-Code bleibt ausgeklammert. „SPS-Kanal“ meint hier nur das **Zeichnen und Verknüpfen der Ein- und Ausgänge** im Elektroschema.

## 0. Der Ablauf am Beispiel

Ein Temperaturfühler von Siemens, aktiv, Ausgang 0–10 V, Speisung 24 V DC. Siemens hat viele Varianten (Tauch-, Anlege-, Kanal-, Aussenfühler, passiv Pt1000/Ni1000 oder aktiv 0–10 V). Im Prinzipschema sehen alle gleich aus.

| Schritt | Was der Zeichner tut | Was kloxy.ai dabei automatisch macht |
|---|---|---|
| 1 | Im Prinzipschema einen Temperaturfühler an den Vorlauf setzen | Legt das Aggregat `=H12 TF01 Vorlauffühler` an. Setzt die Beschriftung: AKS, Bezeichnung, später Artikel und Messbereich. Das Symbol ist für alle Varianten dasselbe |
| 2 | Dem Fühler den Siemens-Artikel zuweisen (Auswahl ist auf Temperaturfühler gefiltert) | Der Artikel bringt mit: Signal AI 0–10 V, Speisung 24 V DC, Leistung in VA, **Anschlussbild** (Klemmen und ihre Bedeutung: Speisung +, Speisung −, Signal) und das passende **Elektro-Symbol** (Fühler 3-Leiter aktiv). Der Artikel wird im Prinzip-Text sichtbar |
| 3 | – | Der Gerätenavigator zeigt bei TF01: Prinzip ✓, Elektro ☐, SPS-Kanal ☐ |
| 4 | TF01 aus dem Navigator ins Elektroschema ziehen | Setzt das 3-Leiter-Symbol mit BMK (z.B. `-B1`, Kennbuchstabe aus dem Profil), Typ, Klemmenbezeichnungen aus dem Artikel und Texten. **Es ist dasselbe Gerät, kein zweites** |
| 5 | Am Signal-Anschluss „Kanal zuweisen“ | Bietet freie AI-Kanäle der Automationsstation an, deren Signalart passt (0–10 V). Setzt am Signal-Draht das SPS-Eingangssymbol mit Querverweis zum Modul. Das Modul zeigt in seinem Kanalspiegel: AI3 → `-B1` TF01, Blatt 12.3 |
| 6 | – | Querverweise entstehen: beim Prinzip-Symbol „→ 12.3“, beim Elektro-Symbol „Prinzip 100.4“, beim Modul der Kanalspiegel. Alle sind anklickbar und im PDF verlinkt. Die DP-Liste hat die Zeile TF01 X01 mit Kanal AI3 |
| 7 | Später den Artikel auf einen passiven Pt1000-Fühler tauschen | Befund mit Plan: Elektro-Symbol wird 2-Leiter, Klemmen ändern sich, der Kanal muss für Pt1000 taugen (z.B. ein UI als Pt1000 konfiguriert), die 24-V-Speisung fällt weg (VA-Bilanz). Ein Klick führt alles nach. Drähte an gleich gebliebenen Klemmen bleiben |

Drei Dinge machen diesen Ablauf möglich:
1. Ein **Gerät** hat mehrere **Darstellungen**.
2. Der **Artikel** bestimmt Anschlüsse, Signal und Elektro-Symbol.
3. **Texte und Querverweise** werden aus dem Gerät erzeugt und nachgeführt, nicht von Hand getippt.

## 0a. Der heutige Schmerz: AKS und Kanaltexte von Hand

So läuft es heute:
1. Der Zeichner gibt einem Fühler im Stromlaufplan die AKS `L01.TF21`.
2. Damit das Prinzipschema dasselbe sagt, tippt er den Text dort noch einmal ab.
3. Am SPS-Eingang tippt er `L01.TF21.MW01` ein drittes Mal.
4. Wer die I/O-Kästen viermal kopiert und die Texte nicht anpasst, hat danach vier Kanäle mit `L01.TF21.MW01`. Angeschlossen sind aber TF21, TF22, TF23 und TF24. Niemand merkt es, bis zur IBN.

**Regel für kloxy.ai: Ein Text, der sich aus etwas anderem ergibt, wird nie getippt. Er ist ein verknüpfter Text.**

| Text | Woraus er entsteht | Folge |
|---|---|---|
| AKS am Fühler im Stromlaufplan `L01.TF21` | Eigenschaft des Geräts/Aggregats. Sie wird **einmal** eingegeben, egal wo (Stromlaufplan, Prinzip, Navigator) | ändert man sie, ändert sie sich überall |
| AKS-Beschriftung im Prinzipschema | derselbe Wert, verknüpft mit dem Gerät | nie wieder abtippen |
| Kanaltext am SPS-Eingang `L01.TF21.MW01` | **aus der Verdrahtung:** das Gerät, das am Kanal angeschlossen ist (über Drähte, Klemmen und Kabeladern, wie heute die Datenpunktliste in `datapoints.rs` den Partner findet), plus Datenpunkt-Kürzel (`MW` = Messwert, aus dem AKS-Profil und der Rolle) und Nummer (eingefroren am Datenpunkt) | Einen I/O-Kasten kopieren und an einen anderen Fühler anschliessen ergibt automatisch den richtigen Text. **Kopierfehler sind nicht mehr möglich** |
| Kanal ohne angeschlossenes Gerät | – | zeigt `?` und erscheint als Befund, statt einen alten Text weiterzutragen |

**Woran die Verknüpfung hängt (Nutzer, 2026-11-20):** Das BMK (`-B1`) vergibt EWF automatisch nach dem Pfad. Man bearbeitet es nicht von Hand, und es ändert sich, wenn der Fühler in einen anderen Pfad wandert. **Deshalb hängt die Verknüpfung Prinzip ↔ Elektro ↔ Kanal nie am BMK-Text, sondern am Gerät.** Fester Anker ist die AKS am Gerät (`L01.TF21`): Sie wird einmal vergeben, bleibt beim Verschieben gleich und steht im `.ewf`. Sie überlebt also auch Änderungen in EWF. Das BMK erscheint im Prinzip nur als verknüpfter Text und wird nachgeführt: Wird aus `-B1` nach dem Verschieben `-B4`, steht im Prinzip `-B4`, und die Verknüpfung bleibt. Hat ein Gerät noch keine AKS, ist der Rückfall Kennzeichen-Datensatz + Fingerabdruck (Symbol, Blatt, Lage), und kloxy.ai bittet um eine AKS.

**In welchem Feld die AKS steht, ist dem Nutzer egal.** Standard ist `sTx1` (Text 1) am Gerät bzw. am Kanal-Symbol, im Firmenprofil umstellbar. Beim Einlesen alter Schemata sucht kloxy.ai das AKS-Muster in allen Textfeldern des Geräts.

**Gespeichert wird im `.ewf` weiterhin ein gewöhnlicher Text**, z.B. im Feld `sTx1`/`sBez` des Kanal-Symbols oder als freier Text. EWF-Kollegen sehen ihn also normal. Die Verknüpfung selbst muss nicht gespeichert werden, weil kloxy.ai sie jederzeit aus Gerät und Verdrahtung neu bestimmt. Im Sidecar steht nur, wo jemand bewusst abweicht.

**Sofort nutzbar, auch für bestehende Schemata ohne Modell (Quick-Win, Stufe C3a):** die Prüfung „Kanaltext passt nicht zum angeschlossenen Gerät“. Sie vergleicht jeden vorhandenen Kanaltext mit dem Gerät, das tatsächlich angeschlossen ist:
- „AI3: Text sagt `L01.TF21.MW01`, angeschlossen ist `L01.TF22`“
- „AI4: gleicher Text wie AI3“
- „DI7: kein Gerät angeschlossen, Text `L01.PU01.BM01`“

Jeder Befund wird mit einem Klick korrigiert (Text aus dem Gerät übernehmen). So werden die Kopierfehler in alten Projekten gefunden, bevor sie auf der Baustelle auffallen.

## 1. Befund: was heute fehlt

| Bereich | Heute | Lücke |
|---|---|---|
| Prinzip-Symbole | Grundbibliotheken HLK-Technik (67), Verfahrenstechnik (301), Hydraulik-Pneumatik (190), Sicherheitstechnik (176) | **Keines davon hat Textplatzhalter, BMK oder Anschlüsse** (0 `sKen`, 0 `sAns`; HLK-Technik nur `sPnt`). EWF setzt sie im Prinzip als Bild-Stempel ohne Kennzeichen |
| Elektro-Symbole | Elektrotechnik 208 von 323 mit `sKen`, `Symbols.ewl` 400 von 1427 | Es fehlen Feldgeräte der HLK mit richtigen Anschlüssen: Fühler 2-/3-/4-Leiter, Stellantrieb 0–10 V / 3-Punkt, Klappenantrieb mit Federrücklauf, EC-Pumpe, Wächter |
| SPS-Symbole | Elektrotechnik `ET/D`: 8 allgemeine Symbole: SPS I/O Modul (`MMod_D`, Hauptgerät mit BMK), SPS Input/Output (`LAbb_inp`/`LAbb_out`, Verweis-Symbol mit `sKen`, `sLge`, `sAns`), I/O-Block | Keine herstellerbezogenen Module (Saia-E/A-Module mit Kanälen und Klemmen). Im Beispielprojekt kommen sie nicht vor. **kloxy.ai kennt `MMod_D`/`LAbb_inp` nicht**: `xref.rs` behandelt nur Spule ↔ Kontakt |
| Artikel | `typ` im Symbol + `TYPES` (`Session::set_device_type`), Artikeldaten, Preisliste, Produkte im Katalog (mit Import aus Excel/BMEcat/ETIM) | Kein Anschlussbild, keine Signalart/Speisung/VA am Artikel, keine Zuordnung Artikel → Elektro-Symbol je Variante, kein „Artikel tauschen“ mit Folgen für Anschlüsse |
| Gerät | Kennzeichen `Ken` mit allen Symbolen (`SYMBOLS`), Geräte-Baum in der linken Spalte | Keine Sicht „ein Gerät, seine Darstellungen, was fehlt noch“. Kein Platzieren aus dem Navigator. Das Prinzip-Symbol gehört zu keinem Gerät |
| Querverweise | Spule ↔ Kontakte (Kontaktspiegel), Unterbrechungspunkte, Sprünge und PDF-Links | Keine Verweise Prinzip ↔ Elektro und Modul ↔ Kanal, keine Verweise über Dateien, Format nicht einstellbar |
| Texte | `sKen`, `sTyp`, `sBez`, `sTx1`, `sBem`, `sLge` im Elektro-Symbol; freie Texte | Keine Beschriftungsvorlagen. Prinzip-Beschriftung nur als freier Text. Texte werden nicht aus Gerät und Artikel nachgeführt. Klemmentexte kommen nur aus dem Symbol, nicht aus dem Artikel |
| Symbol-Editor | – | fehlt (ROADMAP ⬜): Man kann keine fehlenden Symbole anlegen und den Prinzip-Symbolen keine Texte geben |

## 2. Begriffe (wie in professionellen CAD-Systemen)

| Begriff | Bedeutung | In EWF |
|---|---|---|
| **Gerät** (Betriebsmittel) | ein reales Ding mit BMK, z.B. Fühler `=H12+ZL01-B1` | `Ken` |
| **Darstellung** | jede Stelle, an der das Gerät gezeichnet ist: Prinzip-Symbol, Elektro-Hauptsymbol, Teilsymbole (Kontakte), SPS-Kanal, Klemme, Schrank-Ansicht | `Sym` mit gleicher `ken`; Teilsymbole über `sym`/`ref` |
| **Hauptdarstellung** | die Darstellung, die Typ und Artikel trägt (im Elektro das Hauptsymbol) | Symbolart `M…` |
| **Artikel** | was gekauft wird: Hersteller, Typ, technische Daten, Anschlussbild | `typ` + `TYPES` + Artikeldaten |
| **Anschlussbild** | die Klemmen des Artikels mit Bedeutung: Name (G, G0, U / 1, 2), Funktion (Speisung +, Speisung −, Signal, Schirm), Signalart | – (neu, Katalog) |
| **Beschriftungsvorlage** | welche Eigenschaften neben einem Symbol stehen, in welcher Reihenfolge, Schrift und Lage | – (neu, Firmenprofil) |

## 3. Was wir zusätzlich brauchen

### A. Gerät und Darstellungen

| Feature | Inhalt | Prio |
|---|---|---|
| Gerätenavigator ✅ Teil 1 (Liste je AKS, Marken, Filter) | Baum Anlage → Aggregat → Gerät → Darstellungen. Je Gerät der Stand: Prinzip ✓/☐, Elektro ✓/☐, SPS-Kanal ✓/☐, Schrank ✓/☐, Artikel ✓/☐. Filter „nicht platziert“, „ohne Artikel“ | Muss |
| Platzieren aus dem Navigator | Gerät oder Aggregat aufs Blatt ziehen. Es entsteht nur die fehlende Darstellung mit BMK, Typ, Klemmen und Texten | Muss |
| Springen zwischen Darstellungen | Taste oder Kontextmenü „Zur Elektro-Darstellung / zum Prinzip / zum Kanal“ (baut auf `linknav` auf) | Muss |
| Löschen mit Rückfrage | „Nur diese Darstellung“ oder „ganzes Gerät“. Die anderen Darstellungen bleiben, der Navigator zeigt das Loch | Muss |
| Ein Gerät, viele Dateien | Darstellungen in verschiedenen `.ewf` derselben Mappe (Prinzip-Datei, Schrank-Datei) | Muss (mit Mappe E1) |

### B. Artikel mit Anschlussbild

| Feature | Inhalt | Prio |
|---|---|---|
| Artikel erweitern | Signalart (0–10 V, 4–20 mA, Pt1000, Ni1000, NTC, Kontakt, Bus), Speisung (24 V AC/DC, 230 V), Leistung VA, Messbereich, **Anschlussbild**, Elektro-Symbol je Variante, Datenblatt-Link. Werte wenn möglich aus ETIM-Merkmalen (Import gibt es schon) | Muss |
| Zuweisen an jeder Darstellung | Im Prinzip, im Elektro oder im Navigator. Gilt fürs Gerät, sichtbar überall. Auswahl gefiltert nach Aggregattyp/Funktion | Muss |
| Elektro-Symbol aus dem Artikel | Beim Platzieren wählt kloxy.ai das Symbol, das zum Anschlussbild passt (2-/3-/4-Leiter …). Die Klemmentexte (`sAns text`) kommen aus dem Artikel | Muss |
| Artikel tauschen mit Plan | zeigt vorher, was sich ändert (Symbol, Klemmen, Kanal, Speisung, Preis); Drähte an gleichnamigen Klemmen bleiben (wie heute „Symbol tauschen“, `swap.rs`) | Muss |
| EWF-Weg | Typ als `typ`/`TYPES` wie heute, Artikeldaten im EWF-Format bleiben gültig. Das Anschlussbild liegt im Katalog | – |

### C. SPS-Kanäle zeichnen und verknüpfen (ohne Code)

| Feature | Inhalt | Prio |
|---|---|---|
| Module als Artikel | E/A-Module (zuerst Saia) mit Kanalliste: Kanal, Art (DI/DO/AI/AO/UI/UO), mögliche Signalarten, Klemmennummern | Muss |
| Modul-Symbol erzeugen | Aus dem Artikel ein Modul-Symbol mit allen Kanälen und Klemmen erzeugen statt von Hand zeichnen (EWF-Arten `MMod_D` + Kanäle), als `.ews` in der Firmenbibliothek | Soll |
| Kanal zuweisen | am Feldgerät oder am Draht: passende freie Kanäle vorschlagen, Eingangs-/Ausgangssymbol setzen und verknüpfen | Muss |
| Kanalspiegel am Modul | wie der Kontaktspiegel: je Kanal Gerät, Funktion, Blatt/Spalte, frei/Reserve | Muss |
| Prüfungen | Kanal doppelt belegt; Signalart passt nicht (Pt1000 an AI 0–10 V); UI ohne Konfiguration; Gerät mit Signal ohne Kanal; Kanal ohne Gerät; Reserve unter Vorgabe | Muss |
| Kanalbelegungsliste | je AS, als Liste und Listenblatt | Soll |

**Vor dem Bau ist ein Formattest nötig:** Wie EWF `MMod_D` und `LAbb_inp` miteinander verknüpft (wie bei der Spule mit `que`-Plätzen oder anders), steht in keinem Beispiel. Es braucht die Referenzdatei **R9** vom Mac (Abschnitt 5).

### D. Querverweise

| Feature | Inhalt | Prio |
|---|---|---|
| Prinzip ↔ Elektro | beim Prinzip-Symbol „→ 12.3“, beim Elektro-Symbol „Prinzip 100.4“, ein- und ausblendbar | Muss |
| Modul ↔ Kanal | Kanalspiegel am Modul, Verweis am Kanal-Symbol zurück zum Modul (`sLge`) | Muss |
| Gerät ↔ Teilsymbole allgemein | heute nur Spule ↔ Kontakt. Erweitern auf alle Hilfs- und Verweis-Symbole (Motorschutz-Hilfskontakt, Wahlschalter-Kontakte) | Soll |
| Über Dateien | „→ =H12+ZL02/14.3“ zwischen Prinzip- und Schrank-Dateien und zwischen Schränken (Entwicklungsplan E5) | Muss (mit Mappe) |
| Format | einstellbar im Firmenprofil: `/Blatt.Spalte`, `=Anl+Ort/Blatt.Spalte`, mit oder ohne Anlage | Soll |
| Nachführen | beim Verschieben, Umnummerieren von Blättern, Umbenennen. Läuft im Hintergrund wie die Revisionserkennung | Muss |
| Navigation | Klick springt, im PDF verlinkt (Sprünge/PDF-Links baut die parallele Sitzung gerade) | Muss |

### E. Texte und Beschriftung

| Feature | Inhalt | Prio |
|---|---|---|
| **Verknüpfte Texte** | Ein Text kann statt eines festen Werts auf eine Eigenschaft zeigen: AKS, BMK, Bezeichnung, Artikel, Messbereich des eigenen Geräts **oder des angeschlossenen Geräts** (für Kanäle, Klemmen, Kabel). Angezeigt wird der aktuelle Wert, gespeichert als normaler Text. Kopieren und Einfügen nimmt die Verknüpfung mit, nicht den alten Wert (Abschnitt 0a) | Muss |
| Kanaltext aus der Verdrahtung | `Anlage.Aggregat.DP-Kürzel+Nr` (z.B. `L01.TF21.MW01`), Aufbau aus dem AKS-Profil, Partner über das Netz wie in `datapoints.rs` | Muss |
| Prüfung Kanaltexte (auch ohne Modell) | vorhandene Texte gegen das angeschlossene Gerät: falscher Partner, doppelter Text, Kanal ohne Gerät; Korrektur mit einem Klick (Abschnitt 0a) | Muss, Quick-Win |
| Beschriftungsvorlagen | je Symbolklasse (Fühler, Pumpe, Ventil, Antrieb, Modul): welche Eigenschaften (AKS, BMK, Bezeichnung, Artikel, Messbereich, Leistung, DP-Kreise), Reihenfolge, Lage relativ zum Symbol, Textstil. Im Firmenprofil, im Programm pflegbar | Muss |
| Prinzip-Beschriftung | als Textgruppe neben dem Stempel, aus Gerät und Artikel erzeugt und nachgeführt | Muss |
| Elektro-Beschriftung | über die vorhandenen Felder `sKen`/`sTyp`/`sBez`/`sTx1`/`sBem` (EWF-nativ); die Belegung (z.B. `sBez` = Bezeichnung, `sTx1` = AKS) im Firmenprofil | Muss |
| Klemmentexte aus dem Artikel | `sAns text` = Klemmenname des Anschlussbilds | Muss |
| Text bleibt am Symbol | Beim Verschieben des Symbols wandern die Texte mit. Von Hand verschobene Texte merken sich das. „Lage zurücksetzen“ stellt die Vorlage wieder her | Muss |
| Nicht still überschreiben | Wer einen erzeugten Text von Hand ändert, bekommt einen Befund: „ins Gerät übernehmen“ oder „zurücksetzen“ (wie der Abgleich) | Muss |
| Textstile | Schrift, Grösse, Farbe je Textart (BMK, Typ, Verweis, AKS) im Firmenprofil | Soll |
| Mehrsprachig | erzeugte Texte über die vorhandene Übersetzung (`Texte_xx.txt`) | Kann |

### F. Symbole

| Feature | Inhalt | Prio |
|---|---|---|
| Symbol-Inventar | Liste, welche Prinzip-, Elektro- und SPS-Symbole für die 10 Typicals fehlen (Schritt C0) | Muss |
| Symbol-Editor | Grafik zeichnen, Anschlüsse (`sAns`) mit Namen, Textplatzhalter (`sKen`, `sTyp` …), Symbolart (Haupt/Zusatz/Verweis), Kennbuchstabe, Prinzip-Ports (`sPnt` mit Namen). Speichert EWF-`.ews` in einer Firmenbibliothek | Muss |
| HLK-Feldgeräte fürs Elektro | Fühler 2-/3-/4-Leiter, Stellantrieb 0–10 V und 3-Punkt, Klappenantrieb mit Federrücklauf, EC-Pumpe (Freigabe, Sollwert, Störung), Wächter, Zähler mit Impuls/M-Bus | Muss |
| Prinzip-Symbole ergänzen | fehlende HLK-Symbole aus dem Inventar (z.B. WP, Speichervarianten), Ports benannt | Soll |
| Firmenbibliothek | eigene `.ewl` im Firmenordner, neben den Grundbibliotheken, versioniert | Muss |

## 4. EWF-Kompatibilität

| Verknüpfung | Weg | Status |
|---|---|---|
| BMK, Typ, Klemmen, Texte im Elektro | `Ken`, `typ`/`TYPES`, `sAns text`, `sKen`/`sTyp`/`sBez`/`sTx1` | nativ, sicher |
| Prinzip-Symbol ↔ Gerät | Anker ist die **AKS am Gerät**, nie das BMK (das vergibt EWF nach Pfad und es ändert sich beim Verschieben). **Variante A (sicher):** Stempel + AKS-Text, Verknüpfung im Sidecar (wie im Entwicklungsplan, Abschnitt 5). **Variante B (zu testen):** Prinzip-Symbol als Zusatzsymbol (`m…`) mit derselben `ken` wie das Elektro-Gerät. Dann wäre die Verknüpfung EWF-eigen. Risiko: erscheint es doppelt in EWF Listen? → Referenzdatei R10 | A zuerst, B nach R10 |
| SPS-Modul ↔ Kanal | EWF-eigene Arten `MMod_D` und `LAbb_inp`/`LAbb_out` | nativ, Format unbekannt → R9 |
| Querverweistexte Prinzip ↔ Elektro und über Dateien | normale Texte. EWF zeigt sie, führt sie aber nicht nach. kloxy.ai meldet veraltete | sicher |
| Anschlussbild, Beschriftungsvorlagen | Katalog und Firmenprofil | ausserhalb des `.ewf` |

## 5. Stufen

| Stufe | Inhalt | abhängig | Einordnung |
|---|---|---|---|
| **C0 Klären** | Referenzdateien vom Mac: **R9** (SPS-Modul mit 3 Eingängen und 1 Ausgang, verknüpft, gespeichert), **R10** (ein Prinzip-Symbol als Zusatzsymbol eines Elektro-Geräts, dazu EWF Geräte- und Stückliste davon); Symbol-Inventar für die Typicals | – | sofort |
| **C1 Gerät und Navigator** 🟡 Teil 1 ✅ 2026-11-24: Navigator lesend (`msproject::devnav`, `msedit::shell::devnavui`): Reiter Geräte → Ansicht „AKS“ neben „Kennzeichen“, eine Zeile je AKS (Geräte des Stromlaufplans, Textgruppen im Prinzip, angeschlossene Kästen, Artikel, nicht benutzte Aggregate am Ende), vier Marken E/P/K/A (Klick springt hin, fehlendes P setzt ein Prinzip-Symbol mit vorbelegter AKS, fehlendes A führt zum Gerät), Suche, Filter „Ohne Prinzip/Elektro/Kanal/Artikel“, Zähler. Teil 2 ✅ 2026-11-24: Platzieren aus dem Navigator: fehlendes E (auch bei einem Aggregat ohne Gerät, AKS `Anlage.PU001`) setzt die Elektro-Darstellung, das nächste gesetzte Gerät bekommt die AKS in Text 1 (ein Undo-Schritt, verknüpfte Texte folgen). Teil 3 ✅ 2026-11-24: Löschen mit Rückfrage (Rechtsklick auf die Zeile → „Darstellungen löschen …“): Dialog mit „Stromlaufplan: Symbole“ und „Prinzipschema: Textgruppe“ einzeln wählbar (nur diese Darstellung oder ganzes Gerät), I/O-Kästen und Aggregat bleiben, ein Undo-Schritt (`devnav::delete_representations`). Teil 4 ✅ 2026-11-24: Schrank-Marke S (Gerät steht in der Schrank-Liste `CABINET`, also in der Schrank-Ansicht; Klick zeigt die Ansicht, fehlt es und der Ort hat eine Ansicht, setzt der Klick die fehlenden Geräte des Schranks auf die Schiene; Filter „Ohne Schrank“; ohne Ort mit Ansicht blass, nicht gefragt). Teil 5 ✅ 2026-11-24: Aggregat-Baum: die AKS-Ansicht ist nach Anlage gegliedert (`group_by_anlage`, Kopf mit Zahl und „n unvollständig“, einklappbar), jedes Gerät klappt in seine Darstellungen auf (Stromlaufplan, Prinzip, I/O-Kasten, Schrank, Artikel mit Ort und Klick; Fehlendes steht als „fehlt“ und setzt beim Klick die Darstellung). Offen: Klemmen/Typ aus dem Artikel beim Setzen, Schrank-Marke, Anlage → Aggregat-Baum | Gerätenavigator mit Darstellungen, Platzieren aus dem Navigator, Springen, Löschen mit Rückfrage; zuerst in einer `.ewf`, mit der Mappe dann über Dateien | – (über Dateien: E1) | parallel zu E1 |
| **C2 Artikel mit Anschlussbild** 🟡 Teil 1 ✅ 2026-11-24: Katalogprodukt hat ein Anschlussbild (`mscatalog::Connection`: Signal, Speisung, VA, Messbereich, Elektro-Symbol, Anschlüsse in Pin-Reihenfolge; im Produkt-Dialog des Katalogs, Prüfung auf doppelte/leere Anschlüsse); `msproject::articleconn::apply` trägt den Typ ein und beschriftet die Pins am Gerät mit den Anschlüssen (meldet, wenn das Symbol andere Pinzahl hat); Zuweisen im Navigator (Marke A → „Artikel zuweisen“, gefiltert nach Aggregattyp, Vorschau Pin → Anschluss) und in den Eigenschaften (Artikeltyp wählen setzt auch die Klemmen). Teil 2 ✅ 2026-11-24: Symbol aus dem Artikel beim Setzen: hat das Aggregat ein Katalogprodukt (`product_id`) mit Symbol im Anschlussbild, wählt die Marke E dieses Symbol selbst (ein Klick ins Blatt setzt es mit AKS, Artikel und Pin-Bezeichnungen, dann wieder Auswahlwerkzeug); ohne Symbol im Artikel bleibt es beim Wählen von Hand mit Hinweis. Teil 3 ✅ 2026-11-24: Produkt nachträglich zuweisen: Rechtsklick auf die Zeile oder Zeile „Produkt“ im aufgeklappten Gerät → „Produkt zuweisen …“ (Liste nach Aggregattyp, Suche; Häkchen „Artikel auch an den Geräten eintragen“; „Produkt entfernen“), ein Undo-Schritt über `plant_edit`. Teil 4 ✅ 2026-11-24: Artikel tauschen mit Vorher/Nachher: Marke A bei einem Gerät mit Artikel öffnet „Artikel tauschen“ (`articleconn::plan`: Artikel, Signal, Speisung, Leistung, Messbereich, Preis, Pin-Bezeichnungen, Symbol; Warnungen bei anderer Pinzahl, anderem Signal mit angeschlossenem Kanal, anderer Speisung); Häkchen „Symbol tauschen“ (über `swap_symbol`, nur gleiche Gruppe) und „Produkt auch beim Aggregat eintragen“; ein Undo-Schritt. Teil 5 ✅ 2026-11-24: Zuweisen am Prinzip-Symbol: Prüfen → Texte → „Produkt zuweisen …“ (bei einem beschrifteten Prinzip-Symbol) und Zeile „Produkt“ im Dialog „Symbol beschriften“ (Wählen …) öffnen den Produkt-Dialog des Aggregats; die Textgruppe zeigt den Artikel des Produkts (`artikel.hersteller`, `artikel.bezeichnung`, `typ`, `artikel.signal/speisung/va/messbereich`, technische Daten) auch ohne elektrisches Gerät, ein am Gerät getippter Artikel geht vor. Teil 6 ✅ 2026-11-24: ETIM: BMEcat einlesen (Katalog-Reiter, Symbol neben „Produktliste einlesen“; BMEcat 1.2 und 2005, nur ETIM-Merkmale; `mscatalog::etim::parse_bmecat`), Produkt speichert ETIM-Klasse und Merkmale (`Product.features`), die firmeneigene ETIM-Zuordnung (`Katalog/etim-zuordnung.json`, Dialog „ETIM-Zuordnung“: Klasse, Merkmal EF…, Ziel Signal/Speisung/VA/Messbereich von-bis/Datum des Typs, Werte-Übersetzung EV… → Text, Einheit) füllt das Anschlussbild beim Import und per „Aus ETIM vorbelegen“ im Produkt-Dialog; UN/ECE-Einheiten (`CEL` → °C). **Nichts ist fest eingebaut**: Merkmalsnummern sind je Klasse und ETIM-Version verschieden und ohne ETIM-Wörterbuch nicht überprüfbar. Offen: ETIM-Wörterbuch einlesen (Merkmalsnamen und Wertecodes statt EF…/EV…), Symbol nach Pinzahl/Signal vorschlagen, wenn der Artikel keins nennt, Preis-Folge in Listen, Tauschen mehrerer Geräte mit Plan (Vorher/Nachher), ETIM-Merkmale für Signal/Speisung, Anschlüsse aus der Zeichnung ablesen, Zuweisen im Prinzip | Katalogprodukte um Signal, Speisung, VA, Anschlussbild und Symbolzuordnung erweitern (ETIM-Merkmale nutzen), Zuweisen an jeder Darstellung, Elektro-Symbol und Klemmentexte aus dem Artikel, Artikel tauschen mit Plan | C1 | vor E2 (VA-Bilanz, DP-Signal) |
| **C3a Prüfung Kanaltexte** ✅ 2026-11-24 (`msformat::session::chantext`, Ansicht „Kanaltexte“ im Reiter Prüfen) | Befund „Kanaltext passt nicht zum angeschlossenen Gerät / doppelt / ohne Gerät“ für bestehende Schemata, mit Korrektur per Klick; braucht nur Netze und das AKS-Muster des Profils, kein Modell | – | sofort, Quick-Win |
| **E4-Prinzipschema, Stand 2026-11-24 (zwei Sitzungen)** ✅ Blattart (Wahl + Erkennung, Netze/Prüfung/Listen lassen Prinzipblätter aus), ✅ Medientabelle der Firma (`Medien.json`, Dialog), ✅ Rohrnetz aus dem Blatt mit Plausibilitätsprüfung (`msproject::pgraph`), ✅ Rohr-/Medienwerkzeug mit Einrasten an Ports und Symbolreiter (andere Sitzung). ✅ Datenpunkt-Kreise aus dem Modell (`msproject::dpmarks`, nachgeführt, ein-/ausblendbar). ✅ Fliesspfeile und Medien-Kürzel (andere Sitzung) mit Richtung im Rohrnetz, ✅ Typicals „Heizgruppe gemischt“, „Lüftungsgerät Zu-/Abluft mit WRG“, „Kessel mit Pufferspeicher“, ✅ Textgruppe beim Setzen ohne Dialog (Platzhalter) und Verweis Prinzip ↔ Elektro. Offen: weitere Typicals, Zuordnung Strang ↔ Aggregat, Typicals, Ziehen aus dem Katalog, HMI | Prinzipschema | – | – |
| **C3 Texte und Beschriftung** 🟡 Teil 1 ✅ 2026-11-24: Kanaltexte führen sich nach Bearbeiten selbst nach (kopierter/neu verdrahteter Kasten, geänderte Geräte-AKS, neuer Kasten ohne Text), alte Fehler und Getipptes bleiben, AKS-Umbenennung am Gerät zieht freie Texte (Prinzip-Beschriftung) mit; `ChanBaseline`, `aks_text_fixes`, `App::chan_follow`. Teil 2 ✅ 2026-11-24: Beschriftungsvorlagen (`msproject::labels`, im Firmenprofil, Dialog „Vorlagen …“ in Prüfen → Texte): je Symbolart Text pro freiem Feld (sBez, sTx2–4, sBem) mit Platzhaltern; neu gesetzte Geräte bekommen die Texte sofort, generierte Texte folgen, Getipptes bleibt; „Symbol ohne Feld“ zeigt, welche Symbole ein Feld brauchen (C6). Offen: Lage/Textstile der Texte, Prinzip-Stempel-Verknüpfung (E4) | verknüpfte Texte (eigene und angeschlossene Eigenschaften, Kopieren nimmt die Verknüpfung mit), AKS einmal eingeben und überall zeigen, Beschriftungsvorlagen, Prinzip-Textgruppe, Elektro-Textbelegung, Texte am Symbol, Befund bei Handänderung, Textstile | C1, C2 | mit E2 |
| **C4 Querverweise** | Prinzip ↔ Elektro, Teilsymbole allgemein, Format, Nachführen, über Dateien | C1, C3 (über Dateien: E1) | mit E4 |
| **C5 SPS-Kanäle** → ersetzt durch [sps-plan.md](sps-plan.md) (2026-11-27, Etappen S0–S8, eigene Symbole aus Herstellerdaten, R9 nicht mehr nötig) | Module als Artikel (Saia zuerst), Kanal zuweisen, Kanalspiegel, Prüfungen, Kanalbelegungsliste; Modul-Symbol erzeugen | C0 (R9), C2 | vor E2-Abschluss (DP-Liste mit Kanal) |
| **C6 Symbole** 🟡 Teil 1 ✅ 2026-11-24: Firmenbibliothek „Firma HLK“ (`msformat::symwrite` schreibt `.ews`/`.ewl` im EWF-Format, `msproject::fieldsymbols`): Fühler passiv/aktiv, Messumformer, Wächter, Stellantrieb stetig/3-Punkt, Klappenantrieb, I/O-Kasten mit 2 Textzeilen, alle mit BMK, AKS, Bezeichnung, Typ, Text 2, Bemerkung, Ort; Knopf „Firmensymbole anlegen“. In echtem EWF ungeprüft. Teil 2 ✅ 2026-11-24: Symbol-Editor v1 (`panels/symeditor.rs`): bestehendes Symbol öffnen (gewähltes Gerät, Befund „Symbol ohne Feld“), Felder und Anschlüsse ergänzen/verschieben/benennen mit Vorschau, als Firmensymbol speichern (`symwrite::spec_from_file`, `save_symbol`, Grafik unverändert übernommen). Teil 3 ✅ 2026-11-24: Grafik zeichnen (`msformat::symdraw`: Zeichnung als Formen, Stil aufgelöst; Werkzeuge Linie/Rechteck/Oval/Text, Ziehen, Griffe, Umschalt-Hilfen, Rückgängig/Wiederholen, Entf). Ob EWF die Symbole öffnet, ist ungeprüft. Teil 4 ✅ 2026-11-24: Prinzip-Symbole (`msproject::principle`, Gruppe P der Firmenbibliothek: Pumpe, Absperrarmatur, Rückschlagventil, Strangregulierventil, Regelventil 2-Weg, Dreiwegventil, Ausdehnungsgefäss, Luftklappe), `sPnt` im Symbol-Format, Port-Namen in `Symbole/ports.json` (`msproject::ports`), „Rohranschlüsse“ im Symbol-Editor, Inventar `symbol-inventar.md` (`git show 88c0f246:docs/symbol-inventar.md`). Teil 5 ✅ 2026-11-24: die sechs fehlenden Symbole (Doppelpumpe, Sicherheitsventil, Wärmepumpe, Brandschutzklappe, WRG Platte und Rotor, CO₂-Fühler), jetzt 15 Prinzip-Symbole. Offen: Platzierung als Stempel oder Gerät (R10); Bögen/Polygone zeichnen; nächste Wunschliste (Kältemaschine, Rückkühler, Zähler, Befeuchter). **Textgruppe am Prinzip-Symbol ✅ 2026-11-24** (`msproject::princlabel`, siehe ROADMAP): AKS, Bezeichnung, BMK, Artikel aus Aggregat und Gerät, bleibt am Symbol und aktuell. Vorlagen-Editor ✅ 2026-11-24 (Zeilen, Lage, Geltung je Vorlage, im Firmenprofil). Beschriften beim Setzen ✅ 2026-11-24 (Dialog nach dem Platzieren, abschaltbar). Noch offen dazu: Stempel-Symbole, Beschriftung aus dem Gerätenavigator | Symbol-Editor, HLK-Feldgeräte-Symbole, fehlende Prinzip-Symbole, Firmenbibliothek | C0 (Inventar) | früh beginnen, C2/C5 brauchen die Symbole |

Reihenfolge: **C3a zuerst** (bringt sofort Nutzen in laufenden Projekten), dann für den Fühler-Ablauf aus Abschnitt 0 **C0 → C6 (Fühler-Symbole) → C1 → C2 → C3 → C5 → C4.** Nach C3 funktionieren die Schritte 1–4, nach C5 Schritt 5, nach C4 Schritt 6.

## 6. Testfälle

- Fühler-Ablauf aus Abschnitt 0 komplett: ein Gerät, drei Darstellungen, eine DP-Zeile mit Kanal, alle Querverweise stimmen. Speichern, in EWF-Korpus-Prüfung byte-genau lesbar.
- Artikel aktiv 0–10 V → passiv Pt1000: Plan zeigt Symbolwechsel, Klemmen, Kanal-Befund und VA-Änderung. Nach dem Übernehmen hängen die Drähte an den gleichnamigen Klemmen noch.
- Elektro-Darstellung löschen („nur diese Darstellung“): Gerät bleibt, Navigator zeigt Elektro ☐, Querverweis im Prinzip wird als veraltet gemeldet.
- Prinzip-Blatt verschieben (neue Blattnummer): alle Verweise „Prinzip 100.4“ werden „Prinzip 101.4“.
- Kanal AI3 zweimal zuweisen: zweiter Versuch wird abgelehnt mit Hinweis auf das belegte Gerät.
- Einen I/O-Kasten mit `L01.TF21.MW01` viermal kopieren und an TF22, TF23, TF24 anschliessen: Die Texte lauten `L01.TF22.MW01` … `L01.TF24.MW01`. In einem bestehenden Schema mit vier gleichen Texten meldet C3a drei Befunde.
- Fühler im Stromlaufplan in einen anderen Pfad verschieben: Das BMK wird von `-B1` zu `-B4`. Die Verknüpfung zum Prinzip und zum Kanal bleibt, und im Prinzip steht jetzt `-B4`.
- AKS des Fühlers im Stromlaufplan von `L01.TF21` auf `L01.TF25` ändern: Prinzip-Beschriftung und Kanaltext ändern sich mit, in einem Rückgängig-Schritt.
- Erzeugten Text von Hand ändern: Befund „ins Gerät übernehmen / zurücksetzen“, nichts wird still überschrieben.
- Neues Symbol im Symbol-Editor: in EWF als `.ews` lesbar (Mac-Test), in kloxy.ai mit Anschlüssen und Textplatzhaltern nutzbar.

## 7. Offene Fragen an den Nutzer

1. **Prinzip-Symbol:** Reicht der sichere Weg (Stempel + Verknüpfung im Sidecar), oder sollen wir Variante B prüfen (Prinzip-Symbol als Teil desselben EWF-Geräts)? Dafür bräuchten wir eine Testdatei vom Mac.
2. **Kannst du auf einem Mac die Referenzdateien R9 und R10 anlegen?** (je ein kleines Projekt, Anleitung schreibe ich)
3. **Welche Saia-Module** brauchst du am häufigsten (z.B. PCD3 E/A-Module, PCD7)? Die nehmen wir als erste Modul-Artikel.
4. **Querverweis-Format:** Wie sollen Verweise bei euch aussehen (`/12.3`, `12.3`, `=H12+ZL01/12.3`)?
5. **Welche Symbole fehlen dir am meisten?** Eine kurze Liste genügt, den Rest erhebt das Inventar.
6. AKS-Feld: **beantwortet, egal.** Standard `sTx1`, im Firmenprofil umstellbar; beim Einlesen wird das AKS-Muster in allen Feldern gesucht.
7. **Datenpunkt-Kürzel deines AKS:** `MW` = Messwert ist klar. Welche weiteren nutzt ihr (z.B. `BM` Betriebsmeldung, `SM` Störmeldung, `SB` Schaltbefehl, `SW` Stellwert)? Die kommen als Standard ins AKS-Profil.
