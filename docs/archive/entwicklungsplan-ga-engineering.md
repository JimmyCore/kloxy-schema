---
status: archived
summary: Building automation engineering roadmap (project folder, data points, function description, BACnet, HMI); continued in ga-engineering.md.
---

# kloxy.ai: Entwicklungsplan GA-Engineering

Prinzipschema, Projektmappe und Netze zwischen Schaltschränken, Funktionsbeschrieb, BACnet, HMI. SPS-Code ist vorerst ausgeklammert.

Status: 2026-11-19, Version 1.2 (Antworten des Nutzers eingearbeitet, Abschnitt 2a; SPS-Code ausgeklammert). Entstanden in einer Fachrunde in drei Durchgängen: Lückenanalyse, Prozess- und Automationssicht, Prüfung des Entwurfs. Beteiligt waren ein HLKS-Spezialist, ein Projektleiter GA/MSRL, ein SPS-/GA-Entwickler und der Software-Engineer. Noch nichts gebaut.
Bezug: baut auf [katalog-prinzipschema-plan.md](katalog-prinzipschema-plan.md) auf. Die CAD-Seite (Geräte, Artikel, Querverweise, Texte, Symbole) steht in [cad-kern-plan.md](cad-kern-plan.md). Dessen Phasen 1–3 (Katalog, Anlagenmodell) bleiben gültig. Die Phasen 4–8 gehen in diesem Plan auf (Abschnitt 13).

## 0. Kurzfassung

- **Ziel:** Jede Information wird einmal erfasst. Prinzipschema, Elektroschema, Datenpunktliste, Funktionsbeschrieb, Listen, BACnet-Objekte und HMI-Bilder entstehen daraus oder werden dagegen geprüft.
- **Der grösste Hebel liegt bei den Listen und Dokumenten, nicht beim Schema allein.** Sie müssen auch funktionieren, wenn der GA-Unternehmer den Schrank selbst zeichnet oder ein Kollege in EWF arbeitet.
- **Drei Dinge machen das Werkzeug im Büro unverzichtbar:**
  1. eine Datenpunktliste fürs ganze Projekt, die immer zum Schema passt und als Excel hin- und zurückgeht
  2. „Typical einsetzen“: Aggregate, Datenpunkte, Elektro-Bausatz und FB-Kapitel in einem Schritt, mit überall gleichen Nummern
  3. ein Änderungsnachweis über alle Dokumente seit Ausschreibung bzw. Freigabe (Grundlage für Nachträge und Abnahme)
- **Wichtigste Korrektur am heutigen Stand:** Das Anlagenmodell gehört zum **Bauvorhaben** (Projektmappe über mehrere `.ewf`), nicht zu einer einzelnen `.ewf`. Datenpunkte werden **Instanzen mit fester ID und eingefrorener Adresse**.
- **SPS-Code ist vorerst ausgeklammert** (kommt evtl. später). Das Modell bleibt dafür offen. Sicherheitsfunktionen bleiben fest verdrahtet, die KI darf sie nicht anfassen.
- **Laufende Projekte zuerst:** Bestehende `.ewf` werden eingelesen. Das Modell entsteht so aus dem Bestand, nicht durch Formulare.
- **Reihenfolge:** Release 1 (E1 Fundament + E2 Listen/Excel) für laufende Projekte → Release 2 (E3 Typicals + FB) für neue Projekte ab Vorprojekt → E4 Prinzipschema und E5 Schränke/Netze → E6 BACnet-Export voll → E7 Funktionsmodell voll → E8 HMI → E9 IBN.

## 1. Befund: was fehlt

| Bereich | Heute | Lücke |
|---|---|---|
| Projektstruktur | ein Sidecar `<Name>.schemagpt.json` je `.ewf`, darin `plant` | Ein Bauvorhaben hat 1 `.ewf` je Schrank und 1–2 Prinzip-Dateien. Jede Datei ist eine Insel: keine projektweite DP-Liste, keine Prüfung auf doppelte Adressen, kein Umbenennen über Dateien hinweg |
| Datenpunkte | Ist aus der Verdrahtung (`session/datapoints.rs`), Soll aus den Katalogvorlagen | Keine Instanzen. Die Nummern werden bei jedem Lauf neu gezählt (`format!("{}{:02}")`). Die Vorlagen haben keinen Rollen-Schlüssel. `channel_of` macht aus jedem UI einen AI. Der Buchstabe kommt aus dem Gerät (Schütz → R) statt aus der Rolle, deshalb meldet der Abgleich Soll „B“ gegen Ist „R“ systematisch als Abweichung. Es fehlen Signal, Skalierung, Einheit, Wirksinn, Alarmklasse, Trend und Status |
| AKS | Buchstaben A/B/R/S/X/Y fest im Code | kein Profil je Bauherr (Stufen, Trennzeichen, Stellen, Textlänge, Spaltenvorlage, Prioritäten) |
| Katalog | 18 AKS-Typen als Entwurf | fachliche Fehler (Abschnitt 3.5); keine Funktionstypen, Typicals, Registerlisten, Modulregeln, Medien |
| Prinzipschema | nur ein Blatttitel | Es fehlen Blattart, Rohrwerkzeug, Medien, Fliessrichtung, Einbinden, DP-Kreise, die Verknüpfung Stempel ↔ Aggregat und der Typical-Ausschnitt |
| Schränke/Netze | `+Ort`, Bauteilliste je Schrank, Schrank-Ansicht | Es fehlen: Schrank-Objekt, Einspeisung HV → UV → AS, Abgänge, schrankübergreifende Kabel und Signale, Querverweise zwischen `.ewf`, Bus-Segmente, IP-/Adressplan, Steuerspannungsbilanz. Die AS wird nur über ein Namensmuster erkannt |
| Funktionsbeschrieb | nichts | kein Funktionsmodell, kein Text, keine Word-Ausgabe |
| BACnet/HMI | nichts | kein EDE, keine Anlagenbilder (SPS-Code vorerst ausgeklammert) |
| Prozess | Revisionen je `.ewf` | Es fehlen: Phasenstatus (SIA 108), Einfrieren ab Ausschreibung, Planliste über die Mappe, Excel-Import und -Rückläufer, Mengengerüst, Motorenliste, IBN-Protokolle |

## 2. Entscheide der Fachrunde

Wo die Fachleute verschiedener Meinung waren, entscheidet dieser Plan so:

