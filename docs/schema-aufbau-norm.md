# Schema-Aufbau nach Norm (Elektro und HLKS)

Arbeitsgrundlage für die Strukturfunktionen von kloxy.ai. **[Q]** = mit Quelle belegt, **[P]** = übliche Praxis bzw. Einschätzung. Die Normtexte (IEC 81346, 61082, 61355) sind kostenpflichtig; die Angaben stammen aus Sekundärquellen (Liste unten).

## Referenzkennzeichnung (IEC/EN 81346)

| Zeichen | Bedeutung | Beispiel |
|---|---|---|
| `=` | Funktion / Anlage | `=H12` |
| `+` | Ort (Schrank, Feld) | `+SGK01` |
| `++` | übergeordneter Ort (Gebäude, Etage) | `++B1.E2` |
| `-` | Gerät | `-QA1` |
| `:` | Anschluss | `-K1:13` |
| `&` | Dokumentart (IEC 61355) | `&EFS` |

- Im Schema steht meist nur `-M1`. Anlage und Ort kommen von der Seite. In EWF sind das `PAGES anl/ort`; das Geräte-Kennzeichen zeigt `=`/`+` nur, wenn es von der Seite abweicht.
- **CH-Praxis [Q]** (UZH, Kanton Bern): Das BMK ist an die Seite gebunden, z.B. `120M1` = Seite 120, Motor 1. Dasselbe BMK steht im HLK-Prinzipschema.

### Kennbuchstaben alt/neu (Auswahl)

| Gerät | DIN 40719 | 81346-2:2009 |
|---|---|---|
| Leistungsschütz | K | QA |
| Hilfsschütz/Relais | K | KF |
| Motorschutzschalter | Q | FC |
| LS/Sicherung | F | FC |
| Hauptschalter | Q | QB |
| Motor | M | MA |
| Magnetventil | Y | MB |
| Taster/Schalter | S | SF (2020: SJ) |
| Leuchtmelder | H | PF |
| Fühler/Wächter | B | BT/BP/BG |
| Klemme | X | XD |
| Kabel | W | WD |

In CH-HLK-Schemas sind die Einzelbuchstaben (K, F, Q, M, B, X) weiter üblich → Profil wählbar machen (offen).

## HLKS / Gebäudeautomation (AKS, Basis VDI 3814) [Q]

- **Gewerk-Buchstabe + Nummer = Anlage:**

  | Buchstabe | Gewerk |
  |---|---|
  | H | Heizung |
  | L | Lüftung/Klima |
  | K | Kälte |
  | S | Sanitär |
  | E | Elektro |
  | G | GA/SGK |
  | R | Raum |
  | Z | Zone Luft |
  | C | Zone Wärme/Kälte |
  | A | Sicherheit |
  | J | Transport |

  Beispiel: `H12`; arealübergreifende Anlagen ab 900.
- **Aggregat-Codes** (2 Buchstaben + 3 Ziffern, z.B. `PU001`):

  | Code | Aggregat | Code | Aggregat |
  |---|---|---|---|
  | PU | Pumpe | VE | Ventilator |
  | KL | Klappe | RV | Regelventil |
  | FU | Frequenzumrichter | BK | Brandschutzklappe |
  | TF | Temperaturfühler | TW | Temperaturwächter |
  | DD | Druckdifferenzfühler | DW | Druckdifferenzwächter |
  | FS | Frostschutz | FI | Filterüberwachung |
  | VR | Volumenstromregler | RW | Rotations-WRG |
  | WZ | Wärmezähler | HS | Handschalter |
  | RS | Revisionsschalter | LA | Signallampe |

  Die Zuordnung wurde aus einer PDF-Tabelle rekonstruiert. Vor dem verbindlichen Einsatz gegen das Original prüfen.
- **Datenpunkt-Funktionen:**

  | Code | Funktion | Code | Funktion |
  |---|---|---|---|
  | A | Alarm | B | Betrieb |
  | R | Rückmeldung | S | Schalten |
  | X | Messwert | Y | Stellen |
  | W | Sollwert | Z | Zähler |
  | T | Trend | U | Zeitprogramm |

### Blattfolge eines HLK-/MSRL-Schranks (UZH-Pflichtenheft) [Q]

1. Titelblatt
2. Anlagenliste
3. Inhaltsverzeichnis
4. Änderungsnachweis
5. Allgemeine Hinweise
6. Verdrahtungsrichtlinie
7. Symbolübersicht Elektro und HLK
8. **SGK-Allgemeinteil:**
   - Einspeisung mit Leistung und Herkunft
   - Überspannungsschutz, Steckdose, Leuchte
   - Steuerspannungen 230 V AC, 24 V AC und 24 V DC
   - SPS-Übersicht
   - Netzwerk
   - Bus
