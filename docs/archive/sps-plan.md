---
status: archived
summary: PLC hardware: configure, draw and assign (Saia first), including the switch to native EWF kinds; stages 1-6 done.
---

# kloxy.ai: SPS-Hardware konfigurieren, zeichnen und belegen

Saia PCD zuerst, dann Beckhoff, Siemens und weitere. Symbole und Klemmen genau nach Hersteller und Modell.

Status: 2026-11-27, Version 1.1. Saia-Daten, Kern, Prüfungen und Reiter gebaut (Abschnitt 14). Zeichnen (S4) wartet auf die Wahl des Stils A/B/C.
Bezug: Dieser Plan ersetzt und vertieft Stufe **C5 „SPS-Kanäle“** in [cad-kern-plan.md](cad-kern-plan.md). Er baut auf dem Datenpunktmodell in [entwicklungsplan-ga-engineering.md](entwicklungsplan-ga-engineering.md) auf (E1 DP-Klasse, E3 Typicals, E5 AS mit Kanalvorschlag), auf dem Firmenstandard und dem Feldabgang in [firmenstandard-builder-plan.md](firmenstandard-builder-plan.md) und auf den Regeln in [eigenstaendig-durchgaengig-plan.md](eigenstaendig-durchgaengig-plan.md) (eigene Symbole, Kennzeichen nach Pfad). **SPS-Code bleibt ausgeklammert.** Es geht um Hardware, Zeichnung, Belegung und Listen.

## 0. Kurzfassung

- **Daten zuerst, Symbol daraus.** Jedes SPS-Modul wird einmal als geprüfter Datensatz erfasst: Kanäle, Signalarten, Klemmennummern, Bezugspotentiale, Konfiguration, Busstrom, Adressregel und die Quelle (Dokument, Revision, Seite). Alle Symbole entstehen daraus durch einen Generator. Wir zeichnen kein einziges Modulsymbol von Hand. So bleiben hunderte Modelle bezahlbar, einheitlich und richtig.
- **Erst beim Hersteller nachsehen, dann das Symbol.** Ein Datensatz hat den Status „Entwurf“ oder „geprüft (von, am)“. Die KI darf aus dem Datenblatt einen Entwurf lesen, aber nie „geprüft“ setzen. Geprüft wird Feld für Feld neben dem Datenblatt.
- **Eine Steuerung ist ein Modell, die Zeichnung ist eine Ansicht davon.** Station → Träger → Steckplatz → Modul → Kanal → Klemme. Modulbild, Kanalsymbol beim Feldgerät, Speisung, Frontansicht im Schrank und Belegungsliste zeigen dasselbe Objekt. Was man an einer Stelle ändert, folgt überall, auch die Querverweise.
- **Alles per Ziehen und Suchen.** Modul aus dem Katalog in den Steckplatz oder aufs Blatt ziehen, Feldgerät auf einen Kanal ziehen (oder umgekehrt). Das Programm bietet nur passende freie Kanäle an: Ein Pt1000-Fühler landet nie auf einem 0–10-V-Eingang. „Automatisch belegen“ verteilt nach Firmenregeln mit Reserve.
- **Prüfen statt hoffen:** Signalart, doppelte Belegung, Busstrom, Steckplatzregeln, Konfiguration (Brücke/Software) und Herstellerhinweise wie „unbenutzte Kanäle auf C oder V stellen“ laufen als Befunde im Reiter „Prüfen“.
- **Reihenfolge:** S0 Durchstich mit zwei geprüften Saia-Modulen → S1 Datenwerkstatt → S2 Saia PCD3 Grundsortiment → S3 Steuerung konfigurieren → S4 Zeichnen → S5 Belegen → S6 Beckhoff und Siemens ∥ S7 Dimensionieren → S8 Austausch und weitere Hersteller.

## 1. Ziel und Abgrenzung

| Gehört dazu | Gehört nicht dazu |
|---|---|
| SPS-/DDC-Hardware je Hersteller und Modell: CPU, Modulträger, E/A-Module, Kopplerklemmen, Steckverbinder als Artikel | SPS-Programm, Funktionsbausteine, Codegenerierung |
| Zeichnen: Modulbild, Kanäle beim Feldgerät, Speisung, Frontansicht, SPS-Kartenblätter | Inbetriebnahme, Online-Verbindung zur Steuerung |
| Belegen: Kanal ↔ Feldgerät ↔ Datenpunkt, Konfiguration der Universal-Ein-/Ausgänge | Netzberechnung, Sicherheitsfunktionen (bleiben fest verdrahtet, die KI fasst sie nicht an) |
| Prüfen, Listen, Stückliste, Austausch der E/A-Liste und der Hardware-Konfiguration mit den Programmierwerkzeugen | Herstellergrafiken oder EPLAN-Makros übernehmen |

## 2. Befund: was es heute gibt

| Bereich | Heute im Code | Lücke |
|---|---|---|
| Steuergerät | `mscore/src/plant/io.rs`: ein Steuergerät ist irgendein Gerät, dessen Name oder Kennzeichen zu einem Muster passt (`KProject::controllers`, Vorgaben SPS, DDC, PLC …) | kein Modell der Hardware, keine Hersteller, keine Module, keine Steckplätze |
| Kanalart | `msformat::session::datapoints::channel_of` rät aus dem Anschlussnamen: `DI3` → DI, `UI2` → AI, `E4` → DI, `A1` → DO | Ein UI wird immer AI, ein Kanal kennt keine Signalarten, keine Klemmen, keine Konfiguration |
| Katalog | `mscatalog::Channel` = DI/DO/AI/AO/BUS, `Product` mit Anschlussbild (`Connection`: Signal, Speisung, VA, Messbereich, Klemmen) | keine Modulart, kein UI/UO/Relais/Zähler, keine Signalarten je Kanal |
| Symbole | ein I/O-Kasten mit zwei Textzeilen (`msproject::fieldsymbols`, `FHD001`, Art `lMod_000`); Symbol-Editor; `msformat::symwrite` schreibt Symbole aus einer `SymbolSpec` | keine DI/DO/AI/AO-Symbole je Modell, kein Modulbild, keine Frontansicht |
| Texte | Kanaltexte aus der Verdrahtung und ihre Prüfung (C3a/C3, `chantext`); Nachlauf nach jedem Befehl (`plant/follow.rs`) | gut, wird weiterverwendet |
| Oberfläche | Arbeitsbereich „SPS-E/A“ mit Steuergeräte-Liste und E/A-Tabelle (`Panels.tsx`), Befehle `io.module`, `io.assign`, E/A-Liste als Excel | kein Hardware-Baum, kein Modulkatalog, kein Ziehen auf Kanäle |
| Regeln | Entscheid 2026-11-27: nichts aus dem alten Programm, auch keine abgeleiteten Grafiken | die alten SPS-Symbole kommen als Vorlage nicht in Frage, wir erzeugen eigene |

## 3. Grundsätze

1. **R1 Ein Datensatz je Modell.** Er ist die einzige Quelle für Symbol, Klemmen, Prüfungen, Stückliste und Listen. Zeichnung und Listen speichern nur die Identität (Modul-ID + Kanal), nie eine Kopie der Klemmen.
2. **R2 Jede Angabe hat eine Quelle.** Dokumentnummer, Revision, Datum, Seite, Link. Ohne Quelle bleibt der Datensatz „Entwurf“. Ein Entwurf lässt sich zeichnen, erscheint aber als Befund und blockiert die Freigabe eines Plans.
3. **R3 Symbole entstehen nur aus Daten.** Ein Generator macht aus dem Datensatz alle Darstellungen im gewählten Firmenstil. Ändert sich ein Datensatz (neue Revision), zeigt das Programm einen Plan „was ändert sich in welchem Projekt“, nichts ändert sich still.
4. **R4 Hersteller-Wortlaut bleibt erhalten.** Klemmennummern und Kanalnamen genau wie am Gerät (Saia `0`…`9`, `E0`, `COM`; Beckhoff `Input 1`; Siemens Klemme `1`…`16` am BaseUnit). Kennzeichen und Datenpunkttexte kommen aus dem Firmenstandard, nicht aus dem Hersteller.
5. **R5 Fakten ja, fremde Grafik nein.** Klemmenbelegung und technische Daten sind Fakten und werden erfasst. Herstellergrafiken, EPLAN-Makros (EDZ) und Symbolbibliotheken Dritter werden nicht übernommen. Datenblätter verlinken wir, wir liefern sie nicht aus.
6. **R6 Eingefroren ab Ausschreibung.** Ein Projekt merkt sich die Version jedes verwendeten Datensatzes (wie der Katalogstand im GA-Plan, Regel 3.3/6). Neue Revisionen erscheinen als Vorschlag.
7. **R7 Keine Hersteller-Sonderwege in der Bedienung.** Die Unterschiede (Adressierung, Steckplätze, Busstrom) stecken in einer Familienregel je Hersteller. Bedienung, Symbole und Prüfungen sind für alle gleich.
8. **R8 Jeder Schritt ist ein Rückgängig-Schritt** und läuft über das Befehlsregister. Die KI benutzt dieselben Befehle (Freigabeliste wie Z1).

## 4. Herstellerdaten: woher und wie

### 4.1 Was heute geprüft wurde

Zwei Saia-Datenblätter wurden gelesen. Das zeigt, welche Angaben ein Datensatz braucht und dass sie im Datenblatt stehen:

**PCD3.W340**, Datenblatt 31-637 ENG06 (Saia-Burgess Controls):