| Frage | Positionen | **Entscheid** |
|---|---|---|
| Rohr-/Kanalnetz als Graph | HLKS: ableiten, nie speichern · PL: Overkill · SPS: für HMI zu fragil | **Aus dem `.ewf` ableiten:** Medium = Linienstil nach der Medientabelle im Katalog (Farbe/Strich/Breite, sieht auch EWF), Richtung = Pfeil `Line_arr`, Ports = `sPnt` des KT-Symbols hinter dem Stempel, **benannt über eine Port-Tabelle je Symbol im Katalog** (AB/A/B, Saug/Druck). Im Sidecar stehen nur Ausnahmen. Alles andere geht auch ohne Prinzipschema |
| Zustandsautomat der Betriebsarten | HLKS: Muss · PL: zeichnet niemand · SPS: nötig für Code | **Er steht im Funktionstyp im Katalog.** Im Projekt gibt es nur Parameter, der Projektingenieur zeichnet nie einen Graphen. **Den Startinhalt liefert die Entwicklung**, der Pflegeaufwand ist in E7 budgetiert |
| Passive Komponenten | HLKS: Datensatz · PL: Grafik genügt | **Zwei Arten.** Armaturen (Absperrung, Rückschlag, Strangregulierventil, Schmutzfänger, SiV) sind nur ein Katalog-Flag „passiv“, der Abgleich meldet sie nicht. Speicher, Wärmetauscher, Register und Druckhaltung sind **Aggregate ohne Elektro**: Sie haben eine AKS-Nummer, Auslegungsdaten und Funktionsrollen („Frostfühler nach Erhitzer“) |
| Leistungsbilanz, Spannungsfall, Selektivität | HLKS: Soll/Kann · PL: Sache des Elektroplaners | **Keine Netzberechnung.** Gebaut werden: Summen je Schrank, Motorschutz ↔ Nennstrom, Icc/Icw ≥ Ik, Leitungsschutz ↔ Querschnitt (Tabellenprüfung) und die **Steuerspannungsbilanz 24 VAC/DC** je Schrank (VA aus den Produktdaten, Trafo, Absicherung). Die liegt beim HLKS-Büro, und hier passieren häufig Fehler |
| Anlage gehört genau einer AS | HLKS: Muss · SPS: zu streng | **Die Regel- und Schutzkreise einer Funktion** liegen auf einer AS. AT und Anforderungen laufen als **Netz-DP** zwischen den AS |
| Funktionsbeschrieb früh oder spät | HLKS: Funktionsmodell Muss · PL: Gerüst früh · SPS: Text nur generiert | **Drei Stufen:** E2 FB-Gerüst ohne Funktionstypen (Kapitel je Anlage, generierte Tabellen). E3 Funktionstypen mit Textbausteinen, Parametern und Rollen. E7 Betriebsarten, Freigaben und Verriegelungen als Daten, Text daraus erzeugt |
| Freitext im FB | PL: Freitextblöcke mit Rückimport · SPS: nur als „nicht codewirksam“ | **Beides:** Freitextblöcke bleiben beim Neugenerieren erhalten, kommen per Word-Inhaltssteuerelement zurück und sind „nicht codewirksam“ |
| Mehrbenutzer auf der Mappe | PL: niemand darf Arbeit verlieren | **Eine Datei je Anlage, Zusammenführen je Feld.** Kollidiert eine Speicherung, werden nicht widersprüchliche Felder automatisch zusammengeführt. Widersprüche zeigt ein Dialog Feld für Feld (meins / deins). Eigene Änderungen werden nie verworfen |
| Excel-Rückläufer | PL: Unternehmer überschreiben gesperrte Spalten trotzdem | **Nie still.** Änderungen in Rücklaufspalten werden übernommen (nach dem Diff). Änderungen in Planerspalten erscheinen **als Vorschlag** und werden nicht ignoriert |
| EDE-Soll und Spaltenprofile je Zielsystem | SPS: früh, mit minimaler AS · PL: später, die Instanzen vergibt der Unternehmer | **Nutzer (2a): Der Planer vergibt die BACnet-Instanzen.** Deshalb kommen Instanzvergabe und EDE-Soll in E2 (mit der minimalen AS aus E1). |
| Katalog-Editor (Oberfläche) | PL: nach hinten, vorerst Datei · Nutzer: Vorlagen sollen pflegbar sein | **Vorlagen früh pflegbar, im Programm (Firmenordner):** Spaltenvorlage der DP-Liste in E2, FB-Gliederung und Textbausteine in E3. Aggregat- und Funktionstypen pflegen Entwicklung und Katalogverwalter vorerst als JSON (Prüfung mit `mscatalog::check`). Deren Oberfläche kommt in E7 |
| Registerlisten (Modbus) | HLKS: Muss · PL: Soll · SPS: je Firmware | **Soll, in E5.** Katalog für die 10–20 häufigsten Produkte. Die KI liest Registerlisten aus dem Hersteller-PDF (Vorschlag, Review). Die Segmenttabelle ist Muss |
| Zahl der Pflichtfelder | HLKS: viele Attribute · PL: höchstens 3–5 je Aggregat | **Alle Felder sind aus der Vorlage vorbelegt, gezeigt wird nur, was abweicht.** Pflicht je Aggregat: Nummer, Bezeichnung, Variante, Leistung |

## 2a. Entscheide des Nutzers (2026-11-19)

| Frage | Antwort | Folge im Plan |
|---|---|---|
| Häufigstes GA-System | **Saia** (PCD, PG5) | festgehalten für später |
| SPS-Code | **vorerst nicht, kommt evtl. später** | Code-Generierung, Bibliotheks-Mapping, Generator-Crate und Saia-Export sind aus dem Plan genommen. Abschnitt 7 behandelt nur noch BACnet/EDE |
| Wer vergibt die BACnet-Instanzen | **der Planer, also der Zeichner selbst** | Instanzvergabe und EDE-Soll kommen in E2. Standard im Profil: „Planer vergibt“. Der Rückläufer betrifft dann vor allem IBN-Status und Endparameter |
| AKS | **erstellt man selber** (kein fest vorgegebenes Bauherren-AKS) | **AKS-Editor im Programm** schon in E1: Stufen, Trennzeichen, Stellen, Buchstaben je Rolle, Textlänge, Spaltenvorlage, Prioritäten. Profile liegen im Firmenordner, ein Projekt wählt eines und friert dessen Version ein. Ein Standardprofil wird mitgeliefert. Bauherren-Profile sind dann einfach weitere selbst erstellte Profile |
| Word-Vorlage FB, typische Excel-DP-Liste | **noch nichts, soll man pflegen können** | kloxy.ai liefert Standardvorlagen (FB nach 4.2, DP-Liste) und macht sie im Programm pflegbar: Spalten in E2, FB-Gliederung und Textbausteine in E3. Für fremde Excel-Listen gibt es nur einen einfachen Spalten-Assistenten |

## 3. Zielbild Datenmodell

### 3.1 Objekte

```text
Projektmappe  (Bauvorhaben: AKS-Profil@Version, SIA-Phase, Katalogstand, Dateien mit Rolle)
 ├─ Ort (+)          Gebäude / Geschoss / Raum / Schrankstandort
 ├─ Anlage (=)  ─ Teilanlage ─ Typical-Instanz
 │    ├─ Aggregat     UUID, AKS-Nr., Typ@Version, Produkt, Variante, Auslegung (P, In, VA, DN, kvs …),
 │    │               elektrisch ja/nein, Bestand (bestehend/neu/ersetzt/rückgebaut), Lieferabgrenzung, Werte-Status
 │    │    ├─ Betriebsmittel   -Q1 -K1 -F1 -T1 … im .ewf (Ken-Text + Fingerabdruck, nie Ken-Nummer)
 │    │    ├─ Prinzip-Stempel  0..1, im Prinzip-.ewf (AKS-Text + Gruppe)
 │    │    └─ Datenpunkt       UUID, Rolle, AKS-Adresse (eingefroren), Klasse, Signal, Skalierung, Einheit,
 │    │                        Wirksinn (NO/NC), Rückmeldequelle (Schütz / FU-Relais / Strömung-Δp),
 │    │                        Alarm (Klasse, Grenzen, Verzögerung), Trend, COV, Rückfallwert,
 │    │                        Herkunft (physisch / Bus / virtuell / Netz-DP),
 │    │                        Status (Entwurf / ausgeschrieben / Nachtrag n / entfallen)
 │    ├─ Anlagen-DP    Brandfall, Not-Aus, Sammelstörung, Betriebswahl
 │    └─ Funktion      Typ@Version, Rollen → DP-UUID, Parameterwerte, Bemerkung (nicht codewirksam)
 ├─ Schrank          HV / UV / AS, Ort, .ewf (oder „vom Unternehmer“), gespeist von Abgang, Absicherung, Ik, Netzform, Notstrom
 │    ├─ Abgang        Soll: Schutzorgan, In, Ziel = Aggregat | Schrank   ·   Ist: aus dem Elektroschema
 │    ├─ Steuerspannung  Trafo/Netzteil, Absicherung, Summe VA der versorgten Antriebe und Fühler
 │    └─ Automationsstation  Kennzeichen, Device-Instanz, Anlagen ─ Modul (Katalog) ─ Kanal ◄── DP
 │                           (Bindung: AS-Kennzeichen + Pin-Name)
 ├─ Netz-DP          AT, Wärme-/Kälteanforderung, Sammelstörung zwischen AS (Quelle → Ziele)
 ├─ Verbindung       schrankübergreifendes Kabel oder Signal: Quelle (Datei, Gerät, Klemme) → Ziel
 └─ Netzsegment      BACnet/IP, MS/TP, Modbus RTU/TCP, M-Bus, MP-Bus, KNX, DALI: Master, Teilnehmer, Adresse, Parameter
```

