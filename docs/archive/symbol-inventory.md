---
status: archived
summary: Symbol inventory against the first typicals, generated once from the third-party libraries.
---

# Symbol-Inventar: was die ersten Typicals brauchen

Stand: 2026-11-24 (nach den sechs ergänzten Symbolen). Teil von [cad-kern-plan.md](cad-kern-plan.md), Stufe C6.
Erzeugt mit `kloxy-rs/tools/symbol-inventar.py` (liest alle Bibliotheken unter `MacSchema_Data/Bibliotheken`, 1400 Symbole in 9 Bibliotheken) gegen die Wunschliste der ersten Typicals (Heizgruppe, Pumpengruppe, Lüftung Zu/Ab mit WRG, WW-Ladung, Allgemein). Die Suche geht über die Symbolnamen. Ein Treffer heisst nur „es gibt ein Symbol dieses Namens“, nicht „es passt“.

**Lesehilfe:** `sPnt` = Rohr-/Kanalanschlusspunkt, `sAns` = elektrischer Anschluss, `BMK` = hat ein Kennzeichenfeld. „nur Grafik ohne Felder“ heisst: kein BMK-, Text- oder Bezeichnungsfeld. Das gilt für fast alle Prinzip-Symbole (HLK-Technik `KT…`, Hydraulik/Fluid `FT…`, Verfahrenstechnik `VT…`). Die Texte (AKS, Bezeichnung, Artikel) kommen deshalb nicht aus dem Symbol, sondern als Textgruppe neben dem gesetzten Symbol (Plan E4).

## Ergebnis in Kürze

- **Fehlt jetzt nichts mehr aus der Wunschliste der ersten Typicals.** Als Prinzip-Symbole fehlten zuletzt Doppelpumpe, Sicherheitsventil, Wärmepumpe, Brandschutzklappe, Wärmerückgewinnung (Platten, Rotor) und der CO₂-Fühler. Sie sind jetzt in der Firmenbibliothek. Was darüber hinaus gebraucht wird (Kältemaschine mit Rückkühler, Befeuchter mit Anschlussnamen, Zähler als Prinzip-Symbol), zeigt die nächste Wunschliste.
- **Firmenbibliothek „Firma HLK“, Gruppe P, 15 Symbole** (mit benannten Anschlusspunkten): Pumpe (Saug, Druck), Absperrarmatur, Rückschlagventil, Strangregulierventil, Regelventil 2-Weg, Dreiwegventil (A, B, AB), Ausdehnungsgefäss, Luftklappe, Doppelpumpe, Sicherheitsventil (Eintritt, Austritt), Wärmepumpe (Quelle Ein/Aus, Vorlauf, Rücklauf), Brandschutzklappe, Wärmerückgewinnung als Plattentauscher und als Rotor (Aussenluft, Zuluft, Abluft, Fortluft), CO₂-Fühler (Messstelle). Strangregulierventil und Ausdehnungsgefäss gab es vorher nirgends.
- **Rohr-Anschlusspunkte haben nur die HLK-Symbole `KT…`** (Ventile, Erhitzer, Kühler, Ventilatoren, Wärmetauscher, Speicher, Fühler als Messstelle). Die Symbole der Gruppen `FT…` und `VT…` (Pumpe, Absperrarmatur, Filter, Manometer …) haben keine Anschlusspunkte und lassen sich im Symbol-Editor nachrüsten („Rohranschlüsse“).
- **Namen der Anschlusspunkte** stehen in `<Firmenordner>/Symbole/ports.json`, nicht im Symbol (das Format hat dafür kein Feld). Mitgeliefert sind sie für die Firmensymbole und „Messstelle“ für die HLK-Fühler `KTB001`–`KTB009`. Für EWF Ventile, Erhitzer usw. werden keine Namen geraten, die vergibt man im Symbol-Editor.
- **Elektro-Seite:** Fühler, Wächter, SPS-Kästen und Antriebe sind vorhanden. Die Firmensymbole `FHB…`/`FHM…`/`FHD…` ergänzen die Felder, die ihnen fehlten.

## Tabellen

### Rohrnetz