| Klemme | Funktion | Hinweis aus dem Datenblatt |
|---|---|---|
| 0–7 | E0–E7, Analogeingang | je Kanal Brücke: T = Pt/Ni1000, V/4 = 0…2,5 V, V = 0…10 V, C = 0…20 mA; 4…20 mA per Software |
| 8 | COM | Bezug der Signalquellen, gemeinsam mit ⏚ verdrahten |
| 9 | ⏚ | Masse |

- Stecker: Federzugklemme steckbar, 10-polig, bis 2,5 mm², Typ A (4 405 4954 0)
- 12 bit, single-ended, keine galvanische Trennung der Kanäle untereinander, keine negativen Spannungen
- Busstrom: < 8 mA an +5 V, < 20 mA an V+
- **Regeln, die zur Prüfung werden:** Ein Kanal auf T muss beschaltet sein. Unbenutzte Kanäle auf C oder V stellen. Im klassischen System kann der Watchdog (Adresse 255) das Modul auf Basisadresse 240 stören.
- Auswertung über den Device Configurator (PG5) bzw. die IEC-Steuerung (QronoX/ECS)

**PCD3.E110**, Datenblatt 31-614 ENG03: 8 DI 24 VDC, typ. 8 ms, Plus- oder Minusschaltung. Klemmen 0–7 = E0–E7, 8 = L, 9 = ⏚, Federzugklemme 10-polig, Typ A.

**Folgerung:** Klemmennummer, Kanalname und Signalart allein reichen nicht. Ein Datensatz braucht auch Bezugspotentiale, Konfigurationsart (Brücke/Software), Herstellerregeln, Busstrom und den Steckertyp.

### 4.2 Quellen je Hersteller

| Hersteller | Familien (Kandidaten) | Maschinenlesbar | Klemmenbelegung aus | Adressen |
|---|---|---|---|---|
| **Saia (Honeywell)** | PCD3 (CPU, Träger PCD3.C100/C110/C200, E/A-Module E/A/W/B), PCD1, E-Line, PCD7 Raumregler | nichts Offenes gefunden | Datenblatt je Modul (31-xxx), Handbuch 27-600 E/A-Module, Hardware-Handbuch PCD3 26-789 | klassisch fest nach Steckplatz (Basis = Steckplatz × 16, Steckplatz 15 = 240, dort Watchdog 255; aus 26-789 zu bestätigen) |
| **Beckhoff** | EtherCAT-Klemmen EL/ED (z.B. EL1008: 8 DI 24 V, 3 ms, Eingang 1–8, Powerkontakte +24 V/0 V), K-Bus KL, Koppler EK, Embedded-PC CX | **ESI-XML** (Kanäle, Prozessdaten, Revisionen), AML-Austausch in TwinCAT | Dokumentation je Klemme („Kontaktbelegung“) | keine festen Adressen: Klemmenposition + Kanal, Verknüpfung in TwinCAT |
| **Siemens** | S7-1200 (CPU mit Onboard-E/A, SM), ET 200SP (z.B. DI 8x24VDC ST 6ES7131-6BF01-0BA0 auf BaseUnit Typ A0), S7-1500 | **GSDML** (PROFINET-Module), **AutomationML** zwischen TIA Portal, TIA Selection Tool und ECAD | Gerätehandbuch, Datenblatt je Bestellnummer | im TIA Portal vergeben, bei uns „vorläufig“ bis zum Abgleich |
| **Siemens Desigo** | PXC4.E16-2 (12 UIO, 4 Relais), PXC5.E24 (2 DI, 8 UIO, 8 Super-UIO, 6 Relais), TXM1-Module (8D, 16D, 8U, 8X, 6R, 8P …) | – | Datenblatt A6V… | Adresse je TXM-Modul und Kanal |
| **WAGO** | 750/753 (z.B. 750-430, 750-530, 750-459, 750-559), Controller PFC | ETIM und ECLASS Basic/Advanced je Artikel | Datenblatt je Artikel | Position im Knoten |
| weitere | Sauter, Kieback&Peter, Phoenix Contact, ABB … | je Hersteller prüfen | | |

Nur die fett gedruckten Formate und die in 4.1 genannten Module sind geprüft. Alle anderen Modelle in der Tabelle sind **Kandidaten**. Sie werden erst nach Lesen des Herstellerdokuments erfasst.

**Wichtig zu den Formaten:** ESI und GSDML beschreiben Kanäle und Prozessdaten, aber **keine Klemmennummern**. Die kommen immer aus der Dokumentation. ECLASS Advanced kann Anschlusspunkte beschreiben (CAx-Modell). Ob ein Hersteller sie für seine SPS-Module liefert, prüfen wir je Hersteller.

### 4.3 Ablauf „Modul erfassen“

```text
 1 Quelle holen      Datenblatt/Handbuch (PDF, Link, Revision), wo vorhanden ESI/GSDML/ECLASS
 2 Entwurf           maschinenlesbar einlesen ODER KI liest das PDF: Kanäle, Klemmen, Signale, Regeln, Busstrom
 3 Prüfen            Datenwerkstatt: links PDF, rechts Datensatz; jedes Feld mit Seitenangabe; Pflichtfelder
 4 Selbsttest        Regeln am Datensatz (Kanal ohne Klemme, doppelte Klemme, Bezug fehlt …) + Symbolvorschau
 5 Freigabe          Status „geprüft (Name, Datum)“, optional zweite Person
 6 Verteilen         Grundsortiment mit kloxy.ai, eigene im Firmenordner (Netzlaufwerk), versioniert
```

Die KI spart das Abtippen. Die Verantwortung bleibt beim Menschen, deshalb ist „geprüft“ immer eine Person mit Datum.

## 5. Datenmodell

### 5.1 Typen (Katalog, je Hersteller und Modell)

```text
Familie        saia.pcd3, beckhoff.el, siemens.et200sp …: Adressregel, Steckplatzregeln, Busstromquellen,
               Kennzeichenvorschlag, Spaltenprofil der E/A-Liste, Exportziel
Modul          Typ, Bestellnummer, Familie, Art (CPU/Träger/E-A/Koppler/Netzteil), Breite (Frontansicht),
               Stecker (Typ, Artikel, im Lieferumfang ja/nein), Busstrom je Quelle, Quelle, Status, Version
 ├─ Klemme     Nummer genau wie am Gerät, Funktion (Kanal, Bezug, Speisung, Schirm, frei), Steckerseite
 ├─ Kanal      Name (E0, Input 1, DI0 …), Art (DI, DO, AI, AO, UI, UO, UIO, Relais, Zähler),
 │             Signalarten (0–10 V, 2–10 V, 0–20 mA, 4–20 mA, Pt1000, Ni1000, NTC 10k, potentialfrei, 24 VDC …),
 │             Klemmen (Signal + Bezug), Konfiguration (keine, Brücke, Software), Gruppe (gemeinsamer Bezug)
 ├─ Gruppe     gemeinsamer Bezug/Speisung (COM, L, Powerkontakte), Trennung
 └─ Regel      Herstellerhinweis als prüfbare Regel (z.B. „Kanal auf T muss beschaltet sein“)
```

Beispiel (gekürzt, Werte aus 4.1):

```json
{
  "id": "saia.pcd3.w340", "version": 1, "status": "entwurf",
  "familie": "saia.pcd3", "typ": "PCD3.W340", "art": "ea",
  "bezeichnung": "8 AI 12 bit: 0..2,5 V, 0..10 V, 0..20 mA, Pt1000, Ni1000",
  "quelle": { "dok": "31-637 ENG06 Data Sheet PCD3.W340", "url": "…", "gelesen": "2026-11-27" },
  "stecker": { "art": "Federzug steckbar 10-polig", "typ": "A", "artikel": "4 405 4954 0" },
  "busstrom_ma": { "+5V": 8, "V+": 20 },
  "klemmen": [ { "nr": "0", "fn": "E0" }, "…", { "nr": "8", "fn": "COM" }, { "nr": "9", "fn": "GND" } ],
  "kanaele": [
    { "name": "E0", "art": "AI", "klemmen": ["0"], "bezug": "COM",
      "signale": ["0-2.5V", "0-10V", "0-20mA", "4-20mA", "Pt1000", "Ni1000"],
      "konfig": { "art": "bruecke", "werte": { "T": ["Pt1000", "Ni1000"], "V/4": ["0-2.5V"], "V": ["0-10V"], "C": ["0-20mA", "4-20mA"] } } }
  ],
  "regeln": ["T_beschaltet", "unbenutzt_C_oder_V", "keine_negative_spannung", "watchdog_basis_240"]
}
```

### 5.2 Instanzen (im Projekt)

```text
Station (AS)    Kennzeichen, Familie, Ort (+Schrank), Anlagen, BACnet-Device (GA-Plan E2)
 └─ Träger      Steckplätze nach Familie (CPU, PCD3.C100 …, Koppler + Klemmen in Reihe)
     └─ Modul   Modul-Typ@Version, Steckplatz, Adresse (berechnet oder vorläufig), Kennzeichen
         └─ Kanal  Konfiguration (z.B. Brücke T), Belegung → Feldgerät (Anschluss) + Datenpunkt-UUID, Reserve
```

- Gespeichert wird im Sidecar bzw. in der Projektmappe (GA-Plan 3.4), im `.ewf` stehen nur gewöhnliche Symbole und Texte.
- Bindungen speichern Identität, nie Lage (GA-Plan 3.3/5): Kanal → (Stations-Kennzeichen, Modul-Steckplatz, Kanalname) und → Datenpunkt-UUID.
- Die Kanalart der Belegung kommt aus der **Datenpunktklasse** (Soll), nicht aus dem Anschlussnamen. `channel_of` bleibt nur der Rückfall für alte Schemata ohne Modell.

## 6. Darstellungen und Symbole

### 6.1 Fünf Darstellungen eines Moduls