### 3.2 Quelle der Wahrheit

| Information | Besitzer | Abgeleitet oder geprüft in |
|---|---|---|
| Typdaten; DP-, Funktions-, Port- und Registervorlagen; Medien; Modulregeln; AKS-Profile; Einheiten → BACnet-Unit-Code; State-Text-Tabellen | Katalog (ab Phase 41 je Projekt eingefroren) | Modell |
| Identität von Anlage, Aggregat und DP; Auslegung; Funktionen und Parameter; Lieferabgrenzung | Projektmappe (Anlagenmodell) | Prinzip, Elektro, alle Listen, Funktionsbeschrieb, Exporte |
| Soll-Zuordnung Aggregat → Abgang, Anlage → AS, Bus-Adressen | Projektmappe | Elektro (Ist), Abgleich |
| Hydraulische Topologie, Lage der Symbole | Prinzip-`.ewf` (Geometrie und Linienstil) | abgeleiteter Graph, Fühlerrollen, HMI |
| Verdrahtung, Klemmen, Kanalbelegung, Schutzorgan-Artikel, Kabel im Schrank | Elektro-`.ewf` | Ist-DP, Klemmenplan, Kabelliste |
| Ik, Einspeisung, Trassenlängen | Elektroplaner (Excel-Import) | Plausibilität |
| Hardware-Adresse, BACnet-Instanz (falls vom Unternehmer), IP, IBN-Status, Endparameter | Rückläufer des Unternehmers (Excel-Import mit Diff) | as-built, Revision |

### 3.3 Regeln für IDs und Nummern

1. **Aggregate und DP haben eine UUID.** Sie steht in Excel (versteckte Spalte), im EDE (`keyname` bzw. herstellerspezifische Spalte, **nicht** in der Description: dort steht der Klartext, und die Leitsysteme haben Längengrenzen) und in den HMI-Elementen. Ein Rückläufer wird nur über diese ID zugeordnet, nie über die Zeilenreihenfolge.
2. **Eine AKS-Adresse wird einmal vergeben und nie neu gerechnet.** Ein neuer DP bekommt die nächste freie Nummer. Ein gestrichener behält seine Nummer als „entfallen“, wie heute die Aggregate (`plant.rs`, `retired`). Das Format (PU01/P001, Trennzeichen) kommt aus dem AKS-Profil.
3. **Der Funktionsbuchstabe hängt an der Rolle, nicht am Gerät.** Intern hat jeder DP eine Klasse nahe ISO 16484-3 (BI, BO, AI, AO, MSI, MSO, Zähler, Wert), den AKS-Buchstaben liefert das Profil. Die Ist-Ableitung aus der Verdrahtung übernimmt den Buchstaben vom Soll und prüft nur Klasse und Kanaltyp. Die heutige Heuristik bleibt nur als Rückfall für Schemata ohne Modell.
4. **Der Kanaltyp kommt aus der DP-Klasse (Soll), nicht aus dem Pin-Namen.** Ein UI kann DI oder AI sein.
5. **Bindungen speichern Identität, nie Lage:** DP → (AS-Kennzeichen-Text, Pin-Name), Aggregat → Betriebsmittel über **die AKS am Gerät** (Standard `sTx1`), nicht über das BMK. Das BMK vergibt EWF nach Pfad, und es ändert sich beim Verschieben (Nutzer, 2026-11-20). Rückfall ohne AKS: Ken-Datensatz + Fingerabdruck. Wird eine Bindung nicht gefunden, entsteht ein Befund, es wird nicht geraten.
6. **Ab Phase 41 ist der Katalogstand eingefroren.** Die verwendeten Einträge werden in die Mappe kopiert (Archiv, keine Arbeitskopie). Eine spätere Katalogänderung erscheint als Vorschlag („PU-ec v4 verfügbar: + X Betriebsstunden“). Wird sie übernommen, bekommen die neuen DP den Status „Nachtrag n“.
7. **BACnet-Objektinstanzen werden an (DP-UUID, Device) eingefroren.** Wechselt ein DP die AS, bekommt er eine neue Instanz, und es entsteht ein Befund.
8. **Werte-Status:** Jeder Auslegungswert ist „angenommen“ oder „bestätigt (von, Datum)“. Angenommene Werte erscheinen in Listen und im FB als „prov.“. Das ersetzt die Pendenzenliste.

### 3.4 Ablage (Vorschlag)

```text
<Projektordner>/
  mappe.schemagpt.json          Mappe: Dateien + Rolle (Schrank / Prinzip / Los), AKS-Profil@Version, Phase, Schränke, AS, Segmente
  mappe.schemagpt/
    anlagen/H12.json            je Anlage: Aggregate, DP, Funktionen, Netz-DP (eine Datei je Anlage)
    verbindungen.json           schrankübergreifende Kabel und Signale
    katalog-stand/              eingefrorene Katalogeinträge (ab Phase 41)
    ausgaben/                   letzte Exporte mit Prüfsumme (Basis für den Diff beim Rückläufer)
  ZL01.ewf + ZL01.schemagpt.json  Schema + blattbezogener Sidecar (Blattarten, Attribute, Ausnahmen)
```

- **Mehrbenutzer auf dem Netzlaufwerk:** atomar speichern, Versionsprüfung statt Sperrdatei (wie im Katalog), eine Datei je Anlage. Bei einer Kollision wird **je Feld zusammengeführt**: Was sich nicht widerspricht, kommt automatisch zusammen. Widersprüche entscheidet der Nutzer Feld für Feld. Dazu ein weicher Hinweis „H12 offen bei A. Muster seit 10:12“, der nichts sperrt. Testfall: Niemand verliert eigene Änderungen.
- **Eine einzelne `.ewf` ohne Mappe** bleibt voll nutzbar (implizite Mappe mit einer Datei). Der heutige `KProject.plant` wird beim ersten Öffnen in einer Mappe einmal übernommen (mit Sicherung).
- Ins `.ewf` kommt weiterhin nichts Fremdes (Architektur-Regel 3).

### 3.5 Korrekturen am Startkatalog (aus der Fachprüfung)