| Gebraucht | Grundbibliotheken | Firmenbibliothek | Befund |
|---|---|---|---|
| Pumpe | KTM003 Pumpe (1 sPnt), FTM003 Hydro-Konstantpumpe, VTO001 Pumpe allg. … (+9) | FHP001 | in der Firmenbibliothek (zusätzlich EWF) |
| Doppelpumpe | – | FHP009 | in der Firmenbibliothek |
| Absperrarmatur | VTI001 Absperrarmatur allg., VTI003 Absperrarmatur links, VTI004 Absperrarmatur rechts … (+7) | FHP002 | in der Firmenbibliothek (zusätzlich EWF) |
| Rückschlagventil | VTI015 Rückschlagarmatur allg. | FHP003 | in der Firmenbibliothek (zusätzlich EWF) |
| Strangregulierventil | – | FHP004 | in der Firmenbibliothek |
| Durchgangsventil mit Antrieb | KTY001 Durchgangsventil (2 sPnt) | FHP005 | in der Firmenbibliothek (zusätzlich EWF) |
| Dreiwegventil mit Antrieb | KTY003 Dreiwegventil (3 sPnt) | FHP006 | in der Firmenbibliothek (zusätzlich EWF) |
| Schmutzfänger | KTE008 Luftfilter (2 sPnt), KTE010 Rollbandfilter (2 sPnt), FTF001 Filter, Saugkorb (2 sPnt) … (+21) | – | vorhanden, nur Grafik ohne Felder |
| Sicherheitsventil | – | FHP010 | in der Firmenbibliothek |
| Ausdehnungsgefäss | – | FHP007 | in der Firmenbibliothek |
| Wärmetauscher | KTD007 Speicher mit Wärmetauscher (2 sPnt), KTD008 Wärmetauscher (2 sPnt), VTW002 Spiral-Wärmetauscher … (+4) | – | vorhanden, nur Grafik ohne Felder |
| Speicher | EIE002 Speicherheizgerät, EIE003 Speicherheizgerät m. Lüfter, KTD005 Heizkessel mit Speicher … (+4) | – | vorhanden, nur Grafik ohne Felder |
| Heizkessel | KTD003 Heizkessel mit Gebläse, KTD004 Heizkessel mit Brenner, KTD005 Heizkessel mit Speicher … (+1) | – | vorhanden, nur Grafik ohne Felder |
| Wärmepumpe | – | FHP011 | in der Firmenbibliothek |
| Kältemaschine / Verdichter | KTL003 Kompressor (2 sPnt), FTM007 Kompressor, VTU001 Verdichter allg. … (+9) | – | vorhanden, nur Grafik ohne Felder |
| Manometer | FTU001 Manometer | – | vorhanden, nur Grafik ohne Felder |
| Thermometer | FTU002 Thermometer | – | vorhanden, nur Grafik ohne Felder |
| Wärmemengenzähler | EIP002 Zähler (1 sPnt), ETP003 Impulszähler (2 sAns, BMK), ETP004 Stundenzähler (2 sAns, BMK) … (+3) | – | vorhanden |

### Luft

| Gebraucht | Grundbibliotheken | Firmenbibliothek | Befund |
|---|---|---|---|
| Luftklappe | ETY005 Klappenantrieb (3 sAns, BMK), KTZ001 Luftklappe (3 sPnt), VTI011 Klappe allg. … (+1) | FHP008 | in der Firmenbibliothek (zusätzlich EWF) |
| Brandschutzklappe | – | FHP012 | in der Firmenbibliothek |
| Ventilator | KTL001 Ventilator (2 sPnt), KTL002 Axialventilator (2 sPnt), VTU021 Ventilator allg. … (+2) | – | vorhanden, nur Grafik ohne Felder |
| Luftfilter | KTE008 Luftfilter (2 sPnt) | – | vorhanden, nur Grafik ohne Felder |
| Lufterhitzer | KTE001 Lufterhitzer (2 sPnt), KTE002 Elektrolufterhitzer (2 sPnt) | – | vorhanden, nur Grafik ohne Felder |
| Luftkühler | KTE003 Luftkühler (2 sPnt) | – | vorhanden, nur Grafik ohne Felder |
| Wärmerückgewinnung (Platten, Rotor) | – | FHP013, FHP014 | in der Firmenbibliothek |
| Befeuchter | KTE004 Dampfbefeuchter (3 sPnt), KTE005 Mattenbefeuchter (3 sPnt) | – | vorhanden, nur Grafik ohne Felder |
| Schalldämpfer | FTU009 Schalldämpfer (1 sPnt), FTU010 Schalldämpfer, Filter (1 sPnt), FTV002 Ejektor mit Schalldämpfer (2 sPnt) … (+1) | – | vorhanden, nur Grafik ohne Felder |

### Fühler/Geber

| Gebraucht | Grundbibliotheken | Firmenbibliothek | Befund |
|---|---|---|---|
| Temperaturfühler | ETN002 Fühler (2 sAns, BMK), ETR016 Fühler NTC (2 sAns, BMK), ETR018 Fühler PT100 (3 sAns, BMK) … (+6) | – | vorhanden |
| Feuchtefühler | KTB004 Feuchtefühler (1 sPnt) | – | vorhanden, nur Grafik ohne Felder |
| Druckfühler / Druckschalter | ETB003 Druckschalter (2 sAns, BMK), ETB019 Pressostat extern (2 sAns, BMK), KTB008 Pressostat (1 sPnt) … (+2) | – | vorhanden |
| Differenzdruck | KTB009 Diff. Druck Pressostat (1 sPnt) | – | vorhanden, nur Grafik ohne Felder |
| Durchflussmessung | FTS003 Durchfluss einstellbar (2 sPnt) | – | vorhanden, nur Grafik ohne Felder |
| CO2 / Luftqualität | – | FHP015 | in der Firmenbibliothek |
| Frostschutzthermostat | ETN003 Frostwächter (6 sAns, BMK), KT6005 Frost | – | vorhanden |

### Antriebe

| Gebraucht | Grundbibliotheken | Firmenbibliothek | Befund |
|---|---|---|---|
| Stellantrieb | ETA001 Handantrieb allgemein, ETA002 Handantrieb durch Drücken, ETA003 Handantrieb durch Ziehen … (+13) | – | vorhanden |

### SPS

| Gebraucht | Grundbibliotheken | Firmenbibliothek | Befund |
|---|---|---|---|
| SPS-Modul / Kanal | ETD001 SPS Input (1 sAns, BMK), ETD002 SPS Output (1 sAns, BMK), ETD008 SPS I/O Modul (BMK) … (+4) | – | vorhanden |

<!-- 1400 Symbole in 9 Bibliotheken -->