| Darstellung | Inhalt | Wo |
|---|---|---|
| **Modulbild** | ganzes Modul als Kasten, alle Klemmen in Herstellerreihenfolge, Kanalnamen innen, Klemmennummern aussen, Kennzeichen, Typ, Steckplatz/Adresse, **Kanalspiegel** (je Kanal Gerät, Datenpunkt, Blatt/Pfad, Reserve) | SPS-Kartenblatt oder Übersicht |
| **Kanal** | ein Kanal mit seinen Klemmen (Signal + Bezug), Kanaltext (AKS-Datenpunkt), Verweis aufs Modulbild | im Stromlaufplan beim Feldgerät, verteilt |
| **Speisung** | Klemmen für 24 V, 0 V, L, COM, Powerkontakte | beim Netzteil/Steuerspannung |
| **Frontansicht** | Breite und Steckplatz massstäblich, Kennzeichen | Schrankansicht |
| **Belegungsliste** | Zeile je Kanal | Liste, Listenblatt, Excel |

Alle fünf haben dieselbe Identität. Klick auf einen Kanal im Modulbild springt zum Feldgerät, der Verweis am Kanal springt zurück. Im PDF sind alle Verweise verlinkt (wie heute bei Spule und Kontakt).

### 6.2 Generator statt Handzeichnung

- `Modul-Datensatz + Firmenstil → SymbolSpec` (für `msformat::symwrite`). Raster, Klemmenabstand, Schrift, Textplätze und Kastenform kommen aus dem Firmenstandard (Kasten-Stil, Klemmen 20 × 20 pt), Inhalt und Reihenfolge aus dem Datensatz.
- Je Kanalart ein **Grundsymbol**: DI, DO, AI, AO, UI/UO/UIO, Relais (Schliesser/Wechsler mit Klemmen 11/12/14 nach Datenblatt), Zähler. Das Grundsymbol zeigt die Signalart als Kurzzeichen (z.B. „Pt1000“, „0–10 V“), sobald der Kanal konfiguriert ist.
- Symbole entstehen beim ersten Gebrauch und landen in der Firmenbibliothek „SPS“. Neue Revision eines Datensatzes erzeugt eine neue Symbolversion, alte Projekte behalten ihre.
- **Darstellung im Blatt** hell und dunkel (Blatt-Theme), Auswahl kantig ohne Halo, Schrift im Bildschirm mindestens 13 px (bestehende Regeln).
- **Vor dem Bauen:** 3 grundverschiedene Entwürfe des Modulbilds und des Kanalsymbols als Bild zum Auswählen (z.B. A schmaler Kasten mit Klemmen links, B Kartenblatt mit Feldgeräten direkt am Kanal, C Kanal als Zeile mit Klemmenquadraten). Der Nutzer wählt.

### 6.3 Kennzeichnung und Texte

- Kennzeichen von Station und Modul nach Firmenprofil (Vorschlag nach IEC 81346-2: Steuerung „KF“; heute in vielen Büros `-A…`), Pfadregel aus dem Durchgängigkeits-Plan gilt auch hier.
- Kanaltext = AKS-Datenpunkt aus der Verdrahtung (besteht, C3). Neu: Adresse (Saia `I 32`/Steckplatz, Siemens `%I0.0` vorläufig, Beckhoff Klemmenposition) als eigener Textplatz, Format je Familie.

## 7. Bedienung

### 7.1 Ablauf am Beispiel

| # | Nutzer | Programm |
|---|---|---|
| 1 | Strg+K „Steuerung“ oder Reiter **Steuerung** → „Neue Station“, Familie „Saia PCD3“ suchen | legt Station `-A1` mit CPU-Auswahl an, Hardware-Baum zeigt freie Steckplätze |
| 2 | sucht „8 ai pt1000“ | Treffer PCD3.W340 (Entwurf/geprüft sichtbar), Datenblatt-Link, Kanäle und Signalarten auf einen Blick |
| 3 | zieht W340 in Steckplatz 2 (oder aufs Blatt) | Adresse 32 berechnet, Busstrom-Balken aktualisiert, Stückliste + Stecker Typ A; aufs Blatt gezogen: Modulbild entsteht am Zeiger, Fang am Raster |
| 4 | zieht Fühler `-B1` (Pt1000, Artikel aus dem Katalog) auf das Modulbild | nur passende freie Kanäle leuchten auf. Ablegen auf E3: Kanal E3 auf Pt1000 (Brücke T), Kanalsymbol beim Fühler, Klemmen 3 und COM verdrahtet, Kanaltext `L01.TF21.MW01`, Kanalspiegel nachgeführt |
| 5 | – | Prüfen meldet: „E4–E7 unbenutzt: Brücke auf C oder V stellen (Datenblatt 31-637, Hinweis)“ |
| 6 | Artikel des Fühlers auf 0–10 V aktiv tauschen | Plan zeigt: Brücke T → V, 24-V-Speisung kommt dazu, Kanal bleibt. Ein Klick übernimmt, ein Rückgängig-Schritt |

### 7.2 Werkzeuge

- **Hardware-Baum** (Dock-Reiter „Steuerung“): Station → Träger → Steckplatz → Modul → Kanal. Ziehen zum Umstecken, Rechtsklick „Modul tauschen“, Zähler frei/belegt/Reserve je Modul und Station.
- **Steckplatz-Ansicht**: Träger als Reihe von Plätzen, Module als Blöcke mit Breite, ungültige Plätze beim Ziehen gesperrt (mit Grund am Zeiger).
- **Modulkatalog mit Suche**: Volltext über Hersteller, Typ, Bestellnummer und Bezeichnung, dazu Filter (Kanalart, Anzahl, Signalart, Familie, nur geprüfte, Firmenfavoriten). Gleiches Muster wie der Symbol-Explorer.
- **Belegungstabelle** (unten, neben E/A-Liste): je Kanal Modul, Klemmen, Konfiguration, Gerät, Datenpunkt, Blatt. Bearbeiten in der Tabelle ändert die Zeichnung und umgekehrt. Zeilen per Ziehen auf andere Kanäle verschieben.
- **Kanal zuweisen** an drei Stellen: Feldgerät aufs Modulbild ziehen, Kanal aufs Feldgerät ziehen, Rechtsklick am Gerät „Kanal zuweisen …“ mit Liste passender Kanäle.
- **Automatisch belegen**: nach Firmenregeln (Anlage zusammen, Reihenfolge der Kanalarten, Reserve in %, Sicherheitsmeldungen auf eigene Module …). Ergebnis als grüner Vorschlag, wie bei der KI.
- **SPS-Kartenblätter erzeugen**: je Modul ein Blatt nach Blattvorlage „SPS-Karte“ (Firmenstandard), Feldgeräte am Kanal, Pfadtitel, Ordner „03 SPS“.
- **Modul tauschen mit Plan**: z.B. W340 → W360. Zeigt vorher, welche Kanäle nicht mehr passen, welche Klemmen sich ändern, Preis- und Busstromänderung.
- **Steuerung übernehmen** aus alten Schemata: heutige Musterzuordnung (`io.module`) und Anschlussnamen (`DI3`, `E4`) werden zu einem Vorschlag „Station mit Modulen“, nichts ohne Bestätigung.

## 8. Prüfungen

| Prüfung | Quelle |
|---|---|
| Signalart des Feldgeräts passt nicht zum Kanal (Pt1000 an 0–10 V, 4–20 mA an DI) | Artikel-Anschlussbild ↔ Kanal-Signalarten |
| Universal-Kanal nicht konfiguriert, oder Konfiguration passt nicht zur Belegung | Kanal-Konfiguration |
| Kanal doppelt belegt, Gerät mit Signal ohne Kanal, Kanal ohne Gerät | Belegung |
| Herstellerregeln (W340: T beschaltet, unbenutzt auf C/V; Watchdog auf Basis 240) | Regeln im Datensatz |
| Steckplatz unzulässig, zu viele Module, Busverstärker fehlt (PCD3: nach 5 × C100 ein C200) | Familienregel |
| Busstrom je Quelle überschritten (+5 V, V+, E-Bus) | Busstrom im Datensatz + Netzteil/CPU |
| Reserve unter Vorgabe je Station/Kanalart | Firmenregel |
| Datensatz nur „Entwurf“ oder neue Revision vorhanden | Status, Version |
| Klemme im Schema verdrahtet, die es am Modell nicht gibt | Datensatz ↔ Zeichnung |
| Adresse vorläufig (Siemens) und nicht abgeglichen | Familie |

Alle Befunde mit Sprung zur Stelle und, wo eindeutig, mit Korrektur per Klick.

## 9. KI

- **Datenblatt einlesen:** PDF anhängen → Entwurf des Datensatzes mit Seitenangabe je Feld → Prüfung in der Datenwerkstatt. Nie „geprüft“.
- **Steuerung vorschlagen:** aus der Datenpunktliste oder den Typicals (z.B. „Lüftung Zu/Ab mit WRG“) Module je Station mit Reserve, Firmenfavoriten zuerst.
- **Belegen und Zeichnen** über dieselben Befehle wie der Mensch (`plc.*` in der Freigabeliste), Ergebnis als grüner Vorschlag, Prüf-Tor vor dem Übernehmen.
- **Gesperrt:** Sicherheitsketten, als geprüft markierte Datensätze, eingefrorene Adressen.

## 10. Architektur