- **Als AKS-Typ streichen:** FU, HS, RS, LA. Das sind Betriebsmittel (-T1, Wahlschalter, Reparaturschalter, Leuchte). Ihre DP hängen am Motor-Aggregat („Wahlschalter nicht Auto“, „Reparaturschalter aus“) oder an der Anlage. Der FU bleibt als **Produkt** mit Registerliste.
- **PU/VE:** Varianten direkt / FU im Schrank / **EC mit integriertem FU (Standard)** / nur Bus, dazu eine Doppelpumpe. Die Betriebsrückmeldung ist „B“ mit Attribut Rückmeldequelle. Nur Strömung/Δp erkennt Trockenlauf oder Riemenriss. Virtuelle DP: Betriebsstunden, Schaltspiele.
- **RV:** „auf-zu“ wird ein eigener Typ (Motorventil). Parameter DN, kvs, Notstellfunktion (entscheidend für Frost) und Rückmeldung 2–10 V. Dazu eine Bus-Variante (Energy Valve).
- **KL** mit Parameter Federrücklauf. **BK:** Endlagen Auf und Zu sind beide Pflicht, Störung ist ein virtueller DP aus der Laufzeitüberwachung, dazu eine Bus-Variante.
- **TF:** Sensortyp (Pt1000, Ni1000, NTC, 0–10 V, 4–20 mA) und Messort. **TW und STB** getrennt, der STB ist verriegelnd und fest verdrahtet. **FS** auch analog. **FI** ist passiv und wird von DW/DD überwacht.
- **WZ:** Impuls ist ein **Zähleingang** (eigene Klasse). Elektro-, Wasser-, Gas- und Kältezähler ergänzen.
- **Fehlende Typen:** WP, Kessel, FW-Übergabe, Kältemaschine, Feuchte, CO₂/VOC, Wasserdruck, Durchfluss, Strömungswächter, Befeuchter, Leckage, Hebeanlage, Enthärtung, Zirkulation. Als **Aggregat ohne Elektro:** Speicher, Wärmetauscher, Register, Druckhaltung.
- **Stör- und Sicherheitsmeldungen im Ruhestrom (NC):** Der Wirksinn ist Teil der Vorlage.

## 4. Funktionsbeschrieb

### 4.1 Funktionstyp und Funktionsinstanz

Gleiches Muster wie Aggregattyp und Aggregat:

| Ebene | Ort | Inhalt |
|---|---|---|
| **Funktionstyp** | Katalog, versioniert | Rollen (Schlüssel, Klasse, Pflicht, Quelle lokal/Netz/Bus); Parameter (Einheit, min/max/Standard, Eigentümer Planer/Unternehmer/Betreiber, bedienbar); Textbausteine DE/FR mit Platzhaltern; ab E7 Betriebsarten mit Rang, Freigaben, Verriegelungen, Alarme, Sicherheitsbezug |
| **Funktionsinstanz** | Mappe, je Anlage | Typ@Version, Rolle → DP-UUID, abweichende Parameterwerte, Bemerkung (nicht codewirksam) |
| **Typical** | Katalog | Aggregate mit Rollen, Funktionen, Elektro-Bausatz, Prinzip-Ausschnitt; ab E9 auch IBN-Prüfschritte |

**Prioritäten** (Belegung im AKS-Profil, Vorschlag):

| Rang | Quelle | BACnet-Prio |
|---|---|---|
| 1 | Sicherheit fest verdrahtet (STB, Brandfall, Not-Aus) | elektrisch, Software meldet nur |
| 2 | Frostschutz in Software | 5 |
| 3 | Notbedienebene vor Ort | Hardware, Rückmeldung |
| 4 | Hand aus der Leitebene (z.B. bewusstes Aus für Wartung) | 8 |
| 5 | Sonderbetrieb (Stützbetrieb, Nachtauskühlung) | 10–12 |
| 6 | Automatik/Zeitprogramm, **Blockierschutz** (läuft nur im Zustand Aus und übersteuert nie ein Hand-Aus) | 16 |

**Ausdrücke** für Freigaben und Verriegelungen schreibt man in einer kleinen, eigenen Sprache über Rollen und Parameter, z.B. `pump_flt -> valve = 0` oder `pump and not pump_fb for 30s -> alarm(2)`. Sie werden geparst und geprüft und erscheinen als Satz im FB und als Testfall. Beispiel im Anhang A.

### 4.2 Inhalt je Anlage (damit der Unternehmer ohne Rückfragen programmieren kann)

1. Zweck, versorgte Zonen, Verweis auf Prinzipschema/Blatt
2. Aggregate mit AKS-Adresse *(Tabelle, generiert)*
3. Betriebsarten und Prioritäten, Reparaturschalter
4. Freigaben und Sperren: Zeitprogramm, Anforderung, Aussentemperatur, Sommer/Winter
5. Ein- und Ausschaltsequenz mit Zeiten
6. Regelkreise: Regelgrösse, Stellglied, Sollwert/Kennlinie in Zahlen, Grenzen, wer verstellen darf *(Tabelle)*
7. Alarme: DP, Grenzwert, Verzögerung, Klasse, Reaktion, Selbsthaltung, Quittierung *(Tabelle)*
8. Sicherheit: Frost, STB, Brandfall, Not-Aus, Lastabwurf bei Notstrom (fest verdrahtet oder Software)
9. Verhalten bei Fühlerausfall, Busausfall, Netzwiederkehr (gestaffelter Wiederanlauf)
10. Blockierschutz, Laufzeitausgleich, Betriebsstunden, Energiemessung, Trends
11. Fremdsteuerungen: wer regelt, welche DP laufen über Bus
12. offene Punkte und Annahmen („prov.“-Werte), sichtbar markiert

Grundregel: Jede Zahl steht mit Einheit da, jeder DP wird über seine AKS-Adresse referenziert. So können FB und DP-Liste nicht auseinanderlaufen. Das FB-Gerüst in E2 liefert die Punkte 1, 2, 6, 7 und 12 als generierte Tabellen. E3 ergänzt die Texte aus den Funktionstypen, E7 die Punkte 3–5 und 8–9 aus dem Funktionsmodell.

### 4.3 Ausgabe und Ablauf

- Bearbeitet wird im Werkzeug, Word ist nur die Ausgabe: `.docx` aus einer `.dotx`-Vorlage (Büro oder Bauherr), PDF zur Freigabe, DE/FR.
- Generierte Teile sind gesperrt. Abweichen geht über Parameter oder bewusst über „vom Typical lösen“, was im FB vermerkt wird.
- **Freitextblöcke** stehen in Word-Inhaltssteuerelementen (Tag = Block-ID). So kommen Kommentare und Ergänzungen aus Word zurück. Generierte Teile werden beim Rückimport nie übernommen.
- **Index:** Der FB-Index hängt an der Modellrevision. Änderungsverzeichnis und Randstriche entstehen aus dem Diff zum letzten freigegebenen Index.
- Status *zur Prüfung → freigegeben* (Datum, Visum). Danach nur noch per Änderungsantrag mit Kennzeichen „Kostenfolge“.
- **Prüfsumme** über Typ@Version und Werte: im FB als Fussnote und in der Description des Device- bzw. Structured-View-Objekts. Passen FB und BACnet-Konfiguration nicht mehr zusammen, sieht man es sofort.

## 5. Prinzipschema