9. **Pro Anlage:** Prinzipschema mit BMK, danach das Elektroschema. Darin [P]:
   - Leistungsteil
   - Steuerung (Hand-0-Auto, Revision, Sicherheitskette)
   - DDC-E/A nach DI/DO/AI/AO
   - Bus-Teilnehmer
10. Apparateliste, Kabelliste, Klemmenplan

Ein Feldgerät bzw. Aggregat steht möglichst auf **einer** Seite. Seitennummern vergibt man pro Anlage als Block, z.B. 100–199 [P].

## Stromlaufplan (IEC 61082-1)

- Das Blatt ist in nummerierte Spalten (Pfade) geteilt, optional mit Zeilen A–F.
- Querverweis `Seite.Spalte`, z.B. `-K1/12.3`. Unter der Spule steht der Kontaktspiegel.
- Unterbrechungsstellen: Gleicher Name heisst verbunden. Der Verweis zeigt auf das vorige bzw. nächste Vorkommen.
- Aderfarben (EN 60204-1):
  - Hauptstrom: schwarz
  - Steuerung AC: rot
  - Steuerung DC: blau
  - Fremdspannung: orange
  - PE: grün-gelb
- Leiterfarben (IEC 60445, in kloxy für „Schema einschalten“): L1 braun, L2 schwarz, L3 grau, N blau.
- Dokumentarten (DCC):

  | Code | Dokument |
  |---|---|
  | &BAA | Deckblatt |
  | &BAB | Inhaltsverzeichnis |
  | &EFS | Stromlaufplan |
  | &EPC | Stückliste |
  | &EM.. | Verbindungsdokumente |
  | &EL.. | Aufbau |

## Prüfregeln (Vorbild: EPLAN-Prüfläufe)

| Regel | in kloxy |
|---|---|
| Anschluss nicht verbunden / offenes Ende | ✅ |
| Abzweig ohne Verbindungspunkt (in EWF nicht verbunden) | ✅ |
| Überbrückter Kontakt / Kurzschluss | ✅ |
| Leitungen übereinander | ✅ |
| Unterbrechungsstelle ohne Gegenstück | ✅ |
| Verschiedene Potentiale verbunden (L1 mit N) | ⬜ |
| Doppelte Anschlussbezeichnung am Gerät | ⬜ |
| Doppeltes BMK, Kontakt ohne Spule, mehr Kontakte als der Artikel hat | teilweise (Projektprüfung) |
| DDC-Kanal doppelt belegt | ⬜ |

## Tastenkürzel (EPLAN zum Vergleich) [Q]

| EPLAN | Funktion | kloxy |
|---|---|---|
| Ctrl+R | Drehen | Strg+R (nur Grafik) |
| PgUp/PgDn | Blatt zurück/vor | gleich |
| F, Ctrl+Klick | Gegenstück | Doppelklick, Strg+Klick, J |
| L / T / R | Linie / Text / Rechteck | gleich |
| Ctrl+Shift+P | Projekt prüfen | gleich (Verbindungen prüfen) |
| Ctrl+E | Auswertungen | Strg+E (PDF-Export) |

## Quellen

- Kanton Bern, AKS GA/HLKSE (2024): https://www.bvd.be.ch/content/dam/bvd/dokumente/de/agg/5_downloads-links/nachhaltig-bauen-und-bewirtschaften/anlagen_und_adressierungskennzeichnungssystem_aw.pdf
- UZH, GA-Pflichtenheft V2024-1: https://ib.uzh.ch/dam/jcr:27cef2ea-5d55-4d10-b854-3ecc740804c9/Richtlinie%20GA-Pflichtenheft%20UZH%20V%202024-1.pdf
- UZH, GA-Kennzeichnungskonzept V2024-1: https://ib.uzh.ch/dam/jcr:78bb1fdd-9c97-41c0-828f-a5471d45d51f/Richtlinie%20GA-Kennzeichnungskonzept%20UZH%20V%202024-1.pdf
- K+S, BMK in EPLAN: https://www.kpluss.com/.downloads/suppliers/e-022-de-betriebsmittelkennzeichen-eplan.pdf
- IHK/PAL, IEC 81346-2:2020 und :2009 (Referenzkennzeichnung in Prüfungen)
- Wikipedia: DIN 40719-2, EN IEC 81346
- ProfiCAD, Querverweise nach EN 61082-1: https://www.proficad.com/help/de/cross-references.htm
- EPLAN Hilfe, Tastaturbefehle und Prüfmeldungen: https://eplan.help
- QElectroTech, Nummerierung: https://download.qelectrotech.org/qet/manual_0.7/build/project/properties/numbering_prop.html