```text
 desktop (Tauri)   Reiter Steuerung (Baum, Steckplätze), Modulkatalog, Belegungstabelle, Datenwerkstatt (PDF + Formular)
       │
 mscore            Befehle plc.station / plc.module / plc.assign / plc.autoassign / plc.sheets / plc.swap / plc.check,
                   Ziehen-Werkzeuge, Nachlauf (follow.rs), Prüfen
       │
 msproject         Generator Datensatz → SymbolSpec, Platzieren, Kanal ↔ Gerät ↔ Datenpunkt, Kanalspiegel, Querverweise
       │
 msplc (neu)       Hardware-Modell und Instanzen, Familienregeln (Adressen, Steckplätze, Busstrom), Prüfungen,
                   Einlesen ESI/GSDML/AML, Ausgabe E/A-Liste/AML; kennt mscatalog, nicht msformat
       │
 mscatalog         Modul-Datensätze (Typ, Kanal, Klemme, Signalart, Regel, Quelle, Status), Suche, Firmenordner
```

- `msplc` ist ohne Schema testbar. Das spätere `msga` (GA-Plan) benutzt es für AS → Modul → Kanal.
- Familienregeln als Schnittstelle (`trait Family`: Adresse, Steckplatz zulässig, Busstrom, Kennzeichen). Jeder Hersteller ist eine Umsetzung davon, Daten dazu in JSON.
- `mscatalog::Channel` wird erweitert (UI, UO, UIO, Relais, Zähler) mit Signalarten. Alte Daten werden beim Lesen umgesetzt.
- Ablage der Datensätze: Grundsortiment mitgeliefert (`katalog/sps/<familie>/<typ>.json`), eigene in `<Firmenordner>/SPS/`, Prüfung mit `mscatalog::check`.

## 11. Etappen