| Funktion | Umsetzung | EWF |
|---|---|---|
| Blattart „Prinzip“ | Sidecar je Blatt. Netze, Verbindungsprüfung, Simulation und Klemmenplan lassen solche Blätter aus | `.ewf` unverändert |
| HLK-Symbol setzen | als **Stempel** `Obj Pict type stm` + `Ext symbol KTxxx` wie in EWF eigenen Blättern, mit AKS-Beschriftung; Stempel und Text **gruppiert** (falls das Format Gruppen hat, Prüfung in E4.0), sonst Nähe als Rückfall | wie EWF KT-Blätter |
| Rohrleitung (Werkzeug R) | Medium aus der Medientabelle des Katalogs (VL rot, RL blau, ZUL/ABL/AUL/FOL, Kälte, TW …) = Farbe/Strich/Breite; Linienmodi aus `linemode.rs` | normale `Line`/`Poly` |
| Fliessrichtung | Pfeil auf dem Segment, automatisch in der Mitte | `Line_arr` |
| Einbinden ins Rohr | Symbol auf eine Leitung ziehen → Leitung wird an den Ports aufgetrennt | Linien werden geteilt |
| DP-Kreise | je Soll-DP ein Kreis oder Fähnchen am Symbol („S01 B01 A01 Y01“), aus dem Modell nachgeführt, ein-/ausblendbar | Oval + Text |
| Typical-Ausschnitt | „Heizgruppe gemischt“ setzt Stempel, Rohre, Beschriftungen und DP-Kreise und legt Aggregate, DP und Funktionen an | wie Firmenmakro |
| **Abgeleiteter Graph** | Ports = `sPnt` des Bibliothekssymbols, transformiert mit dem Stempelrahmen und **benannt über die Port-Tabelle im Katalog** (welcher Punkt AB/A/B, Saug/Druck). Kanten = Linienzüge, Medium = Linienstil, Richtung = Pfeil. Wird nie gespeichert. Daraus: Fühlerrolle (VL nach Mischpunkt), Plausibilität (Pumpe ohne Rohr, Mediumwechsel ohne Wärmetauscher), Fluss-Animation im HMI | nur lesend |
| Ausnahmen | z.B. eine Linie in fremder Farbe, die trotzdem Vorlauf ist: im Sidecar mit Fingerabdruck; findet er nichts, gibt es einen Befund | Sidecar |
| Einlesen bestehender Blätter | EWF KT-Blätter: AKS-Texte und Stempel werden Vorschläge für Aggregate, Linienfarben werden Medien | ändert nichts ohne Bestätigung |
| Ziehen und Ablegen | Katalog/„Im Projekt“ → Prinzip- oder Elektroblatt. Wird ein Projekt-Aggregat auf das andere Blatt gezogen, entsteht nur die fehlende Ansicht | (alter Plan, Phase 5) |

**Das Prinzipschema ist optional:** Typicals, DP-Liste und FB funktionieren ohne Prinzipblatt. Das Prinzipblatt macht das Modell sichtbar und ist die Grundlage für das HMI.

## 6. Projektmappe und Netze zwischen Schaltschränken

Typische Grössen (Annahme): klein 1 Schrank / 1 `.ewf`; mittel 2–6 Schränke / 1 `.ewf` je Schrank + 1–2 Prinzip; gross 10–40 Schränke und mehrere Lose.

| Stufe | Inhalt | Prio | Etappe |
|---|---|---|---|
| Mappe | `.ewf` mit Rolle, ein Anlagenmodell, AKS-Profil, Phase, Katalogstand; projektweit DP-Liste, Mengengerüst, Motorenliste, Planliste; Prüfung doppelter Adressen; Umbenennen über alle Dateien | Muss | E1/E2 |
| Schrank und AS minimal | Schrank: Name, Typ HV/UV/AS, Ort, `.ewf` oder „vom Unternehmer“. AS: Kennzeichen, Modultyp, Device-Instanz, zugeordnete Anlagen | Muss | E1 |
| Schrank voll | gespeist von, Absicherung, Ik, Netzform, Notstrom, IP-Schutzart | Muss | E5 |
| Abgänge | Soll im Modell (Aggregat → Schrank/Abgang), Ist aus dem Elektroschema (Schutzorgan in der Spalte des Aggregats), Befund bei Abweichung; Verbraucherliste und Summe je Schrank; Motorschutz ↔ Nennstrom, Leitungsschutz ↔ Querschnitt, Icc/Icw ≥ Ik | Muss | E2 (Listen, Prüfungen) / E5 (Soll-Abgänge) |
| Steuerspannungsbilanz | 24 VAC/DC je Schrank: Summe VA aus den Produktdaten, Trafo/Netzteil, Absicherung | Muss | E2 |
| Einspeisebaum | Übersicht HV → UV → AS → Aggregate als Baum in der linken Spalte und als generiertes Übersichtsblatt | Soll | E5 |
| Schrankübergreifende Verbindungen | Kabel und Signale (Freigabe, Brandfall, Sammelstörung) als Liste in der Mappe. **Querverweistexte beidseitig automatisch** („→ =H12+ZL02/14.3“ als normaler Text), Kabelliste mit beiden Enden, Befund, wenn eine Seite fehlt | Soll | E5 |
| AS voll | Modultypen aus dem Katalog, Kanäle, Reserve in %, E/A-Bestückung, Kanalvorschlag | Muss | E2 (Reserve, Mengengerüst) / E5 (Kanalvorschlag) |
| Netz-DP | AT, Wärme-/Kälteanforderung Verbraucher → Erzeuger, Sammelstörung über AS-Grenzen | Soll | E5 |
| Bus-Segmente | Tabelle Segment / Medium / Master / Teilnehmer / Adresse / Baud / Parität / Abschluss; BACnet-Netznummer, BBMD, Subnetz/VLAN; Prüfung auf doppelte Adressen und Grenzen (MP-Bus max. 8, Modbus 1–247, M-Bus-Lasten); IP-Liste für die IT des Bauherrn | Muss (Tabelle), Soll (Grenzen) | E5 |
| Bus-DP | Ein Produkt mit Registerliste (je Firmware) und Variante „Bus“ erzeugt die Bus-DP für die benötigten Rollen und prüft sie | Soll | E5 |
| Selektivität, Kurzschluss, Spannungsfall | nicht bauen; Ik vom Elektroplaner übernehmen | – | – |

## 7. BACnet und EDE

**SPS-Code ist vorerst nicht Teil des Plans** (Nutzer, 2026-11-19: kommt evtl. später). Das Modell bleibt dafür offen: stabile IDs, Rollen, Klassen und Parameter sind so angelegt, dass ein Code-Export später darauf aufsetzen kann.

### 7.1 Exporte

| Export | Was | Weg | Etappe |
|---|---|---|---|
| Excel nach Spaltenvorlage | DP-Liste in der Spaltenvorlage des gewählten AKS-Profils | `msoffice` | E2 |
| **BACnet EDE (Soll)** | Objektname = AKS, Description = Klartext, UUID in `keyname`, Instanz eingefroren an (DP-UUID, Device), Units, State-Texte | CSV nach EDE-Vorlage + State-Text- und Unit-Datei | E2 |
| **BACnet EDE (voll)** | zusätzlich COV, Grenzen, Notification Classes, Trends, Schedules, Structured Views; Prüfung von Namenslänge und Eindeutigkeit | wie oben | E6 |

### 7.2 BACnet-Regeln

- Objekttyp aus der DP-Klasse: BI/BO/AI/AO/MSI/MSO/MSV, Sollwerte AV/BV/MSV, Zähler AI/AV. Dazu Schedule + Calendar, Trend Log, Notification Class je Alarmklasse und Structured View mit der Hierarchie aus dem AKS.
- Die Device-Instanz folgt einem Schema im Profil (z.B. Gebäude·1000 + AS). Die Objekt-Instanz läuft fortlaufend je Typ und Device und wird an (DP-UUID, Device) eingefroren. Ob Planer oder Unternehmer die Instanzen vergibt, legt das Profil fest. Im Büro vergibt sie der Planer (2a).
- Objektname = AKS-Adresse, projektweit eindeutig. Die Längengrenze des Leitsystems kommt aus dem Profil und wird geprüft. COV- und Trend-Standards je Klasse ebenfalls aus dem Profil.
- Modbus-Registerliste je Produkt und Firmware: Adresse (ausdrücklich 0- oder 1-basiert), Funktionscode, Datentyp, Wort-/Bytefolge, Faktor, Einheit, R/W, Rolle.

## 8. HMI aus dem Prinzipschema

- **Austauschpaket** je Anlage: `anlage.svg` (Element-IDs = stabile UUIDs; Basis ist der vorhandene SVG-Export `msformat/svg.rs`) und `bindings.json` (Element → DP-UUID, BACnet-Referenz, Faceplate, Zustandstabelle). Das Paket braucht die Geometrie des Prinzip-`.ewf`. Es entsteht deshalb in `msproject`.
- **Zustandstabelle je Symboltyp** im Katalog (Pumpe aus/ein/Störung/Hand, Ventil in %, Klappe auf/zu). Ein Rohr „fliesst“, wenn die Pumpe läuft und der Pfad offen ist. Das wird aus dem Graphen abgeleitet (Abschnitt 5).
- **Faceplates je Funktionstyp** entstehen automatisch: Rollen, bedienbare Parameter, Betriebsart, Alarme, Trend-Link.
- **Bildausschnitt 16:9 je Anlage** statt des ganzen Prinzipblatts. Die Beschriftungen kommen aus den DP, nicht aus Freitext.
- **HMI-Editor** als eigenes Produkt auf denselben Crates (`mscatalog`, `msga`). Layout-Anpassungen speichert er als Überschreibungen je ID, ein neuer Export überschreibt die Handarbeit nicht.
- Zielformate in dieser Reihenfolge: SVG+JSON (Web/HTML5, eigener Editor) → TwinCAT HMI → Niagara PX / WinCC OA → Desigo CC/novaPro nur über Vorlagen + EDE (Annahme). Bei Saia zusätzlich prüfen, ob sich Seiten für den Saia Web Editor erzeugen lassen (in E0 klären).

## 9. IBN und as-built

| Stufe | Inhalt | Etappe |
|---|---|---|
| DP-Testprotokoll (Punkt-zu-Punkt) | je DP Feldgerät ↔ Klemme ↔ Kanal ↔ BACnet ↔ HMI; Wirksinn, 4/12/20 mA → Erwartungswert, Alarm auslösen; Excel hin und zurück über die DP-UUID | E2 |
| Fest verdrahtete Ketten | `session/sim.rs` erweitern: DO der AS treibt die Spule, der Hilfskontakt speist den DI; STB/Frost/Not-Aus/Brandfall und Ruhestrom ohne Software prüfen | E7 |
| Brandfall-Testmatrix | BMA-Gruppe → Anlagen/BK/VE, aus dem Funktionsmodell | E7 |
| Funktionstests | Given/When/Then aus Betriebsarten, Verriegelungen und Alarmen; jeder Übergang abgedeckt | E9 |
| Virtuelle IBN | BACnet-Testtreiber (Out_Of_Service + Present_Value) gegen eine AS im Büro; Prozessmodelle PT1 aus Graph + Auslegung | E9 (Kann) |

Die Ergebnisse werden je DP und Funktion mit Status und Visum zurück ins Modell geschrieben. Daraus entsteht der as-built-Stand.

## 10. KI: wo sie hilft, wo sie gesperrt ist

| Sinnvoll (immer als grüner Vorschlag mit Review) | Gesperrt |
|---|---|
| „Setze eine Heizgruppe gemischt in =H12“ (Typical über `agent_tools`) | Elemente mit Sicherheitsbezug erzeugen oder ändern (für die KI schreibgeschützt) |
| Freitext-FB oder Excel-DP-Liste eines Altprojekts → Vorschlag für Aggregate, DP und Funktionen | Grenzwerte und Parameter erfinden (nur aus Katalog, Vorlage oder Nutzer) |
| Registerliste aus Hersteller-PDF → Tabelle für den Katalog | SPS-Code schreiben |
| Review: fehlende Rollen, Widersprüche FB ↔ Elektro ↔ DP-Liste | Alarmklassen herabstufen |
| Rückläufer abgleichen, Testfälle vorschlagen, Freitextblöcke glätten | direkt in Exporte schreiben (die KI ändert nur das Modell) |

## 11. Etappen

Grösse: **S** wenige Sitzungen · **M** etwa eine Woche · **L** mehrere Wochen. Jede Etappe endet wie bisher mit grünen Tests, Korpus-Round-Trip, Screenshots 1280×720 und 1024×640 und einem Eintrag in ROADMAP.md.