Grösse: **S** wenige Sitzungen, **M** etwa eine Woche, **L** mehrere Wochen. Jede Etappe endet mit grünen Tests, Prüfung im echten Programm (13"-Fenster) und einem Eintrag in ROADMAP.md.

| Etappe | Inhalt | Ergebnis | Grösse |
|---|---|---|---|
| **S0 Durchstich** | Datenmodell in `mscatalog` + `msplc`; PCD3.W340 und PCD3.E110 als erste Datensätze (aus 4.1); Generator für Modulbild und Kanal (Arbeitsstil); Station mit einem Steckplatz; Fühler auf Kanal ziehen; Prüfung Signalart + W340-Regeln; **3 Stil-Entwürfe** zum Auswählen | ein Fühler auf einem echten Saia-Kanal, richtig geklemmt und geprüft | M |
| **S1 Datenwerkstatt** | Editor für Datensätze (Klemmen, Kanäle, Gruppen, Regeln), PDF daneben im Programm, Seitenangabe je Feld, KI-Entwurf aus dem Datenblatt, Selbsttest, Status und Version, Firmenordner | neue Module ohne Programmierung erfassen | M |
| **S2 Saia PCD3 Grundsortiment** | 15–20 Module nach Liste des Nutzers (DI, DO, Relais, AI, AO, Universal, Handbedienung), CPU, Träger C100/C110/C200; Adressregel, Busverstärker, Busstrom, Watchdog; alle geprüft | Saia-Schränke vollständig zeichenbar | M |
| **S3 Steuerung konfigurieren** | Hardware-Baum, Steckplatz-Ansicht, Modulkatalog mit Suche und Filtern, Ziehen in Steckplätze, Adressen live, Stückliste mit Steckern | Steuerung in Minuten zusammengestellt | M–L |
| **S4 Zeichnen** | Generator im gewählten Stil für alle Kanalarten, SPS-Kartenblätter aus Blattvorlage, verteilte Kanäle, Speisung, Frontansicht, Kanalspiegel, Querverweise, PDF-Links | Pläne entstehen aus der Konfiguration | L |
| **S5 Belegen** | Kanal zuweisen (3 Wege), Universal-Konfiguration, Automatisch belegen nach Firmenregeln, Belegungstabelle beidseitig, Modul tauschen mit Plan, alle Prüfungen aus 8, Übernahme alter Schemata | Belegung ohne Abtippen, Fehler sofort sichtbar | M–L |
| **S6 Beckhoff und Siemens** | Familien Beckhoff EL/EK/CX und Siemens S7-1200, ET 200SP, S7-1500; ESI- und GSDML-Einlesen für die Kanalstruktur, Klemmen aus der Dokumentation, Adressregeln (Beckhoff Position, Siemens vorläufig) | drei Hersteller mit gleicher Bedienung | L |
| **S7 Dimensionieren** | Modulbedarf aus Datenpunktliste und Typicals je Station mit Reserve, Firmenfavoriten, Busstrom- und 24-V-Bilanz, Mengengerüst, KI-Vorschlag | Steuerung fürs Vorprojekt auf Knopfdruck | M |
| **S8 Austausch, weitere Hersteller** | E/A-Liste mit Spaltenprofil je Zielwerkzeug, AutomationML für TIA Portal/TwinCAT/ECAD (Tiefe zuerst prüfen), Saia-Zielwerkzeug klären (PG5 oder QronoX/ECS), Rückabgleich Adressen; WAGO 750, Desigo PXC/TXM, weitere nach Bedarf | kein Abtippen zwischen Plan und Programmierung | M–L |

**Reihenfolge:** S0 → S1 → S2 → S3 → S4 → S5 → (S6 parallel zu S7) → S8.
**Release „SPS 1“ = S0–S5 mit Saia.** Danach S6 für Beckhoff und Siemens.

## 12. Testfälle

- W340 erfassen: Selbsttest grün, Symbol hat 10 Klemmen in der Reihenfolge 0–9, Kanäle E0–E7, COM und ⏚ an 8 und 9.
- Pt1000-Fühler auf W340 E3: Kanal auf T, Klemmen 3 und COM verdrahtet. Derselbe Fühler auf E110: nicht angeboten, beim Erzwingen ein Befund.
- W340 mit 3 belegten Kanälen: Befund „5 Kanäle auf C oder V stellen“.
- W340 auf Steckplatz 15 (Basis 240) im klassischen System: Befund Watchdog.
- 6 × PCD3.C100 ohne C200: Befund Busverstärker. Busstrom über Grenze: Befund mit Summe.
- Modul im Baum umstecken: Adresse und Kanaltexte folgen, Verdrahtung bleibt, ein Rückgängig-Schritt.
- Feldgerät in einen anderen Pfad verschieben: Kennzeichen ändert sich, Belegung und Kanalspiegel bleiben.
- Datensatz neue Revision mit geänderter Klemme: Plan zeigt betroffene Projekte, eingefrorenes Projekt bleibt unverändert.
- Belegungstabelle: Zeile auf anderen Kanal ziehen ergibt dieselbe Zeichnung wie Ziehen im Blatt.
- KI-Entwurf aus Datenblatt: alle Felder mit Seitenangabe, Status bleibt „Entwurf“, KI kann „geprüft“ nicht setzen.
- Altes Schema mit `DI3`/`AO2`-Anschlüssen: Vorschlag „Station mit Modulen“, ohne Bestätigung keine Änderung.
- Speichern, schliessen, öffnen: `.ewf` ohne fremde Daten, alles Weitere im Sidecar.

## 13. Offene Fragen an den Nutzer

1. **Saia-Sortiment:** Welche CPU und welche 15–20 Module nutzt ihr am meisten (PCD3, PCD1, E-Line, PCD7 Raumregler)? Ein echtes Schrankschema mit Saia als Vorbild wäre ideal.
2. **Reihenfolge danach:** Beckhoff und Siemens S7 wie genannt, oder zuerst Desigo PXC, WAGO oder Sauter?
3. **Darstellung:** SPS-Kartenblätter (je Modul ein Blatt, Feldgeräte am Kanal), verteilte Kanäle beim Feldgerät im Stromlaufplan, oder beides? Wie zeichnet ihr es heute?
4. **Adresse im Plan:** Saia-Adresse (z.B. `32`) und Kanalname `E0` zeigen, oder nur eines davon?
5. **Prüfen der Herstellerdaten:** Reicht eine Person mit Datum, oder wollt ihr eine zweite Person (Vier-Augen)?
6. **Saia-Werkzeug:** Programmiert ihr mit PG5 oder schon mit QronoX/ECS? Das bestimmt, wohin die E/A-Liste in S8 geht.

## Quellen (gelesen am 2026-11-27)

- Saia PCD3.W340, Datenblatt 31-637 ENG06: [Honeywell](https://prod-edam.honeywell.com/content/dam/honeywell-edam/hbt/en-us/documents/literature-and-specs/datasheets/hbt-bms-31-637-ENG-DataSheet-PCD3W340.pdf)
- Saia PCD3.E110, Datenblatt 31-614 ENG03: [PDF](https://mc10313malthewinjeab.blob.core.windows.net/mc10313no-malthewinje-public/mc10313nomalthewinje/1549/document/6ae25a66-be67-4693-850b-87a0603d3849/pcd3.e110.pdf)
- Saia PCD3 Modulträger C100/C110/C200: [Honeywell](https://buildings.honeywell.com/gb/en/products/by-category/control-panels/building-controls/expansion-modules/pcd3-cxxx-modules-holder), Hardware-Handbuch 26-789: [Kopie](https://www.scribd.com/document/672274328/26-789-Eng-Manual-Pcd3)
- Saia QronoX / IEC-Steuerung PCD3.M6893 mit ECS: [Honeywell](https://buildings.honeywell.com/gb/en/brands/our-brands/sbc/qronox), PG5: [Honeywell](https://buildings.honeywell.com/gb/en/products/by-category/software/building-control-software/engineering-tools/saia-pg5-controls-suite)
- Beckhoff ESI-Gerätebeschreibung: [Infosys](https://infosys.beckhoff.com/content/1033/ethercatsystem/1036998411.html), EL1008: [Beckhoff](https://www.beckhoff.com/el1008), AML in TwinCAT: [Infosys](https://infosys.beckhoff.com/content/1033/aml_dataexchange/5093396491.html)
- Siemens ET 200SP DI 8x24VDC ST: [Datenblatt](https://www.mouser.lt/datasheet/3/5917/5/6ES71316BF010BA0_datasheet_en.pdf), TIA Selection Tool → EPLAN → TIA Portal (AML): [Siemens](https://support.industry.siemens.com/cs/attachments/109748224/109748224_TST_to_EPLAN_to_TIA_Portal_v20_en.pdf)
- Siemens Desigo PXC4/PXC5/PXC7 und TXM1: [Siemens](https://sid.siemens.com/r/A6V13202299/20504245259___en-US_20507103883), Typenübersicht: [Siemens](https://sid.siemens.com/r/A6V13193565/20347804683___en-US_20415042955)
- EPLAN SPS-Datenaustausch AutomationML: [EPLAN](https://www.eplan.help/en-us/infoportal/content/Plattform/2023/Content/htm/plcgui_k_amlbusdatenaustausch.htm)
- WAGO Engineering-Daten: [WAGO](https://www.wago.com/ch-de/engineering-daten)
- ECLASS Advanced, Klemmen im CAx-Modell: [ECLASS](https://eclass.eu/support/guides/guides-for-expert-groups/cax-user-guide/5-examples/51-how-to-describe-terminals-using-eclass-advanced-model)

## 14. Umsetzungsstand (2026-11-27)

**Gebaut:**

| Teil | Wo | Inhalt |
|---|---|---|
| Herstellerdaten Saia | `kloxy-rs/crates/msplc/data/*.json` | PCD3: 45 E/A-Karten, PCD2: 42 (auch für PCD1.M2), E-Line: 8 RIO-Module, CPUs und Modulträger PCD1/PCD2/PCD3. Je Karte Klemmen, Kanäle, Signalarten, Brücken/DIP/Software-Stellungen, Busstrom, Watchdog-Klasse, Lebenszyklus (aktiv, auslaufend, abgekündigt), Quelle mit Dokument, Release und Seite |
| Quellen | 27-600 ENG10 (2021-07-29), Datenblätter 31-637, 31-614, E-Line 31-142 bis 31-152 | Klemmen aus den Vektortexten der Handbuchbilder und aus Seitenbildern gelesen, nicht geraten |
| Kern `msplc` | `crates/msplc` | Datenmodell, Datenformat, Katalog mit Suche, Selbsttest jedes Datensatzes, Stationen/Steckplätze/Basisadressen, Prüfungen PLC001–PLC024, Einzelprüfung vor jeder Zuweisung, automatische Belegung mit Reserve. 17 Tests |
| Befehle | `mscore/src/plant/plc.rs` | `plc.station`, `plc.module`, `plc.assign`, `plc.config`, `plc.auto`; falsche Änderungen werden abgelehnt (`trotzdem=ja` erzwingt), jede Änderung ist ein Rückgängig-Schritt, gespeichert im Sidecar (`KProject::plc`). 2 Integrationstests |
| Oberfläche | `desktop/src/plc/*` | Reiter „Steuerung“ (Stationen, Träger, Steckplätze, Kanäle mit Adresse, Stellung, Belegung, Zustand), „SPS-Katalog“ (Suche, Detail mit Klemmen und Quelle), „SPS-Datenpunkte“ (ziehen auf Kanäle, Automatisch belegen), „SPS-Prüfung“ (Befunde mit Korrektur per Klick). Ziehen mit dem Zeiger, Ziele zeigen vor dem Loslassen, ob es passt |

**Was erkannt und abgelehnt wird:** doppelt belegter Kanal, Datenpunkt auf zwei Kanälen, Datenpunktklasse passt nicht zur Kanalart (AO auf AI, AI auf Relais), Signal passt nicht (Pt1000 an 0–10 V, 230 VAC an Transistorausgang), Brücke/DIP fehlt oder falsch (wird beim Zuweisen selbst gesetzt), Herstellerregeln W340 (Stellung T unbeschaltet, unbenutzte Kanäle auf C oder V), Analogmodul auf Basisadresse 240 und Adresse 255 (Watchdog), Modul passt nicht zur Familie, Steckplatz fehlt oder doppelt, Busverstärker nach 5 × PCD3.C100, Busstrom je Einheit (wo das Budget erfasst ist), doppelte Busadresse und doppelte Kennzeichen, Datenpunkte ohne Kanal, abgekündigte Module, unvollständige oder ungeprüfte Daten.

**Bewusst offen (in den Daten als Hinweis oder „unvollständig“ markiert, im Programm als Befund sichtbar):**

- Alle Datensätze stehen auf „Entwurf“: aus dem Dokument gelesen, nicht von Hand geprüft (Regel R2). Prüfen und auf „geprüft“ setzen braucht die Datenwerkstatt (S1).
- Ohne Klemmenbelegung: Flachband- und 24-polige Karten (E160/E161/E165/E166, A460/A465), PCD3.A860, PCD2.B100, PCD2.W6x5 und W525.
- Nicht erfasst: Zähl- und Motion-Karten (H1xx, H2xx, H3xx), Wäge- und Thermoelementkarten (W7x0, W745), PCD2.G200, Kommunikationsmodule, Onboard-E/A der PCD1.M2.
- CPUs: Steckplatzzahl PCD2.M5 und Träger PCD2.C1000/C2000 sowie die Busstrom-Budgets der PCD3-CPUs und -Träger sind nicht aus den Hardware-Handbüchern (26-789, 26-856) gelesen; das Handbuch 26-789 liess sich nicht laden.
- Ist aus der Verdrahtung (`Wired`, Befund PLC024) ist im Kern da, wird aber erst mit den gezeichneten Modulsymbolen (S4) gefüllt.

**Nächste Schritte:** Stil wählen (Entwürfe A Karte, B Pfade, C Kachel: https://claude.ai/artifact/V5CfUSioarrkvB6LkRPPh4), dann S4 Symbolgenerator und Kartenblätter; S1 Datenwerkstatt zum Prüfen der Datensätze; fehlende Klemmenbelegungen nachtragen.

### Nachtrag 2026-11-28

- **Stil gewählt: C (Kachel).** Nach Kritik des Nutzers überarbeitet zu **C2** (https://claude.ai/artifact/V5CfUSioarrkvB6LkRPPh4, Zeichenfläche „C2 Kachel mit Anschlusspunkten“) nach dem Vorbild der SPS-Anschlusspunkte in EPLAN (Hilfe „PLC connection points“): jeder Kanal hat echte Anschlusspunkte mit Klemmennummer (Signal und Bezug, beim Relais co/no/nc), gehört über das Kennzeichen zum SPS-Kasten der Karte (Strichpunkt-Rahmen), Funktionstext und Datenpunkt kommen aus dem angeschlossenen Aggregat, Querverweis zur Kartenübersicht. Bau des Symbolgenerators nach Freigabe von C2.
- **Alle Klemmen der E/A-Karten erfasst:** auch E160/E161/E165/E166, A460/A465 (PCD2 und PCD3), PCD3.A860, PCD2.B100, PCD2.W6x5, PCD2.W525. Kein Datensatz ist mehr „unvollständig“.
- **Einstellungen ausmodelliert:** Stellungen je Kanal mit Angabe am Modul (W525: DIP-Schalter 1–4 je Betriebsart, W340: Brücke je Kanal), Moduleinstellungen (Abschlusswiderstand, Betriebsart RS-422/485, Zusatzmodul PCD7.F1xxS auf Port x.1, E-Line-Protokoll und Busabschluss), Befehl `plc.setting`, Befund PLC026.
- **Kommunikations- und Speicherkarten** (`data/saia-pcd3-komm.json`, Handbuch 26-857 GER07): PCD3.F110/F121/F150/F180 (nur Steckplatz 0, eine pro Steuerung), F210, F215 BACnet MS/TP, F221, F240 LON, F261 DALI, F270–F273 M-Bus, F281 MP-Bus (Steckplatz 0–3), dazu R560/R562 (BACnet-Firmware) und R600 (SD). Ports mit Klemmen, Port x.1 beschriftet nach dem gesteckten PCD7.F1xxS, logische Portnummer 1n0/1n1. Befund PLC025 für falsche Steckplätze.
- Noch offen: PCD2-Kommunikationskarten (PCD2.F2xxx), R560-Steckplatz nur angenommen.

### Nachtrag 2026-11-29: SPS-Symbole im Schema und Blattvorlagen

- **Symbolbibliothek „Firma SPS“** (`msproject::plcsymbols`, Ordner `<Firma>/Symbole/Firma SPS.ewl`, wird beim ersten Gebrauch aus den Herstellerdaten erzeugt und als letzte Bibliothek angemeldet): Gruppe K Kanal-Kacheln im Stil C2 (1 Anschluss, Signal und Bezug, Relais Schliesser, Relais Wechsler), Gruppe U je Modell eine Kartenübersicht mit allen Klemmen als Anschlüsse. Ids der Übersichten bleiben stabil (`ids.json`).
- **Setzen:** `plc.place` (Reiter Steuerung, Fadenkreuz am Kanal oder an der Karte) hängt das Symbol an den Zeiger; nach dem Klick trägt `apply_bind` Kennzeichen der Karte (fixiert), Klemmennummern an den Anschlüssen, Kanal, Adresse, Signal und Stellung, Datenpunkt und Funktionstext ein.
- **Kartenblatt:** `plc.sheet` (Reiter Steuerung oder „Neues Blatt › SPS-Karte“) erzeugt ein Blatt mit Kartenübersicht und allen Kanälen, mit Platz für Klemmen und Feldgeräte darüber.
- **Blattvorlagen:** Firmenordner `<Firma>/Vorlagen/<Ordner>/<Name>.ewd`; „Als Vorlage speichern …“ fragt Ordner und Name (`tpl.save`), „Neues Blatt“ bietet Leer (Formular), Vorlage (Baum nach Ordnern, mit Geräten) und SPS-Karte.
- Geprüft: 889 Tests grün (inkl. Kartenblatt mit Klemmen 3/8, Adr 35, Brücke T, Datenpunkt), Kartenblatt im Programm angesehen. Noch nicht live geprüft: Kanal per Fadenkreuz setzen, Vorlage speichern und einsetzen.

## Nachtrag 2026-11-29 (abends): SPS im Schema neu, nach IEC 61082-1

Anlass: Rückmeldung des Nutzers („man weiss gar nicht was machen“, Platzhalter fehlen, SPS-Kasten ohne Bezeichnung und
Verknüpfung, kein SPS-Symbol, Karten nicht verlinkbar). Die Kacheln C2 sind ersetzt.

**Darstellung (Bibliothek „Firma SPS“, Generation 4):**

| Gruppe | Ids | Art | Darstellung |
|---|---|---|---|
| C Station | `SPC…` je CPU/Träger | `MKon_A` | Hauptdarstellung der CPU: Kopf (BMK, Typ, Name, Busadresse), je Steckplatz eine Zeile mit Kontaktplatz `SK`: „-A1.3 PCD3.W340  /31.2“ |
| U Karte | `SPU…` je Modul | `MKon_A` | Hauptdarstellung der Karte: Kopf (BMK, Typ, „Stpl. 3, Adr 48–55“, Verweis auf die Station), je Klemme eine Zeile (Klemme, Kanal, mögliche Signale), je Kanal ein Kontaktplatz mit den Klemmen des Kanals (Text = Ort der Kanal-Box), Fuss mit Brücken/Einstellungen; Speise- und Sammelklemmen, die keine Box zeigt, sind Anschlusspunkte links |
| K Kanal | `SPK001…004` | `LKon_S1/S2/SR/SW` | Nebendarstellung: strichpunktierter SPS-Kasten (IEC 60617-02-01-04), BMK, Verweis auf die Übersicht, Klemmen an den Anschlüssen oben, Kanal, Adresse, Signal/Stellung, darunter Datenpunkt und Funktionstext |

**Verknüpfung** steht im Schema selbst (EWF-kompatibel): gleiches Kennzeichen mit Anlage und Ort (IEC 81346) →
Box kommt in den Platz ihres Kanals auf der Übersicht (`assign_contact_at`), Station ↔ Karte über `set_que_link`.
`plcdraw::sync` führt alles nach den SPS-Daten nach, nach jeder Änderung der Hardware im selben Rückgängig-Schritt.
Jede Station, Karte und jeder Kanal ist genau einmal gezeichnet (zweites Setzen wird abgelehnt).

**Platzhalter:** leere Felder zeigen am Bildschirm graue Hinweise („BMK Karte“, „Kanal“, „Adresse“, „Datenpunkt“,
„Funktionstext“), nie im PDF (`plcdraw::hints`, nur in `page_bytes`).

**Befehle:** `plc.place` (Station / Karte / Kanal), `plc.sheet` (Kartenblatt, `art=station` Hardware-Übersicht),
`plc.link` (gewähltes Symbol verknüpfen, Form wird getauscht), `plc.refresh` (nachführen).

**Oberfläche:** Reiter „Steuerung“ mit den drei Schritten, Zeile „Gewähltes SPS-Symbol … Verknüpfen“, an der Station
Stationssymbol und Hardware-Übersicht, an der Karte Übersicht und Kartenblatt, am Kanal die Box; „Neues Blatt › SPS-Karte“
bietet auch die Hardware-Übersicht.

**Geprüft:** 890 Tests, live im Programm (Hardware-Übersicht, Kartenblatt, Box mit Fadenkreuz, doppelt abgelehnt,
Verknüpfen-Zeile, Eigenschaften zeigen Verweislage).

**Offen:** CPU-Speiseklemmen fehlen in den Daten (Handbuch 26-789 nicht ladbar), Trägersymbole zählen ihre Plätze noch
nicht als Steckplatznummern, Klick auf einen Verweis springt für die Stations-Zeilen noch nicht, Vorlagen Einspeisung /
SPS-Station / Feldabgang (Auftrag 2026-11-29) folgen auf diesen Symbolen.

## Nachtrag 2026-12-01: Fehleranalyse „Die Zeichnung gilt“

Ausgangslage: Der Nutzer zeichnet SPS, Karten und Kanal-Boxen aus der Bibliothek; der Reiter zeigte falsche SPS, Karten wurden nicht erkannt.

| Nr. | Fehler | Ursache | Behebung | Test |
|---|---|---|---|---|
| F1 | Karte ohne SPS unsichtbar, Nachführen meldet „aktuell“ | ungesteckte Karte nur als Marke, keine Meldung | Zeile im Reiter mit Grund („keine SPS im Schema“, „passt in keine SPS“, „SPS voll“), Meldung beim Nachführen, Hinweis im Rechtsklick der Box | `f1_…` |
| F2 | Phantom-SPS nach Öffnen ohne Speichern | Projektdatei sofort gespeichert, Zeichnung erst mit Strg+S; Symbolnummern zeigen danach ins Leere oder auf fremde Symbole | `on_open`: Bindung streng prüfen (Rolle und Typ), sonst weg | `f2_…` |
| F3 | eingefügte SPS-Symbole nicht erkannt; erste Änderung nach dem Öffnen nie nachgezogen | Nachziehen nur bei vorhandenen SPS-Daten und erst nach der Text-Grundlage | eigener Takt nach jeder Änderung (nach der Pfadregel), Übernahme auch ohne Daten | `f3_…` |
| F4 | „Aus SPS nehmen“ wirkungslos | Karte steckt sich in der einzigen passenden SPS sofort wieder | ersetzt durch „In andere SPS“ (Belegung zieht mit); herausnehmen = Symbol löschen | `f4_…` |
| F5 | CPU-Auswahl im Reiter widerspricht dem Symbol | Daten änderten den Typ, das Symbol blieb | Auswahl entfernt; Tauschen im Schema, der Typ folgt dem Symbol | `f5_…` |
| F6 | SPS-Symbol neu gesetzt: Karten weg | Löschen nahm die SPS samt Karten mit | SPS bleibt ohne Symbol, solange Karten gezeichnet sind; wieder gesetzt bindet sie | `f6_…` |
| F7 | leere SPS nach Löschen der letzten Karte | SPS ohne Symbol blieb stehen | fällt mit der letzten gezeichneten Karte weg | `deleting_the_symbol_deletes_the_plc` |
| F8 | „Kanal lösen“ bei Box ohne Kanal | Bedingung über das Kennzeichen | Bedingung über den Kanal | Menü |
| F9 | Bibliothekszuordnung je Symbol von der Platte gelesen | `typ_of_symbol` in Schleifen | `symbol_types` einmal je Durchgang | – |

Nicht im Code: zwei Programmfenster auf demselben Projekt überschreiben sich gegenseitig (nur eins öffnen).

## Nachtrag 2026-12-01 (abends): echtes Schema = Referenz R9, EWF eigene SPS-Verknüpfung

Quelle: echtes Projekt eines Anwenders (165 Blätter, Saia PCD2, 2 CPUs, 20 Karten). Es löst die offene Formatfrage
aus `cad-kern-plan.md` (Referenzdatei R9): EWF verknüpft SPS-Karten und Feld-Boxen selbst.

| Rolle | Art (`kind`) | Daten im `Sym`-Satz | Darstellung im echten Schema |
|---|---|---|---|
| Karte (Körper) | `MMod_D` | `ken` (BMK, z.B. -841D3), `typ` (PCD2.E165) | schmaler Block links: BMK, Typ, Hersteller, „Modul (16DI)“ |
| Kanalzeile der Karte | `lMod_000` … `lMod_015` (Nummer = Kanal) | `mod` = Karte, `sym` = Box, `ken` = BMK der Karte, `txt` Adresse, `tx1` Datenpunkt, `tx2` Anlage, `tx3` Beschreibung, `ans` Klemme | Zeile: Verweis auf die Box, Adresse, Datenpunkt, Klemme, Anlage, Beschreibung |
| Box im Feldschema | `LAbb_inp` / `LAbb_out` (Bibliothek: „SPS unten“, „SPS oben“, „Pot.frei“) | `sym` = Kanalzeile, dieselben `ken`, `txt`, `tx1`–`tx3`, `ans` | Rahmen: 3 Textzeilen (Beschreibung, Anlage, Datenpunkt), Verweis + BMK der Karte, Adresse, „Klemme“ mit Klemmenfeldern |
| Kartenverweis im Steckplatz | `LGer` (`ref` = Karte) | – | im CPU-/Trägerbild je Steckplatz: BMK, Verweis, Typ |
| CPU / Träger | `LGer` / `MGer` mit Gerätebild | `typ`, Klemmen `sAns` 0–21 | Gerätezeichnung mit Steckplätzen, LED, Schnittstellen |

Adressen im Schema: `AS<Station>.Slot<nn>.<DI|DO|AI|AO><nn>` (z.B. AS2.Slot11.DI00); Karten-BMK nach Pfad (Blatt 841, Pfad 3 → -841D3).

Darstellung, die dabei mitkorrigiert wurde (msformat): Blätter nach Nummer statt Anlege-Reihenfolge, Bilder in Symbolen
(`Pict N` mit PNG/JPEG/PDF, PDF über den Windows-PDF-Renderer, durchsichtig), Zeichenabstand `tkern` als haftendes
Textattribut, echte Helvetica-Breiten für Umbruch und Ausrichtung, Füllungen `F`/`F_nn`/`Fwh`, `lsize 0` = ohne Umriss.

Verbindungsprüfung am echten Schema (1204 → 545 Befunde, Beispielprojekt unverändert 16): `sPnt` einer Klemme ist ihre
zweite Seite; `sPnt`-Paare anderer Symbole sind ein Durchgang (Leitung an Symbol oder Beschriftung unterbrochen);
Leitungsenden auf schrägen „//“-Fortsetzungszeichen und auf dicken Sammelleitungen (Bündel) sind gewollt. Offen: 11
„Kurzschluss“ bei Fühlern, deren Klemmen auf einer dicken Gehäuselinie sitzen; Klemmenplan (`terminals.rs`) kennt `sPnt` noch nicht.

Folge für die SPS-Planung: Statt eigener Kontakt-Mechanik (`MKon_A`/`LKon_*`, Abschnitt oben) können Karte, Kanalzeilen
und Boxen auf EWF eigene Arten gehen; dann liest der SPS-Reiter bestehende Schemas direkt, und EWF führt
die Verweise selbst. Entscheid beim Nutzer.

## Umbau 2026-12-01: SPS auf EWF eigene Arten (Entscheid des Nutzers)

Ziel: Boxen, Karten und CPU sehen aus wie im echten Schema und sind mit EWF eigener Verknüpfung gebaut. Der
SPS-Reiter liest jedes Schema mit diesen Arten (auch bestehende), EWF kann die Dateien weiter pflegen.

**Format (gemessen, 165 Blätter):**

| Teil | Art | Bibliotheksname (Firma) | Geometrie | Felder |
|---|---|---|---|---|
| Box | `LAbb_inp` (auch für Ausgänge) | „SPS unten“ (1 Klemme), „SPS oben“, „SPS unten (Pot.frei)“ (2 Klemmen) | 136 × 100, Ursprung = Klemme unten Mitte; Trennlinien 20/40/60/75 | `sAns` Klemme(n), `sBez` Adresse, `sLge` + `sKen` (Verweis, BMK der Karte), `sTx1` DP, `sTx2` Anlage, `sTx3` Beschreibung |
| Kanalzeile | `lMod_NNN` (NNN = Kanal) | „SPS DP“, „SPS DP (Pot.frei) NO“ | 722 × 20 nach unten, Spalten 0/40/120/300/320/720 | `sLge`, `sBez`, `sTx1`, `sAns` (Anschlusspunkt bei x 300), `sTx2` (x 324), `sTx3` (x 522) |
| Karte | `MMod_D` | „SPS MODUL 16/08“, „06“, „04AI/02AO“ | Block 40 breit links, Rahmen 320 um die Zeilen, unten Speiseklemmen | `sKen`, `sTyp` typ/her/bem („Modul (16DI)“), Speiseklemmen `sAns` |
| Kartenverweis im Steckplatz | `LGer`, `ref` → Karte | „E-A Kartenverweis“ | 122 × 32 | `sKen`, `sLge`, `sTyp` |
| CPU | Gerätebild `LGer` (`ref`) + Klemmenblock `MMod_K` | eigene Zeichnung | – | Klemmen 0–21 |

Verknüpfung im `Sym`-Satz: Zeile `mod` = Karte, `sym` = Box; Box `sym` = Zeile; beide `ken` = Kennzeichen der Karte
(`Ken … kind MMod_D`), gleiche `txt` (Adresse), `tx1`–`tx3`, `ans`; auf dem Blatt `Symb ref` = Partner. `sLge` zeigt
die Lage des Partners.

**Etappen:**

1. **Lesen:** `msformat` liest Karten, Kanalzeilen, Boxen und Kartenverweise aus jedem Schema (Station und Steckplatz aus
   der Adresse `AS<n>.Slot<nn>`, sonst aus dem Kartenverweis). SPS-Reiter und E/A-Belegung zeigen das echte Schema.
2. **Verweise und Texte:** `sLge` beider Seiten aus der Partnerlage; Texte von Box und Zeile bleiben gleich (Änderung an
   einer Seite zieht die andere nach), im selben Rückgängig-Schritt.
3. **Symbole:** Bibliothek „Firma SPS“ neu in diesem Stil (eigene Zeichnungen, gleiche Masse): Box unten/oben/Pot.frei,
   Kanalzeile normal/Pot.frei, Kartenkörper je Kanalzahl, Kartenverweis, CPU mit Steckplätzen.
4. **Zeichnen:** Karte setzen = Kartenblatt (Körper + Zeilen + Speiseklemmen an L+/M); Box aus der Bibliothek, Rechtsklick
   „Kanal ▸ Karte ▸ Kanal“ verknüpft (Partner, Texte, Verweise); Adresse nach `AS<Station>.Slot<nn>.<DI|DO|AI|AO><nn>`.
5. **Daten folgen der Zeichnung:** msplc-Modell (Station, Karten, Belegung) wird aus der Zeichnung abgeleitet; Katalog,
   Klemmen und Prüfungen bleiben.
6. **Vorlagen:** SPS-Station und Feldabgang auf die neuen Symbole.

Alte Kanal-Boxen `SPK…` (Strich-Punkt) bleiben als Grafik stehen; es gibt keine Umwandlung (erst seit 2026-11-29 im Einsatz).

**Stand 2026-12-02:** Etappe 1 gebaut. `msformat::session::plcnative` liest Karten, Kanalzeilen, Boxen und SPS-Geräte
(Texte aus dem `Sym`-Satz, siehe Etappe 2);
`mscore::plant::plcnative::derive` leitet Stationen (n-te CPU = `AS<n>`, Träger nach Blatt), Steckplätze und Belegung
ab und speist den SPS-Reiter, die E/A-Belegung und die SPS-Prüfung. Am echten Schema: 2 Stationen, 20 Karten, 165 von
198 Kanälen belegt, 3 Warnungen. Katalog: PCD2.M4560 (aus der Anwenderzeichnung, Handbuch prüfen). Bearbeiten über
die SPS-Befehle ist bei solchen Schemas gesperrt, bis Etappe 2 in die Zeichnung schreibt.

**Etappe 2 gebaut (2026-12-02): Texte und Verweise.**

Befund am echten Schema: Die `Sym`-Sätze von Kanalzeile und Box sind in allen 700 Textfeldern gleich; abweichen können nur
die Texte auf den Blättern (100 Felder auf Kartenblättern, 11 auf Box-Blättern zeigen einen alten Stand). Der `Sym`-Satz
gilt also, das Blatt ist seine Anzeige. Damit verschwanden auch 3 Fehler „Datenpunkt doppelt“, die nur in alten
Blatttexten standen.

* Feldtext an Kanalzeile oder Box geändert (`Session::set_object_text`, Felder `sBez`, `sTx1`–`sTx3`): beide `Sym`-Sätze
  und das Feld der Gegenseite folgen, im selben Rückgängig-Schritt (`plc_text_changed`).
* E/A-Belegung: Datenpunkt und Funktionstext (= Beschreibung `tx3`) schreiben in die Kanalzeile, die Box zieht mit;
  Gerät, Signal und Brücke stehen bei solchen Schemas nicht in der Zeichnung und sind in der Tabelle nur Anzeige.
* Verweise `sLge`: der bestehende Nachlauf (`refresh_cross_refs`, Partner über `Symb ref`) führt sie beim Verschieben nach;
  im echten Schema sind 26 Verweistexte veraltet und werden bei der ersten Änderung korrigiert.
* Prüfung PLC030 „Kanalzeile -734D3 CH0 / Box /90.1 zeigt einen alten Text: Datenpunkt“ (84 am echten Schema);
  „Nachführen“ (`plc.refresh`) schreibt den `Sym`-Text aufs Blatt. Felder, die der `Sym`-Satz nicht führt, bleiben.
* Tests: `native_card_is_read_from_the_drawing`, `native_texts_stay_equal_on_box_and_row`,
  `native_stale_page_texts_are_reported_and_refresh_shows_the_sym_text`, `native_row_shows_where_the_box_moved`
  (Kartenblatt im Test von Hand gebaut, das echte Schema bleibt ausserhalb der Testdaten).
* Kanalzeilen stehen im echten Schema in gesperrten Gruppen (`SBeg_lck`): Felder werden über ihre Symbolnummer gesucht
  (`Session::sym_objects`), Verweis-Nachlauf und Netzberechnung nehmen gesperrte Gruppen mit (`Doc::all_groups`;
  `groups()` bleibt fürs Bearbeiten ohne sie).
* „Nachführen“ legt danach die Grundlage der Kanaltext-Reparatur neu (`follow_reset`): was der Abgleich sichtbar macht
  (z.B. ein doppelter Datenpunkt unter einem alten Blatttext), wird gemeldet, nicht umnummeriert. Am echten Schema:
  111 Texte nachgeführt, 0 Befunde danach, keiner der 173 Datenpunkte verändert. Fassung target/plc-rel10.

**Etappe 3 gebaut (2026-12-02): Symbole im Stil des Anwenderschemas** (Bibliothek „Firma SPS“, Generation 8; die alten
Gruppen C/U/K/N bleiben bis Etappe 4 daneben):

| Gruppe | Ids | Art | Inhalt |
|---|---|---|---|
| B SPS-Boxen | SPB001 unten, SPB002 unten 2 Klemmen, SPB003 oben, SPB004 oben 2 Klemmen | `LAbb_inp` | 136 × 100, Zeilen Klemme / Adresse / Verweis + BMK / DP / Anlage / Beschreibung, Helvetica |
| Z SPS-Kanalzeilen | SPZ001, SPZ002 (2 Klemmen) | `lMod_000` | 720 × 20, Spalten 0/40/120/300/320 |
| M SPS-Karten | SPM… je Kartentyp (`ids_native.json`) | `MMod_D` | Block mit BMK, Typ, Hersteller kurz („SAIA“), „Modul (16DI)“; Rahmen für die Zeilen; unten die Klemmen, die keine Zeile zeigt |
| R SPS-CPU und Träger | SPR… je Typ | `MMod_K` / `MGer_K` | Gehäuse mit Steckplätzen in zwei Reihen (unten von rechts), Feld je Steckplatz für den Kartenverweis |
| V SPS-Kartenverweis | SPV001 | `LGer` | BMK, Verweis, Typ |

Klemmen je Kanalzeile (`row_terminals`): Kanalklemmen und eigener Bezug; nennt der Katalog den Bezug als Beschriftung,
die Klemme direkt nach der Signalklemme, aber nur wenn das für alle Kanäle der Karte gilt (W380: „X0.0 X0.1“, unten
X0.8 X0.9 X1.8 X1.9 wie im Anwenderschema; E165: unten 16 17 18 19). Test
`native_symbols_have_the_kinds_and_terminals_of_the_user_schema`.

**Etappe 4 gebaut (2026-12-02): Zeichnen** (`mscore::plant::plcnatdraw`, `msformat::session::plcnative`):

* **Karte setzen = Kartenblatt.** `plc.sheet typ=…` (oder „Stecken“ im SPS-Reiter, `plc.module aktion=stecken`, und
  `plc.card` bei einem Schema mit Kartenblättern) legt ein Blatt an: Kartenkörper `MMod_D` (Typ in `Sym`-Satz und
  Symbol, Kennzeichen wie jedes Gerät nach Firmenregel) und je Kanal eine Kanalzeile `lMod_NNN` mit `mod` = Karte,
  gleichem Kennzeichen, Adresse `AS<Station>.Slot<nn>.<DI|DO|AI|AO><nn>` (Nummer innerhalb der Klasse) und Klemmen
  (`row_terminals`; Zeile mit 2 Klemmen, wenn der Kanal zwei hat). Ohne Steckplatz der nächste freie; ein belegter
  Steckplatz wird abgelehnt. Station ohne Angabe: die einzige, sonst AS1.
* **CPU und Träger** (`plc.card typ=PCD2.M4560`): Gerät aus Gruppe R an den Zeiger; der Typ steht am Symbol und wird
  von dort gelesen, die n-te CPU ist AS<n>. Karten ohne gezeichnete CPU stehen trotzdem in ihrem Steckplatz.
* **Box verknüpfen** (`plc.link`, Rechtsklick „Kanal ▸ Karte ▸ Kanal“ und Doppelklick-Auswahl wie bisher):
  `Session::plc_link` setzt beide `Sym`-Sätze aufeinander (`sym`), gibt der Box Kennzeichen, Adresse, Texte und Klemmen
  der Zeile, `Symb ref` und `sLge` auf beiden Blättern. Frühere Partner beider Seiten werden gelöst; ein schon
  gezeichneter Kanal wird abgelehnt. Braucht der Kanal 2 Klemmen, wird eine eigene Box (SPB001/003) gegen die mit
  2 Klemmen getauscht (oben/unten bleibt), alles ein Rückgängig-Schritt. Boxen fremder Bibliotheken bleiben, wie sie sind.
* **Lösen** (`plc.unlink`): beide Seiten; die Box verliert Kennzeichen, Adresse, Texte und Klemmen, die Zeile behält ihre.
* Tests `native_card_sheet_and_box_link`, `native_cpu_from_the_library_heads_the_station`.

Offen: Kartenverweis (V) im Steckplatz des CPU-Bilds setzt sich noch nicht selbst; Speiseklemmen werden nicht an L+/M
verdrahtet; Kanalzeilen stehen (anders als im Anwenderschema) nicht in gesperrten Gruppen, sie bewegen sich also nicht mit
dem Kartenkörper.

**Etappe 5 gebaut (2026-12-02): Daten folgen der Zeichnung, Befehle schreiben in sie zurück.** In einem Schema mit
Kartenblättern arbeiten alle SPS-Befehle (`plc.module`, `plc.assign`, `plc.auto`, `plc.config`, `plc.setting`) auf dem
Abbild der Zeichnung (`plcnative::derive`); `plcnatdraw::apply` schreibt den Unterschied ins Schema, ein Rückgängig-Schritt:

* Belegung (zuweisen, lösen, verschieben, automatisch verteilen): Datenpunkt → `tx1`, Funktionstext → `tx3` der
  Kanalzeile, die verknüpfte Box zieht mit (`Session::plc_set_text`);
* Karte umstecken: Adressen aller Kanalzeilen und Boxen auf `AS<n>.Slot<neu>`;
* Karte entfernen: Boxen lösen, Kartenkörper und Kanalzeilen löschen;
* neue Station (`plc.station aktion=neu`) = CPU an den Zeiger; Karte stecken = Kartenblatt (Etappe 4).

Abgelehnt mit Hinweis, weil es so nicht im Schema steht: CPU/Träger ändern (im Schema tauschen), Kartentyp tauschen
(neues Kartenblatt), Brücken, Einstellungen, Gerät und Signal. Die Sidecar-Daten (`kp.plc`) bleiben bei solchen Schemas
unbenutzt. Test `native_commands_write_into_the_drawing`.

**Etappe 6 gebaut (2026-12-02): Vorlagen auf die neuen Symbole** (Generator `firm_templates::build` in
`mscore/src/plant/templates.rs`, in den Firmenordner geschrieben; alte Fassungen gesichert):

* **SPS-Station PCD2:** Schienen L+ / M und die CPU PCD2.M5560 als Gerät mit Steckplätzen (Gruppe R). Karten kommen als
  eigene Kartenblätter („Stecken“). Die CPU hat im Katalog keine Klemmen (Handbuch fehlt), die Speisung bleibt offen.
* **Feldabgang Motor 3~:** statt der alten Kanal-Kacheln drei Boxen ohne Kanal: Freigabe (oben, 2 Klemmen, auf die
  Schützspule), Betrieb (-K1 13/14), Störung (-Q1 97/98), je mit Beschreibung.
* **Box-Text füllt leeren Kanal:** beim Verknüpfen übernimmt eine Kanalzeile ohne Datenpunkt/Anlage/Beschreibung den Text
  der Box (`Session::plc_link`); der Text übersteht den Tausch auf die andere Klemmenzahl.
* **CPU allein ist eine Station:** eine CPU/ein Träger der neuen Bibliothek (`SPR…`) macht ein Schema zum Schema mit
  Kartenblättern, auch ohne Karte (`plcnative::has_native_cpu`); jede CPU ist eine Station (n-te = AS<n>).
* CPU-Symbol: Typ und Hersteller mittig zwischen den Steckplatzreihen (Generation 10).
* Tests `native_box_text_fills_an_empty_channel`, `native_cpu_alone_is_a_station`; 932 Tests grün.

**Offene Punkte aus Etappe 4 erledigt (2026-12-02):**

* **Kartenverweis im Steckplatz** (`plcnatdraw::sync_slot_refs`): je gesteckte Karte ein `SPV001` im Feld ihres
  Steckplatzes im CPU-Bild (nur CPUs der neuen Bibliothek, Lage aus `plcsymbols::station_slot_ref_at`), als Teilsymbol
  der Karte (`link_sub`: Kennzeichen, Verweis aufs Kartenblatt, Typ). Folgt beim Umstecken, fällt beim Entfernen weg;
  läuft nach Kartenblatt, nach jeder SPS-Änderung und bei „Nachführen“ (dort auch für eine später gesetzte CPU).
  Verweise ausserhalb der Steckplatzfelder ohne Karte bleiben stehen. Steckplätze in Trägern bekommen noch keinen.
* **Speisung auf dem Kartenblatt** (`plcnatdraw::supply`), wie im Anwenderschema: Schienen L+ (80 pt unter der Karte)
  und M (200 pt) über das Blatt, Unterbrechungsstellen an beiden Enden; „+“ (die Klemme neben „−“) auf L+, „−“ auf M,
  „L“ der Eingangskarten zu „−“. COM, GND und Uin bleiben offen.
* **Kanalzeilen wandern mit der Karte** (`plcnatdraw::with_rows`, in `Workspace::expand`): wer den Kartenkörper wählt
  (Klick oder Rahmen), wählt ihre Zeilen auf dem Blatt mit; eine Zeile allein bleibt wählbar (Datenpunkt direkt am
  Kartenblatt). Keine gesperrten Gruppen wie im Anwenderschema, weil `_lck` im Editor unwählbar macht.
* Test `native_slot_refs_supply_and_rows_move_with_the_card`.

**Nachtrag 2026-12-02: Träger und CPU-Speisung.**

* Kartenverweise auch in Modulträgern der neuen Bibliothek: Steckplatz → Einheit nach `msplc::layout` (CPU, dann Träger
  in Zeichnungsreihenfolge, `Derived::holder_syms`), Feld nach dem Platz in der Einheit. Test `native_slot_ref_in_the_holder`.
* PCD2.M4560: Klemmenblock X4 aus der Anwenderzeichnung im Katalog (20 D, 21 /D, 7 −, 6/5 WD, 4/3 −, 2/1/0 +);
  Selbstprüfung kennt D, /D, WD. CPU-Symbol mit Klemmen (Generation 11).
* Vorlage „SPS-Station PCD2“ jetzt mit PCD2.M4560 (Klemmen bekannt): „+“ (2) an L+, „−“ (3) an M. PCD2.M5560 hat
  weiter keine Klemmen im Katalog (Handbuch fehlt).