| Etappe | Inhalt | Ergebnis | Grösse | abhängig |
|---|---|---|---|---|
| **E0 Klären** | offene Fragen (Abschnitt 15); Formatprüfung: Gruppen in EWF, Drehung der Stempel in den KT-Blättern, `sPnt` der KT-Symbole lesbar | Entscheide in diesem Dokument | S | – |
| **E1 Fundament** | Projektmappe (Datei, Rollen, eine Datei je Anlage, Versionsprüfung mit Zusammenführen je Feld, Übernahme von `KProject.plant`); Aggregat- und DP-Instanzen mit UUID, eingefrorener Adresse, Status, Bestand, Werte-Status; Rollen-Schlüssel in `DatapointTemplate`; Klasse statt Buchstabe; **AKS-Profil selbst erstellen:** Editor im Programm (Stufen, Trennzeichen, Stellen, Buchstaben je Rolle, Spaltenvorlage), Standardprofil mitgeliefert, Profil je Projekt wählbar; Ist-Abgleich über Rolle und Bindung, Kanaltyp aus dem Soll; Schrank und AS minimal; Korrekturen am Startkatalog (3.5); Typical-Struktur nur als Datenmodell; **Einlesen aus `.ewf`** (Aggregate, DP und Bindungen aus Spaltentiteln und Verdrahtung; erst Plan, dann übernehmen); für fremde Excel-DP-Listen nur ein einfacher Spalten-Assistent | ein Modell fürs ganze Bauvorhaben, DP mit fester Identität, laufende Projekte sind drin | M–L | Katalog-Phasen 1–3 |
| **E2 Listen und Excel** | projektweite DP-Liste als `.xlsx` (versteckte ID-Spalte, Kopf mit Projekt/Index/Datum, gesperrte Planerspalten, Spaltenvorlage; kloxy.ai liefert eine Standardvorlage, **im Programm pflegbar**); **Rückläufer-Import mit Diff** (Planerspalten als Vorschlag); Reiter „Abgleich“ (steht seit 2026-11-19: `panels/reconcileui.rs`, Umbenennen-Dialog `shell/renameui.rs`) um DP-Befunde und die Diff-Ansicht des Rückläufers erweitern; Mengengerüst VDI 3814 je Anlage/Schrank/AS mit Reserve und Diff zwischen Indexständen; Motoren-/Verbraucherliste mit Summe je Schrank; Steuerspannungsbilanz 24 V; Feldkabelliste mit Kabeltyp-Regel je Klasse; Beschriftungs-CSV; Planliste und Plansatz-PDF mit Deckblatt; Prüfungen Motorschutz ↔ Nennstrom, Leitungsschutz ↔ Querschnitt, Kanalreserve; **FB-Gerüst** `.docx` aus einer mitgelieferten, pflegbaren Standardvorlage (Gliederung 4.2, Kapitel je Anlage, generierte Tabellen, Freitextblöcke); **BACnet-Instanzvergabe durch den Planer und EDE-Soll** (Einheiten → Unit-Code, State-Texte im Katalog); DP-Testprotokoll | Abtippen entfällt, Grundlage für Offerte, LV-Mengen, Ausführung | M–L | E1 |
| **E3 Typicals und FB-Texte** | Funktionstypen im Katalog (Rollen, Parameter, Textbausteine; Startinhalt von der Entwicklung); **Editor für FB-Gliederung und Textbausteine** (Firmenordner, versioniert); 5 Typicals: Heizgruppe gemischt, Pumpengruppe ungemischt, Lüftung Zu/Ab mit WRG, WW-Ladung, Allgemein (AT, Brandfall, Not-Aus, Sammelstörung); **„Typical einsetzen“** legt Aggregate + DP + Funktionen an und setzt den Elektro-Bausatz (Firmenmakro/`kits.rs` mit Parametern, Auswahlregel Motorschutz nach Strom), ein Rückgängig-Schritt; Mengengerüst fürs Vorprojekt aus Anlagenliste × Typical; FB mit Texten, Index und Randstrich aus dem Diff; KI-Befehl „Typical einsetzen“ | ein Typical = Elektro + DP + FB-Kapitel in einem Schritt | L | E1, E2 |
| **E4 Prinzipschema** | E4.0 Formatprüfung; Blattart; Stempel + AKS-Text als Gruppe; Rohrwerkzeug mit Medientabelle; Fliesspfeile; Einbinden ins Rohr; DP-Kreise aus dem Modell; Port-Tabellen der KT-Symbole; abgeleiteter Graph mit Plausibilität; Typical-Ausschnitt; Einlesen der EWF-KT-Blätter (Testkorpus, Round-Trip byte-genau); Ziehen und Ablegen aus Katalog und „Im Projekt“ | Prinzip ist eine Ansicht des Modells | L | E1 (E3 für den Typical-Ausschnitt) |
| **E5 Schränke und Netze** | Schrank voll, Soll-Abgänge mit Abgleich gegen das Elektroschema, Einspeisebaum (Baum + Übersichtsblatt); AS mit Kanalvorschlag; Netz-DP; schrankübergreifende Verbindungen mit beidseitigen Querverweistexten; Bus-Segmente, Adress-/IP-Plan, doppelte Adressen; Registerlisten → Bus-DP; Elektroplaner-Import (Ik, Zuleitung) | Topologie statt Inseln | L | E1, E2 |
| **E6 BACnet-Export voll** | EDE mit COV, Grenzen, Notification Classes, Trends, Schedules, Structured Views; Prüfung von Namenslänge und Eindeutigkeit | Leitsystem kann parallel zur AS starten | M | E2, E5 |
| **E7 Funktionsmodell voll** | Betriebsarten mit Rang, Ausdruckssprache (Parser, Prüfung, Satz-Ausgabe), Freigaben, Verriegelungen, Alarme, Handebene, Zeitprogramme; Prüfsumme; Sicherheitsketten-Prüfung über `sim.rs`; Brandfallsteuermatrix; weitere 5 Typicals (WP mit Speicher, FW-Übergabe/Kessel, Kälte, Einfach-Abluft, Zähler/Energie); Katalog-Editor (Oberfläche) | FB vollständig generiert, programmierbar ohne Rückfragen | L | E3 (parallel zu E6 möglich) |
| **E8 HMI** | Export SVG + `bindings.json`, Zustandstabellen, Faceplates je Funktionstyp, Ausschnitte je Anlage; HMI-Editor (eigenes Produkt) mit Überschreibungen | Anlagenbilder ohne Nachzeichnen | L | E4, E6 |
| **E9 IBN** | Funktionstest-Protokolle aus den Übergängen, Status-Rücklauf, as-built; optional virtuelle IBN mit BACnet-Testtreiber und Prozessmodellen | kürzere IBN, sauberer Revisionsstand | M–L | E6, E7 |

**CAD-Kern** (Gerät mit mehreren Darstellungen, Artikel mit Anschlussbild, SPS-Kanäle zeichnen, Querverweise, Beschriftung, Symbol-Editor): eigener Plan [cad-kern-plan.md](cad-kern-plan.md), Stufen C0–C6. C1–C3 laufen parallel zu E1/E2, C5 (Kanäle) gehört vor den Abschluss von E2, C4 (Querverweise) zu E4.

**Releases:**

- **Release 1 = E1 + E2** für laufende Projekte und die Ausführung: Bestand einlesen, projektweite DP-Liste mit Rückläufer, Mengengerüst, Motorenliste, Steuerspannungsbilanz, Planliste, FB-Gerüst, BACnet-Instanzen und EDE-Soll.
- **Release 2 = E3** für neue Projekte ab Vorprojekt: Typicals, Mengengerüst aus der Anlagenliste, FB mit Texten. Danach folgen E6 (vollständiges EDE) und E7 (vollständiger FB).

**Querschnitt über alle Etappen:**

- Phasenstatus (SIA 108), Einfrieren ab Phase 41
- Änderungsnachweis über alle Dokumente (Wolken im Schema, DP- und Mengen-Diff, Randstrich im FB, Index im Plankopf), aufbauend auf `msformat::revision`
- DE/FR
- Akzeptanz: Alles funktioniert auch ohne Modell und ohne Prinzipschema, und das Modell wächst durch Einlesen, nicht durch Formulare

## 12. Architektur

```text
 L3  msedit (Schema-Editor)                     mshmi (HMI-Editor, später)
        │
 L2  msproject   Schema ↔ Modell: Verknüpfung, Abgleich, Listen, Typical einsetzen, Prinzip-Graph, HMI-Paket
        │
     msga        GA-Modell ohne Schema: Mappe, DP- und Funktionsinstanzen, Schrank/AS, Segmente, Ausdruckssprache, Validierung, EDE
        │
 L1  msformat    msai    mscatalog (+ Funktionstypen, Typicals, AKS-Profile, Medien, Ports, Register, Module)    msoffice (xlsx/docx)
```

- **`msga`** (neu, L2): kennt `mscatalog`, nicht `msformat`. GA-Modell, Validierung und EDE-Export sind ohne Schema testbar und für den HMI-Editor wiederverwendbar. Ein späterer SPS-Export würde hier andocken.
- **`msoffice`** (neu, L1, ohne Fachwissen): `.xlsx` schreiben (`rust_xlsxwriter`) und lesen (`calamine`); `.docx` aus einer `.dotx`-Vorlage füllen, mit einem eigenen schmalen OOXML-Schreiber auf `zip` und Inhaltssteuerelementen für die Freitextblöcke.
- **HMI-Paket** in `msproject`, weil es die Geometrie des Prinzip-`.ewf` braucht. `msga` bleibt ohne Geometrie.
- `msproject` kennt `msformat`, `mscatalog`, `msga` und `msoffice`. Regel 1 in `ARCHITEKTUR.md` (`git show 88c0f246:macschema-rs/ARCHITEKTUR.md`) wird ergänzt: L2 ist in sich geschichtet (`msproject` → `msga`).
- Abgeleitet wird aus dem Schema, gespeichert wird nur Identität, wie heute in `plant.rs`. Jede Ableitung liefert Befunde statt stiller Korrekturen.

## 13. Übergang vom bestehenden Plan

| [katalog-prinzipschema-plan.md](katalog-prinzipschema-plan.md) | hier |
|---|---|
| Phase 1 Katalog-Kern ✅ / Phase 2 Katalog-UI 🟡 | Katalog bis E7 als Dateien gepflegt, Oberfläche (Editor) in E7; Funktionstypen in E3 |
| Phase 3 Anlagenmodell ✅ Kern | wird in E1 in die Mappe verschoben, dazu DP-Instanzen |
| Phase 4 Prinzipschema | E4 (mit abgeleitetem Graph, Port-Tabellen und Gruppen-Anker) |
| Phase 5 Ziehen und Ablegen | E4 |
| Phase 6 Abgleich 🟡 Kern + Reiter und Umbenennen ✅ (2026-11-19) | Abgleich über Rolle und Bindung statt über die laufende Nummer (E1); DP-Befunde und Rückläufer-Diff im Reiter (E2); Umbenennen über alle Dateien der Mappe (E1) |
| Phase 7 Automatisierung | E2 (Listen, Prüfungen), E3 (Auswahlregeln), Querschnitt (Revision) |
| Phase 8 Typicals und KI | Struktur in E1, erste 5 in E3, weitere 5 in E7 |
| Abschnitt 3.4 AKS-Vorlagen | korrigiert durch Abschnitt 3.5 dieses Plans |

## 14. Testfälle (fest einplanen)

- Mappe mit 3 `.ewf`: Eine Pumpe in Prinzip und Elektro (verschiedene Dateien) ergibt **ein** Aggregat mit zwei Ansichten. Die projektweite DP-Liste hat keine doppelten Adressen.
- Bestehende Excel-DP-Liste einlesen: Zuordnung über den AKS-Text, unklare Zeilen als Befund, nichts übernommen ohne Bestätigung.
- Katalogänderung nach Phase 41: Die DP-Adressen bleiben gleich. Der neue DP erscheint als Vorschlag und nach der Übernahme mit Status „Nachtrag 1“.
- DP-Liste exportieren, im Excel Zeilen umsortieren, Adressen eintragen und eine Planerspalte überschreiben, dann zurückholen: Zuordnung über die ID, Rücklaufspalten im Diff, die Planerspalte als Vorschlag.
- Ken-Nummern durch EWF umsortiert (simuliert): Bindungen und Abgleich bleiben stabil.
- Ein UI-Kanal mit Soll-Klasse DI wird als DI gewertet. Schütz-Rückmeldung mit Soll „B“: kein Befund.
- Typical „Heizgruppe gemischt“ einsetzen: Aggregate, DP, Funktion, Elektro-Bausatz und FB-Kapitel mit identischen Nummern. Ein Rückgängig nimmt alles zurück.
- FB neu generieren: Freitextblöcke bleiben, Randstriche nur an geänderten Stellen.
- Prinzipblatt mit Rohren: 0 Befunde in „Verbindungen prüfen“, Klemmenplan unverändert, KT-Korpus byte-genau.
- Zwei Benutzer ändern dieselbe Anlage (verschiedene Felder): beide Änderungen bleiben. Gleiches Feld: Dialog, nichts geht verloren.
- EDE zweimal exportieren: Objektinstanzen stabil. Ein DP wechselt die AS: neue Instanz + Befund.
- Steuerspannung: 12 Antriebe à 5 VA an einem 50-VA-Trafo ergeben einen Befund.
- Ein Sicherheitselement im Modell: Ein KI-Vorschlag, der es ändert, wird abgelehnt.

## 15. Offene Fragen an den Nutzer

1. GA-System: **beantwortet 2026-11-19, Saia.** SPS-Code ist vorerst ausgeklammert.
2. BACnet-Instanzen: **beantwortet, der Planer (Zeichner) vergibt sie.** AKS: **beantwortet, erstellt man selber** → AKS-Editor in E1.
3. **Aufteilung bestätigen:** 1 `.ewf` je Schaltschrank + eigenes Prinzip-`.ewf` je Zentrale? Zeichnet ihr Prinzipschemata heute in EWF?
4. Word-Vorlage FB / typische Excel-DP-Liste: **beantwortet, noch nichts, soll im Programm pflegbar sein.** kloxy.ai liefert Standardvorlagen und einen Editor dafür.
5. **Abgrenzung bestätigen:** Abgänge im Schrank, Steuerspannung und Feldkabel bei euch; Zuleitung, Ik und Netzform beim Elektroplaner?
6. **Welche 5 Typicals zuerst?** Vorschlag: Heizgruppe gemischt, Pumpengruppe ungemischt, Lüftung Zu/Ab mit WRG, WW-Ladung, Allgemein.
7. **HMI-Editor:** eigenes Programm (Vorschlag) oder ein Modus in kloxy.ai?
8. Von früher noch offen: Gibt es eine Excel-Liste der üblichen Pumpen, Antriebe und Fühler (Produktkatalog)?

## Anhang A: Beispiel Funktionstyp (Skizze aus der Runde)

```yaml
function_type: hz.heizgruppe_gemischt
version: 3
roles:
  pump:     {class: BO, aks: S, required: true}
  pump_fb:  {class: BI, aks: B, required: true, feedback_source: contactor}
  pump_flt: {class: BI, aks: A, alarm: {class: 2, delay: 5s}, polarity: nc}
  valve:    {class: AO, aks: Y, unit: percent}
  t_supply: {class: AI, aks: X, unit: degC}
  t_out:    {class: AI, source: net}            # AT aus Anlage „Allgemein“
  stb:      {class: BI, aks: A, safety: {hardwired: true, chain: "-F21"}}
params:
  slope:      {unit: K/K, min: 0.2, max: 3.0, default: 1.2, owner: planer, operable: true}
  t_max:      {unit: degC, min: 30, max: 90, default: 55, owner: planer}
  summer_off: {unit: degC, default: 18, hyst: 2}
  overrun:    {unit: min, default: 5}
  frost_on:   {unit: degC, default: 3}
modes:                                           # Rang klein = hoch (Tabelle 4.1)
  - {id: frost,   rank: 2, when: "t_out < frost_on", do: {pump: on, valve: ctrl(sp=20)}}
  - {id: manual,  rank: 4, when: operator_override}
  - {id: comfort, rank: 6, when: "sched == comfort and t_out < summer_off", do: {pump: on, valve: ctrl(sp=curve(slope, t_max))}}
  - {id: eco,     rank: 6, when: "sched == eco", do: {pump: on, valve: ctrl(sp=curve - 10)}}
  - {id: off,     rank: 99, do: {pump: off(overrun), valve: 0}}
interlocks:
  - "pump_flt -> valve = 0"
  - "pump and not pump_fb for 30s -> alarm(feedback, 2)"
schedule: {ref: "H12.heizung", default: "Mo-Fr 06-22 comfort"}
text_de: "Die Heizgruppe {anl} wird witterungsgeführt geregelt (Steilheit {slope}, max. {t_max} °C) …"
---
instance: {type: hz.heizgruppe_gemischt@3, id: 7f3c…, anl: H12}
bind:   {pump: dp:9a1e…, valve: dp:41b0…, t_supply: dp:…, t_out: dp:allg-at}
values: {slope: 1.4}
remark: "nicht codewirksam: Abstimmung mit Nutzer offen"
```

`pump_fb` ist „B Betrieb“ (Rolle Betriebsrückmeldung), obwohl das Signal von einem Schütz-Hilfskontakt kommt (Regel 3.3/3). Soll in einem selbst erstellten AKS „R“ stehen, liefert das Profil diesen Buchstaben.
